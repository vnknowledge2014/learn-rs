# Chương 116: Xây Dựng Pi Từ Đầu — Tối Giản 4 Công Cụ, Chuyển Ngữ Cảnh Đa Nhà Cung Cấp, Cây Phiên JSONL & Bộ Kết Xuất TUI Vi Sai (Building Pi from Scratch: 4-Tool Core, Cross-Provider Handoff, JSONL Tree & Differential TUI)

> **Phạm vi clean-room & truy xuất mã nguồn thật:** Toàn bộ crate `code/ch116` được viết lại từ số không bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `[dependencies]` trống hoàn toàn, không dùng `unsafe`, không mạng, không đọc/ghi đĩa thật, không đồng hồ tường). Kiến trúc và các bất biến trong chương được rút trực tiếp từ mã nguồn `https://github.com/earendil-works/pi` (`v1.8.0` tại commit `38884a82562f5dade0a86ba838e3c6c32c440462` — chuyển hướng HTTP 301 từ `badlogic/pi-mono`). Mọi lời gọi mô hình, công cụ shell/tệp và đầu cuối ANSI đều chạy tất định trên `MockLlm`, `InMemoryFsOps` và `MockTerminal`.

---

## 1. Giới thiệu, phạm vi clean-room & mục tiêu học tập

Nếu [Chương 113](chuong_113.md)–[Chương 115](chuong_115.md) bóc tách cách những harness lớn quản trị phân quyền chính sách, điều phối đa tác tử và hạt nhân phản ứng phức hợp, thì **Pi** (`earendil-works/pi`) đại diện cho thái cực đối lập nhưng đầy sức mạnh: **chủ nghĩa tối giản triệt để (*radical minimalism*)** — cung cấp vừa đủ nguyên thủy thuần khiết để người dùng tự lắp ghép mọi quy trình qua extension, thay vì đóng cứng subagent hay chế độ lập kế hoạch vào lõi.

Bề mặt công cụ mặc định của Pi khi viết mã chỉ gồm **đúng 4 công cụ**: `read`, `write`, `edit`, `bash`. Tuy nhiên, đằng sau bề mặt tối giản ấy là bốn sự cố kỹ thuật kinh điển thường đánh sập các agent harness viết vội ngoài thực tế sản xuất:

1. **Đổ vỡ giao thức khi đổi nóng mô hình giữa phiên (*Cross-Provider Wire Crash*):** Một tác tử đang chạy trên OpenAI Responses có thể sinh `ToolCall::id` dài tới 450 ký tự chứa dấu `|` cùng các khối `Thinking` nội bộ. Khi người dùng chuyển phiên đang mở sang Anthropic Messages (yêu cầu mã công cụ khớp chữ-số 1..64 ký tự, từ chối ảnh nằm trong `ToolResult` báo lỗi và bắt buộc mọi `ToolCall` đều có `ToolResult` liền sau), một harness chuyển tiếp thô sẽ vấp ngay lỗi `HTTP 400` và làm chết phiên làm việc đang dang dở.
2. **Thực thi JSON cắt cụt khi chạm trần token (`StopReason::Length`):** Khi mô hình chạm giới hạn token đầu ra ngay giữa chuỗi đối số của lệnh `edit` hoặc `bash`, luồng SSE vẫn chứa một block `ToolCall` bán phần. Nếu vòng lặp tác tử chỉ kiểm tra *"có `ToolCall` thì thực thi"* mà bỏ qua `stop_reason`, hệ thống có thể ghi đè nội dung hỏng lên đĩa hoặc bỏ sót lỗi cú pháp nguy hiểm; ngoài ra, khi chạy song song nhiều công cụ, việc ghi `ToolResult` theo thứ tự hoàn thành thực tế thay vì thứ tự nguồn `source_index` cũng khiến nhà cung cấp từ chối biên bản.
3. **Mất lịch sử nhánh thử nghiệm và đứt cặp công cụ khi nén ngữ cảnh:** Một mảng hội thoại phẳng (`Vec<Message>`) ép người dùng phải xóa hoặc ghi đè nhánh cũ mỗi khi muốn thử hướng sửa lỗi khác. Tệ hơn, nếu thuật toán nén ngữ cảnh chỉ cắt lát theo số token gần nhất mà không kiểm tra loại thông điệp, ranh giới cắt có thể rơi trúng ngay vào một `ToolResult` — tách rời kết quả khỏi lời gọi `Assistant(ToolCall)` tương ứng.
4. **Phá hỏng `BOM`/`CRLF` và rách bộ đệm cuộn đầu cuối (Scrollback Tearing):** Hàm `edit` ngây thơ chuẩn hóa toàn bộ tệp về `\n` sẽ làm hỏng kết thúc dòng Windows hoặc mất dấu UTF-8 BOM ở những vùng không hề chỉnh sửa, sinh ra hàng nghìn dòng nhiễu trong `git diff`. Trong khi đó, giao diện dòng lệnh vẽ lại toàn màn hình ở mỗi token stream hoặc vá đè dòng đã trôi lên phía trên vùng nhìn thấy (`viewport_top`) sẽ gây nhấp nháy nặng và làm rách lịch sử cuộn đầu cuối.

Pi giải quyết trọn vẹn cả bốn bài toán này bằng bốn cỗ máy đại số tinh xảo chạy hoàn toàn tách biệt khỏi I/O thật.

### Mục tiêu học tập

Hoàn tất chương này và chạy xanh toàn bộ 45 bài kiểm thử của `code/ch116`, bạn có thể:

1. Dựng lõi `pi-ai` với hàng đợi `FifoQueue<T>` hai ngăn xếp, máy Mealy stream và bộ chuyển đổi đa nhà cung cấp.
2. Thiết kế máy trạng thái `step_agent` tách `Steering` khỏi `FollowUp`, chặn `StopReason::Length` và giữ thứ tự `ToolResult`.
3. Vận hành cây phiên bất biến `SessionTree` JSONL v3 với `branch`, `ContextEdit`, `find_cut_point` an toàn và tổ tiên chung LCA.
4. Cài đặt lõi bốn công cụ trên trait `ToolOps`, khớp mờ giữ nguyên BOM/CRLF và chuỗi hook `ControlFlow` bảo vệ prompt.
5. Chứng minh bộ kết xuất TUI vi sai `diff_screen` bọc đồng bộ DEC và thỏa luật tương đương framebuffer trên `MockTerminal`.

### Tiên quyết & tham chiếu chéo

Chương này kế thừa trực tiếp hai trụ cột đã trình bày trước đó trong giáo trình (xem thêm định nghĩa tại [Bảng thuật ngữ](GLOSSARY.md)): nền tảng lập trình hàm và luật đại số ở [Chương 13–20](chuong_13.md) cùng [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) (Vị nhóm `Monoid`, Máy Mealy `(State, Event) -> (State, Vec<Effect>)`, Phép biến đổi tự nhiên, Con trỏ cây Zipper và `std::ops::ControlFlow` cho đường ống Kleisli), kết hợp cùng kỹ nghệ harness, tiền tố KV-cache và tách biệt Lõi Thuần Hàm / Vỏ Mệnh Lệnh tại [Chương 86–91](chuong_86.md) và [Chương 113](chuong_113.md)–[Chương 115](chuong_115.md).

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
  ┌──────────────────────────────────────────────────────────────────────────────┐
  │                 LÕI THUẦN HÀM PI (Pure std Rust 2024, Zero I/O)              │
  │                                                                              │
  │  Step 1 pi-ai     : FifoQueue<T> ─▶ reduce_stream_event (Mealy)              │
  │                     SystemState Monoid + 2-Pass transform_messages           │
  │  Step 2 pi-agent  : PendingQueue (Steering / FollowUp) ─▶ step_agent         │
  │  Step 3 Session   : SessionTree JSONL v3 + ContextEdit + find_cut_point      │
  │                     + LCA common_ancestor / abandoned_branch / FileOps       │
  │  Step 4 4-Tools   : read / write / edit (BOM+CRLF+fuzzy) / bash over ToolOps │
  │                     + SystemPrompt diff + ControlFlow restore_system_msgs    │
  │  Step 5 pi-tui    : diff_screen(prev, next, viewport_top, width_changed)     │
  └──────────────────────────────────────────────────────────────────────────────┘
