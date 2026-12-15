# Chương 63: Ứng dụng Desktop & Đa nền tảng — Tauri 2.0, gpui & wgpu (Desktop & Cross-Platform Apps)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate chính `code/ch63` mô phỏng kiến trúc Elm (Model–Update–View), hàng đợi Effect và cầu nối IPC có kiểm tra năng lực **thuần `std`** chạy được cả ở CI headless; để dựng cửa sổ GUI hoặc GPU shader thật cần tích hợp `Tauri 2.0`, `gpui` hoặc `wgpu`.

## Giới thiệu & Mục tiêu học tập

Trong nhiều năm, lập trình viên muốn xây dựng một ứng dụng desktop chạy được cả trên Windows, macOS lẫn Linux thường phải đối mặt với một sự đánh đổi nghiệt ngã: hoặc viết ba mã nguồn riêng biệt bằng Swift/AppKit, C#/WPF và GTK/Qt với chi phí bảo trì nhân ba, hoặc đóng gói cả một trình duyệt Chromium kèm máy ảo Node.js qua Electron khiến một ứng dụng ghi chú đơn giản ngốn tới `150 MB` dung lượng đĩa và hàng trăm megabyte RAM ngay lúc vừa mở cửa sổ. Hệ sinh thái Rust mở ra một con đường thứ ba: **hiệu năng mã máy gốc, an toàn bộ nhớ lúc biên dịch, và khả năng dùng chung một lõi nghiệp vụ duy nhất xuyên suốt nhiều nền tảng**. Từ những ứng dụng [Tauri 2.0](https://tauri.app/) siêu nhẹ, trình soạn thảo mã tốc độ cao [Zed](https://zed.dev/) chạy trên engine [gpui](https://www.gpui.rs/) ở nhịp `120 FPS`, cho tới các phần mềm CAD, trình giả lập và game xây trên [wgpu](https://wgpu.rs/), Rust đã chứng minh vị thế vững chắc trên màn hình desktop hiện đại.

Tuy nhiên, việc đặt một giao diện web hay một khung vẽ GPU lên trên mã Rust không tự động biến ứng dụng của bạn thành sản phẩm an toàn và mượt mà. Khi đưa phần mềm ra thực tế đa hệ điều hành, ba lớp sự cố kỹ thuật nghiêm trọng nhất luôn phát sinh ngay tại ranh giới giữa **lõi trạng thái**, **hệ thống tệp chủ**, và **đường ống kết xuất phần cứng**:

1. **Leo thang Đặc quyền qua Cầu IPC & Rò rỉ Đường dẫn (*IPC Privilege Escalation & Path Traversal*)**: Trong các ứng dụng lai dùng webview như Electron hay Tauri, giao diện HTML/JS thường phải hiển thị dữ liệu do người dùng nhập, tài liệu Markdown bên ngoài hoặc tiện ích mở rộng bên thứ ba. Một lỗ hổng kịch bản chéo trang (XSS từ [Chương 57](./chuong_57.md)) trong cửa sổ xem trước nội dung không tin cậy sẽ lập tức biến thành thảm họa chiếm quyền máy trạm nếu cầu giao tiếp liên tiến trình (*Inter-Process Communication — IPC*) cho phép mọi cửa sổ gọi tự do mọi lệnh ghi tệp, hoặc nếu hàm backend chỉ kiểm tra đường dẫn ngây thơ bằng `name.contains("..")` rồi để lọt `....//`, dấu phân cách `\` của Windows, ký tự kết thúc chuỗi `\0`, tiền tố ổ đĩa `C:foo`, hay liên kết tượng trưng (*symlink*) trỏ thẳng ra tệp nhạy cảm bên ngoài thư mục ứng dụng.
2. **Nghẽn Cổ chai Bố cục & Bão Thông báo Đánh sập Khung hình `120 FPS` (*Layout Thrashing & Notification Storm*)**: Khi người dùng mở một tệp nhật ký hay mã nguồn dài `100.000` dòng, một giao diện không ảo hóa danh sách sẽ cố gắng dựng toàn bộ `100.000` phần tử DOM hoặc nút giao diện ngay trong bộ nhớ và chạy lại thuật toán bố cục mỗi khi có một dòng mới thêm vào hoặc khi người dùng cuộn chuột. Kết hợp với việc khóa cứng trạng thái chung bằng `Mutex` xuyên qua thao tác đọc ghi đĩa chậm chạp hay gọi cập nhật giao diện rời rạc nhiều lần trong cùng một khung hình, thời gian phản hồi bị đẩy vọt lên hàng chục mili-giây, vượt xa ngân sách khắt khe `8,33 ms` của màn hình `120 Hz`.
3. **Hoảng loạn Bề mặt GPU khi Thu nhỏ Cửa sổ & Lệch Tọa độ HiDPI Đa nền tảng (*Zero-Sized Swapchain Panic & DPI Coordinate Mismatch*)**: Trên hệ điều hành Windows, hành động bấm nút thu nhỏ cửa sổ (*minimize*) gửi về vòng lặp sự kiện kích thước `0 × 0` điểm ảnh; nếu lớp vỏ ứng dụng truyền thẳng cặp kích thước đó xuống `wgpu::Surface::configure`, trình điều khiển đồ họa sẽ hoảng loạn (`panic!`) và sập toàn bộ tiến trình. Đồng thời, một màn hình macOS Retina có hệ số phóng đại `2.0x`, một màn hình Windows `150%` (`1.5x`) và một màn hình Linux chuẩn (`1.0x`) quy đổi khác nhau hoàn toàn giữa đơn vị điểm ảnh logic (*logical points*) dùng cho bố cục giao diện và điểm ảnh vật lý (*physical pixels*) của bộ đệm khung hình GPU, cũng như đòi hỏi biên căn chỉnh bộ nhớ `uniform` nghiêm ngặt theo chuẩn WebGPU.

Kết nối nền tảng bộ nhớ Stack/Heap từ [Chương 05](./chuong_05.md), sở hữu và vay mượn ở [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md), kiểu tổng `enum` ở [Chương 10](./chuong_10.md), xử lý lỗi tường minh ở [Chương 11](./chuong_11.md), hàm thuần túy và `closure` `'static` ở [Chương 13](./chuong_13.md) và [Chương 15](./chuong_15.md), tách biệt Lõi Thuần túy / Vỏ Mệnh lệnh tại [Chương 20](./chuong_20.md), phát lại sự kiện từ [Chương 54](./chuong_54.md), phòng thủ hộp cát ở [Chương 57](./chuong_57.md), trạng thái chia sẻ ở [Chương 61](./chuong_61.md) và hệ phản ứng frontend tại [Chương 62](./chuong_62.md), chương này đưa bạn đi trọn vẹn qua ba trụ cột kỹ thuật của ứng dụng desktop bằng Rust 2024 (thuật ngữ chuẩn hóa tại [Bảng thuật ngữ](./GLOSSARY.md)). Toàn bộ động cơ thực hành trong crate `code/ch63/src/main.rs` được viết 100% bằng thư viện chuẩn `std` (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, chạy tất định ngoại tuyến) để bạn vừa hiểu tường tận bên trong từng tầng kiến trúc, vừa sở hữu ngay một mẫu thiết kế lõi dùng lại được cho cả Tauri 2.0, `gpui` lẫn `wgpu` trước khi bước xuống tầng nhân hệ điều hành ở [Chương 64](./chuong_64.md).

Mục tiêu học tập của chương này:
- Phân biệt kiến trúc tiến trình và mô hình bộ nhớ giữa Tauri 2.0, gpui và wgpu.
- Thiết kế lõi trạng thái thuần túy kiểu Elm kèm danh sách hiệu ứng và hoàn tác.
- Xây dựng cầu IPC Tauri 2.0 với phân quyền cửa sổ và phòng thủ duyệt đường dẫn.
- Cài đặt bộ lập lịch gom thông báo và khung nhìn ảo hóa 120 FPS kiểu gpui.
- Kiểm chứng đường ống đồ họa đa nền tảng wgpu qua HiDPI và chống bề mặt rỗng.
- Áp dụng mô hình một lõi thuần túy chạy xuyên suốt desktop, web và thiết bị di động.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm trọn sự phân công vai trò giữa ba công nghệ lớn trong chương này mà không bị rối giữa hàng loạt khái niệm WebView, IPC, Entity Arena, Shader hay Swapchain, hãy hình dung một **Tổ hợp Nhà hàng – Nhà hát & Xưởng In Ấn Tốc độ cao** vận hành với ba quy tắc an ninh và hiệu năng chặt chẽ:

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────┐
│      HÌNH TƯỢNG ĐỜI SỐNG: PHÒNG ĂN TAURI · BẢNG ĐÈN GPUI 120 FPS · SÂN KHẤU TỈ LỆ WGPU      │
├─────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                             │
│  [1] MÔ HÌNH TAURI 2.0 = PHÒNG ĂN ĐẸP · CỬA SỔ PHÁT MÓN (IPC) · BẾP KÍN (LÕI RUST)          │
│      • Phòng ăn (Webview): Trang trí bằng HTML/CSS/Svelte, nơi khách ngồi xem thực đơn.     │
│        Trong phòng ăn TUYỆT ĐỐI KHÔNG đặt dao nhọn, bếp ga hay chìa khóa kho nguyên liệu!   │
│      • Cửa sổ bếp có bảo vệ (IPC + Capabilities ACL):                                       │
│        - Bàn thường ("main") được gọi món "lưu ghi chú", nhưng vẫn bị khám phiếu gọi:       │
│          nếu phiếu ghi đường dẫn "../../kho_rieng_giam_doc" hay symlink trốn ra ngoài       │
│          hộp cát `app_data/`, bảo vệ lập tức xé phiếu!                                      │
│        - Bàn khách vãng lai ("preview_untrusted") CHỈ được xem giờ mở cửa (`system_info`),  │
│          bấm chuông gọi lệnh ghi tệp là bị từ chối ngay tại cửa sổ bếp!                     │
│                                                                                             │
│  [2] MÔ HÌNH GPUI = BẢNG HIỆU ĐÈN LED THÔNG MINH & XƯỞNG IN ẢO HÓA (120 FPS)                │
│      • Dù tòa nhà có 100.000 trang hồ sơ lưu kho, mặt kính trưng bày chỉ cao 30 dòng.       │
│        Thay vì rải cả 100.000 tờ giấy lên bàn khiến sập khung kính, thợ in chỉ lấy đúng     │
│        30 tờ nằm trong ô kính hiện tại (`VirtualViewport` O(1))!                            │
│      • Nếu quản lý bấm chuông sửa bảng giá 5 lần trong cùng 1 mili-giây (`cx.notify()`),    │
│        thợ vẽ gom cả 5 lần rung chuông thành MỘT lượt quét sơn duy nhất khi nhịp đồng hồ    │
│        120 Hz điểm (`flush_frame`).                                                         │
│                                                                                             │
│  [3] MÔ HÌNH WGPU = SÂN KHẤU ĐA QUỐC GIA VỚI BẢN VẼ TỈ LỆ ĐỒNG NHẤT (DPI & RENDER PASS)     │
│      • Đạo diễn viết kịch bản sân khấu đúng 1 lần theo kích thước logic (1280 × 800).       │
│        Khi dựng ở rạp Retina (2.0x) bản vẽ tự nhân thành 2560 × 1600 bóng đèn vật lý;       │
│        khi rạp đóng rèm thu nhỏ về 0 × 0, bộ điều phối TẠM DỪNG dựng cảnh thay vì bật       │
│        đèn vào khoảng không gây nổ cầu dao!                                                 │
│      • Kịch bản đi qua máy kiểm tra (Open/SetPipeline/Align 256B/Draw/Close) trước khi      │
│        dịch sang ngôn ngữ thợ máy từng nước: Metal (macOS), DX12 (Windows), Vulkan (Linux). │
└─────────────────────────────────────────────────────────────────────────────────────────────┘
```

Từ bức tranh ẩn dụ đó, sợi chỉ đỏ xuyên suốt toàn bộ Chương 63 trở nên minh bạch tuyệt đối:
- **Dù lớp vỏ hiển thị bên ngoài là Webview (Tauri), bảng vẽ GPU trực tiếp (`gpui`), hay đường ống đồ họa tùy biến (`wgpu`), toàn bộ "công thức nấu ăn" của phần mềm phải sống ở dạng một lõi Rust thuần túy bất biến (`Model` + `Message` + `update`)**. Lớp vỏ bên ngoài chỉ đóng vai trò người đưa tin và người thực thi tác dụng phụ sau khi đã kiểm soát an toàn tại biên.
- **Bảo mật của ứng dụng desktop hiện đại không dựa vào việc "cầu mong giao diện không có lỗi"**, mà dựa vào **cô lập tiến trình** (phòng ăn tách rời bếp) và **kiểm duyệt danh sách trắng đa tầng** tại cửa sổ IPC (phân quyền theo từng cửa sổ và chuẩn hóa đường dẫn chống thoát hộp cát).
- **Tốc độ khung hình `120 FPS` không đến từ việc cố vẽ nhanh hơn `100.000` phần tử**, mà đến từ **ảo hóa để chỉ vẽ đúng phần người dùng nhìn thấy** ($O(1)$) kết hợp **gom thông báo thay đổi theo từng nhịp đồng bộ dọc VSync**.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Giải phẫu Tiến trình Desktop: Electron vs Tauri 2.0 vs `gpui` vs `wgpu` dưới Góc nhìn Hệ điều hành & RAM

Sai lầm phổ biến nhất khi lựa chọn công nghệ desktop là nhìn các framework như những "thư viện vẽ nút bấm" giống nhau. Trên thực tế, chúng đại diện cho **bốn kiến trúc tiến trình hệ điều hành và bộ nhớ hoàn toàn khác nhau**. Lựa chọn sai kiến trúc ở ngày đầu tiên sẽ dẫn tới chi phí RAM không thể tối ưu hay thời gian xây dựng giao diện bị đội lên gấp năm lần.

```text
SO SÁNH KIẾN TRÚC TIẾN TRÌNH & ĐƯỜNG DỮ LIỆU ĐẾN MÀN HÌNH (OS & GPU TOPOLOGY)
───────────────────────────────────────────────────────────────────────────────────────────────

