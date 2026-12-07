# Chương 116: Xây Dựng Pi Từ Đầu — Tối Giản 4 Công Cụ, Chuyển Ngữ Cảnh Đa Nhà Cung Cấp, Cây Phiên JSONL & Bộ Kết Xuất TUI Vi Sai (Building Pi from Scratch: 4-Tool Core, Cross-Provider Handoff, JSONL Tree & Differential TUI)

> **Phạm vi clean-room & truy xuất mã nguồn thật:** Toàn bộ crate `code/ch116` được viết lại từ số không bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `[dependencies]` trống hoàn toàn, không dùng `unsafe`, không mạng, không đọc/ghi đĩa thật, không đồng hồ tường). Kiến trúc và các bất biến trong chương được rút trực tiếp từ mã nguồn `https://github.com/earendil-works/pi` (`v1.8.0` tại commit `38884a82562f5dade0a86ba838e3c6c32c440462` — chuyển hướng HTTP 301 từ `badlogic/pi-mono`). Mọi lời gọi mô hình, công cụ shell/tệp và đầu cuối ANSI đều chạy tất định trên `MockLlm`, `InMemoryFsOps` và `MockTerminal`.

---

## 1. Giới thiệu, phạm vi clean-room & mục tiêu học tập

Nếu Chương 113–115 bóc tách cách những harness lớn quản trị phân quyền chính sách, điều phối đa tác tử và hạt nhân phản ứng phức hợp, thì **Pi** (`earendil-works/pi`) đại diện cho thái cực đối lập nhưng đầy sức mạnh: **chủ nghĩa tối giản triệt để (*radical minimalism*)** — cung cấp vừa đủ nguyên thủy thuần khiết để người dùng tự lắp ghép mọi quy trình qua extension, thay vì đóng cứng subagent hay chế độ lập kế hoạch vào lõi.

Bề mặt công cụ mặc định của Pi khi viết mã chỉ gồm **đúng 4 công cụ**: `read`, `write`, `edit`, `bash`. Thế nhưng đằng sau vẻ giản dị ấy là bốn cỗ máy đại số tinh xảo giúp tác tử chạy bền bỉ giữa nhiều nhà cung cấp mô hình, rẽ nhánh hội thoại như Git không mất lịch sử, bảo vệ tiền tố prompt-cache qua mọi hook mở rộng và vẽ lại giao diện đầu cuối không nhấp nháy.

### Tiên quyết & tham chiếu chéo

Chương này kế thừa trực tiếp hai trụ cột đã học trong giáo trình (không lặp lại khái niệm sơ khai):
- **Lập trình hàm & luật đại số** ([Chương 13–20](chuong_13.md) và [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md)): Vị nhóm (`Monoid`), Máy Mealy (`(State, Event) -> (State, Vec<Effect>)`), Phép biến đổi tự nhiên (*Natural Transformation*), Con trỏ cây (*Zipper Cursor*), và `std::ops::ControlFlow` cho đường ống Kleisli.
- **Kỹ nghệ harness & kinh tế học ngữ cảnh** ([Chương 86–91](chuong_86.md), [Chương 113](chuong_113.md), [Chương 114](chuong_114.md), [Chương 115](chuong_115.md)): tiền tố KV-cache, nén ngữ cảnh nhiều tầng và tách biệt Lõi Thuần Hàm / Vỏ Mệnh Lệnh.

### Mục tiêu học tập đo được

Hoàn tất chương này và chạy xanh toàn bộ 45 bài kiểm thử của `code/ch116`, bạn có thể:

1. **Dựng `pi-ai` Core thuần hàm:** cài hàng đợi `FifoQueue<T>` hai ngăn xếp đạt `O(1)` khấu hao, máy Mealy `reduce_stream_event`, Vị nhóm tái lập trạng thái `SystemState` / `ToolDelta` (`resolve_transcript_tools`), và phép biến đổi 2 lượt `transform_messages_for_model` cho phép đổi nóng mô hình giữa phiên (Claude ↔ OpenAI ↔ mô hình chỉ văn bản) mà không vi phạm ràng buộc wire.
2. **Thiết kế máy trạng thái hàng đợi kép `pi-agent-core`:** tách rõ `Steering` (ưu tiên cao, chiếm quyền giữa chừng) khỏi `FollowUp` (chỉ rút ở biên nghỉ `Idle`) trong `step_agent`, chặn thực thi tool call bị cắt cụt khi `StopReason::Length`, và phát `ToolExecutionEnd` theo thứ tự hoàn thành song song trong khi ghi `ToolResult` theo đúng thứ tự nguồn.
3. **Vận hành cây phiên bất biến `SessionTree` JSONL v3:** thêm bản ghi chỉ-thêm có con trỏ `leaf`, thực hiện `branch` / `reset_leaf` / `branch_with_summary` / `create_branched_session`, áp dụng `ContextEdit` cục bộ theo nhánh, tìm điểm cắt nén `find_cut_point` không bao giờ chẻ đôi `ToolCall`/`ToolResult`, và tính tổ tiên chung sâu nhất `common_ancestor` (LCA) kèm Vị nhóm `FileOps`.
4. **Cài lõi 4 công cụ & đường ống `ControlFlow`:** triển khai `read` (cắt đầu `truncate_head`), `write`, `edit` (nhiều phép thay thế không chồng lấn, khớp mờ, bảo toàn BOM + CRLF), `bash` (cắt đuôi `truncate_tail`) qua trait `ToolOps`, diff các mục XML của system prompt, và cưỡng chế bất biến `restore_system_messages` qua hook.
5. **Chứng minh bộ kết xuất TUI vi sai `diff_screen`:** bọc mảnh vá dòng bẩn trong `CSI ?2026h` / `CSI ?2026l`, định vị con trỏ phần cứng qua APC `CURSOR_MARKER`, lùi về `FullRedraw` khi thay đổi chạm vùng scrollback (`first_changed < viewport_top`), và kiểm chứng **Luật Tương Đương Framebuffer** `apply_ops(prev, diff_screen(prev, next, top, wc)) == next`.

---

## 2. Hình tượng hóa đời sống & Kiến trúc tổng thể

Hãy hình dung **một trạm điều phối dịch thuật sân khấu kiêm thợ sửa chữ lành nghề**:

1. **Phiên dịch viên đa ngữ cảnh (`pi-ai`):** Đang làm việc với diễn giả A (thích nghĩ thầm bằng tiếng nội bộ và đánh số micro dài 450 ký tự có dấu gạch dọc), khán giả muốn đổi sang diễn giả B (chỉ chấp nhận số micro ngắn bằng chữ-số, không chấp nhận suy nghĩ thầm của người khác, và không nhìn được ảnh). Trước khi đưa kịch bản cho diễn giả B, người điều phối quét đúng **2 lượt**: lượt 1 tẩy suy nghĩ thầm của A, quy chuẩn mã micro và thay ảnh bằng mô tả chữ; lượt 2 xóa mọi câu nói dở dang bị ngắt và đóng mọi câu hỏi treo chưa có trả lời.
2. **Hộp thư Khẩn vs Hộp thư Hậu cần (`pi-agent-core`):** Trong lúc thợ đang vặn 2 con ốc song song, nếu đạo diễn hô *"Khoan, kiểm tra đầu ốc trước!"* (`Steering`), hộp thư Khẩn chen vào ngay trước lượt nói tiếp theo; còn lời nhắc *"Sau khi xong hết hãy dọn bàn"* (`FollowUp`) nằm yên cho đến khi thợ hoàn tất hết công việc.
3. **Sổ cái cây phân nhánh & Dấu trang (`SessionTree`):** Thay vì tẩy xóa trang cũ, thợ luôn viết nối xuống cuối sổ kèm mã dòng cha (`parentId`). Muốn quay lại ngã rẽ cũ (`/tree`), thợ chỉ dời chiếc kẹp sách (`leaf`). Khi bỏ một nhánh cũ, trợ lý đi ngược từ hai kẹp sách tìm nút ngã ba chung sâu nhất (**LCA**) rồi tóm tắt đúng nhánh vừa rời bỏ.
4. **Bảng thông báo chỉ lau đúng dòng thay đổi (`pi-tui`):** Trên bảng đèn có 100 dòng, nếu chỉ vòng quay spinner ở dòng 99 đổi từ `[|]` sang `[/]`, người trực bảng kéo rèm đồng bộ (`BeginSync`), lau sạch đúng dòng 99, viết ký tự mới rồi mở rèm (`EndSync`). Nhưng nếu dòng cần sửa đã trôi khuất lên phần cuộn trên bảng (`first_changed < viewport_top`), anh ta buộc phải lau lại toàn bảng (`FullRedraw`) để giữ nguyên sự nhất quán với lịch sử cuộn.

