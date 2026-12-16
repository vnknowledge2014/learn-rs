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

1. Dựng kho phản ứng không `unsafe` gồm `Slot<T>`, `Tracked<T>`, `ReadTracker` theo dõi `presence`, `get_two_mut` dùng `split_at_mut` và `Memo<T>`.
2. Cài đặt thuật toán Kahn `topo_sort_graph` trên `BTreeSet` và Typestate `KernelBuilder<S, Unbuilt>` chạy 4 pha qua `Arc<Schedule<S>>`.
3. Xây dựng `OverlayStack` (`Empty | Active`) bảo toàn rào cản Escape, trả tiêu điểm khi `ClearKind`, đồng bộ cùng `OverlayDispatcher`.
4. Dùng thẻ đơn điệu `Seq`/`Attempt` loại phản hồi quá hạn trong `PromptQueue` 4 trạng thái và hồi phục `Undo` qua `doubt`.
5. Cài đặt máy bền vững `WriteBehind<K, V>` chứng minh luật `Drop` không hồi sinh và backoff lũy thừa trần `64x`.
6. Xây dựng DSL UI `mini-rune-parts` 18 phần tử với `BudgetProfile` và phép gấp `fold_outline<A>` xuất ANSI lẫn HTML.
7. Thiết kế `ContractSpec`, `CommandRegistry<S>` Monoid trên `OrderSlot`, trait `&dyn *Host` và kiểm thử qua `DriveRunner`.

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

*(Trong `code/ch115/src/main.rs`: Bước 1, dòng 29–628.)*

`Tracked<T>` bọc giá trị cùng `id: u32` và `version: Cell<u64>`. Khi đọc qua `ReadTracker::record`, hệ thống lưu lại cặp `(id, version)`. Thậm chí khi một vùng giao diện gọi `try_get_tracked` lên một khe chưa tồn tại, `StateSlots` vẫn ghi nhận đọc vào ô `presence: Tracked<()>`: ngay khoảnh khắc khe đó được `insert` về sau, `Tracked::touch(&self.presence)` nhảy số và đánh dấu tập đọc bị cũ (`is_stale == true`).

Vết thực thi cơ học của cơ chế phát hiện vắng mặt → hiện diện qua `presence`:

```text
  ReadTracker rỗng         ──try_get_tracked(&SLOT_B)──▶  chưa có entries[idx]
                                                           └─ ghi (presence.id, v=0) vào reads
  slots.insert(&SLOT_B, v) ──entries[idx] = Some(...)──▶  Tracked::touch(&self.presence) (v: 0 -> 1)
  tracker.is_stale(&slots) ──so sánh 1 != 0           ──▶  true (tự làm mới khi khe mới ra đời!)
```

Để sửa đồng thời hai khe phân biệt mà không đụng `unsafe`, `StateSlots::get_two_mut` tính hai chỉ số `ia` và `ib`, loại trường hợp `ia == ib` bằng `Err(SlotError::DuplicateTwoMut { index: ia })`, rồi dùng `self.entries.split_at_mut(...)` tách lát cắt làm hai nửa không giao nhau (tùy `ia < ib` hay `ia > ib` để tách đúng phần tử biên vào nửa phải). Cuối cùng, `Memo<T>` chỉ thực thi closure `compute` khi `cached_version != Some(transcript_version)`, giúp bảng dòng thời gian giữ chi phí `O(1)` giữa các nhịp tick không có tin nhắn mới.

### Bước 2: `topo_sort_graph` (Kahn + `BTreeSet`) & Typestate `KernelBuilder<S, Unbuilt>`

*(Trong `code/ch115/src/main.rs`: Bước 2, dòng 629–1471.)*

Hàm tổng quát `topo_sort_graph(nodes, num_groups)` gom toàn bộ logic kiểm tra đồ thị phụ thuộc một lần cho cả lịch trình 4 pha lẫn 3 đồ thị của `OverlayDispatcher`:

```rust
use std::collections::BTreeSet;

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

Khi `KernelBuilder<S, Unbuilt>::build()` chạy, nó ánh xạ từng `(Phase, stage_name)` sang chỉ số nhóm `group_rank` tăng dần từ `Ingest` → `Derive` → `React` → `Persist`, rồi đưa toàn bộ hệ thống vào `topo_sort_graph` để kiểm tra 5 điều kiện lỗi ngay trước tick đầu tiên:
1. Trùng tên `Stage` (`DuplicateStage`) hoặc `System` trỏ công đoạn chưa khai báo (`UndeclaredStage`).
2. Trùng tên `System` (`TopoError::DuplicateNode`).
3. Tự phụ thuộc chính mình (`TopoError::SelfDependency`) hoặc phụ thuộc hệ thống không tồn tại (`TopoError::MissingDependency`).
4. Cạnh `.after(...)` trỏ ngược tới công đoạn hoặc pha chạy sau (`TopoError::BackwardDependency`), ví dụ hệ thống ở `Phase::Ingest` đòi chạy sau hệ thống ở `Phase::React`.
5. Chu trình nhiều nút trong cùng một `(Phase, Stage)` (`TopoError::Cycle`).

Nhờ đóng gói lịch trình đã kiểm chứng vào `Arc<Schedule<S>>` trong `LifecycleScheduler<S>`, vòng lặp frame trên `AppState` chỉ cần một dòng (nhân bản bộ đếm tham chiếu `O(1)`, dứt điểm xung đột mượn `&self.scheduler` và `&mut self`):

```text
let sched = self.scheduler.clone(); // tăng refcount O(1), không mượn `self`
sched.run_all(self, now_ms)         // tự do truyền `&mut self` vào mọi SystemFn!
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba câu hỏi nền tảng về `StateSlots`, `topo_sort_graph` và `KernelBuilder`:
1. Vì sao `Slot<T>` dùng `PhantomData<fn(T) -> T>` thay vì `PhantomData<T>` khi khai báo `static UI_SLOT: Slot<Rc<RefCell<u32>>> = Slot::new();`, và `tracker.is_stale(&slots)` trả về giá trị gì ngay sau `try_get_tracked(&SLOT_B)` rồi ngay sau `slots.insert(&SLOT_B, ...)`?
2. Trong `KernelBuilder<S, Unbuilt>::build()`, nếu hệ thống `"sys.early"` đặt ở `Phase::Ingest` gọi `.after("sys.late")` với `"sys.late"` nằm ở `Phase::React`, hàm `topo_sort_graph` báo lỗi biến thể nào, và vì sao?
3. Nếu bỏ qua bước `.clone()` trên `Arc<Schedule<S>>` và viết `self.scheduler.run_all(self, now_ms)` trực tiếp trong `AppState::tick(&mut self, ...)`, trình biên dịch Rust sẽ từ chối với lỗi mượn nào?

