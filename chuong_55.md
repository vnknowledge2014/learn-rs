# Chương 55: Kim tự tháp Kiểm thử — Unit, Integration, E2E, TDD, BDD, Property & Doctest (The Testing Pyramid)

## Giới thiệu & Mục tiêu học tập

Trong suốt hành trình từ nền tảng ngôn ngữ đến thiết kế hệ thống phân tán ở [Chương 54](./chuong_54.md), hầu hết các chương đều đính kèm một mô-đun `#[cfg(test)]` ở cuối tệp mã nguồn. Tuy nhiên, nếu không có một kiến trúc kiểm thử tổng thể, ngay cả những nhóm kỹ sư dày dạn kinh nghiệm cũng có thể rơi vào hai thái cực chết người: hoặc bỏ trống kiểm thử ở các ranh giới tương tác nhạy cảm, hoặc viết hàng nghìn bài kiểm thử nặng nề ở tầng sai lầm khiến đường ống tích hợp liên tục trở nên tê liệt.

Để thấy rõ cái giá của việc đặt sai tầng kiểm thử hoặc bỏ sót kiểm chứng biên trong kỹ nghệ phần mềm thực chiến, hãy quan sát ba sự cố kinh điển từng làm rung chuyển ngành công nghiệp:

1. **Thảm họa Hồi quy Cờ tính năng tại Knight Capital Group (1/8/2012 — thiệt hại \$460 triệu USD trong 45 phút)**: Khi triển khai phần mềm giao dịch tự động mới lên tám máy chủ sản xuất, một máy chủ vẫn giữ mã nhị phân cũ nơi lá cờ tính năng đã ngừng dùng (*dead feature flag*) bị tái sử dụng cho một luồng định tuyến hoàn toàn khác. Vì hệ thống thiếu cả kiểm thử hồi quy lẫn kiểm thử tích hợp tự động cho cấu hình triển khai, chỉ trong `45` phút mở cửa thị trường, máy chủ này đã thực thi hàng triệu lệnh mua bán sai lệch khiến công ty mất trắng gần nửa tỷ USD và đứng bên bờ vực phá sản.
2. **Sự cố Tràn biên Phân tích Cấu hình CrowdStrike Falcon Sensor (19/7/2024 — `8,5` triệu máy Windows màn hình xanh)**: Một bản cập nhật tệp định nghĩa kênh (*Channel File 291*) chứa `21` trường tham số đầu vào được phát hành tới hàng triệu thiết bị đầu cuối, trong khi trình phân tích mẫu ở nhân hệ điều hành chỉ mong đợi và kiểm tra `20` khe dữ liệu. Thiếu kiểm thử đơn vị ở giá trị biên (*boundary testing*) và thiếu kiểm thử mờ (*fuzzing* / *property-based testing*) đối với đầu vào tệp cấu hình, lỗi đọc ngoài vùng hợp lệ đã kích hoạt sập nhân hệ điều hành trên diện rộng toàn cầu, làm tê liệt hàng không, ngân hàng và bệnh viện chỉ từ một tệp cấu hình nhỏ.
3. **Bẫy "Nón kem Kiểm thử" (*Ice-Cream Cone Anti-Pattern*) tại các đội ngũ doanh nghiệp**: Ngược lại với sự cố thiếu kiểm thử, nhiều dự án dồn `75%` công sức vào các kịch bản kiểm thử đầu–cuối (E2E) chạy qua trình duyệt thật, cơ sở dữ liệu thật và đồng hồ hệ thống thật. Kết quả là mỗi lần chạy bộ kiểm thử tốn `40` phút, thường xuyên thất bại ngẫu nhiên (*flaky*) do nghẽn mạng hoặc lệch mili-giây chờ đợi, khiến kỹ sư mất niềm tin, tắt cổng kiểm tra trên CI hoặc gắn thuộc tính bỏ qua hàng loạt rồi quay lại cầu nguyện mỗi khi đẩy mã lên nhánh chính.

