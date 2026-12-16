# Chương 51: Dịch vụ REST & gRPC thông lượng cao với Axum & Tonic (High-Throughput REST & gRPC Services with Axum & Tonic)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate chính `code/ch51` cài đặt **thuần `std`** bộ mã hóa dây Protobuf (LEB128/ZigZag), khung gRPC 5 byte và bộ định tuyến Tower ở mức giao thức nguyên thủy; mã chạy trên `axum`, `tokio` và `tower` thật nằm tại `code/ch61_axum` và `code/ch49_tokio_prod`.

## Giới thiệu & Mục tiêu học tập

Trong [Chương 48](./chuong_48.md), bạn đã phân tích sự đánh đổi giữa Khối đơn mô-đun (*Modular Monolith*) và Vi dịch vụ (*Microservices*) qua thang đo ngân sách độ trễ và mật độ bộ nhớ đám mây. Trong [Chương 49](./chuong_49.md) và [Chương 50](./chuong_50.md), bạn đã mở nắp động cơ Tokio Runtime (`epoll`/`kqueue`, `Future`, máy trạng thái không chi phí) và mô hình Actor truyền thông điệp qua kênh. Đến chương này, ta bước lên lớp giao thức mạng và khung dịch vụ nơi mọi yêu cầu đi vào hệ thống phân tán: **REST/JSON tại cổng biên với Axum** và **gRPC/Protobuf ở mạng lưới nội bộ với Tonic**.

Trong sản xuất quy mô lớn, ba sự cố kiến trúc kinh điển dưới đây cho thấy vì sao chỉ nắm cú pháp khai báo route là chưa đủ để xây dựng dịch vụ thông lượng cao:

1. **Thuế CPU và Cấp phát Heap của JSON trên Lưu lượng Đông–Tây (*East–West Serialization Tax*)**: Một cổng API tiếp nhận yêu cầu từ trình duyệt rồi gọi nối tiếp qua năm dịch vụ nội bộ. Nếu toàn bộ mạng lưới nội bộ trao đổi bằng văn bản JSON, mỗi chặng phải lặp lại tên trường dạng chuỗi (`"price_cents"`, `"in_stock"`), quét từng byte UTF-8, phân tích số nguyên từ chuỗi ASCII và cấp phát hàng loạt `String` trên *Heap*. Khi lưu lượng vượt hàng chục nghìn yêu cầu mỗi giây (*RPS*), chi phí tuần tự hóa và giải mã JSON thường ngốn nhiều CPU hơn cả logic nghiệp vụ, đồng thời rác bộ nhớ (hoặc phân mảnh bộ cấp phát) đẩy độ trễ đuôi $p_{99}$ tăng vọt.
2. **Nghịch lý Nghẽn Đầu hàng Hai tầng (*Two-Layer Head-of-Line Blocking Paradox*)**: Ở HTTP/1.1, mỗi kết nối TCP chỉ phục vụ tuần tự một cặp yêu cầu–phản hồi tại một thời điểm, khiến trình duyệt và máy khách phải mở 6–8 kết nối song song, đốt file descriptor và chi phí bắt tay TLS. HTTP/2 trong gRPC dồn hàng trăm luồng RPC qua một kết nối TCP duy nhất bằng khung nhị phân, xóa bỏ hoàn toàn nghẽn đầu hàng ở tầng ứng dụng. Thế nhưng trên đường truyền mạng không ổn định có tỷ lệ mất gói cao, chỉ một gói TCP bị thất lạc khiến nhân hệ điều hành giữ chặt toàn bộ bộ đệm nhận TCP để chờ phát lại — làm đóng băng đồng thời mọi luồng HTTP/2 đang chia sẻ kết nối đó (*TCP-layer Head-of-Line Blocking*). Ngoài ra, cắm một kênh HTTP/2 dài hạn sau bộ cân bằng tải tầng 4 (`ClusterIP` / L4 TCP) sẽ ghim 100% lưu lượng vào duy nhất một *pod* máy chủ nếu không có cân bằng tải tầng 7 hoặc phía máy khách!
3. **Mất ranh giới Bộ trích xuất (`400`/`415`/`422`), Giải mã Nhị phân Không kiểm biên & Treo Khóa Bất đồng bộ**: Trong máy chủ web thực tế, trả về `500 Internal Server Error` cho một thân JSON thiếu trường, hoặc để trình giải mã nhị phân cấp phát `Vec::with_capacity(len)` theo giá trị độ dài giả `2 GB` từ một gói tin hỏng, có thể làm sập toàn tiến trình bởi *panic* hoặc cạn kiệt bộ nhớ (*OOM*). Nghiêm trọng hơn, nếu hàm xử lý giữ chặt khóa `std::sync::MutexGuard` khi đang chờ lời gọi gRPC nội bộ (như bài học không giữ khóa qua I/O ở [Chương 48](./chuong_48.md)), toàn bộ luồng công nhân của bộ thực thi bất đồng bộ sẽ bị chặn cứng.

Chương này kết nối trực tiếp lý thuyết truyền thông điệp của [Chương 50](./chuong_50.md) sang giao tiếp liên tiến trình qua mạng, đặt nền móng giao thức cho tầng lưu trữ đệm phân tán ở [Chương 52](./chuong_52.md), đồng thuận cụm Raft ở [Chương 53](./chuong_53.md), đại dự án Động cơ Đơn hàng Phân tán ở [Chương 54](./chuong_54.md), các mẫu mở rộng ngang tại [Chương 59](./chuong_59.md), kiến trúc backend web chuyên sâu ở [Chương 61](./chuong_61.md) và tầng vận chuyển TCP/HTTP bên dưới ở [Chương 65](./chuong_65.md). Toàn bộ thuật ngữ Việt–Anh trong bài được thống nhất theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích kiến trúc định tuyến, bộ trích xuất kiểu tĩnh và xử lý lỗi của Axum.
- Thiết kế chuỗi phần mềm trung gian Tower cho giới hạn tần suất và áp lực ngược.
- Giải mã cơ chế dây nhị phân Protocol Buffers, varint, ZigZag và đóng khung gRPC.
- Đánh giá đa dồn kênh HTTP/2, điều khiển luồng và nghẽn đầu hàng tầng TCP.
- Xây dựng cổng lai chuyển đổi REST ngoài biên sang gRPC nội bộ bằng Rust 2024.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung một **Trung tâm Tiếp vận Quốc tế** xử lý hai dòng lưu thông hoàn toàn khác nhau: bên ngoài là hàng nghìn khách hàng cá nhân gửi bưu kiện đủ kiểu từ đường phố (giống trình duyệt và ứng dụng di động dùng REST/JSON), còn bên trong là tuyến cao tốc liên kho vận chuyển container chuẩn hóa giữa các tổng kho (giống mạng lưới vi dịch vụ nội bộ dùng gRPC/Protobuf qua HTTP/2).

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG: TRẠM TIẾP NHẬN THỦ CÔNG (REST/HTTP1.1) VS CAO TỐC TỰ ĐỘNG (gRPC/HTTP2)   │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│ [1. CỔNG BIÊN REST/JSON QUA HTTP/1.1: QUẦY GIAO DỊCH VIẾT TAY TỪNG LƯỢT]                 │
│ ┌───────────────────────────────────────────────────────────────────────────────────────┐│
│ │ Khách ngoài phố ──► Trạm gác Tower (Đếm lượt 429, Khống chế hàng chờ 503, Hạn chót)   ││
│ │   • Hồ sơ viết bằng chữ thường: {"id":101,"name":"Rust Masterclass...","in_stock":..} ││
│ │   • Thủ thư phải đọc từng chữ, kiểm lỗi chính tả (400), sai mẫu đơn (422), thiếu bì   ││
│ │     (415) trước khi chuyển tiếp vào quầy.                                             ││
│ │   • Trên 1 quầy HTTP/1.1: Phải giải quyết xong khách A mới tới lượt khách B!          ││
│ └───────────────────────────────────────────────────────────────────────────────────────┘│
│                                                                                          │
│ [2. MẠNG NỘI BỘ gRPC/PROTOBUF QUA HTTP/2: ĐẠI LỘ ĐA LÀN KHÔNG DỪNG ETC]                  │
│ ┌──────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ Trong mạng nội bộ: Cổng lai dịch tờ khai JSON thành thẻ mã vạch nhị phân Protobuf:   │ │
│ │   • Mọi tên trường rườm rà biến mất, chỉ giữ cặp (Số hiệu ô | Độ dài | Giá trị nén). │ │
│ │   • Gói 5 byte niêm phong gRPC: [Nén=0 | Độ dài 4 byte | Tải trọng Protobuf].        │ │
│ │   • HTTP/2 Multiplexing: Cả trăm container (Stream 1, 3, 5...) chạy xen kẽ từng      │ │
│ │     khung trên CÙNG MỘT CÂY CẦU TCP — container nhỏ vượt lên về đích trước!          │ │
│ │   • Đánh đổi: Nếu mặt cầu sập 1 nhịp (mất gói TCP), mọi làn trên cầu phải chờ sửa!   │ │
│ └──────────────────────────────────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

1. **Cổng tiếp nhận viết tay ngoài biên (REST API với JSON & Tower Checkpoints)**: Văn bản JSON thân thiện tuyệt đối với con người và mọi thiết bị bên ngoài: trình duyệt web dùng `fetch()` đọc được ngay, kỹ sư vận hành gõ một dòng `curl` là kiểm tra được phản hồi. Để bảo vệ phần lõi phía sau không bị quá tải bởi hàng nghìn khách vãng lai cùng lúc, ngay trước cửa quầy là **chuỗi trạm gác Tower** xếp lồng vào nhau như vỏ củ hành: trạm đo đếm ghi nhận lưu lượng, trạm giới hạn tần suất chặn kẻ gửi dồn dập bằng thẻ phạt `429`, trạm áp lực ngược khống chế số khách đang có mặt trong sảnh bằng vé đồng thời RAII (`503` khi kín chỗ), và trạm kiểm tra hạn chót loại bỏ ngay các đơn đã trễ hẹn (`504`). Tiếp theo, **Bộ trích xuất (*Extractor*)** đóng vai cô thư ký nghiêm khắc kiểm tra phong bì (`415`), soi cú pháp chữ viết (`400`) và đối chiếu kiểu dữ liệu (`422`) trước khi đặt bút gọi logic nghiệp vụ.
2. **Đường cao tốc nội bộ liên kho (gRPC với Protocol Buffers trên HTTP/2)**: Một khi đã bước qua cổng biên vào bên trong nội bộ giữa các tổng kho (nơi cả hai đầu đều là hệ thống máy tính do đội kỹ thuật kiểm soát), việc liên tục viết đi viết lại tờ khai văn bản dài dòng là sự lãng phí khủng khiếp. Cổng lai nén thông tin sang **định dạng dây Protobuf**: bỏ toàn bộ tên trường văn bản, thay bằng mã số trường cực gọn kết hợp mã hóa độ dài biến thiên *varint* (số nhỏ chỉ tốn `1` byte) và dán thêm đầu đề khung gRPC đúng `5` byte. Nhờ **đa dồn kênh HTTP/2 (*Multiplexing*)**, hàng trăm cuộc gọi RPC được cắt thành các khung nhỏ chạy xen kẽ trên một kết nối TCP duy nhất — một cuộc gọi kiểm tra tồn kho nặng vài chục byte không bao giờ phải xếp sau một gói đồng bộ danh mục dài hàng megabyte như ở HTTP/1.1.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc Định tuyến & Bộ trích xuất Kiểu tĩnh trong Axum (`FromRequestParts` vs `FromRequest`)

Điểm làm **Axum** (web framework chính thức của hệ sinh thái Tokio) tách biệt hoàn toàn khỏi các framework truyền thống như Express (Node.js), FastAPI (Python) hay Gin (Go) nằm ở triết lý: **biến chữ ký hàm xử lý (*handler*) thành hợp đồng phân tích dữ liệu được kiểm chứng lúc biên dịch**. Thay vì truyền một đối tượng `Request` thô chung chung rồi lập trình viên tự gọi `req.param("id")` hay `req.json()` bên trong thân hàm, trong Axum bạn liệt kê trực tiếp các kiểu cần trích xuất ngay tại danh sách tham số:

```rust
// Tham chiếu cú pháp Axum 0.8 + Serde (bên ngoài crate `ch51` thuần std;
// trình kiểm tra mã tự động bỏ qua khối có crate ngoài để đối chiếu học thuật).
use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

struct AppState;

#[derive(Deserialize)]
struct CreateProductReq {
    name: String,
    price: u64,
}

#[derive(Serialize)]
struct ProductResponse {
    id: u64,
    category_id: u32,
    name: String,
    price: u64,
}

struct SystemError {
    message: String,
}

impl IntoResponse for SystemError {
    fn into_response(self) -> Response {
        (StatusCode::INTERNAL_SERVER_ERROR, self.message).into_response()
    }
}

async fn create_product(
    State(_app_state): State<Arc<AppState>>,
    Path(category_id): Path<u32>,
    Json(payload): Json<CreateProductReq>,
) -> Result<Json<ProductResponse>, SystemError> {
    if payload.price == 0 {
        return Err(SystemError {
            message: "giá sản phẩm phải lớn hơn 0".into(),
        });
    }
    Ok(Json(ProductResponse {
        id: 1,
        category_id,
        name: payload.name,
        price: payload.price,
    }))
}
```

Đằng sau cú pháp gọn gàng trên là một thiết kế hệ thống kiểu cực kỳ tinh xảo bám sát quy tắc **Quyền sở hữu (*Ownership*) và Di chuyển (*Move*)** của Rust: Axum chia toàn bộ các bộ trích xuất (*Extractors*) thành **hai trait tách biệt** dựa trên việc chúng có tiêu thụ luồng byte thân yêu cầu (*request body*) hay không:

1. **`FromRequestParts<S>` (Chỉ mượn phần đầu — không tiêu thụ thân)**: Một yêu cầu HTTP gồm hai phần tách rời là `Parts` (phương thức `GET`/`POST`, đường dẫn URL, các tham số động `{id}` theo cú pháp Axum 0.8, chuỗi truy vấn và các *HTTP headers*) và `Body` (luồng byte dữ liệu gửi lên). Các bộ trích xuất như `State<Arc<S>>`, `Path<T>`, `Query<T>` và `HeaderMap` chỉ đọc từ `&mut Parts` kèm tham chiếu chia sẻ `&S`. Vì chỉ mượn phần siêu dữ liệu mà không nuốt `Body`, bạn có thể xếp **bao nhiêu bộ trích xuất `FromRequestParts` tùy ý** và theo bất kỳ thứ tự nào ở đầu danh sách tham số hàm handler.
2. **`FromRequest<S>` (Tiêu thụ toàn bộ `Request` bằng *Move*)**: Thân yêu cầu HTTP trên mạng là một luồng byte chỉ đọc một lần (*single-pass stream* — dữ liệu từ socket đi tới đâu được phân tích tới đó mà không buộc máy chủ phải giữ bản sao thứ hai trong RAM). Do đó, những bộ trích xuất đọc thân như `Json<T>`, `String`, `Bytes` hay `Form<T>` phải nhận quyền sở hữu toàn bộ `Request` (hoặc phần `Body`) theo cơ chế **di chuyển (*move*)**. Vì `Request` chỉ có thể bị di chuyển đúng **một lần duy nhất**, quy tắc bất biến của Axum bắt buộc: **tối đa một tham số triển khai `FromRequest`, và tham số đó BẮT BUỘC phải đứng ở vị trí cuối cùng trong chữ ký hàm!** Nếu bạn đặt `Json<CreateProductReq>` lên trước `Path<u32>`, phần `Request` (bao gồm cả `Parts`) có thể đã bị di chuyển mất, nên trait `Handler` không được cài cho hoán vị tham số đó và `rustc` sẽ từ chối ngay lúc biên dịch bằng lỗi `E0277` (kèm chỉ dẫn chi tiết khi gắn macro `#[axum::debug_handler]`).

Hãy theo dõi sơ đồ dấu vết quyền sở hữu **`R / W / O`** (*Aquascope Permission Trace*) của một yêu cầu HTTP đi qua hai tầng trích xuất trong `code/ch51/src/main.rs` (`http_extractor::TypeSafeServiceRouter`):

```text
DẤU VẾT QUYỀN SỞ HỮU (R/W/O) TRONG ĐƯỜNG ỐNG BỘ TRÍCH XUẤT AXUM / CH51
──────────────────────────────────────────────────────────────────────────────────────────
  req: HttpRequest { parts: RequestParts, body: Vec<u8> }       [ R  W  O ] (Sở hữu đầy đủ)
        │
        ├──► 1. Định tuyến `match_product_route`:
        │       Mượn `&req.parts.method`, `&req.parts.path`       [ R  -  - ] (Không copy body!)
        │       -> Khớp mẫu `/products/{id}` hay `/products`
        │       -> Đường dẫn tồn tại nhưng sai method -> 405 Method Not Allowed (+ header Allow)
        │
        ├──► 2. Các bộ trích xuất `FromRequestParts` (Chạy theo thứ tự, chỉ mượn `&RequestParts`):
        │       • State::from_request_parts(&req.parts, &state) -> Arc::clone(&state) (tăng refcount)
        │       • PathU64::from_request_parts(&req.parts, ..)   -> Ép kiểu `id` sang u64 (lỗi -> 400)
        │       ▲ Sau bước 2: `req` gốc vẫn còn nguyên vẹn quyền sở hữu [ R  W  O ]!
        │
        ├──► 3. Bộ trích xuất `FromRequest` (Đứng CUỐI CÙNG — TIÊU THỤ `req` bằng Move!):
        │       • JsonBody::from_request(req, &state)           ──► `req` bị MOVE [ -  -  - ]!
        │         ├─ Thiếu Content-Type: application/json       -> AppError::UnsupportedMediaType (415)
        │         ├─ Body không phải UTF-8 hoặc JSON hỏng cú pháp -> AppError::BadRequest (400)
        │         └─ JSON đúng cú pháp nhưng sai kiểu / thiếu    -> AppError::UnprocessableEntity (422)
        │
        └──► 4. Handler & `IntoResponse`:
                • Đọc/ghi `SharedAppState` dưới khóa ngắn (`RwLock`) rồi NHẢ KHÓA NGAY!
                • Trả `HttpResponse` hoặc `AppError::into_response()` -> Chuẩn JSON 2xx / 4xx / 5xx
```

Một chi tiết thực chiến cực kỳ quan trọng khi vận hành API REST là **phân biệt rạch ròi mã trạng thái HTTP ở tầng trích xuất và tầng nghiệp vụ**. Rất nhiều hệ thống viết vội trả chung `400 Bad Request` hoặc `500 Internal Server Error` cho mọi lỗi giải mã, khiến phía gọi (*client* hoặc công cụ giám sát) không phân biệt được lỗi lập trình bên gọi với lỗi sập máy chủ bên nhận:

| Tình huống đầu vào tại cổng REST | Mã HTTP chuẩn | Ý nghĩa & Tác động tới bộ đếm lỗi/giám sát |
|---|---|---|
| Đọc/tạo thành công tài nguyên | `200 OK` / `201 Created` | Xử lý thành công; thống kê `2xx` |
| Sai cú pháp JSON (`{"name":`), tham số URL không ép kiểu được (`/products/abc`) | `400 Bad Request` | Dữ liệu đầu vào vỡ định dạng ở tầng cú pháp; **không** gọi handler |
| Đường dẫn có tồn tại trên server nhưng không có route khớp | `404 Not Found` | Không tìm thấy tài nguyên hoặc đường dẫn |
| Đường dẫn hợp lệ nhưng sai phương thức (ví dụ `DELETE /products/101`) | `405 Method Not Allowed` | Bắt buộc kèm header `Allow: GET` giúp client tự nhận biết |
| Thiếu hoặc sai `Content-Type: application/json` | `415 Unsupported Media Type` | Từ chối ngay trước khi tốn CPU parse JSON |
| JSON đúng cú pháp nhưng sai kiểu trường (`"price_cents": "free"`), thiếu trường, hoặc giá `0` | `422 Unprocessable Content` | Cú pháp JSON hợp lệ nhưng cấu trúc/ràng buộc dữ liệu sai |
| Vượt ngưỡng gọi của cùng địa chỉ IP trong cửa sổ thời gian | `429 Too Many Requests` | Kèm `Retry-After` để phía gọi lùi lại theo cấp số nhân (*backoff*) |
| Vượt ngưỡng đồng thời (*Backpressure*) hoặc gRPC nội bộ `UNAVAILABLE` | `503 Service Unavailable` | Tín hiệu quá tải hệ thống thực sự; bộ cân bằng tải cần chuyển hướng |
| Quá hạn chót xử lý (`x-deadline-ms` / `DEADLINE_EXCEEDED`) | `504 Gateway Timeout` | Cắt sớm yêu cầu hết hạn thay vì đốt tài nguyên hạ nguồn |

Và cuối cùng là **kỷ luật trạng thái chia sẻ (`SharedAppState`)**: mọi trạng thái truyền qua `State<Arc<S>>` bắt buộc phải thỏa `Send + Sync + 'static` để các luồng công nhân Tokio có thể chuyển *task* qua lại giữa các lõi CPU (thuật toán cắp việc ở [Chương 49](./chuong_49.md)). Nếu dùng `std::sync::Mutex` hoặc `std::sync::RwLock`, **chỉ được giữ khóa trong một khối `{ ... }` cực ngắn** để đọc bản sao dữ liệu hoặc cập nhật bảng băm trong RAM (`~100 ns`), sau đó **nhả khóa ngay trước khi thực hiện bất kỳ thao tác tuần tự hóa nặng hay `.await` qua mạng nào**. Nếu phải giữ khóa vượt qua điểm `.await`, bắt buộc phải chuyển sang khóa bất đồng bộ (`tokio::sync::Mutex` / `RwLock`) hoặc mô hình Actor qua kênh ([Chương 50](./chuong_50.md)) để tránh làm treo cứng toàn bộ luồng hệ điều hành của runtime.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát chữ ký hàm xử lý Axum giả định dưới đây:

```rust,ignore
async fn update_price(
    Json(payload): Json<UpdatePriceReq>,
    Path(id): Path<u64>,
    State(state): State<Arc<SharedCatalog>>,
) -> Result<StatusCode, AppError> {
    let mut guard = state.catalog.lock().unwrap(); // std::sync::MutexGuard
    let remote_price = fetch_pricing_grpc(id).await?;
    guard.insert(id, remote_price.max(payload.min_price));
    Ok(StatusCode::OK)
}
```

1. Tại sao `Router::new().route("/products/{id}", post(update_price))` chắc chắn bị trình biên dịch từ chối ngay ở chữ ký tham số (dù chưa xét thân hàm)?
2. Giả sử bạn đã đổi lại đúng thứ tự tham số, lỗi nghiêm trọng thứ hai nằm ở dòng `let mut guard = state.catalog.lock().unwrap();` trước `.await` là gì (cả về mặt biên dịch `Send` trong `tokio::spawn` lẫn về mặt vận hành)?

- **Phân tích**:
  1. **`Json<UpdatePriceReq>` triển khai `FromRequest` (tiêu thụ toàn bộ `Request` bằng *move*), không phải `FromRequestParts`!** Khi đặt `Json(payload)` ở vị trí đầu tiên, toàn bộ `Request` bị di chuyển để đọc thân JSON trước khi `Path<u64>` và `State<Arc<SharedCatalog>>` có cơ hội mượn phần đầu `Parts`. Vì vậy, `rustc` từ chối triển khai `Handler` với lỗi `E0277` (nếu gắn `#[axum::debug_handler]`, trình biên dịch báo rõ: *"`Json<UpdatePriceReq>` consumes the request body and thus must be the last argument"*). Cách sửa: đưa `State(state)` và `Path(id)` lên trước, đặt `Json(payload)` ở **cuối cùng**.
  2. **Giữ `std::sync::MutexGuard` vượt qua `.await` vừa chặn luồng công nhân Tokio vừa mất tính `Send`!** `std::sync::MutexGuard` cố ý **không** triển khai trait `Send` (vì trên một số hệ điều hành, luồng khóa mutex phải là chính luồng mở khóa). Khi `guard` còn sống xuyên qua điểm `.await` của `fetch_pricing_grpc(id).await`, máy trạng thái `Future` sinh ra bởi `async fn` phải lưu giữ `guard` bên trong `enum` trạng thái của nó, làm cả `Future` mất `Send` và bị `rustc` chặn (`future cannot be sent between threads safely`) khi gắn vào Axum router đa luồng. Tệ hơn, kể cả trong runtime đơn luồng, ôm khóa `std::sync::Mutex` trong lúc chờ I/O mạng làm mọi yêu cầu khác muốn đọc/ghi `catalog` đứng treo chờ suốt thời gian khứ hồi mạng (`1–50 ms`) và có thể gây deadlock nếu hàm đích gọi ngược lại trạng thái này! Cách sửa chuẩn: thực hiện `fetch_pricing_grpc(id).await?` **trước**, sau đó mới mở khối ngắn `{ let mut guard = ...; guard.insert(...); }` để nhả khóa trong tích tắc.
</details>

---

### 2. Phần mềm Trung gian Tower: `Service`, `Layer`, Áp lực ngược & Giới hạn Tần suất

Một lợi thế kiến trúc ít người để ý khi mới học Rust là **cả Axum (REST) và Tonic (gRPC) đều xây dựng trên cùng một nền tảng trừu tượng chung: thư viện `tower`**. Nền tảng này xoay quanh đúng hai trait cực kỳ súc tích:

- **`Service<Request>`**: Biểu diễn bất kỳ thành phần nào nhận một yêu cầu bất đồng bộ và trả về `Future<Output = Result<Response, Error>>`. Điểm đặc sắc tạo nên đẳng cấp công nghiệp của Tower nằm ở phương thức **`poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Error>>`** tách biệt khỏi **`call(&mut self, req: Request)`**.
- **`Layer<S>`**: Là một *bộ bọc trang trí (*decorator*) nhận vào một dịch vụ lõi `S` và trả về một dịch vụ mới `Layer::Service` bao quanh `S`*.

Tại sao việc tách riêng `poll_ready` (chuẩn bị sẵn sàng) trước `call` lại sống còn cho dịch vụ thông lượng cao? Hãy so sánh với các framework không có cơ chế báo sẵn sàng: khi lưu lượng tăng đột ngột gấp `10` lần công suất xử lý, máy chủ vẫn tiếp nhận toàn bộ socket, phân tích tiêu đề, cấp phát *buffer* chứa thân yêu cầu hàng megabyte, rồi mới đẩy vào hàng đợi không giới hạn — kết quả là tràn RAM dẫn tới *OOM-killer* của Linux tiêu diệt toàn bộ tiến trình! Ngược lại, `poll_ready` hiện thực hóa **Áp lực ngược (*Backpressure*, xem thêm [Chương 59](./chuong_59.md))**: lớp trung gian phía ngoài phải hỏi lớp phía trong *"ngươi còn suất trống không?"* **trước khi** đọc hay đẩy yêu cầu vào sâu hơn. Nếu lớp `ConcurrencyLimitLayer` báo hết suất trống (hoặc từ chối tức thì ở cổng với `503 Service Unavailable`), lớp ngoài dừng nhận thêm việc ngay tại biên, bảo vệ phần lõi luôn hoạt động ổn định trong vùng trễ tối ưu.

Hãy quan sát đường đi thực thi theo **mô hình củ hành (*Onion Model*)** của bốn lớp Tower trong `code/ch51/src/main.rs` (`tower_layer` + `gateway`):