[A] ELECTRON (Chromium + Node.js đóng gói sẵn):
    ┌──────────────────────┐   IPC    ┌───────────────────────────────────────────────┐
    │ Main Process (Node)  │◄────────►│ Renderer Process (Nhân Blink + V8 + Skia GPU) │
    │ - Truy cập File/OS   │          │ - Đóng gói nguyên trình duyệt (~120–200 MB)   │
    └──────────────────────┘          │ - Mỗi cửa sổ tốn thêm 100+ MB RAM cho V8 heap │
                                      └───────────────────────────────────────────────┘

[B] TAURI 2.0 (Native OS WebView + Lõi Rust):
    ┌──────────────────────┐  IPC /   ┌───────────────────────────────────────────────┐
    │ Core Process (Rust)  │  ACL     │ OS Native WebView (KHÔNG đóng gói Chromium!)  │
    │ - Model/State/DB/FS  │◄────────►│ • macOS/iOS: WKWebView   • Windows: WebView2  │
    │ - Kiểm Capabilities  │  JSON /  │ • Linux: WebKitGTK       • Android: WebView   │
    │ - Dung lượng ~3-10MB │  Channel │   (RAM chia sẻ với HĐH, cô lập hộp cát OS)    │
    └──────────────────────┘          └───────────────────────────────────────────────┘

[C] GPUI (Zed Editor — Giao diện Native Vẽ Trực tiếp Bằng GPU, 100% Rust):
    ┌─────────────────────────────────────────────────────────────────────────────────┐
    │ Một Tiến Trình Rust Duy Nhất (Không HTML, Không CSS Engine, Không JavaScript!)  │
    │  Entity Arena ──(cx.notify())──► Layout Flexbox (Taffy) ──► Glyph/Quad Atlas    │
    │  (Trạng thái giữ lại)            (Dựng cây tức thời)         │                  │
    │                                                              ▼                  │
    │  Renderer riêng trên từng HĐH: Metal (macOS) │ DirectX (Windows) │ Blade/Vulkan │
    └─────────────────────────────────────────────────────────────────────────────────┘

[D] WGPU (Đồ họa Cấp Thấp Chuẩn WebGPU Đa Nền Tảng):
    ┌──────────────────────────────────────────────────────────────────────────────────┐
    │ Mã Shader WGSL + CommandEncoder (Rust) ──► Bộ kiểm chứng chuẩn WebGPU            │
    │                                                │                                 │
    │   ┌────────────────────┬───────────────────────┼────────────────────┬─────────┐  │
    │   ▼                    ▼                       ▼                    ▼         ▼  │
    │ Metal (Apple)      Vulkan (Linux/Win/And)   DX12 (Windows)       OpenGL   WebGPU │
    └──────────────────────────────────────────────────────────────────────────────────┘
```

Nhìn vào sơ đồ bốn tầng trên, ta rút ra được **bản chất kỹ thuật và chi phí phần cứng** của từng lựa chọn:

1. **Tauri 2.0 — Đánh đổi Tối ưu Dung lượng & Hệ sinh thái Web**:
   - **Cơ chế hoạt động**: Thay vì nhét cả nhân trình duyệt Chromium (`~120 MB`) vào từng ứng dụng như Electron, Tauri sử dụng thư viện `wry` (kết hợp `tao` quản lý vòng lặp cửa sổ hệ điều hành) để mở trực tiếp bộ máy kết xuất web có sẵn trên máy người dùng: `WKWebView` trên macOS/iOS, `WebView2` (nhân Edge) trên Windows, và `WebKitGTK` trên Linux. Lõi nghiệp vụ, xử lý tệp, mạng và cơ sở dữ liệu viết bằng Rust chạy ở một ngữ cảnh tách biệt và kết nối với webview qua **cầu IPC** (*tao/wry custom protocol* hoặc kênh truyền nhị phân). Nhờ không đóng gói V8/Blink, một bộ cài Tauri thường chỉ nặng từ **`3` đến `10 MB`** và tiêu thụ RAM nhàn rỗi nhẹ hơn đáng kể.
   - **Điểm mạnh của Tauri 2.0**: Hỗ trợ cả **di động (iOS và Android)** từ chung một dự án nhờ kiến trúc cổng khởi chạy `#[cfg_attr(mobile, tauri::mobile_entry_point)]`, cho phép đội ngũ web dùng lại nguyên vẹn React, Svelte 5, Vue, Tailwind CSS hoặc Leptos WASM ([Chương 62](./chuong_62.md)) cho tầng giao diện.
   - **Chi phí phải trả**: Giao diện vẫn phụ thuộc bộ máy WebView của từng hệ điều hành (đôi khi có sai biệt nhỏ về CSS/font giữa WebKitGTK trên Linux và WebView2 trên Windows), và mọi dữ liệu đi qua lại giữa Rust và JS phải trả chi phí tuần tự hóa (JSON hoặc `tauri::ipc::Channel` cho luồng byte nhị phân lớn).

2. **`gpui` — Kiến trúc Lai giữa Trạng thái Giữ lại (*Retained State*) và Cây Phần tử Tức thời (*Immediate View*) trên GPU**:
   - **Hiểu lầm phổ biến cần đính chính ngay**: Nhiều tài liệu ngoài mạng nhầm tưởng `gpui` (thư viện GUI đứng sau trình soạn thảo mã Zed) được xây dựng phía trên `wgpu`. Trên thực tế, **`gpui` không dùng `wgpu`**! Đội ngũ Zed viết hẳn các backend kết xuất riêng biệt trực tiếp trên API đồ họa bản địa của từng hệ điều hành: **Metal** trên macOS, **DirectX** trên Windows, và thư viện **Blade** (chạy trên Vulkan) cho Linux, để cắt bỏ mọi tầng trừu tượng dư thừa khi xử lý hàng triệu ký tự và hình khối ở tốc độ `120 FPS` (`8,33 ms` mỗi khung hình).
   - **Cách hoạt động**: `gpui` không có DOM, không có trình phân tích HTML/CSS và không có cầu JS. Toàn bộ giao diện được mô tả ngay bằng Rust theo cú pháp kiểu chuỗi phương thức (*fluent builder*) gắn liền hệ thống bố cục Flexbox (thư viện `taffy`). Văn bản được raster hóa một lần thành các mảnh ảnh ký tự trong **bộ đệm hình ảnh ký tự trên GPU (*glyph texture atlas*)**, nên khi cuộn tệp `100.000` dòng, GPU chỉ việc vẽ hàng loạt các hình chữ nhật có tọa độ UV trỏ vào atlas trong **một vài lệnh vẽ (*instanced draw calls*)**, gần như không tiêu tốn CPU.
   - **Chi phí phải trả**: Bạn tự làm phần lớn các thành phần giao diện phức tạp hoặc dùng các bộ widget cộng đồng non trẻ hơn hệ sinh thái web, và cần tuân thủ chặt chẽ vòng đời `Entity` + `cx.notify()`.

3. **`wgpu` — Chuẩn Đồ họa WebGPU Phổ quát cho Toàn bộ Thiết bị**:
   - **Vai trò cốt lõi**: Nếu `gpui` là một khung ứng dụng UI hoàn chỉnh (chữ viết, flexbox, sự kiện chuột/bàn phím), thì `wgpu` là **lớp trừu tượng GPU cấp thấp** hiện thực đặc tả chuẩn **WebGPU** bằng Rust an toàn. Từ một mã nguồn Rust + ngôn ngữ đổ bóng **WGSL**, `wgpu` biên dịch xuống `Metal`, `Vulkan`, `DirectX 12`, `OpenGL/GLES` trên máy tính/di động, và thậm chí chạy trực tiếp trên trình duyệt qua WebGPU hoặc WebGL2. Đây là nền tảng của engine game **Bevy** ([Chương 68](./chuong_68.md)), engine đồ họa WebGPU của trình duyệt Firefox, và các công cụ trực quan hóa dữ liệu khoa học hay CAD cần quyền kiểm soát tuyệt đối từng bộ đệm đỉnh (*vertex buffer*), bộ đệm hằng số (*uniform*) và *compute shader*.

---

### 2. Kiến trúc Elm (*TEA*), Quyền sở hữu `Model::update`, `Mutex` & Lịch sử Hoàn tác

Dù bạn chọn Tauri 2.0, `gpui` hay `wgpu`, kẻ thù số một của ứng dụng có giao diện đồ họa luôn là **trạng thái đột biến phân tán (*scattered mutable state*)**: nút bấm A tự ý sửa danh sách công việc, bộ lọc B lưu riêng một bản sao bộ đếm chưa đồng bộ, và luồng nền C ghi đè trực tiếp vào biến chung khi màn hình đang vẽ dở. Kết quả là giao diện hiển thị dữ liệu cũ lệch pha hoặc gây bế tắc khóa dữ liệu.

**Kiến trúc Elm (*The Elm Architecture — TEA*)** — nền tảng tư tưởng của Elm, Redux, thư viện GUI Rust [Iced](https://iced.rs/) và lõi thực hành của Chương 63 — giải quyết triệt để vấn đề này bằng **vòng lặp dữ liệu một chiều (*Unidirectional Data Flow*)** đặt trên ba quy tắc sắt:

1. **Một Nguồn Chân Lý Duy nhất (*Single Source of Truth*)**: Toàn bộ trạng thái nghiệp vụ của ứng dụng nằm tập trung bên trong một cấu trúc `Model` duy nhất (gồm `tasks: Vec<Task>`, `filter: Filter`, `next_id: u64`). Giao diện không bao giờ tự giữ bản sao trạng thái riêng; hàm hiển thị (`Model::visible(&self)`) chỉ là phép chiếu dẫn xuất thuần túy từ `Model`.
2. **Mọi Thay đổi Đều Là Giá trị Tường minh (`Message` Enum)**: Không tồn tại các lời gọi sửa ngầm. Mọi thao tác từ người dùng hay sự kiện hệ thống phải được đóng gói thành một biến thể của kiểu tổng `enum Message` (`AddTask`, `Toggle`, `Remove`, `SetFilter`, `ClearCompleted`), tận dụng khả năng kiểm tra vét cạn của Rust ([Chương 10](./chuong_10.md)).
3. **Hàm Chuyển đổi Thuần túy Kèm Ý định Hiệu ứng (`update_with_effects`)**: Thay vì để hàm `update` tự gọi hệ thống tệp hay mạng (vi phạm minh bạch tham chiếu ở [Chương 13](./chuong_13.md)), `Model::update_with_effects(mut self, msg: Message) -> (Self, Vec<Effect>)` nhận quyền sở hữu `Model` hiện tại và một `Message`, tính toán trạng thái mới hoàn toàn trên RAM, rồi trả ra cặp `(Model mới, Vec<Effect>)`. Các `Effect` (`PersistSnapshot`, `NotifyStatus`, `AuditAction`) chỉ là **dữ liệu thuần mô tả ý định tác dụng phụ**; lớp vỏ nền tảng bên ngoài (Tauri command, vòng lặp `gpui`, hay `DesktopAppShell`) mới là bên kiểm tra và thực thi các hiệu ứng đó.

Hãy quan sát cách hệ thống sở hữu và quy tắc vay mượn **`R / W / O`** của Rust bảo vệ mô hình này trong hai bối cảnh thực tế: **di chuyển giá trị thuần túy (`update`)** và **chia sẻ qua `Mutex<Model>` trong Tauri backend**!

```text
AQUASCOPE PERMISSION TRACE (R / W / O): SỞ HỮU `Model::update` VS KỶ LUẬT `Mutex<Model>`
───────────────────────────────────────────────────────────────────────────────────────────────

[1] GỌI `update` THUẦN TÚY (Di chuyển giá trị — Zero Half-Updated State):
    let m0 = Model::new();                         // m0: [ R  W  O ]
    let (m1, effs) = m0.update_with_effects(msg);  // m0 BỊ DI CHUYỂN (Move) vào `mut self`!
                                                   // m0 mất quyền [ -  -  - ] ngay tại dòng này.
                                                   // Nếu logic bên trong hoảng loạn (panic!) giữa chừng,
                                                   // KHÔNG AI còn nhìn thấy `m0` ở trạng thái rách dở!
    // m1: [ R  W  O ], effs: [ R  W  O ]

[2] LƯU LỊCH SỬ UNDO/REDO CÓ GIỚI HẠN (`HistoryStore`):
    states: VecDeque<Model>   [ M0,  M1,  M2 ]  (cursor = 2)
    dispatch(msg):
      ├── clone `states[cursor]` -> truyền vào `update_with_effects(msg)`
      ├── Nếu `next == *current()` (no-op như AddTask("   ") hoặc Toggle(999)):
      │     ► BỎ QUA push! Không làm rác ngăn xếp Undo.
      └── Nếu khác:
            ► Cắt đuôi Redo cũ (`cursor + 1 .. len`)
            ► Đẩy `next` vào cuối; nếu vượt `max_snapshots` -> pop_front() giữ RAM hằng số!

[3] KỶ LUẬT KHÓA `Mutex<Model>` TRONG TAURI COMMAND (Chống Treo Giao Diện):
    ┌─ Scope khóa ngắn (CHỈ giữ Mutex trên RAM!) ──────────────────────┐
    │  let (wire, effs) = {                                            │
    │      let mut guard = state.lock()?;       // Lấy khóa            │
    │      let (next, effs) = guard.clone().update_with_effects(msg);  │
    │      *guard = next;                                              │
    │      (guard.to_wire_lines(), effs)                               │
    │  }; ◄── `guard` bị DROP ngay tại dấu ngoặc này! Khóa đã MỞ!      │
    └──────────────────────────────────────────────────────────────────┘
    ▼ Thực thi I/O chậm (ghi đĩa/gọi HTTP/IPC) NGOÀI vùng khóa Mutex!
    bridge.invoke_from("main", "save_file", ...);  // Luồng UI khác không bao giờ bị treo chờ đĩa!
```

Tính tất định của hàm `update` thuần túy mang lại ba năng lực phi thường gần như miễn phí cho ứng dụng desktop:
- **Undo/Redo không lỗi trạng thái**: Nhờ mỗi trạng thái trong `HistoryStore` là một ảnh chụp `Model` hoàn chỉnh (hoặc chuỗi `Message` đã lưu trong `journal`), thao tác hoàn tác chỉ đơn giản là lùi chỉ mục `cursor -= 1`, còn làm lại là `cursor += 1`. Khi người dùng nhấn `Undo` rồi thực hiện một hành động mới, toàn bộ nhánh tương lai cũ phía sau `cursor` được cắt sạch trước khi thêm trạng thái mới, bảo toàn chặt chẽ tính nhất quán của cây lịch sử. Để tránh rò rỉ bộ nhớ nếu ứng dụng chạy cả tuần với hàng chục nghìn thao tác, `HistoryStore` dùng `VecDeque<Model>` có trần `max_snapshots`, giải phóng các ảnh chụp quá cũ ở đầu hàng đợi trong khi vẫn giữ lại nhật ký `journal` hoặc thực hiện kỹ thuật chia sẻ cấu trúc (`Arc<Vec<Task>>`) khi dữ liệu lớn.
- **Phát lại sự kiện (*Event Sourcing & Crash Replay*)**: Như đã chứng minh ở [Chương 54](./chuong_54.md), lưu lại chuỗi `Vec<Message>` và chạy `Model::replay(&journal)` luôn tái tạo lại **chính xác từng bit** trạng thái cuối cùng trên bất kỳ hệ điều hành nào. Khi người dùng báo lỗi chỉ xuất hiện sau 30 lần bấm nút kỳ quặc, bạn chỉ cần thu thập file nhật ký `Message` đó và đưa thẳng vào một bài kiểm thử đơn vị `#[test]` để tái lập lỗi 100% trong vòng một mili-giây.
- **Kiểm thử logic nghiệp vụ không cần khởi chạy cửa sổ hay GPU**: Vì `Model` và `HistoryStore` không dính một dòng mã nào của WebView, GTK, Win32 hay Metal, toàn bộ quy trình nghiệp vụ được kiểm thử tức thời trong CI bằng `cargo test` thuần túy ([Chương 55](./chuong_55.md)).

> **Lưu ý về giải tuần tự hóa `Model::to_wire_lines` & `from_wire_lines`**: Khi lõi thuần túy xuất ảnh chụp trạng thái sang lớp vỏ để lưu xuống đĩa hoặc truyền qua cầu IPC, định dạng truyền tải luôn là dữ liệu thô có thể bị hỏng do cúp điện hoặc bị sửa đổi. Hàm `Model::from_wire_lines` trong `ch63` áp dụng nguyên tắc *Parse, don't validate* ([Chương 20](./chuong_20.md)): không chỉ giải mã ký tự thoát (`\p`, `\n`, `\\`) một cách không mất mát dữ liệu, mà còn **ép lại toàn bộ bất biến miền** ngay khi đọc (từ chối ID trùng lặp, từ chối `id >= next_id` vốn có thể gây ghi đè ID mới về sau, và từ chối tiêu đề rỗng).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử bạn đang viết lệnh Tauri `#[tauri::command] async fn add_and_backup(title: String, state: tauri::State<'_, Mutex<Model>>)` có nhiệm vụ cập nhật `Model` thêm công việc mới, sau đó gọi mạng HTTP tải bản sao lưu lên máy chủ mất `2.000 ms`, rồi mới trả kết quả về giao diện. Một lập trình viên viết như sau:

```rust,ignore
let mut guard = state.lock().unwrap();
*guard = guard.clone().update(Message::AddTask(title));
let snapshot = guard.to_wire_lines();
http_client.post_backup(&snapshot).await?; // mất 2.000 ms!
Ok(guard.pending_count())
```

Hãy chỉ ra **hai lỗi nghiêm trọng** (một về biên dịch `async`/mượn luồng, một về kiến trúc đồng thời) và giải thích cách viết chuẩn theo Kiến trúc Elm kèm `Effect`.

- **Phân tích**:
  1. **Lỗi giữ `std::sync::MutexGuard` xuyên qua điểm `.await` (`!Send`)**: Kiểu `std::sync::MutexGuard<'_, Model>` không triển khai `Send` vì trên nhiều hệ điều hành, luồng mở khóa (`unlock`) phải trùng với luồng đã khóa (`lock`), trong khi tác vụ `async` trên Tokio có thể bị di chuyển sang luồng worker khác sau khi thức dậy từ `.await`! Trình biên dịch sẽ từ chối ngay lỗi `future cannot be sent between threads safely` (hoặc nếu dùng `tokio::sync::Mutex` thì biên dịch được nhưng vẫn dính lỗi kiến trúc số 2!).
  2. **Lỗi tắc nghẽn toàn bộ giao diện (`Lock-Held-Across-I/O`)**: Dù có đổi sang `tokio::sync::Mutex`, việc giữ khóa suốt `2.000 ms` chờ mạng HTTP khiến mọi lệnh IPC khác từ giao diện (`Toggle`, `SetFilter`, `visible`) bị treo cứng `2` giây không phản hồi!
  3. **Cách sửa chuẩn**: Thu hẹp phạm vi khóa vào một khối `{ ... }` chỉ xử lý thuần túy trên RAM: gọi `update_with_effects`, trích xuất `snapshot = next.to_wire_lines()`, `pending = next.pending_count()`, rồi **nhả hoàn toàn `guard` trước khi gọi mạng** (`drop(guard)` hoặc thoát khối `{ ... }`). Nếu người dùng sửa đổi `Model` trong lúc bản sao lưu đang bay trên mạng, `Model` vẫn hoạt động trơn tru không giật đứng!