- **Phân tích:**
  1. Nếu dùng `PhantomData<T>`, Rust suy diễn `Slot<T>` chỉ `Sync` khi `T: Sync` — khiến `static` chứa `Rc<RefCell<_>>` thất bại ngay lúc biên dịch (`E0277`), đồng thời `T` sẽ bị hiệp biến. `PhantomData<fn(T) -> T>` vừa ép bất biến theo `T`, vừa luôn `Send + Sync` vì con trỏ hàm bất biến và không sở hữu giá trị `T`. Với `try_get_tracked(&SLOT_B)` khi khe chưa tồn tại, `ReadTracker` ghi `(presence_id, v0)` nên `is_stale == false`; ngay khi `slots.insert(&SLOT_B, ...)` cấp phát khe mới, `Tracked::touch(&self.presence)` tăng lên `v0 + 1`, khiến `is_stale(&slots)` lập tức thành `true`.
  2. Hệ thống ở `Phase::Ingest` có `node_rank` nhỏ hơn `dep_rank` của `Phase::React` (`dep_rank > node.group_rank`), nên `topo_sort_graph` chặn ngay bằng `Err(TopoError::BackwardDependency { node: "sys.early", dep: "sys.late", .. })` bọc trong `KernelBuildError::Topo(...)`. Quy tắc này bảo đảm phụ thuộc không bao giờ kéo ngược dòng dữ liệu 4 pha.
  3. Biểu thức `self.scheduler` giữ một mượn bất biến (`&self.scheduler`) xuyên suốt lời gọi `run_all`, trong khi tham số đầu tiên lại đòi truyền `&mut self` (bao phủ cả trường `scheduler` bên trong `AppState`), gây lỗi **`E0502`** (*cannot borrow `*self` as mutable because it is also borrowed as immutable*). Nhân bản `Arc<Schedule<S>>` tách rời vòng đời của lịch trình khỏi `self` chỉ bằng một phép tăng atomic refcount.
</details>

### Bước 3: Máy trạng thái `OverlayStack` & `OverlayDispatcher` sắp xếp Kahn

*(Trong `code/ch115/src/main.rs`: Bước 3, dòng 1472–2317.)*

`OverlayStack::step` xử lý 4 sự kiện trên `OverlayState::{Empty, Active(Vec<OverlayEntry>)}`:
- `Push(entry)`: loại bản cũ cùng `id` (nếu có) rồi đẩy lên đỉnh để tránh nhân đôi hộp thoại.
- `Escape`: kiểm tra lớp đỉnh `entries.last()`. Nếu `dismiss_on_escape == false`, hàm trả ngay `vec![OverlayEffect::Blocked { id }]` và **không** xuyên xuống các lớp bên dưới. Ngược lại, nó bật lớp đỉnh ra và phát `OverlayEffect::Dismissed { id, restore_focus }`.
- `Close(id)` và `ClearKind(kind)`: gỡ bỏ các lớp tương ứng; riêng `ClearKind` đảo chiều danh sách hiệu ứng (`effects.reverse()`) để lớp nằm trên cùng trả lại tiêu điểm trước lớp nằm dưới, đồng thời tự lật `Active` về `Empty` nếu không còn lớp nào.

```text
  Empty ──Push(popover, focus="editor")──▶ Active([popover])
        ──Push(confirm, esc=false)      ──▶ Active([popover, confirm])
        ──Escape                        ──▶ Blocked("confirm") [ngăn xếp giữ nguyên!]
        ──ClearKind(Popover)            ──▶ Active([confirm]) + Dismissed("popover", "editor")
        ──Close("confirm")              ──▶ Empty             + Dismissed("confirm", None)
```

`OverlayDispatcher<S>` tận dụng lại chính `topo_sort_graph` cho 3 chiều độc lập: 10 tầng vẽ (`SURFACE_POPOVER` đến `TOAST`), 4 dải phím (`POPUP`, `MODAL`, `MID`, `LOW`) với `tie_priority = usize::MAX - 1 - r` ưu tiên tầng thị giác cao hơn chạy trước trong cùng dải phím, và 4 dải Escape trang (`CHROME`, `SESSION_ACTION`, `PAGE_POPOVER`, `FALLBACK`).

### Bước 4: `Seq`/`Attempt` & Máy 4 trạng thái `PromptQueue`

*(Trong `code/ch115/src/main.rs`: Bước 4, dòng 2318–3445.)*

Khi người dùng nhấn sửa một lời nhắc trong hàng đợi (`EditStart`), `PromptQueue` cất bản nháp hiện hành vào `edit.stash` rồi phát `QueueEffect::Load`. Nếu người dùng tiếp tục bấm gửi ngay (`Steer`) hoặc xóa (`Remove`) một dòng khác trong lúc khung soạn thảo vẫn đang mở, máy chuyển từ `Editing` sang `EditingWhileMutating`:
- Các dòng bị `Steer`/`Remove` ẩn ngay khỏi `PromptQueue::rows()` (lạc quan) và sau khi máy chủ xác nhận sẽ nằm trong danh sách bia mộ `gone` tối đa `GONE_SECS = 30.0` giây cho tới khi sự kiện `Synced` đuổi kịp.
- Nếu phản hồi `Succeeded`/`Failed` mang thẻ `Attempt` cũ hơn `active.attempt`, nó bị bỏ qua không dấu vết.
- Nếu một thao tác `Edit` hoặc `Reorder` thành công và thay thế ID các dòng sau nó (`moved`), `PromptQueue::advance` tự động ánh xạ lại ID đích của toàn bộ các thao tác `pending` đang chờ phía sau (và `PromptQueue::origin` truy ngược được ID gốc qua chuỗi thay thế).
- Nếu thao tác `Undo` bị lỗi mạng (`Failed`), hàng đợi ghi `doubt = Some(Undone { ..., expiry: now + UNDO_DOUBT_SECS })`: ở lần `Synced` tiếp theo, nếu ID đó biến mất khỏi hàng đợi mà `delivered == false` (tức máy chủ thực sự đã hủy lời nhắc trước khi mất kết nối), máy tự động phát `QueueEffect::Merge` để trả nguyên văn lời nhắc đó về khung soạn thảo cho người dùng.