Chương này giải phẫu trọn vẹn **Kim tự tháp Kiểm thử (*The Testing Pyramid*)** và cơ chế biên dịch–thực thi đứng sau từng tầng trong **Rust 2024** (`rustc --test`, ranh giới crate riêng của thư mục `tests/`, trình chạy tài liệu `rustdoc --test`), đồng thời hệ thống hóa năm kỹ thuật cốt lõi mà mọi kỹ sư phần mềm chuyên nghiệp cần phân biệt rạch ròi: **TDD**, **BDD**, **Test Double** (`Dummy`, `Stub`, `Spy`, `Mock`, `Fake`), **Kiểm thử theo Tính chất (*Property-Based*) kèm Thu nhỏ Phản ví dụ (*Shrinking*)**, và **Fuzzing**. Nền tảng này kế thừa trực tiếp nguyên lý giao ước `trait` từ [Chương 12](./chuong_12.md), tiêm phụ thuộc ở [Chương 14](./chuong_14.md), luật đại số tại [Chương 18](./chuong_18.md), kiến trúc Lõi Thuần túy — Vỏ Mệnh lệnh ở [Chương 20](./chuong_20.md), tư duy kiểm thử thâm nhập từ [Chương 42](./chuong_42.md) và quy trình SDD–TDD cùng AI ở [Chương 45](./chuong_45.md); đồng thời làm bệ phóng trực tiếp cho kiểm thử tác tử AI offline ở [Chương 56](./chuong_56.md), tất định hóa bộ giới hạn tốc độ ở [Chương 59](./chuong_59.md) và kiểm thử bộ định tuyến Axum không mở cổng mạng tại [Chương 61](./chuong_61.md). Toàn bộ thuật ngữ Việt–Anh tuân thủ nhất quán [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích kinh tế học của Kim tự tháp Kiểm thử để đặt mỗi hành vi vào đúng tầng kiểm chứng.
- Phân biệt ranh giới biên dịch giữa Unit test trong src, Integration test trong tests và Doctest trong tài liệu.
- Vận hành chu trình TDD Red-Green-Refactor và cấu trúc kịch bản BDD Given-When-Then không cần khung ngoài.
- Thiết kế năm loại Test Double gồm Dummy, Stub, Spy, Mock và Fake qua giao ước trait tĩnh hoặc động.
- Xây dựng kiểm thử theo tính chất kết hợp bộ thu nhỏ phản ví dụ nhị phân và hiểu vai trò của Fuzzing.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung bạn đang điều hành một **Nhà máy Sản xuất Ô tô Điện Cao cấp**. Trước khi giao một chiếc xe cho khách hàng chạy trên đường cao tốc, bộ phận đảm bảo chất lượng (*QA*) không thể chỉ dựng một bài kiểm tra duy nhất là "cho kỹ sư lái thử xe từ Hà Nội vào Hải Phòng". Nếu toàn bộ quy trình kiểm định chỉ gồm những chuyến lái thử dài hàng giờ như vậy, nhà máy sẽ lập tức sụp đổ về mặt kinh tế lẫn kỹ thuật. Thay vào đó, một dây chuyền kiểm định hiện đại tổ chức các cổng kiểm soát theo đúng hình dáng của **Kim tự tháp Kiểm thử**:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│         HÌNH TƯỢNG HÓA: DÂY CHUYỀN KIỂM ĐỊNH Ô TÔ VS KIM TỰ THÁP KIỂM THỬ RUST           │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│                              ▲      TẦNG ĐỈNH: E2E (1–5%)                                │
│                             ╱ ╲     Lái thử xe hoàn chỉnh trên đường thật                │
│                            ╱E2E╲    • Tốn hàng chục phút, dễ nhiễu thời tiết/giao thông  │
│                           ╱─────╲   • Chỉ xác nhận các bộ phận ghép lại chạy đúng mạch   │
│                          ╱       ╲                                                       │
│                         ╱TÍCH HỢP ╲ TẦNG GIỮA: INTEGRATION (15–20%)                      │
│                        ╱───────────╲ Lắp động cơ + pin + bộ điều khiển lên bệ thử kín    │
│                       ╱             ╲ • Chỉ giao tiếp qua đầu nối công khai (pub API)    │
│                      ╱   UNIT TEST   ╲ TẦNG ĐÁY: UNIT TEST (70–80%)                      │
│                     ╱─────────────────╲ Đo từng bu-lông, cảm biến, mạch sạc riêng lẻ     │
│                    ╱___________________╲ • Hàng nghìn phép đo/giây, khoanh vùng tức thì  │
│                                                                                          │
│  HAI CƠ CHẾ BỔ TRỢ XUYÊN SUỐT CÁC TẦNG:                                                  │
│  [1] DOCTEST   = Sách hướng dẫn vận hành khắc lên vỏ máy: bấm nút thử là chạy được thật! │
│  [2] PROPERTY  = Bệ rung lắc ngẫu nhiên hàng nghìn chu kỳ & thu nhỏ chấn động về gốc lỗi │
│      & FUZZING   để bắt mọi lỗi tràn số hay vết nứt mà kịch bản mẫu đẹp đẽ bỏ sót.       │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tại sao phải là Kim tự tháp, không phải "Nón kem Kiểm thử" (Kim tự tháp ngược)?

Trong kỹ nghệ phần mềm, mô hình phản diện của Kim tự tháp Kiểm thử là **Nón kem Kiểm thử (*Testing Ice-Cream Cone*)** — nặng nề ở đỉnh E2E, mỏng manh ở tầng tích hợp và gần như trống rỗng ở tầng đơn vị. Khi một dự án đảo ngược kim tự tháp, ba hiệu ứng phá hủy tự động kích hoạt đồng thời:

1. **Bán kính khoanh vùng lỗi (*Blast Radius & Fault Localization*)**: Khi một bài **Unit test** kiểm tra hàm `Cart::after_discount` bị đỏ, bạn biết ngay lỗi nằm trong phạm vi `6` dòng mã của hàm đó — thời gian chẩn đoán tính bằng **giây**. Ngược lại, khi một bài **E2E test** mô phỏng quy trình mua hàng qua web bị đỏ vì số tiền sai lệch `100` đồng, nguyên nhân có thể nằm ở mã giao diện, bộ phân tích JSON, dịch vụ tính khuyến mãi, lớp làm tròn số thực hay cơ sở dữ liệu. Bạn mất hàng giờ rà soát nhật ký qua nhiều lớp chỉ để tìm ra một lỗi cộng trừ sơ đẳng.
2. **Kinh tế học thời gian phản hồi (*Feedback Loop Economics*)**: Một nghìn bài unit test thuần túy trong bộ nhớ RAM chạy xong trong chưa đầy `5` mili-giây — lập trình viên có thể chạy chúng sau mỗi lần nhấn phím lưu tệp. Một trăm bài E2E phải dựng mạng, cơ sở dữ liệu và trình duyệt mất `25` phút; không ai chạy bộ kiểm thử đó cục bộ trước khi commit, nên lỗi chỉ được phát hiện rất muộn trên máy chủ CI khi ngữ cảnh tư duy đã nguội lạnh.
3. **Độ giòn cấu trúc (*Structural Brittleness*)**: Mọi bài kiểm thử ở tầng cao phụ thuộc vào hàng chục thành phần đồng thời. Chỉ cần đổi tên một nhãn nút giao diện hoặc thay đổi định dạng mã giao dịch nội bộ, hàng loạt bài E2E sẽ đồng loạt sụp đổ dù nghiệp vụ tính tiền hoàn toàn không sai. Ngược lại, **tính đúng đắn nghiệp vụ** được khóa chặt ở tầng đáy sẽ tồn tại bền vững qua hàng chục lần tái cấu trúc hạ tầng.

> **Nguyên tắc vàng của Kim tự tháp**: Luôn chứng minh mỗi hành vi và điều kiện biên ở **tầng thấp nhất có thể**. Logic tính toán, quy tắc chuyển trạng thái và kiểm tra biên dữ liệu phải thuộc về tầng Unit + Property. Việc phối hợp giữa nhiều mô-đun qua ranh giới công khai thuộc về Integration. Chỉ những luồng sống còn nối toàn bộ hệ thống mới cần đến tầng E2E.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc Biên dịch 4 Tầng của `cargo test`: `src/`, `tests/`, `rustdoc` và E2E

Khác với nhiều ngôn ngữ hệ thống như C hay C++ — nơi lập trình viên phải tự chọn thư viện ngoài (GoogleTest, Catch2), tự cấu hình tệp dựng CMake và tự duy trì hai cấu trúc dự án tách rời — hệ sinh thái Rust nhúng trực tiếp mô hình phân tầng của Kim tự tháp Kiểm thử vào chính **trình biên dịch `rustc` và công cụ tài liệu `rustdoc`**. Hiểu chính xác cách trình biên dịch biến đổi từng tệp mã nguồn giúp bạn tránh hàng loạt lỗi kiến trúc tinh vi.

```text
KIẾN TRÚC BIÊN DỊCH 4 TẦNG KHI CHẠY `cargo test -p ch55`
──────────────────────────────────────────────────────────────────────────────────────────

  [1] UNIT TEST (`code/ch55/src/lib.rs` với `--test`)
      ┌─────────────────────────────────────────────────────────────────────────┐
      │ `rustc --edition 2024 --test src/lib.rs`                                │
      │  • Bật cờ cấu hình `cfg(test)` -> bao gồm cả `#[cfg(test)] mod ...`     │
      │  • Nhìn thấy MỌI hàm riêng tư (`find_line_mut`) qua `use super::*;`     │
      │  • `rustc` tự sinh hàm `fn main()` chạy `test::test_main_static(...)`   │
      │  • Khi chạy `cargo build --release`: `cfg(test)` TẮT -> 0 byte rác!     │
      └─────────────────────────────────────────────────────────────────────────┘

  [2] INTEGRATION TEST (`code/ch55/tests/integration.rs`)
      ┌─────────────────────────────────────────────────────────────────────────┐
      │ Bước A: `rustc --crate-type rlib src/lib.rs` (KHÔNG bật `cfg(test)`!)   │
      │ Bước B: `rustc --test --extern ch55=libch55.rlib tests/integration.rs`  │
      │  • Biên dịch thành MỘT CRATE ĐỘC LẬP bên ngoài `ch55`!                  │
      │  • CHỈ nhìn thấy mục đánh dấu `pub` (`E0603`/`E0616` nếu chạm nội bộ!)  │
      │  • KHÔNG nhìn thấy hàm/struct nằm trong `#[cfg(test)]` của `src/lib.rs` │
      └─────────────────────────────────────────────────────────────────────────┘

  [3] DOCTEST (`/// ```...``` ` trong `src/lib.rs`)
      ┌─────────────────────────────────────────────────────────────────────────┐
      │ `rustdoc --test --extern ch55=libch55.rlib src/lib.rs`                  │
      │  • Trích mọi khối mã trong chú thích tài liệu công khai (`///` / `//!`) │
      │  • Bọc tự động vào `fn main()` (nếu chưa có), liên kết `libch55.rlib`   │
      │  • Trong Rust 2024, gộp các doctest thành một binary duy nhất để chạy   │
      │    nhanh hơn đáng kể mà vẫn cô lập không gian tên từng khối ví dụ!      │
      └─────────────────────────────────────────────────────────────────────────┘

  [4] E2E TEST (trong `tests/` nâng cao hoặc tiến trình thật có `#[ignore]`)
      ┌─────────────────────────────────────────────────────────────────────────┐
      │ Dựng toàn bộ chuỗi phụ thuộc từ biên đầu vào đến biên lưu trữ cuối cùng │
      │ • E2E mô phỏng (Fakes in-memory): chạy mặc định trong vài mili-giây     │
      │ • E2E thật (OS process / TCP / DB): gắn `#[ignore]` để tách khỏi vòng   │
      │   lặp gõ mã nhanh, chỉ chạy ở cổng CI đêm (`cargo test -- --ignored`)   │
      └─────────────────────────────────────────────────────────────────────────┘
```

Sơ đồ biên dịch trên hé lộ bốn cơ chế quan trọng của Rust mà mọi kỹ sư phải nắm vững:

- **Cơ chế cắt tỉa `#[cfg(test)]` lúc biên dịch phát hành**: Mọi mô-đun và hàm hỗ trợ kiểm thử nằm bên trong `#[cfg(test)]` chỉ tồn tại trong cây cú pháp khi cờ kiểm thử được bật. Khi bạn biên dịch nhị phân phát hành (`cargo build --release`), trình biên dịch loại bỏ hoàn toàn các mô-đun này **trước pha kiểm tra kiểu và phân tích mã chết (*dead code analysis*)**. Điều này giải quyết dứt điểm hai vấn đề: (a) nhị phân sản xuất không bị phình dung lượng hay mang theo các *Test Double* nguy hiểm, và (b) bạn không bao giờ cần gắn `#[allow(dead_code)]` lên mã sản xuất chỉ để giữ một hàm phụ trợ cho test.
- **Sự cô lập crate của thư mục `tests/`**: Mỗi tệp `.rs` đặt trực tiếp trong thư mục `tests/` (như `code/ch55/tests/integration.rs`) được biên dịch thành **một crate thực thi riêng biệt**, tách hẳn khỏi crate thư viện `ch55`. Một hệ quả cực kỳ quan trọng là `src/lib.rs` khi biên dịch để làm thư viện liên kết cho `tests/integration.rs` **không** bật `#[cfg(test)]`. Nhờ vậy, tệp kiểm thử tích hợp đóng vai trò như một người dùng bên ngoài thật sự: nếu tác giả vô tình quên đặt `pub` cho một phương thức quan trọng, hoặc vô tình làm rò rỉ chi tiết nội bộ ra chữ ký công khai, các bài unit test trong `src/lib.rs` vẫn xanh nhưng `tests/integration.rs` sẽ bị `rustc` chặn ngay với lỗi `E0603` hoặc `E0616`.
- **Cạm bẫy chia sẻ mã dùng chung trong `tests/` (`tests/common/mod.rs` vs `tests/common.rs`)**: Vì mọi tệp cấp một trong `tests/*.rs` đều được Cargo coi là một bộ kiểm thử tích hợp độc lập, nếu bạn tạo `tests/helpers.rs` để chứa hàm dựng dữ liệu mẫu chung, Cargo sẽ biên dịch `helpers.rs` thành một chương trình test riêng, chạy báo `0 tests` và phát cảnh báo `dead_code` cho mọi hàm chưa được gọi nội tại. Quy ước đúng của Rust là đặt mã dùng chung vào thư mục con **`tests/common/mod.rs`**, vì Cargo chỉ coi các tệp nằm trực tiếp ở cấp `tests/*.rs` là đầu vào của một crate kiểm thử mới.
- **Đặc quyền và giới hạn của `rustdoc --test` (Doctest)**: Doctest chỉ chạy trên crate **thư viện** (`src/lib.rs`), không chạy trên crate nhị phân thuần túy (`src/main.rs`). Đây chính là lý do kiến trúc Rust chuẩn mực cho các ứng dụng lớn luôn giữ `src/main.rs` cực mỏng (chỉ phân tích tham số dòng lệnh và gọi vào `src/lib.rs`) để toàn bộ mô-đun nghiệp vụ đều hưởng lợi từ cả Integration test lẫn Doctest. Trong các khối ví dụ của `///`, bạn có thể dùng tiền tố `# ` ở đầu dòng để ẩn mã khởi tạo dài dòng khỏi tài liệu HTML hiển thị cho người đọc trong khi trình biên dịch vẫn thực thi đầy đủ các dòng đó khi chạy `cargo test --doc`. Ngược lại, các khối chú thích mang cờ ```` ```no_run ```` (chỉ biên dịch, không chạy — dùng cho ví dụ khởi động máy chủ mạng vô tận) hoặc ```` ```compile_fail ```` (xác nhận ví dụ sai phải bị `rustc` từ chối — cực hữu ích khi kiểm chứng thiết kế API kiểu *Typestate* chống dùng sai) cho phép kiểm soát hành vi của `rustdoc` một cách chính xác tuyệt đối.

---

### 2. Kinh tế học của Kim tự tháp: Chi phí Phản hồi, Tỷ lệ Nhiễu *Flaky* & Đánh đổi Thiết kế

Lý do buộc phải phân tầng kiểm thử không xuất phát từ sở thích cá nhân, mà bắt nguồn trực tiếp từ **xác suất thất bại cộng dồn** và **độ trễ hàng đợi phản hồi**.

Giả sử bạn sở hữu một bộ kiểm thử đầu–cuối (E2E) phụ thuộc vào bộ hẹn giờ mạng, cổng HTTP cục bộ hoặc cơ sở dữ liệu bên ngoài. Dù mỗi bài kiểm thử được viết cẩn thận đến mức xác suất thất bại ngẫu nhiên (*flaky rate*) chỉ ở mức rất nhỏ $p = 0{,}01$ (`1%`), nhưng khi bộ E2E phình lên kích thước $N$ bài kiểm thử độc lập, xác suất toàn bộ đường ống CI vượt qua ngay trong lần chạy đầu tiên tuân theo phân phối lũy thừa:

$$P(\text{Toàn bộ bộ test xanh}) = (1 - p)^N$$

Thay các con số thực tế vào phương trình trên sẽ thấy ngay sự tàn khốc của mô hình Nón kem Kiểm thử:
- Với $N = 100$ bài E2E có $p = 0{,}01$: $0{,}99^{100} \approx 0{,}366$, tức **chỉ `36,6%` số lần chạy hợp lệ vượt qua được vòng CI đầu tiên**! Hơn `63%` số lần đẩy mã hoàn toàn đúng logic vẫn bị chặn oan bởi nhiễu môi trường.
- Nếu dự án cố mở rộng lên $N = 300$ bài E2E có $p = 0{,}01$: $0{,}99^{300} \approx 0{,}049$ — **chỉ dưới `5%` xác suất chạy một lần là qua**. Toàn đội sẽ rơi vào thói quen bấm *"Re-run CI jobs"* một cách máy móc, và khi một lỗi thật xuất hiện trong mã nguồn, mọi người mặc định đổ lỗi cho *"CI lại giở chứng"* thay vì dừng lại điều tra nguyên nhân gốc rễ.

Ngược lại, tại tầng **Unit test** và **Property test** thuần túy trong bộ nhớ, toàn bộ hàm chạy hoàn toàn tất định ($p = 0$), không chạm vào ổ đĩa, đồng hồ hệ thống hay socket mạng, nên $(1 - 0)^{5000} = 1{,}00$ (`100%` tin cậy tuyệt đối). Hơn nữa, chi phí thực thi của `5.000` bài unit test trong Rust thường chỉ tương đương thời gian khởi động một tiến trình đơn lẻ (tính bằng mili-giây), giúp giữ cho vòng lặp chỉnh sửa–biên dịch–kiểm thử luôn dưới ngưỡng chú ý liên tục của con người.

Để đạt được sự cân bằng này, người thiết kế bộ kiểm thử cần tránh một sai lầm phổ biến khác là **kiểm thử chi tiết cài đặt (*Testing Implementation Details*)**. Nếu một bài unit test kiểm tra xem bên trong `Cart` có dùng `Vec<CartLine>` hay `BTreeMap<String, CartLine>` bằng cách đọc trực tiếp trường riêng tư hay khẳng định thứ tự sắp xếp nội bộ không thuộc hợp đồng công khai, thì bất kỳ đợt tối ưu hóa cấu trúc dữ liệu nào sau này cũng sẽ làm đỏ hàng loạt unit test dù hành vi bên ngoài không hề thay đổi. Chỉ nên kiểm chứng hàm riêng tư trong `#[cfg(test)]` khi hàm đó chứa thuật toán phức tạp hoặc bất biến nội bộ then chốt (như `find_line_mut` hay bảng băm nội tại); còn phần lớn các khẳng định phải bám sát **hợp đồng hành vi quan sát được**.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một lập trình viên thêm một hàm trợ giúp `fn debug_dump(&self) -> String` vào trong `impl Cart` (nằm trực tiếp trong `src/lib.rs`, **không** đặt trong `#[cfg(test)]` và **không** gắn `pub`). Sau đó, người này viết hai bài kiểm thử gọi `cart.debug_dump()`: một bài nằm trong `#[cfg(test)] mod unit` của `src/lib.rs`, và một bài nằm trong `tests/integration.rs`.

Trả lời ba câu hỏi sau trước khi mở phân tích:
1. Lệnh `cargo test -p ch55` sẽ dừng ở bước nào và báo những lỗi gì?
2. Nếu người đó sửa bằng cách gắn `#[allow(dead_code)]` lên `debug_dump`, lệnh `cargo test -p ch55` có xanh hoàn toàn không? Tại sao?
3. Làm thế nào để thiết kế lại vị trí và phạm vi hiển thị của `debug_dump` đúng chuẩn Rust 2024 mà không cần dùng `#[allow(dead_code)]`?

- **Phân tích**:
  1. Ở bước biên dịch `src/lib.rs` dạng thư viện thông thường (phục vụ cho `tests/integration.rs` và `cargo build`), vì cờ `cfg(test)` bị tắt nên không có ai gọi `debug_dump`; trình biên dịch lập tức phát cảnh báo `dead_code` (và thất bại nếu bật `-D warnings`). Ngay tiếp theo ở bước biên dịch crate `tests/integration.rs`, vì `debug_dump` không có từ khóa `pub`, trình biên dịch chặn đứng với lỗi **`error[E0624]: method debug_dump is private`** (hoặc `E0603` nếu là hàm tự do).
  2. Không! `#[allow(dead_code)]` chỉ tắt cảnh báo mã thừa trong `src/lib.rs`, hoàn toàn **không mở rộng tầm nhìn ra ngoài crate**. Tệp `tests/integration.rs` vẫn là một crate riêng nên vẫn bị từ chối với lỗi riêng tư.
  3. Có hai hướng xử lý đúng đắn tùy theo mục đích:
     - Nếu `debug_dump` chỉ phục vụ kiểm thử nội bộ ở tầng unit test: đưa nó vào hàm tự do bên trong `#[cfg(test)] mod unit` (hoặc trait mở rộng chỉ định nghĩa trong `#[cfg(test)]`). Nhờ vậy, khi biên dịch bản phát hành, hàm đó biến mất hoàn toàn khỏi nhị phân và không cần `#[allow(dead_code)]`.
     - Nếu `debug_dump` thực sự là tiện ích cho người dùng crate (và cho integration test): nâng cấp nó thành phương thức **`pub fn`** (hoặc cài đặt `fmt::Display` / `fmt::Debug` công khai) có doc comment và doctest kèm theo.
</details>

---

### 3. TDD (*Red–Green–Refactor*) & BDD (*Given–When–Then*) như Kỷ luật Thiết kế API

Rất nhiều lập trình viên hiểu sai **Phát triển hướng kiểm thử (*Test-Driven Development — TDD*)** thành một nghi thức máy móc kiểu *"phải viết hết mọi test trước khi nghĩ tới kiến trúc"*. Trên thực tế, sức mạnh thực sự của TDD nằm ở việc đảo ngược góc nhìn thiết kế: **bạn buộc phải đóng vai người gọi API trước khi đóng vai người cài đặt API**. Khi bạn viết `let err = cart.add("Tai nghe", 400_000, 2).unwrap_err();` trong một bài test chưa biên dịch được, chính bạn đang tự kiểm tra xem chữ ký hàm có tự nhiên, tham số có dư thừa hay thiếu hụt ngữ cảnh lỗi hay không.

```text
VÒNG LẶP TDD (RED → GREEN → REFACTOR) KẾT HỢP AN TOÀN KIỂU RUST 2024
──────────────────────────────────────────────────────────────────────────────────────────
  [1. RED]      Viết đúng MỘT bài test cho hành vi mới hoặc ca biên còn thiếu.
                Chạy `cargo test` ──► Bắt buộc phải ĐỎ (lỗi biên dịch hoặc assert fail).
                (Lưu ý: nếu bài test xanh ngay từ đầu, nó chưa chứng minh được điều gì!)
                     │
                     ▼
  [2. GREEN]    Viết lượng mã tối thiểu trong `src/lib.rs` để tất cả test chuyển XANH.
                Ưu tiên sự rõ ràng và an toàn lỗi mạnh (ví dụ kiểm tra toàn bộ điều kiện
                tràn số `checked_mul` / `checked_add` TRƯỚC khi chạm vào `self.items`).
                     │
                     ▼
  [3. REFACTOR] Tái cấu trúc nội bộ: tách hàm riêng tư (`find_line_mut`), khử trùng lặp,
                chuyển đổi `u64` chống tràn trung gian trong `after_discount`, làm sạch
                thông điệp `Display` của lỗi. Toàn bộ bộ test phải GIỮ NGUYÊN MÀU XANH.
```

Khi áp dụng TDD cho các miền nghiệp vụ tài chính hoặc lưu trữ, một tiêu chuẩn quan trọng mà vòng **Red–Green** phải kiểm chứng là **tính an toàn ngoại lệ mạnh (*Strong Exception Safety*)**. Xét hàm `Cart::add(&mut self, name, unit_price, quantity)` trong crate `ch55`: giả sử giỏ hàng đang chứa `"CPU"` đơn giá `5_000_000` số lượng `1`, và lời gọi kế tiếp cố thêm `"CPU"` với đơn giá mới `4_000_000` (hoặc cố thêm một mặt hàng gây tràn tổng `u64`). Nếu lập trình viên ngây thơ ghi nhận số lượng mới trước rồi mới kiểm tra tổng tiền hoặc kiểm tra đơn giá sau, khi hàm trả về `Err(...)`, đối tượng `Cart` đã bị bỏ lại trong trạng thái nửa vời hỏng hóc. Viết bài test ở pha **Red** khẳng định cả mã lỗi trả về (`CartError::PriceMismatch` / `TotalOverflow`) lẫn trạng thái nguyên vẹn sau lỗi (`assert_eq!(cart.total(), 5_000_000)`) ép mã cài đặt phải thẩm định toàn bộ bất biến trước khi thực hiện bất kỳ thay đổi nào lên `self.items`.

Trong khi TDD tập trung vào nhịp độ kỹ thuật và chữ ký API, **Phát triển hướng hành vi (*Behavior-Driven Development — BDD*)** bổ sung lớp ngữ nghĩa nghiệp vụ để đồng bộ ngôn ngữ giữa kỹ sư phần mềm, chuyên gia sản phẩm và bộ phận vận hành. Cấu trúc cốt lõi của mọi bài kiểm thử BDD là bộ ba **`Given – When – Then`**:

1. **`Given` (Cho trước — Thiết lập bối cảnh)**: Khởi tạo trạng thái tiền điều kiện tường minh của hệ thống (ví dụ: giỏ hàng có `1` tai nghe giá `1_000_000` đồng, tồn kho còn `3` chiếc, cổng thanh toán hoạt động bình thường).
2. **`When` (Khi — Thực thi hành động đơn nhất)**: Kích hoạt đúng **một** thao tác nghiệp vụ cần kiểm chứng (`service.place_order(&cart, 15)`). Tránh gộp nhiều thao tác biến đổi phức tạp trong cùng một khối `When` vì sẽ làm mờ nguyên nhân khi kịch bản thất bại.
3. **`Then` (Thì — Khẳng định hậu điều kiện quan sát được)**: Kiểm chứng toàn diện mọi kết quả đầu ra và trạng thái bất biến sau hành động (biên lai thu đúng `850_000` đồng, tồn kho giảm còn `2`, kho lưu trữ `OrderRepository` đã ghi nhận đúng `receipt`).

Điểm đáng chú ý là trong Rust, bạn **không cần cài đặt thêm bất kỳ khung phân tích ngôn ngữ Gherkin hay macro phức tạp nào** để thực hành BDD chuẩn mực. Đặt tên hàm kiểm thử theo cấu trúc `given_<ngữ_cảnh>_when_<hành_động>_then_<kết_quả>` và chia thân hàm bằng ba chú thích rõ ràng biến kết quả đầu ra của `cargo test` thành một bản đặc tả sống (*living specification*) đọc hiểu tức thì ngay cả với người không trực tiếp viết mã mô-đun đó.

---

### 4. Giải phẫu Năm Loại Test Double, Quyền `[R W O]` & `RefCell` vs `Mutex` ở Tầng Bộ nhớ

Khi kiểm thử hàm nghiệp vụ như `checkout` hay `OrderService::place_order`, các hàm này phải tương tác với thế giới bên ngoài: cổng thanh toán ngân hàng (`PaymentGateway`), hệ thống kho (`InventoryStore`), cơ sở dữ liệu đơn hàng (`OrderRepository`) và bộ cấp phát định danh (`IdGenerator`). Nếu nối thẳng với cổng ngân hàng hay cơ sở dữ liệu thật trong unit test, bộ kiểm thử sẽ lập tức mất tính tất định, chậm đi hàng nghìn lần và gây chi phí tiền thật. Giải pháp chuẩn mực là **Tiêm phụ thuộc qua giao ước `trait`** ([Chương 14](./chuong_14.md)) và thay thế phụ thuộc thật bằng **Đóng thế Kiểm thử (*Test Double*)**.

Theo phân loại chuẩn của Gerard Meszaros, có **năm loại Test Double** phân biệt rạch ròi theo vai trò kiểm chứng:

| Loại Test Double | Mục đích cốt lõi | Hiện thân trong `code/ch55/src/lib.rs` | Khi nào nên dùng |
|---|---|---|---|
| **Dummy** | Lấp đầy chữ ký tham số bắt buộc nhưng **không bao giờ được gọi**; cài `panic!` nếu bị chạm tới. | `DummyGateway` | Chứng minh nhánh bảo vệ đầu vào (giỏ rỗng / giảm `100%`) cắt ngắn đường đi trước khi gọi I/O. |
| **Stub** | Trả về giá trị hoặc lỗi định sẵn một cách thụ động để ép hàm chạy vào nhánh xử lý cụ thể. | `AlwaysFailGateway`, `FailingRepo` | Kiểm chứng đường dẫn bù trừ, hoàn kho khi thanh toán hoặc ghi đĩa thất bại. |
| **Spy** | Giống Stub nhưng **âm thầm ghi lại lịch sử các lần gọi** và đối số truyền vào để bài test đối chiếu sau. | `SpyGateway` (`RefCell<Vec<u64>>`) | Kiểm tra xem cổng thanh toán có nhận đúng số tiền đã trừ phần trăm và đúng số lần gọi hay không. |
| **Mock** | Spy được **lập trình sẵn kỳ vọng** và tự động khẳng định khi kết thúc (`verify()` hoặc `Drop`). | `StrictExpectGateway` | Kiểm soát giao ước tương tác chặt chẽ (báo lỗi ngay nếu thừa hoặc thiếu một lần gọi). |
| **Fake** | Bản cài đặt **hoạt động thật nhưng rút gọn trong RAM** (không I/O, không mạng), giữ đủ quy tắc logic. | `InMemoryInventory`, `InMemoryOrderRepo`, `SequenceIdGen` | Kiểm thử tích hợp và E2E mô phỏng nhiều bước liên tiếp với độ tin cậy 100% và tốc độ mili-giây. |

Khi triển khai `SpyGateway` và `Mock` trong Rust, lập trình viên lập tức chạm mặt một câu hỏi cốt lõi về hệ thống sở hữu và bộ nhớ: **giao ước `PaymentGateway::debit(&self, amount: u64)` chỉ truyền tham chiếu bất biến `&self`, vậy làm sao `SpyGateway` có thể đẩy `amount` vào bên trong `Vec<u64>`?** Câu trả lời nằm ở **Khả biến nội tại (*Interior Mutability*)** thông qua `RefCell<T>` (đơn luồng) hoặc `Mutex<T>` (đa luồng). Hãy theo dõi biểu đồ dấu vết ngăn xếp, vùng nhớ tự do và trạng thái mượn động của `RefCell` trong hai tình huống thành công và hoảng loạn:

```text
DẤU VẾT NGĂN XẾP, HEAP, QUYỀN [R W O] & BỘ ĐẾM `RefCell` TRONG `SpyGateway`
──────────────────────────────────────────────────────────────────────────────────────────
Tình huống A: Đúng chuẩn (Tạo Spy -> gọi checkout -> đọc spy.calls())

  [Stack frame: test]                 [Heap]                   [RefCell<Vec<u64>> borrow_flag]
  ┌─────────────────────┐             ┌───────────────────┐
  │ spy: SpyGateway     │             │ Vec buffer:       │    borrow_flag = 0 (Unused)
  │  └─ calls: RefCell  │────────────►│ [ ... ]           │
  └─────────────────────┘             └───────────────────┘
         │
         │ 1. `checkout(&cart, &spy, 20)` mượn `&spy` ([R - -])
         ▼
  [Stack frame: SpyGateway::debit(&self, 80_000)]
    • `self.calls.borrow_mut()`:
      Kiểm tra `borrow_flag == 0` -> ĐẶT `borrow_flag = -1` (Độc quyền ghi động!)
      Trả về `RefMut<'_, Vec<u64>>` -> đẩy `80_000` vào Heap buffer.
      Hết dòng -> `RefMut::drop()` chạy -> TRẢ `borrow_flag = 0`!
         │
         │ 2. Trở lại frame `test`: gọi `spy.calls()`
         ▼
    • `self.calls.borrow()`:
      Kiểm tra `borrow_flag >= 0` -> ĐẶT `borrow_flag = +1` -> sao chép `vec![80_000]`
      Hết hàm -> `Ref::drop()` chạy -> TRẢ `borrow_flag = 0`!

Tình huống B: ❌ Cạm bẫy giữ `Ref` xuyên qua lời gọi `checkout`
  let log = spy.calls.borrow();       // borrow_flag = +1 (đang có người đọc!)
  let _ = checkout(&cart, &spy, 20);  // bên trong gọi `borrow_mut()` -> thấy flag != 0
                                      // ──► PANIC NGAY LẬP TỨC: `BorrowMutError`!
```

Sơ đồ trên giải thích hai điểm tinh tế trong thiết kế `ch55`:
1. **`RefCell` thực chất là Borrow Checker chuyển từ thời điểm biên dịch sang thời gian chạy**: Nếu bất kỳ biến `Ref<T>` nào còn sống trong lúc `debit(&self, ...)` gọi `.borrow_mut()`, nguyên tắc *Aliasing XOR Mutability* bị vi phạm và `RefCell` sẽ tự động `panic!` thay vì cho phép hỏng bộ nhớ. Vì vậy, phương thức `SpyGateway::calls(&self) -> Vec<u64>` trong `ch55` sao chép nhanh thành một `Vec<u64>` mới và **thả `Ref` ngay trước khi trả về**, giúp người viết test không bao giờ vô tình giữ khóa mượn xuyên qua các bước gọi kế tiếp.
2. **Bảo vệ chống hoảng loạn kép (*Double Panic*) trong `Drop` của `Mock`**: Trong `StrictExpectGateway`, khi đối tượng `mock` rời tầm vực mà lập trình viên quên gọi `.verify()`, `Drop::drop` sẽ kiểm tra `assert_eq!(*self.actual.borrow(), self.expected)`. Tuy nhiên, nếu bài test **đã đang trên đường tháo ngăn xếp vì một `panic!` khác trước đó** (ví dụ một khẳng định khác phía trên vừa thất bại), việc gọi `assert_eq!` kích hoạt thêm một `panic!` thứ hai bên trong `Drop` sẽ khiến tiến trình test lập tức bị hệ điều hành kết liễu (`SIGABRT`) và che khuất thông điệp lỗi gốc! Điều kiện **`if !self.verified && !std::thread::panicking()`** là mẫu phòng thủ bắt buộc cho mọi *Mock* tự kiểm chứng khi hủy.

Bên cạnh khả biến nội tại, bạn cũng cần cân nhắc giữa **Phân phối Tĩnh (`<G: PaymentGateway>`)** và **Phân phối Động (`&dyn PaymentGateway`)** khi thiết kế các ranh giới kiểm thử:

```text
ĐỐI CHIẾU PHÂN PHỐI TĨNH VS PHÂN PHỐI ĐỘNG CHO TEST DOUBLE TRONG `OrderService`
──────────────────────────────────────────────────────────────────────────────────────────
[Cách A: Generic tĩnh]  struct OrderService<I, G, R, D> { inventory: I, gateway: G, ... }
  • Trình biên dịch ĐƠN HÌNH HÓA (Monomorphization) tạo riêng bản sao mã máy cho từng tổ hợp
    kiểu `(InMemoryInventory, AlwaysFailGateway, FailingRepo, SequenceIdGen)`!
  • Ưu: Inline tối đa trong hot-loop; không tốn con trỏ vtable.
  • Nhược: Khi viết 30 test dùng 10 tổ hợp Fake/Stub/Spy khác nhau, thời gian biên dịch bộ test
    tăng vọt và kích thước nhị phân test phình to; chữ ký struct mang 4 tham số generic dài dòng.

[Cách B: Trait Object]  struct OrderService<'a> { gateway: &'a dyn PaymentGateway, ... }
  • Trên ngăn xếp chỉ chứa MỘT Con trỏ béo (Fat Pointer — 16 byte trên kiến trúc 64-bit):
       ┌─────────────────────┬──────────────────────┐
       │ data_ptr (8 byte)   │ vtable_ptr (8 byte)  │ ──► Bảng hàm ảo (.rodata):
       └──────────┬──────────┴──────────────────────┘     [drop_in_place, size, align, debit]
                  ▼
       Đối tượng thực (`RealGateway` / `SpyGateway` / `AlwaysFailGateway`)
  • Ưu: `OrderService::place_order` chỉ biên dịch ĐÚNG MỘT LẦN; hoán đổi bất kỳ Stub/Spy/Fake
    nào ở thời gian chạy với chi phí chỉ vài nano-giây cho mỗi giao dịch (vốn không đáng kể so
    với I/O thật bên ngoài).