```text
  [ Vỏ Mệnh Lệnh Tất Định: MockLlm · InMemoryFsOps · MockTerminal ]
                 │ AgentInput / StreamEvent        ▲ Vec<AgentEffect> / Vec<TermOp>
                 ▼                                 │
  ┌────────────────────────────────────────────────────────────────────────────┐
  │                 LÕI THUẦN HÀM PI (Pure std Rust 2024, Zero I/O)            │
  │                                                                            │
  │  Step 1 pi-ai     : FifoQueue<T> ─▶ reduce_stream_event (Mealy)            │
  │                     SystemState Monoid + 2-Pass transform_messages         │
  │  Step 2 pi-agent  : PendingQueue (Steering / FollowUp) ─▶ step_agent       │
  │  Step 3 Session   : SessionTree JSONL v3 + ContextEdit + find_cut_point    │
  │                     + LCA common_ancestor / abandoned_branch / FileOps     │
  │  Step 4 4-Tools   : read / write / edit (BOM+CRLF+fuzzy) / bash over ToolOps│
  │                     + SystemPrompt diff + ControlFlow restore_system_msgs  │
  │  Step 5 pi-tui    : diff_screen(prev, next, viewport_top, width_changed)   │
  └────────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Bóc tách mã nguồn thật `earendil-works/pi` & Bản chất Lập trình hàm

Bảng dưới đây đối chiếu trực tiếp các tệp TypeScript cốt lõi trong kho `earendil-works/pi` (`v1.8.0`, SHA `38884a82562f5dade0a86ba838e3c6c32c440462`) với cấu trúc đại số thuần hàm tương ứng trong `code/ch116/src/main.rs`:

| Gói & Tệp nguồn thật trong `pi` | Biểu tượng gốc đã kiểm chứng | Bản chất Lập trình hàm | Thành phần Rust 2024 trong `code/ch116` |
|---|---|---|---|
| `packages/ai/src/utils/event-stream.ts` | `FifoQueue`, `EventStream` | Hàng đợi 2 ngăn xếp `O(1)` khấu hao + máy Mealy fold | `FifoQueue<T>`, `reduce_stream_event`, `fold_stream` |
| `packages/ai/src/utils/transcript.ts` | `getCurrentSystemMessage`, `getToolStateChanges`, `resolveTranscriptTools` | Vị nhóm (*Monoid*) phát lại delta hệ thống & công cụ | `SystemState`, `replay_system_state`, `diff_tool_declarations`, `resolve_transcript_tools` |
| `packages/ai/src/api/transform-messages.ts` | `transformMessages`, `splitErrorToolResultImages`, `downgradeUnsupportedImages` | Phép biến đổi tự nhiên (*Natural Transformation*) 2 lượt | `transform_messages_for_model`, `split_error_tool_result_images`, `normalize_anthropic_tool_id` |
| `packages/agent/src/agent.ts`, `agent-loop.ts` | `PendingMessageQueue`, `runLoop`, `failToolCallsFromTruncatedMessage`, `executeToolCallsParallel` | Máy trạng thái TEA `(State, Input) -> (State, Vec<Effect>)` | `PendingQueue`, `QueueMode`, `AgentMachine`, `step_agent` |
| `packages/coding-agent/src/core/session-manager.ts` | `SessionManager`, `CURRENT_SESSION_VERSION = 3`, `buildContextEntries`, `buildSessionProjection`, `createBranchedSession` | Cây bền vững chỉ-thêm + con trỏ Zipper + catamorphism | `SessionTree`, `EntryId`, `EntryPayload`, `ContextReplacement`, `to_jsonl` / `from_jsonl` |
| `packages/coding-agent/src/core/compaction/{compaction,branch-summarization,utils}.ts` | `findCutPoint`, `collectEntriesForBranchSummary`, `FileOperations` | Duyệt ngược bảo toàn cặp `ToolCall`/`ToolResult` + LCA + Vị nhóm | `find_cut_point`, `common_ancestor`, `abandoned_branch`, `FileOps` |
| `packages/coding-agent/src/core/tools/{index,read,write,edit,edit-diff,bash,truncate}.ts` | `createCodingTools`, `applyEditsToNormalizedContent`, `fuzzyFindText`, `applyReplacementsToOriginal` | Đa hình giao ước (*Typeclass/Trait*) `ToolOps` + vá chuỗi thuần | `ToolOps`, `InMemoryFsOps`, `execute_core_tool`, `apply_edits_preserving_bom_and_crlf` |
| `packages/coding-agent/src/core/{system-prompt,extensions/runner}.ts` | `buildSystemPromptSections`, `diffSystemPromptSections`, `restoreSystemMessages` | Ghép Kleisli qua `ControlFlow` + bảo toàn bất biến dẫn đầu | `build_system_prompt_sections`, `diff_system_prompt_sections`, `ExtensionRunner`, `restore_system_messages` |
| `packages/tui/src/{tui-main-screen,tui}.ts` | `TuiMainScreen.doRender`, `CURSOR_MARKER` (`\x1b_pi:c\x07`) | Sai phân mảng thuần túy `diff_screen` + quy đổi `TermOp` | `diff_screen`, `diff_screen_with_cursor`, `extract_cursor_position`, `MockTerminal`, `apply_ops` |

> **Ghi chú đối chiếu kiến trúc:** Pi còn chứa thêm `packages/env/daemon` (một daemon SSH bằng Rust 2024) và các gói phụ trợ như `pi-schema`, `pi-mcp`, `pi-codemode`, `pi-durable`. Chương này tập trung hoàn toàn vào **5 tầng lõi bất biến** (`ai`, `agent`, `session+compaction`, `4 tools+hooks`, `tui`) để giữ crate gọn, sạch và tự chứa 100%.

---

## 4. Mô hình dữ liệu & Bất biến trước thuật toán

Trong Rust 2024, thiết kế đúng **Newtype**, **ADT** và **Vị nhóm** biến các lỗi phổ biến (cắt cụt JSON vẫn chạy tool, orphan `ToolCall` gây lỗi HTTP 400, hook làm rơi system prompt, rách khung hình đầu cuối) thành **trạng thái không thể biểu diễn hoặc bị từ chối ở biên thuần**.

### 4.1 Định danh & Đại số kiểu đóng kín

- **`EntryId(pub String)`**: Newtype bọc định danh nút phiên, cài `Ord` + `Eq` + `Hash` để tra cứu trong `BTreeMap<EntryId, usize>` tất định theo thứ tự từ điển (không bao giờ phụ thuộc seed ngẫu nhiên của `HashMap`).
- **`ContentBlock`**: Tổng đại số (`enum`) khép kín gồm `Text` (kèm `text_signature`), `Thinking` (kèm `thinking_signature` và cờ `redacted`), `Image`, và `ToolCall` (kèm `thought_signature`). Nhờ vậy trình biên dịch ép vét cạn mọi nhánh khi chuyển đổi giữa nhà cung cấp.
- **`AgentMessage` vs `Message`**: `AgentMessage` ở tầng vòng lặp cho phép mang thêm `Custom`, `BranchSummary`, `CompactionSummary` và `BashExecution` (`exclude_from_context`), và chỉ chuyển qua `convert_to_llm` thành `Vec<Message>` tại đúng ranh giới `CallLlm`.

### 4.2 Ba Vị nhóm (Monoids) cốt lõi

1. **`Usage`**: Phần tử đơn vị `Usage::ZERO`; phép hợp `combine` cộng từng thành phần `input`, `output`, `cache_read`, `cache_write`.
2. **`SystemState`**: Phần tử đơn vị `SystemState::empty()`; phép gấp `apply_delta` phát lại tuần tự `SystemMessage` theo thứ tự xuất hiện (`content` nối bằng `\n\n`, `sections` vá khóa `Some(v)`/`None`, `tools_removed` gỡ trước `tools_added`).
3. **`FileOps`**: Phần tử đơn vị `FileOps::empty()`; phép hợp `combine` lấy hợp `BTreeSet` trên `read`, `written`, `edited`. Khi xuất kết quả qua `compute_lists()`, tệp vừa được đọc vừa được sửa **chỉ** nằm trong `modified` (`read \ (written U edited)`), giúp danh sách tệp qua nhiều lần nén hoặc tóm tắt nhánh lồng nhau luôn giữ tính giao hoán và lũy đẳng.

### 4.3 Năm bất biến bất khả xâm phạm

| # | Bất biến | Nơi cưỡng chế |
|---|---|---|
| **I1** | Mọi `ToolCall` đi qua biên nhà cung cấp phải có `ToolResult` tương ứng trước mọi lượt `User`/`Assistant` mới hoặc cuối biên bản, với `ToolCall::id` hợp chuẩn. | `transform_messages_for_model` (Lượt 1 & Lượt 2) |
| **I2** | Công cụ sinh từ lượt có `StopReason::Length` tuyệt đối không được thực thi; mọi `ToolCall` song song trả kết quả theo thứ tự nguồn `source_index`. | `step_agent` (`AgentInput::StreamFinished` & `ToolBatchCompleted`) |
| **I3** | Điểm cắt nén `find_cut_point` không bao giờ cắt ở `ToolResult` (không được tách `ToolResult` khỏi `Assistant` chứa `ToolCall` của nó). | `is_cut_point_message` + `find_cut_point` |
| **I4** | Không một `ContextHook` nào có thể vô tình xóa `SystemMessage` hoặc danh sách công cụ dẫn đầu. | `restore_system_messages` sau từng hook |
| **I5** | Với mọi cặp khung hình `(prev, next)`, chuỗi `TermOp` sinh bởi `diff_screen` khi áp lên `prev` qua `MockTerminal` phải tái tạo chính xác `next` từng dòng một. | `apply_ops(prev, diff_screen(prev, next, top, wc)) == next` |

---

## 5. Xây dựng từng bước từ số không (Step 1 → Step 6)

### Step 1 (`pi-ai` Core): `FifoQueue<T>`, Mealy Fold & `transform_messages_for_model`

Thay vì dùng hàng đợi vòng lớn hoặc đảo mảng `O(n)` ở `Vec::remove(0)`, Pi cài `FifoQueue<T>` bằng hai ngăn xếp `incoming` và `outgoing`: mọi phép `enqueue` đẩy vào `incoming` (`O(1)`), và chỉ khi `outgoing` rỗng thì `dequeue` mới dốc ngược toàn bộ `incoming` sang `outgoing` — đạt `O(1)` khấu hao vì mỗi phần tử chỉ chuyển ngăn xếp tối đa một lần.

```rust
pub struct MiniFifo<T> {
    incoming: Vec<T>,
    outgoing: Vec<T>,
}