```text
  Idle ──EditStart(stash)──▶ Editing ──Steer/Remove(Attempt(k))──▶ EditingWhileMutating
   ▲                            │                                          │
   │                         EditConfirm                            Succeeded(Attempt(k))
   │                            ▼                                          ▼
   └────Synced/Idle─────── Mutating ◀─────── EditCancel / Leave ───────────┘
                           (lọc mọi gói tin có Attempt != active.attempt)
```

### Bước 5: Máy bền vững `WriteBehind<K, V>` & Luật `Drop` không hồi sinh

*(Trong `code/ch115/src/main.rs`: Bước 5, dòng 3446–3859.)*

`WriteBehind` thay `IndexMap` bằng `OrderedMap<K, V>` thuần `std` giữ nguyên thứ tự chèn tất định:

```text
  Idle ──Set(k,v)──▶ Scheduled { pending, Attempt(1), failures=0 } ──▶ ArmTimer(delay_ms)
                           │
                     TimerFired / FlushRequested
                           ▼
                     Flushing { in_flight, queued: empty, Attempt(2) }
                       ├─ Set(k, v_new) ──▶ ghi vào `queued` (hoặc RejectClosed nếu closing)
                       ├─ Drop(pred)    ──▶ lọc CẢ `in_flight` LẪN `queued`!
                       └─ WriteFailed   ──▶ in_flight.extend_from(queued) (queued thắng!)
                                            ├─ rỗng    ──▶ Idle (không retry)
                                            └─ còn key ──▶ Scheduled(failures + 1, delay * 2^min(f,6))
```

1. Từ `Idle`, nhận `Set` → cấp `Attempt`, sang `Scheduled` và phát `ArmTimer { delay_ms }`.
2. Nhận `TimerFired { attempt }` khớp (hoặc `FlushRequested`) → chuyển `pending` sang `in_flight`, tạo `queued` rỗng, sang `Flushing` và phát `[CancelTimer, WriteBatch]`.
3. Khi đang ở `Flushing`:
   - `Set { key, value }` mới được ghi vào `queued` (hoặc nhận `RejectClosed` nếu `closing == true`).
   - `Drop(predicate)` **quét đồng thời cả `in_flight` lẫn `queued`**.
   - Nếu `WriteFailed` quay về với `Attempt` khớp: `pending` mới được gộp bằng `in_flight.extend_from(queued)` — vì thế **mọi khóa mới ghi trong `queued` thắng bản cũ trong `in_flight`**, và **mọi khóa đã bị `Drop` đều không còn trong cả hai bộ đệm nên tuyệt đối không thể hồi sinh**. Nếu `pending` rỗng sau khi gộp, máy về thẳng `Idle` mà không đặt lịch thử lại vô ích.
   - Độ trễ thử lại tăng gấp đôi mỗi lần lỗi và bị chặn trần tại `MAX_RETRY_EXPONENT = 6` (`delay_ms * (1u64 << failures.min(6))`, tương đương `64x`).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Theo dấu tuần tự ba kịch bản trên `OverlayStack`, `PromptQueue` và `WriteBehind`:
1. Bắt đầu từ `OverlayStack::new()`, lần lượt gửi: `Push(popover, dismiss_on_escape=true, return_focus="editor")`, `Push(dialog, dismiss_on_escape=false)`, `Escape`, `ClearKind(OverlayKind::Popover)`, và `Close("dialog")`. Ở mỗi bước, trạng thái `OverlayState` và danh sách `OverlayEffect` phát ra là gì?
2. Trên `PromptQueue`, người dùng đang mở sửa `"q1"` (`EditStart`), bấm gửi `"q2"` (`Steer` sinh `Attempt(1)`). Nếu ngay lúc đó nhận `Succeeded { attempt: Attempt(42), now: 2.0 }` thì trạng thái hàng đợi có đổi không? Khi chuyển sang `UndoRequested` bị `Failed` ở `t = 5.0` rồi nhận `Synced { ids: [], delivered: false }` ở `t = 6.0`, hiệu ứng gì được phát ra?
3. Với `WriteBehind::new(10)`: gửi `Set("a", "1")`, `Set("b", "1")`, `FlushRequested`, giữa chừng gửi `Set("a", "2")` và `Drop(|k, _| k == "b")`, rồi phát `WriteFailed` đúng `attempt`. Nội dung `pending` sau lần thất bại thứ nhất và chuỗi `delay_ms` sau 7 lần thất bại liên tiếp là bao nhiêu?

- **Phân tích:**
  1. `Push(popover)` → `Active([popover])` (`[]`); `Push(dialog)` → `Active([popover, dialog])` (`[]`); `Escape` kiểm tra đỉnh là `dialog` (`dismiss_on_escape == false`) nên trả `[Blocked { id: "dialog" }]` và giữ nguyên cả hai lớp; `ClearKind(Popover)` gỡ `popover`, giữ lại `Active([dialog])` và phát `[Dismissed { id: "popover", restore_focus: Some("editor") }]`; cuối cùng `Close("dialog")` làm vector trống nên tự chuyển về `OverlayState::Empty` kèm `[Dismissed { id: "dialog", restore_focus: None }]`.
  2. Gói `Succeeded { attempt: Attempt(42) }` lệch với `active.attempt` (`Attempt(1)`), nên `PromptQueue` bỏ qua hoàn toàn (`[]`) và vẫn ở `EditingWhileMutating`. Với `UndoRequested` → `Failed`, `PromptQueue` đặt `doubt = Some(Undone { id: "q1", .. })`; ở lần `Synced { ids: [], delivered: false }`, vì `"q1"` không còn trong `ids` và `delivered == false` (nghĩa là lệnh hủy đã thành công ở máy chủ trước khi mất kết nối), máy xóa `doubt` và phát `[QueueEffect::Merge { text, files }]` để trả nội dung về khung soạn thảo.
  3. Khi `WriteFailed` về ở `Flushing`, `Drop` đã xóa `"b"` khỏi cả `in_flight` lẫn `queued` nên `"b"` không hồi sinh; `in_flight.extend_from(queued)` ghi đè `"a"` thành `"2"`, cho `pending = [("a", "2")]`. Chuỗi `delay_ms` qua 7 lần thất bại liên tiếp (`failures = 0..=6`) với trần `MAX_RETRY_EXPONENT = 6` là `10, 20, 40, 80, 160, 320, 640` ms (và giữ nguyên trần `640` ms = `64x` cho mọi lần lỗi tiếp theo).