```

Chính nhờ sử dụng `&'a dyn PaymentGateway` kết hợp `&'a dyn InventoryStore`, `&'a dyn OrderRepository` và `&'a dyn IdGenerator`, cấu trúc `OrderService<'a>` trong `ch55` giữ được chữ ký gọn gàng, tốc độ biên dịch bộ kiểm thử siêu nhanh và khả năng phối trộn tự do mọi *Dummy*, *Stub*, *Spy*, *Mock* và *Fake* trong cùng một API thống nhất.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét tình huống một kỹ sư muốn đưa `SpyGateway` (dùng `RefCell<Vec<u64>>`) vào bài kiểm thử đa luồng bằng `Arc::new(SpyGateway::new())` khi `trait PaymentGateway: Send + Sync` có ràng buộc đồng thời đa luồng.

1. Tại sao trình biên dịch lập tức báo lỗi **`E0277`** ngay trên khối `impl PaymentGateway for SpyGateway`? Kiểu dữ liệu nào nên thay thế cho `RefCell` trong bối cảnh đa luồng?
2. Quay lại trường hợp đơn luồng với `RefCell`, giả sử một bài kiểm thử viết:
   `let calls_ref = spy.calls.borrow();` rồi mới gọi `checkout(&cart, &spy, 10).unwrap();` và cuối cùng viết `assert_eq!(*calls_ref, vec![80_000]);`. Chương trình có biên dịch được không, và kết quả lúc chạy là gì?
