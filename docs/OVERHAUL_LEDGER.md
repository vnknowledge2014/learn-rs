# Sổ kiểm toán & Lộ trình nâng cấp SOTA — `learn-rs`

Tài liệu này theo dõi đợt kiểm toán toàn diện 124 chương, 31 chủ đề, 129 crate và lớp hiển thị Web Lab, cùng tiến độ nâng cấp từng chủ đề theo chuẩn **6 Điểm SOTA** (State of the Art).

---

## 1. Đường cơ sở kiểm toán toàn repo (Baseline)

| Hạng mục | Chỉ số đo trước Đợt 0 | Ghi chú kiểm toán |
|---|---:|---|
| Tổng số chương / chủ đề | 124 / 31 | Mục lục `SUMMARY.md` |
| Tổng số crate workspace | 129 | Bao gồm `113/129` crate có unit tests |
| Tổng unit tests (`cargo test --workspace --locked`) | 2.642 | 0 failed; `13` crate có 0 tests, `27` crate ít tests |
| Từ điển thuật ngữ / Lỗi `rustc` | 732 / 63 | `157` mục thuật ngữ trống ghi chú, `18` thuật ngữ EN trùng |
| Phân bố xếp hạng 124 chương | **A: 18 · B: 24 · C: 76 · D: 6** | Đa số `ch01`–`ch85` xếp C/D do thiếu chiều sâu, code dump hoặc 0 tests |
| Lỗi KaTeX trên Web JSON | **19** `katex-error` + **101** ký tự dollar thô | `ch03, ch33, ch86, ch88, ch91–98, ch102, ch104` |
| Span KaTeX nghi lỗi trong Markdown | **126** spans trên 12 file | `chuong_15, 21, 22, 24, 63, 86, 87, 90, 91, 100, 101, 104` |
| Lỗi tóm tắt ASD-STE100 | **249** cắt cụt (`…`), **5** rò rỉ LaTeX (`vi`), **2** từ cấm `'paradigm'` (`en`) | Lọc nhầm prompt bài tập ở các chương ít mục |
| Trực quan & điều hướng Web | Mặc định `step` (1 phần/màn); thiếu thanh nhảy nhanh; chưa rõ số dòng crate | Gây cảm giác bài học ngắn, sơ sài khi mới mở |
| Độ phủ Lộ trình (Tracks A–H) | 91 / 124 chương | `33/124` chương chưa gắn Track; `7` crate net/thread chưa gate; `30` crate có `allow(dead_code)` |

---

## 2. Chuẩn SOTA Open-Textbook v2 cho mỗi chương (Grade A Target)

Lấy cảm hứng từ các sách mã nguồn mở hàng đầu (*The Rust Programming Language*, *Brown University Experimental Rust Book*, *Google Comprehensive Rust*, *Effective Rust*, *The Rust Performance Book*, *Crafting Interpreters*), mỗi chương khi nâng cấp đạt hạng **A (SOTA v2)** phải thỏa mãn đồng thời cả **8 tiêu chí**:

1. **Độ sâu sư phạm từ bản chất (`>= 4.000` từ văn xuôi thuần dạy học)**:
   - Mở bài bằng **sự cố / bài toán kỹ thuật thực tế** và cơ chế phần cứng / hệ điều hành / trình biên dịch bên dưới (trước khi rút gọn thành ví dụ minh họa), kèm liên kết chéo sang các chương liên quan.
   - Có **Bảng đối chiếu liên ngôn ngữ** (`C/C++` vs `Python/JS` vs `Rust 2024`) trả lời rõ lý do đánh đổi thiết kế.
2. **Sơ đồ dấu vết thực thi & bộ nhớ (Aquascope / Brown style)**:
   - Hộp văn bản/ASCII chỉ rõ từng bước CPU/PC, địa chỉ RAM, Stack frame, `ptr | len | cap` trên Heap hoặc chuyển trạng thái biến.
3. **Điểm dừng tự kiểm tra nhúng giữa bài (Brown-style Checkpoints)**:
   - Ít nhất `3` khung `<details><summary><b>Kiểm tra tư duy #N — Mở xem phân tích</b></summary>` đặt ngay sau phần cơ chế để học viên tự dự đoán hành vi/lỗi trước khi mở phân tích (tránh từ `"Lời giải"`/`"Đáp án"` trong tiêu đề để không bị tách nhầm sang trình kiểm tra bài tập; đoạn mã cố tình sai dùng `rust,ignore`).
4. **Hộp Đối mẫu vs Chuẩn mực Rust 2024 (Effective Rust style)**:
   - Cặp `❌` (Anti-Pattern) vs `✅` (Idiomatic Rust 2024) phân tích đánh đổi đúng/sai và hiệu năng.
5. **Thí nghiệm chạy được từng bước (Progressive Labs)**:
   - `4`–`5` đoạn mã nhỏ độc lập biên dịch được và theo trình tự tăng dần độ phức tạp; không nhồi 1 khối code dump cuối chương mà thiếu phân tích từng phần.
