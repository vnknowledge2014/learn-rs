# Chương 115: Xây Dựng OpenCode Rune Từ Đầu — Hạt Nhân Giao Diện Không Unsafe, Bộ Lập Lịch Kahn 4 Pha, Máy Trạng Thái Attempt & DSL UI Sinh (Building OpenCode Rune from Scratch: Safe Shell Kernel, Kahn Scheduler & Generative UI DSL)

> **Phạm vi clean-room & ranh giới bài học:** Chương này phân tích và tái tạo từ số không kiến trúc lõi của **OpenCode Rune** (`anomalyco/opencode-rune`, commit `7939c5a66431cc79db94c6ac9cd72071d1ff28d9`, xây trên engine `anomalyco/rune` ở rev `cd14bcba7d5c1778177d0c47c832605f2da0db1e`) bằng **100% Rust 2024 thuần `std`** và `#![forbid(unsafe_code)]`. Toàn bộ `code/ch115` chạy hoàn toàn **offline, không GPU, không cửa sổ hệ điều hành, không mạng và không đọc/ghi đĩa thật**. Mọi mô phỏng thời gian đều đi qua đồng hồ ảo tất định `VirtualClock`.

---

## 1. Giới thiệu, phân biệt tên gọi & mục tiêu học tập

Trong hệ sinh thái công cụ lập trình AI, cái tên "Rune" dễ gây nhầm lẫn nếu không kiểm tra kỹ nguồn gốc:

- **OpenCode Rune (`anomalyco/opencode-rune`):** ứng dụng desktop/WebGPU thuần Rust 2024 (65 workspace crates) và bộ máy phiên/hạt nhân nhúng do chính tổ chức `anomalyco` phát triển để thay thế hoàn toàn lớp vỏ Electron/Chromium, chạy trên engine đồ họa `anomalyco/rune` và máy ảo JS thuần Rust `rune-psychoscript`.
- **Không liên quan tới `Rune-kit/rune`:** `Rune-kit/rune` là một bộ kỹ năng JavaScript độc lập dùng chung cho nhiều agent CLI. Chương này chỉ nghiên cứu và chưng cất kiến trúc từ **`anomalyco/opencode-rune`** và **`anomalyco/rune`**.

Nếu **Chương 113** giải bài toán lõi máy chủ hướng sự kiện của OpenCode và **Chương 114** giải bài toán điều phối đa tác tử phía harness của Oh-My-OpenCode, thì **Chương 115** chuyển góc nhìn sang **phía ứng dụng khách (Client Shell & Runtime Layer)**: làm thế nào để một shell desktop chứa gần 30 tính năng độc lập, hàng chục máy trạng thái bất đồng bộ và một ngôn ngữ giao diện sinh cho LLM vẫn giữ được `#![forbid(unsafe_code)]`, không phình to thành "siêu struct God-object", không bị lỗi tách mượn (split-borrow) của Rust và kiểm thử được hoàn toàn không cần màn hình?