3. Nếu trong `StrictExpectGateway::drop`, ta xóa điều kiện `!std::thread::panicking()` thì kịch bản gì xảy ra khi một bài kiểm thử thất bại ở dòng `assert_eq!(1, 2)` *trước* khi tới `mock.verify()`?

- **Phân tích**:
  1. `RefCell<T>` chỉ kiểm đếm cờ `borrow_flag` bằng phép cộng trừ thông thường (không nguyên tử) nên **không cài đặt `Sync`** — nếu hai luồng cùng giữ `&SpyGateway` và cùng gọi `.borrow_mut()`, cả hai sẽ tạo ra *data race* ở bộ đếm tham chiếu và làm hỏng `Vec` trên Heap! Do đó `rustc` chặn ngay với `E0277: RefCell<Vec<u64>> cannot be shared between threads safely`. Để chia sẻ `SpyGateway` qua `Arc` trong môi trường đa luồng, phải thay `RefCell<Vec<u64>>` bằng **`Mutex<Vec<u64>>`** (như cách `InMemoryInventory` và `InMemoryOrderRepo` đã làm trong `ch55`).
  2. Chương trình **vẫn biên dịch bình thường** (vì `RefCell::borrow` nhận `&self` và trả về `Ref<'_, Vec<u64>>`, hoàn toàn hợp lệ theo quy tắc vay mượn tĩnh), nhưng khi chạy tới dòng `checkout(&cart, &spy, 10)`, hàm `SpyGateway::debit` gọi `self.calls.borrow_mut()` trong khi `calls_ref` vẫn đang giữ `borrow_flag == 1`, khiến `RefCell` lập tức hoảng loạn (**`already borrowed: BorrowMutError`**).
  3. Khi `assert_eq!(1, 2)` hoảng loạn, trình biên dịch bắt đầu *xổ cuộn ngăn xếp* (*stack unwinding*) và chạy `Drop::drop` của `mock`. Tại thời điểm này `mock.actual` vẫn rỗng (khác với `expected`), nên nếu thiếu `!std::thread::panicking()`, `Drop::drop` lại kích hoạt thêm một `panic!` thứ hai ngay trong lúc đang tháo ngăn xếp. Rust coi **panic chồng panic** là trạng thái không thể phục hồi và lập tức hủy tiến trình (*abort*), làm gián đoạn trình chạy `cargo test` thay vì chỉ đánh dấu bài test đó thất bại.
</details>

---

### 5. Kiểm thử theo Tính chất (*Property-Based*), Thu nhỏ Phản ví dụ & Kiểm thử Mờ (*Fuzzing*)

Mọi bài kiểm thử đơn vị theo kiểu ví dụ mẫu (*example-based test*) đều có một điểm mù cố hữu: bạn chỉ đang kiểm chứng hàm tại một vài tọa độ đơn lẻ do chính trí tưởng tượng của bạn nghĩ ra, trong khi không gian đầu vào thực tế của kiểu `u64` hay chuỗi UTF-8 rộng lớn gấp hàng tỷ tỷ lần. Nếu hàm `after_discount(percent)` vô tình viết sai phép trừ thành `total - total * pct / 100` (gây tràn số khi `total > u64::MAX / 100`) hoặc quên `.min(100)` (gây trừ lố khiến `total - discount` bị *underflow* khi `percent = 101`), hàng chục bài test đẹp đẽ với `total = 100_000` và `percent = 15` vẫn báo xanh rực rỡ!

**Kiểm thử theo Tính chất (*Property-Based Testing — PBT*)** đảo ngược cách tiếp cận: thay vì viết thủ công các cặp `(đầu_vào, đầu_ra_kỳ_vọng)`, bạn phát biểu các **định luật đại số và bất biến hệ thống** đúng với *mọi* đầu vào hợp lệ thuộc miền $\mathcal{D}$:

$$\forall x \in \mathcal{D}:\quad P(x) = \text{true}$$

Trong crate `ch55`, thay vì dùng các giá trị rời rạc, bộ kiểm thử tính chất kiểm chứng bốn họ bất biến cốt lõi:

1. **Tính bị chặn và tính đơn điệu (*Bounds & Monotonicity*)**: Với mọi giỏ hàng không rỗng và mọi $0 \le p_1 \le p_2$:
   $$0 \le \text{after\_discount}(p_2) \le \text{after\_discount}(p_1) \le \text{total}()$$
   Giảm giá nhiều hơn tuyệt đối không được phép làm số tiền phải trả tăng lên.
2. **Phần tử đơn vị và biên bão hòa (*Identity & Absorption*)**: `after_discount(0) == total()` và $\forall p \ge 100,\; \text{after\_discount}(p) == 0$.
3. **Định luật bảo toàn tài nguyên xuyên qua nhiễu lỗi (*Conservation Invariant*)**: Qua `300` lượt đặt hàng ngẫu nhiên có `25%` lỗi thanh toán xen kẽ tình huống hết kho, tại mọi thời điểm sau mỗi giao dịch:
   $$\text{available}(i) + \text{sold}(i) = \text{initial\_stock}(i)$$
4. **Hợp đồng đồng nhất bộ phận và toàn thể**: Tổng tiền toàn giỏ luôn bằng đúng tổng thành tiền từng dòng riêng lẻ cộng lại.

#### Cơ chế Thu nhỏ Phản ví dụ (*Counterexample Shrinking*)

Một nhược điểm của việc sinh đầu vào ngẫu nhiên thô sơ là khi tìm ra một lỗi hiếm gặp, phản ví dụ đầu tiên thường cực kỳ nhiễu loạn — ví dụ một giỏ hàng dài `47` món với giá `8_391_742_103` đồng và mã giảm giá `394%`. Đọc nhật ký đó rất khó biết đâu là nguyên nhân kích hoạt lỗi. Các thư viện chuyên nghiệp như `proptest` hay `quickcheck` khắc phục bằng **Thu nhỏ Phản ví dụ (*Shrinking*)**: một khi tìm ra đầu vào $x_{\text{fail}}$ làm sai tính chất, hệ thống tự động thu hẹp $x$ dần về phía giá trị đơn giản nhất vẫn còn tái hiện đúng lỗi đó.

```text
QUÁ TRÌNH TÌM & THU NHỎ PHẢN VÍ DỤ NHỊ PHÂN TRONG `ch55::check_u64_property` + `shrink_u64`
──────────────────────────────────────────────────────────────────────────────────────────
Tính chất giả định sai khi x >= 42 (ví dụ lỗi ranh giới hoặc thiếu kẹp biên giảm giá):

  [Pha 1: Khám phá bằng Generator LCG tất định]
    case #0: 512_903  ->  `prop(512_903)` = false!  ──► PHÁT HIỆN PHẢN VÍ DỤ GỐC: 512_903

  [Pha 2: Thu nhỏ nhị phân `shrink_u64` với bất biến: `lo` ĐẠT, `failing` HỎNG]
    Kiểm tra biên đáy: `still_fails(0)` -> false (`lo = 0`, `failing = 512_903`)
    Bước 1: mid = 256_451  ──► HỎNG ──► failing = 256_451
    Bước 2: mid = 128_225  ──► HỎNG ──► failing = 128_225
    ...
    Bước 14: lo = 32, mid = 48  ──► HỎNG ──► failing = 48
    Bước 15: lo = 32, mid = 40  ──► ĐẠT  ──► lo = 40
    Bước 16: lo = 40, mid = 44  ──► HỎNG ──► failing = 44
    Bước 17: lo = 40, mid = 42  ──► HỎNG ──► failing = 42
    Bước 18: lo = 40, mid = 41  ──► ĐẠT  ──► lo = 41  (lúc này `lo + 1 == failing`)
    ──► TRẢ VỀ PHẢN VÍ DỤ TỐI GIẢN: `shrunk = 42` chỉ sau ~19 phép thử (O(log N))!
```

Nhờ tích hợp sẵn **bộ sinh LCG có hạt giống cố định (`Generator::new(seed)`)** và hàm **`shrink_u64`**, bộ kiểm thử tính chất trong `ch55` hoàn toàn tất định khi tái hiện lỗi trên CI (chỉ cần giữ nguyên `seed`), đồng thời chỉ ra chính xác biên nhỏ nhất gây vỡ bất biến mà không phụ thuộc vào thư viện ngoài.

#### Ảo giác Độ phủ Dòng mã (*Line Coverage Illusion*), Kiểm toán Đột biến (*Mutation Score*) & Fuzzing

Một chỉ số thường bị lạm dụng trong các dự án công nghiệp là **Độ phủ dòng mã (*Line Coverage*)** đo bằng `cargo llvm-cov`. Độ phủ `95%` chỉ cho bạn biết rằng *`95%` số dòng mã đã từng được CPU bước qua trong lúc chạy test*, chứ **hoàn toàn không chứng minh rằng các câu lệnh khẳng định (`assert!`) thực sự kiểm tra xem các dòng đó tính đúng hay tính sai**! Thậm chí nếu bạn xóa sạch toàn bộ `assert_eq!` trong một bài test mà chỉ giữ lại lời gọi hàm, độ phủ dòng mã vẫn đạt `100%` trong khi năng lực bắt lỗi bằng `0%`.

Để đo lường chất lượng thật sự của bộ kiểm thử, kỹ sư dùng **Kiểm toán Đột biến (*Mutation Testing*)** (trong hệ sinh thái Rust có `cargo-mutants` và tư duy đã thực hành tại [Chương 45](./chuong_45.md)): công cụ cố tình gieo từng lỗi nhỏ (*mutant*) vào mã sản xuất — ví dụ đổi `+` thành `-`, xóa dòng `rollback_inventory(self.inventory, &reserved);`, hoặc thay `<` thành `<=` — rồi chạy lại bộ test. Mỗi đột biến bị bộ test đánh đỏ được tính là bị tiêu diệt (*killed*); đột biến nào lọt qua lưới kiểm tra vẫn cho kết quả xanh là đột biến sống sót (*survived*), phơi bày đúng lỗ hổng trong các ca kiểm thử của bạn.

Cuối cùng, **Kiểm thử Mờ (*Fuzzing* với `cargo-fuzz`)** mở rộng tư duy Property-Based xuống tầng byte thô và cấu trúc dữ liệu phức tạp. Thay vì bộ sinh ngẫu nhiên mù, `libFuzzer` thu thập phản hồi từ bảng đồ phủ nhánh (*edge coverage*) của CPU trong quá trình chạy: mỗi khi một chuỗi byte đột biến mở khóa được một nhánh `if` hoặc `match` mới bên trong bộ phân tích, fuzzer giữ lại chuỗi byte đó làm hạt giống để tiếp tục đột biến sâu hơn — tự động xuyên thủng các điều kiện lồng nhau để phanh phui lỗi `panic!`, lỗi tràn chỉ số lát cắt UTF-8, hoặc vòng lặp vô tận (DoS) tương tự cách kẻ tấn công rà quét ở [Chương 42](./chuong_42.md).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử hàm `Cart::after_discount` từng được viết ngây thơ là `let total = self.total(); total - total * (percent as u64) / 100` (thiếu `.min(100)` và nhân trực tiếp `total * pct`), đồng thời hàm `OrderService::place_order` quên gọi `rollback_inventory` ở nhánh lỗi thanh toán (`Err(reason)` từ `gateway.debit`). Một kỹ sư viết 5 bài unit test kiểm tra `Cart::add` (1 sản phẩm), `Cart::after_discount(10)` trên `100_000`, và `place_order` thành công, đạt **`92%` độ phủ dòng mã**.

