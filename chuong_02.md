# Chương 02: Bắt đầu với Rust & Cargo: Cài đặt và chương trình đầu tiên (Getting Started with Rust & Cargo: Installation and First Program)

## Giới thiệu & Mục tiêu học tập

Ở [Chương 01](./chuong_01.md), bạn đã thấy CPU thực thi mã máy nhị phân trên thanh ghi, và `rustc` dịch mã nguồn Rust thành tệp thực thi gốc trước khi chương trình chạy. Nhưng khi bước vào dự án thực tế — nơi một ứng dụng nhỏ có thể kéo theo `50` đến `200` thư viện cộng đồng — câu hỏi sống còn lập tức xuất hiện: **làm thế nào để dự án biên dịch giống hệt nhau trên máy bạn, máy đồng đội và máy chủ CI mà không rơi vào ác mộng *"trên máy tôi vẫn chạy bình thường"*?**

Ngoài ra, rất nhiều lập trình viên mới thử đo tốc độ thuật toán bằng `cargo run` rồi thất vọng vì Rust chạy chậm tương đương ngôn ngữ thông dịch, chỉ vì quên một lá cờ duy nhất: `--release` (độ tối ưu LLVM từ mức `0` nhảy lên mức `3`, thường nhanh hơn **`20`–`50` lần**). Hiểu sâu cơ chế `rustup`, **Cargo**, tệp kê khai `Cargo.toml`, tệp khóa `Cargo.lock`, quy tắc phiên bản SemVer `^` và hệ thống định dạng đầu ra chuẩn là chìa khóa để bạn làm chủ quy trình kỹ nghệ Rust chuyên nghiệp.

Mục tiêu học tập của chương này:
- Phân biệt rõ vai trò của `rustup`, `cargo` và `rustc` trong quy trình xây dựng phần mềm.
- Hiểu cấu trúc thư mục chuẩn của một gói Cargo và thư mục cache `target/`.
- Nắm vững quy tắc ghép phiên bản SemVer caret `^` giữa `Cargo.toml` và `Cargo.lock`.
- Chọn đúng lệnh `cargo check`, `cargo build`, `cargo test` và chế độ `--release`.
- Định dạng bảng biểu, hệ cơ số và tách luồng `stdout` với `stderr` sạch sẽ.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung hệ sinh thái phát triển phần mềm Rust như một **xưởng chế tạo thiết bị chính xác đạt chuẩn ISO**, gồm 4 thành phần tách biệt rạch ròi trách nhiệm:

```
┌─────────────────────────────────────────────────────────────────────────────────────┐
│                     XƯỞNG CHẾ TẠO RUST & DÂY CHUYỀN CARGO                           │
├─────────────────────────────────────────────────────────────────────────────────────┤
│  NGƯỜI QUẢN ĐỐC (CARGO) │    KỸ SƯ KIỂM ĐỊNH (RUSTC)     │ BẢN KÊ KHAI (Cargo.toml) │
│                         │                                │                          │
│ - Dựng khung xưởng mới  │ - Soi từng chi tiết kiểu và    │ - Ghi tên, phiên bản     │
│   (`cargo new`)         │   bộ nhớ trước khi xuất xưởng  │ - Edition (`2024`)       │
│ - Tải đúng phụ tùng từ  │ - Không bao giờ cho phế phẩm   │ - Dải tương thích        │
│   kho `crates.io`       │   lọt ra thành phẩm nhị phân   │   phụ tùng (`^1.0.2`)    │
│ - Tái sử dụng phôi cũ   │ - In chẩn đoán màu + gợi ý     │ - Kèm biên bản khóa lô   │
│   trong `target/`       │   sửa chính xác tới từng ký tự │   (`Cargo.lock`)         │
└─────────────────────────┴────────────────────────────────┴──────────────────────────┘
```

- **`rustup` là Ban quản lý Dây chuyền & Công cụ**: Không phải máy nào cũng chỉ dùng đúng một phiên bản nhà máy. `rustup` giữ cho bạn bộ cài chuẩn (`stable`), bản thử nghiệm (`beta`), bản rò tính năng (`nightly`), công cụ soi lỗi (`clippy`), máy là phẳng định dạng (`rustfmt`) và cả đầu xuất sang vi điều khiển ARM hoặc `wasm32-wasip1` chạy thẳng trong trình duyệt.
- **`Cargo.toml` là Danh mục đặt hàng theo chuẩn tương thích**: Bạn ghi `serde = "1.0.219"`. Điều này giống như đặt ốc vít *"đường kính 10mm, thế hệ 1.x từ 1.0.219 trở lên — miễn chưa sang thế hệ 2.0.0 gây thay đổi ren"*.
- **`Cargo.lock` là Biên bản niêm phong số sê-ri từng con ốc**: Khi dây chuyền lắp ráp chạy thành công hôm nay với `serde 1.0.225`, Cargo ghi cứng số hiệu `1.0.225` vào `Cargo.lock`. Ngày mai hay một năm sau, đồng đội kéo repo về chạy lại vẫn nhận **từng byte phụ thuộc giống hệt**, không bất ngờ gãy build dù kho `crates.io` vừa có bản vá mới.
- **Hai dây chuyền song song (`Debug` vs `Release`)**: Dây chuyền `dev` lắp ráp siêu nhanh để kỹ sư thử đi thử lại hàng trăm lần mỗi giờ (`opt-level = 0`, chèn cảm biến tràn số ở mọi phép cộng). Dây chuyền `release` dồn thời gian chạy hàng chục lượt tối ưu LLVM (`opt-level = 3`) để ra thành phẩm nhẹ và nhanh tối đa khi bàn giao cho người dùng cuối.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bộ ba Công cụ Cốt lõi: `rustup`, `cargo`, và `rustc`

