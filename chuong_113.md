# Chương 113: Xây Dựng OpenCode Từ Đầu — Event Sourcing CQRS, Phân Quyền Đại Số, Ảnh Chụp Merkle & Lõi Tác Tử Thuần Hàm (Building OpenCode from Scratch: Event Sourcing, Algebraic Policy & Merkle Snapshots)

> **Phạm vi clean-room & ranh giới mô phỏng:** Toàn bộ crate `code/ch113` chạy **100% offline và tất định trên dữ liệu tổng hợp** bằng thư viện chuẩn Rust 2024 (`std`), `#![forbid(unsafe_code)]`, `[dependencies]` để trống. Không có gọi API LLM thật, không mở socket HTTP/SSE, không đọc ghi tệp dự án thật và không sinh tiến trình shell hệ điều hành. Thiết kế tham chiếu kiến trúc đã xác minh của **`anomalyco/opencode` v2.4.5** (MIT, nhánh `dev`, commit `5bfde9dd9d878d58e1921a57044bc732f9a81b49` — tên miền tổ chức mới chuyển hướng từ `sst/opencode`, gồm lõi TypeScript `effect@4.1.0` + Drizzle SQLite cùng hai workspace Rust 2024 gốc `packages/cli-rs` và `packages/process-daemon`, hoàn toàn tách biệt với kho Go cũ `opencode-ai/opencode` đã lưu trữ / `charmbracelet/crush`).

> **Vị trí trong Lộ trình Agentic AI:** **Chủ đề 30 (Ch 113–120)** dành cho kiến trúc sư muốn tái cấu trúc 7 hệ sinh thái công cụ AI thật (`opencode`, `oh-my-openagent`, `rune`, `pi`, `oh-my-pi`, `open-seo`, `open-design`) bằng **Lõi Thuần Hàm (`step(State, Event) -> (State, Vec<Effect>)`)** trên `Mock*`. Nếu mục tiêu của bạn là dựng Harness tiêu chuẩn + MCP trong 4 chương ngắn gọn, xem lộ trình chọn nhánh tại [ROADMAP.md](./ROADMAP.md).

---

## 1. Giới thiệu & Mục tiêu học tập

Ở Chủ đề 3 (`ch13–20` & `Phụ lục A`), chúng ta đã làm quen với Monoid, Kleisli, Typestate và mô hình *Lõi thuần túy / Vỏ mệnh lệnh* trên bài toán đơn hàng nhỏ. Ở Chủ đề 26 (`ch86–89`), chúng ta đã xây dựng bộ khung tác tử AI cấp sản xuất theo lối mệnh lệnh (`&mut self`): phân tích khung SSE an toàn UTF-8, kế toán số nguyên `PicoDollars`, nén ngữ cảnh hai tầng và nhật ký WAL.

Chương mở đầu Chủ đề 30 này đưa hai trụ cột đó lên **tầm kiến trúc hệ thống thực tế**: giải phẫu và dựng lại toàn bộ lõi máy chủ + tác tử của **OpenCode v2.4.5** từ con số không bằng **Rust 2024 thuần `std`** dưới dạng một **Lõi Thuần Hàm tổng quát**:

```text
step(state: CoreState, event: InputEvent) -> (CoreState, Vec<Effect>)
```

Không một lệnh gọi I/O nào tồn tại bên trong 9 mô-đun lõi (`domain` .. `protocol`). Toàn bộ mạng, LLM, hệ thống tệp, bộ hẹn giờ và người dùng phê duyệt đều được rút gọn thành giá trị của kiểu đại số `Effect`, thực thi tất định bởi `MockRuntime` ở Step 10.

### Tại sao lại chọn OpenCode v2.4.5?

Thay vì một vòng lặp `while` giữ lịch sử hội thoại trong RAM, OpenCode v2 sở hữu 6 quyết định kỹ thuật sắc bén biến nó thành bài học Lập trình hàm thực chiến tuyệt vời:

1. **Event Sourcing tách bền/tạm + CQRS SQLite:** delta chữ bay thẳng lên `Bus`/SSE (`EphemeralEvent`), còn sự kiện nghiệp vụ (`DurableEvent`) mới được ghi vào nhật ký bất biến và gấp giao dịch vào hình chiếu đọc `SessionProjection`.
2. **Vòng lặp nạp lại mỗi bước (`reload-per-step`):** cấm đệ quy ngầm trong RAM; mỗi bước suy luận dựng lại từ lịch sử bền vững và biên hộp thư `reach(at, entering, promotable)`.
3. **Phân quyền đại số thay vì bảng `if/else`:** tách rõ toán tử `Override` (thắng sau cùng) và `Fallback` (chỉ giải quyết `Ask`), gộp nhiều tài nguyên qua dàn nối `Allow < Ask < Deny` và dùng **Diễn giải Trừu tượng (`ReachableSet`)** để chứng minh tĩnh liệu một hành động có thể bị `Deny` hay không.
4. **Hệ thống plugin tự ăn mình (`dogfooding`):** 7 tác tử tích hợp (`build`, `plan`, `general`, `explore`, `compaction`, `title`, `summary`) và 12 công cụ lõi đăng ký qua chính giao thức `Endo<S>` Monoid và đường ống Kleisli `HookChain` dành cho plugin bên thứ ba.
5. **Ảnh chụp cây Merkle bóng & Hoàn tác 2 pha:** cô lập hoàn toàn khỏi `.git` của người dùng, lưu cây nội dung SHA-256 và dùng Typestate `RevertSession<RevertIdle | RevertStaged>` để chứng minh định luật `clear(stage(vfs)) == vfs`.
6. **Điều phối chuông cửa (`RunCoordinator`) & 5 rào chắn vòng lặp:** gộp wake bằng `pendingWake`, đóng dấu ghi trước `claimed_at_ms` sống sót qua sập server (`BootRecover`), cùng 4 phanh cấu trúc của v2 và `DoomLoopDetector` cầu nối v1↔v2.

### Mục tiêu học tập

Sau khi hoàn thành chương này và vượt qua 45 bài kiểm thử đơn vị trong `code/ch113`, bạn có thể:

- Chứng minh luật Monoid của `UsageRecord`, đồng cấu gấp `EventLog` và tính đúng đắn `ReachableSet`.
- Dùng Typestate `ToolCall` và `RevertSession` để loại bỏ lỗi pha chạy công cụ lúc biên dịch.
- Cài đặt thuật toán sửa tệp ba tầng an toàn UTF-8 kết hợp quy hoạch động LCS.
- Vận hành nén ngữ cảnh lũy tiến năm mức bảo vệ lượt mới nhất cùng lịch thu nhỏ.
- Thiết kế vỏ mệnh lệnh `MockRuntime` tất định hoàn toàn ngoại tuyến không chạm đồng hồ hay mạng.

### Bảng Chuẩn Đầu Ra & Bất Biến Trọng Tâm

| Trụ cột kỹ thuật | Định luật / Bất biến được chứng minh trong `code/ch113` |
|---|---|
| **Đại số & CQRS** | Kết hợp/giao hoán/đơn vị của `UsageRecord`; đồng cấu `replay(a ++ b) == replay_from(replay(a), b)`; soundness `evaluate(p, a, r) ∈ reachable_effects(p, a)`; khứ hồi `clear(stage(vfs)) == vfs` |
| **An toàn kiểu Typestate** | `ToolCall<Streaming \| Running \| Settled>` và `RevertSession<RevertIdle \| RevertStaged>` khóa chặt chuyển pha ở pha biên dịch bằng `PhantomData` `0` byte |
| **Xử lý văn bản & Vá tệp** | Khớp 3 tầng + chuẩn hóa Unicode 1-đổi-1 an toàn UTF-8 tiếng Việt; quy hoạch động LCS `align_lines` giữ nguyên `\r\n` và `\n` xen kẽ |
| **Kinh tế học ngữ cảnh** | Nén 5 mức (`Whole → OutputsClipped → OutputsRemoved → UserOnly → Omitted`), giữ lượt mới nhất và lịch thu nhỏ `SHRINK_STEPS = [85, 70, 50, 35]` |
| **Vỏ mệnh lệnh tất định** | Tái lập giống nhau từng bit (`EventLog`, `TreeHash`, `UsageRecord`, `EventFeed` SSE) qua nhiều lần chạy hoàn toàn ngoại tuyến |

---

## 2. Hình tượng hóa Đời sống: Đài Kiểm Soát Không Lưu Bất Biến

Hãy hình dung toàn bộ OpenCode không phải là một "con bot trò chuyện", mà là một **Đài Kiểm Soát Không Lưu và Xưởng Sửa Chữa Nguyên Tử**:

```text
  [ VỎ MỆNH LỆNH TẤT ĐỊNH: MockClock · MockLlm · MockVfs · MockUser ]
           │ InputEvent                                ▲ Vec<Effect>
           ▼                                           │
┌─────────────────────────────────────────────────────────────────────────┐
│             LÕI THUẦN HÀM OPENCODE (step: State × Event -> State × Eff) │
│                                                                         │
│  (1) Sổ Đen Chuyến Bay (EventLog<DurableEvent>) ──fold──► Bảng Điện Tử  │
│  (2) Hòm Thư Biên (reach: Steer vs Queue)                               │
│  (3) Trạm Soát Vé Đại Số (Policy AST · Lattice · ReachableSet · Shell)  │
│  (4) Dây Chuyền Plugin (Endo<S> Monoid · Kleisli HookChain · 7 Agents)  │
│  (5) Kho Ảnh Bóng Merkle (TreeStore SHA-256 · Revert<Idle | Staged>)    │
│  (6) Thợ Hàn 3 Tầng + LCS (edit CRLF/LF · patch nguyên tử · Truncator)  │
│  (7) Kỹ Sư Nhiên Liệu (5-Level Compactor · SHRINK_STEPS · Precompute)   │
│  (8) Điều Phối Chuông Cửa (RunCoordinator · Claim · 5 Phanh Vòng Lặp)   │
│  (9) Cổng Phân Khu & Bảng Tin SSE (LocationRef · EventFeed 4.096 ô)     │
└─────────────────────────────────────────────────────────────────────────┘
```

Năm quy tắc bất biến vận hành đài kiểm soát này:

1. **Sổ cái ghi nối không tẩy xóa (Event Sourcing + CQRS):** Mọi quyết định hạ cánh đều viết thành một dòng vào Sổ Đen (`EventLog`). Bảng điện tử hiển thị cho hành khách (`SessionProjection`) chỉ là phép chiếu gập lại từ cuốn sổ đó; còn lời chào trên loa phát thanh (`TextDelta`, `ToolProgress`) phát thẳng ra loa SSE chứ không cần lưu vào sổ đen.
2. **Thẻ lên máy bay theo từng chặng (Typestate):** Một công cụ phải đi qua đúng ba cửa: `Streaming` (đang nhận tham số JSON) → `Running` (đang chạy) → `Settled` (đã có kết quả). Cửa vào buồng lái LLM chỉ nhận thẻ `Settled` — nhân viên kiểm vé là trình biên dịch Rust.
3. **Sổ quy chế hai tầng (`Override` vs `Fallback`) & Máy quét X-quang (`ReachableSet`):** Quy chế địa phương (`Fallback`) có thể biến một câu hỏi "Cần hỏi phi công (`Ask`)" thành "Cho qua (`Allow`)", nhưng **tuyệt đối không bao giờ** gỡ được lệnh "Cấm bay (`Deny`)" từ tháp điều hành. Trước khi mở cửa cho máy bay cất cánh, máy quét X-quang nhìn qua toàn bộ quy chế để biết chắc hành động nào hoàn toàn bị cấm.
4. **Hộp đen phục hồi & Bàn làm việc nhân bản (`TreeStore`):** Mỗi bước sửa máy bay, thợ kỹ thuật chụp ảnh 3D toàn bộ khoang hàng vào kho ảnh bóng riêng biệt, không chạm vào sổ kiểm định chính (`.git`). Nếu bấm hoàn tác (`stage`), ảnh sớm nhất sau mốc lỗi được lôi ra; nếu đổi ý (`clear`), khoang hàng khôi phục nguyên vẹn như chưa từng sửa.
5. **Nút chuông cửa gộp (`Doorbell`) & Phiếu nhận trách nhiệm (`Claim`):** Khi kỹ sư trưởng đang bận xử lý bước hiện tại, hành khách bấm chuông lần nữa chỉ bật đèn báo (`pendingWake`) chứ không mở thêm buồng làm việc song song gây giẫm chân nhau. Nếu mất điện đột ngột (`ServerShutdown`), phiếu nhận trách nhiệm (`claimed_at_ms`) vẫn còn trên bàn để ca sau tiếp quản (`BootRecover`).