```text
LUỒNG THỰC THI CỦ HÀNH TOWER (REQUEST VÀO TRONG, RESPONSE/ERROR RA NGOÀI)
──────────────────────────────────────────────────────────────────────────────────────────
  Client ──(HttpRequest)──►
    │
    ▼  [Lớp 1: MetricsLayer] ─────────► Đếm yêu cầu khi phản hồi quay ra (AtomicU64)
    │    │
    │    ▼  [Lớp 2: RateLimitLayer] ──► Kiểm tra IP trong cửa sổ `window_ms` theo `Clock`
    │    │     ├── Vượt `limit` ──────► CẮT SỚM 429 Too Many Requests (+ Retry-After-Ms)
    │    │     └── Hợp lệ ────►
    │    │
    │    ▼  [Lớp 3: ConcurrencyLimitLayer] ─► CAS nguyên tử trên `free_slots: AtomicUsize`
    │    │     ├── `free_slots == 0` ─► CẮT SỚM 503 Service Unavailable (Áp lực ngược!)
    │    │     └── Có slot ─► Cấp `PermitGuard` (RAII Drop hoàn trả slot khi thoát phạm vi!)
    │    │
    │    ▼  [Lớp 4: DeadlineLayer] ───► Đọc `x-deadline-ms` so với `clock.now_ms()`
    │    │     ├── Quá hạn chót ──────► CẮT SỚM 504 Gateway Timeout (Không tốn gRPC!)
    │    │     └── Còn hạn ──►
    │    │
    │    ▼  [Lõi: HybridEdgeService] ─► Extractors -> Protobuf -> HTTP/2 Mux -> Tonic gRPC
    │    │
    ▲────┴─────────────────── Response / Error ──────────────────────┐
    │ (RAII PermitGuard tự động `Drop` cộng trả 1 slot kể cả khi lỗi!)│
    └─────────────────────────────────────────────────────────────────┘
```

Thứ tự xếp chồng các lớp Tower **ảnh hưởng trực tiếp tới hiệu năng và tính đúng đắn**:
- Đặt **`MetricsLayer` ở ngoài cùng**: giúp thống kê bao quát cả những yêu cầu bị chặn bởi `429` và `503` thay vì bị mù số liệu khi hệ thống đang chịu tấn công hoặc quá tải.
- Đặt **`RateLimitLayer` trước `ConcurrencyLimitLayer`**: kẻ tấn công spam từ một IP bị chặn ngay ở lớp đếm IP rẻ tiền (`429`) trước khi nó kịp chiếm một suất xử lý đồng thời quý giá trong `ConcurrencyLimitLayer` của người dùng hợp lệ khác!
- Đặt **`DeadlineLayer` trước lõi xử lý**: nếu thời gian chờ trên hàng đợi mạng đã tiêu tốn hết hạn mức `x-deadline-ms`, không có lý do gì tiếp tục tuần tự hóa Protobuf và gọi sang dịch vụ gRPC hạ nguồn.
- **Bảo chứng RAII `Drop` trong `ConcurrencyLimitLayer`**: trong `code/ch51/src/main.rs`, khi `try_acquire()` giành được một suất bằng phép so sánh-và-hoán-đổi không khóa `compare_exchange_weak`, nó trả về một giá trị `PermitGuard` nắm giữ `Arc<AtomicUsize>`. Khi hàm xử lý trả về sớm do lỗi (`404`, `422`, `500`), thậm chí khi luồng gặp *panic* xổ cuộn ngăn xếp, phương thức `Drop::drop` của `PermitGuard` luôn tự động thực thi `free_slots.fetch_add(1, Ordering::Release)` — bảo đảm không bao giờ rò rỉ suất đồng thời theo thời gian.

---

### 3. Định dạng Dây Protocol Buffers, Varint LEB128, ZigZag & Đóng khung gRPC

Vì sao cùng mang một bản ghi sản phẩm `id = 101`, `name = "Rust Masterclass Hardcover"`, `price_cents = 550_000`, `in_stock = true`, chuỗi văn bản JSON tiêu tốn **`83` byte** trong khi gói nhị phân Protocol Buffers chỉ mất đúng **`36` byte** (tiết kiệm **`56,6%`** băng thông ngay cả với bản ghi ngắn, và mức tiết kiệm còn lớn hơn nhiều khi danh sách lặp lại hàng nghìn phần tử)?

Bí mật nằm ở thiết kế **định dạng dây (*Wire Format*)** của Protocol Buffers — một cấu trúc tự mô tả tối giản không mang tên trường:

1. **Khóa trường (*Field Key / Tag*) nén trong 1 byte**: Hai bên giao tiếp chia sẻ trước một bản hợp đồng lược đồ `.proto` (nơi mỗi trường được đánh số nguyên dương cố định: `id = 1`, `price_cents = 2`, `in_stock = 3`, `name = 4`). Trên đường truyền, tên trường `"price_cents"` dài `11` byte biến mất hoàn toàn, thay bằng một số nguyên khóa duy nhất ghép từ số trường và **kiểu dây (*Wire Type*, 3 bit thấp)**:
   $$\text{key} = (\text{field\_number} \ll 3) \mid \text{wire\_type}$$
   Đặc tả Protobuf định nghĩa bốn kiểu dây chính đang sử dụng (hai kiểu `3` và `4` dùng cho *group* cũ đã bị loại bỏ):
   - **`0` (`Varint`)**: Dành cho `int32`, `int64`, `uint32`, `uint64`, `bool`, `enum` và kiểu số có dấu tối ưu `sint32`/`sint64`.
   - **`1` (`I64` / `Fixed64`)**: Luôn đúng `8` byte *little-endian* (dùng cho `fixed64`, `sfixed64`, `double`).
   - **`2` (`LEN` / `Length-Delimited`)**: Khai báo độ dài bằng một số *varint*, theo sau đúng chừng ấy byte thô (dùng cho `string`, `bytes`, thông điệp lồng nhau và mảng đóng gói *packed repeated*).
   - **`5` (`I32` / `Fixed32`)**: Luôn đúng `4` byte *little-endian* (dùng cho `fixed32`, `sfixed32`, `float`).

2. **Mã hóa số nguyên độ dài biến thiên *Varint (LEB128)***: Trong bộ nhớ RAM, một số `u64` như `101` hoặc `1` luôn chiếm cố định `8` byte (`64` bit), trong đó `7` byte đầu toàn số `0` vô ích. Varint mã hóa số theo từng nhóm `7` bit từ thấp lên cao (*little-endian base 128*): **bit cao nhất (*MSB*, bit `7`, mặt nạ `0x80`) đóng vai trò cờ báo *"còn byte tiếp theo hay không"* (`1` = còn tiếp, `0` = byte cuối cùng)**.
   - Số `101` (`0b0110_0101` < `128`) vừa khít `7` bit -> chỉ tốn **1 byte** `0x65`.
   - Số `150` (`0b1001_0110`) tách thành `7` bit thấp `001_0110` (gắn cờ tiếp `1` -> `0x96`) và `7` bit cao `000_0001` (cờ dừng `0` -> `0x01`) -> thành **`[0x96, 0x01]`** (`2` byte).
   - Một `u64` tối đa có `64` bit, chia mỗi byte `7` bit cần nhiều nhất $\lceil 64 / 7 \rceil = 10$ byte (và ở byte thứ `10`, chỉ bit thấp nhất `0x01` được phép bật; bất kỳ bit cao nào khác đều là gói tin lỗi `VarintTooLong`!).

3. **Cái bẫy số âm và Mã hóa *ZigZag* cho `sint64`**: Điều gì xảy ra nếu bạn mã hóa số âm `-1` dưới dạng `int64` bằng varint thông thường? Trong biểu diễn bù hai `64-bit`, `-1i64` chuyển sang chuỗi bit không dấu là `0xFFFF_FFFF_FFFF_FFFF` (`u64::MAX`, bật đủ `64` bit `1`) — nên varint ngây thơ sẽ phình to ra hết cỡ thành **10 byte** chỉ để chứa con số `-1`! Để khắc phục, Protobuf cung cấp kiểu `sint32` / `sint64` kết hợp **biến đổi ZigZag**, ánh xạ đan xen số dương và số âm thành số không dấu nhỏ: `0 -> 0`, `-1 -> 1`, `1 -> 2`, `-2 -> 3`, `2 -> 4`:
   $$\text{zigzag}(v) = (v \ll 1) \oplus (v \gg 63)$$
   Nhờ phép dịch số học có dấu `v >> 63` (biến số âm thành toàn bit `1`, số không âm thành `0`) rồi `XOR` với `v << 1` (không nhánh rẽ *branchless*, mất đúng `2` chu kỳ CPU), mọi số âm nhỏ trong khoảng `[-64, -1]` thu gọn trở lại còn **1 byte** duy nhất trên dây!

Hãy đối chiếu từng byte giữa JSON văn bản và Protobuf + khung gRPC 5-byte cho chính sản phẩm `#101` trong `code/ch51/src/main.rs`:

```text
SO SÁNH BỐ CỤC BYTE TRÊN DÂY: JSON VĂN BẢN (83 B) VS PROTOBUF (36 B) + KHUNG gRPC (41 B)
──────────────────────────────────────────────────────────────────────────────────────────
[1] JSON UTF-8 (83 byte — lặp lại tên trường & dấu ngoặc):
    7B 22 69 64 22 3A 31 30 31 2C 22 6E 61 6D 65 22 ...   -> {"id":101,"name":"Rust Master...
    └── tốn 45 byte chỉ cho ngoặc, dấu phẩy và 4 tên trường `"id"`, `"name"`, `"price_cents"`, `"in_stock"`!

[2] Protobuf Wire Format (36 byte — KHÔNG tên trường, tự mô tả bằng cặp Tag | Value):
    Offset:  00 01 | 02 03 04 05 | 06 07 | 08 09 | 10 .. 35
    Hex:     08 65 | 10 F0 C8 21 | 18 01 | 22 19 | "Rust Masterclass Hardcover" (25 byte UTF-8)
             │  │    │  └─550000─┘ │  │    │  └─ len = 25 (0x19)
             │  │    │  (3B LEB128)│  │    └─ key: (4<<3)|2 = 0x22 (trường 4, LEN)
             │  │    └─ key: 0x10  │  └─ true = 1
             │  └─ id = 101 (1B!)  └─ key: (3<<3)|0 = 0x18 (trường 3, Varint)
             └─ key: (1<<3)|0 = 0x08 (trường 1, Varint)

[3] Bọc thành Khung gRPC 5-byte chuẩn HTTP/2 DATA payload (tổng 41 byte):
    ┌───────────┬────────────────────────┬─────────────────────────────────────────────┐
    │ Flag (1B) │ Message-Length (4B BE) │       Protobuf Payload (36 byte)            │
    │   0x00    │   00 00 00 24 (= 36)   │  08 65 10 F0 C8 21 18 01 22 19 ...          │
    └───────────┴────────────────────────┴─────────────────────────────────────────────┘
    • Flag = 0x00: không nén (0x01 nếu bật gzip/zstd theo header `grpc-encoding`).
    • 4 byte Big-Endian cho biết chính xác biên thông điệp ngay bên trong luồng HTTP/2 DATA!
```

Tại sao gRPC cần thêm **5 byte đầu đề khung** bên trên khung `DATA` của HTTP/2? Bởi vì một cuộc gọi *streaming* gRPC có thể gửi nhiều thông điệp nối tiếp nhau trong một luồng HTTP/2 duy nhất, hoặc một thông điệp Protobuf dài `100 KB` có thể bị băm nhỏ thành nhiều khung `DATA` `16 KB` của HTTP/2. Đầu đề `5` byte (`[Compressed-Flag 1B | Big-Endian Length 4B]`) đóng vai trò dấu phân cách ranh giới thông điệp (*message framing*), cho phép bên nhận biết chính xác khi nào đã gom đủ byte cho một thông điệp Protobuf hoàn chỉnh mà vẫn hỗ trợ phát trực tuyến nhiều thông điệp liên tục. Khi kết thúc luồng phản hồi, máy chủ gRPC gửi khung **`HEADERS` cuối cùng mang cờ `END_STREAM` (gọi là *HTTP/2 Trailers*)** chứa hai trường bắt buộc `grpc-status` (mã số nguyên `0..=16`) và `grpc-message` — đây chính là lý do trình duyệt web thuần túy khó gọi trực tiếp gRPC nếu không qua cầu nối *gRPC-Web*, vì API `fetch()` truyền thống không phơi bày đầy đủ HTTP/2 Trailers cho mã JavaScript phía client.

Hai quy tắc sống còn của **Bộ giải mã Protobuf an toàn trong Rust (`ProtobufWireCodec::decode_product`)**:
- **Tương thích xuôi/ngược qua `skip_field`**: Khi dịch vụ nội bộ được nâng cấp theo từng đợt (*rolling deployment*), máy chủ phiên bản mới có thể gắn thêm trường số `9` (`fixed64`) hoặc số `12` (`string`) vào gói tin phản hồi. Bộ giải mã phiên bản cũ không được phép lỗi khi gặp mã trường lạ; nó phải căn cứ vào **3 bit `wire_type`** để nhảy qua đúng số byte của trường đó (`Varint` đọc tới byte có MSB=0; `Fixed64` nhảy 8 byte; `Fixed32` nhảy 4 byte; `LEN` đọc độ dài varint rồi nhảy đúng chừng đó byte).
- **Tuyệt đối không *panic* và không tin độ dài khai báo từ mạng**: Dữ liệu đi vào từ socket là dữ liệu không đáng tin cậy. Mọi thao tác đọc mảng trong Rust phải dùng `.get(...)` và `.checked_add(...)` thay vì đánh chỉ mục thô `bytes[pos]`. Đồng thời, trước khi cấp phát bộ nhớ hay cắt lát cắt theo độ dài `declared` đọc từ varint hoặc `GrpcFrame`, phải kiểm tra trần an toàn `declared <= MAX_FRAME_BYTES` (`4 MiB`) — ngăn chặn kẻ tấn công gửi một gói tin dài `10` byte nhưng khai báo độ dài giả `2 GB` nhằm đánh sập dịch vụ bằng lỗi cạn kiệt RAM (*OOM DoS*).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một máy chủ gRPC nhận được chuỗi byte thô Protobuf (dưới dạng hex) theo lược đồ `Product` (`id=1`, `price_cents=2`, `in_stock=3`, `name=4`):
`08 96 01 10 A0 8D 06 18 01 22 04 52 75 73 74`