impl<T> MiniFifo<T> {
    pub fn push(&mut self, value: T) {
        self.incoming.push(value);
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.outgoing.is_empty() {
            while let Some(v) = self.incoming.pop() {
                self.outgoing.push(v);
            }
        }
        self.outgoing.pop()
    }
}
```

Trên nền `FifoQueue<StreamEvent>`, `reduce_stream_event` thực hiện phép gấp Mealy Machine biến các mảnh `ThinkingDelta`, `TextDelta` và `ToolCallArgsDelta` thành `PartialAssistant` và chốt thành `AssistantMessage` khi gặp `Done` hoặc `Error`.

Tiếp đó, `transform_messages_for_model` thực thi **chính xác 2 lượt chuyển đổi**:
- **Lượt 1 (Chuẩn hóa theo năng lực mô hình đích):**
  - Nếu `!target.supports_images`: nén mọi dải `Image` liên tiếp trong `User` và `ToolResult` thành một khối văn bản placeholder duy nhất.
  - Nếu `a.model != target.model` (*cross-provider*): loại toàn bộ khối `Thinking` ngoại lai (tránh rò rỉ suy luận nội bộ thành văn bản thường hoặc lỗi xác thực chữ ký), tước `text_signature` và `thought_signature`, đồng thời ánh xạ `ToolCall::id` qua `normalize_id` (ví dụ chuyển ID 450 ký tự có dấu `|` của OpenAI Responses sang chuẩn ASCII 1..64 ký tự với FNV-1a suffix) và cập nhật `ToolResult::tool_call_id` theo bảng ánh xạ.
  - Ngược lại, nếu cùng mô hình gốc (`same_model`), giữ nguyên các khối `Thinking` đã mã hóa (`redacted`) hoặc có `thinking_signature` để phục hồi chuỗi lập luận.
- **Lượt 2 (Vá cấu trúc & đóng orphan tool call):**
  - Bỏ qua các lượt `Assistant` có `StopReason::Error` hoặc `StopReason::Aborted` để tránh lỗi API kiểu *"reasoning without following item"*.
  - Nếu `target.splits_error_tool_images == true` (Anthropic / Bedrock Claude), `split_error_tool_result_images` rút ảnh khỏi các `ToolResult` có `is_error == true` thành placeholder văn bản, rồi gom thành một tin nhắn `User` ngay sau lô kết quả công cụ của lượt đó.
  - Giữ các `SystemMessage` xen giữa trong `held_system_messages` suốt thời gian `pending_calls` còn mở, rồi xả chúng ngay sau `close_pending_tool_calls` (tạo `ToolResult` lỗi `"No result provided"` cho mọi `ToolCall` bị ngắt bởi lượt `User`/`Assistant` mới hoặc EOF).

Quy tắc định dạng mã công cụ Anthropic (viết trong khối `text` để tránh ký tự neo regex làm nhiễu parser văn xuôi):

```text
Anthropic tool_call.id pattern: ^[a-zA-Z0-9_-]{1,64}$
```

---

### Step 2 (`pi-agent-core`): Hàng đợi kép `Steering`/`FollowUp` & `step_agent`

Lõi tác tử của Pi tách khỏi runtime bất đồng bộ bằng chữ ký thuần hàm:

```text
step_agent(AgentMachine, AgentInput) -> (AgentMachine, Vec<AgentEffect>)
```

Kiến trúc vòng lặp kép trong `agent-loop.ts` ánh xạ sang `step_agent` qua hai hàng đợi bất biến `PendingQueue` (mỗi hàng hỗ trợ `QueueMode::OneAtATime` hoặc `QueueMode::All`):

```text
  OUTER LOOP (FollowUp chỉ rút khi vòng trong hoàn tất)
   └─▶ INNER LOOP (tool calls còn lại HOẶC steering_queue không rỗng)
         1. StreamFinished(assistant)
            ├─ Error / Aborted ──▶ TurnEnd ─▶ AgentEnd ─▶ Idle
            ├─ Length + ToolCalls ─▶ Từ chối toàn bộ ToolCall (is_error=true) ─▶ CallLlm
            └─ ToolCalls ─────────▶ ExecutingTools (ExecuteTools)
         2. ToolBatchCompleted(outcomes ở thứ tự hoàn thành)
            ├─ Phát ToolExecutionEnd theo đúng thứ tự hoàn thành thực tế
            ├─ Nếu bị Steer chiếm quyền: đóng tool chưa chạy bằng lỗi tổng hợp
            └─ Sắp xếp theo source_index ─▶ commit ToolResult đúng thứ tự nguồn!
```

Điểm tinh tế cần nắm chắc: khi chạy song song (`ToolExecutionMode::Parallel`), `ToolCallOutcome` có thể hoàn thành ngược thứ tự (`[source_index=1, source_index=0]`). `step_agent` phát sự kiện UI `ToolExecutionEnd` theo thứ tự xong thật để giao diện phản hồi tức thì, nhưng luôn sắp xếp lại theo `source_index` trước khi nối `ToolResult` vào `messages` để giữ đúng trật tự biên bản mà mọi nhà cung cấp LLM yêu cầu. Ngoài ra, toàn bộ lô chỉ tự dừng sớm không gọi lại LLM khi **mọi** kết quả đều đặt `terminate: true`.

---

### Step 3 (`SessionTree` JSONL v3): Cây bất biến, `ContextEdit`, `find_cut_point` & LCA

`SessionTree` lưu lịch sử như một nhật ký JSONL chỉ-thêm (`CURRENT_SESSION_VERSION = 3`) có hai trường liên kết cây `(id, parentId)` cùng con trỏ `leaf: Option<EntryId>`:

```text
  [e1: user] ──▶ [e2: assistant (edit src/lib.rs)]   <-- old_leaf (nhánh A bị rời)
       │
       └── (branch(&e1) + branch_with_summary) ──▶ [e3: branch_summary (from e2)] <-- leaf mới
       
  LCA(e2, e1) = e1    |    abandoned_branch(e2, e1) = [e2]