</details>

### Bước 6: `mini-rune-parts` — Parser 18 thành phần, `BudgetProfile` & Catamorphism `fold_outline`

*(Trong `code/ch115/src/main.rs`: Bước 6, dòng 3860–4854.)*

Thay vì để LLM tự sinh mã CSS/DOM dễ vỡ giao diện, `mini-rune-parts` cung cấp một ngữ pháp thụt lề 2 dấu cách với 18 phần tử trong `CATALOG`. Bộ phân tích `parse_outline` không bao giờ panic ngay cả khi văn bản đang stream dở (`parse_note(src, true)`). Trước khi hiển thị, `check_outline(&src, &BudgetProfile::CARD)` phát hiện và gợi ý sửa trực tiếp cho tác tử:
- Thụt lề bằng tab hoặc số lẻ dấu cách.
- Tên thành phần sai chính tả (`buton` → `did you mean 'button'?` qua khoảng cách Levenshtein + bảng bí danh trong `unknown_part_msg`).
- `say` chứa phần tử con khác `tools` (`Kids::Only(&["tools"])`), hoặc thành phần lá (`Kids::None`) chứa con bên dưới.
- Vượt trần độ sâu khung (`depth = 3` trên `CARD`), số dòng (`nodes = 60`), số từ mỗi dòng (`leaf_words = 22`) hay tổng số từ (`words = Some(150)`).

Sau khi qua kiểm tra, phép gấp tổng quát `fold_outline<A>(nodes, &impl OutlineAlgebra<A>)` duyệt cây AST đúng một lần (F-Algebra gồm `fold_node` và `combine_roots`) và biến đổi qua hai đại số đích độc lập: `AnsiBoxAlgebra` (khung vẽ hộp Unicode + màu sắc ANSI `Tone`, dùng `strip_ansi_len` để căn lề cột không bị lệch vì chuỗi `\x1b[...m`) và `SemanticHtmlAlgebra` (xuất HTML chuẩn lớp `rp-*` có `html_escape` an toàn).

### Bước 7: `ContractSpec`, `CommandRegistry<S>` Monoid & `*Host` an toàn đối tượng

*(Trong `code/ch115/src/main.rs`: Bước 7, dòng 4855–5455.)*

`ContractSpec::opencode_v1_19()` mô tả hợp đồng phiên bản `1.19` (`min_supported = 1.0`) gồm 9 token ngữ nghĩa có `since`/`fallback`, 8 dịch vụ máy chủ và 5 loại `ContributionKind`. Hàm `check_compat` phân định rõ `Compat::TooOld` (`target.major < min_supported.major`), `Compat::Compatible` (cùng major và `minor <= host.minor`) và `Compat::TooNew`. Khi thẩm định `PluginManifest`, `validate_manifest` kiểm tra thêm `t.since <= manifest.contract` và `s.since <= manifest.contract` để chặn plugin khai báo phiên bản `1.10` nhưng đòi dùng token ra mắt ở `1.15` (`markdown-code`).

Ở tầng lệnh shell, `CommandRegistry<S>` đóng vai trò một **Vị nhóm (Monoid) có thứ tự** trên `OrderSlot { order, source, id }`: phần tử đơn vị `CommandRegistry::empty()` và phép kết hợp `merge` giữ tổng thứ tự `(order, id, source)` bất biến trước thứ tự ghép giữa các lệnh Rust và các lệnh từ script plugin, đồng thời từ chối mọi xung đột `DuplicateId` hoặc `DuplicateOrderSlot`. Trong khi đó, các feature đọc ghi trạng thái shell thông qua các trait `&dyn AppEnv`, `&mut dyn AppFeedback`, `&mut dyn AppOverlays` và `McpHost: AppEnv + AppFeedback + AppOverlays` để giữ chi phí đơn hình hóa ở binary chính bằng `0`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Kiểm tra nhanh ba thiết kế then chốt của `mini-rune-parts`, `ContractSpec` và `CommandRegistry`:
1. Vì sao `check_outline` cho phép `"say agent: ok\n  tools kernel"` nhưng lại báo lỗi cho `"say agent: ok\n  text extra"`, và trong `AnsiBoxAlgebra { styled_ansi: true }`, hàm `strip_ansi_len` giải quyết vấn đề gì khi vẽ viền hộp `┌─ ... ─┐`?
2. Với `ContractSpec::opencode_v1_19()`, kết quả của `validate_manifest` ra sao khi một plugin khai báo `contract = 1.10` và yêu cầu token `"markdown-code"` (`since: 1.15, fallback: Some("text-interactive")`), so với khi đổi sang `contract = 1.15`?
3. Nếu bỏ kiểm tra `DuplicateOrderSlot` trong `CommandRegistry::register` hoặc đổi `&dyn McpHost` sang tham số generic `<H: McpHost>` ở mọi hàm tính năng, hậu quả kiến trúc nào xảy ra?

- **Phân tích:**
  1. Trong `CATALOG`, `"say"` là mục duy nhất mang quy tắc `Kids::Only(&["tools"])`, nên mọi nhánh con khác `"tools"` đều bị `check_walk` gắn lỗi `` `say` takes only `tools` under it ``. Khi `styled_ansi: true`, chuỗi dòng có thêm mã thoát màu dạng `\x1b[32m...\x1b[0m` chiếm thêm byte/ký tự nhưng hiển thị trên màn hình bằng `0` cột; `strip_ansi_len` bỏ qua đoạn ESC–`m` để tính đúng bề rộng hiển thị thực khi đệm khoảng trắng trước `│`.
  2. Dù `1.10` đạt `Compat::Compatible` với máy chủ `1.19`, `validate_manifest` kiểm tra điều kiện `t.since <= manifest.contract`; vì `1.15 > 1.10`, nó trả `Err(ContractError::UnknownToken { token: "markdown-code", .. })` (buộc plugin `1.10` dùng token tương thích cũ hoặc `fallback` `"text-interactive"`). Nâng `contract` lên `1.15` thỏa mãn `1.15 <= 1.15` và vượt qua kiểm chứng.
  3. Nếu cho phép trùng `OrderSlot.order` giữa hai tính năng, phép gộp lệnh phụ thuộc vào tên `id` hoặc thứ tự nạp khi xuất hiện khe bằng nhau — làm mất tính tường minh của vị trí trên bảng lệnh. Còn nếu dùng `<H: McpHost>` thay cho `&dyn McpHost`, toàn bộ 25+ feature sẽ bị trình biên dịch nhân bản mã máy (monomorphization bloat) theo kiểu shell cụ thể `AppState`, làm phình kích thước binary và thời gian biên dịch.