---

## 3. Bóc Tách Mã Nguồn Thật & Bản Chất Lập Trình Hàm

Toàn bộ thiết kế trong `code/ch113/src/main.rs` đối chiếu trực tiếp với mã nguồn thật của `anomalyco/opencode` v2.4.5 (`5bfde9dd9d87`). Bảng dưới đây ánh xạ từng phân hệ TypeScript/Effect sang cấu trúc đại số thuần `std` Rust 2024:

| Phân hệ trong `anomalyco/opencode` v2.4.5 | Tệp nguồn tham chiếu | Cấu trúc Lập trình Hàm trong `ch113` | Định luật / Bất biến kiểm chứng |
|---|---|---|---|
| Bảng `event` & `SessionProjector` | `packages/core/src/event/sql.ts`, `session/projector.ts` | **Free Monoid** `EventLog<DurableEvent>` + Catamorphism `SessionProjection::apply` | Đồng cấu: `replay(a ++ b) == replay_from(replay(a), b)` |
| `TokenUsage` & `Money.USD` | `packages/core/src/session/usage.ts` | **Commutative Monoid** `UsageRecord` + `PicoDollars(u128)` | Kết hợp, giao hoán, phần tử đơn vị `ZERO`, không trôi `f64` |
| `ToolState` (`streaming → running → completed\|error`) | `packages/schema/src/session-message.ts` | **Typestate** `ToolCall<Streaming \| Running \| Settled>` | Không thể truyền công cụ chưa khép lại vào prompt LLM |
| `SessionInbox` & `reach()` | `packages/core/src/session/inbox.ts`, `runner/index.ts` | **Hàm toàn phần** `reach` + kiểm tra lũy đẳng `check_admission` | Steer chiếm quyền Queue; trùng `(ses, id, kind)` → no-op |
| `PermissionPolicy` & `ShellPermissions` | `packages/core/src/permission/policy.ts`, `shell/permissions.ts` | **Policy AST** (`Rules`/`Override`/`Fallback`) + Dàn nối `PermEffect` + **Diễn giải Trừu tượng** `ReachableSet` + `scan_shell` đóng an toàn | Soundness: `∀r. eval(p,a,r) ∈ reachable(p,a)`; chặn động khi có `deny` |
| `State.Transformable` & `PluginHooks` | `packages/core/src/state.ts`, `plugin.ts`, `plugin/hooks.ts` | **Endomorphism Monoid** `Endo<S>` + diff tiền tố + **Đường ống Kleisli** `HookChain` (`try_fold`) | Tắt/hoàn tác plugin khôi phục sạch trạng thái cũ |
| `Snapshot.Service` & `SessionRevert` | `packages/core/src/snapshot.ts`, `session/revert.ts` | **Merkle `TreeStore`** SHA-256 + **Typestate** `RevertSession<RevertIdle \| RevertStaged>` | Định luật khứ hồi: `clear(stage(vfs)) == vfs` từng byte |
| `EditTool`, `PatchTool`, `ModelTools`, `ToolOutput` | `packages/core/src/tool/plugin/{edit,patch}.ts`, `model-policy.ts`, `tool-output.ts` | Bộ khớp 3 tầng + quy hoạch động **LCS `align_lines`** + tiền kiểm định `apply_patch` + cắt UTF-8 | Giữ nguyên `\r\n`/`\n` lẫn lộn; nguyên tử toàn patch; không cắt giữa ký tự UTF-8 |
| `SessionCompaction` | `packages/core/src/session/compaction.ts` | Ngân sách + `should_precompute` + **Cắt tỉa lũy tiến 5 mức** (`flatten_and_drop_oldest`) + `SHRINK_STEPS` | Rút gọn từ cũ nhất; không bao giờ xóa lượt trao đổi mới nhất |
| `SessionRunCoordinator`, `SessionRunnerLLM`, `SessionRestart` | `packages/core/src/session/run-coordinator.ts`, `runner/llm.ts`, `execution/restart.ts` | **Trampoline Reducer** `step(CoreState, InputEvent) -> (CoreState, Vec<Effect>)` + `PendingWake` | Gộp wake không sinh fiber trùng; claim sống qua sập (`<= 10` lần thử) |
| `HttpApi`, `LocationMiddleware`, `EventFeed` | `packages/protocol/src/api.ts`, `packages/server/src/{location,event-feed}.ts` | Tách `Command`/`Query` + `LocationRef` + **Ring Buffer SSE** `EventFeed` (`SUBSCRIBER_CAPACITY = 4_096`) | Thuê bao chậm tự bị ngắt (`SubscriberOverflow`) không làm tắc thuê bao khác |

### Lưu ý quan trọng về tiến hóa v1 → v2.4.5

Nhiều tài liệu cũ ngoài Internet vẫn mô tả OpenCode v1 (Hono, Tauri, cơ chế `doom_loop` tự kích hoạt và công cụ `lsp` tích hợp). Khi kiểm tra mã nguồn thật tại commit `5bfde9dd9d87` (v2.4.5):
- `doom_loop` chỉ còn nằm ở phần chuyển đổi cấu hình v1 (`packages/core/src/v1/config/permission.ts`) và chuỗi dịch giao diện; trong `SessionRunnerLLM` hiện hành, OpenCode v2 dùng **4 phanh cấu trúc**: `max_steps` + `toolChoice: "none"` (vẫn giữ định nghĩa công cụ để giữ tiền tố KV-cache), bộ đếm 3 lần `finish === "length"`, trần phục hồi `resume_attempts <= 10`, và giới hạn độ sâu `SubagentDepth`. Crate `ch113` cài đặt đủ cả 4 phanh v2 này **cộng thêm** `DoomLoopDetector` tùy chọn để người học đối chiếu hai thế hệ.
- `ConfigLSP` / `LspEvent` chỉ còn là lược đồ cấu hình; không có máy chủ hay công cụ `lsp` tích hợp trong `packages/core/src`. (Kỹ thuật AST-Grep và bộ giảm trạng thái biểu tượng LSP sẽ được đào sâu ở chương tiếp theo trong nhóm.)

---

## 4. Mô Hình Dữ Liệu & Bất Biến Trước Thuật Toán