```

Các thao tác cốt lõi của Bước 3 gồm:
1. **Di chuyển con trỏ không đột biến quá khứ:** `branch(&target)` và `reset_leaf()` chỉ trả bản sao mới có `leaf` đổi chỗ; nhánh cũ vẫn nguyên vẹn trong `entries`. `branch_with_summary` kết hợp dời lá và gắn `EntryPayload::BranchSummary` mang `FileOps` cộng dồn của nhánh cũ.
2. **Chiếu ngữ cảnh qua `ContextEdit` & `Compaction`:** `project_context()` duyệt đường dẫn từ gốc tới `leaf`, tìm điểm `Compaction` mới nhất (`[compaction, ...kept_from(first_kept_entry_id)..]`), rồi áp dụng `ContextEdit` (mới nhất theo `target_id` thắng) chỉ trong phạm vi nhánh hiện hành — nhánh anh em không bị ảnh hưởng.
3. **`create_branched_session`:** trích đường dẫn đang hoạt động thành một phiên độc lập, bỏ `Label` trung gian nhưng tự động nối lại `parent_id` và cập nhật `first_kept_entry_id` nếu nút giữ đầu từng trỏ vào một `Label`, rồi gắn lại các nhãn đang hiệu lực ở cuối nhánh.
4. **Độ an toàn của `find_cut_point`:** khi tích lũy từ mới về cũ đạt `keep_recent_tokens`, hàm chọn điểm cắt hợp lệ nhỏ nhất `>= i` trong `cut_points` (tuyệt đối loại `ToolResult` và `System`), quét lùi qua siêu dữ liệu rỗng, và đánh dấu `is_split_turn = true` kèm `turn_start_index` nếu cắt vào giữa một lượt tool call.
5. **Di trú JSONL v1 → v2 → v3:** bộ codec thuần `std` đọc từng dòng, tự sinh `EntryId`/`parent_id` cho tệp v1 tuyến tính và đổi vai trò `"hookMessage"` (v2) thành `"custom"` (v3).

---

### Step 4: Hệ thống 4 công cụ tối giản & Đường ống `ControlFlow`

Thay vì đóng cứng 20–30 công cụ dễ phình prompt, Pi phơi bày **đúng 4 công cụ lõi** (`CORE_TOOL_NAMES = ["read", "write", "edit", "bash"]`) đứng sau trait `ToolOps`:

- **`read`:** đọc theo `offset` (1-indexed) và `limit`, sau đó áp dụng `truncate_head(2000 lines, 50 KiB)` — không bao giờ cắt ngang một dòng UTF-8, và gán `first_line_exceeds_limit = true` nếu ngay dòng đầu đã quá 50 KiB.
- **`write`:** tạo mới hoặc ghi đè toàn bộ tệp qua `ToolOps::write_file`.
- **`edit`:** nhận mảng `edits: [{ oldText, newText }]` (hoặc shim tương thích `oldText`/`newText` đơn lẻ), tách UTF-8 BOM bằng `split_bom`, chuẩn hóa LF để so khớp, thử khớp chính xác trước rồi mới fallback sang `normalize_for_fuzzy_match` (cắt khoảng trắng cuối dòng, chuẩn hóa nháy cong/gạch ngang Unicode/NBSP), từ chối chuỗi rỗng, chuỗi không tìm thấy, chuỗi xuất hiện `> 1` lần và các phép sửa chồng lấn (`prev.end > cur.start`), rồi dùng `apply_replacements_to_original` ghép lại vào văn bản gốc để giữ nguyên `\r\n` (CRLF) ở mọi vùng không chạm tới và gắn lại BOM đầu tệp.
- **`bash`:** gọi `ToolOps::exec_bash` và áp dụng `truncate_tail(2000 lines, 50 KiB)` giữ phần đuôi log mới nhất.

Trên lớp `system-prompt.ts`, `build_system_prompt_sections` dựng từng mục có gắn thẻ XML (`preamble` không thẻ, `<tools>`, `<rules>`, `<addendum>`, `<project_context>`, `<skills>`, `<cwd>` và mục tùy biến hợp lệ). Khi công cụ `bash` được bật mà `grep`/`find`/`ls` vắng mặt, `<rules>` tự động chèn dòng *"Use bash for file operations like ls, rg, find"*. Hàm `diff_system_prompt_sections` chỉ trả về các mục thay đổi hoặc bị xóa (`None`) để giữ tối đa tiền tố prompt-cache.

Ở tầng mở rộng `ExtensionRunner`, các hook ghép nối theo phong cách Kleisli bằng `std::ops::ControlFlow`:
- `tool_call` trả `ControlFlow::Break(ToolCallBlockVerdict)` để chặn ngay mà không chạy các hook đứng sau.
- `tool_result` sửa đổi `content`, `details` hoặc `is_error` tuần tự hoặc kết thúc sớm.
- `context` chỉ nhìn thấy các tin nhắn phi-hệ-thống; sau **mỗi** hook, `restore_system_messages` kiểm tra: nếu mảng hiển thị không đổi, trả lại nguyên `original` (bảo toàn mid-conversation system message); nếu có cắt tỉa/biến đổi, tự động phát lại toàn bộ `SystemState` vào một `SystemMessage` dẫn đầu duy nhất rồi nối `[head, ...returned]`.

---

### Step 5 & Step 6: Bộ kết xuất TUI vi sai `diff_screen`, `MockTerminal` & Trình chạy Pi

`diff_screen(prev, next, viewport_top, width_changed)` cài đặt lại thuật toán cốt lõi của `TuiMainScreen.doRender()`:

1. Nếu `prev == next` → trả `vec![]` (0 byte thoát ra đầu cuối).
2. Nếu `width_changed || prev.is_empty() || next.is_empty()` hoặc dòng biến đổi đầu tiên nằm trên vùng nhìn thấy (`first_changed < viewport_top`) → bọc `FullRedraw(next)` trong `BeginSync` (`CSI ?2026h`) .. `EndSync` (`CSI ?2026l`) để xóa scrollback an toàn.
3. Ngược lại → di chuyển con trỏ tương đối tới `first_changed`, chỉ xóa (`CSI 2K`) và ghi lại đúng đoạn `[first_changed..=last_changed]` (cùng dọn sạch các dòng dư nếu `prev.len() > next.len()`), rồi đóng đồng bộ khung hình.
4. `diff_screen_with_cursor` dùng `extract_cursor_position` tìm APC zero-width `CURSOR_MARKER`, tính cột hiển thị (bỏ qua mã ANSI SGR), xóa sạch marker khỏi đầu ra và phát `MoveCursorCol` + `ShowCursor(true)`.

### Cấu trúc Crate `code/ch116` & Kết quả chạy thực tế

| Nhóm trong `code/ch116/src/main.rs` | Vai trò kiến trúc |
|---|---|
| Phần 0 (`JsonValue`, `parse_json`) | Bộ phân tích & chuỗi hóa JSON thuần `std`, sắp xếp khóa tất định |
| Bước 1 (`pi-ai` Core) | `FifoQueue<T>`, `reduce_stream_event`, `SystemState`, `diff_tool_declarations`, `transform_messages_for_model` |
| Bước 2 (`pi-agent-core`) | `PendingQueue`, `QueueMode`, `AgentMachine`, `step_agent` |
| Bước 3 (`SessionTree` JSONL v3) | `SessionTree`, `EntryPayload`, `ContextEdit`, JSONL v1→v3 codec, `find_cut_point`, LCA, `FileOps` |
| Bước 4 (4-Tool Core & Hooks) | `ToolOps`, `InMemoryFsOps`, `execute_core_tool`, `build_system_prompt_sections`, `ExtensionRunner`, `restore_system_messages` |
| Bước 5 (`pi-tui`) | `diff_screen`, `diff_screen_with_cursor`, `extract_cursor_position`, `TermOp`, `encode_term_ops` |
| Bước 6 (`MockTerminal` & Runner) | `MockTerminal`, `apply_ops`, `MockLlm`, `run_pi_end_to_end_summary`, `main`, 45 unit tests |

Chạy kiểm chứng toàn bộ pipeline qua `cargo run`:

```bash
cargo run --manifest-path code/Cargo.toml -p ch116 --locked
```

Output thực tế (tất định 100%):

```text
Pi (ch116) — clean-room pure std Rust 2024
Step 1 (pi-ai): transitions=11, handoff_msgs=3
Step 2 (pi-agent): calls=3, final_phase=Idle, turn_index=3
Step 3 (SessionTree): lca=Some(EntryId("e1")), entries=3, roundtrip_ok=true
Step 4 (4-Tools+Hooks): edit_ok=true, bash_out='ok tests passed', guarded_has_sys=true
Step 5 (pi-tui): dirty_writes=2, full_redraws=0, sync_ok=true, cursor=Some((2, 12))
```

---

## 6. Kiểm chứng Luật đại số & Ma trận kiểm thử

45 unit tests trong `code/ch116/src/main.rs` (`test_01` đến `test_45`) kiểm chứng trực tiếp từng bất biến và luật đại số:

| Luật / Bất biến được chứng minh | Công thức / Điều kiện kiểm | Nhóm test tiêu biểu |
|---|---|---|
| **Tương đương hàng đợi FIFO** | `FifoQueue<T>` cho cùng chuỗi rút với `VecDeque<T>` qua các lần đan xen push/pop | `test_01`, `test_02` |
| **Luật Vị nhóm (`Monoid`)** | `empty ⊕ a == a == a ⊕ empty` và `(a ⊕ b) ⊕ c == a ⊕ (b ⊕ c)` cho `Usage`, `SystemState`, `FileOps` | `test_05`, `test_21`, `test_31` |
| **Bất biến chuyển đổi đa nhà cung cấp** | Loại `Thinking` ngoại lai, chuẩn mã tool ID Anthropic, đóng orphan call, bỏ turn lỗi/hủy, tách ảnh tool lỗi | `test_08`–`test_11` |
| **Máy trạng thái hàng đợi kép** | `Steer` chiếm quyền trước `FollowUp`; song song phát `End` theo thứ tự xong, commit theo `source_index`; từ chối `Length` | `test_12`–`test_15`, `test_37` |
| **Bất biến Cây phiên & Compaction** | `branch` bất biến, `ContextEdit` theo nhánh, JSONL v3 + v1→v3, không cắt ở `ToolResult`, `is_split_turn`, LCA | `test_16`–`test_21`, `test_34`, `test_41`, `test_45` |
| **Bảo toàn BOM/CRLF & System Hooks** | Khớp mờ giữ byte dòng không sửa + BOM/CRLF, chặn chồng lấn/trùng lặp, `ControlFlow::Break`, `restore_system_messages` | `test_22`–`test_25`, `test_39`, `test_42`–`test_44` |
| **Luật Tương Đương Framebuffer** | `apply_ops(prev, diff_screen(prev, next, top, wc)) == next` trên 80 cặp ngẫu nhiên tất định + biên scrollback | `test_26`–`test_29`, `test_38` |

---

## 7. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp lên crate production

| Giới hạn cố ý trong `code/ch116` (Clean-Room) | Hướng nâng cấp lên môi trường production |
|---|---|
| `MockLlm` trả phản hồi kịch bản cố định từ bộ nhớ | Nối `ProviderStreams` SSE/WebSocket bất đồng bộ qua `reqwest` / `tokio` với từng wire dialect (`anthropic-messages`, `openai-responses`, `bedrock-converse-stream`) |
| `InMemoryFsOps` mô phỏng tệp & shell bằng `BTreeMap` | Triển khai `ToolOps` trên `tokio::fs` + `tokio::process` có rào chắn đường dẫn, container sandbox hoặc daemon SSH như `pi-env` |
| Bộ phân tích `JsonValue` chỉ xử lý chuỗi, `bool`, `null`, `i64`, mảng, đối tượng | Dùng `serde` + `serde_json` (và `jsonschema` nếu cần biên dịch schema kiểm tham số đầu vào chặt) |
| `SessionTree::to_jsonl` / `from_jsonl` xử lý trên chuỗi thuần bộ nhớ | Ghi nguyên tử `open(..., O_CREAT \| O_EXCL)` sau tin nhắn đầu, append từng dòng và rollback mảng bộ nhớ khi lỗi đĩa như `SessionManager._appendEntry` |
| `diff_screen` chỉ tính toán sai phân mảng dòng text | Bổ sung tính rộng cột Unicode/CJK chuẩn (`unicode-width`), xử lý khối ảnh Kitty Graphics đa hàng (`expandChangedRangeForKittyImages`) và bộ đệm chunk 1 MiB (`BoundedTerminalWriter`) |

---

## 8. Bảng tra cứu lỗi biên dịch `rustc` / Clippy & Bẫy thiết kế

| Triệu chứng (`rustc` / `clippy` / Thiết kế) | Nguyên nhân gốc rễ | Cách sửa chuẩn trong Rust 2024 |
|---|---|---|
| **`error: expected identifier, found reserved keyword gen`** | Từ phiên bản Rust 2024, `gen` trở thành từ khóa dành riêng cho generator | Đổi tên biến thành `generated_id` (tuyệt đối không giữ `gen` trần) |
| **`clippy::result_large_err` khi trả `Result<AssistantMessage, AssistantMessage>`** | Kiểu lỗi `AssistantMessage` vượt ngưỡng 128 byte khiến `Result` phình kích thước ngăn xếp | Dùng `enum StreamFoldOutcome { Completed(...), Failed(...) }` hoặc `Box<AssistantMessage>` |
| **`clippy::dead_code` dù đã đánh dấu `pub` trong `src/main.rs`** | Với binary crate (`main.rs` không có `lib.rs`), `rustc` coi `pub` chưa dùng ở `main()` là mã thừa | Gọi toàn bộ API công khai qua kịch bản trong `main()`, tuyệt đối không đặt `#![allow(dead_code)]` |
| **`apply_replacements_to_original` cắt nhầm giữa chuỗi đa byte UTF-8** | Cộng sai độ dài vì nhầm chỉ số byte trên văn bản LF với văn bản CRLF | Đếm tiến song song `orig_pos` và `norm_pos`: chỉ `\r\n` tăng `orig_pos` thêm 2 cho mỗi 1 bước `norm_pos` |
| **Gửi `ToolResult` song song theo thứ tự hoàn thành làm API trả lỗi 400** | Nhiều nhà cung cấp yêu cầu `ToolResult` khớp đúng trật tự khai báo của `ToolCall` | Dùng `ToolExecutionEnd` cho thứ tự xong thật, nhưng gom vào `BTreeMap<usize, ToolCallOutcome>` theo `source_index` trước khi commit |
| **`diff_screen` bỏ sót dòng trống ở đuôi khi màn hình co lại (`prev.len() > next.len()`)** | Xóa dòng thừa bằng `CSI 2K` để lại chuỗi rỗng nếu không di chuyển con trỏ lên và thu dọn phần dư | Đưa con trỏ lên lại `next.len() - 1` trước `EndSync` và cắt các dòng rỗng nằm sau `cursor_row` trong `MockTerminal` |