1. Hãy tự giải mã bằng tay từng cặp `(key, value)` để xác định `id`, `price_cents`, `in_stock`, và `name`!
2. Nếu lược đồ mở rộng thêm trường `sint64 delta_stock = 5` và gán giá trị `-5`, trường này tốn bao nhiêu byte cho phần giá trị khi dùng `sint64` (ZigZag) so với `int64` thuần?
3. Nếu một máy khách độc hại gửi gói tin `22 FF FF FF FF 07` (trường `4`, kiểu `LEN`, khai báo độ dài bằng `i32::MAX` ~ `2 GB`), một bộ giải mã viết vội gọi `let mut buf = Vec::with_capacity(len);` trước khi kiểm tra `bytes.len()` sẽ gặp hậu quả gì?

- **Phân tích**:
  1. Giải mã từng trường theo thứ tự byte:
     - `08` (`(1 << 3) | 0` -> trường `1`, Varint) -> `96 01`: `(0x96 & 0x7F) | ((0x01 & 0x7F) << 7) = 0x16 + 128 = 22 + 128 = 150` (`id = 150`).
     - `10` (`(2 << 3) | 0` -> trường `2`, Varint) -> `A0 8D 06`: `0x20 + (0x0D << 7) + (0x06 << 14) = 32 + 1.664 + 98.304 = 100.000` (`price_cents = 100_000`).
     - `18` (`(3 << 3) | 0` -> trường `3`, Varint) -> `01`: `in_stock = true`.
     - `22` (`(4 << 3) | 2` -> trường `4`, LEN) -> `04` (độ dài `4` byte) -> `52 75 73 74` (ASCII của `"Rust"`): `name = "Rust"`.
  2. Với `sint64` (ZigZag): `(-5i64 << 1) ^ (-5i64 >> 63)` = `(-10) ^ (-1)` = `9` -> tốn đúng **1 byte** (`0x09`)! Ngược lại, nếu dùng `int64` thông thường không ZigZag, số `-5` trong hệ bù hai `64-bit` bật gần như toàn bộ `64` bit (`0xFFFF_FFFF_FFFF_FFFB`), khiến varint kéo dài đủ **10 byte** — gấp `10` lần kích thước!
  3. Gọi `Vec::with_capacity(2_147_483_647)` trước khi kiểm tra kích thước thực tế của gói nhận được sẽ yêu cầu hệ điều hành cấp phát ngay lập tức **`2 GiB` RAM** chỉ từ một gói tin tấn công dài vỏn vẹn **`6` byte**! Trên máy chủ chứa nhiều container pod có giới hạn RAM `256–512 MiB`, chỉ một gói tin như vậy là đủ gây *panic abort* do lỗi cấp phát bộ nhớ hoặc kích hoạt *OOM-killer* giết chết toàn bộ dịch vụ. Chuẩn mực trong `code/ch51/src/main.rs` luôn kiểm tra `declared <= MAX_FRAME_BYTES` và dùng `pos.checked_add(declared)` + `bytes.get(pos..end)` trực tiếp trên lát cắt mượn (`0` cấp phát dư).
</details>

---

### 4. Tiến hóa HTTP/1.1 → HTTP/2 trong gRPC, Đa dồn kênh & Nghẽn đầu hàng Hai tầng

Trong kiến trúc HTTP/1.1 cổ điển, mọi thông điệp đi tuần tự dưới dạng văn bản trên một đường ống TCP: bạn không thể bắt đầu gửi yêu cầu #2 trên kết nối đó cho tới khi phản hồi #1 đã chảy về hoàn tất (tính năng *HTTP/1.1 pipelining* bị tắt mặc định ở hầu hết trình duyệt và proxy vì lỗi trật tự phản hồi và proxy trung gian không tương thích). Hệ quả là một tác vụ nặng mất `10 ms` ở đầu hàng đợi sẽ khóa cứng toàn bộ các tác vụ nhẹ `0,1 ms` xếp sau nó — hiện tượng **Nghẽn đầu hàng tầng ứng dụng (*Application-layer Head-of-Line Blocking*)**. Để lách qua nút thắt đó, các thư viện HTTP/1.1 buộc phải duy trì một bể gồm hàng chục đến hàng trăm kết nối TCP mở song song tới cùng một máy chủ đích, nhân gấp nhiều lần số *file descriptor*, bộ đệm nhận/gửi của nhân Linux và chi phí bắt tay TLS.

**gRPC (trên nền HTTP/2 — RFC 9113)** giải quyết bài toán này bằng cách biến **một kết nối TCP duy nhất** thành một xa lộ đa làn thông qua **Đa dồn kênh khung nhị phân (*Binary Frame Multiplexing*)**:

```text
ĐA DỒN KÊNH HTTP/2 VS NGHẼN ĐẦU HÀNG HAI TẦNG (APPLICATION HOL VS TCP HOL)
──────────────────────────────────────────────────────────────────────────────────────────
[A] HTTP/1.1 (1 KẾT NỐI TCP — NGHẼN ĐẦU HÀNG Ở TẦNG ỨNG DỤNG):
    TCP: ──[Req 1 (Nặng 10ms) ──►][Đợi Res 1 ◄──]──[Req 2 (Nhẹ 0,1ms) ──►][Res 2 ◄──]
         => Req 2 nhẹ tênh vẫn phải đợi trọn 10ms sau lưng Req 1!

[B] HTTP/2 TRONG gRPC (1 KẾT NỐI TCP — XEN KẼ KHUNG, KHÔNG NGHẼN Ở TẦNG HTTP):
    TCP: ──[S1:HDR]──[S3:HDR]──[S1:DATA 16KB]──[S3:DATA 200B][S3:END]──[S1:DATA 16KB][S1:END]
           ▲ Stream 1 mở (ID=1)   ▲ Stream 3 mở (ID=3)   ▲ S3 hoàn tất & trả kết quả TRƯỚC S1!
           (ID lẻ 1, 3, 5... do client khởi tạo; ID chẵn dành cho server push)

[C] NGHẼN ĐẦU HÀNG TẦNG TCP (KHI MỘT GÓI IP TRÊN ĐƯỜNG DÂY BỊ MẤT!):
    TCP Buffer tại Nhân Linux: [Gói #10 (S1) ❌ MẤT!] [Gói #11 (S3)] [Gói #12 (S5)]
                                ▲ Nhân Linux GIỮ CỨNG #11 và #12 trong Receive Buffer,
                                  KHÔNG GIAO CHO TOKIO/TONIC cho tới khi #10 phát lại xong!
                                => Cả Stream 1, Stream 3, Stream 5 đều ĐÓNG BĂNG CÙNG LÚC!
```

Ba cơ chế kỹ thuật bên trong tầng vận chuyển HTTP/2 của Tonic mà mọi kỹ sư hệ thống cần làm chủ:

1. **Đánh số Stream ID, `HEADERS` (HPACK) và Xen kẽ khung `DATA`**: Theo RFC 9113, mọi luồng do phía *client* khởi tạo đều mang số **Stream ID lẻ tăng dần (`1, 3, 5, ...`)**. Khi hai cuộc gọi gRPC chạy đồng thời (`Stream 1` gửi payload lớn `48 KB` chia làm nhiều khung `DATA` tối đa `max_frame_size`, còn `Stream 3` chỉ gửi `32` byte), bộ đa dồn kênh `Http2Multiplexer` chia nhỏ khung và phát **xen kẽ vòng tròn (*round-robin frame interleaving*)**. Như mô phỏng ở `t13_http2_multiplexer_assigns_odd_streams_and_interleaves_frames` trong `code/ch51/src/main.rs`, khung kết thúc (`END_STREAM`) của `Stream 3` về đích **trước** khi `Stream 1` gửi xong các mảnh cuối cùng, xóa sạch nghẽn đầu hàng ở tầng ứng dụng. Ngoài ra, bộ nén tiêu đề **HPACK** lưu bảng động các tiêu đề lặp lại (`:method: POST`, `content-type: application/grpc`, `authorization`) nên các khung `HEADERS` tiếp theo chỉ còn vài byte chỉ mục.
2. **Điều khiển luồng hai cấp (`initial_window_size`, `WINDOW_UPDATE`) và `max_concurrent_streams`**: Để một máy khách gửi nhanh không làm ngập tràn bộ nhớ RAM của máy chủ nhận chậm (hoặc một luồng tham lam nuốt trọn băng thông của kết nối chung), HTTP/2 áp dụng **cửa sổ điều khiển luồng ở cả hai cấp: cấp từng *Stream* và cấp toàn *Connection*** (mặc định ban đầu `65.535` byte nếu không cấu hình `initial_window_size` lớn hơn trong `SETTINGS`). Bên gửi chỉ được phép phát khung `DATA` trong phạm vi số byte tín dụng còn lại trong cửa sổ; khi bên nhận xử lý xong dữ liệu, nó gửi khung `WINDOW_UPDATE` để cấp thêm tín dụng. Đồng thời, tham số `SETTINGS_MAX_CONCURRENT_STREAMS` (thường `100`–`128`) giới hạn số RPC đồng thời trên một kết nối TCP — nếu vượt quá, máy chủ từ chối tức thì bằng `RST_STREAM` (`REFUSED_STREAM`). (Trong thực tế triển khai Tonic thông lượng cao qua đường truyền băng thông-trễ lớn *BDP*, giữ cửa sổ mặc định `64 KB` sẽ bóp nghẹt tốc độ truyền xuống một phần nhỏ dung lượng mạng; kỹ sư thường bật `http2_adaptive_window(true)` hoặc nâng `initial_stream_window_size` lên `1–4 MiB`).
3. **Nghịch lý Nghẽn đầu hàng Tầng TCP & Cái bẫy Cân bằng tải L4 cho gRPC**: Tuyệt đối đừng thần thánh hóa HTTP/2 là bất khả chiến bại! Trong mạng nội bộ *datacenter* sạch sẽ (tỷ lệ mất gói gần `0%`), như `estimate_protocol_latency` trong `ch51` chứng minh, một kết nối HTTP/2 đánh bại hoàn toàn kết nối HTTP/1.1 tuần tự nhờ chạy song song các luồng. Nhưng nếu đường truyền có tỷ lệ mất gói đáng kể (ví dụ kết nối di động sóng yếu mất `2–5%` gói), một gói TCP mang mảnh dữ liệu của `Stream 1` bị rớt sẽ buộc ngăn xếp TCP trong nhân hệ điều hành chặn không giao dữ liệu của `Stream 3` và `Stream 5` (vốn đã tới nơi an toàn ở các gói TCP sau) cho tới khi gói bị mất được phát lại xong — lúc này một kết nối HTTP/2 duy nhất có thể chậm hơn nhiều kết nối HTTP/1.1 song song (và đó cũng là lý do HTTP/3 chuyển sang giao thức **QUIC** chạy trên UDP ở [Chương 65](./chuong_65.md) để cô lập mất gói theo từng luồng độc lập!). Một cạm bẫy sản xuất kinh điển nữa: vì gRPC/Tonic giữ **một kết nối TCP sống lâu (*persistent HTTP/2 connection*)**, nếu bạn đứng sau một bộ cân bằng tải tầng 4 (*L4 TCP Load Balancer* như dịch vụ `ClusterIP` mặc định của Kubernetes) rồi mở rộng từ `1` lên `5` *pod* backend, toàn bộ các luồng HTTP/2 mới đều đi chung trong kết nối TCP cũ đã ghim chặt vào `pod #1`! Muốn phân tán đều từng cuộc gọi RPC lên cả `5` *pod*, bắt buộc phải dùng **cân bằng tải tầng 7 (*L7 gRPC-aware Proxy* như Envoy / Linkerd)** hoặc **cân bằng tải phía máy khách (*Client-Side Load Balancing* trong `tonic::transport::Channel::balance_list`)**.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một công ty vận hành cụm Kubernetes có `1` dịch vụ API Gateway (Axum) gọi xuống dịch vụ Định giá nội bộ qua `tonic::transport::Channel` nối tới tên miền `ClusterIP` nội bộ (`pricing-svc:50051`). Sau khi nâng số bản sao (*replicas*) của `pricing-svc` từ `1` lên `8` pod để đón đợt khuyến mãi lớn, biểu đồ giám sát cho thấy **1 pod chạy 98% CPU và liên tục báo timeout, trong khi 7 pod mới bật nằm ở mức 0% CPU**. Ngoài ra, khi họ thử kéo dài đường truyền gRPC trực tiếp qua một nhánh kết nối WAN liên lục địa có tỷ lệ mất gói `2%`, độ trễ đuôi $p_{99}$ trên một kênh HTTP/2 còn tệ hơn cả dùng `4` kết nối HTTP/1.1 mở sẵn. Hãy giải thích hai hiện tượng này từ bản chất giao thức!

- **Phân tích**:
  1. **Tại sao 7 pod mới chịu 0% tải?** Dịch vụ `ClusterIP` mặc định của Kubernetes hoạt động như bộ cân bằng tải **tầng 4 (L4 TCP / `iptables` hoặc IPVS)**: nó chỉ chọn pod đích **một lần duy nhất lúc bắt tay TCP (`SYN`)** để thiết lập kết nối, rồi chuyển tiếp mọi gói tin về sau của kết nối TCP đó vào đúng một pod cố định. Vì Tonic tái sử dụng một kết nối HTTP/2 sống lâu và dồn kênh tất cả hàng nghìn RPC mới thành các *Stream* chạy trong cùng kết nối TCP cũ đó, bộ cân bằng tải L4 hoàn toàn không thấy phiên TCP mới nào được tạo ra cho `7` pod vừa bật! Cách khắc phục triệt để: đặt *service mesh* tầng 7 (Envoy/Linkerd) biết tách từng khung `HEADERS`/`DATA` HTTP/2 ở mức yêu cầu RPC, hoặc cấu hình *Headless Service* (`clusterIP: None`) kết hợp cân bằng tải phía client (`tonic::transport::Channel::balance_list` / `discover`) để Gateway tự mở kết nối TCP tới cả `8` địa chỉ IP pod và rải đều từng cuộc gọi RPC.
  2. **Tại sao kênh HTTP/2 trên mạng mất gói `2%` lại có $p_{99}$ kém hơn `4` kết nối HTTP/1.1?** Đó chính là **Nghẽn đầu hàng tầng TCP (*TCP Head-of-Line Blocking*)**. Trên `1` kết nối TCP dùng chung của HTTP/2, khi `1` gói IP bị rớt trên tuyến WAN, nhân hệ điều hành buộc phải tạm giữ toàn bộ các gói tin đến sau trong bộ đệm thu TCP bất kể chúng thuộc Stream nào, khiến mọi RPC đang bay cùng bị trễ thêm trọn thời gian phát lại (`RTT` + phát hiện mất gói). Trong khi đó, với `4` kết nối HTTP/1.1 độc lập, một gói bị mất trên kết nối #1 chỉ làm chậm các yêu cầu trên kết nối #1, còn kết nối #2, #3, #4 vẫn giao dữ liệu lên không gian người dùng bình thường.