1. Tại sao hai lỗi nghiêm trọng trên vẫn lọt lưới dù độ phủ dòng mã rất cao?
2. Khi chạy bộ kiểm thử theo tính chất (`prop_discount_is_monotone_and_bounded` và `prop_inventory_is_conserved_under_random_success_and_failures`) kèm `shrink_u64`, những triệu chứng nào sẽ lập tức bộc lộ?

- **Phân tích**:
  1. Hai lỗi nằm ở **nhánh ngoại lệ** và **biên toán học** không được bất kỳ ca ví dụ đẹp đẽ nào chạm tới hoặc khẳng định:
     - Với `after_discount`: tất cả các ca test mẫu chỉ dùng `percent <= 100` và `total` nhỏ nên không kích hoạt tràn số `total * pct` lẫn trừ âm (*underflow*) khi `percent > 100`.
     - Với `place_order`: bài test chỉ chạy luồng thành công (`Ok`) nên không bao giờ đi vào nhánh `Err(reason)` của `gateway.debit`; ngay cả khi có gọi qua nhánh lỗi đó, nếu bài test chỉ kiểm tra `assert!(service.place_order(...).is_err())` mà **không** kiểm tra `inv.available(...)` sau lỗi, lỗi rò rỉ tồn kho vẫn sống sót (Mutation Score = 0% cho nhánh bù trừ!).
  2. Bộ kiểm thử tính chất `prop_discount_is_monotone_and_bounded` cho `percent` chạy tới `149` lập tức kích hoạt hoảng loạn trừ âm (`attempt to subtract with overflow`) ở ngay `percent = 101`, và nếu bọc qua `check_u64_property`, `shrink_u64` sẽ thu nhỏ mọi giá trị `percent = 148` hay `percent = 999` về đúng biên tối thiểu **`101`**. Đồng thời, `prop_inventory_is_conserved_under_random_success_and_failures` ngay ở lần `SeededFlakyGateway` từ chối thanh toán đầu tiên (`25%` xác suất) sẽ lập tức phá vỡ đẳng thức `available + sold == initial_stock`, bắt chính xác lỗi thiếu `rollback_inventory`.
</details>

---

### 6. Kiểm thử Đầu–Cuối (E2E) Không Bất Định & Kỷ luật Tắt Nhiễu Thời gian / Ngẫu nhiên

Nhiều kỹ sư lầm tưởng rằng "E2E test đồng nghĩa với việc phải gọi `std::thread::sleep` để chờ luồng nền hoặc gọi `SystemTime::now()` để lấy ngày giờ hiện tại". Chính thói quen đưa các nguồn **không tất định (*non-determinism*)** vào lõi nghiệp vụ biến tầng E2E thành nguồn cơn của bộ CI chập chờn.

Có bốn nguồn không tất định phổ biến cần cô lập đằng sau giao ước `trait` tương tự như cổng thanh toán:
1. **Đồng hồ hệ thống (`SystemTime::now()` / `Instant::now()`)**: Tách thành `trait Clock { fn now(&self) -> u64; }`. Trong ứng dụng thật gắn `SystemClock`, còn trong kiểm thử gắn `FakeClock` có thể tua thời gian tiến thẳng `3.600` giây chỉ trong `1` nano-giây mà không cần `sleep` bất kỳ mili-giây nào (kỹ thuật này được áp dụng trực tiếp cho cửa sổ trượt ở [Chương 59](./chuong_59.md)).
2. **Bộ sinh mã ngẫu nhiên (`UUID` / Entropy hệ điều hành)**: Tách thành `trait IdGenerator` như trong `ch55`, thay thế bằng `SequenceIdGen` (`ORD-0001`, `ORD-0002`, ...) để kiểm tra định dạng hóa đơn và tra cứu đối chiếu khớp `100%` ở mọi lần chạy.
3. **Mạng và Tệp cấu hình bên ngoài**: Đối với tầng E2E mô phỏng tốc độ cao (`tests/integration.rs`), phối hợp toàn bộ chuỗi thành phần thật bằng các `Fake` chuẩn mực trong bộ nhớ (`InMemoryInventory` + `InMemoryOrderRepo` + `RealGateway`) hoặc bộ định tuyến HTTP trong RAM như `tower::ServiceExt::oneshot` ở [Chương 61](./chuong_61.md).
4. **Động cơ tiến trình thật có độ trễ lớn (Database Postgres, trình duyệt thật)**: Tách thành nhóm ít ỏi các bài E2E tầng đỉnh mang nhãn `#[ignore = "requires live database"]` để luồng gõ mã hàng ngày (`cargo test`) chạy trong vài mili-giây, còn đường ống trước phát hành chạy tường minh bằng `cargo test -- --ignored`.

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai Kim tự tháp Kiểm thử trên ba hệ sinh thái ngôn ngữ tiêu biểu (`C/C++`, `Python/JS/Go` và `Rust 2024`), sự khác biệt về hệ thống kiểu, quyền truy cập mô-đun và công cụ mặc định tạo ra những rào cản và lợi thế hoàn toàn khác nhau:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` (`ch55`) |
|---|---|---|---|
| **Trình chạy & Tách mã test** | Phải tích hợp thư viện ngoài (GoogleTest, Catch2) + CMake; dễ quên `#ifdef` khiến mã test lọt vào bản dựng. | Python (`pytest`) / JS (`vitest`) là gói ngoài; Go tích hợp `go test` qua tệp `*_test.go`. | **Tích hợp trong `rustc`**: `#[cfg(test)]` bị cắt bỏ hoàn toàn khỏi nhị phân phát hành ngay ở pha biên dịch cú pháp. |
| **Biên giới Integration Test** | Không có khái niệm crate độc lập mặc định; dễ vô tình include thẳng header nội bộ mà không hay biết. | Python không có kiểm tra riêng tư cứng; Go hỗ trợ `package foo_test` nhưng không chặn truy cập cùng thư mục bằng hệ thống crate chặt. | **Thư mục `tests/*.rs` là crate ngoài**: chỉ thấy `pub API`, bắt chính xác lỗi quên `pub` hoặc lộ kiểu nội bộ ngay lúc biên dịch (`E0603`). |
| **Test Double & Tiêm phụ thuộc** | C++ dùng lớp ảo (*virtual interface*) + con trỏ thô (rủi ro *dangling pointer* nếu vòng đời Mock ngắn hơn SUT). | Python/JS lạm dụng *monkey-patching* (`unittest.mock.patch`) sửa đè hàm toàn cục lúc chạy, dễ gãy khi tái cấu trúc. | **`trait` + `&dyn Trait` + `RefCell`/`Mutex`**: Borrow Checker kiểm soát vòng đời `&'a dyn` tĩnh; cấm thay hàm lén lút lúc chạy. |
| **Kiểm thử Tài liệu (Doctest)** | Không có cơ chế biên dịch và chạy khối mã mẫu trong Doxygen mặc định. | Python `doctest` có sẵn nhưng chỉ chạy lúc runtime nếu khớp chuỗi text (dễ bỏ sót lỗi kiểu). | **`rustdoc --test`**: biên dịch thật mọi khối ` ``` ` trong `///`, giữ ví dụ tài liệu đồng bộ `100%` với API công khai. |
| **Property Testing & Fuzzing** | RapidCheck / libFuzzer tồn tại nhưng cấu hình phức tạp và dễ dính UB (*Undefined Behavior*) khó khoanh vùng. | Hypothesis (Python) mạnh về shrinking; Go 1.18+ tích hợp `testing/fuzz`. | **`Generator` thuần std + `proptest` + `cargo-fuzz`**: mọi lỗi tràn số nguyên đều nổ rõ ràng trong test debug; fuzzing chạy an toàn không dính UB ngoài `unsafe`. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Rò rỉ mã hỗ trợ test vào nhị phân phát hành bằng `#[allow(dead_code)]`**:
   - ❌ **Đối mẫu**: Định nghĩa `struct SpyGateway` hoặc hàm `fn reset_for_test()` thẳng ở cấp crate trong `src/lib.rs`, rồi gắn `#[allow(dead_code)]` để dập cảnh báo khi biên dịch bản phát hành. Điều này vừa làm phình nhị phân, vừa tạo lỗ hổng cho phép mã sản xuất gọi nhầm vào cấu trúc giả lập.
   - ✅ **Chuẩn mực**: Đặt mọi *Dummy*, *Stub*, *Spy*, *Mock* dùng riêng cho đơn vị vào bên trong `#[cfg(test)] mod test_doubles`, còn các *Fake* tổng quát dùng chung với `tests/` thì thiết kế thành thành phần công khai sạch sẽ (hoặc đặt các hàm phụ trợ tích hợp vào `tests/common/mod.rs`).
2. **Kiểm thử phụ thuộc thời gian thực (`sleep`) hoặc entropy hệ thống**:
   - ❌ **Đối mẫu**: Dùng `std::thread::sleep(Duration::from_millis(50))` để chờ hết hạn phiên hoặc dùng `SystemTime::now()` để sinh khóa giao dịch bên trong test — biến bộ test thành *flaky* dưới tải CI cao và lãng phí hàng chục giây chờ đợi vô ích.
   - ✅ **Chuẩn mực**: Tiêm `trait Clock` / `trait IdGenerator` hoặc truyền dấu thời gian làm tham số; dùng `Generator::new(seed)` có hạt giống cố định cho mọi phép kiểm thử tính chất để lỗi luôn tái hiện lại `100%` giống nhau.
3. **Khẳng định lỏng lẻo che giấu sai lệch biến thể lỗi**:
   - ❌ **Đối mẫu**: Viết `assert!(cart.add("A", 10_000, 0).is_err());` hoặc `assert!(service.place_order(&cart, 0).is_err());` — nếu một lần sửa mã vô tình làm hàm trả về `TotalOverflow` thay vì `ZeroQuantity` hoặc quên hoàn kho khi lỗi, bài test vẫn báo xanh!
   - ✅ **Chuẩn mực**: Khẳng định chính xác biến thể lỗi (`assert_eq!(..., Err(CartError::ZeroQuantity))`) và kiểm chứng hậu điều kiện bảo toàn trạng thái sau lỗi (`assert!(cart.is_empty())`, `assert_eq!(inv.available("CPU"), initial)`).
4. **Dùng `.unwrap()` mù trong code sản xuất hoặc giữ `RefCell::borrow()` xuyên qua lời gọi hàm**:
   - ❌ **Đối mẫu**: Trong `SpyGateway`, giữ `let calls = spy.calls.borrow();` rồi mới gọi hàm cần test khiến `RefCell` nổ panic `BorrowMutError`; hoặc trong `StrictExpectGateway::drop` không kiểm tra `std::thread::panicking()` gây *abort* toàn tiến trình khi test thất bại.
   - ✅ **Chuẩn mực**: Bọc truy cập đọc của Spy trong phương thức ngắn `.calls() -> Vec<u64>` để trả ngay `Ref` trước khi về, và luôn kiểm tra `!std::thread::panicking()` trong mọi kiểm chứng `Drop` của Mock.
5. **Kiểm thử chi tiết nội bộ thay vì hợp đồng hành vi**:
   - ❌ **Đối mẫu**: Ép test phụ thuộc vào thứ tự lưu phần tử nội bộ của `HashMap` hoặc ép `Cart` phơi bày `pub items: Vec<CartLine>` chỉ để test dễ đọc trực tiếp, làm phá vỡ tính đóng gói bất biến của `Cart`.
   - ✅ **Chuẩn mực**: Giữ `items` là trường riêng tư nhằm bảo vệ bất biến `Cart::add`, cung cấp hàm đọc chỉ-đọc `pub fn lines(&self) -> &[CartLine]`, và kiểm thử hành vi quan sát được ở tầng thấp nhất phù hợp.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây phân rã từng mảnh ghép của Kim tự tháp Kiểm thử thành những chương trình nhỏ tự chạy hoàn chỉnh bằng Rust 2024 thuần thư viện chuẩn (`rustc --edition 2024`). Hãy tự biên dịch và thử sửa từng nhánh lỗi để quan sát trực tiếp phản ứng của hệ thống kiểu và trình chạy kiểm thử.

### Thí nghiệm 1: Vòng lặp TDD (*Red–Green–Refactor*) & Bảo đảm An toàn Lỗi Mạnh

Thí nghiệm này cài đặt lõi `Cart` theo kỷ luật TDD: mọi phép toán cộng dồn đều kiểm tra rỗng tên, đơn giá bằng `0`, số lượng bằng `0`, lệch đơn giá (`PriceMismatch`) và tràn tổng tiền (`TotalOverflow`) *trước* khi làm biến đổi trạng thái nội bộ, đồng thời tính giảm giá an toàn ngay cả ở biên `u64::MAX`.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
struct CartLine {
    name: String,
    unit_price: u64,
    quantity: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CartError {
    EmptyItemName,
    ZeroQuantity,
    ZeroUnitPrice,
    PriceMismatch {
        name: String,
        existing: u64,
        attempted: u64,
    },
    TotalOverflow,
}

#[derive(Default)]
struct Cart {
    items: Vec<CartLine>,
}

impl Cart {
    fn add(&mut self, name: &str, unit_price: u64, quantity: u32) -> Result<(), CartError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(CartError::EmptyItemName);
        }
        if unit_price == 0 {
            return Err(CartError::ZeroUnitPrice);
        }
        if quantity == 0 {
            return Err(CartError::ZeroQuantity);
        }
        let added = unit_price
            .checked_mul(u64::from(quantity))
            .ok_or(CartError::TotalOverflow)?;
        if self.total().checked_add(added).is_none() {
            return Err(CartError::TotalOverflow);
        }
        if let Some(line) = self.items.iter_mut().find(|l| l.name == trimmed) {
            if line.unit_price != unit_price {
                return Err(CartError::PriceMismatch {
                    name: trimmed.to_string(),
                    existing: line.unit_price,
                    attempted: unit_price,
                });
            }
            line.quantity += quantity;
        } else {
            self.items.push(CartLine {
                name: trimmed.to_string(),
                unit_price,
                quantity,
            });
        }
        Ok(())
    }

    fn total(&self) -> u64 {
        self.items
            .iter()
            .map(|l| l.unit_price * u64::from(l.quantity))
            .sum()
    }

    fn after_discount(&self, percent: u32) -> u64 {
        let total = self.total();
        let pct = u64::from(percent.min(100));
        let discount = (total / 100) * pct + ((total % 100) * pct) / 100;
        total - discount
    }
}