```

### Bảng đối chiếu liên ngôn ngữ & kiến trúc

Bảng dưới đây đối chiếu lý do đánh đổi thiết kế giữa **Pi TypeScript gốc (`earendil-works/pi`)**, **Agent Harness Python/JS truyền thống**, và **triển khai Rust 2024 thuần `std` (`code/ch116`)**:

| Khía cạnh kiến trúc | Python / JS Harness truyền thống | TypeScript / Node.js Pi gốc (`v1.8.0`) | Rust 2024 `code/ch116` (Clean-Room) | Lý do đánh đổi thiết kế |
|---|---|---|---|---|
| **Hàng đợi & Stream** | `list.pop(0)` tốn `O(n)` dịch mảng hoặc callback lồng nhau dễ mất thứ tự | `FifoQueue` 2 ngăn xếp `O(1)` khấu hao + `AsyncIterable` `EventStream` | `FifoQueue<T>` thuần + máy Mealy `reduce_stream_event` không cấp phát thừa | Giữ độ phức tạp `O(1)` khấu hao không dùng `unsafe` hay vòng lặp sự kiện ẩn |
| **Chuyển đổi đa nhà cung cấp** | `dict` động; dễ lọt `Thinking` ngoại lai hoặc quên đóng `ToolCall` mồ côi | `transformMessages` 2 lượt trên union type kiểm tra ở runtime | `ContentBlock` đóng kín (`enum`) + `transform_messages_for_model` ép vét cạn | Trình biên dịch chặn bỏ sót biến thể ngay lúc build; ID ánh xạ tất định qua `BTreeMap` |
| **Vòng lặp & Song song** | Vòng `while` trộn I/O; trộn hàng đợi ưu tiên; commit theo thứ tự hoàn thành | `PendingMessageQueue` tách `Steering`/`FollowUp`; `Promise.all` + map lại vị trí | Hàm thuần `step_agent -> (AgentMachine, Vec<AgentEffect>)` + `BTreeMap<usize, _>` | Tách rạch ròi phán quyết thuần hàm khỏi hiệu ứng mạng; kiểm thử đảo thứ tự hoàn tất 100% tất định |
| **Lịch sử phiên & Nén** | Mảng tuyến tính `messages[-N:]`; cắt nhầm giữa `ToolCall` và `ToolResult` | `SessionManager` JSONL v3 append-only + con trỏ `leafId` + `findCutPoint` | `SessionTree` bất biến (`BTreeMap<EntryId, usize>`) + LCA + `FileOps` Monoid | Không phụ thuộc hash ngẫu nhiên; mọi nhánh cũ giữ nguyên bất biến; cấm tách cặp công cụ |
| **Sửa tệp & Hooks** | `str.replace` làm mất CRLF/BOM; plugin sửa mảng trực tiếp làm rơi `SystemMessage` | `applyReplacementsToOriginal` + `restoreSystemMessages` sau từng hook | `apply_edits_preserving_bom_and_crlf` đếm con trỏ byte + `ControlFlow` Kleisli | Đảm bảo bảo toàn tiền tố KV-cache và giữ nguyên từng byte vùng không sửa |
| **Kết xuất TUI** | `clear()` + in toàn màn hình gây nhấp nháy và hỏng cuộn | `TuiMainScreen.doRender` ghi `stdout` qua `CSI ?2026h/l` & `CURSOR_MARKER` | Hàm thuần `diff_screen -> Vec<TermOp>` + `MockTerminal` kiểm chứng luật đẳng thức | Biến giao diện đầu cuối thành phép so khớp mảng chuỗi kiểm chứng được từng dòng |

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

> **Ghi chú đối chiếu kiến trúc:** Pi còn chứa thêm `packages/env/daemon` (một daemon SSH bằng Rust 2024) và các gói phụ trợ như `pi-schema`, `pi-mcp`, `pi-codemode`, `pi-durable`. Điểm mấu chốt của cấu trúc phân lớp trong Pi là luồng phụ thuộc một chiều hoàn toàn không chu trình: `tui` và `coding-agent` không bao giờ rò rỉ vào `ai`; toàn bộ logic chuyển đổi thông điệp, hàng đợi vòng lặp, cây phiên và kết xuất vi sai đều thuần túy nên có thể ghép vào một crate độc lập `code/ch116` không cần `unsafe` hay I/O thật.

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

### 4.4 Hộp Đối mẫu (`❌`) vs Chuẩn mực `Effective Rust 2024` (`✅`)

1. **Hàng đợi sự kiện stream (`FifoQueue<T>`):**
   - ❌ **Đối mẫu:** Dùng `Vec::remove(0)` để rút sự kiện đầu hàng đợi; mỗi lần rút phải dịch chuyển toàn bộ các phần tử còn lại về trái với chi phí `O(n)`.
   - ✅ **Chuẩn mực Rust 2024:** Dùng hai ngăn xếp `incoming` / `outgoing` trong `FifoQueue<T>`. Mọi phép đẩy vào `incoming` là `O(1)`, còn `dequeue` chỉ dốc `incoming` sang `outgoing` khi `outgoing` cạn — giữ độ phức tạp khấu hao `O(1)` trên cả chuỗi bất kỳ.
2. **Xử lý công cụ cắt cụt & song song (`step_agent`):**
   - ❌ **Đối mẫu:** Thấy `ContentBlock::ToolCall` là đẩy thẳng vào bộ thực thi bất kể `StopReason::Length`, và nối `ToolResult` vào lịch sử theo thứ tự `Promise`/tác vụ nào xong trước.
   - ✅ **Chuẩn mực Rust 2024:** Chặn toàn bộ `calls` khi `stop_reason == StopReason::Length` để trả `ToolResult` báo lỗi thay vì chạy JSON vỡ; khi chạy song song, phát `ToolExecutionEnd` theo thứ tự xong thật cho UI nhưng thu thập vào `BTreeMap<usize, ToolCallOutcome>` theo `source_index` trước khi commit.
3. **Vá chuỗi tệp đa byte & giữ nguyên CRLF (`edit`):**
   - ❌ **Đối mẫu:** Chạy `normalize_to_lf` trên toàn tệp, thay thế chuỗi, rồi ghi thẳng bản LF xuống đĩa (làm hỏng toàn bộ kết thúc dòng CRLF và đánh mất BOM `\u{FEFF}` ở đầu tệp), hoặc dùng chỉ số byte trên bản LF để cắt trực tiếp trên bản gốc CRLF.
   - ✅ **Chuẩn mực Rust 2024:** Tách BOM bằng `split_bom`, đối chiếu khớp chính xác rồi khớp mờ trên bản LF, nhưng ánh xạ chỉ số qua con trỏ kép `(orig_pos, norm_pos)` trong `apply_replacements_to_original` (chỉ `\r\n` tăng `orig_pos` thêm 2 cho mỗi bước `norm_pos`), rồi gắn lại BOM ở đầu.
4. **Cây phiên bền vững & tất định (`SessionTree`):**
   - ❌ **Đối mẫu:** Lưu lịch sử bằng `HashMap<String, Entry>` và sửa đè mảng tin nhắn tại chỗ khi người dùng quay lui hoặc chạy `ContextEdit`.
   - ✅ **Chuẩn mực Rust 2024:** Lưu nút chỉ-thêm trong `Vec<SessionEntry>` cùng chỉ mục `BTreeMap<EntryId, usize>` tất định. Mọi `branch`, `reset_leaf` hay `ContextEdit` đều không đột biến nhánh cũ mà chỉ chiếu ngữ cảnh trên `active_path`.
5. **Đường ống Extension & bảo vệ tiền tố KV-cache (`ExtensionRunner`):**
   - ❌ **Đối mẫu:** Truyền toàn bộ mảng tin nhắn (gồm cả `SystemMessage`) cho plugin có thể xóa nhầm, hoặc luôn xây dựng lại một `SystemMessage` mới ở đầu mảng làm mất sự nguyên vẹn của hệ thống giữa hội thoại.
   - ✅ **Chuẩn mực Rust 2024:** Ghép hook bằng `std::ops::ControlFlow` (dừng sớm không cần cờ boolean), lọc bỏ `SystemMessage` trước khi đưa vào `ContextHook`, và dùng `restore_system_messages` trả nguyên `original` khi phần hiển thị không đổi — chỉ tái lập từ `SystemState` khi mảng bị biến đổi thực sự.
6. **Kết xuất đầu cuối vi sai (`diff_screen`):**
   - ❌ **Đối mẫu:** Xóa màn hình và vẽ lại toàn bộ khung sau mỗi token stream, hoặc chỉ vá dòng bẩn ngay cả khi `first_changed < viewport_top` (khiến bản ghi scrollback bị lệch vĩnh viễn với bộ đệm màn hình).
   - ✅ **Chuẩn mực Rust 2024:** Bọc mọi bản vá `[first_changed..=last_changed]` trong `BeginSync`/`EndSync` (`CSI ?2026h/l`), trả mảng rỗng khi `prev == next`, và chủ động lùi về `FullRedraw` kèm xóa scrollback (`CSI 3J`) bất cứ khi nào thay đổi chạm vùng trên `viewport_top` hoặc đổi chiều rộng.

---

## 5. Xây dựng từng bước từ số không (Step 1 → Step 6)

### Step 1 (`pi-ai` Core): `FifoQueue<T>`, Mealy Fold & `transform_messages_for_model`

Thay vì dùng hàng đợi vòng lớn hoặc đảo mảng `O(n)` ở `Vec::remove(0)`, Pi cài `FifoQueue<T>` bằng hai ngăn xếp `incoming` và `outgoing`: mọi phép `enqueue` đẩy vào `incoming` (`O(1)`), và chỉ khi `outgoing` rỗng thì `dequeue` mới dốc ngược toàn bộ `incoming` sang `outgoing` — đạt `O(1)` khấu hao vì mỗi phần tử chỉ chuyển ngăn xếp tối đa một lần.

Sơ đồ bố cục Stack/Heap và quá trình dốc ngăn xếp khi `outgoing` cạn:

```text
  BỐ CỤC HAI NGĂN XẾP `FifoQueue<T>` (O(1) KHẤU HAO)
  ─────────────────────────────────────────────────────────────────────────────
  1. enqueue("start"), enqueue("delta"):
     incoming: [ "start", "delta" ]   (top = "delta")
     outgoing: [ ]                    (rỗng)

  2. dequeue() đầu tiên -> `outgoing` rỗng nên dốc ngược `incoming`:
     incoming: [ ]
     outgoing: [ "delta", "start" ]   (top = "start") ──▶ pop() trả "start"!

  3. enqueue("done") khi `outgoing` vẫn còn "delta":
     incoming: [ "done" ]             (O(1), không động tới `outgoing`)
     outgoing: [ "delta" ]            ──▶ dequeue() kế tiếp lấy ngay "delta"!