6. **Phòng thí nghiệm lỗi `rustc` (`E0xxx`)**:
   - Bảng `4`–`5` mã lỗi `rustc` tiêu biểu + chẩn đoán đa dòng kiểu đầu ra trình biên dịch thật (`error[E0xxx]`, vị trí dòng, `= help:`).
7. **Sạch tuyệt đối KaTeX & ASD-STE100**:
   - `0` span bị `scripts/check-katex.py` cảnh báo, `0` lỗi render `katex-error` hay rò rỉ ký tự dollar thô trên Web JSON.
   - Tóm tắt ASD-STE100 hoàn chỉnh theo câu, không cắt cụt `…`, không rò rỉ LaTeX, không dùng từ cấm tiếng Anh (`paradigm`).
8. **Crate thực hành chuẩn Rust 2024 thuần `std` (`>= 20` unit tests) + 3 Bài tập `<details>`**:
   - `#![forbid(unsafe_code)]` (trừ chủ đề FFI/unsafe chuyên biệt), không `#[allow(dead_code)]`, tương thích `wasm32-wasip1` với dữ liệu mô phỏng tất định (hoặc gate rõ phần mạng/OS).
   - `3` bài tập phân tầng (cơ bản -> mở rộng -> debug/thiết kế) kèm lời giải `<details><summary><b>Bài tập N — Lời giải</b></summary>` biên dịch sạch qua `scripts/check-book-code.py`.

---

## 3. Ma trận theo dõi Đợt 0 & 31 Chủ đề (T01–T31)

| Hạng mục | Phạm vi | Điểm baseline & lỗi chính | Trạng thái |
|---|---|---|---|
| **Đợt 0** | Nền tảng Web Lab + KaTeX Markdown + STE100 + `llms.txt` | Web default `step`; 19 Web `katex-error`; 101 rò rỉ dollar; 126 MD KaTeX spans; 249 STE100 `…`; thiếu `llms.txt` | `[x]` Hoàn thành |
| **T01** | `ch01`–`ch05` | `[CDCCC]` prose ~2.251w; `0_TESTS:4`, `THIN_TECH:2` | `[x]` Hoàn thành SOTA v2 (`ch01`–`ch05` hạng A) |
| **T02** | `ch06`–`ch12` | `[CCCCCCC]` prose ~2.179w; `0_TESTS:4`, `THIN_TECH:2` | `[x]` Hoàn thành SOTA v2 (`ch06`–`ch12` hạng A) |
| **T03** | `ch13`–`ch20` | `[BCCCCCCC]` prose ~2.918w; `0_TESTS:2` (`ch15, ch16`), `LOW_TESTS:2`, `DUMP_371L:1` | `[x]` Hoàn thành SOTA v2 (`ch13`–`ch20` hạng A) |
| **T04** | `ch21`–`ch24` | `[DCCD]` prose ~2.084w; `THIN_TECH:4`, `LOW_TESTS:3`, `MD_KATEX:3` | `[x]` Hoàn thành SOTA v2 (`ch21`–`ch24` hạng A) |
| **T05** | `ch25`–`ch30` | `[BBBCCB]` prose ~2.341w; `THIN_TECH:4`, `LOW_TESTS:4` | `[x]` Hoàn thành SOTA v2 (`ch25`–`ch30` hạng A) |
| **T06** | `ch31`–`ch36` | `[CCCCCD]` thiếu chiều sâu & bài kiểm thử | `[x]` Hoàn thành SOTA v2 (`ch31`–`ch36` hạng A) |
| **T07** | `ch37`–`ch42` | `[CCCCCB]` `0_TESTS:3` (`ch37, ch38, ch39`) | `[x]` Hoàn thành SOTA v2 (`ch37`–`ch42` hạng A) |
| **T08** | `ch43`–`ch47` | `[CCCCD]` + STE100 EN `'paradigm'` (`ch43`) | `[x]` Hoàn thành SOTA v2 (`ch43`–`ch47` hạng A) |
| **T09** | `ch48`–`ch54` | `[CCCCCCC]` + crate net/thread chưa gate (`ch49, 50, 52, 54`) | `[x]` Hoàn thành SOTA v2 (`ch48`–`ch54` hạng A) |
| **T10–T19** | `ch55`–`ch67` | Đa số `C`/`D`: `THIN_PROSE`, code dump, thiếu walkthrough & kiểm thử | `[x]` Hoàn thành SOTA v2 (`ch55`–`ch67` hạng A) |
| **T20–T25** | `ch68`–`ch85` | Đa số `C`/`D`: `THIN_PROSE`, code dump tới `1.676` dòng, thiếu walkthrough từng bước | `[x]` Hoàn thành SOTA v2 (`ch68`–`ch85` hạng A) |
| **T26** | `ch86`–`ch91` | `[BBABBA]` + `MD_KATEX` / `WEB_MATH` | `[x]` Hoàn thành SOTA v2 (`ch86`–`ch91` hạng A) |
| **T27** | `ch92`–`ch97` | `[BAAAAB]` + `WEB_MATH` (`ch92`–`ch97`) | `[x]` Hoàn thành SOTA v2 (`ch92`–`ch97` hạng A) |
| **T28** | `ch98`–`ch105` | `[BAAAAAAA]` + `MD_KATEX` (`ch100, 101, 104`), khối mã dài `1.346–2.230L` | `[x]` Hoàn thành SOTA v2 (`ch98`–`ch105` hạng A) |
| **T29** | `ch106`–`ch112` | `[ABBBBBB]` thiếu walkthrough từng bước trong Markdown | `[x]` Hoàn thành SOTA v2 (`ch106`–`ch112` hạng A) |
| **T30** | `ch113`–`ch120` | `[AAABABBB]` thiếu walkthrough từng bước trong Markdown | `[x]` Hoàn thành SOTA v2 (`ch113`–`ch120` hạng A) |
| **T31** | `ch121`–`ch124` | `[BCCC]` prose ~1.546w; `THIN_PROSE:4`, `NO_WALKTHROUGH:3` | `[x]` Hoàn thành SOTA v2 (`ch121`–`ch124` + Phụ lục A hạng A) |
| **Wave 9** | `GLOSSARY.md` + `Tracks A–H` + Đồng bộ CI & Web | `120 chương`, 79 ô 3-cột trống, 18 EN trùng, 31 chương chưa gắn Track | `[x]` Hoàn thành toàn bộ sách (`124/124` + Phụ lục A hạng A) |