Một trong những lý do cộng đồng lập trình hệ thống yêu thích Rust là bộ công cụ chuẩn đi kèm đồng nhất toàn cầu, tránh tình trạng phân mảnh công cụ dựng dự án như `Makefile` + `CMake` + `Ninja` + `Conan`/`vcpkg` bên C/C++ hay `pip`/`venv`/`poetry`/`uv` bên Python:

1. **`rustup` — Trình quản lý Chuỗi công cụ (*Toolchain Multiplexer*)**:
   - Cho phép cài đặt song song nhiều kênh phát hành (`stable` mỗi 6 tuần, `beta`, `nightly`) và chuyển đổi tức thì theo từng thư mục dự án thông qua tệp `rust-toolchain.toml`.
   - Cài đặt *compilation targets* để biên dịch chéo (*cross-compilation*): ví dụ `rustup target add wasm32-wasip1` cho phép chính chiếc máy macOS/Windows/Linux của bạn xuất ra tệp `.wasm` chuẩn WASI chạy trong hộp cát WebAssembly (chính là cơ chế giúp các crate thuật toán của giáo trình này vận hành đồng nhất cả dưới CLI lẫn trình duyệt web).
   - Quản lý các thành phần thiết yếu (*components*): `rustfmt` (tự động định dạng chuẩn cộng đồng), `clippy` (hơn `700` luật phân tích tĩnh bắt lỗi logic và phi chuẩn mực), và `rust-analyzer` (máy chủ ngôn ngữ LSP cấp gợi ý kiểu trực tiếp trong IDE).

