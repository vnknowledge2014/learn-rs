# Chương 122: Ngữ Cảnh Trượt, Trí Nhớ Bền Vững, Lập Kế Hoạch Typestate & Tự Phục Hồi (Context Compaction, Persistent Memory, Typestate Planning & Self-Correction)

## Giới thiệu & Mục tiêu học tập

> **Chuyển thể sạch hoàn toàn sang Rust 2024 thuần `std` (0 crate ngoài)** từ **Modules 04–07** của khóa học [Agent Harness Course (`jiminelee/agent-harness-course`, MIT)](https://jiminelee.github.io/agent-harness-course/). Toàn bộ bốn cơ chế — nén cửa sổ ngữ cảnh bảo toàn mục tiêu gốc, lưu trữ trí nhớ bền vững ghi nguyên tử, lập kế hoạch DAG kiểm chứng bằng **Typestate** lúc biên dịch, và vòng tự phản biện phân loại lỗi — đều chạy ngoại tuyến tất định 100% và sẵn sàng biên dịch sang `wasm32-wasip1`.

Ở [Chương 121](./chuong_121.md), chúng ta đã ghép bộ phân tích JSON RFC-8259 với vòng lặp gọi công cụ để biến một lời gọi mô hình ngôn ngữ lớn (LLM) đơn lẻ thành tác tử biết tính toán và tra cứu dữ liệu. Tuy nhiên, ngay khi tác tử rời khỏi các bài thử ngắn `2`–`4` lượt để bước vào công việc thực tế — chạy qua hàng chục bước suy luận, vận hành liên tục nhiều ngày qua nhiều phiên, phân rã mục tiêu lớn thành đồ thị tác vụ phụ thuộc nhau, và đối diện với mạng chập chờn hoặc tham số JSON sai định dạng — một vòng lặp `while` tối giản sẽ sụp đổ trước bốn sự cố hệ thống kinh điển:

1. **Hội chứng mất trí nhớ ngắn hạn trong cửa sổ trượt ngây thơ (`messages[-N:]`)**: Một tác tử điều phối sự cố sản xuất chạy đến lượt thứ `16` thì tổng dung lượng lịch sử vượt trần `8.192` token của API. Đoạn mã cắt bớt bằng lát cắt cuối `messages[-10:]` vô tình hất văng hai phần tử đầu tiên là `messages[0]` (chỉ dẫn an toàn chỉ-đọc) và `messages[1]` (mã sự cố gốc từ người dùng). Kể từ lượt `17`, tác tử quên mất ràng buộc an toàn lẫn mục tiêu ban đầu, bắt đầu sửa nhầm cấu hình sản xuất thay vì chẩn đoán bản ghi lỗi.
2. **Sổ trí nhớ mất trắng khi tắt tiến trình hoặc rách tệp nửa chừng khi gặp sự cố**: Khi tắt máy chủ để nâng cấp, mọi quy tắc và bài học tác tử vừa khám phá ở phiên trước biến mất hoàn toàn nếu chỉ nằm trong RAM. Ngược lại, một đội kỹ thuật khác lưu thẳng cấu trúc xuống đĩa bằng `std::fs::write("memory.json", data)` nhưng quên cơ chế ghi nguyên tử; khi tiến trình bị `SIGKILL` (hết bộ nhớ hoặc mất điện) đúng lúc mới ghi được `137` byte đầu, tệp trí nhớ trên đĩa bị cắt cụt giữa chừng, làm toàn bộ tác tử ở phiên khởi động sau từ chối chạy vì dữ liệu hỏng.
3. **Thực thi mù quáng không có DAG, kẹt chu trình ẩn và gọi sai pha tại thời điểm chạy**: Một tác tử tự động hóa phát hành nhảy thẳng vào bước `publish` trước khi `compile` và `audit` hoàn thành, hoặc tự sinh ra kế hoạch có chu trình phụ thuộc `A -> B -> A` khiến bộ lập lịch treo vĩnh viễn. Trong mã Python kiểu động, trạng thái kế hoạch thường chỉ là một chuỗi `self.status = "draft"`, nên lỗi gọi `synthesize()` quá sớm chỉ nổ ra thành `RuntimeError` ở môi trường khách hàng.
4. **Vòng lặp thử lại mù quáng đốt tiền và kích hoạt khóa tài khoản**: Một vòng bao `retry(5)` không phân biệt nguyên nhân thất bại: khi gặp lỗi xác thực `401 Unauthorized` (`Fatal`), nó vẫn gửi tiếp `4` lần gây khóa cứng khóa API; còn khi LLM tạo sai cấu trúc JSON (`MalformedToolCall` vì thiếu trường bắt buộc), việc gửi lại nguyên xi lời gọi cũ trong `5` lần liên tiếp tốn thêm `15` USD–`40` USD cho mỗi phiên kẹt mà không truyền cho mô hình bất kỳ gợi ý sửa lỗi nào.

Kế thừa mô hình sở hữu và chuyển giao giá trị từ [Chương 06](./chuong_06.md), quy tắc vay mượn ở [Chương 07](./chuong_07.md), xử lý lỗi tường minh bằng `Result` ở [Chương 11](./chuong_11.md), thiết kế `trait` tại [Chương 12](./chuong_12.md), mô hình hóa miền nghiệp vụ và Typestate tại [Chương 20](./chuong_20.md) và [Chương 66](./chuong_66.md), thuật toán đồ thị tại [Chương 30](./chuong_30.md), cơ chế lưu trữ tệp bền vững từ [Chương 31](./chuong_31.md) và [Chương 89](./chuong_89.md), cùng nền tảng kỹ nghệ ngữ cảnh ở [Chương 56](./chuong_56.md) và [Chương 86](./chuong_86.md), chương này dựng nên bốn lớp phòng thủ vững chắc cho vòng đời tác tử trong crate [`code/ch122/src/main.rs`](./code/ch122/src/main.rs). Các thuật ngữ song ngữ trong bài tuân theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Thiết kế `ContextManager` tự động nén các bước trung gian khi vượt ngưỡng token nhưng luôn ghim cứng `System` và `Goal`.
- Xây dựng `MemoryStore` thuần `std` với `InMemoryStore` tương thích `wasm32` và `JsonFileStore` ghi nguyên tử qua tệp tạm rồi đổi tên.
- Áp dụng Typestate với `PhantomData` và thuật toán Kahn để chặn chu trình đồ thị và lỗi gọi sai pha lúc biên dịch.
- Cài đặt `ReflectionRunner` phân loại ba nhóm lỗi để dừng sớm lỗi `Fatal` và truyền gợi ý tự phản biện.
- Kiểm chứng 21 bất biến thiết kế của bốn mô-đun bằng bộ kiểm thử tất định ngoại tuyến không dùng `unsafe`.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung một tác tử AI thực hiện nhiệm vụ dài hơi giống như một **đoàn thám hiểm liên trạm nhiều ngày trong hang động sâu** — nơi không có sóng điện thoại, ánh sáng hạn chế và mọi sai sót thứ tự đều phải trả giá đắt:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG: BỐN KHỚP NỐI BẢO VỆ ĐOÀN THÁM HIỂM TÁC TỬ QUA NHIỀU PHIÊN LÀM VIỆC        │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                           │
│ [M04] LA BÀN TÁN ĐINH & CUỘN NHẬT KÝ TRƯỢT (`ContextManager`)                             │
│       • Bàn điều hướng nhỏ (`max_tokens`). La bàn (`System`) và Bản đồ đích (`Goal`)      │
│         được tán đinh riêng ở mép trái bàn (`pinned_system`, `pinned_goal`).              │
│       • Các tờ nhật ký đường đi (`stream`) đầy bàn -> Cuộn các tờ cũ ở đầu dòng thành     │
│         một mẩu tóm tắt ngắn (`CompactedSummary`), giữ `keep_recent` tờ mới nhất.         │
│       • La bàn và Đích đến không nằm trên ray trượt nên KHÔNG BAO GIỜ bị đẩy rơi!         │
│                                                                                           │
│ [M05] SỔ TAY CHIẾN DỊCH CHỐNG RÁCH TRANG (`MemoryStore` + Atomic `.tmp -> rename`)        │
│       • Kinh nghiệm sinh tồn (`Fact`, `Preference`, `Procedure`, `Lesson`) được ghi ra    │
│         sổ bền vững thoát ký tự đặc biệt (`\t`, `\n`, `\`) để không trộn cột.             │
│       • Khi cập nhật, viết trọn vẹn sang tờ nháp `.tmp` rồi tráo gáy sổ trong một nhịp    │
│         nguyên tử (`std::fs::rename`) -> mất điện giữa chừng cũng không hỏng sổ cũ!       │
│                                                                                           │
│ [M06] Ổ KHÓA CƠ KHÍ BA NẤC & BẢN ĐỒ DAG (`PlanSession<Draft | Executing | Done>`)         │
│       • Nấc `Draft`: Vẽ đồ thị phụ thuộc. Khi vặn chìa qua `Executing`, thuật toán Kahn   │
│         kiểm tra không có vòng lặp (`CyclicGraph`) rồi BẺ GÃY chốt bản nháp (move!).      │
│       • Nấc `Executing`: Chỉ mở khóa các bước mọi tiền đề đã `Completed` (`ready_steps`). │
│       • Nấc `Done`: Chỉ vặn tới khi không còn bước `Pending`, cho phép đọc `synthesis()`. │
│                                                                                           │
│ [M07] BỘ PHÂN LOẠI SỰ CỐ & PHIẾU NHẮC TỰ SỬA (`ReflectionRunner`)                         │
│       • Gặp cửa khóa chết (`401 Unauthorized` / `Fatal`): Ngắt ngay từ lần 1!             │
│       • Gặp lỗi điền sai biểu mẫu (`MalformedToolCall`): Kẹp phiếu nhắc đỏ                │
│         (`reflection_hint`) để người lái sửa tham số ở lượt kế tiếp.                      │
│       • Gặp nhiễu sóng (`Transient` `429`/`503`): Thử lại có giới hạn `max_attempts`.     │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn mô-đun này gắn khít với nhau thành chuỗi bất biến từ trong ra ngoài: **M04** bảo vệ bộ nhớ làm việc ngắn hạn trong từng phiên, **M05** bảo vệ tri thức tích lũy qua nhiều phiên, **M06** bảo vệ cấu trúc nhân quả giữa các bước hành động bằng hệ thống kiểu tĩnh, và **M07** bảo vệ từng bước thực thi trước lỗi mạng hay lỗi gọi công cụ của mô hình.

| Module gốc (`agent-harness-course`) | Cấu trúc Rust 2024 (`ch122`) | Đảm bảo kỹ thuật cốt lõi của Rust |
|---|---|---|
| `module04_context_management.py` | `context::ContextManager`, `ContextEntry`, `CompactionStats` | Tách biệt cấu trúc `pinned_system` & `pinned_goal` khỏi `stream`; không thể bị xóa nhầm khi trượt |
| `module05_persistent_memory.py` | `trait MemoryStore`, `InMemoryStore`, `JsonFileStore` | Kho `BTreeMap` tất định tương thích `wasm32`; escape ký tự điều khiển và ghi nguyên tử `.tmp -> rename` |
| `module06_planning.py` | `PlanSession<Draft \| Executing \| Done>` + `PhantomData` | **Trình biên dịch chặn ngay** nếu gọi `complete_step` trên bản nháp hoặc đọc `synthesis()` khi chưa xong bước |
| `module07_error_recovery.py` | `ErrorClass`, `RetryPolicy`, `ReflectionRunner`, `AttemptRecord` | Dừng tức thì lỗi `Fatal` ở lần `1`, ưu tiên phân loại chặt, kẹp trần tối thiểu `max(1)` và lưu vết chi tiết |

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. M04 — Quản lý Ngữ cảnh Trượt với Bất biến Ghim (`ContextManager`)

Khi một tác tử chạy vòng lặp đa lượt, lịch sử hội thoại tăng trưởng tuyến tính sau mỗi chu kỳ suy nghĩ và gọi công cụ (`Thought` + `ToolTrace`). Sai lầm phổ biến nhất ở các triển khai sơ khai là giữ toàn bộ tin nhắn trong một mảng duy nhất `Vec<Message>` rồi cắt đầu mảng bằng `messages.drain(0..excess)` hoặc giữ `messages[-N:]` khi vượt quá giới hạn token của mô hình. Với cách tổ chức phẳng như vậy, chỉ dẫn hệ thống (`System Prompt`) và mục tiêu gốc (`Original Goal`) nằm ở chỉ số `0` và `1` — nghĩa là chúng là **hai phần tử đầu tiên bị đẩy văng ra khỏi cửa sổ** ngay khi nén lần đầu tiên!

Module `context` trong [`code/ch122/src/main.rs`](./code/ch122/src/main.rs) biến yêu cầu *"không bao giờ quên mục tiêu gốc"* thành một **bất biến cấu trúc dữ liệu (structural invariant)** thay vì một bình luận dặn dò trong mã:

1. **Tách vùng ghim bất biến khỏi luồng trượt**: Kiểu `ContextManager` lưu `pinned_system: Option<ContextEntry>` và `pinned_goal: Option<ContextEntry>` ở hai trường riêng biệt bên ngoài `stream: Vec<ContextEntry>`. Hàm `compact_if_needed(&mut self)` chỉ có quyền thao tác trên `self.stream` — về mặt cấu trúc, nó hoàn toàn không động tới hai vùng ghim. Khi cần kết xuất đầu vào gửi tới LLM, phương thức `render_window(&self) -> Vec<&ContextEntry>` ghép theo đúng thứ tự bất biến `[pinned_system, pinned_goal, ...stream]`, chỉ trả về lát cắt tham chiếu mượn `&ContextEntry` mà không sao chép bất kỳ vùng đệm chuỗi `String` nào trên Heap.
2. **Ước lượng token thuần `std` (`estimate_tokens`)**: Hàm `estimate_tokens(text: &str) -> usize` dùng công thức bảo thủ:
   $$\text{Tokens}(s) = \max\left(1, \left\lceil \frac{\text{chars}(s)}{4} \right\rceil\right)$$
   Lưu ý hai chi tiết kỹ thuật quan trọng so với công thức ngây thơ `text.len() / 4`:
   - Thứ nhất, `text.chars().count()` đếm số **điểm mã Unicode (Unicode scalar values)** chứ không đếm số byte thô (`text.len()`), còn `.div_ceil(4)` làm tròn lên để không bị thiếu hụt phần dư. Do đó, chuỗi 19 ký tự có dấu `"Tiếng Việt có dấu"` có `19.div_ceil(4) = 5` token bất kể độ dài byte UTF-8 dài hơn. (Khi xử lý tài liệu tiếng Việt dày đặc cần biên độ an toàn cao hơn nữa cho BPE, bạn có thể áp dụng kỹ thuật tách byte ASCII/non-ASCII như ở [Chương 56](./chuong_56.md).)
   - Thứ hai, `.max(1)` bảo đảm ngay cả một thông điệp rỗng `""` cũng tiêu tốn tối thiểu `1` token, ngăn tác tử đẩy hàng triệu bản ghi rỗng vào `stream` mà tổng token vẫn báo bằng `0`.
3. **Khởi tạo an toàn biên (`ContextManager::new`)**: Phương thức `new(max_tokens, keep_recent)` chủ động kẹp `max_tokens.max(16)` và `keep_recent.max(1)`. Nếu không kẹp `keep_recent >= 1`, một người gọi truyền nhầm `keep_recent = 0` có thể khiến bước nén xóa sạch mọi bước kể cả bước vừa thực hiện xong, làm tác tử mất toàn bộ ngữ cảnh gần nhất.
4. **Ba chế độ hoạt động của `compact_if_needed(&mut self)`**:
   - **Chế độ 1 — Dưới ngưỡng ngân sách (`before <= max_tokens` hoặc `stream.len() <= 1`)**: Trả về `CompactionStats` ngay lập tức với `dropped_middle_entries = 0` và `compressed_summary = None`, chi phí bằng `0` phép cấp phát.
   - **Chế độ 2 — Đuôi mới nhất tự nó vượt ngân sách (`split_at == 0`)**: Khi `keep_recent >= stream.len()`, phần `older` rỗng nhưng tổng `total_tokens()` vẫn vượt `max_tokens` (ví dụ có một kết quả `ToolTrace` dài bất thường). Lúc này, vòng lặp `while self.total_tokens() > self.max_tokens && self.stream.len() > 1` tỉa dần phần tử cũ nhất ở đầu `stream`, nhưng **luôn dừng khi `stream.len() == 1`** để bảo toàn tối thiểu bước mới nhất cho tác tử tiếp tục lập luận.
   - **Chế độ 3 — Nén phần đầu vào một bản tóm tắt (`split_at > 0`)**: Hàm tách `older` bằng `self.stream.drain(0..split_at)`, rút gọn mỗi phần tử cũ thành đoạn trích tối đa `28` ký tự qua `e.text.chars().take(28)` (an toàn tuyệt đối tại ranh giới UTF-8, không bao giờ gây `panic!` như cắt lát `&e.text[..28]`), rồi ghép thành một `ContextEntry` mang loại `MessageKind::CompactedSummary` có dạng `"[Tóm tắt K bước trước: ...]"`. Trước khi chèn `summary_entry` vào đầu `stream`, hàm kiểm tra `pinned_cost + tail_cost + summary_tokens <= self.max_tokens`: nếu vừa ngân sách thì chèn vào `stream[0]` và ghi nhận `compressed_summary = Some(...)`; nếu ngân sách quá chật khiến bản thân dòng tóm tắt cũng gây tràn, hàm bỏ qua dòng tóm tắt và tỉa bớt phần cũ nhất trong đuôi nhưng vẫn giữ tối thiểu `1` bước cuối cùng.

Hãy theo dõi sơ đồ bộ nhớ Stack/Heap và quyền sở hữu `[R W O]` của `ContextManager::compact_if_needed()` theo phong cách Aquascope dưới đây:

```text
BỐ CỤC STACK / HEAP & DẤU VẾT SỞ HỮU [R W O] TRONG `ContextManager::compact_if_needed`
──────────────────────────────────────────────────────────────────────────────────────────
  STACK (`ContextManager`)                        HEAP (Vùng đệm String & Vec)
  ┌──────────────────────────────────┐
  │ max_tokens: 45                   │
  │ keep_recent: 2                   │
  │ pinned_system: Some(Entry#1)     │──────────► "System: Rust Harness"   (BẤT KHẢ XÂM PHẠM!)
  │ pinned_goal:   Some(Entry#2)     │──────────► "Goal: Deploy service"   (BẤT KHẢ XÂM PHẠM!)
  │ stream: Vec<ContextEntry>        │
  │  └─ (ptr, len=5, cap=8)          │──► [ Entry#3 | Entry#4 | Entry#5 | Entry#6 | Entry#7 ]
  └──────────────────────────────────┘      └─── `0..3` (`split_at=3`) ───┘  └── keep_recent=2 ──┘
                                                  │
        1. `self.stream.drain(0..3)`              ▼ (MOVE header Entry#3..#5 sang `older`, [R W O])
           Không clone buffer của Entry#6, #7!    older: Vec<ContextEntry>
                                                  │
        2. `chars().take(28)` + format!           ▼
           Tạo 1 bản tóm tắt mới                  summary_entry (MessageKind::CompactedSummary)
           `older` tự `Drop` giải phóng Heap!     │
                                                  ▼
        3. Kiểm tra `pinned + tail + summary <= max_tokens`:
           ├─ Đủ chỗ: `stream.insert(0, summary_entry)` -> [ Summary | Entry#6 | Entry#7 ]
           └─ Quá chật: bỏ summary, tỉa đầu tail -> giữ tối thiểu [ Entry#7 ] (`len >= 1`)
```

Chú ý chi tiết tinh tế ở bước kết xuất: nếu tác tử cần tính toán lại token hay nén nhiều lần liên tiếp, các `id` đơn điệu tăng dần (`next_id`) vẫn giữ nguyên bản sắc từng thông điệp qua mọi lần tóm tắt, giúp lớp truy vết (ở [Chương 123](./chuong_123.md)) phân biệt rành mạch bước nào còn nguyên bản và bước nào là `CompactedSummary`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử bạn khởi tạo `let mut ctx = ContextManager::new(24, 2);`, đặt `set_system("SYS_LONG_INSTRUCTIONS_24CHARS")` (`7` token) và `set_goal("GOAL_LONG_DESCRIPTION_24CH")` (`7` token). Sau đó bạn lần lượt đẩy `4` bước: bước 1 (`"step one payload"` — `4` token), bước 2 (`"step two payload"` — `4` token), bước 3 (`"step three very long payload data"` — `9` token), và bước 4 (`"step four Tiếng Việt có dấu"` — `7` token).

1. Khi đẩy bước 4 vào `stream`, giá trị của `preserve_tail` và `split_at` trong `compact_if_needed()` là bao nhiêu? Vì sao bản tóm tắt `[Tóm tắt 2 bước trước: ...]` **không** xuất hiện trong `render_window()` sau bước 4?
2. Liệu bước 4 có bị xóa khi `total_tokens()` vẫn vượt `max_tokens = 24` không (`7 + 7 + 9 + 7 = 30 > 24`)? Còn `pinned_system` và `pinned_goal` có bao giờ bị xóa khỏi `render_window()` không?
3. Nếu thay `"e.text.chars().take(28)"` bằng `&e.text[..28]` trên chuỗi bước 4 (`"step four Tiếng Việt có dấu"`), chuyện gì sẽ xảy ra ở thời điểm chạy?

- **Phân tích**:
  1. Lúc đẩy bước 4, `stream.len() == 4` (nếu giả sử bước 3 chưa kích hoạt nén hoàn toàn hoặc xét trạng thái trước khi nén với `4` mục) thì `preserve_tail = min(2, 4) = 2` và `split_at = 4 - 2 = 2`. Bản tóm tắt của `2` bước cũ dài khoảng `50+` ký tự, tức `summary_tokens >= 13` token. Lúc kiểm tra điều kiện chèn bản tóm tắt: `pinned_cost (14) + tail_cost (16) + summary_tokens (13) = 43 > 24`. Vì tổng vượt `max_tokens`, nhánh `else` được kích hoạt: bản tóm tắt bị hủy, sau đó vòng `while self.total_tokens() > 24 && self.stream.len() > 1` xóa bước 3 (`9` token) để còn lại `14 + 7 = 21 <= 24`. Do đó không có mục `CompactedSummary` trong cửa sổ cuối.
  2. Bước 4 luôn được giữ lại vì điều kiện vòng lặp ép chặt `self.stream.len() > 1`. Thậm chí nếu riêng bước 4 dài `50` token (> `24`), vòng lặp vẫn dừng khi `stream.len() == 1` để tác tử không bao giờ nhìn thấy một cửa sổ trống rỗng lịch sử. Và vì `pinned_system` cùng `pinned_goal` nằm hoàn toàn ngoài `stream`, mọi lần `render_window()` vẫn luôn đặt chúng ở chỉ số `[0]` và `[1]`.
  3. Chuỗi `"step four Tiếng Việt có dấu"` có byte thứ `28` cắt đúng giữa chuỗi UTF-8 đa byte của chữ có dấu (chẳng hạn `'ệ'` hoặc `'ó'`), nên `&e.text[..28]` sẽ **`panic!` (`byte index 28 is not a char boundary`)** và đánh sập toàn tiến trình. Dùng `chars().take(28)` duyệt theo điểm mã Unicode nên an toàn 100% trên mọi ngôn ngữ.
</details>

---

### 2. M05 — Kho Trí Nhớ Bền Vững CRUD, Serialization Thuần `std` & Ghi Nguyên Tử (`MemoryStore`)

Ngữ cảnh trượt (`ContextManager`) sống và chết cùng một phiên làm việc. Để tác tử tích lũy tri thức xuyên qua nhiều ngày — ghi nhớ quy ước dự án (*Fact*), sở thích người dùng (*Preference*), quy trình triển khai (*Procedure*), hay bài học rút ra sau lỗi (*Lesson*) — hệ thống cần tầng **Trí nhớ bền vững (`MemoryStore`)**.

Thiết kế trong `mod memory` của [`code/ch122/src/main.rs`](./code/ch122/src/main.rs) giải quyết ba bài toán kỹ thuật cốt lõi mà bản Python nguyên thủy chỉ làm sơ sài:

1. **Tách biệt giao diện trừu tượng và nền tảng (`InMemoryStore` vs `JsonFileStore`)**:
   - Trait `MemoryStore` định nghĩa đủ 5 phép toán CRUD + truy vấn: `save`, `get`, `list`, `search`, `delete`.
   - `InMemoryStore` lưu dữ liệu trong `BTreeMap<String, MemoryEntry>`. Chọn `BTreeMap` thay vì `HashMap` mang lại lợi thế kép: mọi phép `list()` và tuần tự hóa ra đĩa luôn xếp tăng dần theo `key` một cách tất định 100% (không bị nhiễu bởi hạt giống ngẫu nhiên `SipHash` của `HashMap` như đã cảnh báo ở [Chương 30](./chuong_30.md) và [Chương 56](./chuong_56.md)), và hoàn toàn không phụ thuộc hệ điều hành nên chạy mượt mà trên `wasm32-wasip1`.
   - `JsonFileStore` được gắn thuộc tính `#[cfg(not(target_arch = "wasm32"))]` để giữ sạch biên dịch WebAssembly, đóng vai trò lớp vỏ bền vững bọc `InMemoryStore` bên trong (`inner`): khi khởi tạo `open(path)` nó nạp dữ liệu cũ từ đĩa vào `BTreeMap`, còn mỗi lần `save` hay `delete` thành công nó gọi `flush()` đồng bộ lại toàn bộ bản chụp ra tệp.
2. **Xếp hạng tìm kiếm tất định với hai khóa sắp xếp (`search`)**:
   Hàm `search(query)` chuyển từ khóa sang chữ thường ASCII (`query.to_ascii_lowercase()`), kiểm tra chuỗi con xuất hiện trong bất kỳ trường nào của `(key, value, category.as_str())`, sau đó sắp xếp kết quả theo quy tắc:
   - Khóa chính: giảm dần theo `updated_tick` (`b.updated_tick.cmp(&a.updated_tick)`) — bài học hay quy tắc mới cập nhật luôn nổi lên đầu để nạp vào prompt.
   - Khóa phụ: tăng dần theo `key` (`a.key.cmp(&b.key)`) — nếu hai mục có cùng `updated_tick`, kết quả vẫn cố định thứ tự từ điển ở mọi lần chạy và trên mọi hệ điều hành.
3. **Định dạng lưu trữ thoát ký tự an toàn & Ghi nguyên tử (`.tmp` → `rename`)**:
   Tên `JsonFileStore` kế thừa tên module gốc `module05_persistent_memory.py` (`memory.json`), nhưng để giữ crate **100% thuần `std` (0 crate ngoài)** mà không phải nhúng thêm một bộ phân tích JSON đầy đủ vào mỗi chương độc lập, `ch122` cài đặt định dạng bản ghi dòng văn bản thuần `std` gọn nhẹ có header `# learn-rs ch122 memory v1` và `4` cột phân cách bằng tab (`\t`): `updated_tick \t category \t escaped_key \t escaped_value`.
   - **Phòng chống tiêm cột và dòng giả (Record/TSV Injection)**: Nếu một `value` chứa ký tự xuống dòng `\n` hoặc tab `\t` (chuyện rất bình thường khi lưu đoạn mã hoặc prompt mẫu), việc ghi thô sẽ tách một mục thành hai dòng lỗi cấu trúc (`line N expected 4 tab-separated columns`). Do đó `escape_field` mã hóa tuần tự năm ký tự đặc biệt theo đúng thứ tự: `\` → `\\`, `\n` → `\\n`, `\r` → `\\r`, `\t` → `\\t`, `"` → `\"`. Ở chiều ngược lại, `unescape_field` duyệt bằng máy trạng thái ký tự `chars.next()`: gặp `\` thì đọc tiếp đúng ký tự kế sau; nếu gặp escape lạ hoặc dấu `\` rơi tự do ở cuối chuỗi sẽ lập tức từ chối bằng `Err(MemoryError::CorruptData(...))` thay vì nuốt lỗi im lặng.
   - **Mẫu Ghi Nguyên Tử (Atomic Write Pattern)**: Nếu viết thẳng vào tệp đích qua `std::fs::write(&self.path, data)` và tiến trình bị ngắt giữa chừng (hết RAM, Ctrl+C, mất điện), tệp cũ bị cắt cụt (truncated write) và cả dữ liệu cũ lẫn dữ liệu mới đều mất trắng. Thay vào đó, `JsonFileStore::flush()` tạo thư mục cha nếu cần (`create_dir_all`), ghi trọn vẹn dữ liệu mới vào tệp tạm `.tmp` (`self.path.with_extension("tmp")`), rồi gọi `std::fs::rename(&tmp_path, &self.path)`. Trên hệ thống tệp POSIX và hạt nhân hiện đại, `rename` trong cùng một phân vùng tệp chỉ tráo con trỏ mục thư mục (directory entry) từ inode cũ sang inode mới trong một thao tác nguyên tử của nhân hệ điều hành!

Sơ đồ dưới đây minh họa vòng đời cập nhật an toàn trên đĩa của `JsonFileStore::flush()`:

```text
MẪU GHI NGUYÊN TỬ (ATOMIC WRITE: `.tmp` -> `rename`) BẢO VỆ TỆP TRÍ NHỚ
──────────────────────────────────────────────────────────────────────────────────────────
  [Trạng thái trước khi save]
    Thư mục dữ liệu:  "memory.tsv" ─────────► [ Inode #1042: v1 hoàn chỉnh ]

  [Bước 1: JsonFileStore::flush() ghi vào tệp tạm]
    "memory.tsv" ───────────────────────────► [ Inode #1042: v1 VẪN NGUYÊN VẸN ]
    "memory.tmp" ─────────► [ Inode #1089: đang ghi v2... ]
    * Nếu tiến trình sập/mất điện tại đây: "memory.tsv" vẫn đọc được bản v1 sạch 100%!

  [Bước 2: std::fs::rename("memory.tmp", "memory.tsv")]
    Thao tác nguyên tử trên bảng mục thư mục của OS:
    "memory.tsv" ─────────► [ Inode #1089: v2 hoàn chỉnh ]
    (Inode #1042 cũ tự động giải phóng sau khi không còn handle nào mở nó)
```

Lưu ý kỹ nghệ cấp sản xuất: trong crate học tập `ch122`, mẫu `.tmp` → `rename` đã loại bỏ lỗi rách tệp khi tiến trình ứng dụng sập; khi triển khai ở hệ thống lưu trữ đòi hỏi chịu lỗi mất điện phần cứng (*power-loss durability* như cơ sở dữ liệu ở [Chương 31](./chuong_31.md) và [Chương 89](./chuong_89.md)), bạn cần bổ sung thêm `file.sync_all()` trên tệp `.tmp` trước khi `rename`, gọi `fsync` trên thư mục cha sau khi `rename`, và gắn `PID`/timestamp vào tên tệp tạm nếu có nhiều tiến trình cùng truy cập đồng thời.

---

### 3. M06 — Lập Kế Hoạch Bằng Typestate & Kiểm Tra DAG Với Thuật Toán Kahn (`PlanSession`)

Trong hầu hết khung tác tử viết bằng Python hoặc JavaScript, lớp `Plan` giữ trạng thái dưới dạng thuộc tính động (`self.status = "draft" | "executing" | "done"`). Hệ quả là mọi vi phạm quy trình — như quên gọi kiểm tra đồ thị trước khi chạy, thêm bước mới giữa lúc đang thực thi, hoặc đọc báo cáo tổng hợp khi công việc còn dang dở — đều biên dịch/chạy qua êm ru ở máy lập trình viên và chỉ phát nổ `RuntimeError` khi một nhánh hiếm hoi chạy trên sản xuất.

Module `planner` trong `ch122` nâng toàn bộ máy trạng thái lên hệ thống kiểu tĩnh của Rust bằng **Typestate Pattern** ([Chương 20](./chuong_20.md), [Chương 66](./chuong_66.md)):

```rust,ignore
pub struct Draft;
pub struct Executing;
pub struct Done;

pub struct PlanSession<State> {
    goal: String,
    steps: BTreeMap<String, PlanStep>,
    execution_order: Vec<String>,
    final_synthesis: Option<String>,
    _state: PhantomData<State>,
}
```

Tại sao thiết kế này lại có sức mạnh vượt trội mà **tốn đúng `0` byte bộ nhớ chạy**?
1. **Kiểu đánh dấu không kích thước (*Zero-Sized Types* — ZST) & `PhantomData<State>`**: Ba kiểu `Draft`, `Executing` và `Done` không chứa bất kỳ trường dữ liệu nào (`size_of::<Draft>() == 0`), và `PhantomData<State>` chỉ tồn tại để thông báo cho trình kiểm tra kiểu của `rustc` biết `PlanSession<State>` mang tham số pha `State`. Kích thước trên Stack của `PlanSession<Draft>`, `PlanSession<Executing>` và `PlanSession<Done>` hoàn toàn bằng nhau, không hề phát sinh thẻ enum hay nhánh kiểm tra `if status == ...` nào lúc chạy.
2. **Tiêu thụ giá trị khi chuyển pha (*Move Semantics* làm khóa một chiều)**: Cả `validate_and_start(self)` lẫn `synthesize(self, summary)` đều nhận `self` **theo giá trị (move)** chứ không nhận `&mut self`. Điều đó có nghĩa ngay tại dòng gọi `let exec = draft.validate_and_start()?;`, biến `draft` bị chuyển quyền sở hữu vào hàm và mất vĩnh viễn ở phạm vi gọi. Nếu bạn lỡ tay gọi `draft.add_step(...)` sau khi kế hoạch đã khởi chạy, trình biên dịch lập tức báo lỗi **`E0382: borrow of moved value`**. Tương tự, ở từng pha chỉ tồn tại đúng tập phương thức hợp lệ: `Draft` chỉ có `new`, `add_step`, `validate_and_start`; `Executing` chỉ có `topological_order`, `ready_steps`, `complete_step`, `fail_step`, `synthesize`; còn `Done` chỉ có `goal`, `synthesis`, `steps` (chỉ đọc).

Bên trong `validate_and_start(self)`, Rust cài đặt **thuật toán sắp xếp tô-pô Kahn (Kahn's Topological Sort)** để vừa chứng minh đồ thị là một DAG (Directed Acyclic Graph — đồ thị có hướng không chu trình), vừa tìm ra một thứ tự thực thi hợp lệ:

1. **Chặn kế hoạch rỗng**: Nếu `self.steps.is_empty()` trả `Err(PlanError::EmptyPlan)`.
2. **Dựng bảng bậc vào (`indegree`) và danh sách phụ thuộc ngược (`dependents`)**: Dùng `BTreeMap` để khóa luôn theo thứ tự từ điển tất định. Với mỗi cạnh phụ thuộc `step` phụ thuộc vào `dep`, nếu `dep` không có trong `self.steps`, trả ngay `Err(PlanError::UnknownDependency { step, dep })`. Ngược lại, tăng `indegree[step] += 1` và thêm `step` vào `dependents[dep]`.
3. **Khởi tạo hàng đợi gốc (`VecDeque`)**: Nạp mọi đỉnh có `indegree == 0` (các bước không phụ thuộc vào bước nào) vào hàng đợi.
4. **Mở rộng theo tầng (Wave Expansion)**: Lặp lấy từng đỉnh `curr` ra khỏi đầu hàng đợi, ghi vào `order`, và giảm `indegree` của các đỉnh phụ thuộc `nxt` đi `1`; khi nào `indegree[nxt]` chạm `0`, đẩy `nxt` vào cuối hàng đợi.
5. **Chứng minh không có chu trình**: Nếu tồn tại bất kỳ chu trình nào (kể cả tự tham chiếu `a -> a` hay chu trình gián tiếp `a -> b -> c -> a`), các đỉnh trên chu trình và mọi đỉnh đứng sau chu trình sẽ luôn giữ `indegree >= 1`, không bao giờ được đẩy vào hàng đợi. Do đó điều kiện `order.len() != self.steps.len()` là bằng chứng toán học chính xác 100% để trả về `Err(PlanError::CyclicGraph)`. Độ phức tạp thời gian là $O((V + E) \log V)$ do `BTreeMap` (với $V$ là số bước, $E$ là số cạnh phụ thuộc) — đổi một hệ số $\log V$ rất nhỏ lấy tính tất định tuyệt đối trên mọi nền tảng.

Trong pha `PlanSession<Executing>`, kỷ luật phụ thuộc tiếp tục được giữ nghiêm ngặt:
- `ready_steps(&self)` chỉ trả về các bước đang `StepStatus::Pending` mà **mọi** `dep` trong `depends_on` đều đã đạt `StepStatus::Completed(_)`.
- `complete_step(&mut self, id, output)` không tin vào việc người gọi đã tự lọc qua `ready_steps()` chưa — nó **tự kiểm tra lại** toàn bộ `depends_on` của `id`; nếu còn bất kỳ tiền đề nào chưa `Completed` (vẫn `Pending` hoặc đã `Failed`), hàm từ chối ngay bằng `Err(PlanError::DependencyNotReady { step, blocked_by })`.
- Khi một nhánh gặp sự cố qua `fail_step(id, reason)`, các bước phụ thuộc vào `id` có thể được đánh dấu lan truyền là `Failed("skipped due to ...")` trước khi gọi `synthesize(summary)`, bởi `synthesize` chỉ kiểm tra `remaining Pending == 0` (tức mọi bước đã có kết cục dứt khoát `Completed` hoặc `Failed`, không bỏ lửng `Pending`).

Hãy quan sát đường đi quyền sở hữu và hàng đợi Kahn trên một đồ thị kim cương (`root` → `{left, right}` → `join`):

```text
CHUYỂN PHA TYPESTATE [R W O] & DẤU VẾT THUẬT TOÁN KAHN TRÊN ĐỒ THỊ KIM CƯƠNG
──────────────────────────────────────────────────────────────────────────────────────────
  [Pha 1: PlanSession<Draft>]   (size_of = size_of(data) + 0 byte PhantomData!)
    steps: { root:[], left:[root], right:[root], join:[left, right] }
        │
        ▼ draft.validate_and_start()  ──► `draft` MOVE [ - - - ]! (Không thể add_step nữa!)
    [Thuật toán Kahn]:
      indegree ban đầu: root=0, left=1, right=1, join=2 | queue = [root]
      Pop "root"  -> order=["root"],               giảm left=0, right=0 -> queue=[left, right]
      Pop "left"  -> order=["root","left"],        giảm join=1            -> queue=[right]
      Pop "right" -> order=["root","left","right"],giảm join=0            -> queue=[join]
      Pop "join"  -> order=["root","left","right","join"] (len == 4 == steps.len() => DAG OK!)
        │
        ▼
  [Pha 2: PlanSession<Executing>]
    • Tức thời ban đầu: ready_steps() = [root] ; complete_step("join") -> Err(DependencyNotReady)
    • Sau complete("root"): ready_steps() = [left, right]  (Có thể chạy song song ở Ch123!)
    • Nếu fail_step("right"): "join" bị chặn bởi "right" -> fail_step("join", "skipped")
    • synthesize("...") ──► kiểm tra số bước Pending == 0 ──► MOVE [ - - - ]!
        │
        ▼
  [Pha 3: PlanSession<Done>]
    • Chỉ đọc bất biến: .goal(), .synthesis(), .steps()
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét đoạn mã Rust sau trên `PlanSession<Executing>` đã vượt qua `validate_and_start()` với đồ thị kim cương (`root -> {left, right} -> join`):

```rust,ignore
let ready = exec.ready_steps();
for step in &ready {
    exec.complete_step(&step.id, "done").unwrap();
}
```

1. Tại sao `rustc` từ chối biên dịch vòng lặp `for` trên với lỗi `E0502`, và bạn phải sửa như thế nào để thu thập các bước sẵn sàng rồi mới cập nhật `exec`?
2. Giả sử `root` và `left` đã `Completed`, nhưng `right` thất bại và được gọi `exec.fail_step("right", "policy alert")`. Nếu sau đó tác tử gọi ngay `exec.synthesize("Done")` mà quên xử lý bước `join`, kết quả trả về là gì? Cần làm gì trước khi `synthesize` thành công?
3. Vì sao thiết kế `validate_and_start(self)` nhận `self` theo giá trị lại mạnh hơn kiểu truyền thống `fn validate(&mut self) -> Result<(), PlanError>`?

- **Phân tích**:
  1. Hàm `exec.ready_steps()` có chữ ký `(&self) -> Vec<&PlanStep>`: nó mượn **bất biến (`&exec`)** và trả về danh sách tham chiếu trỏ thẳng vào các `PlanStep` nằm bên trong `BTreeMap` của `exec`. Trong khi lát cắt `ready` vẫn đang còn sống trong vòng `for`, lệnh `exec.complete_step(...)` lại đòi hỏi một **mượn khả biến độc quyền (`&mut exec`)**. Luật *Aliasing XOR Mutability* của Rust cấm đồng thời vừa có tham chiếu đọc vừa có tham chiếu ghi trên cùng một cấu trúc (`E0502`). Cách sửa chuẩn là tách các chuỗi `id` sở hữu ra khỏi tham chiếu mượn: `let batch: Vec<String> = exec.ready_steps().into_iter().map(|s| s.id.clone()).collect();` để kết thúc vòng đời mượn bất biến trước khi bước vào vòng lặp `for id in batch { exec.complete_step(&id, ...)?; }`.
  2. Lúc này `join` vẫn ở trạng thái `StepStatus::Pending` (vì nó bị chặn không thể gọi `complete_step("join", ...)` do tiền đề `right` chưa `Completed`). Do đó `exec.synthesize("Done")` sẽ đếm thấy `remaining == 1` và trả về `Err(PlanError::IncompleteExecution(1))`. Hệ thống phải chủ động đánh dấu lan truyền thất bại cho các bước bị chặn bằng `exec.fail_step("join", "skipped due to right failure")` — khi đó mọi bước đều là `Completed` hoặc `Failed` (`Pending == 0`), và `synthesize` chuyển sang `PlanSession<Done>` thành công (như test `planner_supports_diamond_dag_and_step_failure` kiểm chứng).
  3. Nếu chỉ dùng `fn validate(&mut self)`, dù hàm trả về `Err(CyclicGraph)`, người gọi vẫn nắm biến `plan` trong tay và có thể lờ kết quả `Err` đi để gọi tiếp phương thức thực thi, hoặc thay đổi đồ thị *sau khi* đã kiểm tra. Khi nhận `self` theo giá trị để trả về `Result<PlanSession<Executing>, PlanError>`, giá trị `PlanSession<Executing>` trở thành một **bằng chứng kiểu (type-level capability token)**: không tồn tại con đường nào trên thế gian để tạo ra `PlanSession<Executing>` nếu chưa đi qua thành công thuật toán Kahn bên trong `validate_and_start`.
</details>

---

### 4. M07 — Phân loại Lỗi Có Cấu trúc, Chính sách Thử lại & Vòng Phản biện (`ReflectionRunner`)

Trong phần mềm phân tán thông thường, mẫu *Retry* giả định rằng lỗi xảy ra ngẫu nhiên (nghẽn mạng thoáng qua) nên thử lại giống hệt yêu cầu cũ sẽ có xác suất thành công. Nhưng trong thế giới tác tử AI, giả định đó sai một nửa thời gian: phần lớn lỗi gọi công cụ bắt nguồn từ việc LLM đoán nhầm tên công cụ, thiếu trường JSON hoặc sai định dạng tham số — nếu bạn thử lại 3 lần với cùng chuỗi JSON hỏng y hệt (không kèm thông điệp chẩn đoán cho LLM sửa), tác tử sẽ thất bại cả 3 lần như nhau! Ngược lại, một số lỗi cấu hình hay quyền hạn (`401 Unauthorized`, `403 Forbidden`) không bao giờ tự khỏi dù thử lại bao nhiêu lần.

Module `recovery` trong [`code/ch122/src/main.rs`](./code/ch122/src/main.rs) chia mọi lỗi thất bại thành ba lớp rành mạch thông qua `classify_error(err: &str) -> ErrorClass`:

| Lớp lỗi (`ErrorClass`) | Từ khóa nhận diện (không phân biệt hoa thường) | Hành động của `ReflectionRunner` | Ý nghĩa vận hành |
|---|---|---|---|
| **`Fatal`** *(ưu tiên #1)* | `"401"`, `"unauthorized"`, `"forbidden"`, `"blocked"`, `"fatal"` | **Dừng ngay ở lần `1`**, không tạo hint, trả `Exhausted { attempts: 1, fatal: true, .. }` | Bảo vệ khóa API khỏi bị khóa cứng, không lãng phí tiền & độ trễ |
| **`MalformedToolCall`** *(ưu tiên #2)* | `"invalid"`, `"missing"`, `"parse"`, `"unknown tool"`, `"schema"` | Nếu `allow_reflection_on_malformed == true`, tạo `reflection_hint` giải thích lỗi cho lần thử sau | Biến lỗi cú pháp/schema thành vòng tự sửa lỗi (*Self-Correction*) |
| **`Transient`** *(mặc định còn lại)* | Mọi lỗi khác (`429`, `503`, `timeout`, đứt kết nối tạm thời) | Tạo gợi ý thử lại tạm thời và lặp tới ngưỡng `max_attempts` | Cho phép phục hồi qua nhiễu mạng hoặc giới hạn tần suất tạm thời |

Ba chi tiết cài đặt quyết định độ tin cậy của `ReflectionRunner::run`:

1. **Thứ tự ưu tiên phân loại có chủ đích**: Nhánh `Fatal` **bắt buộc phải đứng trước** nhánh `MalformedToolCall`. Hãy xét thông báo thực tế từ cổng API: `"HTTP 401 unauthorized: invalid API token"`. Nếu kiểm tra từ khóa `"invalid"` trước, bộ phân loại sẽ gán nhầm thành `MalformedToolCall` và thử lại một lỗi xác thực chết! Đặt `Fatal` ở tầng đầu tiên bảo đảm mọi lỗi xác thực/chặn quyền đều cắt mạch ngay lập tức.
2. **Bảo vệ biên `max_attempts.max(1)` và tính đúng của `unreachable!()`**: Trong `run`, dòng `let max_attempts = self.policy.max_attempts.max(1);` kẹp cấu hình sai `max_attempts: 0` lên tối thiểu `1`. Nhờ bất biến toán học `max_attempts >= 1`, vòng lặp `for attempt in 1..=max_attempts` chắc chắn chạy ít nhất một lượt; và tại lượt `attempt == max_attempts`, cả nhánh `Ok` lẫn nhánh `Err` (`if class == ErrorClass::Fatal || attempt == max_attempts`) đều trả kết quả trực tiếp ra khỏi hàm. Vì vậy dòng `unreachable!("loop always returns by max_attempts")` ở cuối hàm có chứng minh hình thức không bao giờ chạm tới lúc chạy.
3. **Nhật ký vết đầy đủ (`Vec<AttemptRecord>`)**: Cả hai biến thể của `RecoveryOutcome<T>` (`Succeeded` và `Exhausted`) đều mang theo `trace: Vec<AttemptRecord>`. Mỗi bản ghi ghi rõ `attempt`, `error_class`, `diagnostic`, và `reflection_hint`, cho phép lớp giám sát (như `Tracer` ở [Chương 123](./chuong_123.md)) tái hiện chính xác vì sao tác tử sửa được ở lần thử thứ 2 hoặc lý do cuối cùng khiến phiên thất bại.

Luồng thực thi của `ReflectionRunner::run` qua hai kịch bản đối lập:

```text
LUỒNG THỰC THI & TIÊM PHẢN BIỆN TRONG `ReflectionRunner::run`
──────────────────────────────────────────────────────────────────────────────────────────
  [Kịch bản A: Lỗi MalformedToolCall ở lần 1 -> Tự phục hồi ở lần 2]
    attempt = 1, pending_hint = None
      └─► op(1, None) ──► Err("missing required field 'expression'")
            ├─ classify_error -> ErrorClass::MalformedToolCall
            ├─ allow_reflection_on_malformed == true -> hint = Some("Phản biện lần 1: ...")
            ├─ trace.push(AttemptRecord { attempt: 1, ... })
            └─ pending_hint = hint  (Truyền qua vòng lặp kế tiếp!)
    attempt = 2, pending_hint = Some("Phản biện lần 1: ...")
      └─► op(2, Some("Phản biện lần 1: ...")) ──► Ok(value)
            └─► Trả về RecoveryOutcome::Succeeded { value, attempts: 2, trace (len=1) }

  [Kịch bản B: Lỗi Fatal ở lần 1 -> Cắt mạch tức thời]
    attempt = 1, pending_hint = None
      └─► op(1, None) ──► Err("HTTP 401 unauthorized API token")
            ├─ classify_error -> ErrorClass::Fatal
            ├─ trace.push(AttemptRecord { attempt: 1, error_class: Fatal, reflection_hint: None })
            └─ class == Fatal ──► Thoát NGAY! RecoveryOutcome::Exhausted { attempts: 1, fatal: true }
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xét `ReflectionRunner` được cấu hình với `RetryPolicy { max_attempts: 0, allow_reflection_on_malformed: false }`.

1. Nếu tác vụ truyền vào luôn trả về `Err("HTTP 401 unauthorized: invalid JSON token")`, tác vụ được gọi bao nhiêu lần, `error_class` là gì, và tại sao từ khóa `"invalid"` trong thông báo không kích hoạt `MalformedToolCall`?
2. Nếu tác vụ ở lần 1 trả về `Err("invalid argument shape")` và lần 2 trả về `Err("503 service unavailable")` với cùng cấu hình `RetryPolicy { max_attempts: 3, allow_reflection_on_malformed: false }`, giá trị của `hint` truyền vào `op(attempt, hint)` ở lần `1`, lần `2`, và lần `3` là gì?
3. Giả sử một lập trình viên xóa bỏ `.max(1)` và viết trực tiếp `for attempt in 1..=self.policy.max_attempts`. Khi `max_attempts == 0`, chuyện gì xảy ra ở cuối hàm `run`?

- **Phân tích**:
  1. Mặc dù người dùng cấu hình `max_attempts: 0`, dòng `self.policy.max_attempts.max(1)` nâng giới hạn thành `1`, nên tác vụ được gọi đúng **`1` lần**. Hàm `classify_error` kiểm tra các từ khóa `Fatal` (`"401"`, `"unauthorized"`, ...) **trước** nhóm `MalformedToolCall` (`"invalid"`, ...), nên phân loại ra **`ErrorClass::Fatal`** và trả về `Exhausted { attempts: 1, fatal: true, ... }`.
  2. Ở lần `1`, chưa có lỗi trước đó nên `hint` là `None`. Sau khi lần `1` lỗi `"invalid argument shape"` (`MalformedToolCall`), vì `allow_reflection_on_malformed == false`, nhánh khớp mẫu rơi vào `_ => None`, do đó ở lần **`2`**, `hint` vẫn là **`None`** (tuy nhiên Runner vẫn thử lại sang lần `2` vì đây chưa phải `Fatal`). Sau khi lần `2` lỗi `"503 service unavailable"` (`Transient`), nhánh `ErrorClass::Transient` sinh `Some("Thử lại lỗi tạm thời lần 2: 503 service unavailable")`, nên ở lần **`3`**, `hint` nhận được là **`Some(...)` chứa `"503"`**.
  3. Với `max_attempts == 0`, khoảng `1..=0` là khoảng rỗng nên vòng lặp `for` không chạy bất kỳ vòng nào, luồng điều khiển rơi thẳng xuống câu lệnh cuối hàm là **`unreachable!(...)` — gây `panic!` lập tức tại runtime**! Việc giữ bất biến `.max(1)` biến cấu hình biên lệch thành trạng thái hợp lệ và bảo vệ tính toàn phần của hàm.
</details>

---

### 5. Bảng Đối Chiếu Liên Ngôn Ngữ (`C/C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực *Effective Rust*

Bảng dưới đây đối chiếu trực tiếp lý do đánh đổi thiết kế giữa bốn ngôn ngữ phổ biến khi cài đặt bốn khớp nối của `ch122`:

| Khía cạnh thiết kế | `C / C++` | `Python` | `Go` | `Rust 2024 (`ch122`) |
|---|---|---|---|---|
| **Ghim & Nén ngữ cảnh (`M04`)** | Con trỏ tới chuỗi trong mảng động dễ thành *dangling pointer* khi `realloc` dịch chuyển vùng đệm sau `memmove`; cắt chuỗi theo byte làm hỏng UTF-8 | `messages[-N:]` dễ hất mất `messages[0..2]` nếu quên nối ghép thủ công; sao chép lát cắt danh sách tạo áp lực cho bộ thu gom rác (GC) | `slice` dùng chung mảng nền nên cắt và nối nhầm chỗ có thể ghi đè âm thầm phần tử khác; dễ quên kiểm tra `len` khi cắt rune UTF-8 | **Tách trường `pinned_system`/`pinned_goal` khỏi `stream`**, `drain(0..split_at)` chuyển quyền sở hữu sạch không sao chép buffer, `chars().take(28)` cắt an toàn UTF-8 |
| **Lưu trữ bền vững & Ghi nguyên tử (`M05`)** | Tự viết bộ thoát ký tự bằng `char*` rất dễ tràn bộ đệm (*heap overflow*); quên kiểm tra mã trả về của `rename` dẫn tới mất dữ liệu âm thầm | `json.dump` tiện dụng nhưng viết thẳng `open(..., "w")` làm rách file khi tiến trình sập; thứ tự tập hợp/từ khóa nếu dùng `set` không ổn định giữa tiến trình | `encoding/json` dùng reflection chậm hơn và thứ tự khóa map ngẫu nhiên; cần tự viết pattern ghi tệp tạm + `os.Rename` | **`BTreeMap` tất định + bộ escape thuần `std` chống tiêm cột `\t`/`\n`** + ghi nguyên tử `.tmp -> rename` trả `MemoryError` định kiểu qua `Result` |
| **Máy trạng thái Kế hoạch (`M06`)** | Chỉ có hằng số `enum` ép kiểm tra lúc chạy; `std::move` trong C++ vẫn để lại đối tượng nguồn ở trạng thái *"moved-from"* vẫn gọi hàm được (dễ dẫn tới *UB*) | Kiểm tra qua chuỗi `self.status = "draft"`; gọi sai thứ tự chỉ phát hiện khi gặp `RuntimeError` trên nhánh ít test | Không có affine/move ownership; dù tách struct `DraftPlan` và `ExecPlan` thì người gọi vẫn có thể tái sử dụng biến `DraftPlan` cũ sau khi chuyển pha | **Typestate `PlanSession<Draft \| Executing \| Done>` với `PhantomData` (0 byte)** + tiêu thụ `self` (move) triệt tiêu luôn biến pha cũ ngay lúc biên dịch |
| **Kiểm tra DAG & Thuật toán Kahn (`M06`)** | Phải tự quản lý bộ nhớ danh sách kề, dễ rò rỉ hoặc truy cập ngoài biên khi giải phóng đồ thị có chu trình | Mạng lưới phụ thuộc dựa trên `dict`/`set` không ổn định thứ tự khi `PYTHONHASHSEED` đổi; vòng lặp chu trình có thể treo `while` | `map[string][]string` duyệt với thứ tự ngẫu nhiên hóa mỗi lần chạy; dễ quên sắp xếp làm kết quả `topological_order` trồi sụt | **`BTreeMap` + `VecDeque` giữ thứ tự tô-pô tất định 100%**, chặn sớm `EmptyPlan`, `UnknownDependency`, `CyclicGraph` trước khi sinh `Executing` |
| **Phân loại lỗi & Phản biện (`M07`)** | Mã lỗi số nguyên `errno` rời rạc khó mang kèm ngữ cảnh phản biện; dễ sót đường dẫn giải phóng bộ nhớ khi thoát sớm lỗi `Fatal` | Chuỗi `try/except` và `tenacity` thường thử lại mù quáng cả lỗi `401` lẫn lỗi tham số nếu không viết predicate thủ công chặt chẽ | Trả `(val, error)` nhưng thiếu enum tổng đóng (*sum type*); phải dùng ép kiểu `errors.As` rời rạc dễ sót nhánh ở nơi gọi | **Enum `ErrorClass` & `RecoveryOutcome<T>` vét cạn**, ưu tiên kiểm `Fatal` trước `MalformedToolCall`, kẹp `max_attempts.max(1)` và lưu vết `AttemptRecord` |
| **Tương thích WASM & Không phụ thuộc (`all`)** | Kéo theo `libcurl`/`nlohmann_json` phức tạp hóa cross-compile sang WASI; khó bảo chứng không lỗ hổng bộ nhớ | Cần trình thông dịch CPython ~30 MB trở lên, không nhúng gọn nhẹ thành một nhị phân tĩnh WASI nhỏ gọn | Nhị phân tĩnh gọn nhưng bắt buộc mang theo runtime GC (~2 MB tối thiểu), `reflect` không kiểm chứng ở lúc biên dịch | **0 crate ngoài, `#![forbid(unsafe_code)]`**, tách ranh giới `#[cfg(not(target_arch = "wasm32"))]` chỉ quanh đĩa `JsonFileStore` |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (*Effective Rust*, `✅`)

1. **Giữ `System` và `Goal` chung một `Vec` rồi cố nhớ chừa `2` phần tử đầu khi nén**:
   - ❌ **Đối mẫu**: Đựng chung mọi thông điệp vào một `Vec<ContextEntry>` và cắt `stream.drain(2..split)` bằng con số ma thuật `2`. Chỉ cần một lượt quên `set_system` hoặc thay đổi thứ tự chèn là lệnh `drain(2..)` xóa nhầm mục tiêu hoặc `panic!` vì chỉ số vượt biên.
   - ✅ **Chuẩn mực**: Tách `pinned_system: Option<ContextEntry>` và `pinned_goal: Option<ContextEntry>` thành hai trường riêng ngoài `stream`, ghép lại duy nhất tại điểm đọc `render_window()`.
2. **Dùng lát cắt byte `&text[..28]` khi rút gọn bước cũ thành tóm tắt**:
   - ❌ **Đối mẫu**: Viết `if text.len() > 28 { &text[..28] }` để lấy phần đầu thông điệp tiếng Việt hoặc emoji. Chỉ một ký tự `'ệ'` nằm vắt qua byte 27–29 là tiến trình `panic!` ngay lúc chạy.
   - ✅ **Chuẩn mực**: Luôn duyệt theo điểm mã Unicode bằng `text.chars().take(28).collect::<String>()` và đếm `text.chars().count()`.
3. **Ghi thẳng xuống tệp trí nhớ đích hoặc không thoát ký tự điều khiển `\t` / `\n`**:
   - ❌ **Đối mẫu**: Dùng `std::fs::write(&path, raw)` đè thẳng lên tệp duy nhất và ghép chuỗi bằng `format!("{tick}\t{key}\t{val}\n")` không escape. Dữ liệu chứa `\n` sẽ phá vỡ cấu trúc dòng, còn sự cố sập tiến trình lúc đang ghi sẽ xóa sổ cả bản cũ lẫn bản mới.
   - ✅ **Chuẩn mực**: Thoát mọi ký tự `\`, `\n`, `\r`, `\t`, `"` theo thứ tự chuẩn (`\\` trước tiên), kiểm chứng nghiêm ngặt khi giải mã, ghi ra `.tmp` rồi gọi `std::fs::rename` nguyên tử.
4. **Dựng máy trạng thái bằng cờ runtime hoặc phương thức nhận `&mut self`, hoặc giữ tham chiếu mượn qua biên đột biến**:
   - ❌ **Đối mẫu**: Kiểm tra trạng thái bằng `if !self.validated { return Err(...); }` hoặc gọi `for s in exec.ready_steps() { exec.complete_step(&s.id, "ok"); }` giữ tham chiếu `&PlanStep` trong khi sửa `&mut exec`.
   - ✅ **Chuẩn mực**: Dùng **Typestate** `PlanSession<Draft | Executing | Done>` tiêu thụ `self` khi chuyển pha; khi cần chạy bước từ `ready_steps()`, thu thập `Vec<String>` tên `id` để kết thúc mượn bất biến trước khi gọi `complete_step`.
5. **Thử lại mù quáng mọi lỗi như nhau hoặc quên kẹp biên `max_attempts = 0`**:
   - ❌ **Đối mẫu**: Thử lại cùng đầu vào khi gặp `401 Unauthorized` hoặc `invalid JSON schema`, hoặc tin tưởng `for attempt in 1..=policy.max_attempts` mà không bảo vệ giá trị `0`.
   - ✅ **Chuẩn mực**: Phân loại `Fatal` **trước** `MalformedToolCall` và `Transient`, dừng ngay ở lần `1` khi `Fatal`, tiêm `reflection_hint` khi `MalformedToolCall`, và luôn kẹp `max_attempts.max(1)`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ thẳng hơn `1.390` dòng mã nguồn crate cùng một lúc khiến người học ngợp trước chi tiết triển khai, năm thí nghiệm độc lập dưới đây bóc tách từng cơ chế theo độ phức tạp tăng dần — mỗi đoạn đều biên dịch và chạy trực tiếp bằng `rustc --edition 2024` trên máy cá nhân hoặc Web Lab. Sau khi nắm vững cả năm mảnh ghép, phần giải phẫu tiếp theo sẽ đối chiếu bản đồ đầy đủ của [`code/ch122/src/main.rs`](./code/ch122/src/main.rs).

### Thí nghiệm 1: `ContextManager` Tối giản — Ghim Cứng `System` + `Goal` Qua Mọi Lần Nén

Thí nghiệm này kiểm chứng hai bất biến quan trọng nhất của **Module 04**: (1) bất kể bao nhiêu bước trung gian bị nén hoặc bị cắt, phần tử `[0]` và `[1]` của `render_window()` luôn là `System` và `Goal`, và (2) ngay cả khi ngân sách token quá hẹp, bước mới nhất vẫn được giữ lại (`stream.len() >= 1`).

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind { System, Goal, Thought, Summary }

#[derive(Debug, Clone)]
struct Entry { kind: Kind, text: String, tokens: usize }

fn est_tokens(s: &str) -> usize { s.chars().count().div_ceil(4).max(1) }

struct MiniContext {
    max_tokens: usize,
    keep_recent: usize,
    pinned_system: Option<Entry>,
    pinned_goal: Option<Entry>,
    stream: Vec<Entry>,
}

impl MiniContext {
    fn new(max_tokens: usize, keep_recent: usize) -> Self {
        Self {
            max_tokens: max_tokens.max(16),
            keep_recent: keep_recent.max(1),
            pinned_system: None,
            pinned_goal: None,
            stream: Vec::new(),
        }
    }

    fn total_tokens(&self) -> usize {
        self.pinned_system.as_ref().map_or(0, |e| e.tokens)
            + self.pinned_goal.as_ref().map_or(0, |e| e.tokens)
            + self.stream.iter().map(|e| e.tokens).sum::<usize>()
    }

    fn push_thought(&mut self, text: impl Into<String>) {
        let t = text.into();
        self.stream.push(Entry { kind: Kind::Thought, tokens: est_tokens(&t), text: t });
        self.compact();
    }

    fn compact(&mut self) {
        if self.total_tokens() <= self.max_tokens || self.stream.len() <= 1 {
            return;
        }
        let split_at = self.stream.len().saturating_sub(self.keep_recent.min(self.stream.len()));
        if split_at > 0 {
            let older: Vec<Entry> = self.stream.drain(0..split_at).collect();
            let digest: Vec<String> = older.iter().map(|e| e.text.chars().take(16).collect()).collect();
            let summary_text = format!("[Tóm tắt {} bước: {}]", older.len(), digest.join(" | "));
            let summary_tokens = est_tokens(&summary_text);
            let used = self.total_tokens();
            if used + summary_tokens <= self.max_tokens {
                self.stream.insert(0, Entry { kind: Kind::Summary, text: summary_text, tokens: summary_tokens });
                return;
            }
        }
        while self.total_tokens() > self.max_tokens && self.stream.len() > 1 {
            self.stream.remove(0);
        }
    }

    fn window(&self) -> Vec<&Entry> {
        self.pinned_system.iter().chain(self.pinned_goal.iter()).chain(self.stream.iter()).collect()
    }
}

fn main() {
    let mut ctx = MiniContext::new(40, 1);
    ctx.pinned_system = Some(Entry { kind: Kind::System, text: "SYS_CORE".into(), tokens: est_tokens("SYS_CORE") });
    ctx.pinned_goal = Some(Entry { kind: Kind::Goal, text: "GOAL_FIX".into(), tokens: est_tokens("GOAL_FIX") });

    for i in 1..=5 {
        ctx.push_thought(format!("Bước {i}: phân tích dữ liệu Tiếng Việt dài"));
    }
    let w = ctx.window();
    assert_eq!(w[0].kind, Kind::System);
    assert_eq!(w[1].kind, Kind::Goal);
    assert!(w.last().unwrap().text.contains("Bước 5"));
    println!("Thí nghiệm 1 OK: giữ ghim [0..2], tổng cửa sổ = {} mục ({} token).", w.len(), ctx.total_tokens());
}
```

### Thí nghiệm 2: Escape Ký Tự An Toàn, Tìm Kiếm Tất Định & Ghi Nguyên Tử `.tmp` → `rename`

Thí nghiệm này thực hành **Module 05**: mã hóa chuỗi chứa tab `\t`, xuống dòng `\n`, dấu gạch chéo ngược `\` thành một dòng hợp lệ; xác nhận bộ giải mã bắt lỗi chuỗi hỏng; xếp hạng tìm kiếm theo `updated_tick` giảm dần rồi `key` tăng dần; và thực hiện ghi nguyên tử `.tmp -> rename` trong thư mục tạm hệ điều hành.

```rust
use std::collections::BTreeMap;

fn escape_tsv(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn unescape_tsv(s: &str) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(x) => return Err(format!("invalid escape \\{x}")),
                None => return Err("trailing backslash".into()),
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

fn main() {
    let mut store: BTreeMap<String, (u64, String)> = BTreeMap::new();
    store.insert("rule\told".into(), (2, "line1\nline2\\end".into()));
    store.insert("rule_new".into(), (10, "line1\nprefer strict schema".into()));

    // 1. Tuần tự hóa & giải mã giữ nguyên ký tự điều khiển
    let mut buf = String::new();
    for (k, (tick, v)) in &store {
        buf.push_str(&format!("{tick}\t{}\t{}\n", escape_tsv(k), escape_tsv(v)));
    }
    let lines: Vec<&str> = buf.lines().collect();
    assert_eq!(lines.len(), 2);
    let cols: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(cols.len(), 3);
    assert_eq!(unescape_tsv(cols[1]).unwrap(), "rule\told");
    assert_eq!(unescape_tsv(cols[2]).unwrap(), "line1\nline2\\end");
    assert!(unescape_tsv("bad_trail\\").is_err());

    // 2. Ghi nguyên tử .tmp -> rename
    let dir = std::env::temp_dir().join(format!("ch122_lab2_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("memory.tsv");
    let tmp = target.with_extension("tmp");
    std::fs::write(&tmp, &buf).unwrap();
    std::fs::rename(&tmp, &target).unwrap();
    assert!(!tmp.exists());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), buf);

    // 3. Xếp hạng tất định: tick giảm dần, rồi key tăng dần
    let mut hits: Vec<(&String, &(u64, String))> = store.iter().filter(|(_, (_, v))| v.contains("line1")).collect();
    hits.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(b.0)));
    assert_eq!(hits[0].0, "rule_new");

    let _ = std::fs::remove_file(&target);
    let _ = std::fs::remove_dir(&dir);
    println!("Thí nghiệm 2 OK: escape an toàn + ghi nguyên tử + xếp hạng tick={}.", hits[0].1.0);
}
```

### Thí nghiệm 3: Máy Trạng Thái Typestate `Draft -> Executing -> Done` với Zero-Size `PhantomData`

Thí nghiệm này chứng minh chi phí bộ nhớ bằng `0` của `PhantomData<State>` và cách tiêu thụ `self` (move) khóa chặt các pha `Draft -> Executing -> Done` ngay trên hệ thống kiểu của trình biên dịch.

```rust
use std::marker::PhantomData;
use std::mem::size_of;

struct Draft;
struct Executing;
struct Done;

struct MiniPlan<State> {
    goal: String,
    completed: usize,
    total: usize,
    final_summary: Option<String>,
    _state: PhantomData<State>,
}

impl MiniPlan<Draft> {
    fn new(goal: impl Into<String>) -> Self {
        Self { goal: goal.into(), completed: 0, total: 0, final_summary: None, _state: PhantomData }
    }
    fn add_task(&mut self) { self.total += 1; }
    fn start(self) -> Result<MiniPlan<Executing>, &'static str> {
        if self.total == 0 { return Err("kế hoạch rỗng"); }
        Ok(MiniPlan {
            goal: self.goal, completed: 0, total: self.total, final_summary: None, _state: PhantomData,
        })
    }
}

impl MiniPlan<Executing> {
    fn finish_one(&mut self) { if self.completed < self.total { self.completed += 1; } }
    fn synthesize(self, summary: impl Into<String>) -> Result<MiniPlan<Done>, &'static str> {
        if self.completed != self.total { return Err("chưa xong hết bước"); }
        Ok(MiniPlan {
            goal: self.goal, completed: self.completed, total: self.total,
            final_summary: Some(summary.into()), _state: PhantomData,
        })
    }
}

impl MiniPlan<Done> {
    fn report(&self) -> (&str, &str) {
        (&self.goal, self.final_summary.as_deref().unwrap_or(""))
    }
}

fn main() {
    assert_eq!(size_of::<PhantomData<Draft>>(), 0);
    assert_eq!(size_of::<MiniPlan<Draft>>(), size_of::<MiniPlan<Done>>());

    let mut draft = MiniPlan::new("Triển khai dịch vụ");
    draft.add_task();
    draft.add_task();
    let mut exec = draft.start().unwrap();
    // draft.add_task(); // <- Nếu mở comment sẽ lỗi E0382 (draft đã bị move!)
    exec.finish_one();
    assert!(exec.completed < exec.total);
    exec.finish_one();
    let done = exec.synthesize("Cả 2 tác vụ đã hoàn tất").unwrap();
    assert_eq!(done.report(), ("Triển khai dịch vụ", "Cả 2 tác vụ đã hoàn tất"));
    println!("Thí nghiệm 3 OK: Typestate 0-byte PhantomData chuyển pha an toàn.");
}
```

### Thí nghiệm 4: Thuật toán Kahn Phát hiện Chu trình & Giải phóng Nhánh DAG Kim cương

Thí nghiệm này cài đặt lõi thuật toán tô-pô Kahn bằng `BTreeMap` và `VecDeque`, chứng minh nó phát hiện chính xác chu trình ẩn `a -> b -> c -> a` và lập lịch tất định đồ thị kim cương `prep -> {compile, audit} -> publish`.

```rust
use std::collections::{BTreeMap, VecDeque};

fn kahn_topo_sort(edges: &[(&str, &[&str])]) -> Result<Vec<String>, &'static str> {
    let mut steps: BTreeMap<&str, &[&str]> = BTreeMap::new();
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for &(id, deps) in edges {
        steps.insert(id, deps);
        indegree.insert(id.to_string(), 0);
        dependents.insert(id.to_string(), Vec::new());
    }
    for (&id, &deps) in &steps {
        for &dep in deps {
            if !indegree.contains_key(dep) { return Err("UnknownDependency"); }
            *indegree.get_mut(id).unwrap() += 1;
            dependents.get_mut(dep).unwrap().push(id.to_string());
        }
    }
    let mut q: VecDeque<String> = indegree.iter().filter(|&(_, &d)| d == 0).map(|(k, _)| k.clone()).collect();
    let mut order = Vec::with_capacity(edges.len());
    while let Some(u) = q.pop_front() {
        order.push(u.clone());
        for v in &dependents[&u] {
            let deg = indegree.get_mut(v).unwrap();
            *deg -= 1;
            if *deg == 0 { q.push_back(v.clone()); }
        }
    }
    if order.len() != edges.len() { return Err("CyclicGraph"); }
    Ok(order)
}

fn main() {
    let cyclic = [("a", ["c"].as_slice()), ("b", ["a"].as_slice()), ("c", ["b"].as_slice())];
    assert_eq!(kahn_topo_sort(&cyclic), Err("CyclicGraph"));

    let diamond = [
        ("prep", [].as_slice()),
        ("compile", ["prep"].as_slice()),
        ("audit", ["prep"].as_slice()),
        ("publish", ["compile", "audit"].as_slice()),
    ];
    let order = kahn_topo_sort(&diamond).unwrap();
    // BTreeMap bảo đảm `audit` đứng trước `compile` theo bảng chữ cái!
    assert_eq!(order, vec!["prep", "audit", "compile", "publish"]);
    println!("Thí nghiệm 4 OK: Kahn chặn chu trình và xếp thứ tự DAG {:?}.", order);
}
```

### Thí nghiệm 5: `ReflectionRunner` Tự Phục Hồi & Cắt Mạch `Fatal` Kết Hợp Vào Vòng Đời Tác Tử

Thí nghiệm tổng hợp này cài đặt vòng `ReflectionRunner` có kẹp `max_attempts.max(1)`, phân biệt ba lớp lỗi, và minh họa tác tử dùng gợi ý phản biện ở lượt 2 để vượt qua lỗi `MalformedToolCall` nhưng dừng ngay ở lượt 1 khi gặp `Fatal`.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ErrKind { Transient, Malformed, Fatal }

fn classify(msg: &str) -> ErrKind {
    let s = msg.to_ascii_lowercase();
    if s.contains("401") || s.contains("unauthorized") || s.contains("forbidden") {
        ErrKind::Fatal
    } else if s.contains("invalid") || s.contains("missing") || s.contains("schema") {
        ErrKind::Malformed
    } else {
        ErrKind::Transient
    }
}

fn run_with_reflection<T, F>(max_attempts: usize, mut op: F) -> Result<(T, usize), (usize, bool, String)>
where
    F: FnMut(usize, Option<&str>) -> Result<T, String>,
{
    let cap = max_attempts.max(1);
    let mut hint: Option<String> = None;
    for attempt in 1..=cap {
        match op(attempt, hint.as_deref()) {
            Ok(v) => return Ok((v, attempt)),
            Err(e) => {
                let kind = classify(&e);
                if kind == ErrKind::Fatal || attempt == cap {
                    return Err((attempt, kind == ErrKind::Fatal, e));
                }
                hint = Some(match kind {
                    ErrKind::Malformed => format!("Sửa schema lần {attempt}: {e}"),
                    ErrKind::Transient => format!("Thử lại lỗi mạng lần {attempt}: {e}"),
                    ErrKind::Fatal => unreachable!(),
                });
            }
        }
    }
    unreachable!()
}

fn main() {
    let res = run_with_reflection(3, |attempt, hint| {
        if attempt == 1 {
            Err("missing field 'expression'".into())
        } else {
            assert!(hint.unwrap().contains("missing field"));
            Ok("42")
        }
    });
    assert_eq!(res, Ok(("42", 2)));

    let mut calls = 0usize;
    let fatal: Result<((), usize), _> = run_with_reflection(5, |_, _| {
        calls += 1;
        Err("401 unauthorized: invalid key".into())
    });
    assert_eq!(calls, 1);
    assert!(matches!(fatal, Err((1, true, _))));
    println!("Thí nghiệm 5 OK: tự phục hồi qua hint ở lần 2, dừng sớm Fatal ở lần 1.");
}
```

---

### Giải phẫu Kiến trúc Crate `ch122` & Cách chạy Kiểm chứng

Toàn bộ triển khai sản xuất thu nhỏ hoàn chỉnh nằm trong [`code/ch122/src/main.rs`](./code/ch122/src/main.rs) (`1.397` dòng, `#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, `0` `#[allow(dead_code)]`, `21` bài kiểm thử đơn vị chạy ngoại tuyến trong `0.12s`):

| Mô-đun trong `ch122` | Thành phần công khai chính | Bất biến & Bài kiểm thử đơn vị bảo chứng |
|---|---|---|
| `context` (`M04`) | `MessageKind`, `ContextEntry`, `CompactionStats`, `estimate_tokens`, `ContextManager` | Luôn ghim `pinned_system` & `pinned_goal` ở đầu `render_window()`; nén phần cũ hoặc giữ ít nhất `1` bước cuối; `estimate_tokens` xử lý an toàn chuỗi rỗng & Unicode đa byte (`5` tests) |
| `memory` (`M05`) | `MemoryCategory`, `MemoryEntry`, `MemoryError`, `MemoryStore`, `InMemoryStore`, `JsonFileStore`, `serialize_entries`, `deserialize_entries` | Khóa không rỗng; escape/unescape an toàn `\`, `\n`, `\r`, `\t`, `"`; xếp hạng tìm kiếm theo `updated_tick` giảm dần rồi `key` tăng dần; ghi nguyên tử `.tmp -> rename` sau cờ `#[cfg(not(target_arch = "wasm32"))]` (`6` tests) |
| `planner` (`M06`) | `StepStatus`, `PlanStep`, `PlanError`, `Draft`, `Executing`, `Done`, `PlanSession<State>` | Typestate khóa gọi sai pha lúc biên dịch; thuật toán Kahn chặn `EmptyPlan`, `UnknownDependency`, `CyclicGraph`; `complete_step` từ chối tiền đề chưa xong (`DependencyNotReady`); hỗ trợ DAG kim cương và lỗi lan truyền trước `synthesize` (`5` tests) |
| `recovery` (`M07`) | `ErrorClass`, `classify_error`, `RetryPolicy`, `AttemptRecord`, `RecoveryOutcome`, `ReflectionRunner` | Ưu tiên `Fatal` trước `MalformedToolCall` và `Transient`; dừng ở `attempts == 1` với `Fatal`; truyền `reflection_hint` khi `allow_reflection_on_malformed = true`; kẹp `max_attempts.max(1)` (`5` tests) |

Để chạy minh họa ngoại tuyến đầy đủ và xác minh cả `21` bài kiểm thử đơn vị:

```bash
cd code
cargo run -p ch122
cargo test -p ch122
```

Để kiểm chứng khả năng biên dịch độc lập chuẩn `Rust 2024` không cảnh báo:

```bash
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch122 code/ch122/src/main.rs && /tmp/wf_ch122 && rm -f /tmp/wf_ch122
```

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (Compiler Error Guide)

Khi tự tay triển khai Typestate (`PlanSession<State>`), trả lát cắt tham chiếu từ cửa sổ ngữ cảnh (`render_window`) và duyệt các bước sẵn sàng (`ready_steps`) theo chuẩn Rust 2024, năm mã lỗi `rustc` dưới đây xuất hiện thường xuyên nhất:

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0599** | ``no method named `complete_step` found for struct `PlanSession<Draft>` `` | Gọi phương thức của pha sau (`complete_step`, `synthesis`) trên biến vẫn đang mang kiểu của pha trước (`PlanSession<Draft>` hoặc `Executing`). | Thực hiện chuyển pha trước bằng `let mut exec = draft.validate_and_start()?;` hoặc `exec.synthesize(...)?;` để lấy đúng kiểu pha tiếp theo. |
| **E0382** | ``borrow of moved value: `draft` `` | Gọi `draft.validate_and_start()` (nhận `self` theo giá trị — move) rồi cố đọc lại `draft.goal()` hoặc `draft.add_step(...)` ở dòng sau. | Đọc mọi thông tin cần thiết từ `draft` *trước* khi chuyển pha, hoặc đọc qua phiên bản mới `exec` / `done` sau chuyển pha. |
| **E0502** | ``cannot borrow `*exec` as mutable because it is also borrowed as immutable`` | Giữ kết quả `let ready = exec.ready_steps();` (mượn `&exec`) rồi gọi `exec.complete_step(&step.id)` (mượn `&mut exec`) trong cùng vòng lặp. | Thu thập danh sách sở hữu `Vec<String>` chứa các `id` sẵn sàng bằng `for` rồi kết thúc mượn bất biến trước khi sửa `exec`. |
| **E0507** | ``cannot move out of `entry.text` which is behind a shared reference`` | Lặp qua `Vec<&ContextEntry>` từ `render_window()` rồi cố gán `let owned: String = entry.text;` chuyển quyền sở hữu chuỗi ra khỏi tham chiếu `&`. | Dùng trực tiếp `&str` (`&entry.text` / `entry.text.as_str()`) nếu chỉ đọc, hoặc gọi `.clone()` có chủ đích khi cần bản sở hữu. |
| **E0515** | ``cannot return reference to local data `local.text` `` | Khởi tạo `ContextManager` hoặc `ContextEntry` cục bộ bên trong hàm rồi cố trả ra `&str` / `Vec<&ContextEntry>` sống lâu hơn khung ngăn xếp hàm đó. | Trả về kiểu sở hữu (`String`, `ContextEntry`, `Vec<ContextEntry>`) hoặc nhận `&ContextManager` từ tham số của hàm gọi vào. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa lỗi có chủ đích dưới đây (đặt trong khối ```` ```rust,ignore ```` để trình kiểm tra sách nhận diện là mã tái hiện lỗi) tái tạo đồng thời cả năm mã lỗi `E0599`, `E0382`, `E0502`, `E0507` và `E0515`:

```rust,ignore
use std::collections::BTreeMap;
use std::marker::PhantomData;

pub struct Draft;
pub struct Executing;

pub struct PlanStep {
    pub id: String,
}

pub struct PlanSession<State> {
    goal: String,
    steps: BTreeMap<String, PlanStep>,
    _state: PhantomData<State>,
}

impl PlanSession<Draft> {
    pub fn new(goal: &str) -> Self {
        Self { goal: goal.to_string(), steps: BTreeMap::new(), _state: PhantomData }
    }
    pub fn validate_and_start(self) -> PlanSession<Executing> {
        PlanSession { goal: self.goal, steps: self.steps, _state: PhantomData }
    }
    pub fn goal(&self) -> &str { &self.goal }
}

impl PlanSession<Executing> {
    pub fn ready_steps(&self) -> Vec<&PlanStep> {
        self.steps.values().collect()
    }
    pub fn complete_step(&mut self, _id: &str) {}
}

// 1. E0382: Dùng lại `draft` sau khi `validate_and_start(self)` đã move
pub fn use_draft_after_move() -> usize {
    let draft = PlanSession::<Draft>::new("Audit");
    let _exec = draft.validate_and_start();
    draft.goal().len()
}

// 2. E0599: Gọi phương thức của pha Executing trên PlanSession<Draft>
pub fn call_wrong_phase() {
    let mut draft = PlanSession::<Draft>::new("Audit");
    draft.complete_step("s1");
}

// 3. E0502: Vừa giữ `&PlanStep` từ `ready_steps()`, vừa gọi `&mut self` `complete_step()`
pub fn mutate_while_ready_borrowed(exec: &mut PlanSession<Executing>) {
    let ready = exec.ready_steps();
    for step in &ready {
        exec.complete_step(&step.id);
    }
    let _ = ready.len();
}

// 4. E0507: Di chuyển `String` ra khỏi tham chiếu `&ContextEntry`
pub struct ContextEntry {
    pub text: String,
}

pub fn steal_entry_text(entry: &ContextEntry) -> String {
    entry.text
}

// 5. E0515: Trả về tham chiếu mượn vào dữ liệu cục bộ bị Drop cuối hàm
pub fn return_dangling_window_entry(text: String) -> &'static str {
    let local = ContextEntry { text };
    &local.text
}
```

Khi chạy `rustc --edition 2024 --crate-type lib` trên đoạn mã đó, trình biên dịch xuất ra nguyên văn năm thông điệp chẩn đoán sau (chú ý cách dòng `note:` của `E0599` thậm chí chỉ thẳng phương thức đó nằm ở `PlanSession<Executing>`!):

```text
error[E0599]: no method named `complete_step` found for struct `PlanSession<Draft>` in the current scope
  --> /tmp/ch122_diag.rs:44:11
   |
11 | pub struct PlanSession<State> {
   | ----------------------------- method `complete_step` not found for this struct
...
44 |     draft.complete_step("s1");
   |           ^^^^^^^^^^^^^ method not found in `PlanSession<Draft>`
   |
   = note: the method was found for `PlanSession<Executing>`

error[E0382]: borrow of moved value: `draft`
  --> /tmp/ch122_diag.rs:38:5
   |
36 |     let draft = PlanSession::<Draft>::new("Audit");
   |         ----- move occurs because `draft` has type `PlanSession<Draft>`, which does not implement the `Copy` trait
37 |     let _exec = draft.validate_and_start();
   |                       -------------------- `draft` moved due to this method call
38 |     draft.goal().len()
   |     ^^^^^ value borrowed here after move
   |
note: `PlanSession::<Draft>::validate_and_start` takes ownership of the receiver `self`, which moves `draft`
  --> /tmp/ch122_diag.rs:21:31
   |
21 |     pub fn validate_and_start(self) -> PlanSession<Executing> {
   |                               ^^^^

error[E0502]: cannot borrow `*exec` as mutable because it is also borrowed as immutable
  --> /tmp/ch122_diag.rs:51:9
   |
49 |     let ready = exec.ready_steps();
   |                 ---- immutable borrow occurs here
50 |     for step in &ready {
51 |         exec.complete_step(&step.id);
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
52 |     }
53 |     let _ = ready.len();
   |             ----- immutable borrow later used here

error[E0507]: cannot move out of `entry.text` which is behind a shared reference
  --> /tmp/ch122_diag.rs:62:5
   |
62 |     entry.text
   |     ^^^^^^^^^^ move occurs because `entry.text` has type `String`, which does not implement the `Copy` trait
   |
help: consider cloning the value if the performance cost is acceptable
   |
62 |     entry.text.clone()
   |               ++++++++

error[E0515]: cannot return reference to local data `local.text`
  --> /tmp/ch122_diag.rs:68:5
   |
68 |     &local.text
   |     ^^^^^^^^^^^ returns a reference to data owned by the current function

error: aborting due to 5 previous errors
```

Phiên bản đã sửa sạch cả năm lỗi trên theo chuẩn Rust 2024 biên dịch trơn tru không một cảnh báo:

```rust
use std::collections::BTreeMap;
use std::marker::PhantomData;

pub struct Draft;
pub struct Executing;

pub struct PlanStep {
    pub id: String,
}

pub struct PlanSession<State> {
    goal: String,
    steps: BTreeMap<String, PlanStep>,
    _state: PhantomData<State>,
}

impl PlanSession<Draft> {
    pub fn new(goal: &str) -> Self {
        Self { goal: goal.to_string(), steps: BTreeMap::new(), _state: PhantomData }
    }
    pub fn validate_and_start(self) -> PlanSession<Executing> {
        PlanSession { goal: self.goal, steps: self.steps, _state: PhantomData }
    }
    pub fn goal(&self) -> &str { &self.goal }
}

impl PlanSession<Executing> {
    pub fn ready_steps(&self) -> Vec<&PlanStep> {
        self.steps.values().collect()
    }
    pub fn complete_step(&mut self, _id: &str) {}
}

pub fn read_goal_before_move() -> usize {
    let draft = PlanSession::<Draft>::new("Audit");
    let goal_len = draft.goal().len();
    let _exec = draft.validate_and_start();
    goal_len
}

pub fn call_on_executing_phase() {
    let draft = PlanSession::<Draft>::new("Audit");
    let mut exec = draft.validate_and_start();
    exec.complete_step("s1");
}

pub fn collect_ids_before_mutating(exec: &mut PlanSession<Executing>) {
    let ids: Vec<String> = exec.ready_steps().into_iter().map(|s| s.id.clone()).collect();
    for id in &ids {
        exec.complete_step(id);
    }
}

pub struct ContextEntry {
    pub text: String,
}

pub fn borrow_or_clone_entry_text(entry: &ContextEntry) -> String {
    entry.text.clone()
}

pub fn return_owned_text(text: String) -> String {
    let local = ContextEntry { text };
    local.text
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Ghim bất biến bằng cấu trúc dữ liệu (`ContextManager`)**: Đừng đặt `System` và `Goal` vào chung vùng trượt `stream`. Tách chúng ra hai trường độc lập và ghép lại qua `render_window()`, dùng `chars().count().div_ceil(4).max(1)` cho token và `chars().take(...)` để cắt an toàn ở ranh giới UTF-8.
2. **Trí nhớ bền vững tất định & ghi nguyên tử (`MemoryStore`)**: Dùng `BTreeMap` làm lõi chỉ mục để `list()` và `search()` (ưu tiên `updated_tick` giảm dần, rồi `key` tăng dần) không phụ thuộc hạt giống băm ngẫu nhiên; thoát ký tự điều khiển chống tiêm cột và ghi vào `.tmp` trước khi `std::fs::rename` nguyên tử.
3. **Biến lỗi vòng đời kế hoạch thành lỗi biên dịch (`PlanSession<Draft | Executing | Done>`)**: Dùng zero-sized marker + `PhantomData<State>` với phương thức chuyển pha nhận `self` theo giá trị (move) và thuật toán Kahn kiểm chứng DAG trước khi bước vào pha thực thi.
4. **Phân tách mượn bất biến khi điều phối DAG**: Khi `ready_steps(&self)` trả về `Vec<&PlanStep>`, luôn thu thập danh sách `id: Vec<String>` sở hữu trước khi gọi `complete_step(&mut self, ...)` hoặc `fail_step(&mut self, ...)`.
5. **Phục hồi có phân loại (`ReflectionRunner`)**: Kiểm tra nhóm `Fatal` (`401`, `unauthorized`, `forbidden`, `blocked`) *trước* `MalformedToolCall` và `Transient`; dừng ngay ở lần thử đầu khi `Fatal`, tiêm gợi ý phản biện cho `MalformedToolCall`, và luôn kẹp `max_attempts.max(1)`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Ghim Bất Biến Ngữ Cảnh & Xếp Hạng Trí Nhớ)**:
   Viết hàm `pub fn exercise_context_and_memory()` sử dụng trực tiếp API của `ch122`:
   - Tạo `ContextManager::new(40, 1)`, đặt `set_system("SYS_CORE")` và `set_goal("GOAL_DEPLOY")`. Đẩy liên tiếp `6` bước `MessageKind::Thought` dài đúng `32` ký tự (`8` token) mỗi bước mô tả tiến độ kiểm tra metadata crate. Xác nhận cửa sổ trả về từ `render_window()` luôn giữ phần tử `[0]` là `"SYS_CORE"`, `[1]` là `"GOAL_DEPLOY"`, `ctx.total_tokens() <= 40`, và tổng số phần tử trong cửa sổ không vượt quá `4`.
   - Trên `InMemoryStore`, lưu `2` mục cùng nhắc tới `"json"`: `"old_rule"` (`updated_tick: 1`, `MemoryCategory::Fact`) và `"new_rule"` (`updated_tick: 10`, `MemoryCategory::Lesson`), sau đó xóa `"old_rule"`. Xác nhận `search("json")` ban đầu trả `2` mục với `"new_rule"` đứng trước và sau khi xóa chỉ còn `1` mục.

2. **Bài tập 2 (Trung bình — Typestate Planner Chặn Chu Trình & Thứ Tự Phụ Thuộc DAG Kim Cương)**:
   Viết hàm `pub fn exercise_typestate_dag_planner()` thực hiện hai kịch bản:
   - Dựng `PlanSession::new("Cycle Check")` chứa `3` bước tạo chu trình `a -> b -> c -> a`. Xác nhận `validate_and_start()` trả `Err(PlanError::CyclicGraph)`.
   - Dựng `PlanSession::new("Release Flow")` với đồ thị kim cương `4` bước: `"prep"` (không phụ thuộc), `"compile"` & `"audit"` (cùng phụ thuộc `"prep"`), và `"publish"` (phụ thuộc cả `"compile"` và `"audit"`). Kiểm chứng không thể gọi `complete_step("publish", ...)` trước khi `"compile"` và `"audit"` xong (`PlanError::DependencyNotReady`), sau đó hoàn thành lần lượt từng đợt bằng `ready_steps()` và gọi `synthesize("Release ready")` để nhận `PlanSession<Done>` với `done.synthesis() == "Release ready"` và `done.steps().len() == 4`.

3. **Bài tập 3 (Nâng cao — Vòng Phản Biện Tự Sửa Lỗi & Cắt Sớm Lỗi `Fatal`)**:
   Viết hàm `pub fn exercise_reflection_recovery()` kiểm chứng hai chế độ của `ReflectionRunner`:
   - Khởi tạo `ReflectionRunner::new(RetryPolicy { max_attempts: 4, allow_reflection_on_malformed: true })` và chạy tác vụ mà lần `1` trả `Err("missing required field 'expression'")`, lần `2` kiểm tra `hint` chứa `"missing required field"` rồi trả `Ok(42)`. Xác minh kết quả là `RecoveryOutcome::Succeeded { value: 42, attempts: 2, trace }` với `trace.len() == 1` và `trace[0].error_class == ErrorClass::MalformedToolCall`.
   - Chạy cùng runner đó với tác vụ trả `Err("401 unauthorized token")` và đếm số lần gọi thực tế. Xác minh tác vụ dừng ngay tại `attempts == 1` với `fatal: true`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `ctx.render_window()` để kiểm tra thứ tự phần tử ở chỉ số `0` và `1` sau `6` lần `push_step`. Trên `InMemoryStore`, gọi `store.save(...)`, `store.search("json")`, và `store.delete("old_rule")` để kiểm tra thứ tự xếp hạng theo `updated_tick`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_context_and_memory() {
    let mut ctx = ContextManager::new(40, 1);
    ctx.set_system("SYS_CORE");
    ctx.set_goal("GOAL_DEPLOY");
    for i in 0..6 {
        ctx.push_step(
            MessageKind::Thought,
            format!("step {i}: verify crate metadata.."),
        );
    }
    let window = ctx.render_window();
    assert_eq!(window[0].text, "SYS_CORE");
    assert_eq!(window[1].text, "GOAL_DEPLOY");
    assert!(ctx.total_tokens() <= 40);
    assert!(window.len() <= 4);

    let mut store = InMemoryStore::new();
    store
        .save(MemoryEntry {
            key: "old_rule".to_string(),
            value: "parse json loosely".to_string(),
            category: MemoryCategory::Fact,
            updated_tick: 1,
        })
        .expect("save old");
    store
        .save(MemoryEntry {
            key: "new_rule".to_string(),
            value: "parse json strictly with BTreeMap".to_string(),
            category: MemoryCategory::Lesson,
            updated_tick: 10,
        })
        .expect("save new");

    let hits = store.search("json");
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].key, "new_rule");

    store.delete("old_rule").expect("delete old");
    assert_eq!(store.search("json").len(), 1);
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

`ready_steps()` trả về danh sách tham chiếu bất biến `Vec<&PlanStep>` mượn vào `exec`; hãy thu thập `Vec<String>` tên các `id` sẵn sàng trước khi bước vào vòng lặp gọi `complete_step` trên `&mut exec` để tránh lỗi `E0502`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_typestate_dag_planner() {
    let mut bad = PlanSession::new("Cycle Check");
    bad.add_step("a", "A", vec!["c".to_string()]).expect("add a");
    bad.add_step("b", "B", vec!["a".to_string()]).expect("add b");
    bad.add_step("c", "C", vec!["b".to_string()]).expect("add c");
    assert_eq!(bad.validate_and_start().unwrap_err(), PlanError::CyclicGraph);

    let mut good = PlanSession::new("Release Flow");
    good.add_step("prep", "Prepare env", vec![]).expect("prep");
    good.add_step("compile", "Compile code", vec!["prep".to_string()])
        .expect("compile");
    good.add_step("audit", "Security audit", vec!["prep".to_string()])
        .expect("audit");
    good.add_step(
        "publish",
        "Publish artifact",
        vec!["compile".to_string(), "audit".to_string()],
    )
    .expect("publish");

    let mut exec = good.validate_and_start().expect("valid DAG");
    assert!(matches!(
        exec.complete_step("publish", "early"),
        Err(PlanError::DependencyNotReady { .. })
    ));

    loop {
        let batch: Vec<String> = exec
            .ready_steps()
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        if batch.is_empty() {
            break;
        }
        for id in batch {
            exec.complete_step(&id, format!("done:{id}")).expect("step");
        }
    }

    let done = exec.synthesize("Release ready").expect("synthesize");
    assert_eq!(done.synthesis(), "Release ready");
    assert_eq!(done.steps().len(), 4);
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

`RecoveryOutcome<T>` là enum gồm hai nhánh `Succeeded { value, attempts, trace }` và `Exhausted { attempts, last_error, fatal, trace }`. Ở tác vụ thứ hai, dùng biến `let mut fatal_calls = 0usize;` được closure `FnMut` tăng lên mỗi lần gọi để kiểm chứng `ReflectionRunner` dừng ngay tại lần `1`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_reflection_recovery() {
    let runner = ReflectionRunner::new(RetryPolicy {
        max_attempts: 4,
        allow_reflection_on_malformed: true,
    });

    let ok_res = runner.run(|attempt, hint| {
        if attempt == 1 {
            Err("missing required field 'expression'".to_string())
        } else {
            assert!(
                hint.unwrap_or("").contains("missing required field"),
                "expected reflection hint on attempt 2"
            );
            Ok(42)
        }
    });
    match ok_res {
        RecoveryOutcome::Succeeded {
            value,
            attempts,
            trace,
        } => {
            assert_eq!(value, 42);
            assert_eq!(attempts, 2);
            assert_eq!(trace.len(), 1);
            assert_eq!(trace[0].error_class, ErrorClass::MalformedToolCall);
        }
        RecoveryOutcome::Exhausted { .. } => panic!("expected recovery success"),
    }

    let mut fatal_calls = 0usize;
    let fatal_res: RecoveryOutcome<()> = runner.run(|_, _| {
        fatal_calls += 1;
        Err("401 unauthorized token".to_string())
    });
    assert_eq!(fatal_calls, 1);
    assert!(matches!(
        fatal_res,
        RecoveryOutcome::Exhausted {
            attempts: 1,
            fatal: true,
            ..
        }
    ));
}
```
</details>

---

Chương trước: [Chương 121 — Từ Một Lời Gọi LLM Đến Vòng Lặp Tác Tử & Sổ Đăng Ký Công Cụ Định Kiểu](chuong_121.md) | Chương tiếp: [Chương 123 — Thực Thi Song Song Giới Hạn, Hàng Rào An Toàn HITL, Truy Vết Observability & Đa Tác Tử](chuong_123.md). Tham khảo thêm [OUTLINE Chủ đề 31](docs/CHU_DE_31_OUTLINE.md), [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Jimmy Lee — *Agent Harness Course (`jiminelee/agent-harness-course`, MIT)* (<https://jiminelee.github.io/agent-harness-course/>): Modules 00–14.
2. *JSON-RPC 2.0 Specification* (<https://www.jsonrpc.org/specification>) & *Model Context Protocol (MCP) Specification* (<https://modelcontextprotocol.io/>).
3. IETF *RFC 8259: The JavaScript Object Notation (JSON) Data Interchange Format* (2017) & Martin Fowler — *Circuit Breaker Pattern*.