</details>

---

### 5. Mô hình Kiến trúc Lai (*Hybrid Architecture*) & Chiến lược Triển khai Thực chiến

Kết hợp toàn bộ những mảnh ghép trên, bức tranh kiến trúc chuẩn công nghiệp của một hệ thống Rust hiệu năng cao hiện nay không phải cuộc chiến loại trừ *"Axum hay Tonic"*, mà là **phân vai theo ranh giới tin cậy và đường đi dữ liệu (*North–South vs East–West*)**:

- **Rìa công cộng (*North–South Edge*) — Axum REST/JSON**: Tiếp xúc với trình duyệt web, ứng dụng di động và đối tác tích hợp bên ngoài. Ở đây, khả năng tương thích trình duyệt (`fetch()`), gỡ lỗi nhanh bằng `curl`, khả năng đọc hiểu văn bản khi trực sự cố lúc nửa đêm, và bộ nhớ đệm CDN HTTP (`ETag`, `Cache-Control`) có giá trị cao hơn vài chục micro-giây chi phí parse JSON.
- **Lưới dịch vụ nội bộ (*East–West Internal Mesh*) — Tonic gRPC/Protobuf**: Khi Gateway hoặc một vi dịch vụ gọi tiếp sang dịch vụ tồn kho, thanh toán, định giá ở phía sau, hai đầu kết nối đều nằm dưới quyền kiểm soát của cùng tổ chức kỹ thuật. Lúc này, hợp đồng lược đồ `.proto` chặt chẽ (tạo mã Rust tự động lúc biên dịch qua `prost`/`tonic-build`), kích thước gói nhị phân giảm `50%–70%`, không lặp tên khóa chuỗi, đa dồn kênh HTTP/2 tái sử dụng kết nối, hỗ trợ *streaming* hai chiều và cơ chế **lan truyền hạn chót (*Deadline Propagation*)** phát huy sức mạnh tuyệt đối.

Trong mô hình `HybridGateway` của `code/ch51/src/main.rs`, chú ý ba bất biến triển khai then chốt giữa cổng REST và lõi gRPC:

1. **Ánh xạ Trạng thái Giao thức Nhất quán (`GrpcStatus <-> AppError`)**: Gateway không bao giờ được để lộ mã lỗi nội bộ thô hoặc chuyển bừa `NOT_FOUND` (mã `5` của gRPC) thành `500 Internal Server Error`. Hàm `GrpcStatus::to_http_status()` và bộ điều phối `HybridEdgeService` ánh xạ rành mạch: `NotFound(5) -> 404`, `InvalidArgument(3) -> 400`, `ResourceExhausted(8) -> 429`, `Unavailable(14) -> 503`, `DeadlineExceeded(4) -> 504`, `Internal(13) -> 500`.
2. **Lan truyền Hạn chót (*Deadline Propagation*)**: Khi client ngoài gửi kèm header `x-deadline-ms` (hoặc Gateway ấn định tổng SLA là `50 ms`), lớp `DeadlineLayer` kiểm tra ngay ở cổng vào; khi đi qua Gateway sang `ProductGrpcServer`, mốc thời gian tuyệt đối đó tiếp tục được truyền qua trường `deadline_ms` (tương ứng header `grpc-timeout` trong Tonic thật). Nếu một chặng đã quá hạn, dịch vụ hạ nguồn từ chối ngay `DeadlineExceeded` mà không tiếp tục truy vấn CSDL cho một yêu cầu mà người dùng đã đóng tab trình duyệt từ lâu.
3. **Không bao giờ giữ `Mutex` của bộ điều phối qua lời gọi gRPC**: Quan sát trong `HybridEdgeService::dispatch_grpc_over_http2`: khóa `self.mux.lock()` chỉ được giữ trong một phạm vi khối ngắn `{ ... }` đủ để cấp phát `Stream ID`, kiểm tra `max_concurrent_streams` và trừ cửa sổ `connection_window_bytes`, rồi **tự động `Drop` mở khóa ngay trước khi gọi vào `ProductGrpcServer`**. Kỷ luật này ngăn triệt để tắc nghẽn nối đuôi giữa các luồng chạy song song.

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024 (Axum + Tower + Tonic)` |
|---|---|---|---|
| **An toàn Kiểu & Bộ trích xuất** | Kiểm tham số thủ công từ chuỗi thô; sai ép kiểu hoặc tràn chỉ số dễ dẫn tới *UB* | Python/JS: kiểm tra động lúc chạy (`Pydantic`/`Zod`), chậm hoặc sót nhánh; Go: parse JSON qua *reflection* `struct` tag | **Trích xuất kiểu tĩnh không *reflection*** (`FromRequestParts` / `FromRequest`), chặn sai kiểu tại cổng biên (`400`/`415`/`422`) và kiểm trật tự move ngay lúc biên dịch |
| **Mô hình Bất đồng bộ & Đóng gói** | C++20 coroutines phức tạp, dễ tạo con trỏ lơ lửng (*dangling*) qua ranh giới `co_await` | Python/JS: *event loop* đơn luồng (GIL / JS single-thread) khó tận dụng đa nhân; Go: goroutine nhẹ nhưng GC gây gai $p_{99}$ và thiếu kiểu tổng an toàn | **`Future` máy trạng thái không chi phí trên Tokio** (*Work-Stealing* đa nhân), RSS nhỏ (`~10–25 MB`), không GC nên $p_{99}$ ổn định phẳng |
| **Phần mềm Trung gian (Middleware)** | Viết chuỗi hàm callback hoặc lớp bọc thủ công, khó bảo đảm kiểu chung giữa HTTP và RPC | Express/FastAPI/Gin middleware chỉ dùng riêng cho HTTP; gRPC dùng *interceptor* hoàn toàn khác | **Chung một hệ sinh thái `tower::Service` & `Layer`**: `RateLimit`, `ConcurrencyLimit`, `Timeout` tái sử dụng y hệt cho cả Axum lẫn Tonic kèm `poll_ready` áp lực ngược |
| **An toàn Bộ giải mã Nhị phân** | `libprotobuf` C++ đạt tốc độ cao nhưng sai một biên mảng khi tự viết parser dẫn tới *buffer overflow* / RCE | Python bọc C-extension hoặc parse chậm; Go an toàn bộ nhớ nhưng cấp phát nhiều đối tượng phụ thuộc GC | **`#![forbid(unsafe_code)]` + kiểm biên tĩnh**: `.get()`, `checked_add()`, giới hạn `MAX_FRAME_BYTES` loại bỏ hoàn toàn *panic* và tràn bộ đệm trên gói tin mạng bẩn |
| **Cơ chế Quá tải & Rò rỉ Suất** | Quên `unlock`/`release` ở nhánh `return`/`goto` làm rò rỉ vĩnh viễn giấy phép đồng thời | Phụ thuộc `try/finally` (Python/JS) hoặc `defer` (Go); vẫn dễ quên khi gom nhiều tài nguyên | **RAII `Drop` tất định**: chứng từ `PermitGuard` hoàn trả slot đồng thời tự động 100% khi thoát sớm hay *panic* |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Đặt bộ trích xuất tiêu thụ thân (`Json<T>`) trước `Path<T>` / `State<S>`**:
   - ❌ **Đối mẫu**: Khai báo `async fn handler(Json(body): Json<Req>, Path(id): Path<u64>)` khiến bộ trích xuất `FromRequest` nuốt trọn `Request` trước, gây lỗi biên dịch `E0277` khó hiểu cho người mới nếu thiếu `#[axum::debug_handler]`.
   - ✅ **Chuẩn mực**: Luôn đặt mọi bộ trích xuất `FromRequestParts` (`State`, `Path`, `Query`, `HeaderMap`) ở đầu danh sách tham số và đặt đúng **một** bộ trích xuất `FromRequest` (`Json<T>`, `Bytes`, `String`) ở vị trí **cuối cùng**.
2. **Giữ `std::sync::MutexGuard` (hoặc `RwLockGuard`) vượt qua điểm `.await` / lời gọi RPC**:
   - ❌ **Đối mẫu**: Mở khóa `let mut map = state.catalog.lock().unwrap();` ở dòng đầu handler rồi gọi `grpc_client.get_product(...).await`, vừa làm mất tính `Send` của `Future`, vừa biến toàn bộ server thành đơn luồng mỗi khi mạng chậm.
   - ✅ **Chuẩn mực**: Rút dữ liệu hoặc cập nhật trạng thái trong một khối `{ ... }` ngắn gọn (`~100 ns`) rồi **để *guard* tự `Drop` trước khi mã hóa hoặc `.await`**; chỉ dùng `tokio::sync::RwLock` trong trường hợp thực sự bắt buộc phải giữ khóa xuyên qua điểm tạm dừng bất đồng bộ.
3. **Tin vào độ dài nhị phân từ mạng và dùng chỉ mục thô (`bytes[pos]`, `len as u8`)**:
   - ❌ **Đối mẫu**: Ghi độ dài chuỗi bằng một byte `name.len() as u8` (làm tên dài `> 255` byte bị cắt tràn im lặng), hoặc đọc `let len = read_varint(); let mut buf = vec![0; len];` trực tiếp từ socket mạng (tạo lỗ hổng OOM DoS và *panic* khi gói bị cắt cụt).
   - ✅ **Chuẩn mực**: Mã hóa độ dài bằng *varint* đầy đủ (`ProtobufWireCodec::put_varint`), chặn độ dài vượt `MAX_FRAME_BYTES`, dùng `checked_add` + `bytes.get(pos..end)` khi giải mã, và cài `skip_field` cho cả 4 kiểu dây hợp lệ để bảo đảm tương thích xuôi/ngược.
4. **Trả chung mã `500` hoặc `400` cho mọi lỗi, bỏ qua ranh giới `400` / `415` / `422` / `405`**:
   - ❌ **Đối mẫu**: Gom hết lỗi parse JSON, thiếu `Content-Type`, sai kiểu dữ liệu, và không tìm thấy ID vào cùng một chuỗi lỗi `500` khiến hệ thống cảnh báo nổ giả và làm sai lệch logic *retry* của client.
   - ✅ **Chuẩn mực**: Định nghĩa một `enum AppError` tập trung cài `IntoResponse`, tách bạch `415` (thiếu `application/json`), `400` (JSON gãy cú pháp / path param không phải số), `422` (JSON đúng cú pháp nhưng sai kiểu/thiếu trường), `405` (đúng path sai method kèm `Allow`), và ánh xạ chuẩn xác sang `GrpcStatus` tại cổng lai.
5. **Chạy Tonic sau bộ cân bằng tải L4 TCP mặc định và bỏ quên `Deadline` / `Backpressure`**:
   - ❌ **Đối mẫu**: Bật `8` pod gRPC sau Kubernetes `ClusterIP` mặc định không có L7 proxy/client-side LB khiến `1` pod gánh 100% tải; đồng thời chấp nhận vô hạn yêu cầu không kiểm tra `x-deadline-ms` hay `ConcurrencyLimitLayer`.
   - ✅ **Chuẩn mực**: Dùng cân bằng tải L7 hoặc danh sách kênh phía client cho kết nối HTTP/2 sống lâu, bọc lớp `ConcurrencyLimitLayer` (có `poll_ready` áp lực ngược + RAII `Drop`) và lan truyền `Deadline` xuyên suốt từ biên REST xuống từng chặng RPC nội bộ.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự biên dịch và chạy 5 thí nghiệm thuần `std` độc lập dưới đây bằng `rustc --edition 2024` để kiểm chứng tận tay từng cơ chế cốt lõi trước khi mổ xẻ toàn bộ crate `ch51`:

### Thí nghiệm 1: Tách `RequestParts` khỏi `HttpRequest` Chứng minh Quy tắc Sở hữu Bộ trích xuất

Thí nghiệm này mô phỏng đúng lý do Axum tách `FromRequestParts` (mượn `&Parts`) khỏi `FromRequest` (di chuyển toàn bộ `Request`), đồng thời kiểm chứng mã lỗi `415` / `400` / `422`:

```rust
struct Parts {
    content_type: Option<String>,
    path_id: String,
}

struct MiniReq {
    parts: Parts,
    body: Vec<u8>,
}

fn extract_path_id(parts: &Parts) -> Result<u64, u16> {
    parts.path_id.parse::<u64>().map_err(|_| 400)
}

fn extract_json_price(req: MiniReq) -> Result<u64, u16> {
    if req.parts.content_type.as_deref() != Some("application/json") {
        return Err(415); // Unsupported Media Type
    }
    let text = std::str::from_utf8(&req.body).map_err(|_| 400u16)?;
    let trimmed = text.trim();
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return Err(400); // JSON sai cú pháp
    }
    let inner = trimmed[1..trimmed.len() - 1].trim();
    let Some(raw_val) = inner.strip_prefix("\"price\":") else {
        return Err(422); // JSON hợp lệ nhưng thiếu trường
    };
    raw_val.trim().parse::<u64>().map_err(|_| 422) // Sai kiểu dữ liệu -> 422
}

fn main() {
    let req = MiniReq {
        parts: Parts {
            content_type: Some("application/json".into()),
            path_id: "42".into(),
        },
        body: br#"{"price": 550000}"#.to_vec(),
    };
    // 1. FromRequestParts chạy trước -> chỉ mượn `&req.parts`
    let id = extract_path_id(&req.parts).unwrap();
    // 2. FromRequest chạy cuối cùng -> tiêu thụ `req` theo quyền sở hữu
    let price = extract_json_price(req).unwrap();
    assert_eq!((id, price), (42, 550_000));

    let wrong_type = MiniReq {
        parts: Parts { content_type: Some("application/json".into()), path_id: "1".into() },
        body: br#"{"price": "free"}"#.to_vec(),
    };
    assert_eq!(extract_json_price(wrong_type), Err(422));
    println!("Thi nghiem 1 OK: id={id}, price={price}, wrong_type->422");
}
```