2. **`cargo` — Trình quản lý Gói & Hệ thống Xây dựng (*Package Manager & Build Orchestrator*)**:
   - Đảm nhận toàn bộ vòng đời dự án: tạo khung thư mục, giải đồ thị phụ thuộc từ [crates.io](https://crates.io), kiểm tra tính tương thích phiên bản, lập lịch biên dịch song song từng crate con vào bộ nhớ đệm `target/`, chạy bộ kiểm thử (`cargo test`), tạo tài liệu HTML (`cargo doc`), và xuất bản gói (`cargo publish`).
   - Hỗ trợ **Workspace** (như chính thư mục `code/Cargo.toml` của kho `learn-rs` đang quản lý `129` crate thành viên dùng chung một tệp `Cargo.lock` và một thư mục `target/`).

3. **`rustc` — Trình biên dịch Mã nguồn Rust (`--edition 2024`)**:
   - Nhận tệp gốc crate (`src/main.rs` cho chương trình thực thi *binary crate*, hoặc `src/lib.rs` cho thư viện *library crate*) — không bao giờ biên dịch từng tệp `.rs` rời rạc một cách mù quáng như C (`gcc a.c b.c`). Cả một crate là **đơn vị biên dịch nhỏ nhất** mà `rustc` dùng để dựng cây mô-đun, kiểm tra quyền sở hữu và tạo IR cho LLVM tối ưu hóa liên hàm (*interprocedural optimization*).

### 2. Dấu vết Điều phối của Cargo (*Build Pipeline & Caching Trace*)

Khi bạn gõ `cargo run` trong một dự án có phụ thuộc ngoài, Cargo không nhảy thẳng vào gọi `rustc src/main.rs`. Hãy quan sát tuần tự 5 bước nội bộ diễn ra phía sau màn hình:

```text
[Bước 1: Đọc cấu hình]     Cargo.toml (edition="2024") + Cargo.lock (nếu đã có)
         │
         ▼
[Bước 2: Giải đồ thị]      Khớp khoảng SemVer (^) -> khóa danh sách crate & phiên bản exact
         │
         ▼
[Bước 3: So khớp dấu vân]  Kiểm tra fingerprint (mã hash nguồn + cờ rustc + env) trong target/debug/
         │                 ├── Nếu khớp 100%: bỏ qua biên dịch lại (0.0s)!
         │                 └── Nếu lệch: biên dịch crate lá -> crate trung gian -> crate gốc
         ▼
[Bước 4: Gọi rustc + LLVM] Frontend kiểm tra kiểu & Borrow Checker -> LLVM IR -> mã máy
         │
         ▼
[Bước 5: Liên kết & Chạy]  Liên kết các tệp đối tượng -> target/debug/<tên_app> -> thực thi!
```

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Bạn vừa sửa một dòng bên trong `src/main.rs` và muốn kiểm tra xem code có lỗi cú pháp, lỗi kiểu dữ liệu hay lỗi Borrow Checker không. Giữa `cargo check` và `cargo build`, lệnh nào nhanh hơn đáng kể và tại sao?

- **Phân tích**: **`cargo check` nhanh hơn rõ rệt** (thường nhanh gấp `2`–`5` lần ở dự án trung bình và lớn). Nguyên nhân nằm ở **Bước 4**: `cargo check` cho chạy đầy đủ Frontend của `rustc` (phân tích từ vựng, dựng AST/HIR, suy luận kiểu, và Borrow Checker tại tầng MIR), **sau đó dừng lại và bỏ qua hoàn toàn pha LLVM sinh mã máy tối ưu và pha Linker**!
- Lưu ý quan trọng: `cargo check` **không sinh ra tệp thực thi mới** trong `target/debug/`. Vì vậy nó hoàn hảo cho vòng lặp viết mã – sửa lỗi liên tục trước khi bạn sẵn sàng chạy `cargo test` hoặc `cargo run`.
</details>

### 3. Giải phẫu `Cargo.toml`, `Cargo.lock` & Quy tắc Phiên bản *SemVer Caret (`^`)*

Khi mở một dự án thực tế như `code/ch02/Cargo.toml`, phần kê khai tối giản chứa các khóa nền tảng dưới bảng `[package]`:

```toml
[package]
name = "ch02"         # Tên gói (chỉ chữ cái ASCII, số, '-', '_'; thư viện đổi '-' thành '_')
version = "0.1.0"     # Phiên bản theo chuẩn Semantic Versioning: MAJOR.MINOR.PATCH
edition = "2024"      # Phiên bản ngôn ngữ (Edition): 2015, 2018, 2021, hoặc 2024

[dependencies]
# Mặc định Cargo hiểu "1.2.3" là ràng buộc caret "^1.2.3"
```

#### Tại sao phải phân biệt Rust Version (`rustc 1.xx`) và Rust Edition (`2024`)?
- **`rustc` phiên bản mới** liên tục cải tiến hiệu năng và thêm hàm chuẩn mà **không làm hỏng mã cũ** (cam kết *Stability Without Stagnation*).
- **Edition (`2015`, `2018`, `2021`, `2024`)** là các mốc đóng gói những từ khóa mới hoặc quy tắc tiện lợi hơn (ví dụ Rust `2024` bổ sung chuẩn `let`-chains `if let ... && ...`, giữ từ khóa `gen`, cập nhật quy tắc vòng đời tạm thời trong `if let`, và `unsafe extern`). Một crate viết theo `edition = "2024"` vẫn **liên kết mượt mà** với một thư viện cộng đồng viết từ `edition = "2018"` trong cùng một tệp nhị phân!

#### Quy tắc Toán học của Ràng buộc Caret (`^`) trong Cargo
Khi bạn ghi `foo = "1.2.3"` (viết tắt của `^1.2.3`), Cargo áp dụng quy tắc tương thích Semantic Versioning dựa trên **thành phần khác 0 đầu tiên từ trái sang phải**:

| Khai báo trong `Cargo.toml` | Khoảng phiên bản được Cargo chấp nhận | Vì sao Cargo chọn giới hạn trên đó? |
|---|---|---|
| `"1.2.3"` (`major > 0`) | $[1.2.3,\ 2.0.0)$ | Trong SemVer `>= 1.0`, mọi thay đổi phá vỡ API chỉ được phép tăng `MAJOR`. `1.9.9` hợp lệ, `2.0.0` bị chặn. |
| `"0.2.3"` (`major == 0, minor > 0`) | $[0.2.3,\ 0.3.0)$ | Trước bản `1.0`, các tác giả thường đưa thay đổi phá vỡ API ngay khi tăng `MINOR`. Vì vậy `0.3.0` **không tương thích** với `^0.2.3`. |
| `"0.0.4"` (`0.0.p`) | $[0.0.4,\ 0.0.5)$ (chỉ đúng `0.0.4`) | Giai đoạn sơ khai `0.0.x`, thậm chí mỗi bản vá `PATCH` đều có thể thay đổi giao diện công khai. |

#### Có nên commit tệp `Cargo.lock` lên Git không?
- **Dự án nhị phân thực thi (*binary crate*, workspace ứng dụng như kho `learn-rs` này)**: **Bắt buộc commit `Cargo.lock`**! Nếu bỏ qua `Cargo.lock`, bản build hôm nay và bản build CI ngày mai có thể âm thầm tải phiên bản `patch`/`minor` khác nhau, thậm chí dính lỗ hổng CVE mới hoặc lỗi biên dịch không tái lập được.
- **Dự án thư viện thuần túy (*library crate* đăng lên `crates.io`)**: Thư viện thường không xuất bản `Cargo.lock` theo gói thư viện để người tiêu dùng cuối có thể giải chung một đồ thị phụ thuộc duy nhất cho toàn ứng dụng.

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Tệp `Cargo.toml` của bạn ghi `miniflag = "0.2.3"`. Đồng nghiệp vừa đẩy bản cập nhật `Cargo.lock` nâng `miniflag` lên `0.3.0` và cho rằng *"chỉ tăng số giữa chứ chưa lên 1.0 mà"*. Theo quy tắc `SemVer::matches_caret` trong Cargo, `0.3.0` có thỏa `^0.2.3` không?

- **Phân tích**: **Không thỏa (`false`)!** Vì `major == 0`, thành phần khác không đầu tiên là `minor = 2`. Khoảng tương thích của `^0.2.3` là nửa khoảng $[0.2.3,\ 0.3.0)$ — tức bị khóa chặt trong nhánh `0.2.x`. Cargo sẽ **từ chối dùng `0.3.0`** cho ràng buộc `"0.2.3"`, trừ khi bạn chủ động sửa `Cargo.toml` thành `"0.3.0"` hoặc `">=0.2.3, <0.4.0"`. Đây chính là tình huống minh họa trong `code/ch02/src/main.rs` (`verify_lock_compatibility`).
</details>

### 4. Bản đồ Các Lệnh Cargo Hàng ngày & Hồ sơ `Debug` vs `Release`

| Câu lệnh Cargo | Mục đích & Tác động thực tế | Đường dẫn sản phẩm & Đặc tính |
|---|---|---|
| `cargo new app` | Tạo dự án thực thi mới (kèm `.git`, `Cargo.toml`, `src/main.rs`) | Thêm `--lib` nếu tạo thư viện (`src/lib.rs`) |
| `cargo init` | Khởi tạo Cargo bên trong thư mục mã nguồn đã tồn tại sẵn | Giữ nguyên kho Git hiện hành |
| `cargo check` | Kiểm tra cú pháp, suy luận kiểu và Borrow Checker | Không sinh binary; vòng lặp phản hồi nhanh nhất |
| `cargo build` | Biên dịch chế độ `dev` mặc định | Sinh tệp tại `target/debug/<tên>`; giữ kiểm tra tràn số + debug symbol |
| `cargo build --release` | Biên dịch chế độ sản xuất (`--release`) | Sinh tệp tại `target/release/<tên>`; bật `opt-level = 3`, **tắt** `overflow_checks` |
| `cargo run` | Tự `build` (nếu mã đổi) rồi thực thi ngay | Truyền tham số cho app sau dấu `--`: `cargo run -- --port 8080` |
| `cargo test` | Biên dịch và chạy toàn bộ `#[test]` + test tích hợp + doc-test | Chạy song song đa luồng (mỗi crate tất định); lọc bằng `cargo test <tên>` |
| `cargo fmt --check` | Kiểm tra chuẩn định dạng cộng đồng | Chạy `cargo fmt` để tự động căn chỉnh lề, dấu cách chuẩn |
| `cargo clippy -- -D warnings` | Quét lint logic/hiệu năng, coi mọi cảnh báo là lỗi CI | Bắt lỗi kiểu `0.1 == 0.1` float, ép kiểu thừa, lặp kém hiệu quả |
| `cargo doc --open` | Sinh tài liệu HTML cục bộ từ bình luận `///` | Hoạt động hoàn toàn ngoại tuyến cho toàn bộ dependencies của bạn |

#### Khác biệt Sinh tử giữa `Debug` (`dev`) và `Release`
Như bảng cấu hình `BuildProfile` trong `code/ch02/src/main.rs`:
1. **`Debug` (`opt-level = "0"`, `overflow_checks = true`, `debug_assertions = true`)**:
   - Không tối ưu vòng lặp hoặc nội tuyến hàm (*inlining*) -> dễ gắn trình gỡ lỗi (`lldb`/`gdb`/`rust-lldb`), thời gian biên dịch nhanh.
   - Mọi phép toán số nguyên tràn dải (như `255_u8 + 1`) đều **panic ngay lập tức** để lộ bug.
   - Mọi `debug_assert!()` đều thực thi.
2. **`Release` (`opt-level = "3"`, `overflow_checks = false`, `debug_assertions = false`)**:
   - LLVM chạy toàn bộ phép tối ưu hóa vector SIMD, unroll vòng lặp, loại bỏ biến thừa (*dead code elimination*) và nội tuyến.
   - **Cảnh báo quan trọng**: Phép `+`, `-`, `*` trên số nguyên **không còn panic khi tràn** mà quay vòng Bù 2 thầm lặng! Nếu logic nghiệp vụ cần bắt tràn cả ở bản phát hành (ví dụ tài chính hay dung lượng bộ nhớ), hãy luôn dùng `.checked_add()` như ta sẽ phân tích sâu ở [Chương 03](./chuong_03.md).

### 5. Định dạng Văn bản (`println!`, `format!`) & Luồng Chuẩn Unix (`stdout` vs `stderr`)

Macro định dạng của Rust không dùng chuỗi định dạng dễ gây lỗi bảo mật như `%s %d` của `printf` trong C (nơi truyền sai kiểu làm rò rỉ bộ nhớ Stack). `rustc` **kiểm tra khớp số lượng và trait kiểu ngay lúc biên dịch**:

| Cú pháp đặt chỗ | Ý nghĩa & Trait yêu cầu | Ví dụ đầu ra với giá trị mẫu |
|---|---|---|
| `{}` | Định dạng thân thiện người dùng (`std::fmt::Display`) | `println!("{}", 255)` → `255` |
| `{:?}` / `{:#?}` | Định dạng gỡ lỗi cho lập trình viên (`std::fmt::Debug`, `#` xuống dòng đẹp) | `println!("{:?}", vec![1, 2])` → `[1, 2]` |
| `{:08b}` / `{:#X}` / `{:#o}` | Nhị phân đệm `0` đủ 8 bit / Thập lục phân tiền tố `0x` / Bát phân `0o` | `255` → `11111111` / `0xFF` / `0o377` |
| `{:<14}` / `{:>14}` | Căn trái đủ 14 cột / Căn phải đủ 14 cột | Dựng bảng báo cáo CLI thẳng hàng tuyệt đối |
| `{:.2}` | Làm tròn hiển thị đúng `2` chữ số sau dấu phẩy cho `f32`/`f64` | `3.14159` → `3.14` |

#### Đừng trộn `stdout` (`println!`) với `stderr` (`eprintln!` / `dbg!`)
Khi bạn chạy một công cụ CLI trong đường ống shell như `cargo run -q --release > report.json`:
- Dữ liệu thành phẩm (bảng kết quả, JSON, CSV) đi qua **`stdout` (`println!`)** để tiến trình kế tiếp đọc vào.
- Nhật ký tiến trình, thông báo lỗi, và giá trị soi của macro **`dbg!(expr)`** đi qua **`stderr` (`eprintln!`)** để không làm hỏng dữ liệu JSON ở `stdout`!
- Điểm hay độc đáo của `dbg!(x)`: ngoài việc ghi file/dòng/tên biểu thức ra `stderr`, `dbg!` **trả về chính giá trị `x`**, nên bạn có thể kẹp ngay giữa biểu thức `let area = dbg!(w * 2) * h;` rồi xóa bọc `dbg!` sau khi sửa xong bug.

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Nếu viết lệnh `cargo run -p ch02 > out.txt` và trong mã nguồn bạn dùng `println!("Tài liệu sẵn sàng")` và `eprintln!("Debug: đang nạp")`, mỗi dòng sẽ nằm ở đâu? Và nếu chạy trên chuỗi UTF-8 tiếng Việt `"{:<10}"` trên đầu cuối, Rust đếm độ rộng căn lề theo `byte` hay theo `char`?

- **Phân tích**: `Tài liệu sẵn sàng` đi vào tệp `out.txt` qua luồng `stdout`; dòng `Debug: đang nạp` vẫn in ra màn hình Terminal vì đi qua luồng `stderr` độc lập (nếu không dùng `2>`).
- Trong macro định dạng chuẩn của Rust, bộ đệm căn lề `{:<10}` đếm theo số **`char` (Unicode scalar values)**, **không phải** số byte thô — nên chữ `"Hoàn thành"` (10 ký tự Unicode, nhiều hơn 10 byte UTF-8) vẫn căn cột ngay ngắn với chuỗi `"Cargo"` mà không bị lệch cột như hàm `printf` C!
</details>

### 6. Cargo Workspaces, Cờ Tính năng (*Feature Flags*), Bộ đệm `target/` & Kỷ luật `--locked`

Khi ứng dụng lớn dần vượt quá một crate đơn lẻ, việc tách phần lõi thuật toán, giao diện CLI và bộ kiểm thử thành nhiều crate tách biệt trong cùng kho mã nguồn được Cargo chuẩn hóa bằng cơ chế **Workspace**:

- **Một tệp `Cargo.toml` gốc chứa `[workspace]`**: Khai báo `members = ["ch01", "ch02", ...]`, tương tự chính thư mục `code/` của kho `learn-rs` đang quản lý `129` crate thành viên.
- **Chia sẻ duy nhất một `Cargo.lock` và một `target/`**: Mọi thành viên trong Workspace dùng chung một phiên bản phụ thuộc thống nhất và dùng chung sản phẩm biên dịch trung gian trong `target/` — giúp bạn chuyển từ crate này sang crate khác mà không phải tải hay dịch lại từ đầu.
- **Lá cờ `--locked` và `--offline` trên CI**: Khi chạy `cargo test --workspace --locked`, Cargo từ chối tự ý cập nhật `Cargo.lock` nếu thấy cấu hình lệch — biến sai lệch phụ thuộc thành lỗi lộ rõ ngay trên CI thay vì âm thầm đổi phiên bản thư viện trong lúc phát hành.

Bên dưới nắp ca-pô, Cargo tái sử dụng kết quả trong thư mục `target/` dựa trên **dấu vân tay (*fingerprint*)** của từng đơn vị biên dịch:
1. Chỉ cần thay đổi cờ môi trường `RUSTFLAGS`, biến `edition`, một feature flag (`--features ...` hoặc `--no-default-features`), hoặc nâng cấp phiên bản `rustc`, dấu vân tay thay đổi và Cargo chỉ dịch lại các phần chịu ảnh hưởng.
2. Feature flags trong `Cargo.toml` giúp tắt các thành phần nặng (như runtime mạng hay log màu) khi xuất sang môi trường thu gọn `wasm32-wasip1`, giữ cho cùng một mã nguồn vừa biên dịch bản gốc tốc độ cao vừa chạy được trong hộp cát trình duyệt.
3. Thư mục `target/` có thể phình hàng gigabyte sau nhiều tuần thực hành qua hàng chục nhánh; đừng bao giờ commit `target/` lên Git, và định kỳ có thể chạy `cargo clean` (hoặc `cargo clean -p <tên_crate>`) để thu hồi dung lượng ổ cứng mà không ảnh hưởng tới bất kỳ dòng mã nguồn nào.

Cuối cùng, hãy rèn thói quen chạy bộ ba kiểm chứng **trước mọi lần commit**: `cargo fmt --all --check` bảo đảm thẩm mỹ thống nhất không tranh cãi trong pull request; `cargo clippy --workspace --all-targets --locked -- -D warnings` soi từng phép ép kiểu thừa hay vòng lặp dễ bug; và `cargo test --workspace --locked` chứng minh cả mã thực thi, unit tests lẫn ví dụ trong tài liệu `///` (*doctests*) đều hoạt động đồng nhất trên mọi hệ điều hành.

### 7. Đối chiếu Liên Hệ sinh thái & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh quy trình | `C / C++ (CMake)` | `Python (pip/venv)` | `Node.js (npm)` | `Rust 2024 (Cargo)` |
|---|---|---|---|---|
| **Khai báo gói** | `CMakeLists.txt` (thủ công) | `pyproject.toml` | `package.json` | `Cargo.toml` (chuẩn duy nhất) |
| **Khoá cây phụ thuộc** | Thường thiếu / tự dựng `Conan` | `requirements.txt` / `uv.lock` | `package-lock.json` | `Cargo.lock` (tự động, tích hợp sẵn) |
| **Môi trường cách ly** | Xung đột thư viện hệ thống | Cần tạo `venv` mỗi dự án | Thư mục `node_modules/` khổng lồ | Biên dịch tĩnh vào crate con, không cần `venv` |
| **Test & Linter gốc** | Tự gắn GoogleTest + clang-tidy | Tự cài `pytest` + `ruff` | Tự cài `vitest` + `eslint` | Tích hợp sẵn `cargo test` + `cargo clippy` |
| **Tài liệu ngoại tuyến** | Tùy thư viện (Doxygen) | `help()` hạn chế | Phải lên mạng đọc docs | `cargo doc --open` cho 100% crates sử dụng |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Chạy `cargo build` liên tục thay vì `cargo check` khi đang gõ code**:
   - ❌ **Đối mẫu**: Mỗi lần sửa 1 dòng lại gọi `cargo build` hoặc `cargo run`, buộc LLVM sinh mã máy lặp đi lặp lại dù vẫn còn lỗi kiểu dữ liệu.
   - ✅ **Chuẩn mực**: Dùng `cargo check` (hoặc `rust-analyzer` trong IDE) để vượt qua Frontend/Borrow Checker trong vài trăm mili-giây, chỉ gọi `cargo test` / `cargo run` khi cần xác thực hành vi chạy thật.
2. **Đo benchmark hiệu năng trên bản `Debug` hoặc xóa `Cargo.lock` khỏi ứng dụng**:
   - ❌ **Đối mẫu**: Kết luận Rust chậm khi đo lúc chạy `cargo run` không có `--release`, hoặc đưa `Cargo.lock` của project app vào `.gitignore`.
   - ✅ **Chuẩn mực**: Luôn benchmark với `cargo run --release` (với cảnh giác rằng `overflow_checks` đã tắt) và **luôn commit `Cargo.lock`** đối với mọi binary/workspace.
3. **Dùng chuỗi `+` nối thủ công cho thông báo nhiều cột**:
   - ❌ **Đối mẫu**: Tự cắt nối `s + " | " + &num.to_string()` vừa phân bổ nhiều chuỗi rác trên Heap vừa rối mắt.
   - ✅ **Chuẩn mực**: Dùng `println!` / `format!` với bộ căn lề `{:<width}` — trình biên dịch kiểm tra tĩnh toàn bộ đối số và tối ưu cấp phát một lần.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy chạy lần lượt 5 thí nghiệm độc lập dưới đây (ngay trong WASM Lab hoặc đối chiếu với crate `ch02`).

### Thí nghiệm 1: `println!` giữ chỗ theo vị trí, theo tên biến & hệ cơ số

```rust
fn main() {
    let crate_name = "ch02_demo";
    let edition = 2024;
    // Tự nội suy tên biến trong ngoặc `{crate_name}` (từ Rust 1.58+)
    println!("Dự án {crate_name} chạy chuẩn Rust {edition}");

    let val: u8 = 0xA5;
    println!("Thập phân={val}, Nhị phân={val:08b}, Hex={val:#X}, Bát phân={val:#o}");
}
```

### Thí nghiệm 2: Tách luồng `stdout`, `stderr` và soi giá trị trung gian bằng `dbg!`

```rust
fn main() {
    let width = 12;
    let height = 5;
    // dbg! in ra stderr kèm tên tệp & dòng, rồi trả nguyên giá trị `width * 2` về cho biểu thức!
    let perimeter = dbg!(width * 2) + dbg!(height * 2);
    println!("Chu vi khung (stdout) = {perimeter}");
    eprintln!("Nhật ký vận hành (stderr): hoàn tất phép tính");
}
```

### Thí nghiệm 3: Phân tích quy tắc SemVer Caret (`^`) của Cargo

```rust
fn caret_matches(installed: (u32, u32, u32), req: (u32, u32, u32)) -> bool {
    if installed < req {
        return false;
    }
    if req.0 > 0 {
        installed.0 == req.0
    } else if req.1 > 0 {
        installed.0 == 0 && installed.1 == req.1
    } else {
        installed == req
    }
}

fn main() {
    assert!(caret_matches((1, 9, 0), (1, 2, 3)));   // [1.2.3, 2.0.0)
    assert!(!caret_matches((2, 0, 0), (1, 2, 3)));  // Tăng major -> không khớp
    assert!(!caret_matches((0, 3, 0), (0, 2, 3)));  // Trước 1.0: tăng minor là breaking!
    assert!(caret_matches((0, 0, 4), (0, 0, 4)));   // 0.0.p chỉ khớp chính xác bản đó
    println!("SemVer caret checks passed!");
}
```

### Thí nghiệm 4: Dựng bảng căn lề thẳng hàng tuyệt đối với Unicode tiếng Việt

```rust
fn main() {
    let rows = [
        ("cargo check", "Kiểm tra kiểu & borrow", "Siêu nhanh"),
        ("cargo build", "Build chế độ dev", "opt-level 0"),
        ("cargo build -r", "Build phát hành", "opt-level 3"),
    ];
    println!("| {:<15} | {:<25} | {:>12} |", "LỆNH CARGO", "MỤC ĐÍCH", "GHI CHÚ");
    for (cmd, desc, note) in rows {
        println!("| {cmd:<15} | {desc:<25} | {note:>12} |");
    }
}
```

### Thí nghiệm 5: Nhận biết khác biệt biên dịch Debug vs Release qua `cfg!(debug_assertions)`

```rust
fn main() {
    let profile = if cfg!(debug_assertions) {
        "Debug (dev): giữ overflow_checks & debug_assert!"
    } else {
        "Release (--release): bật LLVM opt-level=3, tắt debug_assert!"
    };
    println!("Chế độ đang chạy hiện tại: {profile}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch02/src/main.rs`)**: Cài đặt hoàn chỉnh bộ phân tích `SemVer`, kiểm định `MiniManifest` (`Cargo.toml`), đối chiếu `Cargo.lock` (`verify_lock_compatibility`), mô hình `BuildProfile` và định dạng hệ cơ số/bảng biểu kèm **22 unit tests**. Chạy `cd code && cargo run -p ch02` và `cd code && cargo test -p ch02` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch02` & Bất biến Cần Kiểm chứng

Thay vì dừng lại ở một hàm `main` in chuỗi `"Hello, world!"`, crate `code/ch02/src/main.rs` mô hình hóa toàn bộ hạt nhân kỹ thuật của Cargo ngay bằng Rust thuần `std` (`#![forbid(unsafe_code)]`):
1. **`SemVer::parse` và `matches_caret`**: Tự tách và kiểm định từng phần `major.minor.patch` theo đúng đặc tả nửa khoảng của Cargo — bảo đảm các gói có tiền tố `^` không tự động chấp nhận bản nâng cấp phá vỡ tương thích (đặc biệt là cái bẫy `0.2.3` nâng lên `0.3.0` trước mốc `1.0`). Hơn nữa, dẫn xuất `PartialOrd, Ord` giúp bộ so sánh phiên bản chạy chính xác theo thứ tự từ điển `(major, minor, patch)` mà không cần viết thủ công các hàm so sánh dài dòng.
2. **`MiniManifest::parse` và `verify_lock_compatibility`**: Minh họa nguyên tắc thiết kế phòng thủ khi đọc tệp cấu hình văn bản: bỏ qua bình luận `#`, xác thực tên crate ASCII hợp lệ, khóa danh sách `edition` chuẩn (`2015`, `2018`, `2021`, `2024`), từ chối phụ thuộc khai báo trùng lặp, và trả về chẩn đoán rõ số dòng khi thiếu dấu `=`. Sau đó `verify_lock_compatibility` đối chiếu danh sách đã phân tích với ảnh chụp `Cargo.lock` để phát hiện ngay phụ thuộc bị lệch phiên bản tương thích.
3. **`BuildProfile` và Hệ thống Định dạng (`render_aligned_table`)**: Đóng gói thông số thực tế giữa `Debug`, `Release` và `ReleaseSmall`, giúp bạn tự viết bài kiểm thử xác nhận hành vi của hệ thống dựng thay vì chỉ đọc lý thuyết suông, đồng thời luyện tập cú pháp căn cột Unicode `{:<width}` và hệ cơ số nhị phân/hex/oct chuẩn xác. Bộ `22` unit tests đi kèm bảo phủ cả dữ liệu chuẩn, phiên bản lệch ranh giới, khóa thiếu và cú pháp TOML hỏng.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi / Tình huống | Thông báo mẫu từ `rustc` / `cargo` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0423** | `expected function, found macro 'println'` | Quên dấu chấm than `!` khi gọi macro như `println`, `eprintln`, `format`, `dbg`. | Thêm `!` ngay sau tên macro: `println!("...")`. |
| **E0425** | `cannot find value '...' in this scope` | Tham chiếu tên biến viết sai chính tả hoặc đặt bên trong `{name}` khi biến chưa khai báo. | Kiểm tra chính tả biến và phạm vi `{ ... }` chứa nó. |
| **E0601** | `` `main` function not found in crate `` | Tệp nhị phân (`src/main.rs`) không có hàm điểm vào `fn main()`. | Khai báo `fn main() { ... }` ở cấp gốc tệp `src/main.rs`. |
| **Format Argument Error** | `1 positional argument in format string, but no arguments were given` | Số cặp ngoặc `{}` trong chuỗi định dạng lệch với số đối số truyền phía sau (hoặc quên thoát `{{` / `}}` khi muốn in ngoặc nhọn thật). | Truyền đủ đối số tương ứng hoặc viết `{{` / `}}` để in ngoặc nhọn nghĩa đen. |
| **Cargo Edition Error** | `failed to parse manifest ... unknown edition` | Ghi sai giá trị khóa `edition` trong `Cargo.toml` (như `"2022"` hoặc `"2025"` không tồn tại). | Sửa về các edition hợp lệ của Rust: `"2015"`, `"2018"`, `"2021"`, hoặc `"2024"`. |