---

## 9. Bài tập thực hành (Kèm Gợi ý & Lời giải)

Mỗi bài tập dưới đây biên dịch trực tiếp cùng `code/ch116/src/main.rs` trong `mod sol { use super::*; ... }` khi chạy `python3 scripts/check-book-code.py`.

### Bài 1 — Chuyển đổi đa nhà cung cấp 2 lượt & chuẩn hóa mã công cụ

Viết hàm `pub fn exercise_step1_cross_provider_handoff() -> Result<(), Box<dyn std::error::Error>>`:
1. Dùng `fold_stream` gấp một luồng sự kiện chứa khối suy luận (`ThinkingDelta` + `signature`), một lời gọi công cụ từ OpenAI có mã dài 100 ký tự chứa `|` (ví dụ `"fc_1|"` nối với 96 chữ `'a'`), rồi `Done { stop_reason: StopReason::ToolUse, ... }`.
2. Tạo biên bản gồm: tin nhắn `User` có ảnh, `Assistant` ở bước 1, `ToolResult` khớp mã dài đó, và một lượt `Assistant` bị ngắt với `StopReason::Aborted`, cộng thêm một `ToolCall` mồ côi chưa có kết quả.
3. Gọi `transform_messages_for_model` nhắm vào một `ModelSpec` Anthropic không hỗ trợ ảnh (`supports_images = false`, `supports_mid_convo_system = false`). Chứng minh: khối `Thinking` ngoại lai bị xóa, `User` được hạ cấp ảnh thành văn bản placeholder, mã công cụ sau chuẩn hóa thỏa `is_valid_anthropic_tool_id`, `ToolResult` được cập nhật đúng mã mới, lượt `Aborted` bị bỏ qua và `ToolCall` mồ côi được đóng bằng `ToolResult` có `is_error == true`.

<details><summary>Gợi ý</summary>