Câu trả lời nằm ở sự kết hợp giữa tư duy đại số từ Chương 13–20 (Monoid, Typestate, Catamorphism, *Parse, Don't Validate*) với kiến trúc **Lõi Thuần Hàm / Vỏ Mệnh Lệnh (Functional Core / Imperative Shell)**.

### Mục tiêu học tập

Sau khi hoàn thành chương này, bạn có thể:

1. Dựng kho lưu trữ đa kiểu phản ứng không `unsafe` gồm `Slot<T>` (`AtomicUsize` + `PhantomData<fn(T) -> T>`), `Tracked<T>`, `ReadTracker` theo dõi `presence`, `StateSlots` hỗ trợ `get_two_mut` bằng `split_at_mut`, và bộ nhớ đệm `Memo<T>` gắn khóa `transcript_version: u64`.
2. Cài đặt thuật toán sắp xếp tô-pô Kahn tổng quát `topo_sort_graph` dùng `BTreeSet` (độc lập với thứ tự đăng ký) cùng trình dựng Typestate `KernelBuilder<S, Unbuilt>` → `Kernel<S>` qua 4 pha `Ingest -> Derive -> React -> Persist`, loại bỏ xung đột tách mượn `&mut S` nhờ nhân bản `Arc<Schedule<S>>` trong O(1).
3. Xây dựng máy trạng thái `OverlayStack` (`OverlayState::{Empty, Active}`) ngăn trạng thái rỗng bất hợp lệ, bảo toàn rào cản `dismiss_on_escape: false`, trả tiêu điểm từ trên xuống khi `ClearKind`, và đồng bộ với `OverlayDispatcher` sắp xếp Kahn trên 10 tầng hiển thị, 4 dải phím và 4 dải Escape.
4. Dùng thẻ đơn điệu `Seq`/`Attempt` để loại bỏ phản hồi quá hạn trong máy 4 trạng thái `PromptQueue` (`Idle`, `Editing`, `Mutating`, `EditingWhileMutating`), bảo toàn bản nháp `stash` và khôi phục `Undo` khi mất đồng bộ (`doubt`).
5. Cài đặt máy bền vững `WriteBehind<K, V>` chứng minh **luật `Drop` không hồi sinh** khi xả đĩa thất bại và lùi lũy thừa trần `64x` (`2^min(failures, 6)`).
6. Xây dựng DSL UI sinh `mini-rune-parts` 18 thành phần kèm bộ kiểm tra ngân sách `BudgetProfile` và phép gấp tổng quát `fold_outline<A>` (Catamorphism) xuất đồng thời ra bản xem hộp Unicode/ANSI và HTML ngữ nghĩa.
7. Thiết kế `ContractSpec` (`Compat::{Compatible, TooOld, TooNew}`), `CommandRegistry<S>` theo luật Monoid trên `OrderSlot`, và các trait `&dyn *Host` an toàn đối tượng, rồi vận hành toàn bộ qua trình mô phỏng headless `DriveRunner`.

---

## 2. Hình tượng hóa đời sống: Nhà hát Giao hưởng 4 Hồi & Bảng Đèn Không Đụng Tay

Hãy hình dung việc điều hành một nhà hát giao hưởng trực tiếp có hàng chục tổ kỹ thuật làm việc song song mà **không ai được phép giật dây của nhau**:

1. **Tủ khóa riêng của từng tổ (`Slot<T>` & `StateSlots`):** Thay vì bắt ông đạo diễn (`AppState`) phải đeo 200 chìa khóa trên thắt lưng, mỗi tổ tự xin một số tủ duy nhất (`Slot<T>`) ở lần đầu xuất hiện. Mỗi lần tổ ánh sáng chỉnh đèn (`Tracked<T>`), công tơ gắn trên tủ tự nhảy số phiên bản; ai từng đọc chiếc đèn đó — hoặc từng nhìn thấy ô tủ còn trống (`presence`) — sẽ tự biết mình cần cập nhật. Nếu hai người cần chỉnh hai tủ khác nhau cùng lúc, người giữ tủ xẻ hành lang làm đôi (`split_at_mut`) nên không bao giờ giẫm chân nhau.
2. **Tổng phổ 4 hồi duyệt trước giờ diễn (`KernelBuilder<S, Unbuilt>` + Kahn):** Đêm diễn luôn đi đúng 4 hồi: `Ingest` (nhận tin ngoài sân khấu) → `Derive` (tính lại danh sách chiếu) → `React` (đẩy hiệu ứng ánh sáng) → `Persist` (ghi sổ lưu trữ). Trước khi mở màn, tổng phổ được kiểm tra bằng thuật toán Kahn: nếu có cặp `.after(...)` tạo vòng lặp hoặc đòi diễn một tiết mục ở Hồi 1 *sau* tiết mục ở Hồi 3, hệ thống từ chối ngay ở cổng kiểm duyệt (`build()`), tuyệt đối không để sân khấu sập giữa chừng. Tới giờ diễn, nhạc trưởng chỉ phát bản sao bất biến `Arc<Schedule<S>>` nên toàn bộ sân khấu `&mut AppState` chạy trơn tru không bị khóa chéo.
3. **Chồng rèm sân khấu có khóa chốt (`OverlayStack`):** Rèm nhỏ (Popover) có thể vén nhanh bằng nút Esc, nhưng khi một hộp thoại xác nhận quan trọng (`dismiss_on_escape: false`) được kéo xuống che trước mặt, nút Esc bị chặn ngay tại tấm rèm trên cùng đó cho tới khi người điều hành đóng đích danh nó.
4. **Phiếu hẹn đánh số đơn điệu (`Seq`/`Attempt`) ở hậu trường (`PromptQueue` & `WriteBehind`):** Mọi yêu cầu gửi đi hậu trường đều đóng dấu số thứ tự tăng nghiêm ngặt `Attempt(1)`, `Attempt(2)`, ... Nếu lá thư trả lời của `Attempt(1)` về trễ sau khi `Attempt(3)` đã thay thế nó, nhân viên hậu trường ném thẳng vào sọt rác. Riêng kho ghi sổ `WriteBehind` còn tuân thủ kỷ luật thép: một khi đạo diễn ra lệnh hủy bỏ (`Drop`) một dòng ghi chú, tờ giấy đó bị gạch tên ở cả tập đang chờ lẫn tập đang gửi đi in — dẫu máy in có kẹt giữa chừng và in lại, dòng đã xóa **không bao giờ hồi sinh**.
5. **Bản in hai mặt từ một bản thảo (`mini-rune-parts` & `fold_outline`):** Trợ lý AI chỉ được phép viết kịch bản theo 18 thẻ quy chuẩn (`box`, `kv`, `say`, `tools`...) dưới hạn mức từ ngữ `BudgetProfile`. Một bộ gấp duy nhất (`fold_outline`) đọc cùng cây cú pháp đó để in ra bản xem trước trên terminal lẫn bản HTML phát hành.

```text
  [ Vỏ Mệnh Lệnh Headless: DriveRunner + VirtualClock ]
         │  DriveCommand (Tick, PushOverlay, QueueStep, StorageFlush, RenderUi)
         ▼
  ┌─────────────────────────────────────────────────────────────────────────┐
  │            HẠT NHÂN OPENCODE RUNE (`#![forbid(unsafe_code)]`)           │
  │                                                                         │
  │  1. KernelBuilder<Unbuilt> ──(Kahn topo_sort_graph)──▶ Kernel<S>        │
  │     └─ 4 Pha: Ingest ─▶ Derive ─▶ React ─▶ Persist (Arc<Schedule<S>>)   │
  │  2. StateSlots: Slot<T> (AtomicUsize + PhantomData<fn(T)->T>) + Memo<T> │
  │  3. OverlayStack (Empty | Active) + Kahn OverlayDispatcher              │
  │  4. Seq/Attempt ─▶ PromptQueue (4 states) & WriteBehind (Drop + 64x)    │
  │  5. mini-rune-parts (18 parts, BudgetProfile) ─▶ fold_outline<A>        │
  │  6. ContractSpec (Compat) + CommandRegistry<S> Monoid + &dyn *Host      │
  └─────────────────────────────────────────────────────────────────────────┘
         │  Vec<Effect> / DriveResponse (ui.state, ui.snapshot, HTML/ANSI)
         ▼
  [ Bộ Thực Thi Hiệu Ứng Tất Định (Disk BTreeMap, Focus, Toast Log) ]
```

---

## 3. Bóc tách mã nguồn thật & bản chất Lập trình hàm

Kiểm chứng trực tiếp trên mã nguồn `anomalyco/opencode-rune` (nhánh `dev`, commit `7939c5a66431cc79db94c6ac9cd72071d1ff28d9`) cho thấy cách dự án tổ chức 65 workspace crates thành 4 tầng phụ thuộc một chiều và dùng lập trình hàm để giữ an toàn bộ nhớ tuyệt đối:

| Thành phần trong `anomalyco/opencode-rune` | Đường dẫn & Biểu tượng nguồn thật | Bản chất FP & Rust 2024 trong `code/ch115` |
|---|---|---|
| **Hạt nhân & Khe phản ứng** | `crates/opencode-kernel/src/lib.rs`, `slots.rs` (`Slot<T>`, `StateSlots`, `presence: Tracked<()>`) | Định chỉ số tĩnh `AtomicUsize` + `PhantomData<fn(T) -> T>` bất biến; `Tracked<T>` dùng `Cell<u64>` để zero-`unsafe`; `Memo<T>` gắn khóa `transcript_version` |
| **Bộ lập lịch Kahn 4 pha** | `crates/opencode-kernel/src/scheduler.rs`, `apps/desktop/src/tick.rs` (`Phase`, `LifecycleScheduler`, `Arc<Schedule<S>>`) | Typestate `KernelBuilder<S, Unbuilt>` → `Kernel<S>`, hàm tổng quát `topo_sort_graph` dùng `BTreeSet` chống chu trình/cạnh ngược pha; nhân bản `Arc<Schedule<S>>` trị split-borrow |
| **Ngăn xếp lớp phủ & Định tuyến** | `crates/opencode-kernel/src/overlay/{stack,dispatcher,resolve}.rs` (`OverlayStack`, `OverlayState`, `KeyBand`, `EscapeBand`) | ADT `Empty \| Active(Vec<OverlayEntry>)` loại bỏ ngăn xếp rỗng sai; hàm chuyển `step` phát `Vec<OverlayEffect>`; tái dùng `topo_sort_graph` cho 10 tầng hiển thị |
| **Hàng đợi lời nhắc & Attempt** | `crates/opencode-runtime/src/machines/queue.rs` (`Queue`, `State`, `Operation`, `GONE_SECS = 30.0`, `UNDO_DOUBT_SECS = 60.0`) | `Seq`/`Attempt` đơn điệu triệt tiêu gói tin về muộn; máy 4 trạng thái `Idle`/`Editing`/`Mutating`/`EditingWhileMutating`; hồi phục `doubt` khi `Undo` mất đồng bộ |
| **Bộ đệm ghi trễ** | `crates/opencode-storage/src/machine/write_behind.rs` (`WriteBehindState`, `MAX_RETRY_EXPONENT = 6`) | Máy 4 trạng thái over `OrderedMap<K, V>`; `queued` thắng `in_flight`; `Drop(predicate)` quét cả hai bộ đệm; backoff trần `2^6 = 64x` |
| **DSL UI sinh** | `crates/rune-parts/src/{catalog,outline,check,html}.rs` (`CATALOG` 18 parts, `BudgetProfile`, `to_html`) | Parser thụt lề không panic; bộ kiểm tra tĩnh sinh `Vec<Issue>`; **Catamorphism** `fold_outline<A>` cùng một AST xuất ra ANSI Box lẫn HTML |
| **Hợp đồng & Bảng lệnh** | `crates/opencode-plugin-spec/src/{lib,version}.rs`, `contract.json` (`1.19`), `commands.rs`, `host.rs` | `ContractSpec` kiểm chứng `Compat`; `CommandRegistry<S>` là **Monoid có thứ tự** trên `OrderSlot`; trait kế thừa `McpHost: AppEnv + AppFeedback + AppOverlays` an toàn đối tượng |
| **Mô phỏng Headless** | `crates/rune-drive/src/{lib,protocol,inspect}.rs` (`Drive`, `ui.state`, `ui.snapshot`) | Vỏ mệnh lệnh chạy trên `VirtualClock`, diễn giải `Vec<Effect>` và trích xuất cây ngữ nghĩa `DriveSnapshotNode` tất định |

> **Ghi chú về độ chính xác nguồn gốc:** Trong `anomalyco/opencode-rune`, `plugins/` dùng **Psychoscript JS** (`rune-psychoscript`, một JS VM viết bằng Rust thuần) để hot-reload mà không phải biên dịch lại Rust, còn toàn bộ tầng core (`opencode-kernel`, `opencode-plugin-spec`, `rune-drive`, `opencode-search`, cùng 25/29 `features/`) đều khóa cứng `#![forbid(unsafe_code)]` và giao tiếp qua `&dyn *Host` để tránh phình đơn hình hóa ở binary chính.

---

## 4. Mô hình dữ liệu & Bất biến trước thuật toán

Trước khi viết bất kỳ hàm chuyển đổi nào, ta khóa mọi bất biến hệ thống vào ngay định nghĩa kiểu dữ liệu (*Make illegal states unrepresentable*):

### 4.1 Bất biến của `Slot<T>`: Bất biến theo `T` và `Send + Sync` vô điều kiện

Trong Rust, nếu định nghĩa `struct Slot<T>(AtomicUsize, PhantomData<T>)`, trình biên dịch sẽ coi `Slot<T>` chỉ `Sync` khi `T: Send + Sync` và cho phép ép kiểu hiệp biến (covariant). Thế nhưng một giao diện UI thường cất `Rc<RefCell<LocalUiState>>` (không `Send`, không `Sync`) vào khe của luồng chính, trong khi tay cầm `static MY_SLOT: Slot<LocalUiState>` lại **bắt buộc phải `Sync`** để khai báo toàn cục!

Giải pháp chuẩn xác từ `crates/opencode-kernel/src/slots.rs` là dùng con trỏ hàm đồng nhất `PhantomData<fn(T) -> T>`:

```rust
use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Slot<T: 'static> {
    index: AtomicUsize,
    // `fn(T) -> T` vừa bất biến theo `T`, vừa luôn `Send + Sync` dù `T` chứa `Rc`/`RefCell`.
    _marker: PhantomData<fn(T) -> T>,
}

impl<T: 'static> Slot<T> {
    pub const fn new() -> Self {
        Self {
            index: AtomicUsize::new(usize::MAX),
            _marker: PhantomData,
        }
    }
}
```

Đoạn mã trên biên dịch sạch và bất kỳ `static` nào kiểu `Slot<Rc<RefCell<u32>>>` đều thỏa mãn `Sync` tại thời điểm biên dịch, đồng thời không bao giờ cho phép đánh tráo `Slot<&'static str>` thành `Slot<&'a str>`.

### 4.2 Bốn bất biến kiểu hình khác

1. **Không có `Active` rỗng trên `OverlayStack`:** `enum OverlayState { Empty, Active(Vec<OverlayEntry>) }` buộc mọi thao tác xóa phần tử cuối cùng phải chuyển tường minh về `OverlayState::Empty` — `top()` và `is_empty()` luôn đồng nhất.
2. **Typestate `KernelBuilder<S, Unbuilt>` → `Kernel<S>`:** Khi chưa gọi `.build()`, người gọi không thể chạy bất kỳ hệ thống nào; ngay khi `.build()` trả `Ok(Kernel<S>)`, toàn bộ DAG 4 pha và bộ định tuyến lớp phủ đã được chứng minh không chu trình và không cạnh đi ngược pha.
3. **Thẻ đơn điệu `Seq` / `Attempt`:** Mọi yêu cầu bất đồng bộ gắn một `Attempt(u64)` tăng chặt. Các sự kiện `Moved`, `Admitted`, `Succeeded`, `Failed`, `TimerFired` mang `Attempt` lệch với phiên bản `active` đều là dữ liệu rác quá hạn và bị loại bỏ ngay ở cửa vào.
4. **Hạn chế con theo kiểu đại số trên `CATALOG`:** `Kids::Only(&["tools"])` áp riêng cho `say`, `Kids::None` áp cho 12 phần tử lá (`arrow`, `title`, `text`, `item`, `kv`, `tools`, `from`, `toggle`, `button`, `field`, `chips`, `rule`) và `Kids::Any` cho 5 khung chứa (`row`, `col`, `box`, `screen`, `phone`). Mọi sai phạm được phát hiện tĩnh trước khi kết xuất.

---

## 5. Xây dựng từng bước từ số không (Step 1 → Step 8)

Toàn bộ triển khai đầy đủ nằm trong một tệp duy nhất [`code/ch115/src/main.rs`](code/ch115/src/main.rs) gồm 8 bước kế tiếp nhau. Dưới đây là tinh túy thuật toán và mã nguồn cốt lõi của từng bước.

| Bước | Thành phần chính trong `code/ch115` | Kỹ thuật Rust 2024 & FP áp dụng |
|---|---|---|
| **Bước 1** | `Slot<T>`, `Tracked<T>`, `ReadTracker`, `StateSlots`, `Memo<T>` | `Cell<u64>`, `PhantomData<fn(T) -> T>`, `split_at_mut`, đệm theo `transcript_version` |
| **Bước 2** | `topo_sort_graph`, `Phase`, `Stage`, `KernelBuilder<S, Unbuilt>`, `Kernel<S>` | Kahn dùng `BTreeSet`, Typestate, `Arc<Schedule<S>>` trị split-borrow |
| **Bước 3** | `OverlayStack`, `OverlayState`, `OverlayDispatcher<S>` | ADT `Empty \| Active`, rào cản `dismiss_on_escape`, tái dùng `topo_sort_graph` |
| **Bước 4** | `Seq`, `Attempt`, `PromptQueue`, `QueueState`, `QueueEvent`, `QueueEffect` | Thẻ đơn điệu, máy 4 trạng thái, `gone` tombstone, hồi phục `Undo` `doubt` |
| **Bước 5** | `OrderedMap<K, V>`, `WriteBehindState`, `WriteBehind<K, V>`, `step_write_behind` | Hợp nhất `in_flight` + `queued`, luật `Drop` quét kép, backoff trần `64x` |
| **Bước 6** | `CATALOG` (18 parts), `parse_note`, `parse_outline`, `check_outline`, `fold_outline` | Parser chịu lỗi, `BudgetProfile`, Catamorphism `OutlineAlgebra` (ANSI + HTML) |
| **Bước 7** | `ContractSpec`, `Compat`, `OrderSlot`, `CommandRegistry<S>`, `*Host` traits | Kiểm tra Semver, Monoid bảng lệnh có thứ tự, `&dyn McpHost` object-safe |
| **Bước 8** | `VirtualClock`, `AppState`, 3 `Feature<AppState>`, `DriveRunner`, `main()` | Vỏ mệnh lệnh headless chuẩn `ui.state` / `ui.snapshot`, chạy kịch bản tất định |

### Bước 1: Kho trạng thái phản ứng không `unsafe` (`StateSlots`, `Tracked<T>`, `Memo<T>`)

`Tracked<T>` bọc giá trị cùng `id: u32` và `version: Cell<u64>`. Khi đọc qua `ReadTracker::record`, hệ thống lưu lại cặp `(id, version)`. Thậm chí khi một vùng giao diện gọi `try_get_tracked` lên một khe chưa tồn tại, `StateSlots` vẫn ghi nhận đọc vào ô `presence: Tracked<()>`: ngay khoảnh khắc khe đó được `insert` về sau, `Tracked::touch(&self.presence)` nhảy số và đánh dấu tập đọc bị cũ (`is_stale == true`).

Để sửa đồng thời hai khe phân biệt mà không đụng `unsafe`, `StateSlots::get_two_mut` tính hai chỉ số `ia` và `ib`, loại trường hợp `ia == ib` bằng `Err(SlotError::DuplicateTwoMut)`, rồi dùng `self.entries.split_at_mut(...)` tách lát cắt làm hai nửa không giao nhau. Cuối cùng, `Memo<T>` chỉ thực thi closure `compute` khi `cached_version != Some(transcript_version)`.

### Bước 2: `topo_sort_graph` (Kahn + `BTreeSet`) & Typestate `KernelBuilder<S, Unbuilt>`

Hàm tổng quát `topo_sort_graph(nodes, num_groups)` gom toàn bộ logic kiểm tra đồ thị phụ thuộc một lần cho cả lịch trình 4 pha lẫn 3 đồ thị của `OverlayDispatcher`:

```rust
use std::collections::{BTreeMap, BTreeSet};

pub fn demo_kahn_tie_break(names: &[&'static str]) -> Vec<&'static str> {
    let ready: BTreeSet<(usize, &'static str)> =
        names.iter().map(|&id| (0usize, id)).collect();
    ready.into_iter().map(|(_, id)| id).collect()
}

fn main() {
    // Dù đăng ký theo thứ tự nào, BTreeSet luôn xuất theo từ điển tất định.
    let order = demo_kahn_tie_break(&["react.toast", "derive.search", "ingest.mcp"]);
    assert_eq!(order, vec!["derive.search", "ingest.mcp", "react.toast"]);
}
```

Khi `KernelBuilder<S, Unbuilt>::build()` chạy, nó kiểm tra 5 điều kiện lỗi ngay trước tick đầu tiên:
1. Trùng tên `Stage` (`DuplicateStage`) hoặc `System` trỏ công đoạn chưa khai báo (`UndeclaredStage`).
2. Trùng tên `System` (`TopoError::DuplicateNode`).
3. Tự phụ thuộc chính mình (`TopoError::SelfDependency`) hoặc phụ thuộc hệ thống không tồn tại (`TopoError::MissingDependency`).
4. Cạnh `.after(...)` trỏ ngược tới công đoạn hoặc pha chạy sau (`TopoError::BackwardDependency`), ví dụ hệ thống ở `Phase::Ingest` đòi chạy sau hệ thống ở `Phase::React`.
5. Chu trình nhiều nút trong cùng một `(Phase, Stage)` (`TopoError::Cycle`).

Nhờ đóng gói lịch trình đã kiểm chứng vào `Arc<Schedule<S>>` trong `LifecycleScheduler<S>`, vòng lặp frame trên `AppState` chỉ cần một dòng:

```text
let sched = self.scheduler.clone(); // tăng refcount O(1), không mượn `self`
sched.run_all(self, now_ms)         // tự do truyền `&mut self` vào mọi SystemFn!
```

### Bước 3: Máy trạng thái `OverlayStack` & `OverlayDispatcher` sắp xếp Kahn

`OverlayStack::step` xử lý 4 sự kiện trên `OverlayState::{Empty, Active(Vec<OverlayEntry>)}`:
- `Push(entry)`: loại bản cũ cùng `id` (nếu có) rồi đẩy lên đỉnh để tránh nhân đôi hộp thoại.
- `Escape`: kiểm tra lớp đỉnh `entries.last()`. Nếu `dismiss_on_escape == false`, hàm trả ngay `vec![OverlayEffect::Blocked { id }]` và **không** xuyên xuống các lớp bên dưới. Ngược lại, nó bật lớp đỉnh ra và phát `OverlayEffect::Dismissed { id, restore_focus }`.
- `Close(id)` và `ClearKind(kind)`: gỡ bỏ các lớp tương ứng; riêng `ClearKind` đảo chiều danh sách hiệu ứng (`effects.reverse()`) để lớp nằm trên cùng trả lại tiêu điểm trước lớp nằm dưới, đồng thời tự lật `Active` về `Empty` nếu không còn lớp nào.

`OverlayDispatcher<S>` tận dụng lại chính `topo_sort_graph` cho 3 chiều độc lập: 10 tầng vẽ (`SURFACE_POPOVER` … `TOAST`), 4 dải phím (`POPUP`, `MODAL`, `MID`, `LOW`) với `tie_priority` ưu tiên tầng thị giác cao hơn chạy trước trong cùng dải phím, và 4 dải Escape trang (`CHROME`, `SESSION_ACTION`, `PAGE_POPOVER`, `FALLBACK`).

### Bước 4: `Seq`/`Attempt` & Máy 4 trạng thái `PromptQueue`

Khi người dùng nhấn sửa một lời nhắc trong hàng đợi (`EditStart`), `PromptQueue` cất bản nháp hiện hành vào `edit.stash` rồi phát `QueueEffect::Load`. Nếu người dùng tiếp tục bấm gửi ngay (`Steer`) hoặc xóa (`Remove`) một dòng khác trong lúc khung soạn thảo vẫn đang mở, máy chuyển từ `Editing` sang `EditingWhileMutating`:
- Các dòng bị `Steer`/`Remove` ẩn ngay khỏi `PromptQueue::rows()` (lạc quan) và sau khi máy chủ xác nhận sẽ nằm trong danh sách bia mộ `gone` tối đa `GONE_SECS = 30.0` giây cho tới khi sự kiện `Synced` đuổi kịp.
- Nếu phản hồi `Succeeded`/`Failed` mang thẻ `Attempt` cũ hơn `active.attempt`, nó bị bỏ qua không dấu vết.
- Nếu một thao tác `Edit` hoặc `Reorder` thành công và thay thế ID các dòng sau nó (`moved`), `PromptQueue::advance` tự động ánh xạ lại ID đích của toàn bộ các thao tác `pending` đang chờ phía sau.
- Nếu thao tác `Undo` bị lỗi mạng (`Failed`), hàng đợi ghi `doubt = Some(Undone { ..., expiry: now + UNDO_DOUBT_SECS })`: ở lần `Synced` tiếp theo, nếu ID đó biến mất khỏi hàng đợi mà `delivered == false` (tức máy chủ thực sự đã hủy lời nhắc trước khi mất kết nối), máy tự động phát `QueueEffect::Merge` để trả nguyên văn lời nhắc đó về khung soạn thảo cho người dùng.

### Bước 5: Máy bền vững `WriteBehind<K, V>` & Luật `Drop` không hồi sinh

`WriteBehind` thay `IndexMap` bằng `OrderedMap<K, V>` thuần `std` giữ nguyên thứ tự chèn tất định:

1. Từ `Idle`, nhận `Set` → cấp `Attempt`, sang `Scheduled` và phát `ArmTimer { delay_ms }`.
2. Nhận `TimerFired { attempt }` khớp (hoặc `FlushRequested`) → chuyển `pending` sang `in_flight`, tạo `queued` rỗng, sang `Flushing` và phát `[CancelTimer, WriteBatch]`.
3. Khi đang ở `Flushing`:
   - `Set { key, value }` mới được ghi vào `queued` (hoặc nhận `RejectClosed` nếu `closing == true`).
   - `Drop(predicate)` **quét đồng thời cả `in_flight` lẫn `queued`**.
   - Nếu `WriteFailed` quay về với `Attempt` khớp: `pending` mới được gộp bằng `in_flight.extend_from(queued)` — vì thế **mọi khóa mới ghi trong `queued` thắng bản cũ trong `in_flight`**, và **mọi khóa đã bị `Drop` đều không còn trong cả hai bộ đệm nên tuyệt đối không thể hồi sinh**. Nếu `pending` rỗng sau khi gộp, máy về thẳng `Idle` mà không đặt lịch thử lại vô ích.
   - Độ trễ thử lại tăng gấp đôi mỗi lần lỗi và bị chặn trần tại `MAX_RETRY_EXPONENT = 6` (`delay_ms * 2^min(failures, 6)` = `64x`).

### Bước 6: `mini-rune-parts` — Parser 18 thành phần, `BudgetProfile` & Catamorphism `fold_outline`

Thay vì để LLM tự sinh mã CSS/DOM dễ vỡ giao diện, `mini-rune-parts` cung cấp một ngữ pháp thụt lề 2 dấu cách với 18 phần tử trong `CATALOG`. Bộ phân tích `parse_outline` không bao giờ panic ngay cả khi văn bản đang stream dở (`parse_note(src, true)`). Trước khi hiển thị, `check_outline(&src, &BudgetProfile::CARD)` phát hiện và gợi ý sửa trực tiếp cho tác tử:
- Thụt lề bằng tab hoặc số lẻ dấu cách.
- Tên thành phần sai chính tả (`buton` → `did you mean 'button'?` qua khoảng cách Levenshtein + bảng bí danh).
- `say` chứa phần tử con khác `tools`, hoặc thành phần lá chứa con bên dưới.
- Vượt trần độ sâu khung (`depth`), số dòng (`nodes`), số từ mỗi dòng (`leaf_words`) hay tổng số từ (`words`).

Sau khi qua kiểm tra, phép gấp tổng quát `fold_outline<A>(nodes, &impl OutlineAlgebra<A>)` duyệt cây AST đúng một lần và biến đổi qua hai đại số đích độc lập: `AnsiBoxAlgebra` (khung vẽ hộp Unicode + màu sắc ANSI `Tone`) và `SemanticHtmlAlgebra` (xuất HTML chuẩn lớp `rp-*` có `html_escape` an toàn).

### Bước 7: `ContractSpec`, `CommandRegistry<S>` Monoid & `*Host` an toàn đối tượng

`ContractSpec::opencode_v1_19()` mô tả hợp đồng phiên bản `1.19` gồm token ngữ nghĩa có `since`/`fallback`, dịch vụ máy chủ và 5 loại `ContributionKind`. Hàm `check_compat` phân định rõ `Compat::TooOld` (major quá cũ), `Compat::Compatible` (cùng major và `minor <= host.minor`) và `Compat::TooNew`.

Ở tầng lệnh shell, `CommandRegistry<S>` đóng vai trò một **Vị nhóm (Monoid) có thứ tự** trên `OrderSlot { order, source, id }`: phần tử đơn vị `CommandRegistry::empty()` và phép kết hợp `merge` giữ tổng thứ tự `(order, id)` bất biến trước thứ tự ghép giữa các lệnh Rust và các lệnh từ script plugin, đồng thời từ chối mọi xung đột ID hoặc khe thứ tự. Trong khi đó, các feature đọc ghi trạng thái shell thông qua các trait `&dyn AppEnv`, `&mut dyn AppFeedback`, `&mut dyn AppOverlays` và `&dyn McpHost` để giữ chi phí đơn hình hóa bằng 0.

### Bước 8: Chạy trình giả lập Headless `DriveRunner` (`cargo run`)

Khi chạy thử trực tiếp kịch bản end-to-end tích hợp cả 8 bước qua `DriveRunner` và `VirtualClock`:

```bash
cargo run --manifest-path code/Cargo.toml -p ch115 --locked
```

Đầu ra thực tế thu được trên môi trường chuẩn:

```text
OpenCode Rune (`mini-rune-shell`) — 100% pure std Rust 2024
Kernel: features=3, systems=5, per_server=2, commands=["cmd.new_session", "plugin.usage.summary", "cmd.open_palette"]
Slots & Memo: version=1, computations=1, hits=1
Overlays: blocked=Effects(["blocked:modal.confirm"]), escaped=Effects(["dismissed:popover.menu"]), focus=Some("composer.input")
WriteBehind disk keys: ["draft:q1"]
Generative UI (`mini-rune-parts`): issues=0, docs_ok=true
Drive: now=32ms, snapshot_nodes=3
```

---

## 6. Kiểm chứng Luật đại số & Ma trận kiểm thử

Crate `code/ch115` sở hữu **46 unit tests** chạy thuần trong bộ nhớ (`0` I/O, `0` thời gian thực, `0` cảnh báo dưới `RUSTFLAGS="-D warnings"`):

| Nhóm kiểm thử | Bất biến / Luật đại số được chứng minh | Bài test đại diện |
|---|---|---|
| **Reactive Store (Bước 1)** | `Slot<Rc<RefCell<_>>>` vẫn `Sync`; `presence` kích hoạt invalidation khi chèn khe trễ; `get_two_mut` chặn trùng khe; `Memo` chỉ tính lại khi `transcript_version` tăng | `test_01` – `test_04`, `test_43` |
| **Kahn & Kernel (Bước 2)** | Đảo thứ tự đăng ký cho cùng lịch trình; từ chối tự chu trình, chu trình 3 nút, cạnh thiếu, cạnh ngược pha, trùng `Stage`; nhân bản `Arc<Schedule<S>>` giữ chung con trỏ | `test_05` – `test_10`, `test_38`, `test_44` |
| **Overlays (Bước 3)** | Ngăn xếp rỗng luôn về `Empty`; `dismiss_on_escape: false` chặn `Escape`; `ClearKind` trả tiêu điểm từ trên xuống; tầng hiển thị cao hơn bắt phím trước trong cùng dải | `test_11` – `test_15`, `test_39`, `test_45` |
| **Attempt & Queue (Bước 4)** | `Seq::next_attempt` đơn điệu; phản hồi `Attempt` cũ bị bỏ qua; `EditingWhileMutating` giữ `stash`; `Undo` thất bại hồi phục qua `doubt`; remap ID qua `Edit` | `test_16` – `test_20`, `test_41` |
| **WriteBehind (Bước 5)** | `queued` thắng `in_flight` khi lỗi; **luật `Drop` không hồi sinh**; backoff nhân đôi chạm trần `64x` (`10 -> 640`); đóng `CloseRequested` từ chối ghi mới | `test_21` – `test_25`, `test_42` |
| **DSL UI & Hợp đồng (Bước 6–7)** | Đủ 18 ví dụ `CATALOG` vượt qua `check_outline`; `say` chặn con sai; `fold_outline` khớp `to_html`; `ContractSpec` kiểm tra `since`/`Compat`; Monoid `CommandRegistry` thỏa luật đơn vị & kết hợp; `&dyn McpHost` | `test_26` – `test_35`, `test_40`, `test_46` |
| **Headless Drive (Bước 8)** | Chạy lại hai lần cho chuỗi kết quả trùng từng byte; `ui.state` & `ui.snapshot` phản ánh đúng tiêu điểm, hàng đợi và lớp phủ | `test_36`, `test_37` |

```bash
cargo clippy --manifest-path code/Cargo.toml -p ch115 --all-targets --locked -- -D warnings
cargo test --manifest-path code/Cargo.toml -p ch115 --locked
```

---

## 7. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp

Để giữ bài học sạch sẽ và có thể chạy lại từng bit trên mọi hệ điều hành mà không cần phần cứng đồ họa, `code/ch115` cố ý đặt ra các giới hạn sau:
- **Không phụ thuộc GPU / cửa sổ thật:** không dùng `wgpu`, WebGPU hay kết xuất pixel `ui.captureImage`; `DriveRunner` dừng ở mức kiểm chứng cấu trúc ngữ nghĩa `ui.state` và `ui.snapshot`.
- **Không nhúng JS VM:** thay vì nạp động cơ `rune-psychoscript`, Bước 7 mô hình hóa trực tiếp phần hợp đồng tĩnh `ContractSpec` và ghép lệnh `CommandSource::ScriptPlugin` vào `CommandRegistry` Monoid.
- **Không I/O thật:** `WriteBehind` xả lô vào `BTreeMap<String, String>` trong bộ nhớ; mọi thời hạn hết giờ chạy qua sự kiện `Tick` trên `VirtualClock`.

Khi mở rộng lên quy mô production như 65 crates của `anomalyco/opencode-rune`, mỗi thành phần trong bài khớp trực tiếp với các rào chắn kiến trúc của dự án thật (`scripts/arch-check.sh` và `scripts/guardrails.sh`):
1. Khóa phụ thuộc một chiều từ `apps/` → `features/` → `crates/` (cấm tuyệt đối cross-feature dependency).
2. Ép `#![forbid(unsafe_code)]` trên mọi crate tính năng và hạt nhân, chỉ giao tiếp qua trait `&dyn *Host`.
3. Chạy codegen kiểm tra `--check` trên `contract.json` để chống trôi lệch giữa schema plugin JS và decoder Rust.
4. Giới hạn kích thước mỗi tệp nguồn viết tay (`<= 800` dòng trên production workspace) và chặn phình to `struct App` nhờ `StateSlots`.

---

## 8. Bảng tra cứu lỗi biên dịch `rustc` / `clippy` & bẫy thiết kế

| Triệu chứng / Mã lỗi | Nguyên nhân gốc rễ | Cách sửa chuẩn Rust 2024 |
|---|---|---|
| **`Slot<LocalUi>` không thỏa `Sync` trong `static`** | Dùng `PhantomData<T>` khiến `Slot<T>` kế thừa ràng buộc `Send`/`Sync` từ `T` | Đổi sang `PhantomData<fn(T) -> T>` — bất biến theo `T` và luôn `Send + Sync` |
| **`E0502` / `E0499` khi `Kernel` nằm bên trong `AppState`** | Mượn `&self.kernel` để chạy hệ thống rồi lại truyền `&mut self` vào chính hệ thống đó | Đặt lịch trình trong `Arc<Schedule<S>>`, `.clone()` tay cầm trong O(1) trước khi gọi `run_all(&mut self, now)` |
| **`E0599`: `Vec<ResolvedRender<S>>` không `Clone`** | Dùng `#[derive(Clone, Copy)]` trên struct chứa con trỏ hàm `fn(&S)` khiến trình biên dịch đòi `S: Clone + Copy` | Tự cài `impl<S> Clone` và `impl<S> Copy` thủ công không đòi ràng buộc lên `S` |
| **`clippy::should_implement_trait` trên `Seq::next`** | Đặt tên method là `pub fn next(&mut self) -> Attempt` trùng tên chuẩn `Iterator::next` | Đổi tên thành `pub fn next_attempt(&mut self) -> Attempt` để rõ nghĩa và sạch Clippy `-D warnings` |
| **Phản hồi mạng đến muộn ghi đè thao tác mới** | State machine chỉ kiểm tra trạng thái hiện tại mà không gắn thẻ định danh thế hệ | Đóng dấu `Attempt(u64)` đơn điệu ở mọi hiệu ứng `Run`/`ArmTimer` và bỏ qua mọi sự kiện lệch `Attempt` |
| **Khóa đã xóa tái xuất hiện sau lỗi ghi đĩa** | Chỉ xóa khóa trong hàng chờ `pending`/`queued` mà quên bộ đệm `in_flight` đang xả | `Drop(predicate)` phải lọc đồng thời cả `in_flight` lẫn `queued` trước khi hợp nhất retry |
| **`clippy::dead_code` trong crate binary** | Khai báo biến thể enum hoặc hàm `pub` nhưng không gọi ở nhánh `main()` | Gắn vào kịch bản `run_demo_scenario` và các trình điều phối để mọi phần API đều hoạt động thật |

---

## 9. Bài tập thực hành

Mỗi bài tập dưới đây biên dịch trực tiếp cùng `code/ch115/src/main.rs` dưới `rustc --edition 2024`. Hãy thử tự viết trước khi mở phần kiểm tra.

### Bài 1 — Khe phản ứng `Slot<T>`, `presence` invalidation và `Memo<T>`

Viết hàm `pub fn exercise_reactive_slots_and_memo()`:
1. Khai báo hai `static` riêng trong thân hàm là `EX_SLOT_A: Slot<u32> = Slot::new()` và `EX_SLOT_B: Slot<String> = Slot::new()`.
2. Tạo `StateSlots` mới và `ReadTracker` mới; đọc thử `EX_SLOT_B` bằng `try_get_tracked`, xác nhận trả `None` và chưa stale (`!tracker.is_stale(&slots)`).
3. Chèn `"ready"` vào `EX_SLOT_B` và chứng minh `tracker.is_stale(&slots)` lập tức chuyển sang `true` nhờ `presence`.
4. Chèn `42` vào `EX_SLOT_A`, dùng `get_two_mut(&EX_SLOT_A, &EX_SLOT_B)` cộng thêm `8` vào `EX_SLOT_A`, và chứng minh gọi `get_two_mut(&EX_SLOT_A, &EX_SLOT_A)` trả `Err(SlotError::DuplicateTwoMut { .. })`.
5. Dùng `Memo::new()` với `transcript_version = 10` gọi `get_or_compute` hai lần liên tiếp rồi chuyển sang `11`, xác nhận `computations() == 2` và `hits() == 1`.

<details><summary>Gợi ý</summary>

Dùng `slots.try_get_tracked(&EX_SLOT_B, &mut tracker)` để đánh dấu theo dõi `presence` trước khi chèn. Với `Memo`, chỉ tăng tham số phiên bản từ `10` lên `11` ở lần gọi thứ ba để thấy số `hits()` đạt `1`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_reactive_slots_and_memo() {
    static EX_SLOT_A: Slot<u32> = Slot::new();
    static EX_SLOT_B: Slot<String> = Slot::new();

    let mut slots = StateSlots::new();
    let mut tracker = ReadTracker::new();
    assert_eq!(slots.try_get_tracked(&EX_SLOT_B, &mut tracker), None);
    assert!(!tracker.is_stale(&slots));

    slots.insert(&EX_SLOT_B, "ready".to_string());
    assert!(tracker.is_stale(&slots));

    slots.insert(&EX_SLOT_A, 42);
    {
        let (a, b) = slots.get_two_mut(&EX_SLOT_A, &EX_SLOT_B).expect("hai khe hợp lệ");
        *a += 8;
        b.push('!');
    }
    assert_eq!(*slots.get(&EX_SLOT_A), 50);
    assert_eq!(slots.get(&EX_SLOT_B), "ready!");
    assert!(matches!(
        slots.get_two_mut(&EX_SLOT_A, &EX_SLOT_A),
        Err(SlotError::DuplicateTwoMut { .. })
    ));

    let mut memo = Memo::new();
    let _ = memo.get_or_compute(10, || "row-v10".to_string());
    let _ = memo.get_or_compute(10, || "unreachable".to_string());
    let _ = memo.get_or_compute(11, || "row-v11".to_string());
    assert_eq!(memo.computations(), 2);
    assert_eq!(memo.hits(), 1);
}
```

</details>

---

### Bài 2 — Lập lịch Kahn 4 pha & Từ chối cạnh đi ngược pha

Viết hàm `pub fn exercise_kahn_scheduler_and_backward_rejection()`:
1. Dựng hai `KernelBuilder<Vec<&'static str>, Unbuilt>` với các công đoạn ở `Phase::Ingest` và `Phase::Derive`, đăng ký các hệ thống `"sys.z"`, `"sys.a"` (cùng công đoạn `Ingest`, `"sys.z"` chạy sau `"sys.a"` không khai báo thứ tự đăng ký giống nhau) và `"sys.derive"` (ở `Derive`, `.after("sys.z")`) theo hai thứ tự ngược nhau. Xác nhận `scheduler.system_names(Phase::Ingest)` ở cả hai kernel đều bằng nhau (`vec!["sys.a", "sys.z"]`).
2. Chạy `scheduler.run_all(&mut trace, 1)` và xác nhận `trace == vec!["sys.a", "sys.z", "sys.derive"]`.
3. Dựng một builder thứ ba có hệ thống ở `Phase::Ingest` gọi `.after("sys.derive")` ở `Phase::Derive`; chứng minh `.build()` từ chối bằng `Err(KernelBuildError::Topo(TopoError::BackwardDependency { .. }))`.

<details><summary>Gợi ý</summary>

Dùng các `fn(&mut Vec<&'static str>, u64) -> bool` nhỏ ghi tên mình vào `Vec` và trả `true`. Kiểm tra hàm trả lỗi bằng `matches!(..., Err(KernelBuildError::Topo(TopoError::BackwardDependency { .. })))`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_kahn_scheduler_and_backward_rejection() {
    fn push_a(log: &mut Vec<&'static str>, _: u64) -> bool {
        log.push("sys.a");
        true
    }
    fn push_z(log: &mut Vec<&'static str>, _: u64) -> bool {
        log.push("sys.z");
        true
    }
    fn push_d(log: &mut Vec<&'static str>, _: u64) -> bool {
        log.push("sys.derive");
        true
    }

    let st_in = Stage::new(Phase::Ingest, "in.s");
    let st_de = Stage::new(Phase::Derive, "de.s");

    let mut b1 = KernelBuilder::<Vec<&'static str>, Unbuilt>::new();
    b1.add_stages(&[st_in, st_de]);
    b1.schedule(st_in, "sys.a", push_a);
    b1.schedule(st_in, "sys.z", push_z).after("sys.a");
    b1.schedule(st_de, "sys.derive", push_d).after("sys.z");
    let k1 = b1.build().expect("lịch trình hợp lệ");

    let mut b2 = KernelBuilder::<Vec<&'static str>, Unbuilt>::new();
    b2.add_stages(&[st_in, st_de]);
    b2.schedule(st_de, "sys.derive", push_d).after("sys.z");
    b2.schedule(st_in, "sys.z", push_z).after("sys.a");
    b2.schedule(st_in, "sys.a", push_a);
    let k2 = b2.build().expect("đảo thứ tự vẫn hợp lệ");

    assert_eq!(
        k1.scheduler.system_names(Phase::Ingest),
        k2.scheduler.system_names(Phase::Ingest)
    );
    assert_eq!(
        k1.scheduler.system_names(Phase::Ingest),
        vec!["sys.a", "sys.z"]
    );

    let mut trace = Vec::new();
    k1.scheduler.run_all(&mut trace, 1);
    assert_eq!(trace, vec!["sys.a", "sys.z", "sys.derive"]);

    let mut bad = KernelBuilder::<Vec<&'static str>, Unbuilt>::new();
    bad.add_stages(&[st_in, st_de]);
    bad.schedule(st_in, "sys.a", push_a).after("sys.derive");
    bad.schedule(st_de, "sys.derive", push_d);
    assert!(matches!(
        bad.build(),
        Err(KernelBuildError::Topo(TopoError::BackwardDependency { .. }))
    ));
}
```

</details>

---

### Bài 3 — Rào cản `OverlayStack` & Luật `Drop` không hồi sinh của `WriteBehind`

Viết hàm `pub fn exercise_overlay_barrier_and_write_behind_drop()`:
1. Trên `OverlayStack`, đẩy `OverlayEntry::new("menu", OverlayKind::Popover).with_return_focus("editor")` rồi đẩy `OverlayEntry::new("guard", OverlayKind::Dialog).with_dismiss_on_escape(false)`. Xác nhận `OverlayEvent::Escape` trả `vec![OverlayEffect::Blocked { id: "guard" }]`, sau đó `ClearKind(OverlayKind::Popover)` vẫn giữ `"guard"` và trả tiêu điểm `"editor"`.
2. Trên `WriteBehind::new(25)`, ghi hai khóa `"keep" => "1"` và `"purge" => "1"`, gọi `FlushRequested` để lấy `attempt`, ghi đè `"purge" => "2"` lúc đang flush, gọi `Drop` xóa `"purge"`, rồi gửi `WriteFailed { attempt, error: "io".into() }`. Xác nhận khóa `"purge"` không hồi sinh trong `WriteBehindState::Scheduled` và delay thử lại đầu tiên bằng `25`.

<details><summary>Gợi ý</summary>

Trích `attempt` từ biến thể `WriteBehindEffect::WriteBatch { attempt, .. }` ở phần tử thứ hai của kết quả `FlushRequested`. Dùng `matches!` hoặc `match` trên `wb.state()` để kiểm tra `pending`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_overlay_barrier_and_write_behind_drop() {
    let mut stack = OverlayStack::new();
    stack.step(OverlayEvent::Push(
        OverlayEntry::new("menu", OverlayKind::Popover).with_return_focus("editor"),
    ));
    stack.step(OverlayEvent::Push(
        OverlayEntry::new("guard", OverlayKind::Dialog).with_dismiss_on_escape(false),
    ));
    assert_eq!(
        stack.step(OverlayEvent::Escape),
        vec![OverlayEffect::Blocked { id: "guard" }]
    );
    assert_eq!(
        stack.step(OverlayEvent::ClearKind(OverlayKind::Popover)),
        vec![OverlayEffect::Dismissed {
            id: "menu",
            restore_focus: Some("editor".to_string())
        }]
    );
    assert_eq!(stack.top().map(|e| e.id), Some("guard"));

    let mut wb = WriteBehind::new(25);
    wb.step(WriteBehindEvent::Set {
        key: "keep".to_string(),
        value: "1".to_string(),
    });
    wb.step(WriteBehindEvent::Set {
        key: "purge".to_string(),
        value: "1".to_string(),
    });
    let flush = wb.step(WriteBehindEvent::FlushRequested);
    let attempt = match &flush[1] {
        WriteBehindEffect::WriteBatch { attempt, .. } => *attempt,
        _ => panic!("phải phát WriteBatch"),
    };
    wb.step(WriteBehindEvent::Set {
        key: "purge".to_string(),
        value: "2".to_string(),
    });
    wb.step(WriteBehindEvent::Drop(Box::new(|k, _| k == "purge")));
    let fail = wb.step(WriteBehindEvent::WriteFailed {
        attempt,
        error: "io".to_string(),
    });
    assert!(matches!(
        fail.as_slice(),
        [
            WriteBehindEffect::ArmTimer { delay_ms: 25, .. },
            WriteBehindEffect::ReportError(_)
        ]
    ));
    match wb.state() {
        WriteBehindState::Scheduled { pending, .. } => {
            assert_eq!(pending.get(&"purge".to_string()), None);
            assert_eq!(pending.get(&"keep".to_string()).map(String::as_str), Some("1"));
        }
        other => panic!("kỳ vọng Scheduled, nhận {other:?}"),
    }
}
```

</details>

---

### Bài 4 — `Attempt` chống phản hồi cũ & Khôi phục `Undo` trong `PromptQueue`

Viết hàm `pub fn exercise_prompt_queue_stale_attempt_and_undo_doubt()`:
1. Khởi tạo `PromptQueue` với một dòng `QueueRow { id: "p1", text: "deploy", files: 1, pending: false }`.
2. Gửi `QueueEvent::UndoRequested` với `shell: false`, thu về `attempt`. Chứng minh gửi `QueueEvent::Succeeded { attempt: Attempt(attempt.0 + 7), now: 5.0 }` trả `Vec` rỗng và giữ nguyên trạng thái bận (`q.busy()`).
3. Gửi `QueueEvent::Failed` đúng `attempt`, kiểm tra `q.doubted() == Some("p1")`.
4. Gửi `QueueEvent::Synced { ids: vec![], delivered: false, show: None }` và chứng minh hàng đợi trả `vec![QueueEffect::Merge { text: "deploy".into(), files: vec!["deploy.log".into()] }]` đồng thời xóa trạng thái `doubt`.

<details><summary>Gợi ý</summary>

Nhớ truyền cùng một danh sách `&items` cho cả tham số `rows` và `base_rows` khi hàng chưa bị ẩn. Ở bước `Synced`, mảng `ids` là rỗng biểu thị dòng `p1` đã biến mất ở máy chủ.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_prompt_queue_stale_attempt_and_undo_doubt() {
    let mut q = PromptQueue::new();
    let items = vec![QueueRow {
        id: "p1".to_string(),
        text: "deploy".to_string(),
        files: 1,
        pending: false,
    }];
    let start = q.step(
        QueueEvent::UndoRequested {
            id: "p1".to_string(),
            text: "deploy".to_string(),
            files: vec!["deploy.log".to_string()],
            shell: false,
            now: 1.0,
        },
        &items,
        &items,
    );
    let attempt = match &start[0] {
        QueueEffect::Run { attempt, .. } => *attempt,
        other => panic!("kỳ vọng Run, nhận {other:?}"),
    };

    assert!(
        q.step(
            QueueEvent::Succeeded {
                attempt: Attempt(attempt.0 + 7),
                now: 5.0
            },
            &items,
            &items
        )
        .is_empty()
    );
    assert!(q.busy());

    let _ = q.step(
        QueueEvent::Failed {
            attempt,
            hidden: vec![],
            why: Some("timeout".to_string()),
            now: 6.0,
        },
        &items,
        &items,
    );
    assert_eq!(q.doubted(), Some("p1"));

    let recovered = q.step(
        QueueEvent::Synced {
            ids: vec![],
            delivered: false,
            show: None,
        },
        &[],
        &[],
    );
    assert_eq!(
        recovered,
        vec![QueueEffect::Merge {
            text: "deploy".to_string(),
            files: vec!["deploy.log".to_string()]
        }]
    );
    assert_eq!(q.doubted(), None);
}
```

</details>

---

### Bài 5 — Catamorphism `fold_outline`, `ContractSpec` & Monoid `CommandRegistry`

Viết hàm `pub fn exercise_rune_parts_catamorphism_and_contract_monoid()`:
1. Kiểm tra `check_outline` trên `"box\n  buton OK\n  say kit: xong\n    text sai"` phát hiện cả gợi ý sửa tên ``did you mean `button`?`` lẫn thông báo `` `say` takes only `tools` under it``.
2. Phân tích một outline hợp lệ rồi chứng minh `fold_outline(&nodes, &SemanticHtmlAlgebra) == to_html(&nodes)` và `fold_outline(&nodes, &AnsiBoxAlgebra { styled_ansi: false })` chứa đường khung `"┌─ box"`.
3. Kiểm tra `ContractSpec::opencode_v1_19().check_compat` trả đủ 3 biến thể `Compat::TooOld` (`0.5`), `Compat::Compatible` (`1.10`), `Compat::TooNew` (`1.25`).
4. Tạo hai `CommandRegistry<u32>` rời rạc (`slot 20` Rust feature và `slot 5` script plugin), chứng minh `merge` với `CommandRegistry::empty()` giữ nguyên thứ tự và kết quả hợp nhất có `ordered_ids() == vec!["plugin.five", "rust.twenty"]`.

<details><summary>Gợi ý</summary>

Với `CommandRegistry<u32>`, viết một hàm trợ giúp `fn touch_state(_: &mut u32) {}` bên trong hàm bài tập để truyền vào `CommandEntry::new`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_rune_parts_catamorphism_and_contract_monoid() {
    let bad = "box\n  buton OK\n  say kit: xong\n    text sai";
    let issues = check_outline(bad, &BudgetProfile::CARD);
    assert!(issues.iter().any(|i| i.msg.contains("did you mean `button`?")));
    assert!(
        issues
            .iter()
            .any(|i| i.msg.contains("`say` takes only `tools` under it"))
    );

    let good = "box Tổng kết\n  kv Kiểm tra: {done} Xanh\n  say build: xong.\n    tools kernel";
    assert!(check_outline(good, &BudgetProfile::CARD).is_empty());
    let nodes = parse_outline(good);
    assert_eq!(fold_outline(&nodes, &SemanticHtmlAlgebra), to_html(&nodes));
    let preview = fold_outline(
        &nodes,
        &AnsiBoxAlgebra {
            styled_ansi: false,
        },
    )
    .join("\n");
    assert!(preview.contains("┌─ box Tổng kết"));

    let spec = ContractSpec::opencode_v1_19();
    assert_eq!(spec.check_compat(ContractVersion::new(0, 5)), Compat::TooOld);
    assert_eq!(
        spec.check_compat(ContractVersion::new(1, 10)),
        Compat::Compatible
    );
    assert_eq!(spec.check_compat(ContractVersion::new(1, 25)), Compat::TooNew);

    fn touch_state(_: &mut u32) {}
    let mut r_rust = CommandRegistry::<u32>::empty();
    r_rust
        .register(CommandEntry::new(
            OrderSlot::new(20, CommandSource::RustFeature("core"), "rust.twenty"),
            "Twenty",
            touch_state,
        ))
        .expect("đăng ký lệnh Rust");
    let mut r_plugin = CommandRegistry::<u32>::empty();
    r_plugin
        .register(CommandEntry::new(
            OrderSlot::new(
                5,
                CommandSource::ScriptPlugin("sample".to_string()),
                "plugin.five",
            ),
            "Five",
            touch_state,
        ))
        .expect("đăng ký lệnh plugin");

    let empty = CommandRegistry::<u32>::empty();
    let merged = r_rust.merge(&r_plugin).expect("merge hợp lệ");
    assert_eq!(
        merged.merge(&empty).expect("identity").ordered_ids(),
        vec!["plugin.five", "rust.twenty"]
    );
}
```

</details>

---

## 10. Tóm tắt, Checklist áp dụng & Liên kết

- **Tách rời không `unsafe`:** `Slot<T>` (`AtomicUsize` + `PhantomData<fn(T) -> T>`) và `Tracked<T>` (`Cell<u64>`) loại bỏ God-object lẫn split-borrow mà vẫn giữ 0 dòng `unsafe`.
- **Kiểm chứng lúc build:** `KernelBuilder<S, Unbuilt>` và `OverlayDispatcher<S>` cùng dùng thuật toán Kahn `topo_sort_graph` trên `BTreeSet` để bắt chu trình, thiếu phụ thuộc và cạnh ngược pha ngay khi khởi động.
- **Lõi thuần hàm chống trễ & hồi sinh:** `Seq`/`Attempt` dẹp mọi phản hồi cũ trên `PromptQueue`; `WriteBehind` quét `Drop` ở cả `in_flight` lẫn `queued` với backoff trần `64x`.
- **Giao diện sinh & Hợp đồng trước:** `mini-rune-parts` ép ngân sách trước khi gấp AST ra nhiều đích bằng `fold_outline`; `ContractSpec` + `CommandRegistry` Monoid hợp nhất plugin và Rust một cách tất định.

### Checklist khi thiết kế Client Shell bằng Rust 2024 + FP

- [ ] Giữ `#![forbid(unsafe_code)]` ở lõi hạt nhân và các máy trạng thái; tránh `Rc`/`RefCell` toàn cục nhờ `Slot<T>` + `Arc<Schedule<S>>`.
- [ ] Biểu diễn mọi bất biến ngăn xếp/vòng đời bằng ADT đóng (`Empty | Active`, `Idle | Editing | Mutating | EditingWhileMutating`) và Typestate (`Unbuilt`).
- [ ] Đóng dấu `Attempt(u64)` đơn điệu cho mọi tác vụ bất đồng bộ và kiểm chứng quy tắc không hồi sinh khi có lệnh hủy `Drop`.
- [ ] Gắn ngân sách tĩnh (`BudgetProfile`) và Catamorphism cho mọi DSL UI do mô hình AI sinh ra trước khi kết xuất.
- [ ] Xác minh replay tất định qua bộ chạy headless (`DriveRunner`) dùng đồng hồ ảo trước khi kết nối bề mặt đồ họa thật.

### Nguồn tham khảo kiến trúc

- [anomalyco/opencode-rune](https://github.com/anomalyco/opencode-rune) (commit `7939c5a66431cc79db94c6ac9cd72071d1ff28d9`): kiến trúc `opencode-kernel`, `opencode-runtime`, `opencode-storage`, `rune-parts`, `opencode-plugin-spec`, `rune-drive`.
- [anomalyco/rune](https://github.com/anomalyco/rune) (rev `cd14bcba7d5c1778177d0c47c832605f2da0db1e`): nền tảng GPU UI và `Tracked`/`machine`. *(Phân biệt với [Rune-kit/rune](https://github.com/Rune-kit/rune) — một bộ kỹ năng JS độc lập không liên quan.)*

Chương trước: [Chương 114 — Xây Dựng Oh-My-OpenCode Từ Đầu](chuong_114.md) · Chương tiếp theo: [Chương 116 — Xây Dựng Pi Từ Đầu](chuong_116.md). Tiếp tục theo [ROADMAP](ROADMAP.md).