### Chẩn đoán Thực tế khi Viết sai Định dạng & Quên `!`

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
fn broken_hello() {
    let user = "An";
    println("Xin chào {}", user);         // E0423: thiếu dấu `!`
    println!("JSON mẫu: { \"ok\": true }"); // Lỗi định dạng: quên escape `{` thành `{{`
}
```

Đầu ra chẩn đoán từ `rustc`:

```text
error[E0423]: expected function, found macro `println`
 --> src/main.rs:3:5
  |
3 |     println("Xin chào {}", user);
  |     ^^^^^^^ not a function
help: use `!` to invoke the macro
  |
3 |     println!("Xin chào {}", user);
  |            +

error: invalid format string: expected `}`, found `"\"ok\""`
 --> src/main.rs:4:25
  |
4 |     println!("JSON mẫu: { \"ok\": true }");
  |                         - expected `}` in format string
  |
  = note: if you intended to print `{`, you can escape it using `{{`
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Ba công cụ phân vai rạch ròi**: `rustup` quản lý phiên bản/target, `cargo` điều phối dự án & phụ thuộc, `rustc` kiểm tra an toàn & dịch cả crate thành mã máy.
2. **Dùng `cargo check` khi đang viết code**: Tiết kiệm phần lớn thời gian bằng cách bỏ qua bước sinh mã máy của LLVM, vẫn chạy đủ Borrow Checker.
3. **`Cargo.lock` khóa tính tái lập**: Luôn commit `Cargo.lock` đối với binary/workspace; nhớ rằng `^0.2.3` **không** tự nâng lên `0.3.0`.
4. **Cẩn trọng chuyển từ `Debug` sang `--release`**: Bản phát hành nhanh gấp hàng chục lần nhờ tối ưu LLVM nhưng mặc định **tắt kiểm tra tràn số nguyên**.
5. **Chuẩn hóa định dạng & tách luồng**: Macro `println!`/`format!` an toàn kiểu lúc biên dịch; giữ dữ liệu ở `stdout` và log/gỡ lỗi (`eprintln!`, `dbg!`) ở `stderr`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Trình khớp SemVer Tilde `~x.y.z`)**:
   Ngoài caret `^`, Cargo hỗ trợ ràng buộc tilde `~req` (chỉ cho phép tăng `patch` khi biết đủ `major.minor`, tức $[M.m.p,\ M.(m+1).0)$). Viết hàm `matches_tilde(installed: &SemVer, req: &SemVer) -> bool` kết hợp với `SemVer::parse` trong `ch02` và kiểm chứng với trường hợp `~1.2.3` vs `1.2.9` vs `1.3.0`.