### Thí nghiệm 2: Chuỗi Tower `RateLimit` + `ConcurrencyLimit` với Chứng từ RAII `Drop`

Kiểm chứng mô hình củ hành kết hợp giới hạn tần suất tất định theo IP và bảo vệ đồng thời bằng `AtomicUsize` bảo đảm không rò rỉ suất ngay cả khi lớp trong trả lỗi sớm:

```rust
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

trait MiniService: Send + Sync {
    fn call(&self, ip: &str, fail: bool) -> u16;
}

struct RateGate<S> {
    inner: S,
    limit: u32,
    counts: Mutex<HashMap<String, u32>>,
}

impl<S: MiniService> MiniService for RateGate<S> {
    fn call(&self, ip: &str, fail: bool) -> u16 {
        let count = {
            let mut map = self.counts.lock().unwrap();
            let c = map.entry(ip.to_string()).or_insert(0);
            *c += 1;
            *c
        }; // Nhả Mutex trước khi gọi `self.inner.call`!
        if count > self.limit {
            return 429;
        }
        self.inner.call(ip, fail)
    }
}

struct SlotGuard {
    free: Arc<AtomicUsize>,
}
impl Drop for SlotGuard {
    fn drop(&mut self) {
        self.free.fetch_add(1, Ordering::Release);
    }
}

struct ConcurrencyGate<S> {
    inner: S,
    free: Arc<AtomicUsize>,
}

impl<S: MiniService> MiniService for ConcurrencyGate<S> {
    fn call(&self, ip: &str, fail: bool) -> u16 {
        let cur = self.free.load(Ordering::Acquire);
        if cur == 0 || self.free.compare_exchange(cur, cur - 1, Ordering::AcqRel, Ordering::Relaxed).is_err() {
            return 503;
        }
        let _guard = SlotGuard { free: Arc::clone(&self.free) };
        self.inner.call(ip, fail)
    }
}

struct CoreHandler;
impl MiniService for CoreHandler {
    fn call(&self, _ip: &str, fail: bool) -> u16 {
        if fail { 500 } else { 200 }
    }
}

fn main() {
    let free_slots = Arc::new(AtomicUsize::new(1));
    let pipeline = RateGate {
        limit: 2,
        counts: Mutex::new(HashMap::new()),
        inner: ConcurrencyGate {
            free: Arc::clone(&free_slots),
            inner: CoreHandler,
        },
    };
    assert_eq!(pipeline.call("1.2.3.4", true), 500);
    // Dù handler trả lỗi 500, SlotGuard vẫn đã Drop và trả lại slot!
    assert_eq!(free_slots.load(Ordering::Acquire), 1);
    assert_eq!(pipeline.call("1.2.3.4", false), 200);
    assert_eq!(pipeline.call("1.2.3.4", false), 429);
    println!("Thi nghiem 2 OK: RAII Drop tra slot du handler loi, luot 3 bi chan 429.");
}
```

### Thí nghiệm 3: Varint LEB128, Biến đổi ZigZag & Bộ Giải mã Protobuf Bỏ qua Trường lạ

Tái hiện trực tiếp hai vector chuẩn trong tài liệu Protocol Buffers (`150 -> [0x96, 0x01]` và ZigZag `-1 -> 1`), cộng thêm khả năng bỏ qua an toàn một trường lạ `fixed32` khi máy chủ nâng cấp lược đồ:

```rust
fn put_varint(mut n: u64, out: &mut Vec<u8>) {
    while n >= 0x80 {
        out.push(((n as u8) & 0x7F) | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn get_varint(bytes: &[u8], pos: &mut usize) -> Option<u64> {
    let mut acc = 0u64;
    for shift in (0..70).step_by(7) {
        let b = *bytes.get(*pos)?;
        *pos += 1;
        acc |= u64::from(b & 0x7F) << shift;
        if (b & 0x80) == 0 {
            return Some(acc);
        }
    }
    None
}

const fn zigzag_encode(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

const fn zigzag_decode(u: u64) -> i64 {
    ((u >> 1) as i64) ^ (-((u & 1) as i64))
}

fn main() {
    let mut buf = Vec::new();
    put_varint((1 << 3) | 0, &mut buf); // field 1, wire_type 0 -> 0x08
    put_varint(150, &mut buf);          // 150 -> [0x96, 0x01]
    // Gắn thêm trường lạ #9 kiểu Fixed32 (wire_type=5): key=(9<<3)|5 = 0x4D + 4 byte
    put_varint((9 << 3) | 5, &mut buf);
    buf.extend_from_slice(&0xCAFE_BABEu32.to_le_bytes());

    let mut pos = 0;
    let mut decoded_id = 0u64;
    while pos < buf.len() {
        let key = get_varint(&buf, &mut pos).unwrap();
        match (key >> 3, key & 0x7) {
            (1, 0) => decoded_id = get_varint(&buf, &mut pos).unwrap(),
            (_, 5) => pos += 4, // Bỏ qua trường lạ Fixed32 đúng 4 byte!
            _ => unreachable!(),
        }
    }
    assert_eq!(&buf[..3], &[0x08, 0x96, 0x01]);
    assert_eq!(decoded_id, 150);
    assert_eq!(zigzag_encode(-1), 1);
    assert_eq!(zigzag_decode(zigzag_encode(-42)), -42);
    println!("Thi nghiem 3 OK: [0x08, 0x96, 0x01] -> id={decoded_id}, bo qua Fixed32 an toan!");
}
```

### Thí nghiệm 4: Đóng khung gRPC 5-Byte & Xen kẽ Đa dồn kênh HTTP/2

Chứng minh cách đóng khung gRPC 5-byte và cơ chế chia nhỏ *round-robin* giúp luồng nhỏ (`Stream 3`, 1 khung `DATA`) hoàn tất trước luồng lớn (`Stream 1`, 3 khung `DATA`) trên cùng một kết nối TCP:

```rust
fn encode_grpc_frame(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + payload.len());
    out.push(0); // Compressed-Flag = 0
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

fn interleave_h2(streams: &[(u32, usize)], max_frame: usize) -> Vec<(u32, usize, bool)> {
    let queues: Vec<(u32, Vec<usize>)> = streams
        .iter()
        .map(|&(sid, total)| {
            let mut left = total;
            let mut chunks = Vec::new();
            while left > 0 {
                let take = left.min(max_frame);
                chunks.push(take);
                left -= take;
            }
            (sid, chunks)
        })
        .collect();

    let max_rounds = queues.iter().map(|(_, q)| q.len()).max().unwrap_or(0);
    let mut frames = Vec::new();
    for r in 0..max_rounds {
        for (sid, chunks) in &queues {
            if let Some(&len) = chunks.get(r) {
                frames.push((*sid, len, r + 1 == chunks.len()));
            }
        }
    }
    frames
}

fn main() {
    let f1 = encode_grpc_frame(&vec![0xAA; 25]); // 5 + 25 = 30 bytes
    let f3 = encode_grpc_frame(&vec![0xBB; 7]);  // 5 + 7  = 12 bytes
    assert_eq!(u32::from_be_bytes(f1[1..5].try_into().unwrap()), 25);

    let timeline = interleave_h2(&[(1, f1.len()), (3, f3.len())], 12);
    // Stream 3 chỉ cần 1 khung (round 0), Stream 1 cần 3 khung (rounds 0, 1, 2)
    let end_s3 = timeline.iter().position(|&(s, _, end)| s == 3 && end).unwrap();
    let end_s1 = timeline.iter().position(|&(s, _, end)| s == 1 && end).unwrap();
    assert!(end_s3 < end_s1);
    println!("Thi nghiem 4 OK: Stream 3 xong o vi tri {end_s3}, truoc Stream 1 ({end_s1})!");
}
```

### Thí nghiệm 5: Cổng lai Mini-Gateway Nối REST/JSON Ngoài biên tới gRPC/Protobuf Nội bộ

Chạy khép kín một chu trình Cổng lai đầy đủ từ yêu cầu REST vào cổng ngoài, chuyển mã sang Protobuf gọi máy chủ gRPC nội bộ, tới chuyển ngược mã trạng thái và đo tỷ lệ tiết kiệm băng thông:

```rust
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

struct Catalog(Mutex<HashMap<u64, (&'static str, u64)>>);

fn proto_encode(id: u64, name: &str, price: u64) -> Vec<u8> {
    let mut out = vec![0x08, id as u8, 0x10];
    let mut p = price;
    while p >= 0x80 {
        out.push((p as u8) | 0x80);
        p >>= 7;
    }
    out.push(p as u8);
    out.push(0x22);
    out.push(name.len() as u8);
    out.extend_from_slice(name.as_bytes());
    out
}

fn grpc_get(state: &Catalog, id: u64) -> Result<Vec<u8>, u8> {
    let snap = {
        let g = state.0.lock().unwrap();
        g.get(&id).copied()
    }; // Nhả Mutex ngay trước khi tuần tự hóa!
    match snap {
        Some((name, price)) => Ok(proto_encode(id, name, price)),
        None => Err(5), // gRPC NOT_FOUND = 5
    }
}

fn rest_gateway(state: &Arc<Catalog>, id: u64) -> (u16, String, usize) {
    match grpc_get(state, id) {
        Ok(proto_bytes) => {
            let g = state.0.lock().unwrap();
            let (name, price) = g.get(&id).unwrap();
            let json = format!(r#"{{"id":{id},"name":"{name}","price":{price}}}"#);
            (200, json, proto_bytes.len())
        }
        Err(5) => (404, r#"{"error":"NOT_FOUND"}"#.into(), 0),
        Err(_) => (500, r#"{"error":"INTERNAL"}"#.into(), 0),
    }
}

fn main() {
    let mut map = HashMap::new();
    map.insert(101, ("Rust Book", 550_000));
    let state = Arc::new(Catalog(Mutex::new(map)));

    let (status, json, proto_len) = rest_gateway(&state, 101);
    assert_eq!(status, 200);
    assert!(proto_len < json.len());
    assert_eq!(rest_gateway(&state, 999).0, 404);
    println!("Thi nghiem 5 OK: REST={} ({} B) vs Proto={} B", status, json.len(), proto_len);
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([`code/ch51/src/main.rs`](./code/ch51/src/main.rs))**: Hiện thực hóa trọn vẹn năm mô-đun `wire`, `http_extractor`, `tower_layer`, `http2_grpc` và `gateway` bằng **100% Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` cảnh báo dưới `-D warnings`)** kèm **24 unit tests** chạy tức thời ngoại tuyến.

---

### Giải phẫu Kiến trúc Crate `ch51` & các Bất biến Thiết kế

Toàn bộ crate [`code/ch51/src/main.rs`](./code/ch51/src/main.rs) chia thành năm mô-đun liên kết chặt chẽ và tái xuất công khai tại gốc crate qua `pub use`:

1. **Mô-đun `wire` (`WireType`, `ProductEntity`, `CreateProductPayload`, `DecodeError`, `ProtobufWireCodec`, `GrpcStatus`, `GrpcFrame`, `JsonParseError`, `parse_create_product_json`, `product_to_json`, `json_escape`)**:
   - `ProtobufWireCodec` mã hóa và giải mã chuẩn LEB128 Varint (giới hạn `10` byte cho `64-bit` và kiểm tra bit tràn ở byte thứ `10` — `t01`, `t05`), biến đổi *ZigZag* không nhánh rẽ bảo toàn số âm nhỏ chỉ trong `1` byte (`t02`), mã hóa chuỗi UTF-8 độ dài tùy ý vượt mốc `255` byte (`t03`), và bỏ qua trường lạ ở cả bốn kiểu dây `Varint`, `Fixed64`, `LengthDelimited`, `Fixed32` (`t04`).
   - Mọi luồng giải mã đều kiểm tra trần an toàn `MAX_FRAME_BYTES` (`4 MiB`), dùng `checked_add` + `.get(...)` chống *panic* khi gặp tiền tố cắt cụt hoặc payload giả mạo (`t05`).
   - `GrpcFrame` xử lý tiêu đề `5` byte `[Flag 1B | Big-Endian Len 4B]` kèm từ chối cờ nén chưa hỗ trợ và byte dư thừa (`t06`). `parse_create_product_json` tách rạch ròi lỗi cú pháp (`MalformedSyntax -> 400`) với lỗi sai kiểu/thiếu trường (`ValidationError -> 422`), còn `json_escape` ngăn vỡ cấu trúc JSON khi tên chứa dấu ngoặc kép hoặc xuống dòng (`t07`, `t08`, `t23`).
2. **Mô-đun `http_extractor` (`HttpMethod`, `RequestParts`, `HttpRequest`, `HttpResponse`, `IntoResponse`, `AppError`, `FromRequestParts`, `FromRequest`, `State`, `PathU64`, `JsonBody`, `SharedAppState`, `RouteMatch`, `TypeSafeServiceRouter`)**:
   - Tách rời `RequestParts` khỏi `HttpRequest` trong hệ thống kiểu để tái hiện đúng mô hình sở hữu của Axum: `State` và `PathU64` cài `FromRequestParts` (chỉ mượn `&RequestParts`), còn `JsonBody` cài `FromRequest` (tiêu thụ `HttpRequest` bằng *move* và phân biệt `415` / `400` / `422` — `t07`).
   - `match_product_route` và `TypeSafeServiceRouter` phân biệt rạch ròi `404 Not Found` với `405 Method Not Allowed` (kèm header `allow` — `t09`). `SharedAppState` dùng `RwLock` cho đọc song song và `AtomicU64` cấp ID tự tăng, luôn nhả `RwLockReadGuard`/`WriteGuard` ngay trước khi chuyển sang bước mã hóa hay gRPC.