</details>

### Bước 8: Chạy trình giả lập Headless `DriveRunner` (`cargo run`)

*(Trong `code/ch115/src/main.rs`: Bước 8, dòng 5456–6433; kiểm thử dòng 6435–7801.)*

Khi chạy thử trực tiếp kịch bản end-to-end tích hợp cả 8 bước qua `DriveRunner` và `VirtualClock` (trong workspace Cargo hoặc biên dịch đơn lẻ bằng `rustc --edition 2024`):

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

## 7. Đối chiếu liên ngôn ngữ, kiến trúc & chuẩn mực *Effective Rust*

Việc tái tạo hạt nhân ứng dụng khách `anomalyco/opencode-rune` từ hệ sinh thái JS/WebGPU sang Rust 2024 thuần `std` bộc lộ rõ sự đánh đổi giữa tốc độ phát triển động và các chứng minh an toàn lúc biên dịch:

### 7.1. Bảng đối chiếu liên ngôn ngữ & kiến trúc

| Khía cạnh thiết kế | `C / C++` | `TypeScript / Electron / JS VM` | `Go` | `Rust 2024` (`ch115` thuần `std`) |
|---|---|---|---|---|
| **Kho trạng thái đa kiểu** | Con trỏ `void*` ép kiểu thủ công (`reinterpret_cast`), dễ rò rỉ hoặc sai kiểu lúc chạy | `Map<string, any>` / object động; linh hoạt nhưng thiếu kiểm tra kiểu tĩnh khi mở rộng khe | `map[string]any` + type assertion; dễ panic nếu ép sai kiểu hoặc quên khóa `sync.Mutex` | `Slot<T>` (`AtomicUsize` + `PhantomData<fn(T) -> T>`) + `StateSlots::get_two_mut` via `split_at_mut`, `0` dòng `unsafe` |
| **Lập lịch đa pha & tránh khóa chéo** | Mảng callback + mutex lồng nhau dễ deadlock hoặc chạy sai pha nếu đăng ký đổi thứ tự | Event loop đơn luồng + `Promise`/listener dễ trôi thứ tự khi 30 module cùng đăng ký | Goroutine + channel; `map` duyệt ngẫu nhiên nên thứ tự hook không tất định | `KernelBuilder<S, Unbuilt>` + `topo_sort_graph` trên `BTreeSet`; bọc `Arc<Schedule<S>>` trị dứt điểm xung đột `&mut S` |
| **Lớp phủ & Hàng đợi bất đồng bộ** | Con trỏ tới nút đang xóa hoặc callback trễ ghi đè biến toàn cục gây UAF | Thư viện UI quản lý bằng cờ boolean lồng nhau; dễ sót rào cản Escape hoặc bị phản hồi mạng cũ đè | Dùng `context.WithCancel`, dễ sót điều kiện đua giữa timer và kết quả mạng cũ | `OverlayState::{Empty, Active}` + `Seq`/`Attempt` đơn điệu + `WriteBehind` quét `Drop` cả `in_flight` lẫn `queued` |
| **DSL UI sinh & Hợp đồng plugin** | Chuỗi/HTML dựng tay dễ XSS và không có kiểm tra ngân sách trước khi vẽ | React JSX / DOM tự do; LLM dễ làm tràn thẻ hoặc sai tên component | `html/template` hoặc struct cứng, khó vừa xuất ANSI terminal vừa xuất HTML từ một AST | `mini-rune-parts` 18 phần tử + `BudgetProfile` + Catamorphism `fold_outline<A>` (`AnsiBox` + `HTML`) + `ContractSpec` |
| **Kết nối tính năng với Shell** | Vtable C thủ công dễ lệch ABI; `std::function` cấp phát heap | Duck typing / interface JS; plugin sai chữ ký chỉ nổ lúc gọi | Interface ngầm định; tốt nhưng thiếu liên kết tổng hợp `CommandRegistry` kiểu Monoid | `&dyn AppEnv` / `&dyn McpHost` object-safe (`0` monomorphization bloat) + `CommandRegistry<S>` Monoid trên `OrderSlot` |

### 7.2. Hộp đối mẫu (`❌`) vs chuẩn mực Rust 2024 (*Effective Rust*, `✅`)

Năm cặp đối mẫu dưới đây tổng hợp những bẫy tư duy phổ biến nhất khi thiết kế Client Shell bằng Rust 2024:

**1. `PhantomData<T>` vs `PhantomData<fn(T) -> T>` trên tay cầm `Slot<T>` tĩnh:**

```rust,ignore
// ❌ ĐỐI MẪU: `PhantomData<T>` truyền `Send`/`Sync` từ `T` — khai báo `static` cho kiểu UI đơn luồng lập tức lỗi E0277!
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::atomic::AtomicUsize;

struct BadSlot<T>(AtomicUsize, PhantomData<T>);
static LOCAL_UI: BadSlot<Rc<RefCell<u32>>> = BadSlot(AtomicUsize::new(0), PhantomData);
```

```rust
// ✅ CHUẨN MỰC RUST 2024: `PhantomData<fn(T) -> T>` vừa bất biến theo `T`, vừa luôn `Send + Sync`!
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct GoodSlot<T: 'static>(AtomicUsize, PhantomData<fn(T) -> T>);
static LOCAL_UI: GoodSlot<Rc<RefCell<u32>>> = GoodSlot(AtomicUsize::new(0), PhantomData);

fn main() {
    LOCAL_UI.0.store(7, Ordering::Relaxed);
    assert_eq!(LOCAL_UI.0.load(Ordering::Relaxed), 7);
}
```

**2. Mượn `&self.scheduler` trong lúc truyền `&mut self` vs nhân bản `Arc<Schedule<S>>` trong O(1):**

```rust,ignore
// ❌ ĐỐI MẪU: Vừa mượn `&self.scheduler.systems` trong vòng `for`, vừa truyền `&mut self` vào `sys(self)` -> lỗi E0502!
struct BadApp {
    systems: Vec<fn(&mut BadApp)>,
    ticks: u64,
}
impl BadApp {
    fn tick(&mut self) {
        for f in &self.systems {
            f(self);
        }
    }
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Đặt lịch bất biến trong `Arc<Vec<...>>`, `.clone()` tay cầm trước khi gọi `&mut self`
use std::sync::Arc;

struct GoodApp {
    schedule: Arc<Vec<fn(&mut GoodApp)>>,
    ticks: u64,
}
impl GoodApp {
    fn tick(&mut self) {
        let sched = self.schedule.clone();
        for &f in sched.iter() {
            f(self);
        }
    }
}

fn bump(app: &mut GoodApp) {
    app.ticks += 1;
}

fn main() {
    let mut app = GoodApp {
        schedule: Arc::new(vec![bump]),
        ticks: 0,
    };
    app.tick();
    assert_eq!(app.ticks, 1);
}
```