```

Trên nền `FifoQueue<StreamEvent>`, `reduce_stream_event` thực hiện phép gấp Mealy Machine biến các mảnh `ThinkingDelta`, `TextDelta` và `ToolCallArgsDelta` thành `PartialAssistant` và chốt thành `AssistantMessage` khi gặp `Done` hoặc `Error`. Một khi `acc.finished == true`, mọi sự kiện thừa đến sau đều trả `StreamTransition::NoOp` để bảo vệ tính lũy đẳng của đầu ra.

Tiếp đó, `transform_messages_for_model` thực thi **chính xác 2 lượt chuyển đổi**:
- **Lượt 1 (Chuẩn hóa theo năng lực mô hình đích):**
  - Nếu `!target.supports_images`: nén mọi dải `Image` liên tiếp trong `User` và `ToolResult` thành một khối văn bản placeholder duy nhất (`NON_VISION_USER_IMAGE_PLACEHOLDER` hoặc `NON_VISION_TOOL_IMAGE_PLACEHOLDER`).
  - Nếu `a.model != target.model` (*cross-provider*): loại toàn bộ khối `Thinking` ngoại lai (tránh rò rỉ suy luận nội bộ thành văn bản thường hoặc lỗi xác thực chữ ký), tước `text_signature` và `thought_signature`, đồng thời ánh xạ `ToolCall::id` qua `normalize_id` (ví dụ chuyển ID 450 ký tự có dấu `|` của OpenAI Responses sang chuẩn ASCII 1..64 ký tự với FNV-1a suffix `_{hash:016x}`) và cập nhật `ToolResult::tool_call_id` qua bảng `id_map`.
  - Ngược lại, nếu cùng mô hình gốc (`same_model`), giữ nguyên các khối `Thinking` đã mã hóa (`redacted`) hoặc có `thinking_signature` để phục hồi chuỗi lập luận.
- **Lượt 2 (Vá cấu trúc & đóng orphan tool call):**
  - Bỏ qua các lượt `Assistant` có `StopReason::Error` hoặc `StopReason::Aborted` để tránh lỗi API kiểu *"reasoning without following item"*.
  - Nếu `target.splits_error_tool_images == true` (Anthropic / Bedrock Claude), `split_error_tool_result_images` rút ảnh khỏi các `ToolResult` có `is_error == true` thành placeholder văn bản, rồi gom thành một tin nhắn `User` ngay sau lô kết quả công cụ của lượt đó.
  - Giữ các `SystemMessage` xen giữa trong `held_system_messages` suốt thời gian `pending_calls` còn mở, rồi xả chúng ngay sau `close_pending_tool_calls` (tạo `ToolResult` lỗi `"No result provided"` cho mọi `ToolCall` bị ngắt bởi lượt `User`/`Assistant` mới hoặc EOF). Nếu `!target.supports_mid_convo_system`, toàn bộ `SystemMessage` được gấp lại qua `SystemState` thành một `SystemMessage` dẫn đầu duy nhất (`collapse_system_messages`).

Quy tắc định dạng mã công cụ Anthropic (viết trong khối `text` để tránh ký tự neo regex làm nhiễu parser văn xuôi):

```text
Anthropic tool_call.id pattern: ^[a-zA-Z0-9_-]{1,64}$
```

Sơ đồ dấu vết chuyển đổi 2 lượt trên một phiên chuyển từ OpenAI Responses sang Anthropic không hỗ trợ ảnh:

```text
  DẤU VẾT `transform_messages_for_model` (OpenAI GPT-5.2 ─▶ Anthropic Text-Only)
  ─────────────────────────────────────────────────────────────────────────────
  Đầu vào:
    [0] User(Image)
    [1] Assistant(Thinking("secret"), ToolCall(id="fc_1|xxx...400"))  [OpenAI]
    [2] ToolResult(tool_call_id="fc_1|xxx...400", ok)
    [3] Assistant(Text("aborted"), stop=Aborted)
    [4] Assistant(ToolCall(id="orphan|call"), stop=ToolUse)

  Sau Lượt 1 (Chuẩn hóa):
    [0] User(Text("(image omitted: model does not support images)"))
    [1] Assistant(ToolCall(id="fc_1_xxx..._<16hex>"))    <- xóa Thinking, remap ID
    [2] ToolResult(tool_call_id="fc_1_xxx..._<16hex>")    <- khớp bảng id_map
    [3] Assistant(stop=Aborted)                           <- giữ tạm để Lượt 2 lọc
    [4] Assistant(ToolCall(id="orphan_call"))             <- thay '|' bằng '_'

  Sau Lượt 2 (Vá cấu trúc):
    [0] User(omitted)
    [1] Assistant(ToolCall -> id 64 ký tự)
    [2] ToolResult(khớp id mới)
    (bỏ [3] vì StopReason::Aborted)
    [3] Assistant(ToolCall("orphan_call"))
    [4] ToolResult(id="orphan_call", is_error=true, "No result provided")  <- đóng mồ côi!
```

**Thí nghiệm 1 (`pi-ai` Core):** Cài đặt hàng đợi hai ngăn xếp `MiniFifo<T>` và bộ chuẩn hóa mã công cụ `normalize_anthropic_id` dùng hàm băm FNV-1a 64-bit, chạy kiểm chứng độc lập bằng `rustc`:

```rust
pub struct MiniFifo<T> {
    incoming: Vec<T>,
    outgoing: Vec<T>,
}

impl<T> MiniFifo<T> {
    pub fn new() -> Self {
        Self {
            incoming: Vec::new(),
            outgoing: Vec::new(),
        }
    }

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

pub fn normalize_anthropic_id(id: &str) -> String {
    let valid = !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if valid {
        return id.to_string();
    }
    let clean: String = id
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' {
                b as char
            } else {
                '_'
            }
        })
        .collect();
    if clean.len() <= 64 {
        return if clean.is_empty() {
            "tool_0".to_string()
        } else {
            clean
        };
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    let suffix = format!("_{hash:016x}");
    format!("{}{}", &clean[..64 - suffix.len()], suffix)
}

fn main() {
    let mut q = MiniFifo::new();
    q.push("start");
    q.push("delta");
    assert_eq!(q.pop(), Some("start"));
    q.push("done");
    assert_eq!(q.pop(), Some("delta"));
    assert_eq!(q.pop(), Some("done"));

    let openai_id = format!("fc_1|{}", "x".repeat(400));
    let mapped = normalize_anthropic_id(&openai_id);
    assert_eq!(mapped.len(), 64);
    assert!(!mapped.contains('|'));
}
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