Dùng `StreamEvent::Start`, `ThinkingStart`/`ThinkingDelta`/`ThinkingEnd`, `ToolCallStart`/`ToolCallArgsDelta`/`ToolCallEnd`, `Done` rồi gọi `normalize_anthropic_tool_id` làm tham số chuẩn hóa cho `transform_messages_for_model`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_step1_cross_provider_handoff() -> Result<(), Box<dyn std::error::Error>> {
    let openai_model = ModelRef {
        provider: "openai".to_string(),
        api: "openai-responses".to_string(),
        id: "gpt-5.2".to_string(),
    };
    let long_id = format!("fc_1|{}", "a".repeat(96));
    let (_, outcome) = fold_stream(vec![
        StreamEvent::Start {
            model: openai_model.clone(),
            timestamp: 1,
        },
        StreamEvent::ThinkingStart,
        StreamEvent::ThinkingDelta("internal reasoning".to_string()),
        StreamEvent::ThinkingEnd {
            signature: Some("sig_openai".to_string()),
            redacted: false,
        },
        StreamEvent::ToolCallStart {
            index: 0,
            id: long_id.clone(),
            name: "read".to_string(),
        },
        StreamEvent::ToolCallArgsDelta {
            index: 0,
            json_fragment: r#"{"path":"README.md"}"#.to_string(),
        },
        StreamEvent::ToolCallEnd { index: 0 },
        StreamEvent::Done {
            stop_reason: StopReason::ToolUse,
            usage: Usage {
                input: 100,
                output: 20,
                cache_read: 0,
                cache_write: 0,
            },
        },
    ]);
    let first_assistant = match outcome {
        StreamFoldOutcome::Completed(m) => m,
        StreamFoldOutcome::Failed(e) => return Err(format!("unexpected error: {e:?}").into()),
    };

    let messages = vec![
        Message::User(UserMessage {
            content: vec![ContentBlock::Image {
                data: "imgdata".to_string(),
                mime_type: "image/png".to_string(),
            }],
            timestamp: 1,
        }),
        Message::Assistant(first_assistant),
        Message::ToolResult(ToolResultMessage {
            tool_call_id: long_id,
            tool_name: "read".to_string(),
            content: vec![ContentBlock::text("ok")],
            is_error: false,
            timestamp: 2,
        }),
        Message::Assistant(AssistantMessage {
            content: vec![ContentBlock::text("aborted partial")],
            model: openai_model.clone(),
            stop_reason: StopReason::Aborted,
            usage: Usage::ZERO,
            error_message: Some("aborted".to_string()),
            timestamp: 3,
        }),
        Message::Assistant(AssistantMessage {
            content: vec![ContentBlock::ToolCall {
                id: "orphan|call".to_string(),
                name: "bash".to_string(),
                args_json: "{}".to_string(),
                thought_signature: Some("tsig".to_string()),
            }],
            model: openai_model,
            stop_reason: StopReason::ToolUse,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 4,
        }),
    ];

    let target = ModelSpec {
        model: ModelRef {
            provider: "anthropic".to_string(),
            api: "anthropic-messages".to_string(),
            id: "claude-sonnet-4".to_string(),
        },
        supports_images: false,
        supports_mid_convo_system: false,
        tool_support: TranscriptToolSupport::None,
        splits_error_tool_images: true,
        context_window: 200_000,
    };

    let normalized =
        transform_messages_for_model(&messages, &target, &normalize_anthropic_tool_id, 50);
    assert_eq!(normalized.len(), 5);
    assert!(matches!(
        &normalized[0],
        Message::User(u) if matches!(&u.content[0], ContentBlock::Text { text, .. } if text.contains("omitted"))
    ));
    let mapped_id = match &normalized[1] {
        Message::Assistant(a) => {
            assert!(!a.content.iter().any(|b| matches!(b, ContentBlock::Thinking { .. })));
            match &a.content[0] {
                ContentBlock::ToolCall { id, .. } => {
                    assert!(is_valid_anthropic_tool_id(id));
                    id.clone()
                }
                _ => return Err("thiếu tool call".into()),
            }
        }
        _ => return Err("thiếu assistant #1".into()),
    };
    assert!(matches!(
        &normalized[2],
        Message::ToolResult(tr) if tr.tool_call_id == mapped_id
    ));
    assert!(matches!(
        &normalized[4],
        Message::ToolResult(tr) if tr.is_error && tr.tool_call_id == "orphan_call"
    ));
    Ok(())
}
```

</details>

---

### Bài 2 — Hàng đợi kép `Steering` vs `FollowUp`, thứ tự song song & chặn `StopReason::Length`

Viết hàm `pub fn exercise_step2_dual_queue_and_parallel_ordering() -> Result<(), Box<dyn std::error::Error>>`:
1. Khởi tạo `AgentMachine` ở chế độ `ToolExecutionMode::Parallel`, nạp `UserPrompt`.
2. Gửi `StreamFinished` chứa `StopReason::Length` kèm một `ToolCall` cắt cụt — kiểm tra `step_agent` **không** phát `AgentEffect::ExecuteTools`, tạo `ToolResult` lỗi và giữ `phase == AgentPhase::WaitingForLlm`.
3. Tiếp tục gửi `StreamFinished` chứa 2 `ToolCall` (`"t_a"`, `"t_b"`), rồi xếp hàng một `FollowUp` và một `Steer`, sau đó gửi `ToolBatchCompleted` hoàn thành ngược (`source_index: 1` trước `source_index: 0`). Chứng minh `ToolExecutionEnd` phát theo `["t_b", "t_a"]`, hai `ToolResult` ghi vào lịch sử theo `["t_a", "t_b"]`, và tin nhắn `Steer` đi vào `CallLlm` trong khi `FollowUp` vẫn nằm chờ trong `follow_up_queue`.

<details><summary>Gợi ý</summary>

Kiểm tra các phần tử `AgentEffect::EmitEvent(AgentEvent::ToolExecutionEnd { id, .. })` trong `Vec<AgentEffect>` trước khi đối chiếu danh sách `Message::ToolResult` trong `machine.messages`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_step2_dual_queue_and_parallel_ordering() -> Result<(), Box<dyn std::error::Error>> {
    let model = ModelSpec {
        model: ModelRef {
            provider: "openai".to_string(),
            api: "openai-responses".to_string(),
            id: "gpt-5.2".to_string(),
        },
        supports_images: true,
        supports_mid_convo_system: true,
        tool_support: TranscriptToolSupport::Changes,
        splits_error_tool_images: false,
        context_window: 128_000,
    };
    let m0 = AgentMachine::new(
        model.clone(),
        core_tool_declarations(),
        ToolExecutionMode::Parallel,
        QueueMode::OneAtATime,
        QueueMode::OneAtATime,
    );
    let (m1, _) = step_agent(
        m0,
        AgentInput::UserPrompt(vec![AgentMessage::user_text("inspect", 1)]),
    );

    let (m2, eff_len) = step_agent(
        m1,
        AgentInput::StreamFinished(AssistantMessage {
            content: vec![ContentBlock::ToolCall {
                id: "t_trunc".to_string(),
                name: "read".to_string(),
                args_json: "{\"path\":".to_string(),
                thought_signature: None,
            }],
            model: model.model.clone(),
            stop_reason: StopReason::Length,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 2,
        }),
    );
    assert!(!eff_len.iter().any(|e| matches!(e, AgentEffect::ExecuteTools { .. })));
    assert_eq!(m2.phase, AgentPhase::WaitingForLlm);

    let (m3, _) = step_agent(
        m2,
        AgentInput::StreamFinished(AssistantMessage {
            content: vec![
                ContentBlock::ToolCall {
                    id: "t_a".to_string(),
                    name: "read".to_string(),
                    args_json: r#"{"path":"a.rs"}"#.to_string(),
                    thought_signature: None,
                },
                ContentBlock::ToolCall {
                    id: "t_b".to_string(),
                    name: "read".to_string(),
                    args_json: r#"{"path":"b.rs"}"#.to_string(),
                    thought_signature: None,
                },
            ],
            model: model.model,
            stop_reason: StopReason::ToolUse,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 3,
        }),
    );
    let (m4, _) = step_agent(m3, AgentInput::FollowUp(AgentMessage::user_text("follow-later", 4)));
    let (m5, _) = step_agent(m4, AgentInput::Steer(AgentMessage::user_text("steer-first", 5)));
    let (m6, eff_batch) = step_agent(
        m5,
        AgentInput::ToolBatchCompleted {
            outcomes: vec![
                ToolCallOutcome {
                    source_index: 1,
                    tool_call_id: "t_b".to_string(),
                    tool_name: "read".to_string(),
                    content: vec![ContentBlock::text("res_b")],
                    is_error: false,
                    terminate: false,
                },
                ToolCallOutcome {
                    source_index: 0,
                    tool_call_id: "t_a".to_string(),
                    tool_name: "read".to_string(),
                    content: vec![ContentBlock::text("res_a")],
                    is_error: false,
                    terminate: false,
                },
            ],
        },
    );

    let end_order: Vec<String> = eff_batch
        .iter()
        .filter_map(|e| match e {
            AgentEffect::EmitEvent(AgentEvent::ToolExecutionEnd { id, .. }) => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(end_order, vec!["t_b", "t_a"]);

    let tr_ids: Vec<String> = m6
        .messages
        .iter()
        .filter_map(|m| match m {
            AgentMessage::Llm(Message::ToolResult(tr)) if tr.tool_call_id != "t_trunc" => {
                Some(tr.tool_call_id.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(tr_ids, vec!["t_a", "t_b"]);
    assert!(m6.steering_queue.is_empty());
    assert_eq!(m6.follow_up_queue.len(), 1);
    Ok(())
}
```