**3. Dùng `#[derive(Clone, Copy)]` trên struct mang con trỏ hàm `fn(&S)` vs cài `Clone`/`Copy` thủ công:**
- ❌ **Đối mẫu**: Gắn `#[derive(Clone, Copy)]` lên `ResolvedRender<S>` hay `SystemEntry<S>` — macro tự chèn điều kiện `where S: Clone + Copy`, khiến `AppState` (chứa `StateSlots` và `PromptQueue` không `Copy`) không thể dựng `OverlayDispatcher<AppState>` (`E0277` / `E0308`).
- ✅ **Chuẩn mực**: Viết `impl<S> Clone` và `impl<S> Copy` thủ công không ràng buộc `S` (như `SystemEntry<S>` và `ResolvedRender<S>` trong `code/ch115/src/main.rs`), vì con trỏ hàm `fn(&S)` luôn `Copy` với mọi `S`.

**4. Dùng `HashMap` trong đồ thị Kahn / bộ đệm ghi đĩa vs `BTreeSet` & `OrderedMap`:**
- ❌ **Đối mẫu**: Lưu danh sách nút sẵn sàng của Kahn hoặc tập bản ghi chờ xả đĩa trong `HashMap`/`HashSet` (hạt giống `RandomState` thay đổi theo mỗi lần chạy tiến trình), khiến thứ tự hệ thống hoặc thứ tự batch ghi đĩa trôi không tái lập.
- ✅ **Chuẩn mực**: Dùng **`BTreeSet<(usize, &'static str)>`** cho `topo_sort_graph` và **`OrderedMap<K, V>`** cho `WriteBehind` để đầu ra trùng nhau từng byte trên mọi hệ điều hành.

**5. Chỉ xóa `pending`/`queued` khi `Drop` và bỏ qua `Attempt` trên phản hồi bất đồng bộ:**
- ❌ **Đối mẫu**: Khi đang `Flushing`, lệnh `Drop` chỉ lọc trong `queued` (bỏ quên `in_flight`), khiến khóa vừa xóa **hồi sinh** trở lại khi `WriteFailed` gộp lô; hoặc `PromptQueue` xử lý mọi `Succeeded`/`Failed` mà không đối chiếu `Attempt`.
- ✅ **Chuẩn mực**: Lọc `Drop` trên **cả `in_flight` lẫn `queued`** trước khi `in_flight.extend_from(queued)`, và đóng dấu `Attempt(u64)` đơn điệu ở mọi biên bất đồng bộ.

---

## 8. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp

Để giữ bài học sạch sẽ và có thể chạy lại từng bit trên mọi hệ điều hành mà không cần phần cứng đồ họa, `code/ch115` cố ý đặt ra các giới hạn sau:
- **Không phụ thuộc GPU / cửa sổ thật:** không dùng `wgpu`, WebGPU hay kết xuất pixel `ui.captureImage`; `DriveRunner` dừng ở mức kiểm chứng cấu trúc ngữ nghĩa `ui.state` và `ui.snapshot`.
- **Không nhúng JS VM:** thay vì nạp động cơ `rune-psychoscript`, Bước 7 mô hình hóa trực tiếp phần hợp đồng tĩnh `ContractSpec` và ghép lệnh `CommandSource::ScriptPlugin` vào `CommandRegistry` Monoid.
- **Không I/O thật:** `WriteBehind` xả lô vào `BTreeMap<String, String>` trong bộ nhớ; mọi thời hạn hết giờ chạy qua sự kiện `Tick` trên `VirtualClock`.

Khi mở rộng lên quy mô production như 65 crates của `anomalyco/opencode-rune`, mỗi thành phần trong bài khớp trực tiếp với các rào chắn kiến trúc của dự án thật (`scripts/arch-check.sh` và `scripts/guardrails.sh`):
1. Khóa phụ thuộc một chiều từ `apps/` → `features/` → `crates/` (cấm tuyệt đối cross-feature dependency).
2. Ép `#![forbid(unsafe_code)]` trên mọi crate tính năng và hạt nhân, chỉ giao tiếp qua trait `&dyn *Host`.
3. Chạy codegen kiểm tra `--check` trên `contract.json` để chống trôi lệch giữa schema plugin JS và decoder Rust.
4. Giới hạn kích thước mỗi tệp nguồn viết tay (`<= 800` dòng trên production workspace) và chặn phình to `struct App` nhờ `StateSlots`.

| Mô-đun `ch115` (`std` thuần) | Crate thay thế ở Production | Tương ứng trong `anomalyco/opencode-rune` |
|---|---|---|
| `StateSlots`, `KernelBuilder`, `OverlayDispatcher` | `opencode-kernel` + `winit` / WebGPU adapter | `crates/opencode-kernel/src/{lib,slots,scheduler,overlay}.rs` |
| `PromptQueue` (`Seq`/`Attempt`) | Máy trạng thái async chạy trên `tokio` / HTTP client | `crates/opencode-runtime/src/machines/queue.rs` |
| `WriteBehind` + `disk_store` | Đĩa thật / SQLite WAL (giữ nguyên máy trạng thái thuần) | `crates/opencode-storage/src/machine/write_behind.rs` |
| `mini-rune-parts` + `fold_outline` | Renderer WebGPU / TUI / HTML card | `crates/rune-parts/src/{catalog,outline,check,html}.rs` |
| `ContractSpec` + `CommandRegistry` | `rune-psychoscript` JS VM + `contract.json` codegen | `crates/opencode-plugin-spec/src/{lib,version,commands,host}.rs` |
| `DriveRunner` + `VirtualClock` | Socket RPC điều khiển headless UI (`OPENCODE_DRIVE`) | `crates/rune-drive/src/{lib,protocol,inspect}.rs` |

---

## 9. Bảng tra cứu lỗi biên dịch `rustc` (`E0xxx`) & bẫy thiết kế

### 9.1. Bảng mã lỗi `rustc` & bẫy thiết kế tiêu biểu