Điểm tinh tế cần nắm chắc: khi chạy song song (`ToolExecutionMode::Parallel`), `ToolCallOutcome` có thể hoàn thành ngược thứ tự (`[source_index=1, source_index=0]`). Hàm `step_agent` phát sự kiện UI `ToolExecutionEnd` theo thứ tự xong thật để giao diện phản hồi tức thì, nhưng luôn gom kết quả vào `BTreeMap<usize, ToolCallOutcome>` theo `source_index` trước khi nối `ToolResult` vào `messages` để giữ đúng trật tự biên bản mà mọi nhà cung cấp LLM yêu cầu. Ngoài ra, trước mỗi `CallLlm`, hàm `declare_tool_changes` tính `diff_tool_declarations` so với trạng thái tái lập từ `replay_system_state`: chỉ khi tập công cụ thay đổi mới chèn thêm delta `SystemMessage`, còn nếu không đổi thì hoàn toàn giữ nguyên tiền tố lịch sử cho KV-cache. Toàn bộ lô chỉ tự dừng sớm không gọi lại LLM khi **mọi** kết quả đều đặt `terminate: true`.

**Thí nghiệm 2 (`pi-agent-core`):** Tách bạch thứ tự phát sự kiện UI (hoàn thành thực tế) với thứ tự ghi vào lịch sử LLM (`source_index` qua `BTreeMap`):

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallOutcome {
    pub source_index: usize,
    pub id: &'static str,
    pub output: &'static str,
}

pub fn commit_by_source_index(completed: Vec<CallOutcome>) -> (Vec<&'static str>, Vec<&'static str>) {
    let ui_order: Vec<&'static str> = completed.iter().map(|o| o.id).collect();
    let mut by_source = BTreeMap::new();
    for item in completed {
        by_source.insert(item.source_index, item.id);
    }
    let llm_order: Vec<&'static str> = by_source.into_values().collect();
    (ui_order, llm_order)
}

fn main() {
    let finished = vec![
        CallOutcome { source_index: 1, id: "call_edit", output: "ok" },
        CallOutcome { source_index: 0, id: "call_read", output: "src" },
    ];
    let (ui_order, llm_order) = commit_by_source_index(finished);
    assert_eq!(ui_order, vec!["call_edit", "call_read"]);
    assert_eq!(llm_order, vec!["call_read", "call_edit"]);
}
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét hai tình huống trong lõi `pi-ai` và `pi-agent-core` của `code/ch116`:
1. Khi chạy `transform_messages_for_model` từ `openai-responses` sang `anthropic-messages`, vì sao phải giữ `SystemMessage` nằm xen giữa trong `held_system_messages` khi `pending_calls` đang mở thay vì đẩy thẳng vào `result` ngay khi gặp?
2. Ở `AgentMachine`, giả sử trợ lý vừa trả về `StreamFinished` với `stop_reason == StopReason::Length` kèm một `ContentBlock::ToolCall { id: "t1", args_json: "{\"path\":\"a", .. }`, đồng thời trước đó người dùng đã đẩy vào cả một `FollowUp` và một `Steer`. Chuyện gì xảy ra ở ngay lần gọi `step_agent` đó: công cụ `"t1"` có được chạy không, `phase` mới là gì, và hàng đợi nào được rút trước?

- **Phân tích**:
  1. Ở các nhà cung cấp như Anthropic hoặc OpenAI Responses, mọi `Assistant` chứa `ToolCall` bắt buộc phải được nối ngay sau bởi đầy đủ `ToolResult` tương ứng trước khi xuất hiện bất kỳ tin nhắn vai trò khác nào (kể cả `System`, `User`, hay `Assistant` mới). Nếu một `SystemMessage` xen vào giữa cặp `Assistant(ToolCall)` và `ToolResult` (hoặc trước `close_pending_tool_calls`), API sẽ từ chối vì phá vỡ cặp công cụ liền kề. Bằng cách tạm giữ vào `held_system_messages` rồi xả ngay sau `flush_pending`, mọi orphan tool call đều được đóng trước bằng `ToolResult("No result provided", is_error: true)` rồi mới tới `SystemMessage`.
  2. Vì `assistant.stop_reason == StopReason::Length`, nhánh bảo vệ trong `step_agent` **tuyệt đối không** phát `AgentEffect::ExecuteTools`: nó tự tạo `ToolResultMessage` báo lỗi cắt cụt cho `"t1"`, phát `TurnEnd`, rồi gọi `continue_inner_or_outer(..., false)`. Bên trong hàm này, vòng trong (`steering_queue`) được kiểm tra **trước** vòng ngoài (`follow_up_queue`): tin nhắn `Steer` được rút và gửi kèm vào `CallLlm`, `phase` chuyển về `AgentPhase::WaitingForLlm`, còn tin nhắn `FollowUp` vẫn nằm nguyên trong `follow_up_queue` chờ tới khi vòng trong kết thúc hoàn toàn.

</details>

---

### Step 3 (`SessionTree` JSONL v3): Cây bất biến, `ContextEdit`, `find_cut_point` & LCA

`SessionTree` lưu lịch sử như một nhật ký JSONL chỉ-thêm (`CURRENT_SESSION_VERSION = 3`) có hai trường liên kết cây `(id, parentId)` cùng con trỏ `leaf: Option<EntryId>`:

```text
  DẤU VẾT CÂY PHIÊN BẤT BIẾN, LCA & `FileOps` MONOID
  ─────────────────────────────────────────────────────────────────────────────
  [e1: user ("root")]
       │
       ├──▶ [e2: assistant (read a.rs, read b.rs)]
       │         │
       │         └──▶ [e3: assistant (edit a.rs)]   <-- old_leaf (nhánh A bị rời)
       │
       └── (branch(&e1) + branch_with_summary) ──▶ [e4: branch_summary (from e3)] <-- leaf mới

  * Đường đi tới e3 : [e1, e2, e3]
  * Đường đi tới e1 : [e1]
  * common_ancestor(&e3, Some(&e1)) = Some(e1)
  * abandoned_branch(&e3, Some(&e1)) = [e2, e3]
  * collect_branch_file_ops([e2, e3]).compute_lists():
      read    = {"a.rs", "b.rs"}, edited = {"a.rs"}
      ==> read_only = ["b.rs"]    (vì a.rs đã sửa nên bị trừ khỏi read_only!)
      ==> modified  = ["a.rs"]
```

Các thao tác cốt lõi của Bước 3 gồm:
1. **Di chuyển con trỏ không đột biến quá khứ:** `branch(&target)` và `reset_leaf()` chỉ trả bản sao mới có `leaf` đổi chỗ; nhánh cũ vẫn nguyên vẹn trong `entries`. `branch_with_summary` kết hợp dời lá và gắn `EntryPayload::BranchSummary` mang `FileOps` cộng dồn của nhánh cũ.
2. **Chiếu ngữ cảnh qua `ContextEdit` & `Compaction`:** `project_context()` duyệt đường dẫn từ gốc tới `leaf`, tìm điểm `Compaction` mới nhất (`[compaction, ...kept_from(first_kept_entry_id)..]`), rồi áp dụng `ContextEdit` (mới nhất theo `target_id` thắng) chỉ trong phạm vi nhánh hiện hành — nhánh anh em không bị ảnh hưởng. Ngoài ra, `append` chủ động từ chối `ContextEdit` trỏ tới nút nằm ngoài nhánh đang hoạt động (`TargetNotOnActiveBranch`) hoặc trỏ vào siêu dữ liệu không phải tin nhắn (`NonEditableEntry`).
3. **`create_branched_session`:** trích đường dẫn đang hoạt động thành một phiên độc lập, bỏ `Label` trung gian nhưng tự động nối lại `parent_id` và cập nhật `first_kept_entry_id` nếu nút giữ đầu từng trỏ vào một `Label`, rồi gắn lại các nhãn đang hiệu lực ở cuối nhánh.
4. **Độ an toàn của `find_cut_point`:** khi tích lũy từ mới về cũ theo ước lượng bảo thủ `ceil(chars / 4)` đạt `keep_recent_tokens`, hàm chọn điểm cắt hợp lệ nhỏ nhất `>= i` trong `cut_points` (tuyệt đối loại `ToolResult` và `System`), quét lùi qua siêu dữ liệu rỗng, và đánh dấu `is_split_turn = true` kèm `turn_start_index` nếu cắt vào giữa một lượt tool call.
5. **Di trú JSONL v1 → v2 → v3:** bộ codec thuần `std` đọc từng dòng, tự sinh `EntryId`/`parent_id` cho tệp v1 tuyến tính, ánh xạ `firstKeptEntryIndex` sang `EntryId`, và đổi vai trò `"hookMessage"` (v2) thành `"custom"` (v3).

**Thí nghiệm 3 (`SessionTree` & `FileOps` Monoid):** Minh họa phép hợp Vị nhóm `FileOps` giữa hai đoạn nhánh và quy tắc trừ tập `read \ (written U edited)`:

```rust
use std::collections::BTreeSet;

#[derive(Default, Clone, PartialEq, Eq)]
pub struct MiniFileOps {
    pub read: BTreeSet<String>,
    pub written: BTreeSet<String>,
    pub edited: BTreeSet<String>,
}

impl MiniFileOps {
    pub fn combine(&self, other: &Self) -> Self {
        Self {
            read: self.read.union(&other.read).cloned().collect(),
            written: self.written.union(&other.written).cloned().collect(),
            edited: self.edited.union(&other.edited).cloned().collect(),
        }
    }

    pub fn compute_lists(&self) -> (Vec<String>, Vec<String>) {
        let modified: BTreeSet<String> = self.edited.union(&self.written).cloned().collect();
        let read_only: Vec<String> = self.read.difference(&modified).cloned().collect();
        (read_only, modified.into_iter().collect())
    }
}

fn main() {
    let branch_a = MiniFileOps {
        read: BTreeSet::from(["src/lib.rs".into(), "README.md".into()]),
        ..Default::default()
    };
    let branch_b = MiniFileOps {
        edited: BTreeSet::from(["src/lib.rs".into()]),
        ..Default::default()
    };
    let merged = branch_a.combine(&branch_b);
    let (read_only, modified) = merged.compute_lists();
    assert_eq!(read_only, vec!["README.md"]);
    assert_eq!(modified, vec!["src/lib.rs"]);
}
```

---

### Step 4: Hệ thống 4 công cụ tối giản & Đường ống `ControlFlow`

Thay vì đóng cứng 20–30 công cụ dễ phình prompt, Pi phơi bày **đúng 4 công cụ lõi** (`CORE_TOOL_NAMES = ["read", "write", "edit", "bash"]`) đứng sau trait `ToolOps`:

- **`read`:** đọc theo `offset` (1-indexed) và `limit`, sau đó áp dụng `truncate_head(2000 lines, 50 KiB)` — không bao giờ cắt ngang một dòng UTF-8, và gán `first_line_exceeds_limit = true` nếu ngay dòng đầu đã quá 50 KiB.
- **`write`:** tạo mới hoặc ghi đè toàn bộ tệp qua `ToolOps::write_file`.
- **`edit`:** nhận mảng `edits: [{ oldText, newText }]` (hoặc shim tương thích `oldText`/`newText` đơn lẻ), tách UTF-8 BOM bằng `split_bom`, chuẩn hóa LF để so khớp, thử khớp chính xác trước rồi mới fallback sang `normalize_for_fuzzy_match` (cắt khoảng trắng cuối dòng, chuẩn hóa nháy cong/gạch ngang Unicode/NBSP), từ chối chuỗi rỗng, chuỗi không tìm thấy, chuỗi xuất hiện `> 1` lần và các phép sửa chồng lấn (`prev.end > cur.start`), rồi dùng `apply_replacements_to_original` ghép lại vào văn bản gốc để giữ nguyên `\r\n` (CRLF) ở mọi vùng không chạm tới và gắn lại BOM đầu tệp.
- **`bash`:** gọi `ToolOps::exec_bash` và áp dụng `truncate_tail(2000 lines, 50 KiB)` giữ phần đuôi log mới nhất.

Hãy theo dõi cơ chế ánh xạ con trỏ kép `(orig_pos, norm_pos)` trong `apply_replacements_to_original` để hiểu vì sao `edit` không bao giờ cắt lệch qua ký tự `\r\n` hay UTF-8 đa byte:

```text
  DẤU VẾT CON TRỎ KÉP TRONG `apply_replacements_to_original`
  ─────────────────────────────────────────────────────────────────────────────
  raw_content:  "\u{FEFF}a\r\n“ok”  \r\nb\r\n"
  1. split_bom ─▶ bom = "\u{FEFF}", content = "a\r\n“ok”  \r\nb\r\n"
  2. normalize_to_lf(content) ─▶ "a\n“ok”  \nb\n"
     (chỉ số norm_pos bước 1 byte cho '\n', trong khi orig_pos bước 2 byte cho "\r\n")
  3. fuzzy_find_text khớp “ok” tại dòng 2 ─▶ widen_replacements_to_lines nới thành cả dòng
  4. to_original(norm_pos):
     norm 0 ('a') -> orig 0 | norm 1 ('\n') -> orig 1..3 ("\r\n") | ...
     ==> Dòng 1 ("a\r\n") và dòng 3 ("b\r\n") GIỮ NGUYÊN BYTE CRLF,
         chỉ dòng 2 được thay và mang kết thúc dòng phù hợp, cuối cùng ghép `{bom}{body}`!
```

Trên lớp `system-prompt.ts`, `build_system_prompt_sections` dựng từng mục có gắn thẻ XML (`preamble` không thẻ, `<tools>`, `<rules>`, `<addendum>`, `<project_context>`, `<skills>`, `<cwd>` và mục tùy biến hợp lệ). Khi công cụ `bash` được bật mà `grep`/`find`/`ls` vắng mặt, `<rules>` tự động chèn dòng *"Use bash for file operations like ls, rg, find"*. Hàm `diff_system_prompt_sections` chỉ trả về các mục thay đổi hoặc bị xóa (`None`) để giữ tối đa tiền tố prompt-cache.

Ở tầng mở rộng `ExtensionRunner`, các hook ghép nối theo phong cách Kleisli bằng `std::ops::ControlFlow`:
- `tool_call` trả `ControlFlow::Break(ToolCallBlockVerdict)` để chặn ngay mà không chạy các hook đứng sau.
- `tool_result` sửa đổi `content`, `details` hoặc `is_error` tuần tự hoặc kết thúc sớm.
- `context` chỉ nhìn thấy các tin nhắn phi-hệ-thống; sau **mỗi** hook, `restore_system_messages` kiểm tra: nếu mảng hiển thị không đổi, trả lại nguyên `original` (bảo toàn mid-conversation system message); nếu có cắt tỉa/biến đổi, tự động phát lại toàn bộ `SystemState` vào một `SystemMessage` dẫn đầu duy nhất rồi nối `[head, ...returned]`.

**Thí nghiệm 4 (BOM Split & `ControlFlow` Kleisli Short-Circuit):** Chứng minh tách UTF-8 BOM không làm mất `\r\n` và pipeline `try_fold` dừng ngay ở `ControlFlow::Break`:

```rust
use std::ops::ControlFlow;

pub fn split_bom(raw: &str) -> (&str, &str) {
    match raw.strip_prefix('\u{FEFF}') {
        Some(rest) => ("\u{FEFF}", rest),
        None => ("", raw),
    }
}

pub fn run_guard_pipeline<'a>(
    tool: &'a str,
    hooks: &[for<'b> fn(&'b str) -> ControlFlow<&'static str, &'b str>],
) -> ControlFlow<&'static str, &'a str> {
    hooks.iter().try_fold(tool, |cur, h| h(cur))
}

fn main() {
    let (bom, body) = split_bom("\u{FEFF}line1\r\nline2\r\n");
    assert_eq!(bom, "\u{FEFF}");
    assert!(body.starts_with("line1\r\n"));

    let block_bash: for<'b> fn(&'b str) -> ControlFlow<&'static str, &'b str> = |t| {
        if t == "bash" {
            ControlFlow::Break("policy blocked bash")
        } else {
            ControlFlow::Continue(t)
        }
    };
    let unreachable_hook: for<'b> fn(&'b str) -> ControlFlow<&'static str, &'b str> = |_| {
        unreachable!("short-circuited before reaching second hook")
    };
    let verdict = run_guard_pipeline("bash", &[block_bash, unreachable_hook]);
    assert_eq!(verdict, ControlFlow::Break("policy blocked bash"));
}
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba bất biến ở Bước 3 và Bước 4 trước khi mở phần phân tích:
1. Trên một `SessionTree`, nhánh cũ chứa hai nút sau điểm rẽ `r`: `a1` gọi `read("src/a.rs")` và `a2` gọi `edit("src/a.rs")` kèm `read("src/b.rs")`. Khi rẽ nhánh về `r`, hàm `collect_branch_file_ops(&abandoned).compute_lists()` trả về `read_only` và `modified` như thế nào? Vì sao `"src/a.rs"` không xuất hiện ở cả hai danh sách?
2. Trong `find_cut_point`, nếu ngân sách `keep_recent_tokens` dừng lại ngay tại chỉ số `2` vốn là một `ToolResultMessage` (trả kết quả cho `Assistant` ở chỉ số `1` trong lượt mở đầu bởi `User` ở chỉ số `0`), điểm cắt `first_kept_entry_index` và cờ `is_split_turn` sẽ có giá trị gì?
3. Vì sao `restore_system_messages` phải so sánh `returned == visible_before` để giữ nguyên `original` khi bằng nhau, thay vì luôn chạy `replay_system_state` rồi đặt một `SystemMessage` duy nhất ở đầu?

- **Phân tích**:
  1. `FileOps::compute_lists()` tính `modified = edited U written` (`["src/a.rs"]`), sau đó lấy hiệu tập `read_only = read \ modified`. Vì `"src/a.rs"` vừa nằm trong `read` vừa nằm trong `edited`, nó bị loại khỏi `read_only` nên `read_only == ["src/b.rs"]` và `modified == ["src/a.rs"]`. Nhờ tính giao hoán và lũy đẳng trên `BTreeSet`, kết quả không phụ thuộc vào thứ tự xuất hiện hay số lần tóm tắt nhánh lồng nhau.
  2. Vì `is_cut_point_message` loại `ToolResult` và `System`, chỉ số `2` không có mặt trong `cut_points`. Lệnh `.find(|&cand| cand >= 2)` nhảy tới phần tử hợp lệ tiếp theo sau `ToolResult` (ví dụ chỉ số `3` là câu trả lời tiếp của `Assistant`). Do chỉ số `3` là `Assistant` (không phải đầu lượt người dùng), `is_turn_start_entry` trả `false`, nên `find_cut_point` lùi về tìm đầu lượt và trả `is_split_turn = true`, `turn_start_index = Some(0)`.
  3. Trong các phiên hội thoại hỗ trợ `SystemMessage` xen giữa, lịch sử gốc `original` có thể có các ghi chú hệ thống nằm giữa lịch sử để giữ cố định các đoạn đã tính KV-cache phía trước. Nếu hook không hề chỉnh sửa phần tin nhắn nhìn thấy (`returned == visible_before`), việc gom lại thành một `SystemMessage` đầu tiên sẽ làm thay đổi tiền tố byte so với lượt gọi LLM ngay trước đó và gây trượt KV-cache toàn bộ lịch sử. Chỉ khi hook thực sự cắt tỉa hoặc biến đổi `returned`, hệ thống mới gộp `SystemState` lên đầu để bảo đảm các quy tắc hệ thống không bị rơi mất.

</details>

---

### Step 5 & Step 6: Bộ kết xuất TUI vi sai `diff_screen`, `MockTerminal` & Trình chạy Pi

`diff_screen(prev, next, viewport_top, width_changed)` cài đặt lại thuật toán cốt lõi của `TuiMainScreen.doRender()`:

1. Nếu `prev == next` → trả `vec![]` (0 byte thoát ra đầu cuối).
2. Nếu `width_changed || prev.is_empty() || next.is_empty()` hoặc dòng biến đổi đầu tiên nằm trên vùng nhìn thấy (`first_changed < viewport_top`) → bọc `FullRedraw(next)` trong `BeginSync` (`CSI ?2026h`) .. `EndSync` (`CSI ?2026l`) để xóa scrollback an toàn.
3. Ngược lại → di chuyển con trỏ tương đối tới `first_changed`, chỉ xóa (`CSI 2K`) và ghi lại đúng đoạn `[first_changed..=last_changed]` (cùng dọn sạch các dòng dư nếu `prev.len() > next.len()`), rồi đóng đồng bộ khung hình.
4. `diff_screen_with_cursor` dùng `extract_cursor_position` tìm APC zero-width `CURSOR_MARKER`, tính cột hiển thị (bỏ qua mã ANSI SGR `CSI ... m` và chuỗi APC), xóa sạch marker khỏi đầu ra và phát `MoveCursorCol` + `ShowCursor(true)`.

Sơ đồ so khớp vùng bẩn và ngưỡng an toàn `viewport_top` trên bộ đệm màn hình:

```text
  KẾT XUẤT VI SAI `diff_screen(prev, next, viewport_top=1, width_changed=false)`
  ─────────────────────────────────────────────────────────────────────────────
  Row 0: "scroll-0"      <── trên `viewport_top` (vùng scrollback lịch sử)
  ─────────────────────────────────────── viewport_top = 1 ────────────────────
  Row 1: "hdr"           == "hdr"
  Row 2: "spin: |"       != "spin: /"   <── first_changed = 2 >= viewport_top (AN TOÀN!)
  Row 3: "input: > "     != "input: > ok" <── last_changed = 3

  * Trường hợp A (sửa Row 2..3): phát BeginSync -> MoveRow(-1) -> CR -> Clear+Write Row 2
    -> Newline -> Clear+Write Row 3 -> EndSync  (full_redraws = 0, dirty_writes = 2!)
  * Trường hợp B (sửa Row 0 < viewport_top): bắt buộc phát BeginSync -> FullRedraw(next) -> EndSync!
```

**Thí nghiệm 5 (`pi-tui` Differential Planner):** Mô phỏng hàm thuần lập kế hoạch vẽ vi sai phân biệt `NoOp`, `PatchRange` và `FullRedraw` khi chạm vùng scrollback:

```rust
#[derive(Debug, PartialEq, Eq)]
pub enum MiniRenderPlan {
    NoOp,
    FullRedraw,
    PatchRange { first: usize, last: usize },
}

pub fn plan_diff(
    prev: &[&str],
    next: &[&str],
    viewport_top: usize,
    width_changed: bool,
) -> MiniRenderPlan {
    if prev == next {
        return MiniRenderPlan::NoOp;
    }
    if width_changed || prev.is_empty() || next.is_empty() {
        return MiniRenderPlan::FullRedraw;
    }
    let max_len = prev.len().max(next.len());
    let mut first_changed = None;
    let mut last_changed = 0usize;
    for i in 0..max_len {
        let o = prev.get(i).copied().unwrap_or("");
        let n = next.get(i).copied().unwrap_or("");
        if o != n {
            if first_changed.is_none() {
                first_changed = Some(i);
            }
            last_changed = i;
        }
    }
    let Some(first) = first_changed else {
        return MiniRenderPlan::NoOp;
    };
    if first < viewport_top {
        MiniRenderPlan::FullRedraw
    } else {
        MiniRenderPlan::PatchRange {
            first,
            last: last_changed,
        }
    }
}

fn main() {
    let prev = ["scroll-0", "hdr", "spin: |", "input: "];
    let next = ["scroll-0", "hdr", "spin: /", "input: "];
    assert_eq!(
        plan_diff(&prev, &next, 1, false),
        MiniRenderPlan::PatchRange { first: 2, last: 2 }
    );
    let scroll_edit = ["scroll-0-edited", "hdr", "spin: |", "input: "];
    assert_eq!(
        plan_diff(&prev, &scroll_edit, 1, false),
        MiniRenderPlan::FullRedraw
    );
}
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Kiểm tra ba tình huống biên của `diff_screen`, `extract_cursor_position` và `MockTerminal`:
1. Khi màn hình co ngắn từ 4 dòng (`["a", "b", "c", "d"]`) xuống 2 dòng (`["a", "b"]`) với `viewport_top = 0`, vì sao `diff_screen` không thể chỉ xóa 2 dòng cuối bằng `CSI 2K` rồi dừng lại ở dòng 3 mà phải kéo con trỏ ngược lên `next.len() - 1` trước `EndSync`?
2. Nếu dòng nhập liệu có mã màu ANSI ở phía trước con trỏ: `format!("input: \x1b[32mabc\x1b[0m{CURSOR_MARKER}def")`, hàm `extract_cursor_position` trả về cột hiển thị (`col`) bằng bao nhiêu, và có còn byte nào của `CURSOR_MARKER` xuất hiện trong chuỗi đầu cuối sau khi mã hóa `TermOp` không?
3. Khi `prev == next` (ví dụ tick đồng hồ không đổi nội dung hiển thị), `diff_screen` trả về bao nhiêu `TermOp` và bao nhiêu lần `BeginSync`?

- **Phân tích**:
  1. Lệnh `CSI 2K` trên đầu cuối thật (và trên `MockTerminal`) chỉ xóa nội dung ký tự của dòng hiện tại thành chuỗi rỗng `""` chứ không tự thu ngắn vector `lines`. Nếu dừng ở dòng 3, `MockTerminal` vẫn còn 4 dòng với 2 dòng rỗng ở cuối (`["a", "b", "", ""]`), vi phạm **Luật Tương Đương Framebuffer** `apply_ops(prev, diff_screen(prev, next, ...)) == next`. Bằng cách đưa con trỏ ngược lên `end_row = next.len() - 1` trước `EndSync`, phần mềm thu dọn các dòng rỗng nằm sau `cursor_row` và đưa màn hình ảo khớp chính xác `["a", "b"]`.
  2. Hàm `visible_width_without_ansi` bỏ qua hoàn toàn các chuỗi thoát CSI (`\x1b[32m`, `\x1b[0m`) và APC (`\x1b_...\x07`), nên chỉ đếm `"input: abc"` gồm **10** cột hiển thị (phát `CSI 11G` vì cột phần cứng ANSI tính từ 1). Ngay sau đó `extract_cursor_position` xóa sạch `CURSOR_MARKER` khỏi mọi dòng trong `next`, nên `encode_term_ops` không bao giờ để lọt chuỗi APC zero-width ra đầu cuối.
  3. `diff_screen` thoát sớm ngay ở dòng đầu với `Vec::new()` (**0** `TermOp`, **0** `BeginSync`, **0** byte ANSI), loại bỏ hoàn toàn việc nhấp nháy khung hình khi dữ liệu không thay đổi.