2. **Bài tập 2 (Bộ in bảng tiến trình 4 cột căn lề tự động)**:
   Sử dụng `BuildProfile::spec()` của `ch02`, viết hàm `render_profile_matrix(profiles: &[BuildProfile]) -> String` xuất bảng so sánh gồm 4 cột (`Profile`, `Opt`, `OverflowChecks`, `TargetDir`) căn lề ngay ngắn và kiểm chứng nội dung từng hàng bằng `assert!`.

3. **Bài tập 3 (Bộ kiểm định Manifest `Cargo.toml` không cho phép `0.0.x` ngầm)**:
   Trong thực tế doanh nghiệp, nhiều đội kỹ thuật cấm dùng thư viện còn ở giai đoạn `0.0.x` vì mọi bản patch đều có thể phá API. Dựa trên `MiniManifest::parse`, viết hàm `audit_strict_manifest(toml: &str) -> Result<usize, String>` từ chối nếu có bất kỳ dependency nào có `major == 0 && minor == 0`, ngược lại trả về tổng số dependencies đạt chuẩn.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Với ràng buộc tilde đủ 3 thành phần (`~M.m.p`), phiên bản cài đặt phải lớn hơn hoặc bằng `req`, đồng thời **giữ nguyên cả `major` lẫn `minor`**: `installed >= req && installed.major == req.major && installed.minor == req.minor`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn matches_tilde(installed: &SemVer, req: &SemVer) -> bool {
    installed >= req && installed.major == req.major && installed.minor == req.minor
}