fn main() {
    let mut cart = Cart::default();
    assert_eq!(cart.add("  ", 10_000, 1), Err(CartError::EmptyItemName));
    cart.add("Sách Rust", 120_000, 2).unwrap();
    assert_eq!(
        cart.add("Sách Rust", 90_000, 1),
        Err(CartError::PriceMismatch {
            name: "Sách Rust".to_string(),
            existing: 120_000,
            attempted: 90_000,
        })
    );
    // An toàn lỗi mạnh: giỏ hàng vẫn nguyên 240.000đ sau khi lệnh lỗi bị từ chối!
    assert_eq!(cart.total(), 240_000);
    assert_eq!(cart.after_discount(25), 180_000);
    assert_eq!(cart.after_discount(200), 0);
    println!("Thí nghiệm 1 đạt: tổng = {}, sau giảm 25% = {}", cart.total(), cart.after_discount(25));
}
```

### Thí nghiệm 2: Năm Loại Test Double & Kịch bản BDD *Given–When–Then*

Thí nghiệm này minh họa cách thiết kế đồng thời **Dummy**, **Stub**, **Spy** (với `RefCell`), và **Mock** (tự kiểm chứng kỳ vọng ở `verify()` và `Drop` an toàn trước *double panic*) qua cùng một giao ước `&dyn PaymentGateway`, đặt trong kịch bản BDD dễ đọc.

```rust
use std::cell::RefCell;

trait PaymentGateway {
    fn debit(&self, amount: u64) -> Result<String, String>;
}

struct DummyGateway;
impl PaymentGateway for DummyGateway {
    fn debit(&self, _: u64) -> Result<String, String> {
        panic!("DummyGateway không bao giờ được phép bị gọi");
    }
}

struct StubFailGateway(&'static str);
impl PaymentGateway for StubFailGateway {
    fn debit(&self, _: u64) -> Result<String, String> {
        Err(self.0.to_string())
    }
}

struct SpyGateway(RefCell<Vec<u64>>);
impl SpyGateway {
    fn new() -> Self {
        Self(RefCell::new(Vec::new()))
    }
    fn calls(&self) -> Vec<u64> {
        self.0.borrow().clone()
    }
}
impl PaymentGateway for SpyGateway {
    fn debit(&self, amount: u64) -> Result<String, String> {
        self.0.borrow_mut().push(amount);
        Ok(format!("SPY-{amount}"))
    }
}

struct MockGateway {
    expected: Vec<u64>,
    actual: RefCell<Vec<u64>>,
    verified: bool,
}
impl MockGateway {
    fn expecting(expected: Vec<u64>) -> Self {
        Self {
            expected,
            actual: RefCell::new(Vec::new()),
            verified: false,
        }
    }
    fn verify(mut self) {
        assert_eq!(*self.actual.borrow(), self.expected);
        self.verified = true;
    }
}
impl Drop for MockGateway {
    fn drop(&mut self) {
        if !self.verified && !std::thread::panicking() {
            assert_eq!(*self.actual.borrow(), self.expected);
        }
    }
}
impl PaymentGateway for MockGateway {
    fn debit(&self, amount: u64) -> Result<String, String> {
        self.actual.borrow_mut().push(amount);
        Ok("MOCK-OK".to_string())
    }
}

fn pay_order(subtotal: u64, discount_pct: u32, gw: &dyn PaymentGateway) -> Result<String, String> {
    let pct = u64::from(discount_pct.min(100));
    let payable = subtotal - (subtotal / 100) * pct - ((subtotal % 100) * pct) / 100;
    if payable == 0 {
        return Err("Miễn phí hoặc giỏ rỗng".to_string());
    }
    gw.debit(payable)
}

fn main() {
    // Kịch bản BDD 1: GIVEN đơn 0đ -> WHEN thanh toán -> THEN Dummy không bị gọi
    assert!(pay_order(0, 0, &DummyGateway).is_err());

    // Kịch bản BDD 2: GIVEN đơn 1.000.000đ -> WHEN VIP giảm 15% -> THEN Spy ghi đúng 850.000đ
    let spy = SpyGateway::new();
    assert_eq!(pay_order(1_000_000, 15, &spy).unwrap(), "SPY-850000");
    assert_eq!(spy.calls(), vec![850_000]);

    // Kịch bản BDD 3: Stub lỗi luôn báo lỗi rõ ràng
    assert_eq!(
        pay_order(500_000, 0, &StubFailGateway("Hết hạn thẻ")),
        Err("Hết hạn thẻ".to_string())
    );

    // Kịch bản BDD 4: Mock tự xác nhận đúng kỳ vọng
    let mock = MockGateway::expecting(vec![400_000]);
    let _ = pay_order(500_000, 20, &mock).unwrap();
    mock.verify();

    println!("Thí nghiệm 2 đạt: cả 4 Test Double (Dummy, Stub, Spy, Mock) đều vận hành chuẩn!");
}
```

### Thí nghiệm 3: Tích hợp Đa Cổng & Hoàn tác Bảo toàn Tồn kho trên `OrderService`

Thí nghiệm này mô phỏng tầng **Integration test** bằng hai *Fake* trong bộ nhớ (`BTreeMap` bọc trong `Mutex`) và kiểm chứng cơ chế bù trừ hoàn kho nguyên tử: nếu dòng hàng thứ hai thiếu hàng hoặc cổng thanh toán từ chối, toàn bộ số lượng dòng thứ nhất đã giữ trước đó phải quay lại kho nguyên vẹn.

```rust
use std::collections::BTreeMap;
use std::sync::Mutex;

trait InventoryStore {
    fn available(&self, item: &str) -> u32;
    fn reserve(&self, item: &str, qty: u32) -> Result<(), String>;
    fn release(&self, item: &str, qty: u32);
}

trait PaymentGateway {
    fn debit(&self, amount: u64) -> Result<String, String>;
}

struct FakeInventory(Mutex<BTreeMap<String, u32>>);
impl FakeInventory {
    fn with_items(items: &[(&str, u32)]) -> Self {
        let map = items.iter().map(|&(k, v)| (k.to_string(), v)).collect();
        Self(Mutex::new(map))
    }
}
impl InventoryStore for FakeInventory {
    fn available(&self, item: &str) -> u32 {
        self.0.lock().unwrap().get(item).copied().unwrap_or(0)
    }
    fn reserve(&self, item: &str, qty: u32) -> Result<(), String> {
        let mut g = self.0.lock().unwrap();
        let avail = g.get(item).copied().unwrap_or(0);
        if avail < qty {
            return Err(format!("Hết hàng {item}: cần {qty}, còn {avail}"));
        }
        g.insert(item.to_string(), avail - qty);
        Ok(())
    }
    fn release(&self, item: &str, qty: u32) {
        let mut g = self.0.lock().unwrap();
        let e = g.entry(item.to_string()).or_insert(0);
        *e = e.saturating_add(qty);
    }
}

struct StubErrGateway;
impl PaymentGateway for StubErrGateway {
    fn debit(&self, _: u64) -> Result<String, String> {
        Err("Cổng ngân hàng bảo trì".to_string())
    }
}

fn place_atomic_order(
    lines: &[(&str, u64, u32)],
    inv: &dyn InventoryStore,
    gw: &dyn PaymentGateway,
) -> Result<String, String> {
    let mut reserved = Vec::new();
    let mut total = 0u64;
    for &(name, price, qty) in lines {
        if let Err(err) = inv.reserve(name, qty) {
            for (r_name, r_qty) in reserved.into_iter().rev() {
                inv.release(r_name, r_qty);
            }
            return Err(err);
        }
        reserved.push((name, qty));
        total += price * u64::from(qty);
    }
    match gw.debit(total) {
        Ok(tx) => Ok(tx),
        Err(err) => {
            for (r_name, r_qty) in reserved.into_iter().rev() {
                inv.release(r_name, r_qty);
            }
            Err(err)
        }
    }
}

fn main() {
    let inv = FakeInventory::with_items(&[("CPU", 5), ("GPU", 1)]);
    // Ca 1: GPU thiếu -> CPU đã trừ trước đó phải hoàn trả về đủ 5!
    let err1 = place_atomic_order(&[("CPU", 5_000_000, 2), ("GPU", 10_000_000, 3)], &inv, &StubErrGateway);
    assert!(err1.is_err());
    assert_eq!(inv.available("CPU"), 5);
    assert_eq!(inv.available("GPU"), 1);

    // Ca 2: Đủ hàng nhưng cổng thanh toán lỗi -> hoàn trả cả CPU và GPU!
    let err2 = place_atomic_order(&[("CPU", 5_000_000, 2), ("GPU", 10_000_000, 1)], &inv, &StubErrGateway);
    assert_eq!(err2, Err("Cổng ngân hàng bảo trì".to_string()));
    assert_eq!(inv.available("CPU"), 5);
    assert_eq!(inv.available("GPU"), 1);

    println!("Thí nghiệm 3 đạt: bất biến bảo toàn tồn kho được giữ nguyên sau mọi thất bại!");
}
```

### Thí nghiệm 4: Kiểm thử Tính chất (*Property-Based*) & Thu nhỏ Phản ví dụ Nhị phân

Thí nghiệm này chứng minh cách một bộ sinh tất định `Generator(seed)` tìm ra một phản ví dụ rất lớn (`x >= 101`) cho một hàm giảm giá cài đặt lỗi, và sau đó hàm `shrink_u64` thu gọn phản ví dụ đó trong $O(\log N)$ bước về chính xác biên tối thiểu `101`.

```rust
struct Generator(u64);
impl Generator {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }
    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + (self.next_u64() % (hi - lo + 1))
    }
}

fn shrink_u64<F>(mut failing: u64, mut still_fails: F) -> u64
where
    F: FnMut(u64) -> bool,
{
    if failing == 0 || !still_fails(failing) {
        return failing;
    }
    if still_fails(0) {
        return 0;
    }
    let mut lo = 0u64;
    while lo + 1 < failing {
        let mid = lo + (failing - lo) / 2;
        if still_fails(mid) {
            failing = mid;
        } else {
            lo = mid;
        }
    }
    failing
}

/// Hàm giả định có lỗi: quên kẹp `percent <= 100`, dùng `saturating_sub` tạo số 0,
/// nhưng lại lỗi với phép kiểm tra logic nếu ta mô phỏng phép tính sai bằng `checked_sub`.
fn buggy_discount(total: u64, percent: u64) -> Option<u64> {
    let disc = (total / 100) * percent + ((total % 100) * percent) / 100;
    total.checked_sub(disc)
}

fn main() {
    let mut rng = Generator::new(2026);
    let mut original_fail = None;
    for _ in 0..500 {
        let pct = rng.range(50, 1_000_000);
        if buggy_discount(100_000, pct).is_none() {
            original_fail = Some(pct);
            break;
        }
    }
    let raw = original_fail.expect("phải bắt được lỗi tràn số âm");
    let shrunk = shrink_u64(raw, |pct| buggy_discount(100_000, pct).is_none());
    assert!(raw >= 101);
    assert_eq!(shrunk, 101);
    println!("Thí nghiệm 4 đạt: thu nhỏ phản ví dụ từ {raw} -> biên tối thiểu {shrunk}!");
}
```

### Thí nghiệm 5: Kiểm thử Tất định Thời gian & Mã đơn (`Clock` + `SequenceIdGen`)

Thí nghiệm cuối cùng minh họa cách loại bỏ hoàn toàn `std::thread::sleep` và số ngẫu nhiên thật ra khỏi quy trình kiểm tra hạn mức báo giá (*quote expiration*): chỉ bằng `Cell<u64>` bên trong `FakeClock`, bạn có thể kiểm tra hành vi kéo dài nhiều giờ chỉ trong vòng chưa tới `1` micro-giây.

```rust
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

trait Clock {
    fn now(&self) -> u64;
}

trait IdGenerator {
    fn next_id(&self) -> String;
}

struct FakeClock(Cell<u64>);
impl FakeClock {
    fn new(start: u64) -> Self {
        Self(Cell::new(start))
    }
    fn advance(&self, secs: u64) {
        self.0.set(self.0.get() + secs);
    }
}
impl Clock for FakeClock {
    fn now(&self) -> u64 {
        self.0.get()
    }
}

struct SeqIds(AtomicU64);
impl IdGenerator for SeqIds {
    fn next_id(&self) -> String {
        let id = self.0.fetch_add(1, Ordering::Relaxed);
        format!("Q-{id:04}")
    }
}

struct Quote {
    id: String,
    expires_at: u64,
}

impl Quote {
    fn issue(ttl_secs: u64, clock: &dyn Clock, ids: &dyn IdGenerator) -> Self {
        Self {
            id: ids.next_id(),
            expires_at: clock.now() + ttl_secs,
        }
    }
    fn is_valid(&self, clock: &dyn Clock) -> bool {
        clock.now() <= self.expires_at
    }
}