</details>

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

### 8.1 Bảng chẩn đoán mã lỗi `rustc` trọng tâm (`E0502`, `E0499`, `E0382`, `E0515`, `E0594`)

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân gốc rễ | Cách sửa chuẩn trong Rust 2024 |
|---|---|---|---|
| **E0502** | ``cannot borrow `*tree` as mutable because it is also borrowed as immutable`` | Giữ tham chiếu `&SessionEntry` từ `tree.get(...)` hoặc `tree.active_path()` rồi gọi phương thức `&mut tree` trong khi tham chiếu đọc vẫn còn dùng sau đó. | Đọc xong giá trị cần thiết (như `id.clone()` hoặc `id.len()`) để kết thúc mượn bất biến trước khi gọi phương thức cập nhật. |
| **E0499** | ``cannot borrow `*fs` as mutable more than once at a time`` | Gọi `fs.edit_entry(...)` hai lần để lấy đồng thời hai `&mut String` từ cùng một `BTreeMap` trong `InMemoryFsOps`. | Nhân bản chuỗi nguồn (`.clone()`) hoặc hoàn tất chỉnh sửa tệp thứ nhất rồi mới lấy `&mut` sang tệp thứ hai. |
| **E0382** | ``borrow of moved value: `id` `` | Chuyển quyền sở hữu `id: String` (hoặc `AgentMachine` / `PartialAssistant`) vào struct/hàm thuần rồi cố đọc lại biến cũ ở dòng dưới. | Đọc thông tin cần thiết trước khi move, giữ đầu ra mới mà hàm trả về, hoặc `.clone()` có chủ đích. |
| **E0515** | ``cannot return value referencing local variable `normalized` `` | Tạo chuỗi `normalized = raw.replace("\r\n", "\n")` cục bộ rồi cố trả về `&str` trỏ vào bộ đệm tạm sắp bị `Drop`. | Trả về `String` sở hữu thay vì `&str`, hoặc nhận `&str` đã chuẩn hóa từ bên ngoài. |
| **E0594** | ``cannot assign to `hits`, as it is a captured variable in a `Fn` closure`` | Cố ghi đếm/đột biến biến bên ngoài từ bên trong một hook mang ràng buộc `Fn(...)` thuần túy. | Giữ hook thuần hàm (trả phán quyết qua `ControlFlow`), hoặc đếm ở vòng gọi bên ngoài nơi nắm quyền sở hữu bộ đếm. |

### 8.2 Bẫy `clippy` & thiết kế đặc thù của Pi

| Triệu chứng (`rustc` / `clippy` / Thiết kế) | Nguyên nhân gốc rễ | Cách sửa chuẩn trong Rust 2024 |
|---|---|---|
| **`error: expected identifier, found reserved keyword gen`** | Từ phiên bản Rust 2024, `gen` trở thành từ khóa dành riêng cho generator | Đổi tên biến thành `generated_id` (tuyệt đối không giữ `gen` trần) |
| **`clippy::result_large_err` khi trả `Result<AssistantMessage, AssistantMessage>`** | Kiểu lỗi `AssistantMessage` vượt ngưỡng 128 byte khiến `Result` phình kích thước ngăn xếp | Dùng `enum StreamFoldOutcome { Completed(...), Failed(...) }` hoặc `Box<AssistantMessage>` |
| **`clippy::dead_code` dù đã đánh dấu `pub` trong `src/main.rs`** | Với binary crate (`main.rs` không có `lib.rs`), `rustc` coi `pub` chưa dùng ở `main()` là mã thừa | Gọi toàn bộ API công khai qua kịch bản trong `main()`, tuyệt đối không đặt `#![allow(dead_code)]` |
| **`apply_replacements_to_original` cắt nhầm giữa chuỗi đa byte UTF-8** | Cộng sai độ dài vì nhầm chỉ số byte trên văn bản LF với văn bản CRLF | Đếm tiến song song `orig_pos` và `norm_pos`: chỉ `\r\n` tăng `orig_pos` thêm 2 cho mỗi 1 bước `norm_pos` |
| **Gửi `ToolResult` song song theo thứ tự hoàn thành làm API trả lỗi 400** | Nhiều nhà cung cấp yêu cầu `ToolResult` khớp đúng trật tự khai báo của `ToolCall` | Dùng `ToolExecutionEnd` cho thứ tự xong thật, nhưng gom vào `BTreeMap<usize, ToolCallOutcome>` theo `source_index` trước khi commit |
| **`diff_screen` bỏ sót dòng trống ở đuôi khi màn hình co lại (`prev.len() > next.len()`)** | Xóa dòng thừa bằng `CSI 2K` để lại chuỗi rỗng nếu không di chuyển con trỏ lên và thu dọn phần dư | Đưa con trỏ lên lại `next.len() - 1` trước `EndSync` và cắt các dòng rỗng nằm sau `cursor_row` trong `MockTerminal` |

### 8.3 Phòng thí nghiệm Chẩn đoán `rustc --edition 2024`

Đoạn mã minh họa lỗi có chủ đích dưới đây (đặt trong khối mã đánh dấu `rust,ignore`) tái hiện đồng thời cả năm mã lỗi `E0502`, `E0499`, `E0382`, `E0515` và `E0594` trên đúng mô hình cây phiên, VFS và hook của Pi:

```rust,ignore
use std::collections::BTreeMap;

pub struct SessionEntry {
    pub id: String,
    pub parent_id: Option<String>,
}

pub struct MiniSession {
    pub entries: Vec<SessionEntry>,
    pub by_id: BTreeMap<String, usize>,
}

impl MiniSession {
    pub fn get(&self, id: &str) -> Option<&SessionEntry> {
        self.by_id.get(id).and_then(|&i| self.entries.get(i))
    }

    pub fn append_text(&mut self, id: &str) {
        let idx = self.entries.len();
        self.by_id.insert(id.to_string(), idx);
        self.entries.push(SessionEntry {
            id: id.to_string(),
            parent_id: None,
        });
    }
}

pub struct MiniFs {
    pub files: BTreeMap<String, String>,
}

impl MiniFs {
    pub fn edit_entry(&mut self, path: &str) -> &mut String {
        self.files.entry(path.to_string()).or_default()
    }
}

// 1. E0502: Giữ &SessionEntry từ `get()` trong khi gọi `&mut self` `append_text()`
pub fn borrow_entry_while_appending(tree: &mut MiniSession) {
    let cur = tree.get("e1");
    tree.append_text("e2");
    let _ = cur.map(|e| e.id.len());
}

// 2. E0499: Mượn `&mut fs` hai lần đồng thời để so sánh hai tệp đang mở sửa
pub fn double_mut_vfs(fs: &mut MiniFs) {
    let a = fs.edit_entry("a.rs");
    let b = fs.edit_entry("b.rs");
    a.push_str(b);
}

// 3. E0382: Dùng lại `id` sau khi đã move vào `SessionEntry`
pub fn reuse_after_move(id: String) -> usize {
    let entry = SessionEntry { id, parent_id: None };
    let _ = entry;
    id.len()
}

// 4. E0515: Trả tham chiếu `&str` trỏ vào chuỗi `normalized` tạo cục bộ khi chuẩn hóa LF
pub fn return_normalized_slice(raw: &str) -> &str {
    let normalized = raw.replace("\r\n", "\n");
    normalized.as_str()
}

// 5. E0594: Ghi đếm số hook đã chạy từ closure `Fn`
pub fn count_hooks_in_fn_closure<F: Fn(&str) -> bool>(hook: F, name: &str) -> bool {
    hook(name)
}

pub fn run_hook_counter() {
    let mut hits = 0usize;
    let _ = count_hooks_in_fn_closure(
        |name| {
            hits += 1;
            name == "bash"
        },
        "bash",
    );
}
```

Khi chạy `rustc --edition 2024 --crate-type lib` trên đoạn mã trên, trình biên dịch xuất ra năm chẩn đoán chuẩn xác sau:

```text
error[E0502]: cannot borrow `*tree` as mutable because it is also borrowed as immutable
  --> /tmp/ch116_diag.rs:41:5
   |
40 |     let cur = tree.get("e1");
   |               ---- immutable borrow occurs here
41 |     tree.append_text("e2");
   |     ^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
42 |     let _ = cur.map(|e| e.id.len());
   |             --- immutable borrow later used here

error[E0499]: cannot borrow `*fs` as mutable more than once at a time
  --> /tmp/ch116_diag.rs:48:13
   |
47 |     let a = fs.edit_entry("a.rs");
   |             -- first mutable borrow occurs here
48 |     let b = fs.edit_entry("b.rs");
   |             ^^ second mutable borrow occurs here
49 |     a.push_str(b);
   |     - first borrow later used here

error[E0382]: borrow of moved value: `id`
  --> /tmp/ch116_diag.rs:56:5
   |
53 | pub fn reuse_after_move(id: String) -> usize {
   |                         -- move occurs because `id` has type `String`, which does not implement the `Copy` trait
54 |     let entry = SessionEntry { id, parent_id: None };
   |                                -- value moved here
55 |     let _ = entry;
56 |     id.len()
   |     ^^ value borrowed here after move
   |
help: consider cloning the value if the performance cost is acceptable
   |
54 |     let entry = SessionEntry { id: id.clone(), parent_id: None };
   |                                  ++++++++++++

error[E0515]: cannot return value referencing local variable `normalized`
  --> /tmp/ch116_diag.rs:62:5
   |
62 |     normalized.as_str()
   |     ----------^^^^^^^^^
   |     |
   |     returns a value referencing data owned by the current function
   |     `normalized` is borrowed here

error[E0594]: cannot assign to `hits`, as it is a captured variable in a `Fn` closure
  --> /tmp/ch116_diag.rs:74:13
   |
66 | pub fn count_hooks_in_fn_closure<F: Fn(&str) -> bool>(hook: F, name: &st...
   |                                                             - change this to accept `FnMut` instead of `Fn`
...
71 |     let mut hits = 0usize;
   |         -------- `hits` declared here, outside the closure
72 |     let _ = count_hooks_in_fn_closure(
   |             ------------------------- expects `Fn` instead of `FnMut`
73 |         |name| {
   |         ------ in this closure
74 |             hits += 1;
   |             ^^^^^^^^^ cannot assign
```

Phiên bản đã sửa sạch cả năm lỗi trên theo chuẩn Rust 2024 biên dịch trơn tru không cảnh báo:

```rust
use std::collections::BTreeMap;

pub struct SessionEntry {
    pub id: String,
    pub parent_id: Option<String>,
}

pub struct MiniSession {
    pub entries: Vec<SessionEntry>,
    pub by_id: BTreeMap<String, usize>,
}

impl MiniSession {
    pub fn get(&self, id: &str) -> Option<&SessionEntry> {
        self.by_id.get(id).and_then(|&i| self.entries.get(i))
    }

    pub fn append_text(&mut self, id: &str) {
        let idx = self.entries.len();
        self.by_id.insert(id.to_string(), idx);
        self.entries.push(SessionEntry {
            id: id.to_string(),
            parent_id: None,
        });
    }
}

pub struct MiniFs {
    pub files: BTreeMap<String, String>,
}

impl MiniFs {
    pub fn edit_entry(&mut self, path: &str) -> &mut String {
        self.files.entry(path.to_string()).or_default()
    }
}

pub fn borrow_entry_cleanly(tree: &mut MiniSession) -> Option<usize> {
    let cur_len = tree.get("e1").map(|e| e.id.len());
    tree.append_text("e2");
    cur_len
}

pub fn copy_vfs_entry_sequentially(fs: &mut MiniFs) {
    let b_copy = fs.edit_entry("b.rs").clone();
    let a = fs.edit_entry("a.rs");
    a.push_str(&b_copy);
}

pub fn clone_or_inspect_before_move(id: String) -> usize {
    let len = id.len();
    let _entry = SessionEntry { id, parent_id: None };
    len
}

pub fn return_owned_normalized(raw: &str) -> String {
    raw.replace("\r\n", "\n")
}

pub fn count_hooks_pure(hooks: &[fn(&str) -> bool], name: &str) -> (bool, usize) {
    let mut hits = 0usize;
    let mut all_ok = true;
    for hook in hooks {
        hits += 1;
        all_ok &= hook(name);
    }
    (all_ok, hits)
}
```

---

## 9. Bài tập thực hành (Kèm Gợi ý & Lời giải)

Mỗi bài tập dưới đây biên dịch trực tiếp cùng `code/ch116/src/main.rs` trong `mod sol { use super::*; ... }` khi chạy `python3 scripts/check-book-code.py`.

### Bài 1 — Chuyển đổi đa nhà cung cấp 2 lượt & chuẩn hóa mã công cụ

Viết hàm `pub fn exercise_step1_cross_provider_handoff() -> Result<(), Box<dyn std::error::Error>>`:
1. Dùng `fold_stream` gấp một luồng sự kiện chứa khối suy luận (`ThinkingDelta` + `signature`), một lời gọi công cụ từ OpenAI có mã dài 100 ký tự chứa `|` (ví dụ `"fc_1|"` nối với 96 chữ `'a'`), rồi `Done { stop_reason: StopReason::ToolUse, ... }`.
2. Tạo biên bản gồm: tin nhắn `User` có ảnh, `Assistant` ở bước 1, `ToolResult` khớp mã dài đó, và một lượt `Assistant` bị ngắt với `StopReason::Aborted`, cộng thêm một `ToolCall` mồ côi chưa có kết quả.
3. Gọi `transform_messages_for_model` nhắm vào một `ModelSpec` Anthropic không hỗ trợ ảnh (`supports_images = false`, `supports_mid_convo_system = false`). Chứng minh: khối `Thinking` ngoại lai bị xóa, `User` được hạ cấp ảnh thành văn bản placeholder, mã công cụ sau chuẩn hóa thỏa `is_valid_anthropic_tool_id`, `ToolResult` được cập nhật đúng mã mới, lượt `Aborted` bị bỏ qua và `ToolCall` mồ côi được đóng bằng `ToolResult` có `is_error == true`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `StreamEvent::Start`, `ThinkingStart`/`ThinkingDelta`/`ThinkingEnd`, `ToolCallStart`/`ToolCallArgsDelta`/`ToolCallEnd`, `Done` rồi gọi `normalize_anthropic_tool_id` làm tham số chuẩn hóa cho `transform_messages_for_model`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Kiểm tra các phần tử `AgentEffect::EmitEvent(AgentEvent::ToolExecutionEnd { id, .. })` trong `Vec<AgentEffect>` trước khi đối chiếu danh sách `Message::ToolResult` trong `machine.messages`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Nhớ rằng `SessionTree` bất biến: mọi phương thức `append` và `branch` đều trả về `Result<SessionTree, SessionError>`. Dùng `tree.entries()` làm lát cắt cho `find_cut_point`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Trong JSON truyền vào `edit`, nhớ escape dấu ngoặc kép `\"dev\"`. Dùng `ExtensionRunner::run_context_hooks` để kiểm tra bất biến hệ thống.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

 Dùng `encode_term_ops(&ops)` để xác nhận không có `CURSOR_MARKER` xuất hiện trong chuỗi byte thoát ANSI và kiểm tra `apply_ops` trên mảng chuỗi.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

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
- [ ] `python3 scripts/check-book-code.py --chapters 116` biên dịch sạch cả các thí nghiệm lẫn 5 lời giải trong `mod sol`.
- [ ] `python3 scripts/check-katex.py --chapters 116` báo 0 lỗi KaTeX và `scripts/check-docs.py` xanh.

### Nguồn mã nguồn thật & đọc tiếp

- [earendil-works/pi (`v1.8.0` @ `38884a82562f5dade0a86ba838e3c6c32c440462`)](https://github.com/earendil-works/pi) *(chuyển hướng HTTP 301 từ `badlogic/pi-mono`)*: các gói tham chiếu trực tiếp `packages/ai`, `packages/agent`, `packages/coding-agent`, `packages/tui`.
- [ANSI / DEC Synchronized Output (`CSI ?2026h/l`)](https://gist.github.com/christianparpart/d8a62cc1ab659194337d73e399004036): chuẩn đóng khung cập nhật đầu cuối chống rách màn hình.

Chương trước: [Chương 115 — OpenCode Rune](chuong_115.md) · Chương tiếp theo: [Chương 117 — Xây Dựng Oh-My-Pi Từ Đầu](chuong_117.md). Đọc tiếp toàn cảnh giáo trình tại [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Gary Bernhardt — *Functional Core, Imperative Shell* (SCNA, 2012) & Greg Young — *CQRS Documents and Event Sourcing*.
2. Gérard Huet — *The Zipper* (Journal of Functional Programming 7(5), 1997): duyệt và chỉnh sửa cấu trúc cây bất biến.
3. Các kho mã nguồn mở tham chiếu clean-room: `anomalyco/opencode` (MIT), `every-app/open-seo` (MIT), `nexu-io/open-design` (Apache-2.0).