| Triệu chứng / Mã lỗi | Nguyên nhân gốc rễ | Cách sửa chuẩn Rust 2024 |
|---|---|---|
| **`E0277`** (`Slot<LocalUi>` không thỏa `Sync` trong `static`) | Dùng `PhantomData<T>` khiến `Slot<T>` kế thừa ràng buộc `Send`/`Sync` từ `T` | Đổi sang `PhantomData<fn(T) -> T>` — bất biến theo `T` và luôn `Send + Sync` |
| **`E0502` / `E0499`** (khi `Kernel` nằm bên trong `AppState`) | Mượn `&self.scheduler` để chạy hệ thống rồi lại truyền `&mut self` vào chính hệ thống đó | Đặt lịch trình trong `Arc<Schedule<S>>`, `.clone()` tay cầm trong `O(1)` trước khi gọi `run_all(&mut self, now)` |
| **`E0308` / `E0599`** (`Vec<ResolvedRender<S>>` không `Clone`) | Dùng `#[derive(Clone, Copy)]` trên struct chứa con trỏ hàm `fn(&S)` khiến trình biên dịch đòi `S: Clone + Copy` | Tự cài `impl<S> Clone` và `impl<S> Copy` thủ công không đòi ràng buộc lên `S` |
| **`E0382`** (`use of moved value: 'builder'`) | Gọi `builder.build()` (tiêu thụ `KernelBuilder<S, Unbuilt>`) rồi tiếp tục dùng `builder` thêm system | Đăng ký mọi `Feature`, `Stage`, `Overlay` xong mới gọi `.build()` một lần ở cuối pha khởi tạo |
| **`clippy::should_implement_trait` trên `Seq::next`** | Đặt tên method là `pub fn next(&mut self) -> Attempt` trùng tên chuẩn `Iterator::next` | Đổi tên thành `pub fn next_attempt(&mut self) -> Attempt` để rõ nghĩa và sạch Clippy `-D warnings` |
| **Phản hồi mạng đến muộn ghi đè thao tác mới** | State machine chỉ kiểm tra trạng thái hiện tại mà không gắn thẻ định danh thế hệ | Đóng dấu `Attempt(u64)` đơn điệu ở mọi hiệu ứng `Run`/`ArmTimer` và bỏ qua mọi sự kiện lệch `Attempt` |
| **Khóa đã xóa tái xuất hiện sau lỗi ghi đĩa** | Chỉ xóa khóa trong hàng chờ `pending`/`queued` mà quên bộ đệm `in_flight` đang xả | `Drop(predicate)` phải lọc đồng thời cả `in_flight` lẫn `queued` trước khi hợp nhất retry |
| **`clippy::dead_code` trong crate binary** | Khai báo biến thể enum hoặc hàm `pub` nhưng không gọi ở nhánh `main()` | Gắn vào kịch bản `run_demo_scenario` và các trình điều phối để mọi phần API đều hoạt động thật |

### 9.2. Chẩn đoán đa dòng `rustc --edition 2024` & cách sửa chuẩn

Đoạn mã dưới đây tái hiện đồng thời cặp lỗi kinh điển **`E0277`** (khai báo `static` với `PhantomData<T>`) và **`E0502`** (xung đột tách mượn trên `self.sched`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa):
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

struct BadSlot<T>(AtomicUsize, PhantomData<T>);
static LOCAL: BadSlot<Rc<RefCell<u32>>> = BadSlot(AtomicUsize::new(0), PhantomData);