</details>

---

### 3. Cầu IPC Tauri 2.0 như Một Ranh giới Tin cậy (*Trust Boundary*), Capabilities ACL & Phòng thủ Path Traversal Đa tầng

Trong kiến trúc web truyền thống ([Chương 61](./chuong_61.md)), máy chủ web mặc định coi mọi dữ liệu gửi từ trình duyệt khách là **không đáng tin cậy**. Sang ứng dụng desktop bằng Tauri, lập trình viên rất hay rơi vào ảo giác an toàn: *"Đây là phần mềm chạy trên máy của chính người dùng, giao diện HTML/JS cũng do chính tôi biên dịch vào gói cài đặt, vậy nên tôi có thể tin tưởng mọi tham số từ `invoke()`!"*

Ảo giác này sụp đổ ngay lập tức khi ứng dụng của bạn rơi vào một trong ba kịch bản thực chiến:
- Giao diện web hiển thị nội dung lấy từ bên ngoài (tài liệu Markdown, email HTML, ghi chú đồng bộ từ máy chủ, trang tin tức, thư viện npm bên thứ ba bị chèn mã độc chuỗi cung ứng), mở đường cho mã JavaScript lạ thực thi ngay trong WebView.
- Ứng dụng mở nhiều cửa sổ hoặc iframe phụ trợ (như cửa sổ `"preview_untrusted"` hiển thị báo cáo ngoài hoặc cửa sổ cài đặt mở liên kết ngoài) không cần quyền đọc/ghi hệ thống tệp như cửa sổ `"main"`.
- Tệp HTML tĩnh không nằm trong tay kẻ tấn công, nhưng đầu vào của người dùng hoặc tham số URL chứa payload độc được JS truyền thẳng vào tên tệp khi gọi `invoke("save_file", { name })`.

Vì vậy, nguyên tắc vàng của Tauri 2.0 là xem **toàn bộ quá trình WebView như một vùng không tin cậy** và coi **cầu IPC là Ranh giới Tin cậy (*Trust Boundary*) duy nhất**. Tại cửa ngõ IPC của `ch63::ipc`, mọi lời gọi đi qua **bốn lớp kiểm duyệt tuần tự bắt buộc**:

```text
LUỒNG KIỂM DUYỆT ĐA TẦNG TẠI CẦU IPC TAURI 2.0 (`IpcBridge::invoke_from`)
───────────────────────────────────────────────────────────────────────────────────────────────

Frontend WebView (Vùng Không Tin Cậy)
  │  invoke_from(window_id, command_name, args)
  ▼
[Lớp 1: Guard Kích thước Tải trọng (`max_arg_bytes`)]
  ├─ Tổng byte khóa + giá trị vượt ngưỡng? ──► TỪ CHỐI NGAY (Chống DoS / OOM qua IPC!)
  ▼
[Lớp 2: Danh sách Trắng Lệnh (`commands` Allowlist)]
  ├─ Lệnh không tồn tại trong bộ đăng ký? ────► TỪ CHỐI + Ghi `IpcAuditEntry`
  ▼
[Lớp 3: Phân quyền theo Cửa sổ (`Capabilities ACL` — Mới ở Tauri 2.0)]
  ├─ Cửa sổ gọi có `cmd.required_capability()` không?
  │   • "main"              -> có [ReadSystemInfo, ReadAppFile, WriteAppFile, ListAppFiles]
  │   • "preview_untrusted" -> chỉ có [ReadSystemInfo] ──► CHẶN `save_file`, `read_file`!
  ▼
[Lớp 4: Hộp cát Đường dẫn & Hệ thống Tệp (`safe_relative_path` + `AppFs`)]
  ├─ Bước 4a (Từ vựng đa nền tảng):
  │    • Chặn rỗng, `\`, `\0`, `/` đầu, `.`, `..`, và ký tự `:` (chặn `C:foo` trên mọi HĐH!)
  │    • Chỉ chấp nhận chuỗi các đoạn `Component::Normal` qua `Path::components()`
  ├─ Bước 4b (Chuẩn hóa Symlink & Biên chứa):
  │    • Lần theo tối đa 8 bước symlink; chặn symlink trỏ ra ngoài hộp cát hoặc tạo vòng lặp
  │    • Kiểm tra đường dẫn cuối cùng bắt đầu bằng `"app_data/"` (tránh lỗi tiền tố anh em)
  └─ Bước 4c (Hạn mức Lưu trữ):
       • Kiểm tra `max_file_bytes` và `max_total_bytes` ──► Thực thi & trả `CommandResult`
```

Hãy phân tích thật sâu **Lớp 4 (Phòng thủ Path Traversal & Symlink)**, nơi ngay cả các kỹ sư giàu kinh nghiệm cũng dễ mắc lỗi tinh vi:

1. **Vì sao kiểm tra chuỗi kiểu `if name.contains("..")` luôn thất bại?**
   Như ta đã giải phẫu ở [Chương 57](./chuong_57.md), kẻ tấn công có hàng loạt cách vượt qua bộ lọc chuỗi ngây thơ:
   - Chèn `\` trên Windows hoặc hỗn hợp `..\../etc/passwd`.
   - Chèn byte `NUL` (`"note.txt\0/../../etc/passwd"`) khiến tầng Rust tưởng phần mở rộng là `.txt` còn hàm C của hệ điều hành cắt cụt chuỗi ngay tại `\0`.
   - Dùng đường dẫn tuyệt đối (`/etc/shadow`) hoặc tiền tố ổ đĩa Windows dạng tương đối (`C:secret.txt` — trỏ vào thư mục làm việc hiện hành của ổ `C:` chứ không phải thư mục gốc!). Chú ý một bẫy đa nền tảng rất hiểm hóc của thư viện chuẩn `std::path::Path`: trên Windows, `Path::new("C:foo").components()` tách `C:` thành `Component::Prefix`, nhưng khi chạy kiểm thử trên Linux hoặc macOS, `Path::new("C:foo").components()` lại phân tích toàn bộ `"C:foo"` thành một `Component::Normal` vô hại! Vì vậy, hàm `safe_relative_path` trong `code/ch63/src/main.rs` chủ động từ chối bất kỳ đoạn nào chứa dấu hai chấm `:` hoặc gạch chéo ngược `\` **trên mọi hệ điều hành**, bảo đảm hành vi an ninh đồng nhất giữa macOS, Linux và Windows.
   - Cuối cùng, `safe_relative_path` chỉ chấp nhận `Component::Normal` (từ chối cả `RootDir`, `Prefix`, `ParentDir`, `CurDir`) và vẫn chuẩn hóa êm đẹp các dạng vô hại như `"a//b"` hay `"a/b/"` thành `PathBuf("a/b")`.

2. **Vì sao `Path::components()` đơn thuần vẫn chưa đủ nếu có Symlink hoặc Tiền tố Anh em?**
   Giả sử bên trong thư mục hộp cát `app_data/` tồn tại một liên kết tượng trưng tên là `escape` trỏ tới `../../etc/passwd` hoặc `/etc/shadow`. Khi hàm `safe_relative_path("escape")` kiểm tra đường dẫn đầu vào ở mức từ vựng, nó chỉ thấy đúng một đoạn `Component::Normal("escape")` và cho phép đi qua! Chỉ khi hệ điều hành thực sự mở tệp đó, nhân hệ điều hành mới lần theo liên kết ra ngoài hộp cát. Do đó, `AppFs::resolve_contained` trong `ch63` mô phỏng chuẩn xác cơ chế phòng thủ sản xuất (`std::fs::canonicalize` trên đĩa thật): giải quyết mọi bước liên kết tượng trưng (kèm giới hạn vòng lặp tối đa `8` bước chống DoS), chạy lại `safe_relative_path` trên từng đích symlink, và đối chiếu tiền tố chứa có dấu phân cách `"app_data/"` (tránh bẫy tiền tố anh em nơi `"/app_data_secret/key".starts_with("/app_data")` trả về `true` sai lầm!).

3. **Tauri 2.0 Capabilities ACL & Streaming `Channel` cho Dữ liệu Lớn**:
   Trong Tauri 1.x, cấu hình `allowlist` áp dụng chung cho mọi cửa sổ; nếu một cửa sổ phụ cần hiển thị tài liệu HTML ngoài, nó vô tình kế thừa quyền gọi các plugin mạnh của cửa sổ chính. **Tauri 2.0** khắc phục triệt để lỗ hổng này bằng hệ thống **Capabilities** khai báo theo từng cửa sổ/webview cụ thể (ví dụ `src-tauri/capabilities/default.json` chỉ cấp quyền cho `"main"`, tách biệt hoàn toàn với `"preview_untrusted"`). Ngoài ra, khi cần truyền tải lượng lớn dữ liệu nhị phân (ví dụ tiến trình giải nén tệp `100 MB`, luồng âm thanh, hay khung ảnh) qua lại giữa Rust và JS, Tauri 2 cung cấp **`tauri::ipc::Channel`** và **`tauri::ipc::Response`** truyền dữ liệu dạng nhị phân trực tiếp thay vì ép tuần tự hóa qua chuỗi JSON chậm chạp — tương tự cơ chế gom lô nhị phân ở [Chương 62](./chuong_62.md).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một lập trình viên viết cầu IPC xử lý lệnh `read_file` cho cửa sổ phụ `"plugin_view"` bằng hai kiểm tra sau:
1. Kiểm tra đường dẫn bằng `if path.starts_with('/') || path.contains("..") { return Err(...); }`.
2. Đọc nội dung tệp tại `std::fs::canonicalize(app_dir.join(path))`, sau đó kiểm tra `canonical.to_string_lossy().starts_with(&app_dir_str)` (với `app_dir_str = "/var/app_data"`).

Hãy chỉ ra **ba lỗ hổng bảo mật** còn sót lại trong thiết kế trên và cách `ch63::ipc` khắc phục từng lỗ hổng.

- **Phân tích**:
  1. **Lỗ hổng Đường dẫn NUL / Windows Backslash / Ổ đĩa `C:`**: Kiểm tra `starts_with('/')` và `contains("..")` bỏ lọt `C:\Windows\win.ini` hay `C:secret.txt` trên Windows, cũng như các đường dẫn mang ký tự `\0` gây cắt chuỗi ở lời gọi hệ thống C. `safe_relative_path` chặn từ gốc bằng từ chối `\`, `\0`, `:`, và duyệt `Path::components()` chỉ nhận `Component::Normal`.
  2. **Lỗ hổng Tiền tố Thư mục Anh em (*Sibling Prefix Bypass*)**: Vì `app_dir_str = "/var/app_data"` không có dấu `/` ở cuối, nếu trên máy có thư mục `/var/app_data_backup/secret.txt` (hoặc symlink trỏ sang đó), phép kiểm tra chuỗi `.starts_with("/var/app_data")` sẽ trả về **`true`** dù tệp nằm ngoài hoàn toàn thư mục hộp cát! (Khi dùng `std::path::Path::starts_with`, Rust so sánh theo `Component` nên an toàn; khi làm việc trên chuỗi POSIX như `AppFs`, bắt buộc kiểm tra tiền tố có dấu phân cách `"app_data/"`.)
  3. **Thiếu Phân quyền Cửa sổ (`Capabilities ACL`) & Rò rỉ Thông tin Lỗi**: Nếu cửa sổ phụ `"plugin_view"` bị XSS mà không bị giới hạn danh sách `Capability` ở tầng `IpcBridge::invoke_from`, nó vẫn gọi được lệnh đọc hoặc ghi tệp dành riêng cho `"main"`. Ngoài ra, việc kiểm tra `Capability` phải chạy **trước** thao tác đĩa để cửa sổ không có quyền không thể dò sự tồn tại của tệp dựa trên thông báo lỗi khác nhau.
</details>

---

### 4. Kiến trúc Giao diện GPU Native (`gpui`) — Entity Arena, Gom Thông báo `cx.notify()` & Ảo hóa Khung nhìn $O(1)$

Nếu Tauri 2.0 ưu tiên tốc độ phát triển giao diện web trên nền WebView, thì **`gpui`** sinh ra cho bài toán khắc nghiệt nhất của ứng dụng desktop: **làm thế nào để một trình soạn thảo mã hay bảng dữ liệu khổng lồ phản hồi mọi thao tác gõ phím và cuộn chuột dưới ngưỡng `8,33 ms` (`120 FPS`) mà không cần rác hóa Heap như Virtual DOM hay kéo theo bộ máy trình duyệt?**

Bí mật nằm ở ba trụ cột kỹ thuật mà mô-đun `gpui_sim` trong `code/ch63/src/main.rs` mô phỏng trực tiếp:

```text
CHU TRÌNH KHUNG HÌNH 120 FPS TRONG GPUI (`GpuiScheduler` & `VirtualViewport`)
───────────────────────────────────────────────────────────────────────────────────────────────

 [1] Pha Sự kiện & Đột biến Thực thể (Trên luồng UI duy nhất, không dùng Mutex/Rc<RefCell>!)
     Gõ phím 'a' ─► app.notify(editor) ──► slot.dirty: false -> true  (notifications_received: 1)
     Auto-format ─► app.notify(editor) ──► slot.dirty ĐÃ là true!     (coalesced! Không vẽ đúp!)
     Cập nhật LSP─► app.notify(editor) ──► slot.dirty ĐÃ là true!     (coalesced!)
                                           ▲
     (Thanh bên `sidebar` KHÔNG gọi notify -> `dirty == false`, ĐƯỢC BỎ QUA HOÀN TOÀN!)

 [2] Pha Đồng bộ Khung hình VSync (`flush_frame()` — Ngân sách 120 FPS <= 8.333 µs):
     • Duyệt các Entity có `dirty == true` -> chạy `Render::render(&mut self, window, cx)`:
         - Nếu là danh sách 100.000 dòng:
           `VirtualViewport::visible_range(scroll_offset_px)` tính toán $O(1)$:
              first = floor(clamped_scroll / row_height)
              count = ceil(viewport_height / row_height)
              range = (first - overscan) .. (first + count + overscan)
           ► Chỉ dựng ĐÚNG ~30–36 phần tử thay vì 100.000 phần tử!
     • Đặt lại `slot.dirty = false`, đẩy cây phần tử phẳng qua `compute_layout()` (Taffy) -> `paint()`
     • Đóng gói trực tiếp các hình chữ nhật (quad) & tọa độ Glyph Atlas gửi cho GPU (Metal/DX12/Blade)!
```

Hãy đi sâu vào ba cơ chế khiến `gpui` đạt hiệu năng khác biệt vượt trội:

1. **Quản trị Thực thể Tập trung kiểu Arena thay cho Mạng nhện `Rc<RefCell<T>>`**:
   Ở [Chương 62](./chuong_62.md), ta thấy cách lập trình giao diện dùng `Rc<RefCell<T>>` rất dễ dính hai lỗi: **hoảng loạn mượn chồng `BorrowMutError`** khi một hàm gọi lại sửa chính dữ liệu đang bị mượn, và **rò rỉ chu trình `Rc`** nếu quên gọi `dispose()`. `gpui` chọn thiết kế sạch hơn hẳn cho Rust bản địa: toàn bộ các trạng thái thành phần giao diện (*Entities*, trước đây tách làm `Model` và `View`) được lưu tập trung trong một **bộ quản lý sở hữu duy nhất (`App` context)**, và người lập trình chỉ cầm trên tay **tay cầm định danh nhẹ (`Entity<T>` — bản chất là chỉ số + bộ đếm tham chiếu tới slot trong arena)**. Khi muốn đọc hoặc sửa một entity, bạn mượn tạm quyền truy cập độc quyền thông qua `cx` (`entity.update(cx, |this, cx| { ... })`), nhờ vậy Borrow Checker kiểm soát tĩnh hoặc tuần tự rõ ràng, không bao giờ xảy ra đụng độ mượn âm thầm giữa hai callback lồng nhau nếu tuân thủ kỷ luật truyền `cx`.

2. **Gom Thông báo Đánh dấu Bẩn (*Dirty-Flag Coalescing*)**:
   Trong một nhịp xử lý sự kiện (ví dụ vừa gõ một ký tự, vừa cập nhật con trỏ, vừa nhận kết quả kiểm tra cú pháp), nhiều đoạn mã khác nhau cùng gọi `cx.notify()` lên cùng một view soạn thảo. Nếu mỗi lần `notify()` lại dựng lại giao diện và vẽ GPU ngay lập tức, CPU và GPU sẽ bị dội bom vẽ lặp vô ích (*redraw storm*). Trong `GpuiScheduler::notify`, nếu thực thể đang ở trạng thái sạch (`dirty == false`), nó chuyển thành bẩn (`true`); ngược lại mọi cuộc gọi `notify()` kế tiếp trước nhịp VSync đều được **gộp lại (*coalesced*)**, bảo đảm mỗi thực thể chỉ gọi `render()` tối đa **đúng `1` lần trong một khung hình**, và những thực thể không bị đánh dấu bẩn (như thanh công cụ hay cây thư mục đứng yên) tốn **`0` micro-giây** vẽ lại!

3. **Ảo hóa Khung nhìn $O(1)$ (`VirtualViewport`) & Ngân sách `8,33 ms`**:
   Một màn hình chuẩn cao `720 px` với mỗi dòng văn bản cao `24 px` chỉ chứa được tối đa `30` dòng tại một thời điểm (cộng thêm vài dòng đệm `overscan` trên/dưới để cuộn mượt không chớp trắng). Dù tệp tin có `100` dòng hay `10.000.000` dòng, hàm `VirtualViewport::visible_range` trong `ch63` chỉ thực hiện đúng vài phép chia và cộng nguyên bão hòa (*saturating arithmetic*) $O(1)$, kẹp chặt giá trị cuộn âm hoặc `NaN` để loại trừ hoàn toàn nguy cơ tràn chỉ số mảng. Nền tảng của trải nghiệm `120 FPS` không nằm ở phép màu nào khác ngoài việc giữ lượng phần tử cấp phát thực tế tỷ lệ thuận với **chiều cao màn hình**, không tỷ lệ thuận với **kích thước dữ liệu**.

---

### 5. Đường ống Đồ họa Đa nền tảng (`wgpu`) — Vòng đời Surface/Swapchain, HiDPI Scaling & Kiểm chứng Bộ đệm Lệnh

Khi chuyển sang tầng đồ họa cấp thấp với **`wgpu`** (hoặc tự viết tầng kết xuất chung cho desktop và game/trực quan hóa 3D), bạn phải đối mặt trực tiếp với **thực tế vật lý của GPU và hệ thống cửa sổ ba hệ điều hành**. Ba cái bẫy kỹ thuật khiến 90% ứng dụng `wgpu` mới viết bị sập hoặc hiển thị sai trên máy người dùng được mô-đun `wgpu_sim` mô hình hóa thành các bất biến kiểm chứng được:

1. **Sự phân tách Bắt buộc giữa Tọa độ Logic và Điểm ảnh Vật lý (*Logical Points vs Physical Pixels / HiDPI*)**:
   Trên màn hình macOS Retina (`DpiScale = 2.0`), một cửa sổ khai báo rộng `1280 × 800` điểm logic thực chất sở hữu tới `2560 × 1600` điểm ảnh vật lý trong bộ đệm khung hình (*framebuffer*). Trên Windows với mức phóng đại màn hình `150%` (`DpiScale = 1.5`), cửa sổ rộng `1001` điểm logic quy đổi làm tròn thành `1502` điểm ảnh vật lý.
   - Nếu bạn truyền kích thước *logic* vào `SurfaceConfig`, hệ điều hành buộc phải kéo giãn ảnh `1280 × 800` lên màn hình `2560 × 1600`, làm toàn bộ chữ và đường nét bị mờ nhòe thảm hại.
   - Ngược lại, nếu bạn dùng tọa độ *vật lý* từ sự kiện kích thước bề mặt để tính toán vị trí chuột hay bố cục nút bấm mà quên chia lại cho `scale_factor`, người dùng nhấn vào nút này lại trúng nút khác lệch đi một nửa màn hình! Tệ hơn, trên hệ thống đa màn hình, khi người dùng kéo cửa sổ từ màn hình rời chuẩn (`1.0x`) sang màn hình laptop Retina (`2.0x`), sự kiện `ScaleFactorChanged` bắn ra ngay giữa lúc chạy, bắt buộc ứng dụng phải tái cấu hình `SurfaceConfig` theo cặp kích thước vật lý mới.

2. **Cái bẫy Thu nhỏ Cửa sổ `0 × 0` trên Windows (*Zero-Sized Surface Panic*)**:
   Khi người dùng bấm nút thu nhỏ cửa sổ (*Minimize*) xuống thanh tác vụ trên Windows, bộ quản lý cửa sổ gửi về sự kiện `Resized(PhysicalSize { width: 0, height: 0 })`. Trong đặc tả WebGPU và các driver DirectX 12 / Vulkan, việc tạo hoặc cấu hình một *swapchain texture* có chiều rộng hoặc chiều cao bằng `0` là **bất hợp pháp** và khiến `wgpu::Surface::configure` hoảng loạn sập ứng dụng ngay lập tức! Vì thế, `SurfaceConfig::validate()` trong `ch63` kiểm tra `pw == 0 || ph == 0` để trả về `Err(PipelineError::ZeroSizedSurface)` — báo cho vòng lặp sự kiện **tạm dừng dựng khung hình (*skip rendering*)** cho tới khi cửa sổ được khôi phục kích thước khác `0`.

3. **Máy Trạng thái Kiểm chứng Bộ đệm Lệnh (`CommandEncoder` & Uniform Alignment)**:
   Khác với OpenGL cổ điển cho phép gọi lệnh vẽ rời rạc đầy lỗi ngầm hoặc hành vi không xác định (*UB*) trong driver C, mô hình WebGPU/`wgpu` ghi lại mọi chỉ thị vào một bộ ghi lệnh tuần tự (`RenderCommand`) và kiểm chứng nghiêm ngặt toàn bộ máy trạng thái **trước khi nộp lên hàng đợi GPU (`Queue::submit`)**:
   - Mọi lệnh `SetPipeline`, `BindUniform`, `Draw` và `EndRenderPass` chỉ hợp lệ khi đang nằm bên trong một cặp `BeginRenderPass` ... `EndRenderPass` đóng mở khớp nhau (cấm lồng hai `RenderPass`, cấm nộp lệnh `UnclosedRenderPass`).
   - Phải gắn một `SetPipeline` hợp lệ (khai báo shader WGSL và định dạng đỉnh) trước khi phát lệnh `Draw`.
   - Mọi độ lệch (*offset*) của vùng đệm hằng số động (*Dynamic Uniform Buffer*) **bắt buộc phải là bội số của `min_uniform_buffer_offset_alignment`** (chuẩn bảo chứng chung của WebGPU trên mọi phần cứng GPU là **`256` byte**, phản ánh giới hạn đọc hàng cache và bộ giải mã hằng số của phần cứng Vulkan/DX12/Metal). Kiểu `WgpuPipelineSim::submit_frame` bắt gọn mọi vi phạm này thành `PipelineError` rõ ràng ngay trên CPU trước khi chạm vào phần cứng đồ họa.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một ứng dụng viết bằng `wgpu` chạy hoàn hảo trên máy macOS của lập trình viên (`Metal`, màn hình Retina `scale_factor = 2.0`, kích thước logic `1200 × 800`), nhưng khi đưa sang máy Windows của khách hàng (`DirectX 12`, tỷ lệ phóng đại `150%` = `1.5`), hai lỗi sau lập tức xuất hiện:
1. Sau khi người dùng bấm nút thu nhỏ cửa sổ xuống thanh Taskbar rồi mở lại, ứng dụng sập ngay lập tức tại dòng `surface.configure(&device, &config)`.
2. Khi chạy một hiệu ứng shader đọc 2 cấu trúc hằng số đặt nối tiếp nhau trong một `Buffer` dùng chung (cấu trúc #1 dài `80` byte, cấu trúc #2 đặt ngay tại độ lệch byte `offset = 80`), lớp kiểm chứng `wgpu` từ chối lệnh `set_bind_group` với lỗi căn chỉnh.

Hãy giải thích nguyên nhân phần cứng/HĐH của cả hai sự cố và nêu cách sửa chuẩn theo mô hình `wgpu_sim`.

- **Phân tích**:
  1. **Sự cố thu nhỏ cửa sổ trên Windows**: Trên macOS, thu nhỏ cửa sổ về Dock thường ẩn bề mặt hoặc giữ nguyên kích thước cũ, còn trên Windows DWM gửi trực tiếp sự kiện `Resized(0, 0)`. Khi truyền `width = 0, height = 0` vào `surface.configure`, chuẩn DX12/WebGPU từ chối cấp phát swapchain có kích thước `0` và `wgpu` gọi `panic!`. Cách sửa chuẩn (như `SurfaceConfig::validate()`): kiểm tra `if new_width > 0 && new_height > 0` trước khi cấu hình lại `Surface`, và tạm ngưng vẽ khung hình khi bề mặt đang thu nhỏ về `0`.
  2. **Sự cố căn chỉnh bộ đệm Uniform (`offset = 80`)**: Đặc tả phần cứng WebGPU quy định `min_uniform_buffer_offset_alignment` tối thiểu là **`256` byte** trên mọi GPU đa nền tảng (`Metal`, `Vulkan`, `DX12`) để bảo đảm trình nạp hằng số của đơn vị đổ bóng (*shader unit*) đọc gọn theo từng khối căn chỉnh phần cứng. Dù cấu trúc #1 chỉ chiếm `80` byte, phần tử #2 muốn dùng cơ chế dynamic offset **bắt buộc phải đệm lên bội số tiếp theo của `256` — tức đặt tại `offset = 256`** (như `BindUniform { offset: 256, .. }` trong `DesktopAppShell::render_frame`), nếu không `WgpuPipelineSim` sẽ trả về `PipelineError::UnalignedUniform { offset: 80, required_align: 256 }`.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Để nhìn rõ lý do Rust trở thành lựa chọn hàng đầu cho các ứng dụng desktop hiện đại từ Tauri 2.0 tới Zed/gpui, bảng sau đặt kiến trúc Rust 2024 cạnh các hệ sinh thái `C/C++` và `Python/JS/Go` trên năm trục kỹ nghệ thực chiến:

| Khía cạnh kỹ nghệ | `C / C++` (Qt, Win32, ImGui) | `Python / JavaScript / Go` (Electron, PyQt, Wails) | `Rust 2024` (Tauri 2.0, `gpui`, `wgpu`) |
|---|---|---|---|
| **Dung lượng cài đặt & RAM** | Nhị phân nhỏ (`5–20 MB`), RAM thấp, nhưng dễ rò rỉ bộ nhớ hoặc lỗi giải phóng kép (*double-free*) ở cây widget phức tạp. | Electron: đóng gói cả Chromium + Node (`120–200 MB`), RAM nhàn rỗi cao; Python: chậm và khó đóng gói gọn đa HĐH. | **Tauri 2.0: `3–10 MB`** dùng WebView có sẵn của OS; **`gpui`: 1 tiến trình mã máy gốc** không cần GC hay máy ảo JS. |
| **Quản trị Trạng thái & Hoàn tác** | Dùng con trỏ thô và `Observer` gọi lại dễ gây *Use-After-Free* ([Chương 38](./chuong_38.md)) khi widget bị hủy giữa sự kiện. | Object JS/Python đột biến tự do khắp nơi; Undo/Redo thường phải viết bản sao sâu (*deep clone*) tốn kém hoặc dễ sót tham chiếu. | **Kiến trúc Elm thuần túy (`Model` + `enum Message` + `update`)**: kiểu tổng vét cạn `E0004`, hoàn tác/phát lại tất định 100%. |
| **An ninh Biên IPC & Hộp cát** | Khi nhúng WebView (CEF) tự viết cầu nối C++ rất dễ dính tràn bộ đệm hoặc lọt `NULL`/`\0` trong hàm xử lý đường dẫn. | Electron bật `nodeIntegration` từng gây hàng loạt lỗ hổng RCE qua XSS; JS kiểm tra đường dẫn chuỗi bằng regex dễ bị vượt qua. | **Phân tách tiến trình + Capabilities ACL từng cửa sổ + `Path::components()` + kiểm chứng tại kiểu (`safe_relative_path`)**. |
| **Hiệu năng Render & Khung hình** | Rất nhanh (ImGui/Qt C++), nhưng lập trình viên tự chịu trách nhiệm hoàn toàn về đồng bộ luồng và an toàn con trỏ GPU. | WebView/DOM bị trần bố cục CSS và tạm dừng GC khi cuộn danh sách `100.000` dòng; JS không trực tiếp viết shader đồ họa gốc. | **`gpui`: gom `notify()` + ảo hóa $O(1)$ đạt `120 FPS` (`<= 8,33 ms`)**; **`wgpu`: chuẩn WebGPU an toàn trên Metal/Vulkan/DX12**. |
| **Tái sử dụng Lõi Đa nền tảng** | Chia sẻ mã C++ sang web (Emscripten) hoặc di động đòi hỏi hệ thống build CMake/NDK phức tạp và hay lệch ABI. | Lõi JS chạy được trên web và Electron nhưng không chạy được ở tốc độ mã máy gốc hoặc bị lộ mã nguồn dễ dịch ngược. | **Một lõi Rust thuần túy chạy đồng thời trên Tauri 2 (Desktop + iOS/Android), `gpui`, `wgpu`, WebAssembly (Ch62) và Axum (Ch61)**. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Giữ khóa `Mutex<Model>` xuyên qua thao tác đọc/ghi đĩa hoặc mạng trong lệnh IPC**:
   - ❌ **Đối mẫu**: Khóa `state.lock()` ở đầu `#[tauri::command]`, sửa `Model`, rồi vẫn giữ nguyên biến `MutexGuard` trong khi gọi `std::fs::write(...)` hoặc `reqwest::post(...).await`. Toàn bộ các tương tác UI khác chạm tới `Model` bị đóng băng hoàn toàn suốt thời gian I/O, và trên hàm `async` sẽ dính lỗi biên dịch `E0277` (`!Send`).
   - ✅ **Chuẩn mực**: Tách chặt chẽ qua mô hình **Lõi Thuần túy / Vỏ Mệnh lệnh**: giữ khóa `Mutex` trong phạm vi `{ ... }` siêu ngắn chỉ để chạy `update_with_effects` trên RAM và trích xuất ảnh chụp cần thiết, nhả khóa ngay lập tức rồi mới để lớp vỏ thực thi `Effect` xuống đĩa hay qua mạng.