fn main() {
    let clock = FakeClock::new(1_700_000_000);
    let ids = SeqIds(AtomicU64::new(1));
    let quote = Quote::issue(3_600, &clock, &ids);
    assert_eq!(quote.id, "Q-0001");
    assert!(quote.is_valid(&clock));

    // Tua thẳng tới đúng giây thứ 3600 (biên hợp lệ) -> vẫn hợp lệ!
    clock.advance(3_600);
    assert!(quote.is_valid(&clock));

    // Nhích thêm đúng 1 giây -> hết hạn tức thì với 0 ms sleep!
    clock.advance(1);
    assert!(!quote.is_valid(&clock));
    println!("Thí nghiệm 5 đạt: kiểm thử hết hạn 1 giờ bằng FakeClock chỉ tốn 0 ms sleep!");
}
```

### Giải phẫu Kiến trúc Crate `ch55` & Bất biến Hệ thống

Toàn bộ bức tranh hợp nhất của chương nằm trong crate thư viện [code/ch55/src/lib.rs](./code/ch55/src/lib.rs) và bộ kiểm thử tích hợp tách biệt [code/ch55/tests/integration.rs](./code/ch55/tests/integration.rs) với **`#![forbid(unsafe_code)]`**, **`0` `#[allow(dead_code)]`**, **`23` bài unit test**, **`7` bài integration & E2E mô phỏng**, và **`4` doctest** chạy hoàn toàn ngoại tuyến:

1. **Lõi Miền Thuần túy (`Cart`, `CartLine`, `CartError`, `Coupon`)**:
   - Đóng gói hoàn toàn `items: Vec<CartLine>` để bảo vệ ba bất biến: không bao giờ chứa dòng có tên rỗng, đơn giá `0` hay số lượng `0`; mọi sản phẩm trùng tên phải khớp đơn giá (`PriceMismatch`); và tổng tiền không bao giờ tràn `u64` (`checked_mul` + `checked_add`).
   - `Cart::after_discount` tính giảm giá bằng chia phần nguyên chia đôi `(total / 100) * pct + ((total % 100) * pct) / 100` nên không bao giờ tràn ngay cả tại `total == u64::MAX`.
2. **Tầng Giao ước Phụ thuộc & Dịch vụ Đặt hàng (`PaymentGateway`, `InventoryStore`, `OrderRepository`, `IdGenerator`, `OrderService<'a>`)**:
   - Đóng gói chuỗi kiểm tra đầu vào -> giữ kho tuần tự -> thu tiền -> lưu biên lai. Nếu bất kỳ dòng hàng sau nào thiếu kho hoặc thanh toán/lưu trữ thất bại, `rollback_inventory` hoàn trả theo thứ tự ngược toàn bộ phần đã giữ trước đó.
3. **Các Bản Fake Chuẩn (`InMemoryInventory`, `InMemoryOrderRepo`, `SequenceIdGen`)**:
   - Dùng `Mutex<BTreeMap<...>>` và `AtomicU64` bảo đảm tính an toàn luồng `Send + Sync` cùng thứ tự duyệt tất định, xuất khẩu công khai để `tests/integration.rs` ghép nối luồng E2E hoàn chỉnh mà không dùng mạng hay đĩa.
4. **Bộ Sinh & Thu nhỏ Phản ví dụ (`Generator`, `shrink_u64`, `check_u64_property`)**:
   - Thực thi LCG 64-bit có hạt giống cố định kèm bộ thu nhỏ nhị phân $O(\log N)$ giúp phát hiện và cô lập phản ví dụ về biên nhỏ nhất.

Bạn có thể chạy toàn bộ hoặc từng tầng của Kim tự tháp Kiểm thử bằng các lệnh chuẩn dưới đây:

```bash
cd code
cargo test -p ch55                       # Chạy tất cả: 23 unit + 7 integration + 4 doctest
cargo test -p ch55 --lib                 # Chỉ tầng Unit + Property + BDD trong src/lib.rs
cargo test -p ch55 --test integration    # Chỉ tầng Integration / E2E trong tests/integration.rs
cargo test -p ch55 --doc                 # Chỉ các ví dụ tài liệu (Doctests)
cargo test -p ch55 -- --nocapture        # Hiển thị stdout của cả các test xanh
```

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi tổ chức bộ kiểm thử phân tầng, tách `tests/` khỏi `src/` và xây dựng các Test Double thông qua `trait` trong Rust 2024, đây là `5` mã lỗi trình biên dịch phổ biến nhất mà bạn sẽ gặp phải:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0603** | `function 'secret_discount' is private` | Tệp trong `tests/` (crate ngoài) cố gọi hàm hoặc nhập `struct`/`mod` không gắn `pub` từ crate thư viện. | Nếu thuộc hợp đồng công khai, gắn `pub`; nếu là hàm nội bộ, kiểm thử nó ở `#[cfg(test)]` trong `src/lib.rs`. |
| **E0277** | `'RefCell<Vec<u64>>' cannot be shared between threads safely` | Cài đặt `trait PaymentGateway: Send + Sync` cho `SpyGateway` chứa `RefCell` (không có `Sync`). | Thay `RefCell<T>` bằng `Mutex<T>` (hoặc `RwLock<T>`) để đồng bộ hóa đa luồng an toàn. |
| **E0596** | `cannot borrow 'self.calls' as mutable, as it is behind a '&' reference` | Thử gọi `.push(...)` trực tiếp lên trường `Vec` bên trong phương thức nhận `&self` (như `PaymentGateway::debit(&self, ...)`). | Bọc trường cần ghi nhận bằng khả biến nội tại `RefCell<Vec<u64>>` (đơn luồng) hoặc `Mutex<Vec<u64>>` (đa luồng). |
| **E0382** | `borrow of moved value: 'r'` | Truyền trực tiếp biến sở hữu không cài `Copy` (như `OrderReceipt` hoặc `Cart`) vào hàm tiêu thụ giá trị, sau đó lại dùng trong `assert_eq!` hoặc `println!`. | Sửa chữ ký hàm phụ trợ sang nhận tham chiếu `&Receipt` hoặc gọi `.clone()` nếu cần bản sao độc lập. |
| **E0502** | `cannot borrow 'lines' as mutable because it is also borrowed as immutable` | Giữ tham chiếu bất biến vào phần tử bên trong (`&lines[0]` hoặc `cart.lines()`) rồi gọi thao tác sửa đổi (`lines.push(...)` hoặc `cart.add(...)`) trước khi sử dụng lại tham chiếu đó. | Hoàn tất các phép khẳng định đọc trước khi sửa đổi, hoặc rút trích giá trị `Copy` ra biến cục bộ rồi mới gọi hàm `&mut`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Khi Viết Bộ Kiểm thử & Test Double

Hãy quan sát hai lượt chẩn đoán thực tế thu được trực tiếp từ `rustc --edition 2024` trên các tình huống lỗi khi thiết kế kiểm thử tích hợp và Test Double: lượt đầu phơi bày ranh giới quyền riêng tư và ràng buộc `Sync` (`E0603`, `E0277`), còn lượt thứ hai bắt trọn lỗi khả biến nội tại và sở hữu trong thân bài kiểm thử (`E0596`, `E0382`, `E0502`):

```rust,ignore
// ❌ LƯỢT 1 — Lỗi ranh giới crate & ràng buộc đa luồng của Test Double:
use std::cell::RefCell;
use std::sync::Arc;

mod domain {
    pub struct Cart { pub count: usize }
    fn secret_discount(total: u64) -> u64 { total / 10 }
    pub fn make_cart() -> Cart { let _ = secret_discount(10); Cart { count: 0 } }
}

trait PaymentGateway: Send + Sync {
    fn debit(&self, amount: u64);
}

struct SpyGateway {
    calls: RefCell<Vec<u64>>,
}
impl PaymentGateway for SpyGateway {
    fn debit(&self, amount: u64) {
        self.calls.borrow_mut().push(amount);
    }
}

pub fn run_diag() {
    let _ = domain::secret_discount(100);          // E0603: hàm riêng tư
    let spy: Arc<dyn PaymentGateway> = Arc::new(SpyGateway {
        calls: RefCell::new(Vec::new()),
    });                                             // E0277: RefCell không Sync
    spy.debit(100);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0603]: function `secret_discount` is private
  --> src/lib.rs:24:21
   |
24 |     let _ = domain::secret_discount(100);
   |                     ^^^^^^^^^^^^^^^ private function
   |
note: the function `secret_discount` is defined here
  --> src/lib.rs:6:5
   |
 6 |     fn secret_discount(total: u64) -> u64 { total / 10 }
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0277]: `RefCell<Vec<u64>>` cannot be shared between threads safely
  --> src/lib.rs:17:25
   |
17 | impl PaymentGateway for SpyGateway {
   |                         ^^^^^^^^^^ `RefCell<Vec<u64>>` cannot be shared between threads safely
   |
   = help: within `SpyGateway`, the trait `Sync` is not implemented for `RefCell<Vec<u64>>`
   = note: if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` instead
note: required because it appears within the type `SpyGateway`
  --> src/lib.rs:15:5
   |
14 | struct SpyGateway {
15 |     calls: RefCell<Vec<u64>>,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^ required by this field
note: required by a bound in `PaymentGateway`
  --> src/lib.rs:10:30
   |
10 | trait PaymentGateway: Send + Sync {
   |                              ^^^^ required by this bound in `PaymentGateway`
```

Và đây là lượt thứ hai minh họa ba lỗi sở hữu / khả biến thường gặp bên trong thân bài kiểm thử:

```rust,ignore
// ❌ LƯỢT 2 — Quên RefCell trong Spy, Move biên lai trước assert, và Aliasing khi sửa:
struct PlainSpy {
    calls: Vec<u64>,
}
impl PlainSpy {
    fn debit(&self, amount: u64) {
        self.calls.push(amount);       // E0596: `&self` không sửa được Vec
    }
}

#[derive(Debug)]
struct Receipt { id: String }
fn archive(r: Receipt) -> usize { r.id.len() }

pub fn test_ownership() {
    let r = Receipt { id: "ORD-1".to_string() };
    let _ = archive(r);
    println!("Đã lưu: {:?}", r);      // E0382: dùng `r` sau khi đã Move

    let mut lines = vec![10_000u64, 20_000];
    let first = &lines[0];
    lines.push(30_000);                // E0502: vừa mượn bất biến vừa sửa
    assert_eq!(*first, 10_000);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0596]: cannot borrow `self.calls` as mutable, as it is behind a `&` reference
 --> src/lib.rs:6:9
  |
6 |         self.calls.push(amount);
  |         ^^^^^^^^^^ `self` is a `&` reference, so it cannot be borrowed as mutable
  |
help: consider changing this to be a mutable reference
  |
5 |     fn debit(&mut self, amount: u64) {
  |               +++

error[E0382]: borrow of moved value: `r`
  --> src/lib.rs:17:30
   |
15 |     let r = Receipt { id: "ORD-1".to_string() };
   |         - move occurs because `r` has type `Receipt`, which does not implement the `Copy` trait
16 |     let _ = archive(r);
   |                     - value moved here
17 |     println!("Đã lưu: {:?}", r);
   |                              ^ value borrowed here after move

error[E0502]: cannot borrow `lines` as mutable because it is also borrowed as immutable
  --> src/lib.rs:21:5
   |
20 |     let first = &lines[0];
   |                  ----- immutable borrow occurs here
21 |     lines.push(30_000);
   |     ^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
22 |     assert_eq!(*first, 10_000);
   |     -------------------------- immutable borrow later used here
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Kim tự tháp Kiểm thử & Kinh tế học Phản hồi**: Đẩy `70–80%` kiểm thử xuống tầng Unit/Property nhanh và tất định tuyệt đối; giữ `15–20%` cho Integration test qua ranh giới công khai; chỉ dành `1–5%` cho E2E nhằm tránh thảm họa Nón kem Kiểm thử ($(1 - p)^N$) và khoanh vùng lỗi tức thì.
2. **Kiến trúc Biên dịch 4 Tầng của `rustc`**: `#[cfg(test)]` trong `src/` nhìn thấy mã nội bộ nhưng bị cắt sạch khỏi bản phát hành; `tests/*.rs` là crate độc lập chỉ thấy API `pub`; `rustdoc --test` biến ví dụ trong `///` thành bài kiểm thử thật; các bài E2E chậm dùng `#[ignore]` để tách khỏi chu trình phản hồi nhanh.
3. **TDD (*Red–Green–Refactor*) & BDD (*Given–When–Then*)**: TDD là kỷ luật thiết kế API từ góc nhìn người gọi và khóa an toàn lỗi mạnh trước khi cài đặt; BDD diễn đạt từng kịch bản bằng ngôn ngữ nghiệp vụ rõ ràng mà không nhất thiết phụ thuộc macro ngoài.
4. **Năm Loại Test Double qua `trait` & Khả biến Nội tại**: Dùng `Dummy`, `Stub`, `Spy` (`RefCell`/`Mutex`), `Mock` (kiểm `Drop` kèm `!std::thread::panicking()`) và `Fake` (`InMemoryInventory`, `SequenceIdGen`) qua `&dyn Trait` để cô lập mọi I/O, đồng hồ và nguồn ngẫu nhiên.
5. **Property-Based Testing, Shrinking & Mutation Score**: Độ phủ dòng cao vẫn bỏ sót lỗi nếu thiếu khẳng định mạnh; kiểm thử các định luật bất biến trên hàng nghìn đầu vào từ `Generator` hạt giống cố định và thu nhỏ phản ví dụ về biên nhỏ nhất bằng `shrink_u64` (kết hợp fuzzing cho đầu vào thô).

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Chu trình TDD cho `Cart::remove`)**:
   Áp dụng đúng vòng lặp **Red → Green → Refactor** lên `Cart` của crate `ch55`, bổ sung phương thức `pub fn remove(&mut self, name: &str) -> Result<(), CartError>`:
   - Xóa một dòng mặt hàng theo tên đã cắt khoảng trắng (`name.trim()`); trả về `Ok(())` nếu tìm thấy và xóa thành công.
   - Nếu không tồn tại trong giỏ (hoặc tên rỗng), không làm thay đổi giỏ hàng và trả về `Err(CartError::NotFound)`.
   - Viết bộ `#[test]` kiểm chứng cả trường hợp xóa dòng hiện hữu (giảm `line_count`, `total_quantity`, `total`), trường hợp giỏ hàng giữ nguyên khi xóa tên không tồn tại, và hàm `main()` minh họa.

2. **Bài tập 2 (Trung bình — Tiêm phụ thuộc `Clock` chống *Flaky Test* cho Báo giá Hết hạn)**:
   Không dùng `thread::sleep`, thiết kế một giao ước `pub trait Clock { fn now(&self) -> u64; }` cùng hai triển khai `pub struct SystemClock;` và `pub struct FakeClock(pub std::cell::Cell<u64>);` (kèm phương thức `advance(&self, secs: u64)`).
   - Viết hàm `pub fn order_code(clock: &dyn Clock) -> String` sinh mã định danh dạng `"ORD-<timestamp>"`.
   - Xây dựng `pub struct ExpiringQuote { pub cart: Cart, pub created_at: u64, pub ttl_secs: u64 }` sử dụng `Cart` của `ch55`, cài đặt `ExpiringQuote::issue(cart, ttl_secs, clock)` và `is_valid(&self, clock: &dyn Clock) -> bool` (hợp lệ khi `clock.now() <= self.created_at + self.ttl_secs`).
   - Viết `#[test]` kiểm chứng `order_code` và hành vi hợp lệ tại biên đúng bằng `ttl_secs`, hết hạn ở `ttl_secs + 1`, với `0 ms` chờ đợi.

3. **Bài tập 3 (Nâng cao — Kiểm toán Tính chất Bảo toàn Tồn kho & Thu nhỏ Phản ví dụ trên `OrderService`)**:
   Sử dụng trực tiếp `Cart`, `OrderService`, `InMemoryInventory`, `InMemoryOrderRepo`, `SequenceIdGen`, `PaymentGateway`, `Generator`, `check_u64_property` và `shrink_u64` của crate `ch55`:
   - Tạo `SeededChaosGateway` dùng `Mutex<Generator>` trả lỗi thanh toán với xác suất có kiểm soát (ví dụ `1/3` lượt) để hoàn toàn `Send + Sync`.
   - Viết hàm `audit_inventory_conservation(seed: u64, rounds: usize) -> bool` chạy `rounds` vòng đặt hàng ngẫu nhiên (kết hợp `1` hoặc `2` mặt hàng, mức giảm giá vượt `100`, tình huống hết hàng lẫn lỗi thanh toán) và kiểm chứng bất biến `available(item) + sold(item) == initial(item)` ở **từng vòng**.
   - Dùng `check_u64_property` với một phép tính giảm giá sai lệch có chủ đích (ví dụ báo lỗi khi `percent > 80`) để chứng minh `shrink_u64` thu gọn phản ví dụ ngẫu nhiên về đúng ngưỡng tối thiểu `81`, và kiểm chứng toàn bộ bằng `#[test]` + `fn main()`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Ở pha **Red**, viết test khẳng định `cart.remove("Missing") == Err(CartError::NotFound)` và sau khi xóa `"A"` thì `cart.total()` giảm đúng giá trị của `"A"`. Ở pha **Green**, dùng `name.trim()` rồi tìm vị trí dòng bằng `self.items.iter().position(|line| line.name == trimmed)`; nếu `Some(idx)` thì gọi `self.items.remove(idx); Ok(())`, ngược lại trả về `Err(CartError::NotFound)`. Lưu ý không gắn thêm trường mới hay phá vỡ bất biến hiện có của `Cart`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
impl Cart {
    pub fn remove(&mut self, name: &str) -> Result<(), CartError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(CartError::NotFound);
        }
        match self.items.iter().position(|line| line.name == trimmed) {
            Some(idx) => {
                self.items.remove(idx);
                Ok(())
            }
            None => Err(CartError::NotFound),
        }
    }
}