struct Sched<S>(Vec<fn(&mut S)>);
struct App {
    sched: Arc<Sched<App>>,
    val: u32,
}
impl App {
    fn tick_bad(&mut self) {
        for f in &self.sched.0 {
            f(self);
        }
    }
}
```

Đầu ra chẩn đoán thực tế thu được từ `rustc --edition 2024`:

```text
error[E0277]: `Rc<RefCell<u32>>` cannot be shared between threads safely
   --> src/main.rs:8:15
    |
  8 | static LOCAL: BadSlot<Rc<RefCell<u32>>> = BadSlot(AtomicUsize::new(0), ...
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^ `Rc<RefCell<u32>>` cannot be shared between threads safely
    |
    = help: within `BadSlot<Rc<RefCell<u32>>>`, the trait `Sync` is not implemented for `Rc<RefCell<u32>>`
note: required because it appears within the type `PhantomData<Rc<RefCell<u32>>>`
    = note: shared static variables must have a type that implements `Sync`

error[E0502]: cannot borrow `*self` as mutable because it is also borrowed as immutable
  --> src/main.rs:18:13
   |
17 |         for f in &self.sched.0 {
   |                  ------------- immutable borrow occurs here
18 |             f(self);
   |             ^^^^^^^ mutable borrow occurs here
19 |         }
   |         - immutable borrow later used here
```

Cách sửa chuẩn Rust 2024 (đổi sang `PhantomData<fn(T) -> T>` và nhân bản `Arc<Sched<App>>` trước vòng lặp):

```rust
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct GoodSlot<T: 'static>(AtomicUsize, PhantomData<fn(T) -> T>);
static LOCAL: GoodSlot<Rc<RefCell<u32>>> = GoodSlot(AtomicUsize::new(0), PhantomData);

struct Sched<S>(Vec<fn(&mut S)>);
struct App {
    sched: Arc<Sched<App>>,
    val: u32,
}
impl App {
    fn tick_ok(&mut self) {
        let sched = self.sched.clone();
        for &f in &sched.0 {
            f(self);
        }
    }
}

fn inc(app: &mut App) {
    app.val += 1;
}

fn main() {
    LOCAL.0.store(1, Ordering::Relaxed);
    let mut app = App {
        sched: Arc::new(Sched(vec![inc])),
        val: 0,
    };
    app.tick_ok();
    assert_eq!(LOCAL.0.load(Ordering::Relaxed), 1);
    assert_eq!(app.val, 1);
}
```

---

## 10. Bài tập thực hành

Mỗi bài tập dưới đây biên dịch trực tiếp cùng `code/ch115/src/main.rs` dưới `rustc --edition 2024`. Hãy thử tự viết trước khi mở phần kiểm tra.

### Bài 1 — Khe phản ứng `Slot<T>`, `presence` invalidation và `Memo<T>`

Viết hàm `pub fn exercise_reactive_slots_and_memo()`:
1. Khai báo hai `static` riêng trong thân hàm là `EX_SLOT_A: Slot<u32> = Slot::new()` và `EX_SLOT_B: Slot<String> = Slot::new()`.
2. Tạo `StateSlots` mới và `ReadTracker` mới; đọc thử `EX_SLOT_B` bằng `try_get_tracked`, xác nhận trả `None` và chưa stale (`!tracker.is_stale(&slots)`).
3. Chèn `"ready"` vào `EX_SLOT_B` và chứng minh `tracker.is_stale(&slots)` lập tức chuyển sang `true` nhờ `presence`.
4. Chèn `42` vào `EX_SLOT_A`, dùng `get_two_mut(&EX_SLOT_A, &EX_SLOT_B)` cộng thêm `8` vào `EX_SLOT_A`, và chứng minh gọi `get_two_mut(&EX_SLOT_A, &EX_SLOT_A)` trả `Err(SlotError::DuplicateTwoMut { .. })`.
5. Dùng `Memo::new()` với `transcript_version = 10` gọi `get_or_compute` hai lần liên tiếp rồi chuyển sang `11`, xác nhận `computations() == 2` và `hits() == 1`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `slots.try_get_tracked(&EX_SLOT_B, &mut tracker)` để đánh dấu theo dõi `presence` trước khi chèn. Với `Memo`, chỉ tăng tham số phiên bản từ `10` lên `11` ở lần gọi thứ ba để thấy số `hits()` đạt `1`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng các `fn(&mut Vec<&'static str>, u64) -> bool` nhỏ ghi tên mình vào `Vec` và trả `true`. Kiểm tra hàm trả lỗi bằng `matches!(..., Err(KernelBuildError::Topo(TopoError::BackwardDependency { .. })))`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trích `attempt` từ biến thể `WriteBehindEffect::WriteBatch { attempt, .. }` ở phần tử thứ hai của kết quả `FlushRequested`. Dùng `matches!` hoặc `match` trên `wb.state()` để kiểm tra `pending`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Nhớ truyền cùng một danh sách `&items` cho cả tham số `rows` và `base_rows` khi hàng chưa bị ẩn. Ở bước `Synced`, mảng `ids` là rỗng biểu thị dòng `p1` đã biến mất ở máy chủ.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Với `CommandRegistry<u32>`, viết một hàm trợ giúp `fn touch_state(_: &mut u32) {}` bên trong hàm bài tập để truyền vào `CommandEntry::new`.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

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

## 11. Tóm tắt, Checklist áp dụng & Liên kết

- **Tách rời không `unsafe`:** `Slot<T>` (`AtomicUsize` + `PhantomData<fn(T) -> T>`) và `Tracked<T>` (`Cell<u64>`) loại bỏ God-object lẫn split-borrow mà vẫn giữ 0 dòng `unsafe`.
- **Kiểm chứng lúc build:** `KernelBuilder<S, Unbuilt>` và `OverlayDispatcher<S>` cùng dùng thuật toán Kahn `topo_sort_graph` trên `BTreeSet` để bắt chu trình, thiếu phụ thuộc và cạnh ngược pha ngay khi khởi động.
- **Lõi thuần hàm chống trễ & hồi sinh:** `Seq`/`Attempt` dẹp mọi phản hồi cũ trên `PromptQueue`; `WriteBehind` quét `Drop` ở cả `in_flight` lẫn `queued` với backoff trần `64x`.
- **Giao diện sinh & Hợp đồng trước:** `mini-rune-parts` ép ngân sách trước khi gấp AST ra nhiều đích bằng `fold_outline`; `ContractSpec` + `CommandRegistry` Monoid hợp nhất plugin và Rust một cách tất định.

### Checklist khi thiết kế Client Shell bằng Rust 2024 + FP

- [x] Giữ `#![forbid(unsafe_code)]` ở lõi hạt nhân và các máy trạng thái; tránh `Rc`/`RefCell` toàn cục nhờ `Slot<T>` + `Arc<Schedule<S>>`.
- [x] Biểu diễn mọi bất biến ngăn xếp/vòng đời bằng ADT đóng (`Empty | Active`, `Idle | Editing | Mutating | EditingWhileMutating`) và Typestate (`Unbuilt`).
- [x] Đóng dấu `Attempt(u64)` đơn điệu cho mọi tác vụ bất đồng bộ và kiểm chứng quy tắc không hồi sinh khi có lệnh hủy `Drop`.
- [x] Gắn ngân sách tĩnh (`BudgetProfile`) và Catamorphism cho mọi DSL UI do mô hình AI sinh ra trước khi kết xuất.
- [x] Xác minh replay tất định qua bộ chạy headless (`DriveRunner`) dùng đồng hồ ảo trước khi kết nối bề mặt đồ họa thật.
- [x] Hoàn thiện 3/3 điểm kiểm tra tư duy chủ động, bảng đối chiếu liên ngôn ngữ, hộp đối mẫu Effective Rust (`❌` vs `✅`), bảng tra cứu `rustc` (`E0xxx`) và 5/5 bài tập biên dịch sạch.

### Nguồn tham khảo kiến trúc

- [anomalyco/opencode-rune](https://github.com/anomalyco/opencode-rune) (commit `7939c5a66431cc79db94c6ac9cd72071d1ff28d9`): kiến trúc `opencode-kernel`, `opencode-runtime`, `opencode-storage`, `rune-parts`, `opencode-plugin-spec`, `rune-drive`.
- [anomalyco/rune](https://github.com/anomalyco/rune) (rev `cd14bcba7d5c1778177d0c47c832605f2da0db1e`): nền tảng GPU UI và `Tracked`/`machine`. *(Phân biệt với [Rune-kit/rune](https://github.com/Rune-kit/rune) — một bộ kỹ năng JS độc lập không liên quan.)*

Chương trước: [Chương 114 — Xây Dựng Oh-My-OpenCode Từ Đầu](chuong_114.md) · Chương tiếp theo: [Chương 116 — Xây Dựng Pi Từ Đầu](chuong_116.md). Tiếp tục theo [ROADMAP](ROADMAP.md).

---

## Tài liệu gốc & Đọc thêm

1. Gary Bernhardt — *Functional Core, Imperative Shell* (SCNA, 2012) & Greg Young — *CQRS Documents and Event Sourcing*.
2. Gérard Huet — *The Zipper* (Journal of Functional Programming 7(5), 1997): duyệt và chỉnh sửa cấu trúc cây bất biến.
3. Các kho mã nguồn mở tham chiếu clean-room: `anomalyco/opencode` (MIT), `every-app/open-seo` (MIT), `nexu-io/open-design` (Apache-2.0).