2. **Kiểm tra đường dẫn IPC bằng chuỗi `.contains("..")` hoặc `starts_with(root_str)`**:
   - ❌ **Đối mẫu**: Viết `if name.contains("..") || name.starts_with('/') { return Err(...); }` hoặc so khớp chuỗi thô `canonical.starts_with("/app_data")` — dễ dàng bị qua mặt bởi `....//`, dấu `\` trên Windows, tiền tố `C:file`, byte `\0`, symlink ra ngoài hộp cát hoặc thư mục anh em `/app_data_secret`.
   - ✅ **Chuẩn mực**: Dùng phân tích thành phần chuẩn hóa `Path::components()` chỉ chấp nhận `Component::Normal` kèm chặn `\`, `\0`, `:` như `safe_relative_path`, rồi giải quyết symlink và đối chiếu biên chứa có dấu phân cách thư mục (`"app_data/"`) trước khi chạm vào tệp thật.
3. **Cấp quyền IPC đồng nhất cho mọi cửa sổ WebView và bỏ qua giới hạn tải trọng**:
   - ❌ **Đối mẫu**: Đăng ký toàn bộ lệnh `save_file`, `delete_file`, `run_shell` chung một danh sách và cho phép mọi cửa sổ phụ (như cửa sổ xem trước tài liệu ngoài) gọi ngang hàng không giới hạn kích thước tham số.
   - ✅ **Chuẩn mực**: Áp dụng cơ chế **Capabilities ACL của Tauri 2.0** (chặn tại `IpcBridge::invoke_from` theo từng định danh cửa sổ theo nguyên tắc đặc quyền tối thiểu), đặt trần kích thước tham số IPC (`max_arg_bytes`), và ghi nhật ký kiểm toán `IpcAuditEntry`.
4. **Dựng lại toàn bộ danh sách `100.000` phần tử UI và gọi `notify()` rời rạc không gom**:
   - ❌ **Đối mẫu**: Mỗi lần có một sự kiện đến lại đẩy từng phần tử vào cây UI cho toàn bộ dữ liệu trên đĩa, biến một khung hình thành bài toán $O(N)$ làm rơi khung hình `120 FPS`.
   - ✅ **Chuẩn mực**: Tính toán cửa sổ hiển thị $O(1)$ qua `VirtualViewport` theo chiều cao khung nhìn + `overscan`, và đánh dấu cờ `dirty` qua `GpuiScheduler::notify` để gom mọi thay đổi trong cùng một tích tắc thành duy nhất một lần vẽ mỗi khung hình.
5. **Truyền thẳng kích thước sự kiện thu nhỏ `0 × 0` hoặc độ lệch Uniform chưa căn chỉnh xuống GPU**:
   - ❌ **Đối mẫu**: Bỏ qua kiểm tra kích thước `0 × 0` khi người dùng thu nhỏ cửa sổ trên Windows khiến `surface.configure` hoảng loạn, hoặc dùng kích thước logic trực tiếp cho bộ đệm vật lý trên màn hình Retina làm giao diện mờ nhòe.
   - ✅ **Chuẩn mực**: Quy đổi tường minh qua `DpiScale`, chặn `ZeroSizedSurface` để tạm dừng dựng hình an toàn khi cửa sổ thu nhỏ, và kiểm chứng máy trạng thái `RenderPass` + bội số căn chỉnh `256` byte trước khi nộp lên GPU.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây giúp bạn tự chạy kiểm chứng từng cơ chế cốt lõi của chương bằng Rust 2024 thuần `std` (không cần cài đặt WebView hay GPU driver phức tạp) trước khi đi vào kiến trúc hợp nhất của crate `code/ch63/src/main.rs`.

### Thí nghiệm 1: Lõi Thuần túy Kiến trúc Elm `(Model, Message) -> (Model, Vec<Effect>)` & Phát lại Sự kiện

Thí nghiệm này cô lập quy trình biến đổi trạng thái thuần túy: mọi thao tác trả về trạng thái mới cùng danh sách ý định `Effect` (không tự động chạm đĩa), và hai lần phát lại cùng chuỗi `Message` luôn hội tụ về cùng một kết quả tất định.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
struct Task {
    id: u64,
    title: String,
    done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Msg {
    Add(String),
    Toggle(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Effect {
    Persist { total: usize },
    WarnEmpty,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct AppModel {
    tasks: Vec<Task>,
    next_id: u64,
}

impl AppModel {
    fn update_with_effects(mut self, msg: Msg) -> (Self, Vec<Effect>) {
        let mut effects = Vec::new();
        match msg {
            Msg::Add(raw) => {
                let clean = raw.trim();
                if clean.is_empty() {
                    effects.push(Effect::WarnEmpty);
                } else {
                    self.next_id += 1;
                    self.tasks.push(Task {
                        id: self.next_id,
                        title: clean.to_string(),
                        done: false,
                    });
                    effects.push(Effect::Persist { total: self.tasks.len() });
                }
            }
            Msg::Toggle(id) => {
                if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                    t.done = !t.done;
                    effects.push(Effect::Persist { total: self.tasks.len() });
                }
            }
        }
        (self, effects)
    }
}

fn main() {
    let journal = vec![
        Msg::Add("  Thiết kế TEA  ".into()),
        Msg::Add("   ".into()), // rỗng -> WarnEmpty, không Persist!
        Msg::Add("Viết Tauri 2".into()),
        Msg::Toggle(1),
    ];

    let replay = |events: &[Msg]| {
        let mut state = AppModel::default();
        let mut persist_count = 0usize;
        for ev in events {
            let (next, effs) = state.update_with_effects(ev.clone());
            persist_count += effs.iter().filter(|e| matches!(e, Effect::Persist { .. })).count();
            state = next;
        }
        (state, persist_count)
    };

    let (run_a, count_a) = replay(&journal);
    let (run_b, count_b) = replay(&journal);
    assert_eq!(run_a, run_b);
    assert_eq!(count_a, 3);
    assert_eq!(count_b, 3);
    assert!(run_a.tasks[0].done);
    println!("Thí nghiệm 1 thành công: {} task, phát lại tất định 100%!", run_a.tasks.len());
}
```

### Thí nghiệm 2: Lịch sử Hoàn tác / Làm lại Có Giới hạn Bộ nhớ (`Undo/Redo` & Cắt Nhánh Cũ)

Thí nghiệm này cài đặt cấu trúc `BoundedHistory` trên `VecDeque`: bỏ qua các thông điệp không đổi trạng thái, cắt bỏ nhánh `redo` cũ khi rẽ nhánh thao tác mới, và giữ tổng số ảnh chụp không vượt quá trần `cap`.