3. **Mô-đun `tower_layer` (`Clock`, `VirtualClock`, `Service`, `Layer`, `ServiceMetrics`, `MetricsLayer`, `RateLimitLayer`, `ConcurrencyLimitLayer`, `DeadlineLayer`)**:
   - `VirtualClock` (`AtomicU64`) cho phép kiểm thử giới hạn tần suất và hạn chót chính xác từng mili-giây mà không cần `thread::sleep` (`t11`, `t22`).
   - `RateLimitLayer` đếm theo địa chỉ IP trong cửa sổ cố định, cô lập từng IP khác nhau và đặt lại bộ đếm khi vượt `window_ms` (`t11`). `ConcurrencyLimitLayer` dùng CAS không khóa trên `AtomicUsize` kết hợp `PermitGuard::drop` bảo đảm hoàn trả suất ngay cả khi dịch vụ bên trong trả lỗi `500` (`t12`).
4. **Mô-đun `http2_grpc` (`FrameKind`, `Http2Frame`, `Http2Config`, `TransportError`, `GrpcOutboundCall`, `MultiplexDispatchReport`, `Http2Multiplexer`, `ProtocolLatencyEstimate`, `estimate_protocol_latency`)**:
   - `Http2Multiplexer` xác thực cấu hình dương (`t21`), đánh số *Stream ID* lẻ (`1, 3, 5...`), chia nhỏ các payload lớn hơn `max_frame_bytes` rồi xen kẽ vòng tròn giúp luồng nhỏ hoàn tất trước luồng lớn (`t13`). Đồng thời thực thi giới hạn `max_concurrent_streams` (`REFUSED_STREAM`) và cửa sổ điều khiển luồng cùng thao tác `replenish_window` (`t14`).
   - `estimate_protocol_latency` lượng hóa lợi thế đa dồn kênh của HTTP/2 trên mạng sạch lẫn cú sụt hiệu năng do nghẽn đầu hàng tầng TCP khi mất gói (`t15`).