fn main() {
    let req = SemVer::parse("1.2.3").expect("semver hợp lệ");
    assert!(matches_tilde(&SemVer::new(1, 2, 3), &req));
    assert!(matches_tilde(&SemVer::new(1, 2, 9), &req));
    assert!(!matches_tilde(&SemVer::new(1, 3, 0), &req));
    assert!(!matches_tilde(&SemVer::new(1, 2, 2), &req));

    // So sánh khác biệt giữa caret `^1.2.3` và tilde `~1.2.3`:
    let v130 = SemVer::new(1, 3, 0);
    assert!(v130.matches_caret(&req));
    assert!(!matches_tilde(&v130, &req));
    println!("Khớp tilde & caret cho 1.3.0 đã phân biệt chính xác!");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Duyệt `for p in profiles`, lấy `let s = p.spec();`, rồi nối vào chuỗi kết quả qua `format!("| {:<14} | {:^5} | {:<15} | {:<15} |\n", s.name, s.opt_level, s.overflow_checks, s.target_dir)`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn render_profile_matrix(profiles: &[BuildProfile]) -> String {
    let mut out = String::from("| Profile        |  Opt  | OverflowChecks  | TargetDir       |\n");
    for p in profiles {
        let s = p.spec();
        out.push_str(&format!(
            "| {:<14} | {:^5} | {:<15} | {:<15} |\n",
            s.name, s.opt_level, s.overflow_checks, s.target_dir
        ));
    }
    out
}

fn main() {
    let matrix = render_profile_matrix(&[
        BuildProfile::Debug,
        BuildProfile::Release,
        BuildProfile::ReleaseSmall,
    ]);
    assert!(matrix.contains("dev (debug)"));
    assert!(matrix.contains("target/release/"));
    assert!(matrix.contains("false"));
    print!("{matrix}");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Gọi `let manifest = MiniManifest::parse(toml)?;`, rồi lặp `for (dep, ver) in &manifest.dependencies`. Nếu `ver.major == 0 && ver.minor == 0`, trả ngay `Err(...)`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn audit_strict_manifest(toml: &str) -> Result<usize, String> {
    let manifest = MiniManifest::parse(toml)?;
    for (dep, ver) in &manifest.dependencies {
        if ver.major == 0 && ver.minor == 0 {
            return Err(format!(
                "phụ thuộc '{dep}' dùng bản sơ khai {ver} (0.0.x không đảm bảo ổn định)"
            ));
        }
    }
    Ok(manifest.dependencies.len())
}

fn main() {
    let good = "[package]\nname=\"svc\"\nversion=\"1.0.0\"\n[dependencies]\nhttp=\"1.1.0\"\n";
    assert_eq!(audit_strict_manifest(good), Ok(1));

    let risky = "[package]\nname=\"svc\"\nversion=\"1.0.0\"\n[dependencies]\nexp=\"0.0.9\"\n";
    assert!(audit_strict_manifest(risky).is_err());
    println!("Kiểm định policy manifest hoạt động chuẩn xác!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (No Starch Press, Ch. 1–4: Cài đặt Cargo, Kiểu dữ liệu, Luồng điều khiển, Hàm & Stack/Heap).
2. Randal E. Bryant & David R. O'Hallaron — *Computer Systems: A Programmer's Perspective (CS:APP)*, 3rd ed. (Pearson, Ch. 1–3: Biểu diễn nhị phân & Bố cục bộ nhớ tiến trình).
3. The Rust Project — *The Cargo Book & The Rust Reference* (<https://doc.rust-lang.org/cargo/>).