```rust
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq, Eq)]
struct DocState {
    text: String,
}

impl DocState {
    fn apply(&self, append: &str) -> Self {
        let trimmed = append.trim();
        if trimmed.is_empty() {
            return self.clone();
        }
        let mut next = self.text.clone();
        if !next.is_empty() {
            next.push(' ');
        }
        next.push_str(trimmed);
        Self { text: next }
    }
}

struct BoundedHistory {
    snapshots: VecDeque<DocState>,
    cursor: usize,
    cap: usize,
}

impl BoundedHistory {
    fn new(cap: usize) -> Self {
        let mut snapshots = VecDeque::new();
        snapshots.push_back(DocState { text: String::new() });
        Self { snapshots, cursor: 0, cap: cap.max(1) }
    }
    fn current(&self) -> &str {
        &self.snapshots[self.cursor].text
    }
    fn push_edit(&mut self, append: &str) {
        let next = self.snapshots[self.cursor].apply(append);
        if next == self.snapshots[self.cursor] {
            return;
        }
        while self.snapshots.len() > self.cursor + 1 {
            self.snapshots.pop_back();
        }
        self.snapshots.push_back(next);
        if self.snapshots.len() > self.cap {
            self.snapshots.pop_front();
            self.cursor = self.snapshots.len() - 1;
        } else {
            self.cursor += 1;
        }
    }
    fn undo(&mut self) -> bool {
        if self.cursor > 0 { self.cursor -= 1; true } else { false }
    }
    fn redo(&mut self) -> bool {
        if self.cursor + 1 < self.snapshots.len() { self.cursor += 1; true } else { false }
    }
}

fn main() {
    let mut h = BoundedHistory::new(3);
    h.push_edit("Rust");
    h.push_edit("Desktop");
    h.push_edit("   "); // no-op bị bỏ qua
    assert_eq!(h.current(), "Rust Desktop");
    assert!(h.undo());
    assert_eq!(h.current(), "Rust");
    h.push_edit("Tauri"); // rẽ nhánh -> cắt bỏ "Desktop"
    assert!(!h.redo());
    assert_eq!(h.current(), "Rust Tauri");
    println!("Thí nghiệm 2 thành công: lịch sử hiện tại = `{}`", h.current());
}
```

### Thí nghiệm 3: Cầu IPC Chặn Duyệt Đường dẫn Đa Nền tảng & Phân quyền Cửa sổ `Capabilities`

Thí nghiệm này kiểm chứng hai lớp bảo vệ trọng tâm của Tauri 2.0: hàm `safe_relative_path` dùng `Path::components()` kết hợp chặn `\`, `\0`, `:` để chặn mọi biến thể Path Traversal trên cả Linux, macOS lẫn Windows; đồng thời `MiniBridge` cô lập cửa sổ xem trước khỏi lệnh ghi tệp.

```rust
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cap { ReadInfo, WriteFile }

fn safe_relative_path(raw: &str) -> Option<PathBuf> {
    if raw.is_empty() || raw.contains('\\') || raw.contains('\0') || raw.starts_with('/') {
        return None;
    }
    let mut out = PathBuf::new();
    for c in Path::new(raw).components() {
        match c {
            Component::Normal(p) => {
                let s = p.to_str()?;
                if s.is_empty() || s.contains(':') || s == "." || s == ".." {
                    return None;
                }
                out.push(p);
            }
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() { None } else { Some(out) }
}

struct MiniBridge {
    caps: HashMap<&'static str, Vec<Cap>>,
}

impl MiniBridge {
    fn invoke_save(&self, window: &str, name: &str) -> Result<String, String> {
        let allowed = self.caps.get(window).is_some_and(|c| c.contains(&Cap::WriteFile));
        if !allowed {
            return Err(format!("cửa sổ `{window}` không có quyền WriteFile"));
        }
        let clean = safe_relative_path(name).ok_or_else(|| "đường dẫn không an toàn".to_string())?;
        Ok(format!("app_data/{}", clean.display()))
    }
}

fn main() {
    let mut caps = HashMap::new();
    caps.insert("main", vec![Cap::ReadInfo, Cap::WriteFile]);
    caps.insert("preview", vec![Cap::ReadInfo]);
    let bridge = MiniBridge { caps };

    assert_eq!(bridge.invoke_save("main", "notes//2025/a.md"), Ok("app_data/notes/2025/a.md".into()));
    assert!(bridge.invoke_save("preview", "ok.txt").is_err());
    for evil in ["../../etc/passwd", "/etc/shadow", "..\\..\\win.ini", "C:drive.txt", "x\0.txt", "./"] {
        assert!(bridge.invoke_save("main", evil).is_err(), "phải chặn {evil}");
    }
    println!("Thí nghiệm 3 thành công: ACL cửa sổ và Path::components chặn sạch vector tấn công!");
}
```

### Thí nghiệm 4: Gom Thông báo `notify()` & Ảo hóa Khung nhìn `100.000` Dòng ở Nhịp `120 FPS` (`gpui`)

Thí nghiệm này minh họa nguyên lý tốc độ của Zed/`gpui`: bốn lần gọi `notify()` dồn dập trong cùng một nhịp gộp lại thành một lần vẽ duy nhất, và cửa sổ hiển thị chỉ trích xuất đúng `34` dòng quanh vị trí cuộn giữa tệp `100.000` dòng.

```rust
use std::ops::Range;

struct MiniViewport {
    total: usize,
    row_h: f32,
    view_h: f32,
    overscan: usize,
}

impl MiniViewport {
    fn visible(&self, scroll_px: f32) -> Range<usize> {
        let max_scroll = ((self.total as f32) * self.row_h - self.view_h).max(0.0);
        let y = if scroll_px.is_finite() { scroll_px.clamp(0.0, max_scroll) } else { 0.0 };
        let first = (y / self.row_h).floor() as usize;
        let count = (self.view_h / self.row_h).ceil() as usize;
        first.saturating_sub(self.overscan)..(first + count + self.overscan).min(self.total)
    }
}

fn main() {
    let mut dirty = false;
    let mut notify_calls = 0usize;
    let mut renders = 0usize;
    let mut trigger_notify = |dirty_flag: &mut bool| {
        notify_calls += 1;
        *dirty_flag = true;
    };

    for _ in 0..4 {
        trigger_notify(&mut dirty);
    }
    if std::mem::take(&mut dirty) {
        renders += 1;
    }
    assert_eq!(notify_calls, 4);
    assert_eq!(renders, 1);

    let vp = MiniViewport { total: 100_000, row_h: 24.0, view_h: 720.0, overscan: 2 };
    let slice = vp.visible(1_200_000.0); // giữa dòng thứ 50.000!
    assert_eq!(slice, 49_998..50_032);
    println!("Thí nghiệm 4 thành công: 4 notify -> {renders} render; 100k dòng -> vẽ {:?}", slice);
}
```

### Thí nghiệm 5: Đường ống Đồ họa `wgpu` — Quy đổi HiDPI, Chặn `0 × 0` Thu nhỏ & Căn chỉnh Uniform `256` Byte

Thí nghiệm cuối cùng xác minh phép tính điểm ảnh vật lý cho màn hình Retina/Fractional DPI, cơ chế bắt lỗi `ZeroSizedSurface` khi cửa sổ thu nhỏ trên Windows, và luật kiểm chứng căn chỉnh bộ đệm hằng số của WebGPU.

```rust
#[derive(Debug, PartialEq, Eq)]
enum GpuErr {
    ZeroSizedSurface,
    UnalignedUniform(u32),
    MissingEndPass,
}

enum Cmd {
    BeginPass,
    BindUniform(u32),
    Draw(u32),
    EndPass,
}

fn physical_size(logical_w: u32, logical_h: u32, dpi_scale: f32) -> Result<(u32, u32), GpuErr> {
    let pw = ((logical_w as f32) * dpi_scale).round() as u32;
    let ph = ((logical_h as f32) * dpi_scale).round() as u32;
    if pw == 0 || ph == 0 {
        return Err(GpuErr::ZeroSizedSurface);
    }
    Ok((pw, ph))
}

fn validate_cmds(cmds: &[Cmd]) -> Result<u32, GpuErr> {
    let mut in_pass = false;
    let mut vertices = 0u32;
    for cmd in cmds {
        match cmd {
            Cmd::BeginPass => in_pass = true,
            Cmd::BindUniform(offset) => {
                if offset % 256 != 0 {
                    return Err(GpuErr::UnalignedUniform(*offset));
                }
            }
            Cmd::Draw(v) if in_pass => vertices += *v,
            Cmd::Draw(_) => return Err(GpuErr::MissingEndPass),
            Cmd::EndPass => in_pass = false,
        }
    }
    if in_pass { Err(GpuErr::MissingEndPass) } else { Ok(vertices) }
}

fn main() {
    assert_eq!(physical_size(1280, 800, 2.0), Ok((2560, 1600)));
    assert_eq!(physical_size(0, 800, 1.5), Err(GpuErr::ZeroSizedSurface));

    let bad = [Cmd::BeginPass, Cmd::BindUniform(128), Cmd::EndPass];
    assert_eq!(validate_cmds(&bad), Err(GpuErr::UnalignedUniform(128)));

    let ok = [Cmd::BeginPass, Cmd::BindUniform(256), Cmd::Draw(6), Cmd::EndPass];
    assert_eq!(validate_cmds(&ok), Ok(6));
    println!("Thí nghiệm 5 thành công: HiDPI, guard 0x0 và align 256B hoạt động chính xác!");
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch63/src/main.rs`)**: Cài đặt toàn bộ hệ thống desktop đa nền tảng gồm năm mô-đun (`core_elm`, `ipc`, `gpui_sim`, `wgpu_sim`, `portable_app`) với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` phụ thuộc ngoài và **`25` bài kiểm thử đơn vị tất định** (có bài kiểm thử POSIX riêng được gắn cổng `#[cfg(all(test, unix))]`). Chạy toàn bộ từ thư mục `code/` bằng `cargo run -p ch63` và `cargo test -p ch63` (hoặc kiểm chứng độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch63` & Bất biến Kỹ thuật

Crate `code/ch63/src/main.rs` tái xuất các cấu trúc công khai ra gốc crate và nối năm mô-đun thành một vòng khép kín giữa Lõi Thuần túy và ba mô hình Vỏ Nền tảng thực tế:

1. **Mô-đun `core_elm` (`Task`, `Filter`, `Message`, `Effect`, `Model`, `HistoryStore`)**:
   - `Model::update_with_effects(self, msg)` biến đổi trạng thái thuần túy và trả về danh sách `Effect` (`PersistSnapshot`, `NotifyStatus`, `AuditAction`), trong khi `Model::update` bọc lại cho trường hợp chỉ cần trạng thái mới.
   - `Model::to_wire_lines` và `Model::from_wire_lines` tuần tự hóa không mất mát ký tự đặc biệt (`|`, `\`, `\n`, `\r`) và cưỡng chế kiểm tra bất biến miền (`id < next_id`, không trùng ID, tiêu đề không rỗng) mỗi khi khôi phục ảnh chụp.
   - `HistoryStore` quản lý lịch sử hoàn tác/làm lại có trần `max_snapshots`, tự bỏ qua các thông điệp vô hiệu (*no-op*), tự động cắt bỏ nhánh `redo` cũ khi phát sinh nhánh chỉnh sửa mới, và ghi lại đầy đủ nhật ký `journal` phục vụ `Model::replay`.
2. **Mô-đun `ipc` (`Capability`, `CommandResult`, `safe_relative_path`, `AppFs`, `BackendCommand`, `IpcBridge`)**:
   - `safe_relative_path` dùng `Path::components()` chỉ chấp nhận `Component::Normal`, từ chối đồng nhất mọi đường dẫn rỗng, chứa `\`, `\0`, `:` (ổ đĩa Windows trên mọi OS), `/`, `.`, hoặc `..`.
   - `AppFs` bảo vệ hộp cát `app_data/` khỏi *Symlink Escape* (theo dõi tối đa `8` bước chuyển hướng, chống vòng lặp, kiểm tra biên `"app_data/"`) và áp đặt hạn mức kích thước từng tệp lẫn tổng dung lượng hộp cát.
   - `IpcBridge::invoke_from` chặn tải trọng quá khổ (`max_arg_bytes`), kiểm tra danh sách lệnh đã đăng ký, đối chiếu `Capability` được cấp riêng cho từng cửa sổ (`"main"` vs `"preview_untrusted"`), và ghi lại toàn bộ kết quả vào `audit_log`.
3. **Mô-đun `gpui_sim` (`EntityId`, `VirtualViewport`, `GpuiFrameStats`, `GpuiScheduler`)**:
   - `GpuiScheduler` mô phỏng bộ quản lý thực thể với cờ bẩn `dirty`, gộp nhiều lần gọi `notify(id)` trước mỗi nhịp VSync thành một lần render duy nhất và đo lường ngân sách `8.333 µs` của tốc độ `120 FPS`.
   - `VirtualViewport` tính phạm vi hiển thị $O(1)$ kèm vùng đệm `overscan`, bảo vệ chống giá trị cuộn âm, vượt biên hoặc `NaN`.
4. **Mô-đun `wgpu_sim` (`GraphicsBackend`, `DpiScale`, `SurfaceConfig`, `RenderCommand`, `PipelineError`, `WgpuPipelineSim`)**:
   - `DpiScale` quy đổi kích thước logic sang kích thước vật lý cho màn hình chuẩn, fractional `1.5x` và Retina `2.0x`.
   - `SurfaceConfig::validate` chặn triệt để lỗi bề mặt kích thước `0 × 0` khi thu nhỏ cửa sổ trên Windows.
   - `WgpuPipelineSim::submit_frame` thực thi đầy đủ máy trạng thái kiểm chứng `RenderPass` (khớp `BeginRenderPass`/`EndRenderPass`, cấm lồng pass, bắt buộc `SetPipeline` trước `Draw`, và ép độ lệch Uniform chia hết cho `256` byte).
5. **Mô-đun `portable_app` (`DesktopAppShell`)**:
   - Hợp nhất toàn bộ bốn mô-đun trên thành một kiến trúc thống nhất: `dispatch_ui_message` chuyển thông điệp UI qua `HistoryStore`, lắng nghe `Effect::PersistSnapshot` để lưu qua cầu IPC an toàn `save_file`, đánh dấu bẩn thực thể trên `GpuiScheduler`, cắt lát danh sách qua `VirtualViewport` và phát lệnh vẽ hợp lệ xuống `WgpuPipelineSim`.

### Tham chiếu Tích hợp Thực tế: Tauri 2 + Svelte 5 và `gpui 0.2`

Khi mang lõi thuần túy `core_elm` từ `code/ch63/src/main.rs` vào một dự án thương mại thực tế (nằm ngoài workspace `code/` và được đánh dấu `rust,ignore` để minh họa API của các crate ngoài `tauri` và `gpui`), phần lõi trạng thái giữ nguyên gần như không đổi:

```rust,ignore
// Dự án Tauri 2 thực tế: src-tauri/src/lib.rs
// Chép nguyên vẹn mô-đun `core_elm` vào `src-tauri/src/core_elm.rs`
use std::sync::Mutex;
use tauri::State;

#[tauri::command]
fn dispatch_task_message(
    title: String,
    state: State<'_, Mutex<crate::core_elm::Model>>,
) -> Result<usize, String> {
    let pending = {
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        let (next, _effects) = guard
            .clone()
            .update_with_effects(crate::core_elm::Message::AddTask(title));
        *guard = next;
        guard.pending_count()
    }; // Luôn nhả MutexGuard trước khi thực hiện I/O hoặc trả về!
    Ok(pending)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(crate::core_elm::Model::new()))
        .invoke_handler(tauri::generate_handler![dispatch_task_message])
        .run(tauri::generate_context!())
        .expect("lỗi khởi chạy ứng dụng Tauri 2");
}
```

Phía giao diện web chạy trong WebView của Tauri 2 dùng Svelte 5 giao tiếp qua `@tauri-apps/api/core`:

```svelte
<!-- src/App.svelte (Svelte 5 Runes + Tauri 2 IPC) -->
<script>
  import { invoke } from '@tauri-apps/api/core';
  let title = $state('');
  let remaining = $state(0);

  async function addTask() {
    remaining = await invoke('dispatch_task_message', { title });
    title = '';
  }
</script>

<input bind:value={title} placeholder="Việc mới..." />
<button onclick={addTask}>Thêm</button>
<p>Còn lại: {remaining} việc chưa xong</p>
```

Lưu ý chi tiết cú pháp Svelte 5 trong khối trên: Svelte 5 dùng *rune state* (ký hiệu dollar gắn trước `state`) và sự kiện chuẩn HTML `onclick`. Đồng thời trên góc độ bảo mật, tệp cấu hình `src-tauri/capabilities/default.json` của Tauri 2 chỉ gắn danh sách lệnh cho đúng cửa sổ `"main"`, cô lập hoàn toàn các cửa sổ phụ.

Còn nếu bạn chọn con đường **100% Native GPU với `gpui 0.2`** (không dùng WebView hay Svelte), cùng tư duy thực thể và `cx.notify()` được viết hoàn toàn bằng Rust như sau:

```rust,ignore
// Dự án gpui thực tế (Cargo.toml: gpui = "0.2")
use gpui::*;

struct TaskCounterView {
    model: crate::core_elm::Model,
}

impl Render for TaskCounterView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(format!("Việc chưa xong: {}", self.model.pending_count()))
            .child(
                div()
                    .id("add-btn")
                    .child("Thêm nhanh")
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.model = this
                            .model
                            .clone()
                            .update(crate::core_elm::Message::AddTask("Nhiệm vụ mới".into()));
                        cx.notify(); // Đánh dấu bẩn để vẽ lại ở nhịp VSync tiếp theo!
                    })),
            )
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.open_window(WindowOptions::default(), |_window, cx| {
            cx.new(|_cx| TaskCounterView {
                model: crate::core_elm::Model::new(),
            })
        })
        .expect("không thể mở cửa sổ gpui");
    });
}
```

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình các vòng lặp sự kiện giao diện, lệnh IPC đa luồng hoặc máy trạng thái Elm trong Rust 2024, đây là năm mã lỗi kinh điển bạn sẽ gặp thường xuyên nhất từ `rustc`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0308** | `mismatched types: expected Model, found ()` | Hàm `update(mut self, msg) -> Self` quên trả về `self` ở cuối (hoặc vô tình đặt dấu `;` ở dòng cuối hàm). | Bỏ dấu `;` hoặc viết rõ `self` (hoặc `(self, effects)`) ở dòng cuối cùng vì Kiến trúc Elm đòi `update` trả về giá trị mới. |
| **E0382** | `borrow of moved value: model` | Đọc lại biến `model` sau khi đã truyền quyền sở hữu (`self`) vào `model.update(msg)` hoặc `HistoryStore`. | Gắn lại kết quả `let model = model.update(msg);` hoặc gọi `.clone()` trước khi di chuyển nếu thực sự cần giữ bản chụp cũ. |
| **E0277** | `` `Rc<RefCell<usize>>` cannot be sent between threads safely `` | Đưa trạng thái dùng `Rc<RefCell<...>>` (đơn luồng, `!Send`) hoặc `Box<dyn Error>` vào tác vụ nền `thread::spawn` / lệnh `async` Tauri. | Dùng `Arc<Mutex<T>>` cho dữ liệu chia sẻ giữa các luồng trong backend Tauri, hoặc dùng `Box<dyn Error + Send + Sync>`; giữ `Rc` hoàn toàn trên luồng UI chính. |
| **E0373** | `closure may outlive the current function, but it borrows ...` | Viết handler sự kiện `.on_click(\|\| { ... })` hoặc luồng nền thiếu từ khóa `move`, khiến closure mượn biến cục bộ sắp bị hủy. | Clone các tay cầm cần thiết trước closure rồi thêm `move`: `register_click(move \|\| { ... })`. |
| **E0502** | `cannot borrow tasks as mutable because it is also borrowed as immutable` | Giữ lát cắt tham chiếu đọc (như kết quả `model.visible()` trả về `Vec<&Task>`) qua điểm gọi hàm sửa đổi `&mut` lên danh sách đó. | Thu thập dữ liệu hiển thị xong (hoặc sao chép chuỗi/ID cần thiết) để kết thúc vòng đời mượn đọc NLL trước khi thực hiện đột biến `&mut`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch các đoạn mã mắc đúng năm lỗi kinh điển trên trong kiến trúc Elm, IPC và handler UI, `rustc --edition 2024` báo chi tiết từng vị trí gây lỗi như sau:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::cell::RefCell;
use std::rc::Rc;

struct Model { count: usize }
impl Model {
    fn update(mut self) -> Self {
        self.count += 1;
        // Thiếu `self` trả về -> E0308!
    }
}

fn spawn_ipc_worker(_f: impl FnOnce() + Send + 'static) {}
fn register_click(_f: impl FnMut() + 'static) {}

fn main() {
    let shared_rc = Rc::new(RefCell::new(0usize));
    spawn_ipc_worker(move || {
        *shared_rc.borrow_mut() += 1; // Rc là !Send -> E0277!
    });

    let mut local_count = 0usize;
    register_click(|| {
        local_count += 1; // Thiếu `move` -> E0373!
    });

    let mut tasks = vec!["Viết Tauri".to_string()];
    let first = &tasks[0];
    tasks.push("Tối ưu gpui".to_string()); // E0502!
    println!("{first}");
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0308]: mismatched types
 --> src/main.rs:6:28
  |
6 |     fn update(mut self) -> Self {
  |        ------              ^^^^ expected `Model`, found `()`
  |        |
  |        implicitly returns `()` as its body has no tail or `return` expression
  |
help: consider returning the local binding `self`
  |
7 ~         self.count += 1;
8 +         self
  |

error[E0277]: `Rc<RefCell<usize>>` cannot be sent between threads safely
  --> src/main.rs:17:22
   |
17 |       spawn_ipc_worker(move || {
   |       ---------------- ^------
   |       |                |
   |  _____|________________within this `{closure}`
   | |     |
   | |     required by a bound introduced by this call
18 | |         *shared_rc.borrow_mut() += 1;
19 | |     });
   | |_____^ `Rc<RefCell<usize>>` cannot be sent between threads safely
   |
   = help: within `{closure}`, the trait `Send` is not implemented for `Rc<RefCell<usize>>`
note: required because `shared_rc` is used within this closure
  --> src/main.rs:18:10
   |
18 |         *shared_rc.borrow_mut() += 1;
   |          ^^^^^^^^^
note: required by a bound in `spawn_ipc_worker`
  --> src/main.rs:12:41
   |
12 | fn spawn_ipc_worker(_f: impl FnOnce() + Send + 'static) {}
   |                                         ^^^^ required by this bound in `spawn_ipc_worker`

error[E0373]: closure may outlive the current function, but it borrows `local_count`, which is owned by the current function
 --> src/main.rs:5:20
  |
5 |     register_click(|| {
  |                    ^^ may outlive borrowed value `local_count`
6 |         local_count += 1;
  |         ----------- `local_count` is borrowed here
  |
note: function requires argument type to outlive `'static`
 --> src/main.rs:5:5
  |