</details>

---

### Bài 3 — `SessionTree` JSONL v3, LCA `abandoned_branch`, `FileOps` & `find_cut_point`

Viết hàm `pub fn exercise_step3_session_tree_lca_and_cut_point() -> Result<(), Box<dyn std::error::Error>>`:
1. Tạo `SessionTree` gồm: `u1` (user), `a1` (assistant gọi `read` trên `"a.rs"`), `tr1` (toolResult dài 400 ký tự `'X'`), `a2` (assistant gọi `edit` trên `"a.rs"` và `read` trên `"b.rs"`), rồi áp một `ContextEdit` thay nội dung `u1` thành `"u1-edited"`.
2. Kiểm tra `find_cut_point(tree.entries(), 0, tree.entries().len(), 90)` không cắt tại `tr1` (index 2) và nhận diện `is_split_turn == true` với `turn_start_index == Some(0)`.
3. Rẽ nhánh về `u1`, tính `abandoned_branch(&EntryId("a2"), Some(&EntryId("u1")))` và `collect_branch_file_ops`, chứng minh `lca == Some(EntryId("u1"))`, danh sách `compute_lists()` tách đúng `read_only = ["b.rs"]` và `modified = ["a.rs"]`, nhánh cũ trước `ContextEdit` không bị biến đổi khi dời lá, và `SessionTree::from_jsonl(&tree.to_jsonl())? == tree`.

<details><summary>Gợi ý</summary>

Nhớ rằng `SessionTree` bất biến: mọi phương thức `append` và `branch` đều trả về `Result<SessionTree, SessionError>`. Dùng `tree.entries()` làm lát cắt cho `find_cut_point`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_step3_session_tree_lca_and_cut_point() -> Result<(), Box<dyn std::error::Error>> {
    let model = ModelRef {
        provider: "anthropic".to_string(),
        api: "anthropic-messages".to_string(),
        id: "claude-sonnet-4".to_string(),
    };
    let t0 = SessionTree::new(SessionHeader {
        version: CURRENT_SESSION_VERSION,
        id: "ex3".to_string(),
        timestamp: "2026-12-07T00:00:00Z".to_string(),
        cwd: "/repo".to_string(),
        parent_session: None,
    });
    let t1 = t0.append(
        EntryId("u1".to_string()),
        "t1",
        EntryPayload::Message(AgentMessage::user_text("original", 1)),
    )?;
    let t2 = t1.append(
        EntryId("a1".to_string()),
        "t2",
        EntryPayload::Message(AgentMessage::Llm(Message::Assistant(AssistantMessage {
            content: vec![ContentBlock::ToolCall {
                id: "c1".to_string(),
                name: "read".to_string(),
                args_json: r#"{"path":"a.rs"}"#.to_string(),
                thought_signature: None,
            }],
            model: model.clone(),
            stop_reason: StopReason::ToolUse,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 2,
        }))),
    )?;
    let t3 = t2.append(
        EntryId("tr1".to_string()),
        "t3",
        EntryPayload::Message(AgentMessage::Llm(Message::ToolResult(ToolResultMessage {
            tool_call_id: "c1".to_string(),
            tool_name: "read".to_string(),
            content: vec![ContentBlock::text("X".repeat(400))],
            is_error: false,
            timestamp: 3,
        }))),
    )?;
    let t4 = t3.append(
        EntryId("a2".to_string()),
        "t4",
        EntryPayload::Message(AgentMessage::Llm(Message::Assistant(AssistantMessage {
            content: vec![
                ContentBlock::ToolCall {
                    id: "c2".to_string(),
                    name: "edit".to_string(),
                    args_json: r#"{"path":"a.rs"}"#.to_string(),
                    thought_signature: None,
                },
                ContentBlock::ToolCall {
                    id: "c3".to_string(),
                    name: "read".to_string(),
                    args_json: r#"{"path":"b.rs"}"#.to_string(),
                    thought_signature: None,
                },
            ],
            model,
            stop_reason: StopReason::Stop,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 4,
        }))),
    )?;

    let cut = find_cut_point(t4.entries(), 0, t4.entries().len(), 90);
    assert_ne!(cut.first_kept_entry_index, 2);
    assert!(cut.is_split_turn);
    assert_eq!(cut.turn_start_index, Some(0));

    let t5 = t4.append(
        EntryId("ce1".to_string()),
        "t5",
        EntryPayload::ContextEdit {
            target_id: EntryId("u1".to_string()),
            replacement: ContextReplacement::ReplaceText("u1-edited".to_string()),
        },
    )?;
    assert_eq!(
        t5.project_context().messages[0],
        AgentMessage::user_text("u1-edited", 1)
    );

    let (lca, abandoned) =
        t5.abandoned_branch(&EntryId("a2".to_string()), Some(&EntryId("u1".to_string())));
    assert_eq!(lca, Some(EntryId("u1".to_string())));
    let (ro, modified) = t5.collect_branch_file_ops(&abandoned).compute_lists();
    assert_eq!(ro, vec!["b.rs"]);
    assert_eq!(modified, vec!["a.rs"]);

    let jsonl = t5.to_jsonl();
    assert_eq!(SessionTree::from_jsonl(&jsonl)?, t5);
    Ok(())
}
```

</details>

---

### Bài 4 — Sửa tệp bảo toàn BOM/CRLF, diff system prompt & `restore_system_messages`

Viết hàm `pub fn exercise_step4_four_tools_bom_crlf_and_hooks() -> Result<(), Box<dyn std::error::Error>>`:
1. Nạp vào `InMemoryFsOps` tệp `"cfg.txt"` bắt đầu bằng BOM `\u{FEFF}` và dùng `\r\n`, chứa nháy cong `“dev”` kèm khoảng trắng cuối dòng và một dòng thứ hai `"port = 8080\r\n"`. Dùng `execute_core_tool(..., "edit", ...)` thực hiện 2 phép sửa không chồng lấn trong một lần gọi (dùng nháy thẳng `"dev"` để kích hoạt khớp mờ và đổi `8080` → `9090`). Kiểm tra kết quả giữ nguyên BOM `\u{FEFF}` và toàn bộ kết thúc dòng `\r\n`.
2. Gọi `apply_edits_preserving_bom_and_crlf` với hai đoạn chồng lấn `"abcd"` và `"cdef"` trên `"abcdef"`, chứng minh trả về `Err(ToolOpError::OverlappingEdits { .. })`.
3. Dựng `SystemPromptInput`, kiểm tra `diff_system_prompt_sections` chỉ trả diff 1 khóa khi thêm `addendum`, sau đó chạy `ExtensionRunner` có hook `tool_call` chặn `"bash"` bằng `ControlFlow::Break` và hook `context` cắt bỏ tin đầu, xác nhận `restore_system_messages` luôn giữ lại `SystemMessage` dẫn đầu.

<details><summary>Gợi ý</summary>

Trong JSON truyền vào `edit`, nhớ escape dấu ngoặc kép `\"dev\"`. Dùng `ExtensionRunner::run_context_hooks` để kiểm tra bất biến hệ thống.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_step4_four_tools_bom_crlf_and_hooks() -> Result<(), Box<dyn std::error::Error>> {
    let mut fs = InMemoryFsOps::new();
    fs.insert_text("cfg.txt", "\u{FEFF}env = \u{201C}dev\u{201D}  \r\nport = 8080\r\n");
    execute_core_tool(
        &mut fs,
        "edit",
        r#"{"path":"cfg.txt","edits":[{"oldText":"env = \"dev\"","newText":"env = \"prod\""},{"oldText":"port = 8080","newText":"port = 9090"}]}"#,
        "/repo",
    )?;
    let content = fs.read_utf8("cfg.txt")?;
    assert_eq!(content, "\u{FEFF}env = \"prod\"\r\nport = 9090\r\n");

    let overlap = apply_edits_preserving_bom_and_crlf(
        "abcdef",
        &[
            EditItem {
                old_text: "abcd".to_string(),
                new_text: "X".to_string(),
            },
            EditItem {
                old_text: "cdef".to_string(),
                new_text: "Y".to_string(),
            },
        ],
        "overlap.txt",
    );
    assert!(matches!(overlap, Err(ToolOpError::OverlappingEdits { .. })));

    let base_prompt = SystemPromptInput {
        cwd: "/repo".to_string(),
        ..Default::default()
    };
    let mut next_prompt = base_prompt.clone();
    next_prompt.addendum = Some("Check invariants".to_string());
    let s1 = build_system_prompt_sections(&base_prompt)?;
    let s2 = build_system_prompt_sections(&next_prompt)?;
    let patch = diff_system_prompt_sections(&s1, &s2).ok_or("expected prompt diff")?;
    assert_eq!(patch.len(), 1);
    assert!(patch.contains_key("addendum"));

    let mut runner = ExtensionRunner::new();
    runner.add_tool_call_hook(Box::new(|call| {
        if call.tool_name == "bash" {
            ControlFlow::Break(ToolCallBlockVerdict {
                reason: "blocked by policy".to_string(),
                terminate: true,
            })
        } else {
            ControlFlow::Continue(call)
        }
    }));
    let verdict = runner.run_tool_call_hooks(ToolCallHookInput {
        tool_call_id: "b1".to_string(),
        tool_name: "bash".to_string(),
        args_json: r#"{"command":"ls"}"#.to_string(),
    });
    assert!(matches!(verdict, ControlFlow::Break(_)));

    runner.add_context_hook(Box::new(|msgs| {
        ControlFlow::Continue(msgs.into_iter().skip(1).collect())
    }));
    let sys = AgentMessage::Llm(Message::System(SystemMessage {
        content: "sys".to_string(),
        sections: BTreeMap::new(),
        tools_added: core_tool_declarations(),
        tools_removed: Vec::new(),
        timestamp: 0,
    }));
    let guarded = runner.run_context_hooks(vec![
        sys,
        AgentMessage::user_text("old", 1),
        AgentMessage::user_text("new", 2),
    ]);
    assert_eq!(guarded.len(), 2);
    assert!(guarded[0].is_system());
    assert_eq!(guarded[1], AgentMessage::user_text("new", 2));
    Ok(())
}
```

</details>

---

### Bài 5 — Bộ kết xuất TUI vi sai, `CURSOR_MARKER` & Luật Tương Đương Framebuffer

Viết hàm `pub fn exercise_step5_tui_diff_screen_and_equivalence_law() -> Result<(), Box<dyn std::error::Error>>`:
1. Tạo khung `prev` 4 dòng (`["scroll-0", "hdr", "spin: |", "input: "]`) và `next` chỉ đổi dòng 2 thành `"spin: /"` cùng `input` có gắn `CURSOR_MARKER`. Chạy `diff_screen_with_cursor(..., viewport_top = 1, height = 24, width_changed = false)` và nạp vào `MockTerminal`: kiểm chứng `full_redraw_count() == 0`, `is_sync_balanced() == true`, tọa độ con trỏ phần cứng đúng và `CURSOR_MARKER` không lọt vào chuỗi ANSI xuất ra.
2. Tạo khung `scroll_edit` thay đổi dòng 0 (nằm trên `viewport_top = 1`): kiểm chứng `diff_screen` bắt buộc phát `FullRedraw` và `scrollback_clears() == 1`.
3. Kiểm chứng **Luật Tương Đương Framebuffer** `apply_ops(prev, diff_screen(prev, next, top, wc)) == next` qua cả trường hợp mở rộng dòng, co dòng kèm dòng trống cuối, và thay đổi chiều rộng.

<details><summary>Gợi ý</summary>

Dùng `encode_term_ops(&ops)` để xác nhận không có `CURSOR_MARKER` xuất hiện trong chuỗi byte thoát ANSI và kiểm tra `apply_ops` trên mảng chuỗi.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_step5_tui_diff_screen_and_equivalence_law() -> Result<(), Box<dyn std::error::Error>> {
    let prev = vec![
        "scroll-0".to_string(),
        "hdr".to_string(),
        "spin: |".to_string(),
        "input: ".to_string(),
    ];
    let mut next = vec![
        "scroll-0".to_string(),
        "hdr".to_string(),
        "spin: /".to_string(),
        format!("input: ok{CURSOR_MARKER}"),
    ];
    let (ops, cursor) = diff_screen_with_cursor(&prev, &mut next, 1, 24, false);
    assert_eq!(cursor, Some((3, "input: ok".len())));
    let ansi = encode_term_ops(&ops);
    assert!(!ansi.contains(CURSOR_MARKER));

    let mut term = MockTerminal::from_lines(&prev);
    term.apply_ops(&ops);
    assert_eq!(term.full_redraw_count(), 0);
    assert!(term.is_sync_balanced());
    assert_eq!(term.lines(), next.as_slice());

    let mut scroll_edit = next.clone();
    scroll_edit[0] = "scroll-0-mutated".to_string();
    let ops_scroll = diff_screen(&next, &scroll_edit, 1, false);
    let mut term2 = MockTerminal::from_lines(&next);
    term2.apply_ops(&ops_scroll);
    assert_eq!(term2.full_redraw_count(), 1);
    assert_eq!(term2.scrollback_clears(), 1);
    assert_eq!(term2.lines(), scroll_edit.as_slice());

    let eq_cases = [
        (vec!["a", "b", "c"], vec!["a", ""], 0, false),
        (vec!["a", "b"], vec!["a", "b", "c", ""], 0, false),
        (vec!["a", "b"], vec!["x", "y"], 0, true),
    ];
    for (p, n, top, wc) in eq_cases {
        let ps: Vec<String> = p.into_iter().map(str::to_string).collect();
        let ns: Vec<String> = n.into_iter().map(str::to_string).collect();
        assert_eq!(apply_ops(&ps, &diff_screen(&ps, &ns, top, wc)), ns);
    }
    Ok(())
}
```