#[cfg(test)]
mod exercise_1 {
    use super::*;

    #[test]
    fn removing_existing_line_updates_counts_and_total() {
        let mut cart = Cart::new();
        cart.add("Sách", 100_000, 2).unwrap();
        cart.add("Bút", 15_000, 3).unwrap();

        assert_eq!(cart.remove("  Sách  "), Ok(()));
        assert_eq!(cart.line_count(), 1);
        assert_eq!(cart.total_quantity(), 3);
        assert_eq!(cart.total(), 45_000);
    }

    #[test]
    fn removing_missing_or_blank_name_preserves_cart() {
        let mut cart = Cart::new();
        cart.add("Bút", 15_000, 1).unwrap();

        assert_eq!(cart.remove("Không có"), Err(CartError::NotFound));
        assert_eq!(cart.remove("   "), Err(CartError::NotFound));
        assert_eq!(cart.line_count(), 1);
        assert_eq!(cart.total(), 15_000);
    }
}

fn main() {
    let mut cart = Cart::new();
    cart.add("Bàn phím", 500_000, 1).unwrap();
    cart.add("Chuột", 200_000, 2).unwrap();
    cart.remove("Bàn phím").unwrap();
    assert_eq!(cart.total(), 400_000);
    assert_eq!(cart.remove("Bàn phím"), Err(CartError::NotFound));
    println!("Bài tập 1 hoàn tất: xóa mặt hàng theo TDD bảo toàn tổng tiền = {}", cart.total());
}
```

Lời giải cho thấy vòng **Red–Green–Refactor** giữ cho `Cart` bảo toàn nhất quán: ngay cả khi người dùng truyền tên có khoảng trắng thừa hay chuỗi rỗng, hành vi vẫn khớp với quy tắc `trim()` của `Cart::add`.
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Cài đặt `SystemClock::now()` đọc `SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())`. Với `FakeClock`, bọc `Cell<u64>` để phương thức `advance(&self, secs: u64)` thay đổi giá trị thông qua `&self` (`self.0.set(self.0.get().saturating_add(secs))`) mà vẫn phù hợp với chữ ký `now(&self) -> u64`. Trong `ExpiringQuote::is_valid`, dùng `self.created_at.saturating_add(self.ttl_secs)` để tránh tràn số khi test biên lớn.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::cell::Cell;
use std::time::{SystemTime, UNIX_EPOCH};

pub trait Clock {
    fn now(&self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}

pub struct FakeClock(pub Cell<u64>);

impl FakeClock {
    pub fn new(initial: u64) -> Self {
        Self(Cell::new(initial))
    }

    pub fn advance(&self, secs: u64) {
        self.0.set(self.0.get().saturating_add(secs));
    }
}

impl Clock for FakeClock {
    fn now(&self) -> u64 {
        self.0.get()
    }
}

pub fn order_code(clock: &dyn Clock) -> String {
    format!("ORD-{}", clock.now())
}

pub struct ExpiringQuote {
    pub cart: Cart,
    pub created_at: u64,
    pub ttl_secs: u64,
}

impl ExpiringQuote {
    pub fn issue(cart: Cart, ttl_secs: u64, clock: &dyn Clock) -> Self {
        Self {
            cart,
            created_at: clock.now(),
            ttl_secs,
        }
    }

    pub fn is_valid(&self, clock: &dyn Clock) -> bool {
        clock.now() <= self.created_at.saturating_add(self.ttl_secs)
    }

    pub fn payable_amount(&self, discount: u32, clock: &dyn Clock) -> Option<u64> {
        if self.is_valid(clock) {
            Some(self.cart.after_discount(discount))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod exercise_2 {
    use super::*;

    #[test]
    fn order_code_and_quote_expiration_are_fully_deterministic() {
        let clock = FakeClock::new(1_700_000_000);
        assert_eq!(order_code(&clock), "ORD-1700000000");

        let mut cart = Cart::new();
        cart.add("Màn hình", 4_000_000, 1).unwrap();
        let quote = ExpiringQuote::issue(cart, 600, &clock);

        // Tại biên 600 giây -> vẫn hợp lệ
        clock.advance(600);
        assert!(quote.is_valid(&clock));
        assert_eq!(quote.payable_amount(10, &clock), Some(3_600_000));

        // Quá 1 giây -> hết hạn tức thì
        clock.advance(1);
        assert!(!quote.is_valid(&clock));
        assert_eq!(quote.payable_amount(10, &clock), None);
        assert_eq!(order_code(&clock), "ORD-1700000601");
    }
}

fn main() {
    let clock = FakeClock::new(1_700_000_000);
    let mut cart = Cart::new();
    cart.add("Tai nghe", 1_000_000, 1).unwrap();
    let quote = ExpiringQuote::issue(cart, 1_800, &clock);
    assert_eq!(order_code(&clock), "ORD-1700000000");
    clock.advance(1_800);
    assert_eq!(quote.payable_amount(20, &clock), Some(800_000));
    clock.advance(1);
    assert_eq!(quote.payable_amount(20, &clock), None);
    println!("Bài tập 2 hoàn tất: kiểm thử đồng hồ & hết hạn báo giá với 0 ms sleep!");
}
```

Mẫu tiêm phụ thuộc `Clock` này giúp tách biệt hoàn toàn mọi logic thời gian khỏi bộ định thời của hệ điều hành, bảo đảm bộ test chạy nhất quán trên mọi máy tính và hoàn toàn không bao giờ rơi vào trạng thái *flaky*.
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `Mutex<Generator>` bên trong `SeededChaosGateway` để cho phép truy cập từ `&self` an toàn luồng (`Send + Sync`). Ở mỗi vòng lặp trong `audit_inventory_conservation`, giữ số lượng `qa`, `qb` trước khi đặt; nếu `service.place_order(&cart, discount)` trả về `Ok(receipt)`, cộng thêm `qa` (và `qb` nếu giỏ có mặt hàng B) vào `sold_a` / `sold_b` đồng thời kiểm tra `receipt.charged_amount <= receipt.subtotal`. Sau đó đối chiếu `u64::from(inv.available("A")) + sold_a == initial_a` và tương tự cho `"B"`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::sync::Mutex;

pub struct SeededChaosGateway {
    rng: Mutex<Generator>,
}

impl SeededChaosGateway {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Mutex::new(Generator::new(seed)),
        }
    }
}

impl PaymentGateway for SeededChaosGateway {
    fn debit(&self, amount: u64) -> Result<String, String> {
        let roll = self.rng.lock().unwrap().below(3);
        if roll == 0 {
            Err("Từ chối ngẫu nhiên có hạt giống".to_string())
        } else {
            Ok(format!("CHAOS-{amount}"))
        }
    }
}

pub fn audit_inventory_conservation(seed: u64, rounds: usize) -> bool {
    let initial_a = 150u32;
    let initial_b = 120u32;
    let inv = InMemoryInventory::with_items(&[("A", initial_a), ("B", initial_b)]);
    let repo = InMemoryOrderRepo::new();
    let ids = SequenceIdGen::new("AUDIT", 1);
    let gw = SeededChaosGateway::new(seed ^ 0xA5A5);
    let service = OrderService::new(&inv, &gw, &repo, &ids);

    let mut rng = Generator::new(seed);
    let mut sold_a = 0u64;
    let mut sold_b = 0u64;
    let mut success_count = 0usize;

    for _ in 0..rounds {
        let mut cart = Cart::new();
        let qa = rng.below(5) + 1;
        let has_b = rng.below(2) == 0;
        let qb = rng.below(4) + 1;
        cart.add("A", 10_000, qa).unwrap();
        if has_b {
            cart.add("B", 25_000, qb).unwrap();
        }
        let discount = rng.below(120);
        if let Ok(receipt) = service.place_order(&cart, discount) {
            if receipt.charged_amount == 0 || receipt.charged_amount > receipt.subtotal {
                return false;
            }
            sold_a += u64::from(qa);
            if has_b {
                sold_b += u64::from(qb);
            }
            success_count += 1;
        }
        if u64::from(inv.available("A")) + sold_a != u64::from(initial_a) {
            return false;
        }
        if u64::from(inv.available("B")) + sold_b != u64::from(initial_b) {
            return false;
        }
    }
    repo.count() == success_count
}

#[cfg(test)]
mod exercise_3 {
    use super::*;

    #[test]
    fn property_audit_conserves_inventory_and_shrinks_faulty_threshold() {
        assert!(audit_inventory_conservation(2026, 250));

        let mut rng = Generator::new(909);
        let failure = check_u64_property(
            200,
            |_| rng.range_u64(150, 10_000),
            |pct| pct <= 80,
        )
        .unwrap_err();
        assert_eq!(failure.shrunk, 81);
    }
}

fn main() {
    assert!(audit_inventory_conservation(2026, 200));
    let mut rng = Generator::new(77);
    let err = check_u64_property(
        100,
        |_| rng.range_u64(500, 50_000),
        |pct| pct <= 80,
    )
    .unwrap_err();
    assert_eq!(err.shrunk, 81);
    println!(
        "Bài tập 3 hoàn tất: kiểm toán 200 giao dịch bảo toàn kho 100%, thu nhỏ {} -> {}!",
        err.original, err.shrunk
    );
}
```

Lời giải hợp nhất cả ba tầng kiểm chứng của chương: dùng `SeededChaosGateway` tiêm lỗi tất định vào `OrderService`, xác thực bất biến bảo toàn tồn kho qua hàng trăm tổ hợp ngẫu nhiên, và dùng `check_u64_property` + `shrink_u64` để thu gọn phản ví dụ về đúng ranh giới lỗi tối thiểu.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Martin Fowler — *The Practical Test Pyramid* (<https://martinfowler.com/articles/practical-test-pyramid.html>).
2. Koen Claessen & John Hughes — *QuickCheck: A Lightweight Tool for Random Testing of Haskell Programs* (ACM ICFP, 2000 — Property-based testing).
3. *The Rust Programming Language: Writing Automated Tests* & *The Rustdoc Book (Documentation Tests)*.