5. **Mô-đun `gateway` (`ProductGrpcServer`, `GatewayConfig`, `HybridGateway`, `get_product_request`)**:
   - Nối trọn vẹn chuỗi Tower (`MetricsLayer -> RateLimitLayer -> ConcurrencyLimitLayer -> DeadlineLayer -> HybridEdgeService`) với máy chủ gRPC nội bộ `ProductGrpcServer` (`t16`–`t20`). `HybridEdgeService` luôn nhả khóa `Mutex<Http2Multiplexer>` trước khi gọi `ProductGrpcServer`, ánh xạ hai chiều giữa `GrpcStatus` và HTTP Status (`t10`), và chạy an toàn trên nhiều luồng đồng thời (`t19`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình dịch vụ REST, middleware Tower và kênh gRPC trong Rust 2024, năm mã lỗi `rustc` dưới đây là những người gác cổng xuất hiện thường xuyên nhất — mỗi mã lỗi đều vạch thẳng một vi phạm về giao ước trait hoặc quyền sở hữu:

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0277** | `` `Rc<RefCell<Vec<String>>>` cannot be shared between threads safely `` | Bọc kiểu không an toàn đa luồng (`Rc`, `RefCell`, con trỏ thô) vào trạng thái `State<Arc<...>>` hoặc gửi qua `tokio::spawn` / `std::thread::spawn` (cũng gặp khi handler nhận sai thứ tự `Json` trước `Path` với `Handler<_, _>`). | Thay bằng `Arc`, `Mutex`/`RwLock` hoặc kiểu nguyên tử thỏa mãn `Send + Sync`. Với Axum handler, gắn `#[axum::debug_handler]` và đặt `FromRequest` (`Json`) ở cuối cùng. |
| **E0038** | ``the trait `BadMiddlewareLayer` is not dyn compatible`` | Đưa hàm generic (`fn wrap_generic<S>`) hoặc trả về `Self` vào một trait dùng dưới dạng đối tượng động `&dyn Trait` / `Box<dyn Service>`. | Loại bỏ tham số generic khỏi phương thức trong trait dùng `dyn` (nhận kiểu cụ thể `HttpRequest -> HttpResponse` như `tower_layer::Service`), hoặc tách lớp generic sang `impl Layer<S>`. |
| **E0382** | ``use of moved value: `req.path` `` | Truyền cả `req` vào hàm/bộ trích xuất tiêu thụ quyền sở hữu (`FromRequest` hoặc `extract_json_body(req)`), sau đó tiếp tục truy cập `req.path` hoặc `payload` ở dòng sau. | Tách phần mượn đầu (`&RequestParts`) đọc trước khi tiêu thụ thân, hoặc mượn tham chiếu `&` / `.clone()` rõ ràng khi thực sự cần hai bản sao. |
| **E0507** | ``cannot move out of `*name_ref` which is behind a shared reference`` | Cố tình giải tham chiếu `*name_ref` để chiếm quyền sở hữu `String`, `Vec` hoặc `Arc` từ phía sau `&State` hay `&RequestParts`. | Giữ nguyên tham chiếu `&str`/`&T`, gọi `.clone()` (hoặc `Arc::clone` với con trỏ đếm tham chiếu), hoặc dùng `.take()` khi mượn `&mut Option<T>`. |
| **E0599** | ``no method named `into_response` found for struct `SystemError` `` | Tự gọi `.into_response()` hoặc `.clone()` trên kiểu lỗi/DTO tự định nghĩa mà quên cài trait `IntoResponse` hoặc `#[derive(Clone)]`. | Cài đặt `impl IntoResponse for SystemError` (ánh xạ từng biến thể lỗi ra đúng mã HTTP) và bổ sung `#[derive(Debug, Clone)]` cho DTO. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển

Đoạn mã minh họa lỗi có chủ đích dưới đây (đặt trong ```` ```rust,ignore ````) tái tạo chính xác cả `5` lỗi biên dịch trên trong bối cảnh xây dựng cổng dịch vụ REST/gRPC:

```rust,ignore
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

// 1. E0277: Trạng thái dùng Rc<RefCell<_>> không thỏa Send + Sync
pub struct UnsafeCatalog(pub Rc<RefCell<Vec<String>>>);

pub fn spawn_gateway_worker(state: Arc<UnsafeCatalog>) {
    std::thread::spawn(move || {
        let _len = state.0.borrow().len();
    });
}

// 2. E0038: Trait Middleware/Layer có phương thức generic -> không dyn compatible
pub trait BadMiddlewareLayer {
    fn wrap_generic<S>(&self, service: S);
}

pub fn attach_layer(layer: &dyn BadMiddlewareLayer) {
    let _ = layer;
}

// 3. E0382: Bộ trích xuất tiêu thụ toàn bộ Request trước khi đọc phần head
pub struct MiniRequest {
    pub path: String,
    pub body: Vec<u8>,
}

fn extract_json_body(req: MiniRequest) -> Vec<u8> {
    req.body
}

pub fn broken_handler(req: MiniRequest) -> (String, Vec<u8>) {
    let body = extract_json_body(req);
    (req.path, body)
}

// 4. E0507: Di chuyển String ra khỏi tham chiếu mượn &String
pub fn steal_product_name(name_ref: &String) -> String {
    *name_ref
}

// 5. E0599: Gọi .into_response() trên SystemError chưa cài trait IntoResponse
pub struct SystemError {
    pub message: String,
}

pub fn map_error(err: SystemError) -> u16 {
    err.into_response()
}
```

Khi chạy `rustc --edition 2024 --crate-type lib` trên đoạn mã đó, trình biên dịch xuất ra nguyên văn thông điệp chẩn đoán sau:

```text
error[E0038]: the trait `BadMiddlewareLayer` is not dyn compatible
  --> /tmp/ch51_diag.rs:19:29
   |
19 | pub fn attach_layer(layer: &dyn BadMiddlewareLayer) {
   |                             ^^^^^^^^^^^^^^^^^^^^^^ `BadMiddlewareLayer` is not dyn compatible
   |
note: for a trait to be dyn compatible it needs to allow building a vtable
      for more information, visit <https://doc.rust-lang.org/reference/items/traits.html#dyn-compatibility>
  --> /tmp/ch51_diag.rs:16:8
   |
15 | pub trait BadMiddlewareLayer {
   |           ------------------ this trait is not dyn compatible...
16 |     fn wrap_generic<S>(&self, service: S);
   |        ^^^^^^^^^^^^ ...because method `wrap_generic` has generic type parameters
   = help: consider moving `wrap_generic` to another trait

error[E0277]: `Rc<RefCell<Vec<String>>>` cannot be shared between threads safely
   --> /tmp/ch51_diag.rs:9:24
    |
  9 |       std::thread::spawn(move || {
    |  _____------------------_^
    | |     |
    | |     required by a bound introduced by this call
 10 | |         let _len = state.0.borrow().len();
 11 | |     });
    | |_____^ `Rc<RefCell<Vec<String>>>` cannot be shared between threads safely
    |
    = help: within `UnsafeCatalog`, the trait `Sync` is not implemented for `Rc<RefCell<Vec<String>>>`
note: required because it appears within the type `UnsafeCatalog`
   --> /tmp/ch51_diag.rs:6:26
    |
  6 | pub struct UnsafeCatalog(pub Rc<RefCell<Vec<String>>>);
    |                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ required by this field
    = note: required for `Arc<UnsafeCatalog>` to implement `Send`
note: required because `state` is used within this closure
   --> /tmp/ch51_diag.rs:10:20
    |
 10 |         let _len = state.0.borrow().len();
    |                    ^^^^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0277]: `Rc<RefCell<Vec<String>>>` cannot be sent between threads safely
   --> /tmp/ch51_diag.rs:9:24
    |
  9 |       std::thread::spawn(move || {
    |  _____------------------_^
    | |     |
    | |     required by a bound introduced by this call
 10 | |         let _len = state.0.borrow().len();
 11 | |     });
    | |_____^ `Rc<RefCell<Vec<String>>>` cannot be sent between threads safely
    |
    = help: within `UnsafeCatalog`, the trait `Send` is not implemented for `Rc<RefCell<Vec<String>>>`
note: required because it appears within the type `UnsafeCatalog`
   --> /tmp/ch51_diag.rs:6:26
    |
  6 | pub struct UnsafeCatalog(pub Rc<RefCell<Vec<String>>>);
    |                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ required by this field
    = note: required for `Arc<UnsafeCatalog>` to implement `Send`
note: required because `state` is used within this closure
   --> /tmp/ch51_diag.rs:10:20
    |
 10 |         let _len = state.0.borrow().len();
    |                    ^^^^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0599]: no method named `into_response` found for struct `SystemError` in the current scope
  --> /tmp/ch51_diag.rs:49:9
   |
44 | pub struct SystemError {
   | ---------------------- method `into_response` not found for this struct
...
49 |     err.into_response()
   |         ^^^^^^^^^^^^^ method not found in `SystemError`

error[E0382]: use of moved value: `req.path`
  --> /tmp/ch51_diag.rs:35:6
   |
33 | pub fn broken_handler(req: MiniRequest) -> (String, Vec<u8>) {
   |                       --- move occurs because `req` has type `MiniRequest`, which does not implement the `Copy` trait
34 |     let body = extract_json_body(req);
   |                                  --- value moved here
35 |     (req.path, body)
   |      ^^^^^^^^ value used here after move

error[E0507]: cannot move out of `*name_ref` which is behind a shared reference
  --> /tmp/ch51_diag.rs:40:5
   |
40 |     *name_ref
   |     ^^^^^^^^^ move occurs because `*name_ref` has type `String`, which does not implement the `Copy` trait
   |
help: consider cloning the value if the performance cost is acceptable
   |
40 -     *name_ref
40 +     name_ref.clone()
   |

error: aborting due to 6 previous errors
```

Phiên bản sửa sạch toàn bộ 5 lỗi trên theo chuẩn Rust 2024 biên dịch trơn tru không một cảnh báo:

```rust
use std::sync::{Arc, RwLock};

pub struct SafeCatalog(pub RwLock<Vec<String>>);

pub fn spawn_gateway_worker(state: Arc<SafeCatalog>) -> usize {
    std::thread::spawn(move || state.0.read().unwrap().len())
        .join()
        .unwrap()
}

pub trait DynCompatibleService: Send + Sync {
    fn handle_bytes(&self, payload: &[u8]) -> u16;
}

pub fn attach_service(svc: &dyn DynCompatibleService) -> u16 {
    svc.handle_bytes(b"{}")
}

pub struct MiniRequest {
    pub path: String,
    pub body: Vec<u8>,
}

fn extract_json_body(req: MiniRequest) -> Vec<u8> {
    req.body
}

pub fn fixed_handler(req: MiniRequest) -> (String, Vec<u8>) {
    // Đọc phần đầu trước khi bộ trích xuất thân tiêu thụ `req` (giống FromRequestParts -> FromRequest)
    let path = req.path.clone();
    let body = extract_json_body(req);
    (path, body)
}

pub fn borrow_product_name(name_ref: &str) -> &str {
    name_ref
}

pub trait IntoResponse {
    fn into_response(self) -> u16;
}

pub struct SystemError {
    pub message: String,
}

impl IntoResponse for SystemError {
    fn into_response(self) -> u16 {
        let _ = self.message;
        500
    }
}

pub fn map_error(err: SystemError) -> u16 {
    err.into_response()
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Axum biến Chữ ký Hàm thành Hợp đồng Kiểu tĩnh**: Chia bộ trích xuất thành `FromRequestParts` (chỉ mượn siêu dữ liệu `RequestParts`, đặt trước) và `FromRequest` (tiêu thụ toàn bộ `Request` bằng *move*, đứng cuối), kết hợp `IntoResponse` tách rạch ròi `400` / `415` / `422` / `404` / `405`.
2. **Tower `Service` & `Layer` Chuẩn hóa Middleware và Áp lực ngược**: Cả Axum lẫn Tonic dùng chung chuỗi bọc củ hành `Layer`; `poll_ready` kết hợp giới hạn đồng thời RAII `Drop` chặn quá tải tại biên bằng `503`/`429`/`504` trước khi tốn tài nguyên cốt lõi.
3. **Định dạng Dây Protobuf & Đóng khung gRPC 5-Byte**: Loại bỏ tên trường lặp lại nhờ khóa `(field << 3) | wire_type`, nén số nhỏ bằng *Varint LEB128* và số âm bằng *ZigZag*, bỏ qua trường lạ để tương thích phiên bản, và bắt buộc kiểm biên + giới hạn `MAX_FRAME_BYTES` trên dữ liệu mạng.
4. **Đa dồn kênh HTTP/2 & Giới hạn Tầng TCP**: Gom hàng trăm luồng RPC lên một kết nối TCP duy nhất với xen kẽ khung xóa bỏ nghẽn đầu hàng ứng dụng, nhưng vẫn chịu nghẽn đầu hàng tầng TCP khi mất gói và cần L7 proxy hoặc client-side LB để rải tải đều sang nhiều *pod*.
5. **Kiến trúc Lai (Hybrid Architecture) & Kỷ luật Đồng thời**: Giữ Axum REST/JSON ở biên ngoài cho trình duyệt/đối tác, chạy gRPC Tonic bên trong cho hiệu năng nội bộ, lan truyền hạn chót qua từng chặng và luôn nhả khóa `RwLock`/`Mutex` trước khi tuần tự hóa hoặc gọi mạng.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Mở rộng Wire Codec với Trường `created_at` & Kiểm toàn vẹn `CRC32`)**:
   Viết bộ hàm `encode_with_timestamp_crc(created_at: u64) -> Vec<u8>` và `decode_and_verify(packet: &[u8]) -> Result<u64, &'static str>` sử dụng `ProtobufWireCodec::put_varint` và `ProtobufWireCodec::get_varint` của crate `ch51` để đóng gói trường số `5` (`created_at: u64`, kiểu `Varint`), rồi tính `crc32` (đa thức IEEE `0xEDB8_8320`) nối `4` byte little-endian vào cuối gói. Kiểm chứng bằng `#[test]` rằng gói hợp lệ giải mã đúng mốc thời gian, còn gói bị đảo bất kỳ byte nào đều bị phát hiện lỗi CRC trước khi giải mã varint.
2. **Bài tập 2 (Trung bình — Xây dựng Lớp Giới hạn Tần suất `RateLimitLayer` Chuẩn `std::time::Instant`)**:
   Tự thiết kế cấu trúc `pub struct RateLimitLayer` với các trường `counters: HashMap<String, (u32, Instant)>`, `limit: u32`, `window: Duration` cùng hai phương thức `pub fn new() -> Self` (giới hạn `100` yêu cầu trong `1` giây) và `pub fn check(&mut self, ip: &str, now: Instant) -> Result<(), u16>`. Viết `#[test]` chứng minh: `100` yêu cầu đầu cùng IP trả `Ok(())`, yêu cầu thứ `101` trong cùng cửa sổ bị chặn bằng `Err(429)`, sau `1.100 ms` bộ đếm tự đặt lại, và IP khác không bị ảnh hưởng.
3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch51`: Bộ thẩm định Thông lượng & Băng thông Cổng lai `HybridGateway`)**:
   Sử dụng trực tiếp các kiểu công khai trong `code/ch51/src/main.rs` (`SharedAppState`, `VirtualClock`, `GatewayConfig`, `HybridGateway`, `HttpRequest`, `HttpMethod`, `get_product_request`, `Http2Config`), viết hàm `pub fn audit_hybrid_gateway(burst: u32, rate_limit: u32) -> (u64, u64, u64, u64, usize, usize)`:
   - Khởi tạo `HybridGateway` với `rate_limit_per_window = rate_limit`, `rate_window_ms = 1_000`, `max_concurrent_requests = 16`, đồng hồ `VirtualClock::new(2_000)`.
   - Tạo `1` sản phẩm mới qua `POST /products` từ IP `"10.9.9.8"` (kiểm tra nhận `201`), sau đó gửi `burst` yêu cầu `GET` tới sản phẩm vừa tạo từ cùng IP `"10.9.9.9"`, cộng thêm `1` yêu cầu quá hạn chót từ IP `"10.9.9.7"` (`x-deadline-ms = 1999`).
   - Trả về bộ sáu `(total, count_2xx, count_4xx, count_5xx, last_json_bytes, last_proto_bytes)` từ `gateway.metrics().snapshot()` và `gateway.last_wire_sizes()`, đồng thời viết `#[test]` khẳng định khi `burst = 5` và `rate_limit = 3`, bộ đếm đạt `(7, 4, 2, 1)` (`1 POST 201 + 3 GET 200 + 2 GET 429 + 1 GET 504`) và `last_proto_bytes < last_json_bytes`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `ProtobufWireCodec::put_varint((5 << 3) | 0, &mut body)` và `ProtobufWireCodec::put_varint(created_at, &mut body)` để tạo phần thân, sau đó nối `crc32(&body).to_le_bytes()` vào cuối. Khi giải mã, tách `4` byte cuối bằng `split_at(packet.len() - 4)`, đối chiếu `crc32(body)` trước rồi mới đọc thẻ trường `5` và giá trị `created_at` bằng `ProtobufWireCodec::get_varint`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
/// Tính tổng kiểm tra CRC32 (đa thức IEEE phản chiếu 0xEDB8_8320).
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Đóng gói trường 5 (created_at, wire type 0) bằng Varint và nối 4 byte CRC32 ở cuối.
pub fn encode_with_timestamp_crc(created_at: u64) -> Vec<u8> {
    let mut body = Vec::new();
    ProtobufWireCodec::put_key(5, WireType::Varint, &mut body);
    ProtobufWireCodec::put_varint(created_at, &mut body);
    let checksum = crc32_ieee(&body);
    body.extend_from_slice(&checksum.to_le_bytes());
    body
}

/// Kiểm tra toàn vẹn CRC32 trước khi giải mã trường 5 bằng ProtobufWireCodec.
pub fn decode_and_verify(packet: &[u8]) -> Result<u64, &'static str> {
    if packet.len() < 4 {
        return Err("gói tin ngắn hơn 4 byte CRC32");
    }
    let (body, crc_bytes) = packet.split_at(packet.len() - 4);
    let stored = u32::from_le_bytes(crc_bytes.try_into().map_err(|_| "lỗi cắt slice CRC")?);
    if crc32_ieee(body) != stored {
        return Err("CRC32 không khớp — gói tin đã bị hỏng trên đường truyền");
    }
    let mut pos = 0;
    let key = ProtobufWireCodec::get_varint(body, &mut pos)
        .map_err(|_| "không đọc được khóa trường")?;
    if (key >> 3) != 5 || (key & 0x7) != WireType::Varint as u64 {
        return Err("sai mã trường hoặc kiểu dây");
    }
    ProtobufWireCodec::get_varint(body, &mut pos)
        .map_err(|_| "không đọc được giá trị created_at")
}

#[test]
fn ex1_timestamp_and_crc_detect_corruption() {
    let packet = encode_with_timestamp_crc(1_700_000_000);
    assert_eq!(decode_and_verify(&packet), Ok(1_700_000_000));

    let mut corrupted = packet.clone();
    corrupted[1] ^= 0xFF;
    assert!(decode_and_verify(&corrupted).is_err());
    assert!(decode_and_verify(&[1, 2, 3]).is_err());
}
```

Lưu ý bảo mật quan trọng: `CRC32` phát hiện rất tốt **lỗi hỏng bit ngẫu nhiên** do nhiễu đường truyền vật lý (bắt 100% lỗi 1-bit, 2-bit và chùm lỗi tới 32-bit), nhưng **không** thay thế chữ ký mật mã. Kẻ tấn công chủ động sửa dữ liệu luôn tính lại được mã CRC mới tương ứng; muốn chống sửa đổi có chủ đích ở ranh giới mạng không tin cậy, cần TLS hoặc HMAC.
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `HashMap<String, (u32, Instant)>` lưu `(số_đếm, mốc_bắt_đầu_cửa_sổ)`. Trong `check(&mut self, ip: &str, now: Instant)`, nếu `now.duration_since(e.1) >= self.window` thì đặt lại `*e = (0, now)`, sau đó tăng `e.0 += 1` và so sánh với `self.limit`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Lớp giới hạn tần suất theo cửa sổ cố định: tối đa `limit` yêu cầu trong `window` cho mỗi IP.
pub struct RateLimitLayer {
    counters: HashMap<String, (u32, Instant)>,
    limit: u32,
    window: Duration,
}

impl Default for RateLimitLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl RateLimitLayer {
    pub fn new() -> Self {
        Self {
            counters: HashMap::new(),
            limit: 100,
            window: Duration::from_secs(1),
        }
    }

    pub fn check(&mut self, ip: &str, now: Instant) -> Result<(), u16> {
        let entry = self.counters.entry(ip.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) >= self.window {
            *entry = (0, now);
        }
        entry.0 = entry.0.saturating_add(1);
        if entry.0 > self.limit {
            Err(429)
        } else {
            Ok(())
        }
    }
}

#[test]
fn ex2_blocks_after_100_requests_per_second() {
    let mut rl = RateLimitLayer::new();
    let t0 = Instant::now();
    for _ in 0..100 {
        assert_eq!(rl.check("1.2.3.4", t0), Ok(()));
    }
    assert_eq!(rl.check("1.2.3.4", t0), Err(429));
    // Sang cửa sổ mới -> đặt lại bộ đếm
    assert_eq!(rl.check("1.2.3.4", t0 + Duration::from_millis(1100)), Ok(()));
    // IP khác không bị ảnh hưởng
    assert_eq!(rl.check("9.9.9.9", t0), Ok(()));
}
```

So với cửa sổ cố định đơn giản ở đây, trong hệ thống thực tế cần xử lý lưu lượng bùng phát mượt mà ở ranh giới giây (tránh hiện tượng 100 yêu cầu ở giây `0,99` cộng 100 yêu cầu ở giây `1,01` tạo ra `200` yêu cầu trong `20 ms`), kỹ sư thường nâng cấp lên **Cửa sổ trượt (*Sliding Window*)** hoặc **Xô token (*Token Bucket*)** như sẽ mở rộng thêm tại [Chương 59](./chuong_59.md).
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `Arc::new(SharedAppState::new())` và `Arc::new(VirtualClock::new(2_000))` để dựng `HybridGateway`. Gửi lệnh `POST /products` từ IP `"10.9.9.8"` (khác IP test *burst* để tách riêng hạn mức `rate_limit`), phân tích lấy ID `103` (hoặc dùng `state.product_count()` + ID mặc định `103`), rồi lặp `burst` lần gọi `get_product_request(103, "10.9.9.9")` và thêm `1` yêu cầu quá hạn chót tới IP `"10.9.9.7"` (`with_header("x-deadline-ms", "1999")`). Cuối cùng đọc `gateway.metrics().snapshot()` và `gateway.last_wire_sizes()`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn audit_hybrid_gateway(burst: u32, rate_limit: u32) -> (u64, u64, u64, u64, usize, usize) {
    let state = Arc::new(SharedAppState::new());
    let clock = Arc::new(VirtualClock::new(2_000));
    let config = GatewayConfig {
        rate_limit_per_window: rate_limit,
        rate_window_ms: 1_000,
        max_concurrent_requests: 16,
        http2_config: Http2Config::default(),
    };
    let gw = HybridGateway::new(state, clock, config).expect("cấu hình hợp lệ");

    // 1. Tạo mới sản phẩm #103 từ IP quản trị riêng
    let create_req = HttpRequest::new(HttpMethod::Post, "/products")
        .with_client_ip("10.9.9.8")
        .with_json_body(r#"{"name":"gRPC Router Pro","price_cents":750000,"in_stock":true}"#);
    let created = gw.handle(create_req);
    assert_eq!(created.status, 201);

    // 2. Bắn burst yêu cầu GET từ cùng IP "10.9.9.9" (vượt `rate_limit` sẽ nhận 429)
    for _ in 0..burst {
        let _ = gw.handle(get_product_request(103, "10.9.9.9"));
    }

    // 3. Gửi 1 yêu cầu quá hạn chót từ IP riêng -> 504 Gateway Timeout
    let expired = get_product_request(103, "10.9.9.7").with_header("x-deadline-ms", "1999");
    let expired_resp = gw.handle(expired);
    assert_eq!(expired_resp.status, 504);

    let (total, c2xx, c4xx, c5xx) = gw.metrics().snapshot();
    let (json_len, proto_len) = gw.last_wire_sizes();
    (total, c2xx, c4xx, c5xx, json_len, proto_len)
}

#[test]
fn ex3_hybrid_gateway_audit_verifies_limits_deadlines_and_wire_savings() {
    // 1 POST (201) + 3 GET OK (200) + 2 GET chặn (429) + 1 GET quá hạn (504) = 7 tổng
    let (total, c2xx, c4xx, c5xx, json_len, proto_len) = audit_hybrid_gateway(5, 3);
    assert_eq!((total, c2xx, c4xx, c5xx), (7, 4, 2, 1));
    assert!(proto_len > 0 && proto_len < json_len);
}
```

Bài tập hợp nhất này kiểm chứng toàn bộ hành trình của một yêu cầu qua kiến trúc lai hoàn chỉnh: từ định tuyến kiểu tĩnh, phân tầng middleware Tower (`MetricsLayer`, `RateLimitLayer`, `DeadlineLayer`), mã hóa Protobuf qua `Http2Multiplexer` tới `ProductGrpcServer` nội bộ, bảo đảm tỷ lệ tiết kiệm băng thông gRPC so với JSON cũng như phân loại chính xác thống kê `2xx`/`4xx`/`5xx`.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Diego Ongaro & John Ousterhout — *In Search of an Understandable Consensus Algorithm (Raft)* (USENIX ATC, 2014).
2. Seth Gilbert & Nancy Lynch — *Brewer's Conjecture and the Feasibility of Consistent, Available, Partition-Tolerant Web Services* (ACM SIGACT News, 2002 — Định lý CAP).
3. Luca Palmieri — *Zero To Production In Rust* (2022) & *Tokio Asynchronous Runtime Architecture* (<https://tokio.rs/tokio/tutorial>).