---

## 4. Nhật ký thay đổi đã xác minh

- **Đợt 0 (Web Lab, KaTeX & STE100 Foundation)**:
  - Chuyển mặc định `chapterViewMode` trong `web/src/lib/state/store.svelte.ts` từ `'step'` sang `'full'` (đọc liền mạch) kèm thanh **Nhảy nhanh tới mục** (`#sec-idx`) trên `ChapterStage.svelte` / `ChapterReader.svelte` và hiển thị số dòng crate trên nút mở mã nguồn.
  - Khắc phục triệt để parser toán inline (`$0$`, tách bảng `splitTableRow` bỏ qua `|` trong công thức `$...$`), loại bỏ cắt cụt `…`, rò rỉ LaTeX, cào nhầm prompt bài tập và từ cấm `paradigm` trong `buildSte100Summary`, đồng thời tự động sinh `web/public/llms.txt`.
  - Xử lý toàn bộ **126** span làm vỡ KaTeX trên 12 file Markdown (`chuong_15, 21, 22, 24, 63, 86, 87, 90, 91, 100, 101, 104`) và lỗi công thức cạnh bảng/khoảng trắng ở `chuong_95`, `chuong_98` → `scripts/check-katex.py` đạt **`0` span lỗi**.
- **Chủ đề 01 (`T01` — `ch01`..`ch05`) — Hoàn thành Chuẩn SOTA Open-Textbook v2**:
  - **`ch01`** ([code/ch01/src/main.rs](file:///Users/mike/Downloads/learn-rs/code/ch01/src/main.rs) · `22` unit tests · `0` `allow(dead_code)`): bổ sung `safe_utf8_prefix`, `cache_line_fit_report`; [chuong_01.md](file:///Users/mike/Downloads/learn-rs/chuong_01.md) đạt **4.115** từ văn xuôi thuần (**5.845** tổng từ), `3` điểm Kiểm tra tư duy Brown-style, đối chiếu C/Python/Rust và chẩn đoán `rustc` trực diện.
  - **`ch02`** ([code/ch02/src/main.rs](file:///Users/mike/Downloads/learn-rs/code/ch02/src/main.rs) · `22` unit tests · `0` `allow(dead_code)`): xây dựng bộ phân tích `SemVer` caret (`^`), `MiniManifest::parse`, `verify_lock_compatibility`, `BuildProfile`, định dạng bảng & hệ cơ số; [chuong_02.md](file:///Users/mike/Downloads/learn-rs/chuong_02.md) đạt **4.274** từ văn xuôi thuần (**5.838** tổng từ), `3` Kiểm tra tư duy, `5` thí nghiệm và `3` bài tập `<details>`.
  - **`ch03`** ([code/ch03/src/main.rs](file:///Users/mike/Downloads/learn-rs/code/ch03/src/main.rs) · `24` unit tests · `0` `allow(dead_code)`): xây dựng `OverflowPolicy`, `ariane_safe_f64_to_i16`, `MoneyCents` (`i128`), `FloatClass`, `SensorQuad` và `TryFrom` vs `as`; [chuong_03.md](file:///Users/mike/Downloads/learn-rs/chuong_03.md) đạt **4.203** từ văn xuôi thuần (**5.586** tổng từ), mở đầu bằng sự cố Ariane 5 Flight 501.
  - **`ch04`** ([code/ch04/src/main.rs](file:///Users/mike/Downloads/learn-rs/code/ch04/src/main.rs) · `24` unit tests · `0` `allow(dead_code)`): xây dựng `evaluate_launch`, `pressurize_chamber`, `scan_sensor_matrix` (`'stage_scan`), `validate_telemetry_window` (nhãn khối `'validate`), `collatz_steps` và `countdown_sequence`; [chuong_04.md](file:///Users/mike/Downloads/learn-rs/chuong_04.md) đạt **4.040** từ văn xuôi thuần (**5.751** tổng từ), phân tích Never Type (`!`), MIR CFG và Rust 2024 `let`-chains.
  - **`ch05`** ([code/ch05/src/main.rs](file:///Users/mike/Downloads/learn-rs/code/ch05/src/main.rs) · `24` unit tests · loại bỏ hoàn toàn `allow(dead_code)`): xây dựng `compute_bmi`, `body_status`, `trace_string_growth`, `inspect_string_vs_slice` (chuẩn `size_of::<usize>()` cho cả 64-bit và `wasm32`), `read_positive_f64<R: BufRead, W: Write>` và `run_bmi_session` chạy tất định qua `Cursor`; [chuong_05.md](file:///Users/mike/Downloads/learn-rs/chuong_05.md) đạt **4.104** từ văn xuôi thuần (**5.859** tổng từ).
  - **Workspace Cargo & Web Lab sau Chủ đề 01**: **`2.756 passed, 0 failed`** trên **117/129** crate có bộ kiểm thử (`fmt` & `clippy --all-targets --locked -- -D warnings` sạch 100%).
- **Wave 1 — Chủ đề 02 (`T02`: `ch06`–`ch12`) — Hoàn thành Chuẩn SOTA Open-Textbook v2 (`7/7` chương)**:
  - **`ch06`** (`7.605w`, `26` tests), **`ch07`** (`7.401w`, `24` tests), **`ch08`** (`6.583w`, `22` tests), **`ch09`** (`6.889w`, `24` tests), **`ch10`** (`8.914w`, `24` tests), **`ch11`** (`8.666w`, `26` tests), **`ch12`** (`9.516w`, `24` tests) — mỗi chương đạt đủ `3` Kiểm tra tư duy, bảng đối chiếu, Effective Rust `❌`/`✅`, chẩn đoán `rustc` và `3` bài tập `<details>` biên dịch sạch (`check-book-code`: `56` khối mã, `21` nhóm lời giải, `0` lỗi; `check-katex`: `0` span).
  - **Workspace Cargo sau Wave 1**: **`2.919 passed, 0 failed`** (`fmt`, `clippy --locked -- -D warnings` sạch 100%, Web JSON `0` `katex-error`/STE100 lỗi).
- **Wave 2 — Chủ đề 03–04 (`T03`: `ch13`–`ch20`, `T04`: `ch21`–`ch24`) — Hoàn thành Chuẩn SOTA Open-Textbook v2 (`12/12` chương)**:
  - **`ch13`** (`7.926w`, `24` tests), **`ch14`** (`8.499w`, `22` tests), **`ch15`** (`7.162w`, `24` tests), **`ch16`** (`8.798w`, `22` tests + `ch16_mo_rong`), **`ch17`** (`9.118w`, `24` tests), **`ch18`** (`7.350w`, `24` tests), **`ch19`** (`8.076w`, `24` tests), **`ch20`** (`7.958w`, `25` tests), **`ch21`** (`8.263w`, `24` tests), **`ch22`** (`8.587w`, `23` tests), **`ch23`** (`8.260w`, `24` tests + `ch23_macros`), **`ch24`** (`8.832w`, `21` tests + `ch24_macros`) — tất cả đạt `0` `allow(dead_code)`, `0` `katex-error`/STE100 lỗi (`check-book-code`: `81` khối mã, `30` nhóm lời giải, `0` lỗi; `check-katex`: `0`; `check-docs`: `124` chương, `129` crate, `0` lỗi).
  - **Workspace Cargo sau Wave 2**: **`3.173 passed, 0 failed`** trên `133` bộ kiểm thử (`fmt` & `clippy --locked -- -D warnings` sạch 100%).
- **Wave 3 — Chủ đề 05–06 (`T05`: `ch25`–`ch30`, `T06`: `ch31`–`ch36`) — Hoàn thành Chuẩn SOTA Open-Textbook v2 (`12/12` chương)**:
  - **`ch25`** (`7.747w`, `22` tests), **`ch26`** (`7.438w`, `23` tests), **`ch27`** (`7.223w`, `24` tests), **`ch28`** (`7.935w`, `26` tests), **`ch29`** (`8.519w`, `23` tests), **`ch30`** (`7.907w`, `25` tests), **`ch31`** (`8.219w`, `25` tests), **`ch32`** (`8.325w`, `25` tests), **`ch33`** (`8.180w`, `25` tests), **`ch34`** (`7.641w`, `24` tests), **`ch35`** (`8.853w`, `26` tests), **`ch36`** (`8.362w`, `24` tests) — tất cả đạt `0` `allow(dead_code)`, `0` `katex-error`/STE100 lỗi (`check-book-code`: `63` khối mã, `36` nhóm lời giải, `0` lỗi; `check-katex`: `0`; `check-docs`: `124` chương, `129` crate, `0` lỗi).
  - **Workspace Cargo sau Wave 3**: **`3.405 passed, 0 failed`** trên `133` bộ kiểm thử (`fmt` & `clippy --locked -- -D warnings` sạch 100%).
- **Wave 4 — Chủ đề 07–09 (`T07`: `ch37`–`ch42`, `T08`: `ch43`–`ch47`, `T09`: `ch48`–`ch54`) — Hoàn thành Chuẩn SOTA Open-Textbook v2 (`18/18` chương)**:
  - **`ch37`** (`9.148w`, `23` tests), **`ch38`** (`9.977w`, `25` tests), **`ch39`** (`9.970w`, `26` tests), **`ch40`** (`9.179w`, `26` tests), **`ch41`** (`8.637w`, `26` tests), **`ch42`** (`10.327w`, `26` tests), **`ch43`** (`8.001w`, `25` tests), **`ch44`** (`8.223w`, `25` tests), **`ch45`** (`8.700w`, `25` tests), **`ch46`** (`7.603w`, `41` tests), **`ch47`** (`8.353w`, `24` tests), **`ch48`** (`8.478w`, `24` tests), **`ch49`** (`8.287w`, `27` tests), **`ch50`** (`8.234w`, `26` tests), **`ch51`** (`9.157w`, `24` tests), **`ch52`** (`9.317w`, `27` tests), **`ch53`** (`10.935w`, `26` tests), **`ch54`** (`7.314w`, `25` tests) — tất cả đạt `0` `allow(dead_code)`, `0` `katex-error`/STE100 lỗi (`check-book-code`: `108` khối mã, `54` nhóm lời giải, `0` lỗi; `check-katex`: `0`; `check-docs`: `124` chương, `129` crate, `0` lỗi).
  - **Workspace Cargo sau Wave 4**: **`3.797 passed, 0 failed`** trên `133` bộ kiểm thử (`fmt` & `clippy --locked -- -D warnings` sạch 100%).
- **Wave 5 — Chủ đề 10–19 (`T10–T19`: `ch55`–`ch67`) — Hoàn thành Chuẩn SOTA Open-Textbook v2 (`13/13` chương)**:
  - **`ch55`** (`8.440w`, `30` unit + `4` doc tests), **`ch56`** (`7.987w`, `24` tests), **`ch57`** (`10.119w`, `25` tests), **`ch58`** (`8.153w`, `24` tests), **`ch59`** (`9.621w`, `25` tests), **`ch60`** (`9.728w`, `27` tests), **`ch61`** (`7.656w`, `24` tests kèm `ch61_axum`), **`ch62`** (`7.870w`, `25` tests), **`ch63`** (`8.688w`, `25` tests), **`ch64`** (`10.249w`, `29` tests), **`ch65`** (`9.509w`, `26` tests), **`ch66`** (`9.070w`, `30` tests), **`ch67`** (`9.010w`, `28` tests) — tất cả đạt `0` `allow(dead_code)`, `0` `katex-error`/STE100 lỗi (`check-book-code`: `72` khối mã, `36` nhóm lời giải, `0` lỗi; `check-katex`: `0`; `check-docs`: `124` chương, `129` crate, `0` lỗi).
  - **Workspace Cargo sau Wave 5**: **`3.974 passed, 0 failed`** trên `133` bộ kiểm thử (`fmt` & `clippy --locked -- -D warnings` sạch 100%).
- **Wave 6 — Chủ đề 20–25 (`T20–T25`: `ch68`–`ch85`) — Hoàn thành Chuẩn SOTA Open-Textbook v2 (`18/18` chương)**:
  - **`ch68`** (`9.960w`, `30` tests), **`ch69`** (`7.907w`, `27` tests), **`ch70`** (`9.164w`, `28` tests), **`ch71`** (`8.986w`, `27` tests), **`ch72`** (`8.634w`, `32` tests), **`ch73`** (`9.485w`, `31` tests), **`ch74`** (`8.923w`, `30` tests), **`ch75`** (`8.640w`, `36` tests), **`ch76`** (`9.169w`, `33` tests), **`ch77`** (`10.141w`, `46` tests), **`ch78`** (`9.423w`, `29` tests), **`ch79`** (`9.774w`, `32` tests), **`ch80`** (`9.673w`, `32` tests), **`ch81`** (`9.583w`, `31` tests), **`ch82`** (`8.110w`, `37` tests), **`ch83`** (`10.648w`, `39` tests), **`ch84`** (`9.788w`, `33` tests), **`ch85`** (`9.028w`, `53` tests) — tất cả đạt `0` `allow(dead_code)`, `0` `katex-error`/STE100 lỗi (`check-book-code`: `95` khối mã, `54` nhóm lời giải, `0` lỗi; `check-katex`: `0`; `check-docs`: `124` chương, `129` crate, `0` lỗi).
  - **Workspace Cargo sau Wave 6**: **`3.975 passed, 0 failed`** trên `133` bộ kiểm thử (`fmt` & `clippy --locked -- -D warnings` sạch 100%).
- **Wave 7 — Chủ đề 31 (`T31`: `ch121`–`ch124`) & Phụ lục A (`PHU_LUC_A_FANTASY_LAND.md`) — Hoàn thành Chuẩn SOTA Open-Textbook v2 (`5/5` tài liệu)**:
  - **`ch121`** (`6.367w`, `22` tests), **`ch122`** (`7.578w`, `21` tests), **`ch123`** (`8.072w`, `20` tests), **`ch124`** (`7.910w`, `20` tests), **`PHU_LUC_A_FANTASY_LAND.md`** (`9.074w`, `21` tests trong `phu_luc_a`) — tất cả đạt `0` `allow(dead_code)`, `0` `katex-error`/STE100 lỗi (`check-book-code`: `22` khối mã, `12` nhóm lời giải, `0` lỗi; `check-katex`: `0`; `check-docs`: `124` chương, `129` crate, `0` lỗi).
  - **Workspace Cargo sau Wave 7**: **`3.975 passed, 0 failed`** trên `133` bộ kiểm thử (`fmt` & `clippy --locked -- -D warnings` sạch 100%).
- **Wave 8A — Chủ đề 26–28a (`T26`: `ch86`–`ch91`, `T27`: `ch92`–`ch97`, `T28a`: `ch98`–`ch101`) — Hoàn thành Chuẩn SOTA Open-Textbook v2 (`16/16` chương)**:
  - **`ch86`** (`8.919w`, `36t`), **`ch87`** (`7.898w`, `42t`), **`ch88`** (`10.145w`, `43t`), **`ch89`** (`7.466w`, `39t`), **`ch90`** (`9.388w`, `56t`), **`ch91`** (`8.644w`, `46t`), **`ch92`** (`6.457w`, `40t`), **`ch93`** (`11.023w`, `45t`), **`ch94`** (`11.294w`, `36t`), **`ch95`** (`9.192w`, `40t`), **`ch96`** (`11.370w`, `47t`), **`ch97`** (`9.570w`, `44t`), **`ch98`** (`9.048w`, `40t`), **`ch99`** (`9.206w`, `42t`), **`ch100`** (`9.307w`, `52t`), **`ch101`** (`12.921w`, `50t`) — tất cả đạt `0` `allow(dead_code)`, `0` `katex-error`/STE100 lỗi (`check-book-code`: `201` khối mã, `73` nhóm lời giải, `0` lỗi; `check-katex`: `0`).
  - **Workspace Cargo sau Wave 8A**: **`4.011 passed, 0 failed`** trên `133` bộ kiểm thử (`fmt` & `clippy --locked -- -D warnings` sạch 100%).
- **Wave 8B — Chủ đề 28b–30 (`T28b`: `ch102`–`ch105`, `T29`: `ch106`–`ch112`, `T30`: `ch113`–`ch120`) — Hoàn thành Chuẩn SOTA Open-Textbook v2 (`19/19` chương)**:
  - **`ch102`** (`9.726w`, `44t`), **`ch103`** (`12.973w`, `44t`), **`ch104`** (`8.729w`, `54t`), **`ch105`** (`12.093w`, `54t`), **`ch106`** (`8.830w`, `33t`), **`ch107`** (`8.813w`, `41t`), **`ch108`** (`7.376w`, `41t`), **`ch109`** (`7.779w`, `51t`), **`ch110`** (`9.151w`, `56t`), **`ch111`** (`7.868w`, `46t`), **`ch112`** (`8.416w`, `46t`), **`ch113`** (`7.016w`, `45t`), **`ch114`** (`6.465w`, `44t`), **`ch115`** (`6.520w`, `46t`), **`ch116`** (`7.297w`, `45t`), **`ch117`** (`6.167w`, `50t`), **`ch118`** (`7.895w`, `48t`), **`ch119`** (`7.168w`, `46t`), **`ch120`** (`7.065w`, `50t`) — tất cả đạt `0` `allow(dead_code)`, `0` `katex-error`/STE100 lỗi (`check-book-code`: `120` khối mã, `101` nhóm lời giải, `0` lỗi; `check-katex`: `0`; `check-docs`: `124` chương, `129` crate, `0` lỗi).
  - **Workspace Cargo sau Wave 8B**: **`4.015 passed, 0 failed`** trên `133` bộ kiểm thử (`fmt` & `clippy --locked -- -D warnings` sạch 100%).
- **Wave 9 — Hạ tầng liên chương (`GLOSSARY.md`, `Tracks A–H`, `README.md`, `ROADMAP.md`, `llms.txt`) & Kiểm chứng CI Toàn tập**:
  - **[GLOSSARY.md](file:///Users/mike/Downloads/learn-rs/GLOSSARY.md)**: cập nhật `"120 chương"` → `"124 chương"`, điền đầy đủ toàn bộ `79` ô ghi chú trống ở các bảng 3 cột, chuẩn hóa bảng §24 và khử `18` thuật ngữ EN trùng lặp → **`713` thuật ngữ duy nhất** (`0` trùng, `0` ô 3-cột trống).
  - **Lộ trình Web (`Tracks A–H`)**: gắn đủ `31` chương còn thiếu trong [web/src/lib/curriculum/meta.ts](file:///Users/mike/Downloads/learn-rs/web/src/lib/curriculum/meta.ts) → phủ kín **`125/125`** chương & Phụ lục A (`100%`).
  - **Sửa lỗi mdBook HTML & đồng bộ số liệu**: bọc backtick `` `Bits<W>` `` ở `chuong_67.md`, bỏ `|` trong bảng ở `chuong_122.md` để `scripts/build-book.sh` (`mdbook build`) thoát `0` sạch cảnh báo thẻ HTML; cập nhật `4.015` bài kiểm thử, `129/129` crate, `713` thuật ngữ, `72` mã lỗi `rustc` đồng bộ trên `README.md`, `ROADMAP.md`, `web/scripts/build-content.mjs` và `web/public/llms.txt`.
  - **Toàn bộ giáo trình đạt chuẩn SOTA Open-Textbook v2 (`125/125` tài liệu)**: văn xuôi thuần `4.040–12.973` từ (trung bình `8.501` từ/chương), `20–56` unit tests/chương trên `129/129` crate, `0` `allow(dead_code)`, `0` lỗi KaTeX/STE100/mdBook/check-book-code (`844` khối mã, `432` nhóm lời giải).
- **Wave 10 — Market-Parity Overhaul (Phases 1–3, Dec 2026)**:
  - **Phase 1 (`vyvm`, Production & Hardware Anchoring)**: Gắn banner minh bạch *Clean-Room vs Production / Hardware* ngay dưới H1 cho toàn bộ `22` chương chiến lược; tạo `3` companion crates thực chiến dùng ecosystem thật & phần cứng thật (`ch47_cli_prod` với `clap` v4 + `thiserror` v2 `21` tests, `ch49_tokio_prod` với `tokio` + `tracing` loopback `23` tests, `ch80_simd_bench` thuần `std` chạy đo thật trên `x86_64-avx2-fma-8x32` `22` tests: False Sharing `6.08x`, AVX2 dot product `6.33x`, AoS→SoA `4.31x`, Branchy vs Branchless `1.01x` LLVM `cmov`); đồng bộ số đo thật vào `chuong_47.md`, `chuong_49.md`, `chuong_74.md`, `chuong_80.md`.
  - **Phase 2 (`yysz`, Topic 32 Advanced CS & Systems Core `ch125`–`ch129`)**: Bổ sung `5` chương & `5` pure-`std` crates (`157` unit tests mới): `ch125` (`SpinLock` TTAS, `OneShotSlot` `Drop`, `MiniArc` `Release`/`Acquire` fence, `TaggedTreiberStack` chống ABA không rò rỉ heap, Boehm-2012 UB-free `SeqSnapshot`, inline `[u8; 64]` `SelfRefBuffer` — `29` tests); `ch126` (`AvlTree`, `RbTree` LLRB, `LazySegTree`, `AhoCorasick`, `bellman_ford`, `tarjan_scc`, `astar_grid`, `Dinic` Max-Flow/Min-Cut — `32` tests); `ch127` (zero-copy `Lexer<'src>`, Pratt `Parser<'src>`, `TypeChecker` 2 pha, `Compiler` backpatching, Stack `Vm`, Mark-Sweep cyclic `GcHeap` — `32` tests); `ch128` (`parse_sql`, CBO đẩy lọc/tỉa cột/đổi Build side, Volcano vs Vectorized 64-Row `ColumnBatch` khớp 100%, phục hồi **ARIES 3 pha** kèm `CLR` & kiểm thử crash giữa Undo — `32` tests); `ch129` (`ct_eq`/`ct_cswap`, SHA-256, HMAC, HKDF, ChaCha20-Poly1305 AEAD, X25519 & TLS 1.3 Key Schedule khớp từng byte RFC 8439/5869/7748/8446 — `32` tests). Đăng ký trọn vẹn vào `Cargo.toml`/`Cargo.lock`, `SUMMARY.md`, `GLOSSARY.md` (`728` thuật ngữ), `README.md`, `ROADMAP.md`, Web Lab (`129` chương · `32` chủ đề · `137` crate · `4.238` bài kiểm thử).
  - **Phase 3 (De-Duplication Matrix, `129/129` Primary References & Final Gate Sweep)**: Bổ sung bảng chọn lộ trình Agentic AI 5 cụm (`§3.3` trong `ROADMAP.md` + biển chỉ dẫn ở `chuong_43, 56, 86, 113, 121`); bổ sung mục `## Tài liệu gốc & Đọc thêm` với nguồn sách/RFC/paper chuẩn mực phủ **`129/129` chương**; vượt qua trọn vẹn `10/10` cổng CI và kiểm chứng live browser UI trên Web Lab.
- **Wave 11 — Tích hợp GraphProtocol `GAP v1.4.0` / Milestone M17 (Chủ đề 33, `ch130`–`ch133` & Quality Tooling)**:
  - **Chủ đề 33 (`ch130`–`ch133`, `124` bài kiểm thử mới)**: Chuyển thể clean-room kiến trúc `vnknowledge2014/GraphProtocol` (`GAP v1.4.0` / M17, Apache-2.0) sang Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` crate ngoài, tất định ngoại tuyến): `ch130` (`SchemaCatalog`, `SnapshotRegistry`, `ProgressiveDirectory` `651` token + `ADR-017`, `DataLoaderBatcher`, `confluent_tree_fold`, `System1Router` `output_tokens == 0` — `30` tests); `ch131` (`PolicyEngine` `Forbid > Permit > DefaultDeny` + tenant isolation, `spotlight_untrusted`, `Redactor`, `EgressGuard` IPv4/IPv6 CIDR, `AntiHarvestGuard`, `TofuPairingStore`, `ReceiptLedger` — `30` tests); `ch132` (`CachePadded<64B>`, `WaitStrategy`, `SequenceBarrier`, `SpscRing`/`MpscRing`/`SpmcBroadcastRing`, `NonBlockingAuditSequencer` Diamond 3 làn WAL, `DisruptorSubscriptionHub` Cancel-on-Drop `INV-12`, `MicroBatchCoalescer` — `32` tests); `ch133` (**Capstone V**, `GAPB v1` 10-byte Binary Wire, Auto-Negotiation NDJSON/GAPB, `PipelinedStreamTracker`, `TwoTierFastPathCache`, `TransportModes` `0–3` & `GapGatewayV14` — `32` tests).
  - **Công cụ chất lượng & phân phối GAP**: Bổ sung [scripts/check-ste100.py](file:///Users/mike/Downloads/learn-rs/scripts/check-ste100.py), [scripts/audit-svg.py](file:///Users/mike/Downloads/learn-rs/scripts/audit-svg.py), [skills/learn-rs/SKILL.md](file:///Users/mike/Downloads/learn-rs/skills/learn-rs/SKILL.md) và đóng gói tự động `web/public/learn-rs-skill.zip` + liên kết `web/public/llms.txt` trong [web/scripts/build-content.mjs](file:///Users/mike/Downloads/learn-rs/web/scripts/build-content.mjs).
  - **Đồng bộ toàn workspace**: `133` chương · `33` chủ đề · `141` crate · `742` thuật ngữ (`GLOSSARY.md` §26) · `4.362` bài kiểm thử (`145` suites, `0` failed).
- **Wave 12 — Nâng cấp Chủ đề 33 lên GraphProtocol `GAP v1.5.0` / Milestones M18–M19 (`ch130`, `ch133` & chương mới `ch134`)**:
  - **Cập nhật `ch130` (M18 `ADR-054`, `RTE-047..051`, `RTE-067` — `37` tests, `+7`)**: Bổ sung `RouterProviderFamily` (`GeminiDecisions`, `JevLts`, `LayaServe`, `ReceptronLayaLegacy` + cảnh báo `prod`), `NoulCriteria`, `AnswerCalibratedMeta`, `NoulDecision`, `CalibrationTable` (hủy nhiệt độ theo tiền tố `model_id()`), `decide_calibrated` và `decide_noul` (`output_tokens == 0`), kèm ghi chú lỗi tràn stack Linux `1.8 MiB` `LockFreeLog`.
  - **Cập nhật `ch133` (M19 `CUA-014..015` — `37` tests, `+5`)**: Bổ sung `ExecutionTier` (`StructuredApi` < `WebMcp` < `BrowserAx` < `ComputerAx` < `ScreenshotFallback`), `select_preferred_tier`, `mark_live_ui_op` và nhánh `live-ui-bypass` loại trừ đọc/ghi `ResponseCache` (kể cả mục bị bơm sẵn) mà vẫn giữ quyền phủ quyết Cedar `Forbid`.
  - **Chương mới `ch134` (M19 `spec/19-computer-use.md` `CUA-001..016`, `ADR-055`, `ADR-056` — `36` tests)**: Pure-`std` Rust 2024 `#![forbid(unsafe_code)]`, panic-free ngoài `#[cfg(test)]`: RFC 3174 SHA-1/Base64/RFC 6455 URL Guard, `AxSnapshot` + `<gap:untrusted>` + `diff_ax_snapshots`, W3C WebMCP + `Permissions-Policy: tools=()`, `SecretVault`, `evaluate_action_gate` (`ApprovalProof` + `IdempotencyKey` + Rule-of-Two), `ScreenshotPolicy` (`SHA-256`, ghi chú upstream `BLAKE3`, `cacheable: false`), `CuaIsolationMode` (`prod` fail-closed + denylist vô điều kiện), `FixedArgvInvocation`, `KillSwitch`/RAII cancel-on-drop, `compile_macro` và `check_cua_branches`.
  - **Đồng bộ toàn workspace**: `134` chương · `33` chủ đề · `142` crate · `750` thuật ngữ (`GLOSSARY.md` §26, `0` trùng lặp) · `4.410` bài kiểm thử (`146` suites, `0` failed).