Triết lý *"Phân tích, đừng xác thực" (Parse, Don't Validate)* của `ch20` được mở rộng thành xương sống cho toàn bộ mô hình dữ liệu phiên:

### 4.1. Kiểu bọc định danh & Vị nhóm số nguyên `UsageRecord`

Tất cả khóa chính (`SessionId`, `MessageId`, `CallId`, `BlobHash`, `TreeHash`, `LocationRef`) đều có trường bên trong riêng tư bên trong `pub mod domain`. Người gọi chỉ có thể tạo chúng qua `parse(...)`, bảo đảm không bao giờ có ID rỗng, chứa ký tự điều khiển hay mã băm hex sai độ dài lọt vào lõi.

Mọi token (5 bộ đếm: `input`, `output`, `reasoning`, `cache_read`, `cache_write`) và chi phí (`PicoDollars(u128)` — đơn vị 10⁻¹² USD đã gặp ở `ch86`) hợp thành một **Vị nhóm giao hoán** (`trait Monoid`):

```rust
pub trait Monoid: Sized {
    fn empty() -> Self;
    fn combine(&self, other: &Self) -> Self;
}
```

Do `PicoDollars` dùng số nguyên `u128` cộng bão hòa (`saturating_add`), phép cộng ngân sách hoàn toàn kết hợp và giao hoán — trái ngược với `f64` bị trôi sai số theo thứ tự cộng.

### 4.2. Typestate `ToolCall` & 11 biến thể `SessionMessage`

Trong OpenCode, một phần gọi công cụ (`ToolPart`) phải trải qua đúng chu trình: `Streaming` (nhận từng mảnh JSON) → `Running` (có thể mang `durable_data` như ticket tiến trình PTY để server kế nhiệm tiếp quản) → `Settled` (`Completed` hoặc `Error`). Dùng `PhantomData` (chi phí bộ nhớ `0` byte lúc chạy), ta khóa chặt ranh giới:

```rust
use std::marker::PhantomData;

pub struct Streaming;
pub struct Running;
pub struct Settled;

pub struct ToolCall<S> {
    call_id: String,
    tool_name: String,
    raw_input: String,
    result: Option<String>,
    _state: PhantomData<S>,
}

impl ToolCall<Streaming> {
    pub fn start(call_id: &str, tool_name: &str) -> Self {
        Self {
            call_id: call_id.to_string(),
            tool_name: tool_name.to_string(),
            raw_input: String::new(),
            result: None,
            _state: PhantomData,
        }
    }
    pub fn finish_input(self) -> ToolCall<Running> {
        ToolCall {
            call_id: self.call_id,
            tool_name: self.tool_name,
            raw_input: self.raw_input,
            result: None,
            _state: PhantomData,
        }
    }
}

impl ToolCall<Running> {
    pub fn complete(self, out: &str) -> ToolCall<Settled> {
        ToolCall {
            call_id: self.call_id,
            tool_name: self.tool_name,
            raw_input: self.raw_input,
            result: Some(out.to_string()),
            _state: PhantomData,
        }
    }
}
```

Bao trùm bên ngoài là enum `SessionMessage` gồm đúng **11 biến thể** của OpenCode v2: `User`, `Assistant`, `Synthetic`, `System`, `Skill`, `Shell`, `Compaction`, `Idle`, `AgentSwitched`, `ModelSwitched`, `LocationSwitched`. Khi rẽ nhánh phiên (`project_fork`), phương thức `is_settled_for_fork()` tự động lọc bỏ `Assistant` thiếu `finish`, `Shell` thiếu `exit_code` và `Compaction` còn đang `Running`.

---

## 5. Xây Dựng Từng Bước Từ Số Không (Step 1 → Step 10)

Crate `code/ch113/src/main.rs` được chia thành 10 mô-đun nội tuyến độc lập, ghép lại thành một cỗ máy hoàn chỉnh mà vẫn biên dịch độc lập từng file bởi `rustc --edition 2024`:

| Step | Mô-đun (`pub mod`) | Thành phần cốt lõi |
|---|---|---|
| 1 | `domain` | `sha256_hex`, `Monoid`, 6 kiểu bọc định danh, `UsageRecord`/`PicoDollars`, `ToolCall<S>`, `SessionMessage` (11 biến thể) |
| 2 | `event_log` | `DurableEvent` vs `EphemeralEvent`, `EventLog<E>` Free Monoid, `SessionProjection::apply`, `reach()`, `check_admission` |
| 3 | `policy` | `PermEffect` lattice, `Policy` (`Rules`/`Override`/`Fallback`), `wildcard_match`, `ReachableSet`, `scan_shell` |
| 4 | `plugin` | `Endo<S>`, `TransformRegistry<S>`, `PluginManager` (diff tiền tố + rollback), `HookChain`, 7 tác tử tích hợp |
| 5 | `snapshot` | `MockVfs`, Merkle `TreeStore` (`capture`, `restore`, `pack_retained`), Typestate `RevertSession<RevertIdle \| RevertStaged>` |
| 6 | `tools` | `model_tools`, `edit_file_text` (3 tầng + `align_lines` LCS), `apply_patch` nguyên tử, `truncate_tool_output` |
| 7 | `compaction` | `calculate_ceiling`, `should_precompute`, `can_swap_precomputed`, `flatten_and_drop_oldest` 5 mức, `SHRINK_STEPS` |
| 8 | `coordinator` | `step(CoreState, InputEvent) -> (CoreState, Vec<Effect>)`, `PendingWake`, write-ahead claim, `BootRecover`, 5 phanh vòng lặp |
| 9 | `protocol` | `Command`/`Query`, kiểm tra ranh giới `LocationRef`, `EventFeed` SSE vòng đệm hữu hạn (`4_096`), `15s` heartbeat |
| 10 | `runtime` | `MockRuntime`, `MockLlmScript`, 6 kịch bản end-to-end trong `main()` và 45 unit tests |

### Step 2: Nhật ký sự kiện, Chiếu CQRS & Đại số ranh giới hộp thư `reach`

Mọi tác vụ mới đi vào `session_inbox` qua `check_admission`: nếu cùng `(session_id, id, kind)` đã tồn tại thì trả `AdmissionOutcome::Deduplicated` (no-op an toàn khi client retry); nếu trùng `MessageId` nhưng khác phiên hoặc khác loại thì trả `Err(InboxError::LifecycleConflict)`.

Ở đầu mỗi bước, vòng lặp gọi hàm thuần `reach(position, entering, promotable)` để xác định có được rút mục `Queue` hay chỉ được nhận `Steer`:
- Đang giữa lượt (`Continue`) khi vừa bước vào (`entering = true`) đạt tới `Reach::Control` (chỉ lấy tối đa 1 lệnh `Compaction` hoặc `Move`), sau đó chỉ còn `Reach::Steer`.
- Khi nhàn rỗi (`Fresh` / `BetweenTurns`), `Promotable::Input` mở khóa `Reach::Input`: lấy hết `Steer` trước (ưu tiên `Compaction` và dừng ngay ở `Move` đầu tiên để các mục sau chạy trên `LocationRef` mới); nếu không có `Steer` mới lấy đúng **một** mục `Queue`.

Dấu vết chuyển đổi trạng thái `EventLog` → `SessionProjection` và phạm vi `reach`:

```text
  [DurableEvent] ──fold──► SessionProjection (CQRS Read Model)
     ├─ InboxEnqueued ───► inbox.push(item)         (check_admission chặn trùng / xung đột)
     ├─ InboxDelivered ──► inbox.remove(id); messages.push(...)
     └─ StepStarted ─────► messages.push(Assistant { finish: None, .. })

  promote_candidates(reach_scope):
     1) Có mục Steer?  ──► sắp xếp (Compaction ưu tiên trước, giữ enqueued_seq)
                           dừng ngay tại lệnh Move đầu tiên!
     2) Không có Steer ──► Reach::Steer   => []
                           Reach::Control => chỉ lấy head(Queue) nếu is_control()
                           Reach::Input   => lấy đúng 1 head(Queue) bất kỳ
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét ba tình huống trên `EventLog`, `check_admission` và `reach` trong `code/ch113`:
1. Vì sao các delta chữ `TextDelta` hay `ToolProgress` không đi vào `EventLog<DurableEvent>` mà lại đi qua `EphemeralEvent`, trong khi `StepEnded` và `InboxDelivered` bắt buộc phải qua `EventLog`?
2. Giả sử thông điệp `msg_42` (`InboxKind::User`) đã được đưa vào phiên `ses_a` và đã được giao thành `SessionMessage::User`. Nếu client gửi lại đúng `(ses_a, msg_42, InboxKind::User)` so với gửi `(ses_a, msg_42, InboxKind::Compaction { manual: true })`, hàm `check_admission` trả về gì cho từng trường hợp?
3. Giả sử `inbox` của `ses_a` đang chứa theo thứ tự nạp: `[Queue(User u1), Steer(User s1), Steer(Move m1), Steer(Compaction c1), Steer(User s2)]`. Gọi `promote_candidates(reach(Position::Continue { step: 2 }, true, Promotable::Input))` và `promote_candidates(reach(Position::Continue { step: 2 }, false, Promotable::Input))` sẽ chọn ra những mục nào?

- **Phân tích**:
  1. `TextDelta` phát sinh hàng trăm khung mỗi giây và chỉ phục vụ UI SSE trực tiếp; lưu chúng vào sổ đen sẽ làm phình `EventLog` và kéo chậm thao tác gấp `SessionProjection::replay` khi khởi động lại. Ngược lại, `InboxDelivered` và `StepEnded` là sự thật nghiệp vụ quyết định lịch sử hội thoại, tổng `UsageRecord` và thứ tự `seq` — tách đôi bền/tạm giúp `replay(a ++ b) == replay_from(replay(a), b)` luôn nhanh và chính xác.
  2. Với `(ses_a, msg_42, InboxKind::User)`, `check_admission` kiểm tra cả `self.inbox` lẫn `self.messages`; thấy khớp `session_id` và `discriminant() == "user"`, nên trả `Ok(AdmissionOutcome::Deduplicated)` (no-op an toàn khi client retry). Nhưng khi giữ nguyên `msg_42` mà đổi sang `InboxKind::Compaction`, loại thông điệp không khớp (`"user" != "compaction"`), nên bị chặn ngay bằng `Err(InboxError::LifecycleConflict)`.
  3. Trước hết, vì `steers` không rỗng, cả hai lần gọi đều ưu tiên rút `Steer` bất kể `Reach::Control` hay `Reach::Steer`! Trong `promote_candidates`, danh sách `steers` được sắp xếp đặt `InboxKind::Compaction` lên đầu, rồi duyệt tuần tự: chọn `c1` (Compaction), tiếp đến `s1` (User), tiếp đến `m1` (Move) — và **dừng ngay ở `m1`** vì `is_move == true`, bỏ lại `s2` để `s2` chạy ở `LocationRef` mới sau khi di chuyển phiên! Còn `u1` (`Queue`) chưa được động tới cho tới khi hết `Steer` và chuyển sang lượt nhàn rỗi (`Reach::Input`).
</details>

### Step 3: Đại số `Policy`, Diễn giải Trừu tượng `ReachableSet` & `ShellScanner`

Thay vì gộp mảng quy tắc phẳng dễ sinh lỗi thứ tự, `Policy` giữ nguyên cây cấu trúc `Rules | Override | Fallback`:
- `Override { base, next }`: lớp sau khớp trước (last-match-wins).
- `Fallback { base, secondary }`: nếu `base` đã chốt `Allow` hoặc `Deny` thì **giữ nguyên bất biến**; chỉ khi `base` trả `Ask` (hoặc không có luật khớp) mới hỏi xuống `secondary` (chính sách lưu vĩnh viễn khi người dùng bấm *"Always"*).

Để biết trước liệu một công cụ có chắc chắn bị chặn hoàn toàn hay không (`is_action_denied` dùng để ẩn công cụ khỏi catalog mô hình) mà không thể thử vô hạn chuỗi đường dẫn cụ thể, OpenCode chạy **Diễn giải Trừu tượng (Abstract Interpretation)** trên một bitmask 3 bit `ReachableSet` (`{Allow, Ask, Deny}`):

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermEffect { Allow = 0, Ask = 1, Deny = 2 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReachableSet(u8);

impl ReachableSet {
    pub const fn singleton(e: PermEffect) -> Self { Self(1 << (e as u8)) }
    pub const fn with(self, e: PermEffect) -> Self { Self(self.0 | (1 << (e as u8))) }
    pub const fn contains(self, e: PermEffect) -> bool { (self.0 & (1 << (e as u8))) != 0 }
}

fn main() {
    let r = ReachableSet::singleton(PermEffect::Ask).with(PermEffect::Deny);
    assert!(r.contains(PermEffect::Deny));
    assert!(!r.contains(PermEffect::Allow));
}
```

Mỗi luật phổ quát (`*` hoặc `* *`) đặt lại tập về đúng đơn phần tử `{rule.effect}`; các luật hẹp chỉ cộng thêm (`with`) vào tập. Nhờ vậy, bất kỳ tác tử `plan` nào có cặp luật `edit: * -> Deny` theo sau bởi `edit: .opencode/plan/* -> Allow` sẽ có `reachable_effects("edit") == {Deny, Allow}`, nên `has_deny == true` nhưng `is_action_denied == false`!

Chính cờ `has_deny("shell")` này quyết định thái độ **đóng an toàn (fail-closed)** của `ShellScanner`: khi gặp cú pháp động không thể tách tĩnh (như `eval`, backtick, thay thế lệnh con hoặc biến làm tên lệnh), nếu `has_deny("shell") == true` thì từ chối ngay bằng `UnverifiableError` thay vì mạo hiểm chạy lọt qua quy tắc cấm.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba câu hỏi về đại số `Policy` và `ReachableSet`:
1. Cho `base` chứa `[edit: secret/* -> Deny, edit: docs/* -> Ask]`, và `saved` (quy tắc người dùng bấm *"Always"* ở các lần trước) chứa `[edit: * -> Allow, read: * -> Deny]`. Khi ghép `base.fallback_to(saved)`, phán quyết cho `(edit, "secret/key")`, `(edit, "docs/guide.md")` và `(read, "src/main.rs")` lần lượt là gì?
2. Với tác tử `plan` có danh sách luật `[edit: * -> Deny, edit: .opencode/plan/* -> Allow]`, giá trị của `reachable_effects("edit")`, `has_deny("edit")` và `is_action_denied("edit")` bằng bao nhiêu?
3. Nếu chính sách đang có luật `shell: rm -rf * -> Deny`, điều gì xảy ra khi gọi `shell_permission_requests(&policy, "eval \"rm -rf /tmp/x\"", "/repo", false)` so với khi chính sách hoàn toàn không có luật `Deny` nào cho `"shell"`?

- **Phân tích**:
  1. `Fallback` chỉ tra cứu xuống `saved` khi `base` trả về `Ask` (hoặc không có luật khớp — vốn mặc định trả `Ask`). Do đó: `(edit, "secret/key")` đã bị `base` chốt `Deny` nên **giữ nguyên `Deny`** (`saved` không thể hạ lệnh cấm); `(edit, "docs/guide.md")` ở `base` là `Ask` nên hỏi xuống `saved` và nhận **`Allow`**; `(read, "src/main.rs")` không khớp trong `base` (mặc định `Ask`) nên hỏi xuống `saved` và nhận **`Deny`**.
  2. Quy tắc phổ quát `edit: * -> Deny` đặt lại `ReachableSet` về đơn phần tử `{Deny}`, sau đó quy tắc hẹp `edit: .opencode/plan/* -> Allow` bổ sung `Allow` qua `.with(Allow)`, cho kết quả `reachable_effects("edit") == {Deny, Allow}`. Vì tập có chứa `Deny` nên `has_deny("edit") == true`, nhưng vì `len() == 2 != 1` (tồn tại đường dẫn được `Allow`) nên `is_action_denied("edit") == false` — công cụ `edit` vẫn được giữ trong `model_tools` để tác tử `plan` có thể sửa kế hoạch trong `.opencode/plan/*`.
  3. `scan_shell` phát hiện từ đầu segment là `"eval"` và trả `Err(UnverifiableError)`. Lúc này `shell_permission_requests` kiểm tra `policy.has_deny("shell")`: khi có luật `Deny` (`true`), hàm **đóng an toàn** và truyền tiếp `Err(UnverifiableError)` chặn thực thi; ngược lại nếu không hề có luật `Deny` (`false`), hàm trả về `Ok` với hai `PermCheckRequest` hỏi người dùng trực tiếp cho `external_directory: ["*"]` và lệnh thô kèm `save_patterns` rỗng (không cho lưu `"Always"`).
</details>

### Step 4: Hệ thống Plugin Tự ăn mình (`Endo<S>` + Kleisli `HookChain`)

Thay vì viết riêng một module "đặc quyền" cho các tác tử mặc định, `builtin_plugins()` đăng ký cả **7 tác tử OpenCode** (`build`, `plan`, `general`, `explore`, `compaction`, `title`, `summary`) và 12 công cụ thông qua chính `PluginDefinition` và `PluginManager`. Khi nạp nóng (`reload_plugins`), `PluginManager` tìm tiền tố `(id, revision)` chưa đổi để giữ nguyên không khởi động lại, chạy `setup` cho phần đuôi mới, và **tự động hoàn tác về revision lành mạnh trước đó** nếu một plugin bản mới ném lỗi.

Đặc biệt, `plan` plugin còn gắn một Kleisli hook vào `hook_tool_after`: mỗi khi công cụ sửa tệp bị `Permission.BlockedError`, hook viết lại thông báo lỗi thành hướng dẫn chỉ sửa trong `.opencode/plan/*`, dạy mô hình tự điều chỉnh ngay trong vòng lặp.

### Step 5 & Step 6: Kho cây Merkle Bóng, `edit` 3 Tầng + LCS & `apply_patch` Nguyên Tử

1. **Merkle `TreeStore` & `RevertSession`:** `TreeStore::capture` quét `MockVfs` (bỏ qua các tệp khớp `.gitignore` và tệp chưa theo dõi quá 2 MiB), tính `BlobHash` rồi băm cây theo cặp độ dài cố định `push_lp` thành `TreeHash`. `RevertSession<RevertIdle>::stage` quét các bước `Assistant` phía sau thông điệp mục tiêu theo `seq` tăng dần để tìm **`start_tree` sớm nhất** cho từng tệp bị chạm, lưu `original_snapshot` và chuyển sang kiểu `RevertSession<RevertStaged>`. Nhờ typestate, chỉ `RevertStaged` mới gọi được `.clear()` (khôi phục `clear(stage(vfs)) == vfs`) hoặc `.commit()` (cắt gọn lịch sử).
2. **`edit_file_text` 3 tầng + LCS:** Khắc phục bẫy UTF-8 giữa TypeScript UTF-16 và Rust UTF-8 bằng cách xây dựng khung nhìn LF kèm bảng ánh xạ chỉ số ký tự `char` sang offset byte gốc `raw_starts`. Mọi phép chuẩn hóa Unicode (dấu nháy cong `‘’“”`, gạch nối `—`, khoảng trắng không ngắt) đều giữ ánh xạ **1 `char` → 1 `char`**, đảm bảo không bao giờ cắt lệch byte khi gặp chữ tiếng Việt đa byte (`"Xin chào"`, `"ế"`, `"ệ"`). Sau khi thay, `with_region_endings` chạy quy hoạch động **LCS `align_lines`** để các dòng không đổi giữ nguyên kết thúc `\r\n` hoặc `\n` cũ ngay cả trong tệp trộn lẫn hai loại xuống dòng.
3. **`model_tools`, `apply_patch` & `truncate_tool_output`:** Mô hình dòng `gpt-5+` (trừ `gpt-4` và `oss`) được cấp `patch` và ẩn `edit`/`write`; các mô hình khác nhận ngược lại. `apply_patch` tiền kiểm tra mọi hunk trên bản sao VFS trước khi cam kết, bảo đảm thất bại ở tệp thứ hai không làm biến dạng tệp thứ nhất. Đầu ra quá `2_000` dòng hoặc `50 KiB` bị cắt lùi về đúng ranh giới ký tự UTF-8 (`is_char_boundary`) và phát `Effect::SpillToolOutput`.

### Step 7: Nén Ngữ Cảnh Lũy Tiến 5 Mức & Kinh Tế Học Cache

Ngưỡng kích hoạt nén `calculate_ceiling` luôn chừa lại `max(15% * window, 16_000)` token để bước ngay trước khi nén vẫn trúng nguyên vẹn tiền tố KV-cache. Nếu phiên bước vào vùng `PRECOMPUTE_LEAD = 60_000` token trước trần **và** prompt cache vẫn còn ấm (`tuổi cache + 30s <= TTL`), tác tử được phép chạy tóm tắt nền (`should_precompute`), miễn phần đuôi mới phát sinh không vượt `40%` ngân sách khi hoán đổi (`can_swap_precomputed`).

Khi nhà cung cấp trả lỗi tràn ngữ cảnh (`context-overflow`), `flatten_and_drop_oldest` trích lịch sử sau **bản nén `Completed` gần nhất** (tuyệt đối bỏ qua bản nén đang `Running`), chia thành từng lượt trao đổi (`exchange`) và hạ dần chi tiết từ cũ tới mới qua 5 mức (`Whole` → `OutputsClipped` → `OutputsRemoved` → `UserOnly` → `Omitted`), **bảo vệ bất biến lượt trao đổi mới nhất không bao giờ bị xóa trắng**, thử tối đa 4 nấc `SHRINK_STEPS = [85, 70, 50, 35]`.

### Step 8 & Step 9: Lõi Thuần Hàm `step`, Chuông Cửa, 5 Phanh Vòng Lặp & SSE `EventFeed`

Hàm chuyển trạng thái trung tâm `step(CoreState, InputEvent) -> (CoreState, Vec<Effect>)` vận hành toàn bộ vòng đời phiên theo kiến trúc *trampoline* không đệ quy ngầm:

1. **Điều phối chuông cửa (`PendingWake`) & Phiếu nhận trách nhiệm (`claimed_at_ms`):** Khi `ExecutionSlot` đang bận, mọi `InputEvent::WakeSession` mới đến đều không tạo thêm fiber song song mà gộp vào `slot.pending_wake` qua `PendingWake::merge` (trong đó `Input` luôn bao trùm `Steer`). Trước khi bắt đầu lượt, `WakeSession` phát `DurableEventKind::ExecutionStarted { claimed_at_ms }`. Nếu nhận `InputEvent::ServerShutdown`, `CoreState` ngắt `execution` cục bộ nhưng **giữ nguyên `claimed_at_ms`** trong `SessionProjection`; ca khởi động lại chạy `InputEvent::BootRecover` sẽ quét các phiên mồ côi (`claimed_at_ms.is_some() && execution.is_none()`), khép các công cụ đang `Running` bằng lỗi có thể hồi phục (`Interrupted by server restart`), chèn thông điệp `Synthetic` nhắc tiếp tục (`CONTINUE_AFTER_SERVER_RESTART`) và đếm trần `MAX_RESUME_ATTEMPTS = 10`.
2. **5 Rào chắn vòng lặp:** (i) chạm `max_steps` bật `tool_choice_none: true` trong `Effect::StartLlmStep` nhưng **vẫn giữ nguyên `visible_tools`** để không làm trượt tiền tố KV-cache; (ii) đếm `3` lần liên tiếp `FinishReason::Length` và đặt lại về `0` khi có tin nhắn `User` mới; (iii) giới hạn `MAX_RESUME_ATTEMPTS = 10` khi phục hồi sau sập; (iv) giới hạn độ sâu tác tử con `DEFAULT_MAX_SUBAGENT_DEPTH = 3`, khi xong gửi thẻ XML `<background-result kind="subagent">` về phiên cha; (v) `DoomLoopDetector` đối chiếu cặp chữ ký `(tool_name, sha256_hex(raw_input))` lặp lại ở cuối lịch sử.
3. **Cô lập `LocationRef` & Hàng đợi SSE `EventFeed`:** Mọi `Command` và `Query` đều bắt buộc đối chiếu `LocationRef` của phiên (sai lệch trả `ProtocolError::LocationMismatch`). Bộ phát `EventFeed` dùng vòng đệm hữu hạn `SUBSCRIBER_CAPACITY = 4_096` khung mỗi thuê bao, phát khung mở đầu `server.connected`, đẩy nhịp tim `: heartbeat\n\n` mỗi `HEARTBEAT_INTERVAL_MS = 15_000`, và tự ngắt thuê bao đọc chậm bằng `EventFeedError::SubscriberOverflow` mà không gây tắc nghẽn cho các thuê bao khỏe.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Phân tích ba tình huống vận hành trong `coordinator` và `protocol`:
1. Trong lúc `ExecutionSlot` đang chạy bước 1, hệ thống nhận liên tiếp `WakeSession { scope: Promotable::Steer }` rồi `WakeSession { scope: Promotable::Input }`. Sau khi hết mục hộp thư hiện tại, `advance_to_step` lấy `pending_wake` ra để chạy tiếp — phạm vi thăng cấp mới sẽ là `Promotable::Input` hay `Promotable::Steer`?
2. Tại sao khi `step_num >= max_steps`, `begin_step` lại đặt `tool_choice_none: true` mà **không** xóa sạch `visible_tools` thành tập rỗng?
3. Giả sử máy chủ tắt êm (`ServerShutdown`) đúng lúc công cụ `read` đang ở trạng thái `ToolPartState::Running`. Khi `BootRecover` chạy lại, điều gì xảy ra với `ToolPartState::Running` đó, `resume_attempts` tăng lên mấy, và khi phiên chạy xong về `IdleOutcome::Succeeded`, hai trường `claimed_at_ms` và `resume_attempts` có giá trị gì?

- **Phân tích**:
  1. Giá trị mới là **`Promotable::Input`**. Trong `PendingWake::merge`, `Input` luôn bao trùm `Steer` (phép hợp có tính giao hoán: `Steer.merge(Input) == Input`). Nhờ vậy, yêu cầu đánh thức toàn phần từ hàng đợi `Queue` không bị một tín hiệu `Steer` trước đó làm suy giảm thành chỉ lấy `Steer`.
  2. Trên hầu hết máy chủ suy luận LLM, tiền tố *KV-cache* được băm từ cả phần hệ thống lẫn danh sách định nghĩa công cụ (`tools`). Nếu đột ngột xóa rỗng `visible_tools` ở bước cuối, toàn bộ KV-cache tích lũy qua các bước trước sẽ bị phá hủy; giữ nguyên `visible_tools` và chỉ đặt `tool_choice_none: true` ép mô hình kết thúc bằng văn bản mà vẫn tận dụng tối đa cache sẵn có.
  3. `BootRecover` tìm thấy mọi `AssistantPart::Tool(st)` có `st.settled().is_none()` và phát `DurableEventKind::ToolFailed { recoverable: true, error: "Interrupted by server restart" }` để khép kín bất biến Typestate trước khi dựng prompt mới, tăng `resume_attempts` từ `0` lên `1`, chèn thông điệp `Synthetic` (`CONTINUE_AFTER_SERVER_RESTART`) rồi chạy bước tiếp theo. Khi phiên hoàn tất sạch về `ExecutionSettled`, bộ chiếu `SessionProjection::apply` tự động đặt `claimed_at_ms = None` và đặt lại `resume_attempts = 0`.
</details>

### Step 10: Chạy Vỏ Mệnh Lệnh Tất Định `MockRuntime`

Chạy mô phỏng end-to-end bằng Cargo trong workspace hoặc biên dịch kiểm thử độc lập trực tiếp bằng `rustc` (Rust 2024):

```bash
cargo run --manifest-path code/Cargo.toml -p ch113 --locked
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch113 code/ch113/src/main.rs && /tmp/wf_ch113 && rm -f /tmp/wf_ch113
```

Kết quả quan sát thực tế từ `MockRuntime` (100% tất định offline):

```text
OpenCode Pure Rust 2024 Core — Deterministic MockRuntime
1. Build session: crlf_preserved=true, total_tokens=3810, cost=USD 0.008550, plugins=7 (kept_prefix=0)
2. Plan mode policy: blocks_src=true, allows_plan_dir=true, wildcard_trailing_star=true
3. Merkle revert: diffs=1, round_trip_clear_equals_original=true
4. Progressive prune: omitted_exchanges=1, levels=[Omitted, UserOnly]
5. Crash recovery: claim_preserved=true, recovered_idle=true
6. SSE EventFeed & Policy: emitted_frames=41, shell_ask=Ask
```

---

## 6. Kiểm Chứng Luật Đại Số & Ma Trận Kiểm Thử (45 Unit Tests)

Toàn bộ `45` bài kiểm thử trong [`code/ch113/src/main.rs`](code/ch113/src/main.rs) chạy sạch trong `0.01s` dưới `RUSTFLAGS="-D warnings"` và `cargo clippy --all-targets -- -D warnings`. Bảng dưới ánh xạ các bất biến trọng tâm:

| Nhóm kiểm thử | Bất biến / Định luật toán học được chứng minh | Bài test |
|---|---|---|
| **Kiểu bọc & Monoid** | Validate ID ở biên; `UsageRecord` thỏa tính kết hợp, giao hoán, đơn vị `ZERO`, không trôi số thực | `test_01`–`test_02` |
| **Typestate & Fork** | `ToolCall<Streaming \| Running \| Settled>` `0`-byte overhead; `project_fork` bỏ tin nhắn đang chạy dở | `test_03`–`test_04` |
| **Event Sourcing & Inbox** | `EventLog` Free Monoid; `replay(a ++ b) == replay_from(replay(a), b)`; `reach()`; lũy đẳng & `LifecycleConflict` | `test_05`–`test_08` |
| **Phân quyền & Soundness** | Dàn nối `Allow < Ask < Deny`; `Fallback` không đè `Deny`/`Allow`; đuôi ` *`; `∀(p,a,r): eval ∈ reachable`; `ShellScanner` fail-closed | `test_09`–`test_15` |
| **Plugin & Hook Kleisli** | `Endo<S>` Monoid; gỡ plugin phục hồi công cụ cũ; nạp nóng diff tiền tố + rollback; `try_fold` ngắt ngắn & hook `plan` | `test_16`–`test_19` |
| **Merkle Snapshot & Revert** | `MAX_UNTRACKED_BYTES`, `pack_retained`; **định luật `clear(stage(vfs)) == vfs`**; chọn `start_tree` sớm nhất; `re_stage` & `commit` | `test_20`–`test_22` |
| **Tools, LCS & Truncate** | `model_tools` (GPT-5+ `patch`); khớp 3 tầng + UTF-8 tiếng Việt; LCS giữ CRLF/LF hỗn hợp; `apply_patch` nguyên tử; cắt đầu ra an toàn UTF-8 | `test_23`–`test_28` |
| **Compaction 5 Mức** | Ngưỡng `15%/16k`; `should_precompute` theo cache TTL; hoán đổi đuôi `<= 40%`; cắt tỉa 5 mức không xóa lượt mới nhất; `SHRINK_STEPS` | `test_29`–`test_32` |
| **Coordinator & 5 Rào chắn** | Gộp chuông `Input > Steer`; `max_steps` giữ tools + `toolChoice:"none"`; chuỗi 3 `Length` + user reset; `BootRecover` (cap `10`); `SubagentDepth`; `DoomLoopDetector`; phân loại trả lời quyền; `<background-result>` | `test_33`–`test_40`, `test_45` |
| **Giao thức, SSE & Replay** | Cô lập `LocationRef`; `EventFeed` ngắt thuê bao tràn không kẹt hệ thống; nhịp tim `15s`; `session.moved` 2 nơi; 2 lần chạy `MockRuntime` khớp từng bit | `test_41`–`test_44` |

---

## 7. Đối Chiếu Liên Ngôn Ngữ, Kiến Trúc & Chuẩn Mực *Effective Rust*

Việc tái dựng lõi `anomalyco/opencode` v2.4.5 từ TypeScript/Effect sang Rust 2024 thuần `std` bộc lộ rõ cách các trừu tượng đại số thay thế ngoại lệ và trạng thái ngầm trong ba hệ sinh thái khác:

### 7.1. Bảng Đối Chiếu Liên Ngôn Ngữ & Kiến Trúc

| Khía cạnh thiết kế | `C / C++` | `TypeScript` (`anomalyco/opencode` v2.4.5 — `effect@4.1.0`) | `Go` | `Rust 2024` (`ch113` thuần `std`) |
|---|---|---|---|---|
| **Tách Lõi Thuần Hàm & I/O** | Trộn lẫn con trỏ hàm callback và I/O cục bộ; dễ rò rỉ vòng đời hoặc tranh chấp dữ liệu | Dùng `Effect` + Fiber + Drizzle SQLite; giữ được ranh giới dịch vụ nhưng vẫn cần runtime async | Goroutine + channel + `interface`; dễ rò rỉ goroutine hoặc quên hủy `context.Context` | Hàm thuần `step(CoreState, InputEvent) -> (CoreState, Vec<Effect>)`; I/O tách hẳn sang `MockRuntime` |
| **Kế toán token & Chi phí** | `uint64_t` dễ tràn ngầm khi nhân đơn giá; `double` gây trôi sai số thập phân | `number` (IEEE-754 `f64`) không có luật Monoid số nguyên nếu không tự bọc lớp tiền tệ | `float64` hoặc `int64` thủ công dễ thiếu kiểm tra bão hòa khi cộng dồn nhiều bước | **`PicoDollars(u128)`** bão hòa + `UsageRecord` thỏa **Monoid giao hoán** (`ZERO`, không trôi `f64`) |
| **Vòng đời công cụ & Hoàn tác** | Cờ trạng thái rời rạc (`enum state` + con trỏ `void*` kết quả có thể `NULL`) | Discriminated union ở runtime + kiểm tra `if (part.state.status === "completed")` | Struct mang nhiều `nil` pointer; dễ dereference `nil` nếu quên kiểm tra pha | **Typestate `PhantomData` (`ToolCall<S>`, `RevertSession<S>`)** — sai pha bị từ chối ngay lúc biên dịch |
| **Chỉnh sửa tệp & Đa byte UTF-8** | Cắt theo chỉ số `char*` byte; một ký tự đa byte lệch ranh giới gây hỏng chuỗi UTF-8 | Chuỗi JS là **UTF-16 code unit**; dễ lệch khi chuẩn hóa ký tự có độ dài khác nhau | `[]byte` vs `[]rune`; hay quên tách ánh xạ byte gốc sau khi chuẩn hóa Unicode | Khung nhìn LF kèm mảng ánh xạ `raw_starts` trên không gian **`char` 1-đổi-1** + `is_char_boundary` |
| **Phân quyền & Tính tất định** | Quy tắc `if/else` phẳng dễ sai thứ tự; `std::unordered_map` không ổn định thứ tự duyệt | `Map` giữ thứ tự chèn nhưng phụ thuộc I/O `.git`, đồng hồ hệ thống và SQLite ngoài đĩa | Duyệt `map` **ngẫu nhiên hóa theo thiết kế** — phải ép `slices.Sort` ở mọi lớp đầu ra | **`Policy` AST + `ReachableSet`** (soundness) + `BTreeMap`/`TreeStore` tái lập giống nhau từng bit |

### 7.2. Hộp Đối Mẫu (`❌`) vs Chuẩn Mực Rust 2024 (*Effective Rust*, `✅`)

Năm cặp đối mẫu dưới đây tổng kết những lỗi tư duy phổ biến nhất khi thiết kế lõi tác tử bằng Rust:

**1. Trộn trạng thái pha vào cờ `Option` / `bool` vs Typestate `PhantomData` (`0` byte chi phí):**

```rust,ignore
// ❌ ĐỐI MẪU: Dùng chung một struct kèm cờ boolean — lỗi đọc kết quả công cụ chưa chạy xong chỉ lộ ở runtime!
struct BadToolCall {
    finished: bool,
    outcome: Option<String>,
}
fn read_for_prompt(c: &BadToolCall) -> &str {
    c.outcome.as_deref().unwrap() // Panic ngay nếu `finished == false`!
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Khóa pha ở cấp kiểu (`Streaming -> Running -> Settled`), 0 byte runtime overhead
use std::marker::PhantomData;

struct Running;
struct Settled;
struct TypedCall<S> {
    outcome: Option<String>,
    _state: PhantomData<S>,
}
impl TypedCall<Running> {
    fn complete(self, out: String) -> TypedCall<Settled> {
        TypedCall { outcome: Some(out), _state: PhantomData }
    }
}
impl TypedCall<Settled> {
    fn outcome(&self) -> &str {
        self.outcome.as_deref().expect("Typestate bảo đảm luôn tồn tại")
    }
}

fn main() {
    let running = TypedCall::<Running> { outcome: None, _state: PhantomData };
    let settled = running.complete("ok".to_string());
    assert_eq!(settled.outcome(), "ok");
}
```

**2. Cắt lát cắt theo `max_bytes` trực tiếp trên `&str` tiếng Việt vs Lùi về `is_char_boundary`:**

```rust,ignore
// ❌ ĐỐI MẪU: Cắt `&text[..max_bytes]` — gặp chữ tiếng Việt đa byte ("ế", "ệ") lập tức panic!
fn unsafe_clip(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes { text } else { &text[..max_bytes] }
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Lùi `end` về đúng ranh giới ký tự UTF-8 hợp lệ
fn safe_clip_utf8(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn main() {
    let vn = "tiếng Việt"; // 'ế' (bytes 2..5) chiếm 3 byte UTF-8
    assert_eq!(safe_clip_utf8(vn, 4), "ti");
}
```

**3. Dùng `f64` cho chi phí & `HashMap` cho tập công cụ/snapshot vs `PicoDollars(u128)` & `BTreeMap`:**
- ❌ **Đối mẫu**: Cộng dồn chi phí bằng `f64` (`0.1 + 0.2 != 0.3`) và lưu `visible_tools` hoặc `MockVfs` trong `HashMap` (thứ tự khóa ngẫu nhiên theo `RandomState` mỗi tiến trình).
- ✅ **Chuẩn mực**: Dùng **`PicoDollars(u128)`** cộng bão hòa để `UsageRecord` thỏa mãn luật **Monoid giao hoán**, và dùng **`BTreeMap`/`BTreeSet`** để `model_tools`, `TreeStore::capture` và `MockRuntime` cho đầu ra giống nhau từng bit.

**4. Dùng `matches!(m, Compaction { .. })` làm mốc nén hoặc cho qua lệnh `shell` động khi có `deny`:**
- ❌ **Đối mẫu**: Tính mốc đã nén bằng mọi `SessionMessage::Compaction` (vô tình khớp chính bản ghi `Running` mới mở ở cuối danh sách, làm `flatten_and_drop_oldest` trả rỗng) hoặc cố chạy `eval` khi `scan_shell` thất bại.
- ✅ **Chuẩn mực**: Chỉ coi **`CompactionStatus::Completed`** là ranh giới lịch sử đã nén, và bắt buộc **`policy.has_deny("shell")`** kích hoạt chế độ đóng an toàn `Err(UnverifiableError)`.

**5. Mở luồng song song mỗi lần wake và bỏ rơi `claimed_at_ms` khi tắt server:**
- ❌ **Đối mẫu**: Mỗi sự kiện `WakeSession` lại sinh thêm một task thực thi độc lập cho cùng một `SessionId`, hoặc xóa `claimed_at_ms` khi server tắt êm khiến phiên đang chạy dở bị bỏ rơi vĩnh viễn.
- ✅ **Chuẩn mực**: Gộp wake qua **`PendingWake::merge`** (`Input` bao trùm `Steer`), giữ `claimed_at_ms` khi `ServerShutdown`, và dùng **`BootRecover`** nối lại thực thi có trần `MAX_RESUME_ATTEMPTS = 10`.

---

## 8. Rào Chắn An Toàn, Giới Hạn Phạm Vi & Bản Đồ Nâng Cấp Production

### Giới hạn phạm vi clean-room của `ch113`
- **Không phụ thuộc I/O thật:** `MockVfs`, `TreeStore`, `MockLlmScript`, `EventFeed` và `MockRuntime` đều nằm thuần trong bộ nhớ để mọi kiểm thử đều tất định trên Linux, macOS và Windows mà không chạm `.git`, không sinh tiến trình con và không mở cổng mạng.
- **Không sao chép mã nguồn gốc:** Toàn bộ mã Rust được thiết kế sạch từ đặc tả hành vi của `anomalyco/opencode` v2.4.5, không mang theo mã TypeScript hay phụ thuộc `npm`/`bun`.

### Bản đồ nâng cấp từng lớp lên Production Rust (ngoài phạm vi `std`)

Khi muốn triển khai mô hình kiến trúc này thành dịch vụ chạy thật, bạn giữ nguyên **99% Lõi Thuần Hàm (`domain` .. `protocol`)** và chỉ thay lớp `MockRuntime` ở Step 10 bằng các crate hệ sinh thái Rust:

| Lớp trong `ch113` (`std` thuần) | Thành phần thay thế ở Production | Tương ứng trong OpenCode thật |
|---|---|---|
| `MockRuntime` + `protocol::Command/Query` + `EventFeed` | `axum` + `tokio` + `tokio-stream` (HTTP/SSE) | `packages/server` (`HttpApiBuilder`, `EventFeed`) |
| `EventLog` + `SessionProjection` | `rusqlite` / `sqlx` (SQLite `WAL`, `0o600`, giao dịch nguyên tử) | `packages/core/src/database/`, `event/sql.ts` |
| `TreeStore` + `MockVfs` | `gix` (gitoxide) hoặc `std::process::Command("git")` với `GIT_INDEX_FILE` tạm + `git pack-objects` | `packages/core/src/snapshot.ts`, `git.ts` |
| Giao diện đầu cuối giả lập | `ratatui` hoặc `opentui` Rust binding | `packages/cli-rs` (`opencode-tui`, 17 workspace crates) |
| `ToolSpec::Shell` giả lập | `portable-pty` + bộ phân tích terminal `vte` / Ghostty VT daemon giữ tiến trình sống qua restart | `packages/process-daemon` (`opencode-pty`) |

---

## 9. Bảng Tra Cứu Lỗi Biên Dịch `rustc` (`E0xxx`) & Bẫy Thiết Kế

### 9.1. Bảng 5 Mã Lỗi `rustc` Tiêu Biểu Khi Mở Rộng `ch113`

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân gốc rễ trong `ch113` | Cách khắc phục chuẩn Rust 2024 |
|---|---|---|---|
| **`E0599`** | `no method named 'outcome' found for struct 'ToolCall<Running>'` | Cố đọc kết quả công cụ khi chưa chuyển sang trạng thái `Settled`, hoặc gọi `.clear()` trên `RevertSession<RevertIdle>` | Chuyển pha tường minh bằng `.complete(...)`/`.fail(...)` hoặc `.stage(...)` trước khi đọc kết quả |
| **`E0382`** | `use of moved value: 'rev'` | Gọi `rev.stage()` (tiêu thụ `self`) hoặc `step(state, ...)` rồi dùng tiếp biến cũ lần thứ hai | Dùng giá trị trả về mới `(next_state, effects)` hoặc `(staged, vfs, summary)` theo luồng sở hữu tuyến tính |
| **`E0502`** | `cannot borrow '*msgs' as mutable because it is also borrowed as immutable` | Vừa giữ tham chiếu tới phần tử trong `projection.messages`, vừa gọi `state.emit_durable(...)` mượn `&mut state` | Trích xuất bản sao/ID cần thiết (`clone()`) để kết thúc mượn bất biến rồi mới gọi `emit_durable` |
| **`E0308`** | `mismatched types: expected 'RevertSession<RevertStaged>', found 'RevertSession<RevertIdle>'` | Trả về hoặc truyền giá trị sai pha Typestate (hoặc nhầm `Policy` với `PermRule`) | Bảo đảm nhánh hàm đi qua đúng hàm chuyển pha trước khi trả kiểu pha đích |
| **`E0277`** | `the trait bound 'BadId: Ord' is not satisfied` | Dùng khóa tùy chỉnh trong `BTreeMap`/`BTreeSet` (như `SessionId`, `LocationRef`) nhưng thiếu `Ord` + `PartialOrd` + `Eq` | Derive đủ `PartialEq, Eq, PartialOrd, Ord` cho kiểu bọc khóa trong `domain` |

> **Lưu ý thêm về `E0369`**: Khi gắn `#[derive(PartialEq)]` lên kiểu chứa `Endo<S>` hoặc `HookFn<Ctx, E>` (bên trong bọc `Rc<dyn Fn(...)>`), `rustc` báo `error[E0369]: binary operation '==' cannot be applied to type 'Rc<dyn Fn(...)>'` — vì closure không so sánh được bằng `==`, hãy kiểm tra hành vi bằng cách chạy `snapshot(initial)` hoặc `run(ctx)` thay vì so sánh hàm!

### 9.2. Chẩn Đoán Đa Dòng `rustc` & Cách Khắc Phục Chuẩn

Đoạn mã dưới đây minh họa trực tiếp cặp lỗi Typestate **`E0599`** và Move/Borrow **`E0382`** + **`E0502`** khi thao tác sai pha trên `RevertSession` và danh sách thông điệp:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa):
use std::marker::PhantomData;