</details>

---

## 10. Tóm tắt, Checklist hoàn thành & Nguồn tham chiếu

- **Tối giản 4 công cụ trên trait `ToolOps`:** chỉ `read`, `write`, `edit`, `bash`, dễ chuyển hướng từ VFS bộ nhớ sang SSH/container; `edit` ghép nhiều vùng không chồng lấn theo bản gốc, hỗ trợ khớp mờ và giữ nguyên BOM/CRLF.
- **`pi-ai` Core:** `FifoQueue<T>` hai ngăn xếp `O(1)` khấu hao, `StreamEvent` Mealy fold, `SystemState` Monoid, và `transform_messages_for_model` 2 lượt giúp chuyển mô hình giữa chừng an toàn tuyệt đối.
- **`pi-agent-core`:** máy trạng thái thuần `step_agent` tách `Steering` ưu tiên cao khỏi `FollowUp`, chặn `StopReason::Length` và ghi `ToolResult` đúng thứ tự nguồn dù chạy song song.
- **`SessionTree` JSONL v3:** cây bất biến + con trỏ `leaf`, `ContextEdit` theo nhánh, `find_cut_point` không cắt `ToolResult`, cùng tìm LCA `common_ancestor` và `FileOps` Monoid.
- **Bảo vệ prompt & TUI vi sai:** `ControlFlow` extension pipeline giữ bất biến `restore_system_messages`; `diff_screen` bọc `CSI ?2026h/l`, lùi `FullRedraw` khi chạm scrollback và thỏa Luật Tương Đương Framebuffer.

### Checklist hoàn thành khi tự kiểm thử

- [ ] `cargo fmt --manifest-path code/Cargo.toml --check` xanh sạch.
- [ ] `RUSTFLAGS="-D warnings" cargo clippy --manifest-path code/Cargo.toml -p ch116 --all-targets --locked -- -D warnings` đạt 0 cảnh báo.
- [ ] `RUSTFLAGS="-D warnings" cargo test --manifest-path code/Cargo.toml -p ch116 --locked` pass toàn bộ 45 unit tests.
- [ ] `python3 scripts/check-book-code.py --chapters 116` biên dịch sạch cả 5 lời giải trong `mod sol`.
- [ ] `python3 scripts/check-katex.py --chapters 116` báo 0 lỗi KaTeX và `scripts/check-docs.py` xanh.

### Nguồn mã nguồn thật & đọc tiếp

- [earendil-works/pi (`v1.8.0` @ `38884a82562f5dade0a86ba838e3c6c32c440462`)](https://github.com/earendil-works/pi) *(chuyển hướng HTTP 301 từ `badlogic/pi-mono`)*: các gói tham chiếu trực tiếp `packages/ai`, `packages/agent`, `packages/coding-agent`, `packages/tui`.
- [ANSI / DEC Synchronized Output (`CSI ?2026h/l`)](https://gist.github.com/christianparpart/d8a62cc1ab659194337d73e399004036): chuẩn đóng khung cập nhật đầu cuối chống rách màn hình.

Chương trước: [Chương 115 — OpenCode Rune](chuong_115.md) · Chương tiếp theo: [Chương 117 — Xây Dựng Oh-My-Pi Từ Đầu](chuong_117.md). Đọc tiếp toàn cảnh giáo trình tại [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).