5 | /     register_click(|| {
6 | |         local_count += 1;
7 | |     });
  | |______^
help: to force the closure to take ownership of `local_count` (and any other referenced variables), use the `move` keyword
  |
5 |     register_click(move || {
  |                    ++++

error[E0502]: cannot borrow `tasks` as mutable because it is also borrowed as immutable
  --> src/main.rs:11:5
   |
10 |     let first = &tasks[0];
   |                  ----- immutable borrow occurs here
11 |     tasks.push("Tối ưu gpui".to_string());
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
12 |     println!("{first}");
   |                ----- immutable borrow later used here
```

Và nếu bạn vô tình sử dụng lại `model` ngay sau khi đã gọi `model.update()` làm quyền sở hữu bị di chuyển:

```text
error[E0382]: borrow of moved value: `model`
  --> src/main.rs:12:20
   |
10 |     let model = Model { count: 0 };
   |         ----- move occurs because `model` has type `Model`, which does not implement the `Copy` trait
11 |     let _next = model.update();
   |                       -------- `model` moved due to this method call
12 |     println!("{}", model.count);
   |                    ^^^^^^^^^^^ value borrowed here after move
   |
note: `Model::update` takes ownership of the receiver `self`, which moves `model`
  --> src/main.rs:3:19
   |
 3 |     fn update(mut self) -> Self {
   |                   ^^^^
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Ba con đường Desktop của Rust**: **Tauri 2.0** dùng WebView bản địa của OS + lõi Rust (`3–10 MB`, đa nền tảng cả iOS/Android); **`gpui`** dùng một tiến trình Rust gốc với renderer riêng trên Metal/DX12/Blade để đạt `120 FPS`; **`wgpu`** chuẩn hóa WebGPU đa nền tảng cho đồ họa 2D/3D cấp thấp.
2. **Kiến trúc Elm Thuần túy (`Model` · `Message` · `update_with_effects`)**: Toàn bộ trạng thái nằm tập trung một chỗ, mọi thay đổi đi qua hàm thuần túy trả ra `(Model mới, Vec<Effect>)`. Nhờ đó ta có **Undo/Redo có giới hạn bộ nhớ (`HistoryStore`)**, phát lại sự kiện tất định (*Event Replay*) và kiểm thử không cần mở giao diện.
3. **Cầu IPC là Ranh giới Tin cậy Đa tầng**: Coi WebView là vùng không tin cậy; chặn tràn tải trọng ngay ở cổng IPC, áp đặt phân quyền **Capabilities ACL theo từng cửa sổ**, phân tích đường dẫn bằng `Path::components()` kèm chặn `\`, `\0`, `:` qua `safe_relative_path`, và kiểm soát *Symlink Escape* + hạn mức trong hộp cát `AppFs`.
4. **Lập lịch Giao diện GPU 120 FPS (`gpui`)**: Dùng kho thực thể tập trung thay cho `Rc<RefCell<T>>`, gom nhiều lần gọi `cx.notify()` trong cùng một khung hình thành một lần render duy nhất, và ảo hóa khung nhìn `VirtualViewport` theo $O(1)$ để giữ khung hình dưới ngưỡng `8,33 ms`.
5. **Đường ống Đa nền tảng Bền vững (`wgpu`) & Một Lõi Chung**: Luôn quy đổi tọa độ logic sang vật lý qua `DpiScale`, bỏ qua cấu hình/vẽ khi cửa sổ thu nhỏ về `0 × 0`, kiểm chứng máy trạng thái `RenderPass` kèm căn chỉnh `256` byte, và dùng chung một lõi Rust thuần túy cho desktop, web, di động lẫn backend.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ Quản lý Phiên Bản & Lịch sử Hoàn tác Lưu Wire với `HistoryStore` và `Model`)**:
   Sử dụng `Filter`, `HistoryStore`, `Message` và `Model` của crate `ch63`:
   - Viết hàm `pub fn export_after_undo_cycle(messages: &[Message], undo_steps: usize) -> Result<(Model, String), String>` khởi tạo một `HistoryStore::new(32)`, phát toàn bộ `messages` qua `dispatch`, thực hiện `undo()` tối đa `undo_steps` bước, tuần tự hóa trạng thái hiện tại bằng `to_wire_lines()`, giải mã ngược lại bằng `Model::from_wire_lines(...)` để xác minh bất biến, và trả về cặp `(trạng_thái_khôi_phục, chuỗi_wire)`.
   - Viết `#[test]` và `fn main()` kiểm chứng rằng một chuỗi 4 thông điệp (gồm cả `AddTask` mang dấu `|` và `SetFilter(Filter::Active)`) sau khi lùi 1 bước vẫn khôi phục khớp 100% với `history.current()`.

2. **Bài tập 2 (Trung bình — Lệnh IPC `export_tasks` Chặn Leo thang Đặc quyền Cửa sổ & Path Traversal)**:
   Sử dụng `AppFs`, `BackendCommand`, `Capability`, `CommandResult`, `IpcBridge` và `safe_relative_path` của crate `ch63`:
   - Định nghĩa kiểu `pub struct ExportTasksCommand { pub snapshot: String }` triển khai `BackendCommand` với tên lệnh `"export_tasks"`, yêu cầu quyền `Capability::WriteAppFile`.
   - Trong `run()`, bắt buộc đọc tham số `"name"`, chặn mọi đường dẫn nguy hiểm thông qua `fs.write_file(name, &self.snapshot)` (vốn kết hợp `safe_relative_path`, chống symlink thoát hộp cát và hạn mức bộ nhớ), trả `CommandResult::Ok(format!("đã xuất {saved_path}"))` khi thành công.
   - Viết `#[test]` và `fn main()` kiểm chứng ba kịch bản: (a) cửa sổ `"main"` xuất tệp hợp lệ `"exports/today.txt"` thành công và đọc lại được qua `ReadFileCommand`; (b) cửa sổ `"preview_untrusted"` chỉ có `Capability::ReadSystemInfo` bị từ chối quyền `WriteAppFile`; (c) các đường dẫn `../../etc/passwd`, `C:secret.txt`, và một symlink trỏ ra ngoài đều bị chặn sạch sẽ.

3. **Bài tập 3 (Nâng cao — Cầu Render Đích Đa Nền Tảng: Khung nhìn Ảo hóa `gpui` → Đường ống `wgpu` Chống `0 × 0` & HiDPI)**:
   Sử dụng `VirtualViewport`, `ColorRgba`, `DpiScale`, `GraphicsBackend`, `PipelineError`, `RenderCommand`, `SurfaceConfig` và `WgpuPipelineSim` của crate `ch63`:
   - Viết hàm `pub fn render_virtual_table_frame(gpu: &mut WgpuPipelineSim, backend: GraphicsBackend, logical_size: (u32, u32), scale: DpiScale, total_rows: usize, scroll_px: f32) -> Result<usize, PipelineError>` thực hiện:
     1. Cấu hình `SurfaceConfig` theo `backend`, `logical_size`, `scale` — nếu `logical_size` khiến bề mặt vật lý bằng `0` (trạng thái thu nhỏ cửa sổ), phải trả về ngay `Err(PipelineError::ZeroSizedSurface { .. })` mà không nộp lệnh nào lên GPU.
     2. Dùng `VirtualViewport::new(total_rows, 24.0, logical_size.1 as f32, 2)` để tính số dòng cần vẽ thật tại `scroll_px`.
     3. Ghi đầy đủ chuỗi `RenderCommand` (`BeginRenderPass`, `SetPipeline`, `BindUniform { offset: 256, size: 64 }`, `Draw { vertex_count: 6, instance_count: drawn as u32 }` nếu `drawn > 0`, `EndRenderPass`), nộp qua `gpu.submit_frame`, và trả về số dòng đã vẽ.
   - Viết `#[test]` và `fn main()` chứng minh: bảng `100.000` dòng trên màn hình macOS Retina (`1280 × 720`, `2.0x`) tạo bề mặt vật lý `2560 × 1440` và chỉ gửi đúng `34` instance cho GPU, trong khi trạng thái thu nhỏ `(0, 720)` bị chặn an toàn bằng `Err(PipelineError::ZeroSizedSurface { .. })` với `0` frame lỗi được nộp.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Tạo `let mut history = HistoryStore::new(32);`, duyệt `for msg in messages { history.dispatch(msg.clone()); }`. Sau đó chạy vòng lặp `for _ in 0..undo_steps { history.undo(); }` (nếu lùi quá số bước khả dụng thì `undo()` tự trả `false` một cách an toàn). Gọi `let wire = history.current().to_wire_lines();` rồi `let restored = Model::from_wire_lines(&wire)?;` và trả về `Ok((restored, wire))`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn export_after_undo_cycle(
    messages: &[Message],
    undo_steps: usize,
) -> Result<(Model, String), String> {
    let mut history = HistoryStore::new(32);
    for msg in messages {
        history.dispatch(msg.clone());
    }
    for _ in 0..undo_steps {
        if !history.undo() {
            break;
        }
    }
    let wire = history.current().to_wire_lines();
    let restored = Model::from_wire_lines(&wire)?;
    Ok((restored, wire))
}

#[test]
fn exercise_1_undo_cycle_and_wire_roundtrip_preserve_model() {
    let msgs = vec![
        Message::AddTask("Học | Tauri 2.0".into()),
        Message::AddTask("Xây dựng gpui".into()),
        Message::Toggle(1),
        Message::SetFilter(Filter::Active),
    ];
    // Lùi 1 bước -> hủy bỏ SetFilter(Active), quay lại Filter::All với Task #1 đã done.
    let (restored, wire) = export_after_undo_cycle(&msgs, 1).expect("khôi phục thành công");
    assert_eq!(restored.filter, Filter::All);
    assert_eq!(restored.tasks.len(), 2);
    assert!(restored.tasks[0].done);
    assert!(wire.contains("META|3|all"));
}

fn main() {
    let msgs = vec![
        Message::AddTask("Việc 1 | A".into()),
        Message::AddTask("Việc 2".into()),
        Message::Toggle(2),
    ];
    let (model, wire) = export_after_undo_cycle(&msgs, 1).expect("roundtrip hợp lệ");
    assert_eq!(model.pending_count(), 2);
    assert_eq!(Model::from_wire_lines(&wire).unwrap(), model);
    println!("Bài tập 1 hoàn tất: khôi phục {} việc sau undo!", model.tasks.len());
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Gọi `let Some(name) = args.get("name") else { return CommandResult::Failed(...); };` rồi chuyển thẳng xuống `fs.write_file(name, &self.snapshot)`. Vì `AppFs::write_file` nội bộ đã gọi `resolve_contained` (dùng `safe_relative_path` + theo dõi symlink + kiểm tra biên `app_data/`), bạn không bao giờ lặp lại logic kiểm tra đường dẫn bằng tay ở nhiều lệnh IPC khác nhau.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct ExportTasksCommand {
    pub snapshot: String,
}

impl BackendCommand for ExportTasksCommand {
    fn name(&self) -> &str {
        "export_tasks"
    }

    fn required_capability(&self) -> Capability {
        Capability::WriteAppFile
    }

    fn run(&self, args: &std::collections::HashMap<String, String>, fs: &mut AppFs) -> CommandResult {
        let Some(name) = args.get("name") else {
            return CommandResult::Failed("thiếu tên tệp xuất".into());
        };
        if safe_relative_path(name).is_none() {
            return CommandResult::Failed("đường dẫn xuất không hợp lệ".into());
        }
        match fs.write_file(name, &self.snapshot) {
            Ok(saved_path) => CommandResult::Ok(format!("đã xuất {saved_path}")),
            Err(err) => CommandResult::Failed(err),
        }
    }
}

#[test]
fn exercise_2_export_command_enforces_acl_and_sandbox() {
    let snapshot = Model::new()
        .update(Message::AddTask("Báo cáo Q4".into()))
        .to_wire_lines();

    let mut bridge = IpcBridge::new()
        .register(Box::new(ExportTasksCommand {
            snapshot: snapshot.clone(),
        }))
        .register(Box::new(ReadFileCommand))
        .with_window_caps("preview_untrusted", vec![Capability::ReadSystemInfo]);

    bridge
        .fs_mut()
        .register_symlink("bad_link", "../../etc/passwd")
        .unwrap();

    // 1. Cửa sổ chính xuất tệp an toàn thành công và đọc lại khớp nội dung
    let mut ok_args = std::collections::HashMap::new();
    ok_args.insert("name".into(), "exports/today.txt".into());
    assert_eq!(
        bridge.invoke_from("main", "export_tasks", ok_args.clone()),
        CommandResult::Ok("đã xuất app_data/exports/today.txt".into())
    );
    let mut read_args = std::collections::HashMap::new();
    read_args.insert("name".into(), "exports/today.txt".into());
    assert_eq!(bridge.invoke("read_file", read_args), CommandResult::Ok(snapshot));

    // 2. Cửa sổ phụ không có quyền WriteAppFile bị chặn tại lớp Capabilities
    assert!(matches!(
        bridge.invoke_from("preview_untrusted", "export_tasks", ok_args),
        CommandResult::Failed(ref msg) if msg.contains("thiếu quyền")
    ));

    // 3. Chặn đường dẫn leo thang & symlink trỏ ra ngoài hộp cát
    for evil in ["../../etc/passwd", "C:secret.txt", "bad_link"] {
        let mut bad_args = std::collections::HashMap::new();
        bad_args.insert("name".into(), evil.into());
        assert!(matches!(
            bridge.invoke("export_tasks", bad_args),
            CommandResult::Failed(_)
        ));
    }
}

fn main() {
    let mut bridge = IpcBridge::new().register(Box::new(ExportTasksCommand {
        snapshot: "META|1|all\n".into(),
    }));
    let mut a = std::collections::HashMap::new();
    a.insert("name".into(), "exports/ok.db".into());
    let res = bridge.invoke("export_tasks", a);
    assert_eq!(res, CommandResult::Ok("đã xuất app_data/exports/ok.db".into()));
    println!("Bài tập 2 hoàn tất: {:?}", res);
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Gọi `gpu.configure_surface(SurfaceConfig { backend, logical_width: logical_size.0, logical_height: logical_size.1, scale })?;` ngay ở bước đầu để bắt sớm trường hợp bề mặt `0 × 0` (trả về `Err(PipelineError::ZeroSizedSurface { .. })`). Sau đó khởi tạo `VirtualViewport::new(total_rows, 24.0, logical_size.1 as f32, 2)`, tính `drawn = vp.visible_range(scroll_px).len()`, đóng gói `RenderCommand` với `BindUniform { offset: 256, size: 64 }` (đúng bội số `256` byte) và `Draw { vertex_count: 6, instance_count: drawn as u32 }`, rồi gọi `gpu.submit_frame(&cmds)?;`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn render_virtual_table_frame(
    gpu: &mut WgpuPipelineSim,
    backend: GraphicsBackend,
    logical_size: (u32, u32),
    scale: DpiScale,
    total_rows: usize,
    scroll_px: f32,
) -> Result<usize, PipelineError> {
    gpu.configure_surface(SurfaceConfig {
        backend,
        logical_width: logical_size.0,
        logical_height: logical_size.1,
        scale,
    })?;

    let viewport = VirtualViewport::new(total_rows, 24.0, logical_size.1 as f32, 2).unwrap_or(
        VirtualViewport {
            total_items: total_rows,
            row_height_px: 24.0,
            viewport_height_px: 0.0,
            overscan: 2,
        },
    );
    let drawn = viewport.visible_range(scroll_px).len();

    let mut cmds = vec![
        RenderCommand::BeginRenderPass {
            clear: ColorRgba {
                r: 0.05,
                g: 0.06,
                b: 0.08,
                a: 1.0,
            },
        },
        RenderCommand::SetPipeline {
            label: "virtual_table_pipeline".into(),
        },
        RenderCommand::BindUniform {
            offset: 256,
            size: 64,
        },
    ];
    if drawn > 0 {
        cmds.push(RenderCommand::Draw {
            vertex_count: 6,
            instance_count: drawn as u32,
        });
    }
    cmds.push(RenderCommand::EndRenderPass);

    gpu.submit_frame(&cmds)?;
    Ok(drawn)
}

#[test]
fn exercise_3_virtual_table_frame_handles_hidpi_and_zero_minimize() {
    let mut gpu = WgpuPipelineSim::new();
    let retina = DpiScale::new(2.0).unwrap();

    // 1. Bảng 100.000 dòng trên macOS Retina: bề mặt vật lý 2560x1440, chỉ vẽ 34 dòng!
    let drawn = render_virtual_table_frame(
        &mut gpu,
        GraphicsBackend::Metal,
        (1280, 720),
        retina,
        100_000,
        1_200_000.0,
    )
    .expect("khung hình hợp lệ");
    assert_eq!(drawn, 34);
    assert_eq!(gpu.stats().physical_width, 2560);
    assert_eq!(gpu.stats().physical_height, 1440);
    assert_eq!(gpu.stats().frames_presented, 1);

    // 2. Thu nhỏ cửa sổ về 0x720 -> bị chặn bằng ZeroSizedSurface, không nộp frame lỗi!
    let err = render_virtual_table_frame(
        &mut gpu,
        GraphicsBackend::Dx12,
        (0, 720),
        DpiScale::new(1.5).unwrap(),
        100_000,
        0.0,
    );
    assert_eq!(
        err,
        Err(PipelineError::ZeroSizedSurface {
            physical_w: 0,
            physical_h: 1080
        })
    );
    assert_eq!(gpu.stats().frames_presented, 1);
}

fn main() -> Result<(), PipelineError> {
    let mut gpu = WgpuPipelineSim::new();
    let drawn = render_virtual_table_frame(
        &mut gpu,
        GraphicsBackend::Metal,
        (1280, 720),
        DpiScale::new(2.0).unwrap(),
        100_000,
        24_000.0,
    )?;
    assert_eq!(drawn, 34);
    println!("Bài tập 3 hoàn tất: vẽ {drawn} dòng thật trên bề mặt {}x{}!", gpu.stats().physical_width, gpu.stats().physical_height);
    Ok(())
}
```
</details>

---

*Tới đây bạn đã nối liền được toàn bộ tầng ứng dụng từ Backend ([Chương 61](./chuong_61.md)), Frontend WebAssembly ([Chương 62](./chuong_62.md)) tới Desktop & Đa nền tảng bằng chung một lõi Rust thuần túy. Ở [Chương 64](./chuong_64.md), chúng ta sẽ lật nắp ca-pô đi xuống tầng nền tảng nhất của máy tính: nhân Hệ điều hành, bộ lập lịch CPU, bộ nhớ ảo và phát hiện bế tắc. Quay lại [Mục lục](./SUMMARY.md).*

---

## Tài liệu gốc & Đọc thêm

1. Tokio Contributors — *`axum` Web Framework & Extractor Architecture* (<https://docs.rs/axum/>).
2. The Rust and WebAssembly Working Group — *The Rust and WebAssembly Book* (<https://rustwasm.github.io/docs/book/>) & *Leptos Reactive Book*.
3. Evan Czaplicki — *The Elm Architecture (TEA)*, *Tauri 2.0 Architecture* & *Learn `wgpu`*.