struct RevertIdle;
struct RevertStaged;
struct RevertSession<S>(String, PhantomData<S>);

impl RevertSession<RevertIdle> {
    fn stage(self) -> RevertSession<RevertStaged> {
        RevertSession(self.0, PhantomData)
    }
}

fn bad_flow(rev: RevertSession<RevertIdle>, msgs: &mut Vec<String>) {
    let _staged = rev.stage();
    let _again = rev.stage();           // E0382: `rev` đã bị di chuyển!
    let first = msgs.first();
    msgs.push(format!("{first:?}"));    // E0502: `msgs` vừa bị mượn bất biến bởi `first`!
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0382]: use of moved value: `rev`
  --> src/main.rs:14:18
   |
12 | fn bad_flow(rev: RevertSession<RevertIdle>, msgs: &mut Vec<String>) {
   |             --- move occurs because `rev` has type `RevertSession<RevertIdle>`, which does not implement the `Copy` trait
13 |     let _staged = rev.stage();
   |                       ------- `rev` moved due to this method call
14 |     let _again = rev.stage();
   |                  ^^^ value used here after move

error[E0502]: cannot borrow `*msgs` as mutable because it is also borrowed as immutable
  --> src/main.rs:16:5
   |
15 |     let first = msgs.first();
   |                 ---- immutable borrow occurs here
16 |     msgs.push(format!("{first:?}"));
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
   |     ---- immutable borrow later used here
```

Cách sửa chuẩn Rust 2024 (tạo biến mới theo chuỗi chuyển pha `re_stage` trên `RevertStaged`, và định dạng/clone chuỗi đầu trước khi `push`):

```rust
use std::marker::PhantomData;

struct RevertIdle;
struct RevertStaged;
struct RevertSession<S>(String, PhantomData<S>);

impl RevertSession<RevertIdle> {
    fn stage(self) -> RevertSession<RevertStaged> {
        RevertSession(self.0, PhantomData)
    }
}

impl RevertSession<RevertStaged> {
    fn re_stage(self) -> Self {
        self
    }
}

fn good_flow(rev: RevertSession<RevertIdle>, msgs: &mut Vec<String>) -> RevertSession<RevertStaged> {
    let staged = rev.stage();
    let re_staged = staged.re_stage();
    let summary = format!("{:?}", msgs.first());
    msgs.push(summary);
    re_staged
}

fn main() {
    let rev = RevertSession::<RevertIdle>("ses_1".into(), PhantomData);
    let mut msgs = vec!["hello".to_string()];
    let _staged = good_flow(rev, &mut msgs);
    assert_eq!(msgs.len(), 2);
}
```

### 9.3. Bẫy Thiết Kế & Logic Đặc Thù OpenCode

| Triệu chứng / Bẫy logic | Nguyên nhân gốc rễ | Cách sửa chuẩn trong Rust 2024 |
|---|---|---|
| **`byte index ... is not a char boundary` ở `edit_file_text` / `truncate`** | Lấy offset byte trên chuỗi đã chuẩn hóa Unicode (ví dụ `’` 3 byte bị thay bằng `'` 1 byte) hoặc cắt cứng theo `max_bytes` vào giữa ký tự tiếng Việt | Trong `edit`: ánh xạ theo không gian `char` 1-đổi-1 rồi tra bảng `raw_starts[char_idx]`; trong `truncate`: lùi `end` bằng `text.is_char_boundary(end)` |
| **Nén ngữ cảnh trả `None` ngay bước tràn đầu tiên** | Tìm mốc nén gần nhất bằng `matches!(m, Compaction { .. })` khiến chính bản ghi `Compaction` đang `Running` ở cuối danh sách che mất toàn bộ hội thoại | Chỉ coi `CompactionStatus::Completed` là ranh giới lịch sử đã nén (khớp `previousCompaction` của OpenCode) |
| **Vòng lặp dừng sớm về `Idle` sau `ToolCalls` hoặc `FinishReason::Length`** | Gọi `advance_to_step` với nhánh rẽ tưởng hộp thư trống là kết thúc phiên | Phân tách rõ `Position::Continue` (nếu hết steer vẫn bắt buộc gọi `begin_step`) với `Position::BetweenTurns` (được phép hạ về `Idle`) |
| **Lệnh `eval "..."` lọt qua `ShellScanner` khi có quy tắc `deny`** | Khi phân tích tĩnh thất bại mà vẫn fallback sang hỏi từng trường hợp | Kiểm tra `policy.has_deny("shell")` qua Diễn giải Trừu tượng `ReachableSet` trước; nếu `true`, đóng an toàn bằng `Err(UnverifiableError)` |
| **`clippy::too_many_arguments` trên hàm điều phối (`10/7`)** | Truyền rời từng tham số của một cuộc gọi công cụ vào `dispatch_tool_call` | Gom các trường gắn kết vào một cấu trúc truyền tải nội bộ `ToolCallDispatch` thay vì gắn thuộc tính tắt cảnh báo |

---

## 10. Bài Tập Thực Hành

### Bài 1 — Kiểm chứng Vị nhóm `UsageRecord`, Typestate `ToolCall` & Đồng cấu `EventLog`

Viết hàm `pub fn exercise_domain_and_event_homomorphism()`:
1. Tạo hai `UsageRecord` từ `TokenUsage` và `ModelCostRates`, chứng minh luật đơn vị trái/phải và tính kết hợp/giao hoán qua `Monoid::combine`.
2. Đưa một `ToolCall<Streaming>` qua `finish_input(Some("ticket_1".into()))` rồi `complete`, xác nhận `ToolPartState::settled()` trả `None` khi đang `Running` và trả `Some` khi `Settled`.
3. Chia một chuỗi `DurableEvent` (`SessionCreated`, `SessionRenamed`, `AgentSelected`) thành hai `EventLog` rồi kiểm tra định luật đồng cấu `SessionProjection::replay(&a.concat(&b)) == SessionProjection::replay_from(SessionProjection::replay(&a), b.events())`, đồng thời kiểm tra `reach(Position::Continue { step: 1 }, false, Promotable::Input) == Reach::Steer`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `use domain::*;` và `use event_log::*;`. Nhớ `ToolCall::start` nhận `CallId::parse(...)`, còn `DurableEvent` cần `SessionId::parse(...)` và `LocationRef::parse(...)`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_domain_and_event_homomorphism() {
    use domain::{
        CallId, LocationRef, ModelCostRates, Monoid, PicoDollars, SessionId, TokenUsage,
        ToolCall, ToolPartState, UsageRecord,
    };
    use event_log::{
        DurableEvent, DurableEventKind, EventLog, Position, Promotable, Reach, SessionProjection,
        reach,
    };
    use std::collections::BTreeMap;

    let rates = ModelCostRates {
        input_per_m: 3 * PicoDollars::ONE_USD,
        output_per_m: 15 * PicoDollars::ONE_USD,
        reasoning_per_m: 15 * PicoDollars::ONE_USD,
        cache_read_per_m: 300_000_000_000,
        cache_write_per_m: 3_750_000_000_000,
    };
    let u1 = UsageRecord::from_tokens(
        TokenUsage {
            input: 1_000,
            output: 200,
            reasoning: 0,
            cache_read: 500,
            cache_write: 0,
        },
        &rates,
    );
    let u2 = UsageRecord::from_tokens(
        TokenUsage {
            input: 200,
            output: 50,
            reasoning: 10,
            cache_read: 0,
            cache_write: 100,
        },
        &rates,
    );
    assert_eq!(UsageRecord::empty().combine(&u1), u1);
    assert_eq!(u1.combine(&u2), u2.combine(&u1));

    let cid = CallId::parse("call_ex1").expect("id");
    let running = ToolCall::start(cid, "shell").finish_input(Some("ticket_1".to_string()));
    assert!(ToolPartState::Running(running.clone()).settled().is_none());
    let settled = running.complete("done".to_string(), false, BTreeMap::new());
    assert!(ToolPartState::Settled(settled).settled().is_some());

    let sid = SessionId::parse("ses_ex1").expect("id");
    let loc = LocationRef::parse("/repo/ex1").expect("loc");
    let log_a = EventLog::single(DurableEvent {
        seq: 1,
        aggregate_id: sid.clone(),
        created_ms: 10,
        kind: DurableEventKind::SessionCreated {
            location: loc,
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
        },
    })
    .append(DurableEvent {
        seq: 2,
        aggregate_id: sid.clone(),
        created_ms: 20,
        kind: DurableEventKind::SessionRenamed {
            title: "Ex1".to_string(),
        },
    });
    let log_b = EventLog::single(DurableEvent {
        seq: 3,
        aggregate_id: sid,
        created_ms: 30,
        kind: DurableEventKind::AgentSelected {
            agent: "plan".to_string(),
        },
    });
    let merged = log_a.concat(&log_b);
    assert_eq!(
        SessionProjection::replay(&merged),
        SessionProjection::replay_from(SessionProjection::replay(&log_a), log_b.events())
    );
    assert_eq!(
        reach(Position::Continue { step: 1 }, false, Promotable::Input),
        Reach::Steer
    );
}
```

</details>

---

### Bài 2 — Chính sách `Policy`, Soundness của `ReachableSet` & `ShellScanner` Đóng An Toàn

Viết hàm `pub fn exercise_policy_soundness_and_shell_scanner()`:
1. Dựng `base` có `edit: secret/* -> Deny`, `edit: docs/* -> Ask`, `edit: * -> Allow` ở trước? Hãy đặt sao cho `secret/* -> Deny` và `docs/* -> Ask` nằm sau `read: * -> Allow`, rồi ghép `fallback_to(saved)` với `saved` đặt `edit: * -> Allow` và `read: * -> Deny`. Kiểm tra `secret/a` giữ `Deny`, `docs/a` thành `Allow`, và `read` giữ `Allow`.
2. Chứng minh `wildcard_match("git status", "git status *", false)` trả `true` còn `"git statusx"` trả `false`.
3. Kiểm tra định lý Soundness: với mọi `r` trong `["secret/k", "docs/m", "src/lib.rs"]`, `p.reachable_effects("edit").contains(p.evaluate("edit", r, false).effect)` phải đúng; đồng thời kiểm tra `shell_permission_requests` trả `Err` với `"eval rm"` khi chính sách có luật `deny` cho `"shell"`.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Import `use policy::{PermEffect, PermRule, Policy, shell_permission_requests, wildcard_match};`. Chú ý thứ tự `last-match-wins` trong `Policy::from_rules`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_policy_soundness_and_shell_scanner() {
    use policy::{PermEffect, PermRule, Policy, shell_permission_requests, wildcard_match};

    let base = Policy::from_rules(vec![
        PermRule::new("read", "*", PermEffect::Allow),
        PermRule::new("edit", "secret/*", PermEffect::Deny),
        PermRule::new("edit", "docs/*", PermEffect::Ask),
        PermRule::new("shell", "rm *", PermEffect::Deny),
    ]);
    let saved = Policy::from_rules(vec![
        PermRule::new("edit", "*", PermEffect::Allow),
        PermRule::new("read", "*", PermEffect::Deny),
    ]);
    let combined = base.fallback_to(saved);

    assert_eq!(combined.evaluate("edit", "secret/k", false).effect, PermEffect::Deny);
    assert_eq!(combined.evaluate("edit", "docs/m", false).effect, PermEffect::Allow);
    assert_eq!(combined.evaluate("read", "src/lib.rs", false).effect, PermEffect::Allow);

    assert!(wildcard_match("git status", "git status *", false));
    assert!(wildcard_match("git status -s", "git status *", false));
    assert!(!wildcard_match("git statusx", "git status *", false));

    let reach = combined.reachable_effects("edit");
    for res in ["secret/k", "docs/m", "src/lib.rs"] {
        assert!(reach.contains(combined.evaluate("edit", res, false).effect));
    }
    assert!(combined.has_deny("shell"));
    assert!(shell_permission_requests(&combined, "eval rm", "/app", false).is_err());
}
```

</details>

---

### Bài 3 — Nạp Nóng Plugin Diff Tiền Tố, Rollback & Hoàn Tác Cây Merkle Hai Pha

Viết hàm `pub fn exercise_plugin_rollback_and_merkle_revert()`:
1. Nạp `builtin_plugins()` vào `PluginManager`, sau đó nối thêm một plugin lành mạnh bản `rev 1` rồi thử nạp lại bản `rev 2` trả `Err(...)`. Xác nhận `kept_prefix_len == 3` (giữ nguyên 3 plugin nền), `rolled_back_ids` chứa plugin vừa lỗi, và 7 tác tử tích hợp vẫn nguyên vẹn.
2. Trên `MockVfs` ban đầu (`a.rs = "v1"`, `old.rs = "drop"`), tạo bản chụp `t_start`, sửa thành `vfs_after` (thay `a.rs`, xóa `old.rs`, thêm `new.rs`), dựng thông điệp `User(u1)` và `Assistant` gắn `StepSnapshot { start_tree: t_start, changed_files }`. Gọi `RevertSession::stage`, chứng minh VFS quay về đúng bản đầu, sau đó gọi `.clear` và chứng minh `restored == vfs_after`.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `use plugin::{PluginDefinition, PluginManager, builtin_plugins};` và `use snapshot::{MockVfs, RevertSession, TreeStore};`. `Rc::new(...)` giúp tạo hàm `setup` cho `PluginDefinition`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_plugin_rollback_and_merkle_revert() {
    use domain::{FinishReason, MessageId, SessionId, SessionMessage, StepSnapshot, UsageRecord};
    use plugin::{PluginDefinition, PluginManager, builtin_plugins};
    use snapshot::{MockVfs, RevertSession, TreeStore};
    use std::rc::Rc;

    let mut mgr = PluginManager::new();
    let base = builtin_plugins();
    let extra_ok = PluginDefinition {
        id: "custom.ex3".to_string(),
        revision: 1,
        setup: Rc::new(|mut s| {
            s.tools.insert("custom_tool".to_string());
            Ok(s)
        }),
    };
    let mut defs1 = base.clone();
    defs1.push(extra_ok);
    let _ = mgr.reload_plugins(defs1);

    let extra_bad = PluginDefinition {
        id: "custom.ex3".to_string(),
        revision: 2,
        setup: Rc::new(|_| Err("invalid config".to_string())),
    };
    let mut defs2 = base;
    defs2.push(extra_bad);
    let rep = mgr.reload_plugins(defs2);
    assert_eq!(rep.kept_prefix_len, 3);
    assert_eq!(rep.rolled_back_ids, vec!["custom.ex3".to_string()]);
    assert!(mgr.materialize().tools.contains("custom_tool"));
    assert_eq!(mgr.materialize().agents.len(), 7);

    let mut store = TreeStore::new();
    let vfs0 = MockVfs::new()
        .with_file("a.rs", "v1\n")
        .with_file("old.rs", "drop\n");
    let t_start = store.capture(&vfs0, &[]);
    let vfs_after = vfs0
        .with_file("a.rs", "v2\n")
        .with_file("new.rs", "added\n")
        .without_file("old.rs");
    let t_end = store.capture(&vfs_after, &[]);

    let u1 = MessageId::parse("u1_ex3").expect("id");
    let msgs = vec![
        SessionMessage::User {
            id: u1.clone(),
            seq: 1,
            text: "edit".to_string(),
            files: Vec::new(),
            skills: Vec::new(),
        },
        SessionMessage::Assistant {
            id: MessageId::parse("a1_ex3").expect("id"),
            seq: 2,
            agent: "build".to_string(),
            model: "claude".to_string(),
            parts: Vec::new(),
            finish: Some(FinishReason::Stop),
            usage: UsageRecord::ZERO,
            snapshot: Some(StepSnapshot {
                start_tree: t_start,
                end_tree: Some(t_end),
                changed_files: vec![
                    "a.rs".to_string(),
                    "old.rs".to_string(),
                    "new.rs".to_string(),
                ],
            }),
        },
    ];
    let rev_idle = RevertSession::new(SessionId::parse("ses_ex3").expect("id"));
    let (staged, reverted, _) = rev_idle
        .stage(&mut store, &vfs_after, &msgs, &u1)
        .expect("stage ok");
    assert_eq!(reverted, vfs0);
    let (_, cleared) = staged.clear(&store, &reverted);
    assert_eq!(cleared, vfs_after);
}
```

</details>

---

### Bài 4 — `edit_file_text` 3 Tầng + Giữ CRLF, `apply_patch` Nguyên Tử & Nén 5 Mức

Viết hàm `pub fn exercise_edit_patch_and_progressive_prune()`:
1. Gọi `edit_file_text` trên chuỗi `"dòng 1\r\n“xin chào”\nđoạn 3\r\n"` tìm `"\"xin chào\"\n"` (dấu nháy thường) thay thành `"\"tạm biệt\"\n"`; xác nhận `tier == MatchTier::UnicodeNormalized` và giữ nguyên `\r\n` ở `dòng 1` lẫn `\n` ở dòng thay thế.
2. Dùng `apply_patch` với gói vá hỏng ở tệp thứ hai và kiểm tra lỗi trả về đồng thời xác nhận không có tệp nào thay đổi; sau đó kiểm tra `truncate_tool_output` cắt chuỗi tiếng Việt `"ế ệ "` an toàn UTF-8.
3. Gọi `flatten_and_drop_oldest` trên 3 tin nhắn `User` để xác nhận lượt cũ bị `Omitted` còn lượt mới nhất không bao giờ bị `Omitted`.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Sử dụng `tools::{MatchTier, PatchError, apply_patch, edit_file_text, truncate_tool_output}` và `compaction::{PruneLevel, flatten_and_drop_oldest}`.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_edit_patch_and_progressive_prune() {
    use compaction::{PruneLevel, flatten_and_drop_oldest};
    use domain::{MessageId, SessionMessage};
    use snapshot::MockVfs;
    use tools::{MatchTier, PatchError, apply_patch, edit_file_text, truncate_tool_output};

    let src = "dòng 1\r\n“xin chào”\nđoạn 3\r\n";
    let res = edit_file_text(src, "\"xin chào\"\n", "\"tạm biệt\"\n", false).expect("tier 2");
    assert_eq!(res.tier, MatchTier::UnicodeNormalized);
    assert_eq!(res.content, "dòng 1\r\n\"tạm biệt\"\nđoạn 3\r\n");

    let vfs = MockVfs::new()
        .with_file("f1.rs", "fn one() {}\n")
        .with_file("f2.rs", "fn two() {}\n");
    let bad_patch = "*** Begin Patch\n*** Update File: f1.rs\n@@\n-fn one() {}\n+fn one_v2() {}\n*** Update File: f2.rs\n@@\n-fn missing() {}\n+fn two_v2() {}\n*** End Patch\n";
    assert!(matches!(
        apply_patch(&vfs, bad_patch),
        Err(PatchError::HunkMismatch { .. })
    ));

    let vn = "tiếng Việt ế ệ ".repeat(10);
    let trunc = truncate_tool_output(&vn, 100, 17, ".opencode/tool-output/tool_ex4");
    assert!(trunc.truncated);
    assert_eq!(trunc.spill.expect("spill").full_text, vn);

    let msgs = vec![
        SessionMessage::User {
            id: MessageId::parse("e1").expect("id"),
            seq: 1,
            text: "Old heavy prompt ".repeat(30),
            files: Vec::new(),
            skills: Vec::new(),
        },
        SessionMessage::User {
            id: MessageId::parse("e2").expect("id"),
            seq: 2,
            text: "Second old prompt ".repeat(20),
            files: Vec::new(),
            skills: Vec::new(),
        },
        SessionMessage::User {
            id: MessageId::parse("e3").expect("id"),
            seq: 3,
            text: "Latest prompt".to_string(),
            files: Vec::new(),
            skills: Vec::new(),
        },
    ];
    let pruned = flatten_and_drop_oldest(&msgs, 0, 26, 8).expect("prune ok");
    assert!(pruned.omitted_exchanges >= 1);
    assert_ne!(*pruned.exchange_levels.last().expect("non-empty"), PruneLevel::Omitted);
    assert!(pruned.text.contains("Latest prompt"));
}
```

</details>

---

### Bài 5 — Phục Hồi Sau Sập `BootRecover`, Cô Lập `LocationRef` & `EventFeed` SSE

Viết hàm `pub fn exercise_crash_recovery_location_and_sse()`:
1. Tạo `MockRuntime` và chạy một bước gọi công cụ `read` đang treo dở bằng `coordinator::step`, rồi phát `InputEvent::ServerShutdown` để xác nhận `claimed_at_ms.is_some()`. Sau đó đẩy qua `rt.dispatch(InputEvent::BootRecover { .. })` để chứng minh `Synthetic` thông báo khôi phục được chèn, phiên về `IdleOutcome::Succeeded`, và `claimed_at_ms` + `resume_attempts` trở về rỗng/`0`.
2. Kiểm tra `protocol::handle_query` từ chối truy vấn khác `LocationRef` bằng `ProtocolError::LocationMismatch`.
3. Kiểm tra `EventFeed` với thuê bao chậm dung lượng `2` và thuê bao khỏe dung lượng `16`: đẩy 3 sự kiện `session.moved` và `tick_heartbeat(15_000)` để xác nhận thuê bao chậm trả `EventFeedError::SubscriberOverflow` còn thuê bao khỏe vẫn nhận đủ khung `server.connected`, `session.moved` và `: heartbeat\n\n`.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Dùng `coordinator::{CoreState, InputEvent, step}`, `protocol::{EventFeed, EventFeedError, HEARTBEAT_INTERVAL_MS, ProtocolError, PublicBusEvent, Query, handle_query}` và `runtime::MockRuntime`.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_crash_recovery_location_and_sse() {
    use coordinator::{CoreState, InputEvent, step};
    use domain::{
        CallId, FinishReason, IdleOutcome, LocationRef, MessageId, SessionId, SessionMessage,
        UsageRecord,
    };
    use event_log::{Delivery, InboxKind};
    use protocol::{
        EventFeed, EventFeedError, HEARTBEAT_INTERVAL_MS, ProtocolError, PublicBusEvent, Query,
        handle_query,
    };
    use runtime::MockRuntime;
    use snapshot::MockVfs;
    use std::collections::BTreeMap;
    use tools::ToolSpec;

    let loc_a = LocationRef::parse("/ws/a").expect("loc");
    let loc_b = LocationRef::parse("/ws/b").expect("loc");
    let mut rt = MockRuntime::new(loc_a.clone(), MockVfs::new().with_file("a.rs", "fn a() {}"));
    let sid = SessionId::parse("ses_ex5").expect("id");

    let (s1, _) = step(
        std::mem::replace(&mut rt.state, CoreState::new(Default::default(), BTreeMap::new())),
        InputEvent::CreateSession {
            session_id: sid.clone(),
            location: loc_a.clone(),
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
            now_ms: 1,
        },
    );
    let (s2, _) = step(
        s1,
        InputEvent::EnqueuePrompt {
            session_id: sid.clone(),
            msg_id: MessageId::parse("u_ex5").expect("id"),
            kind: InboxKind::User {
                text: "read a.rs".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 2,
        },
    );
    let ast_id = s2.sessions[&sid]
        .execution
        .as_ref()
        .expect("slot")
        .active_msg_id
        .clone()
        .expect("msg");
    let (s3, _) = step(
        s2,
        InputEvent::LlmStepFinished {
            session_id: sid.clone(),
            msg_id: ast_id,
            text: "reading".to_string(),
            reasoning: None,
            tool_calls: vec![(
                CallId::parse("c_ex5").expect("id"),
                "read".to_string(),
                ToolSpec::Read {
                    path: "a.rs".to_string(),
                    offset: 1,
                    limit: 5,
                },
                "{}".to_string(),
            )],
            finish: FinishReason::ToolCalls,
            usage: UsageRecord::ZERO,
            now_ms: 3,
        },
    );
    let (s_down, _) = step(s3, InputEvent::ServerShutdown { now_ms: 4 });
    assert!(s_down.sessions[&sid].projection.claimed_at_ms.is_some());

    rt.state = s_down;
    rt.dispatch(InputEvent::BootRecover { now_ms: 5 });
    let proj = &rt.state.sessions[&sid].projection;
    assert!(proj.claimed_at_ms.is_none());
    assert_eq!(proj.resume_attempts, 0);
    assert!(matches!(
        proj.messages.last(),
        Some(SessionMessage::Idle {
            outcome: IdleOutcome::Succeeded,
            ..
        })
    ));

    let iso_err = handle_query(
        &rt.state,
        Query::GetSession {
            session_id: sid,
            location: loc_b.clone(),
        },
    )
    .unwrap_err();
    assert!(matches!(iso_err, ProtocolError::LocationMismatch { .. }));

    let mut feed = EventFeed::new();
    feed.subscribe("slow_ex5", 2, Some(loc_a.clone()), None);
    feed.subscribe("fast_ex5", 16, Some(loc_b.clone()), None);
    for id in 1..=3 {
        feed.publish(&PublicBusEvent {
            id,
            location: loc_a.clone(),
            also_location: Some(loc_b.clone()),
            event_type: "session.moved".to_string(),
            payload_json: "{}".to_string(),
        });
    }
    assert!(matches!(
        feed.drain_frames("slow_ex5"),
        Err(EventFeedError::SubscriberOverflow { capacity: 2, .. })
    ));
    assert!(feed.tick_heartbeat(HEARTBEAT_INTERVAL_MS));
    let frames = feed.drain_frames("fast_ex5").expect("fast ok");
    assert!(frames[0].contains("server.connected"));
    assert!(frames.iter().any(|f| f.contains("session.moved")));
    assert_eq!(frames.last().map(String::as_str), Some(": heartbeat\n\n"));
}
```

</details>

---

## 11. Tóm Tắt, Checklist Hoàn Thành & Nguồn Mã Nguồn Thật

- **Lõi Thuần Hàm tổng quát:** Tách 100% logic nghiệp vụ vào `step(CoreState, InputEvent) -> (CoreState, Vec<Effect>)`, giữ vỏ mệnh lệnh tất định `MockRuntime` hoàn toàn cô lập ở lớp ngoài cùng.
- **Nhật ký sự kiện & Biên hộp thư:** `EventLog<DurableEvent>` đóng vai trò chân lý (Free Monoid), hình chiếu đọc `SessionProjection` gấp giao dịch qua catamorphism, còn `reach(at, entering, promotable)` phân tách rạch ròi `Steer` và `Queue`.
- **Phân quyền đại số & Đóng an toàn:** `Policy` (`Rules`/`Override`/`Fallback`) kết hợp dàn nối `Allow < Ask < Deny` và Diễn giải Trừu tượng `ReachableSet` giúp ẩn công cụ bị cấm tuyệt đối và buộc `ShellScanner` thất bại an toàn trên lệnh động khi có `deny`.
- **An toàn kiểu & Bền vững trạng thái:** Typestate `ToolCall` ngăn công cụ chưa khép lọt vào prompt; Merkle `TreeStore` + `RevertSession` chứng minh `clear(stage(vfs)) == vfs`; nén lũy tiến 5 mức giữ lại lượt mới nhất; `RunCoordinator` bảo vệ bằng write-ahead claim và 5 rào chắn vòng lặp.

### Checklist hoàn thành Chương 113

- [x] `code/ch113/Cargo.toml` dùng Rust 2024 thuần `std`, `[dependencies]` hoàn toàn trống.
- [x] `code/ch113/src/main.rs` khai báo `#![forbid(unsafe_code)]`, không `#![allow(dead_code)]`, 0 cảnh báo dưới `RUSTFLAGS="-D warnings"` và `clippy --all-targets -- -D warnings`.
- [x] 45/45 kiểm thử đơn vị vượt qua, chứng minh đủ Monoid, Fold Homomorphism, Soundness `ReachableSet`, Round-trip Merkle `clear(stage(vfs)) == vfs`, `edit` 3 tầng + LCS, nén 5 mức, 5 phanh vòng lặp và `EventFeed` SSE.
- [x] 3/3 điểm kiểm tra tư duy chủ động, bảng đối chiếu liên ngôn ngữ, hộp đối mẫu Effective Rust (`❌` vs `✅`) và bảng tra cứu `rustc` (`E0xxx`).
- [x] 5/5 lời giải bài tập biên dịch sạch qua `rustc --edition 2024 --crate-type lib` trong `mod sol { use super::*; ... }`.
- [x] 0 span KaTeX lỗi và 0 thẻ HTML/generic trần ngoài backticks.

### Nguồn chuẩn và đọc tiếp

- [anomalyco/opencode (GitHub, commit `5bfde9dd9d87`, v2.4.5, MIT)](https://github.com/anomalyco/opencode): kho nguồn chính thức của OpenCode (tách biệt với `opencode-ai/opencode` Go đã lưu trữ), gồm các tệp thiết kế lõi `packages/core/src/session/{projector,inbox,run-coordinator,compaction,revert}.ts`, `permission/policy.ts`, `shell/permissions.ts`, `plugin.ts`, `tool/plugin/edit.ts`, `packages/server/src/event-feed.ts` và hai workspace Rust `packages/cli-rs`, `packages/process-daemon`.
- Kiến thức nền tảng liên kết: `Chương 18`–`Chương 20` (Monoid, Kleisli, Newtype, Typestate), `Chương 86` (`PicoDollars`, KV-cache), `Chương 87` (công cụ & quyền) và `Chương 89` (WAL & nhật ký bền vững).

Chương trước: [Chương 112 — Red Team Capstone II: Tác tử Đa Module Tự Hành, Điều Phối Scope/Checkpoint, Đối Kháng Red-vs-Blue & Báo Cáo End-to-End](chuong_112.md) · Chương tiếp theo: [Chương 114 — Xây Dựng Oh-My-OpenCode Từ Đầu](chuong_114.md). Tiếp tục theo [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Gary Bernhardt — *Functional Core, Imperative Shell* (SCNA, 2012) & Greg Young — *CQRS Documents and Event Sourcing*.
2. Gérard Huet — *The Zipper* (Journal of Functional Programming 7(5), 1997): duyệt và chỉnh sửa cấu trúc cây bất biến.
3. Các kho mã nguồn mở tham chiếu clean-room: `anomalyco/opencode` (MIT), `every-app/open-seo` (MIT), `nexu-io/open-design` (Apache-2.0).
