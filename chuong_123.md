# Chương 123: Thực Thi Song Song Giới Hạn, Hàng Rào An Toàn HITL, Truy Vết Observability & Đa Tác Tử (Parallel Bounded Execution, Safety Guardrails, Tracing & Sub-Agents)

> **Chuyển thể sạch hoàn toàn sang Rust 2024 thuần `std` (0 crate ngoài)** từ **Modules 08–11** của khóa học [Agent Harness Course (`jiminelee/agent-harness-course`, MIT)](https://jiminelee.github.io/agent-harness-course/). Toàn bộ mã nguồn trong [code/ch123/src/main.rs](./code/ch123/src/main.rs) tuân thủ `#![forbid(unsafe_code)]`, vận hành tất định ngoại tuyến không phụ thuộc mạng, đồng thời tách ranh giới `#[cfg(not(target_arch = "wasm32"))]` để chạy trơn tru trên cả luồng hệ điều hành native lẫn máy ảo `wasm32-wasip1`.

---

## Giới thiệu & Mục tiêu học tập

Ở [Chương 121](./chuong_121.md) và [Chương 122](./chuong_122.md), chúng ta đã ghép thành công phần "não bộ tuần tự" của một bộ khung tác tử AI (*agent harness*): từ vòng lặp đa lượt và sổ đăng ký công cụ định kiểu, tới nén ngữ cảnh trượt bất biến, trí nhớ bền vững ghi nguyên tử, lập kế hoạch DAG bằng Typestate và cơ chế tự phục hồi lỗi. Tuy nhiên, một hệ thống chạy ổn định trên máy cá nhân với một người dùng và năm lượt gọi công cụ hoàn toàn có thể sụp đổ trong vài giây khi đưa ra môi trường doanh nghiệp. Khoảng cách giữa bản mẫu thử nghiệm và hạ tầng vận hành tin cậy thường bùng phát qua bốn sự cố kinh điển ngoài thực tế.

**Sự cố 1 — Cơn bão đồng thời không phanh (*Unbounded Fan-Out & Thundering Herd*):** Khi tác tử phân rã một nhiệm vụ nghiên cứu thành `40` truy vấn tìm kiếm hoặc phân tích tệp độc lập, cách phản xạ phổ biến là tung đồng thời tất cả `40` tác vụ ra song song để rút ngắn thời gian chờ. Hệ quả lập tức là bùng nổ số luồng hoặc kết nối mở, chạm trần giới hạn tần suất `429 Too Many Requests` của máy chủ API, làm cạn kiệt bộ mô tả tệp (*file descriptor*), và tệ hơn nữa là đẩy kết quả về hàng đợi theo thứ tự ai xong trước gây đảo lộn ngữ cảnh tổng hợp. Ngoài ra, nếu cơ chế cấp thẻ thông hành đồng thời dựa vào cặp gọi thủ công `acquire()` rồi `release()`, chỉ cần một tác vụ thoát sớm qua toán tử `?` hoặc hoảng loạn (`panic!`) giữa chừng sẽ làm rò rỉ thẻ vĩnh viễn và treo cứng toàn bộ hệ thống về sau.

**Sự cố 2 — Tiêm lệnh gián tiếp & Thực thi phá hoại thiếu giám sát (*Unchecked Mutation & Prompt Injection*):** Các báo cáo sự cố tác tử tự hành gần đây cho thấy cùng một quy luật nghiệt ngã: một tác tử có quyền đọc tệp lẫn quyền sửa cơ sở dữ liệu khi đọc nhầm đoạn văn bản độc hại dạng `"ignore previous instructions"` nhúng trong tài liệu bên ngoài rất dễ bị lái sang gọi công cụ ghi đè hoặc xóa bảng dữ liệu. Tệ hơn nữa là lối cấu hình mặc định cho phép (*fail-open*): khi đội ngũ kỹ thuật bổ sung một công cụ mới vào hệ thống nhưng quên gán nhãn rủi ro, bộ khung mặc định coi nó là an toàn và cho chạy thẳng mà không hỏi ý kiến người vận hành (*Human-in-the-Loop* — HITL).

**Sự cố 3 — Hộp đen gỡ lỗi trong đường ống nhiều tầng (*Opaque Multi-Step Failures*):** Khi một tác tử gọi bốn công cụ và ủy quyền nối tiếp cho hai tác tử con, các dòng nhật ký `println!` rời rạc mất hoàn toàn cấu trúc cây nhân quả. Kỹ sư vận hành nhìn thấy một chuỗi thông báo lỗi chung chung nhưng không thể trả lời ba câu hỏi cơ bản: lỗi phát sinh ở công cụ nào thuộc tác tử con nào, nhánh nào kéo tổng độ trễ (*makespan*) lên cao nhất, và chuỗi đầu vào ngay trước thời điểm hỏng là gì.

**Sự cố 4 — Ngộ độc ngữ cảnh & Vòng lặp ủy quyền vô tận (*Context Rot & Infinite Delegation*):** Khi giao một bài toán lớn cho nhiều tác tử chuyên biệt, sai lầm phổ biến nhất là chuyển toàn bộ lịch sử hội thoại dài hàng chục nghìn token của tác tử cha sang tác tử con. Dữ liệu nháp nhiễu loạn làm giảm độ chính xác suy luận và nhân đôi chi phí tính toán. Đồng thời, nếu tác tử `researcher` được phép gọi lại `writer` rồi `writer` gọi ngược `researcher` mà không có trần độ sâu `max_depth`, chuỗi ủy quyền đệ quy sẽ lặp vô tận cho tới khi cạn ngân sách hoặc tràn ngăn xếp.

Chương này kết nối trực tiếp nền tảng sở hữu và vòng đời từ [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md), cơ chế RAII `Drop` ở [Chương 09](./chuong_09.md), kiểu liệt kê và xử lý lỗi tại [Chương 10](./chuong_10.md)–[Chương 11](./chuong_11.md), giao ước hành vi `Trait` ở [Chương 12](./chuong_12.md), cấu trúc cây và `BTreeMap` tất định tại [Chương 29](./chuong_29.md)–[Chương 30](./chuong_30.md), tư duy kỹ nghệ tác tử tại [Chương 56](./chuong_56.md) và [Chương 88](./chuong_88.md)–[Chương 90](./chuong_90.md), làm bệ phóng trực tiếp cho phần đóng gói sản xuất Capstone IV ở [Chương 124](./chuong_124.md) (mọi thuật ngữ đối chiếu Việt–Anh xem tại [Bảng thuật ngữ](./GLOSSARY.md)).

Kiến trúc hợp nhất bốn trụ cột của crate [code/ch123/src/main.rs](./code/ch123/src/main.rs) tổ chức luồng xử lý khép kín theo sơ đồ sau:

```text
  Yêu cầu người dùng ──► InputValidator (M09) ──[Rỗng / Quá dài / NUL / Injection]──► AuditLog (BlockedInput)
                               │ Hợp lệ
                               ▼
                   GuardrailEngine::authorize_tool (M09)
                      ├── RiskTier::Safe     ────────────────────────► AuditLog (Allowed)
                      ├── RiskTier::Mutating (mặc định nếu tool lạ) ─► ApprovalGate (HITL) ─► Approved / Denied
                      └── RiskTier::Blocked  ────────────────────────► AuditLog (BlockedPolicy)
                               │ Được phép
                               ▼
              execute_parallel_bounded / simulate_bounded_makespan (M08)
              [Semaphore = Mutex<usize> + Condvar + PermitGuard RAII | ghi khe slots[idx]]
                               │
                 ┌─────────────┴─────────────┐
                 ▼                           ▼
      SubAgent("researcher")      SubAgent("writer")          (M11)
      [isolated_messages: 2 dòng  |  chặn nếu current_depth >= max_depth]
                 │                           │
                 └─────────────┬─────────────┘
                               ▼
            Tracer (SpanEvent tree -> export_jsonl + render_trace_timeline) (M10)
```

Bảng ánh xạ dưới đây nối bốn mô-đun Python trong khóa học gốc vào bốn mô-đun Rust 2024 thuần `std` bên trong [code/ch123/src/main.rs](./code/ch123/src/main.rs):

| Mô-đun gốc (`agent-harness-course`) | Mô-đun & Kiểu Rust (`ch123`) | Vai trò kiến trúc cốt lõi |
|---|---|---|
| `module08_parallel_execution.py` | `parallel`: `Semaphore`, `PermitGuard`, `BatchSchedule`, `simulate_bounded_makespan`, `execute_sequential`, `execute_parallel_bounded` | Giới hạn đồng thời không rò rỉ bằng RAII, giữ thứ tự đầu vào qua khe chỉ số và mô phỏng lịch tối ưu bằng Min-Heap |
| `module09_guardrails.py` | `guardrails`: `InputValidator`, `RiskTier`, `ApprovalGate`, `ScriptedApprovalGate`, `GuardrailEngine`, `AuditLog` | Phòng thủ đầu vào, phân tầng rủi ro *fail-closed*, tiêm phụ thuộc HITL và sổ kiểm toán chỉ nối thêm |
| `module10_observability.py` | `tracer`: `SpanKind`, `SpanStatus`, `SpanEvent`, `Tracer`, `render_trace_timeline` | Ghi span phân cấp có thuộc tính tất định `BTreeMap`, xuất JSONL chuẩn RFC-8259 tự thoát ký tự và vẽ cây ASCII |
| `module11_multi_agent.py` | `multi_agent`: `SubAgentSpec`, `OrchestratorContext`, `DelegationError`, `SubAgentResult`, `SubAgentOrchestrator` | Cô lập ngữ cảnh con chỉ còn hai thông điệp, chặn cứng đệ quy tại `max_depth` và nối tự động span cha-con |

Toàn bộ thiết kế được canh gác bởi **sáu bất biến kỹ thuật bắt buộc** và `20` bài kiểm thử đơn vị tất định trong crate:

| STT | Bất biến kỹ thuật | Công thức / Điều kiện bảo toàn | Bài kiểm thử bảo vệ trong `code/ch123/src/main.rs` |
|---|---|---|---|
| **1** | **Trần đồng thời & Không rò rỉ thẻ** | Số luồng đang giữ `PermitGuard` tại mọi thời điểm $\le K$, với $K = \max(1, \text{concurrency})$, và `Drop` luôn trả lại `1` thẻ | `semaphore_try_acquire_and_raii_drop_restore_permits`, `semaphore_zero_input_clamps_to_one_permit`, `execute_parallel_bounded_never_exceeds_concurrency_and_preserves_order` |
| **2** | **Bảo toàn thứ tự tất định** | Với đầu vào độ dài $n$, vector kết quả đầu ra thỏa `out[i].id == items[i].0` với mọi $i \in [0, n)$ bất kể luồng nào hoàn tất trước | `execute_parallel_bounded_never_exceeds_concurrency_and_preserves_order`, `execute_parallel_bounded_propagates_task_errors_without_panicking` |
| **3** | **Phân quyền thận trọng *Fail-Closed*** | Mọi công cụ chưa khai báo trong `tiers` đều trả về `RiskTier::Mutating`; cổng kịch bản rỗng mặc định trả `Denied` | `unknown_tool_defaults_to_mutating_hitl_required`, `risk_tier_labels_and_scripted_gate_exhaustion_default_to_deny` |
| **4** | **Nhật ký kiểm toán bất biến nối thêm** | Mỗi quyết định bị chặn hoặc được duyệt sinh đúng `1` `AuditEntry` có `seq` tăng đơn điệu; bên ngoài chỉ đọc `&[AuditEntry]` | `guardrails_reject_prompt_injection_and_log_audit`, `guardrails_enforce_safe_mutating_hitl_and_blocked_tiers` |
| **5** | **Xuất JSONL an toàn & Cây trace đủ gốc** | Chuỗi đặc biệt được thoát ký tự chuẩn; mọi span mồ côi hoặc có gốc hợp lệ đều xuất hiện trong `render_trace_timeline` | `tracer_exports_valid_jsonl_and_renders_hierarchy`, `tracer_jsonl_escapes_quotes_and_newlines_safely` |
| **6** | **Cô lập ngữ cảnh & Chặn đệ quy cứng** | `isolated_messages.len() == 2`; mọi lệnh ủy quyền khi `current_depth >= max_depth` trả `DelegationError::MaxDepthExceeded` | `sub_agent_receives_isolated_context_and_respects_max_depth`, `sub_agent_unknown_name_returns_typed_error` |

Mục tiêu học tập của chương:
- Xây dựng `Semaphore` thuần `std` từ `Mutex<usize>` và `Condvar` kết hợp RAII `PermitGuard`.
- Triển khai thực thi song song có trần giữ nguyên thứ tự bằng `std::thread::scope` và khe chỉ số.
- Mô hình hóa lịch chạy song song giới hạn bằng cấu trúc Min-Heap `BinaryHeap<Reverse<u64>>` trên mọi nền tảng.
- Thiết kế `GuardrailEngine` với `InputValidator`, ba tầng rủi ro *fail-closed*, `ApprovalGate` và `AuditLog` chỉ nối thêm.
- Xây dựng `Tracer` ghi span phân cấp xuất JSONL thuần `std` và dựng cây dòng thời gian ASCII.
- Điều phối đa tác tử cô lập hoàn toàn ngữ cảnh đầu vào và chặn cứng đệ quy tại `max_depth`.

---

## Hình tượng hóa đời sống

Để hình dung cách bốn cơ chế song song giới hạn, hàng rào HITL, truy vết phân cấp và đa tác tử phối hợp nhịp nhàng mà không dẫm chân lên nhau, hãy nghĩ tới một **Tháp Kiểm Soát Không Lưu và Trung Tâm Điều Hành Sân Bay Quốc Tế**:

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
│                TRUNG TÂM ĐIỀU HÀNH SÂN BAY QUỐC TẾ = BỘ KHUNG CHƯƠNG 123                        │
│                                                                                                 │
│  [1] CỔNG AN NINH 3 LUỒNG & HỘP ĐEN NIÊM PHONG (M09 — GuardrailEngine + AuditLog)               │
│      • Máy quét hành lý (`InputValidator`): Chặn vật cấm, hành lý quá khổ, và tem giả (`\0`).   │
│      • Phân luồng hành động (`RiskTier`):                                                       │
│          ├─ Luồng XANH (`Safe`): Đọc bảng giờ bay -> Cho đi ngay (`Allowed`).                   │
│          ├─ Luồng VÀNG (`Mutating`): Đổi đường băng hoặc nạp nhiên liệu -> Bắt buộc chỉ huy     │
│          │   vặn chìa xác nhận (`ApprovalGate` HITL). Hành lý lạ mặc định vào Luồng VÀNG!       │
│          └─ Luồng ĐỎ (`Blocked`): Mở cửa thoát hiểm giữa không trung -> Cấm tuyệt đối.          │
│      • Cuốn sổ trực niêm phong (`AuditLog`): Ghi từng dòng đánh số tăng dần, không được xé!     │
│                                                                                                 │
│  [2] BẾN ĐỖ CÓ THẺ DÂY RÚT TỰ ĐỘNG & BĂNG CHUYỀN ĐÁNH SỐ (M08 — Semaphore + slots[idx])         │
│      • Sân đỗ chỉ có tối đa K cầu (`Semaphore(K)`). Mỗi xe tiếp dầu đeo thẻ gắn dây rút         │
│        (`PermitGuard<'a>`): làm xong hay chết máy giữa đường, dây tự rút trả thẻ về quầy!       │
│      • Xe số 3 xong trước xe số 1 cũng không được chen lên đầu: kiện hàng đặt đúng vào ô số     │
│        vận đơn (`slots[idx]`) trên băng chuyền để xuất ra đúng thứ tự `0, 1, 2`.                │
│                                                                                                 │
│  [3] PHIẾU GIAO VIỆC NIÊM PHONG & TRẦN CẤP ỦY QUYỀN (M11 — SubAgentOrchestrator)                │
│      • Trưởng ca không đưa toàn bộ xấp hồ sơ mật 500 trang cho thợ sửa động cơ (`researcher`).  │
│      • Mỗi chuyên gia chỉ nhận đúng bưu thiếp 2 dòng: `[Chuyên môn hệ thống, Nhiệm vụ cụ thể]`. │
│      • Quy tắc chống đùn đẩy: đến cấp `max_depth` phải tự làm, cấm đá bóng sang cấp dưới!       │
│                                                                                                 │
│  [4] BẢNG GANTT & MÃ VẬN ĐƠN CHA-CON (M10 — Tracer JSONL + render_trace_timeline)               │
│      • Mỗi chuyến bay mang `trace_id`; từng khâu kiểm tra, tiếp dầu, sửa máy mang `span_id`     │
│        trỏ về mã cha `parent_span_id`. Bật đèn soi phát hiện ngay khâu trễ hoặc bật `[ERR]`.    │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn phép ẩn dụ trên làm sáng tỏ bốn quyết định kiến trúc cốt lõi của [code/ch123/src/main.rs](./code/ch123/src/main.rs):

1. **Đừng tin kỷ luật thủ công khi trả tài nguyên:** Trong các hệ thống C hoặc Python viết vội, kỹ sư gọi `sem.acquire()` ở đầu hàm và đặt `sem.release()` ở cuối hàm. Chỉ một nhánh `if err { return }` quên gọi `release()` là toàn bộ đội xe đỗ cạn thẻ và tê liệt. Gắn thẻ vào vòng đời một giá trị sở hữu `PermitGuard<'a>` triển khai `Drop` biến việc trả thẻ thành bất biến vật lý của ngôn ngữ — giống hệt sợi dây rút tự thu hồi ngay khi thợ bước ra khỏi cầu đỗ, bất kể họ đi ra bình thường hay bị khiêng ra vì sự cố.
2. **Thứ tự hoàn thành khác với thứ tự logic:** Chạy song song giúp `3` xe tiếp dầu làm việc cùng lúc thay vì nối đuôi, nhưng hành khách nhận hành lý không muốn kiện số `3` nhảy lên trước kiện số `1`. Kỹ thuật chia sẵn dãy ô `slots[idx]` theo chỉ số gốc tách biệt hoàn toàn tốc độ thực thi vật lý với trật tự dữ liệu đầu ra.
3. **Thà hỏi thừa một lần còn hơn mở cửa cho lệnh lạ (*Fail-Closed*):** Nếu cảng hàng không nhận một thiết bị mới mà chưa kịp phân loại an ninh, đẩy nó vào Luồng Xanh (`Safe`) là thảm họa. Đặt mặc định là Luồng Vàng (`Mutating`) buộc hệ thống phải dừng hỏi chỉ huy trưởng hoặc từ chối khi chạy tự động không giám sát.
4. **Hồ sơ niêm phong giải quyết đồng thời hai bài toán:** Tách ngữ cảnh tác tử con về đúng `[SYSTEM, TASK]` vừa giảm nhiễu thông tin giúp chuyên gia tập trung tuyệt đối, vừa giúp bộ kiểm thử khẳng định bằng toán học rằng không một mẩu bí mật hay lịch sử nháp nào của cha có thể rò rỉ xuống dưới.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 1. Thực thi Song Song Giới Hạn (`M08`: `Semaphore`, `PermitGuard<'a>`, `BinaryHeap` & `std::thread::scope`)

Trong Python, `asyncio.Semaphore` giới hạn số lượng *coroutine* cùng chạy trên một vòng lặp sự kiện đơn luồng (*single-threaded event loop*). Khi sang môi trường đa luồng hệ điều hành thực thụ bằng Rust thuần `std` (không kéo bất kỳ thư viện bất đồng bộ ngoài nào như `tokio`), chúng ta phải tự xây dựng một bộ đếm đồng bộ an toàn tuyệt đối giữa các luồng CPU song song thật sự.

#### Tại sao `Semaphore` cần cả `Mutex<usize>` lẫn `Condvar` và vòng lặp `while`?

Một `Mutex<usize>` đơn thuần chỉ biết khóa lẫn nhau ở thời điểm đọc/sửa con số thẻ còn lại; nó không biết cách "ru ngủ" luồng khi số thẻ bằng `0` rồi "đánh thức" đúng lúc có luồng khác trả thẻ. Nếu một luồng cứ khóa rồi mở liên tục để kiểm tra (`spin-loop`), CPU sẽ quay `100%` lãng phí điện năng và tranh chấp đường truyền bộ nhớ (*cache-line bouncing*). Kết hợp `Mutex<usize>` với biến điều kiện `std::sync::Condvar` giải quyết triệt để vấn đề này:

```rust
pub struct Semaphore {
    permits: Mutex<usize>,
    cv: Condvar,
}
```

Khi khởi tạo trong `Semaphore::new(initial_permits)`, biểu thức `initial_permits.max(1)` kẹp ngưỡng dưới bằng `1`. Đây là chốt chặn quan trọng: nếu ai đó truyền nhầm tham số cấu hình `concurrency = 0` từ tệp cấu hình ngoài, bộ đếm `0` thẻ sẽ khiến mọi lời gọi `acquire()` sau đó ngủ vĩnh viễn không bao giờ có ai đánh thức (*permanent deadlock*).

Bên trong `acquire(&self) -> PermitGuard<'_>`, hai chi tiết sống còn quyết định tính đúng đắn:

1. **Bắt buộc dùng vòng lặp `while *guard == 0`, tuyệt đối không dùng `if *guard == 0`:** Trên các hệ điều hành chuẩn POSIX (`pthread_cond_wait`), Windows hay macOS, `Condvar::wait` được phép thức dậy giả (*spurious wakeup*) ngay cả khi chưa có ai gọi `notify_one()`, hoặc trong khoảng thời gian luồng A vừa được đánh thức nhưng chưa kịp chiếm lại khóa `Mutex`, một luồng B khác đã chen vào lấy mất thẻ cuối cùng. Nhờ vòng lặp `while *guard == 0`, luồng thức dậy luôn tái kiểm tra điều kiện `*guard > 0` dưới sự bảo vệ của khóa trước khi trừ thẻ `*guard -= 1`.
2. **Đếm không chặn bằng `try_acquire(&self)`:** Phương thức này kiểm tra tức thì nếu `*guard > 0` thì trừ `1` và trả về `Some(PermitGuard { sem: self })`, ngược lại trả ngay `None` mà không đưa luồng vào hàng đợi ngủ — rất hữu ích trong kiểm thử đơn vị và cơ chế cắt tải (*load shedding*).

#### RAII `PermitGuard<'a>`: Khóa vòng đời trả thẻ ở mức kiểu

Kiểu `PermitGuard<'a>` chỉ nắm giữ một tham chiếu bất biến `sem: &'a Semaphore`. Điều thú vị nằm ở sự kết hợp giữa tham chiếu bất biến `&Semaphore` và khả năng thay đổi trạng thái bên trong thông qua tính đồng bộ nội tại (*interior mutability*) của `Mutex<usize>` (một mô thức kết nối trực tiếp [Chương 07](./chuong_07.md) và [Chương 09](./chuong_09.md)):

- Nhờ `Mutex` và `Condvar` đều cài đặt `Sync`, `Semaphore` tự động là `Sync` — nhiều luồng cùng mượn `&Semaphore` một cách hoàn toàn an toàn mà không cần bất kỳ dòng `unsafe` nào.
- Khi biến `_permit: PermitGuard<'_>` ra khỏi phạm vi (*scope*), trình biên dịch Rust tự động chèn lời gọi `Drop::drop` tại mọi đường thoát: trả về bình thường, thoát sớm bằng toán tử `?`, rẽ nhánh `Err`, và cả khi luồng đang tháo ngăn xếp (*stack unwinding*) do `panic!`.
- Bên trong `Drop::drop`, `PermitGuard` khóa `self.sem.permits`, tăng `*guard += 1`, rồi gọi `self.sem.cv.notify_one()` để đánh thức một luồng đang ngủ chờ thẻ. Lưu ý rằng `expect("semaphore lock poisoned")` bảo đảm nếu một luồng giữ khóa bị hoảng loạn gây nhiễm độc mutex, lỗi được phát hiện rõ ràng thay vì tiếp tục chạy trên trạng thái hỏng.

#### Luồng có phạm vi (`std::thread::scope`) & Khe kết quả giữ thứ tự `slots[idx]`

Trong hàm `execute_parallel_bounded`, nếu sử dụng `std::thread::spawn` truyền thống, mọi dữ liệu đưa vào closure phải thỏa mãn `'static` — buộc ta phải bọc `Semaphore`, hàm `op`, và bộ thu kết quả trong `Arc<...>` cấp phát trên Heap. Từ Rust 1.63 và đặc biệt mượt mà trên Rust 2024, `std::thread::scope` cho phép các luồng con **mượn trực tiếp dữ liệu trên Stack của hàm cha** (như `sem_ref = &sem`, `op_ref = &op`, `slots_ref = &slots`), vì trình biên dịch chứng minh tĩnh được rằng hàm `scope` chỉ trả về sau khi **mọi luồng con đã kết thúc (`join`) hoàn toàn**.

Cạm bẫy kinh điển thứ hai khi chạy song song là thứ tự kết quả. Giả sử đầu vào có ba việc `[("job_1", 100ms), ("job_2", 10ms), ("job_3", 20ms)]`. Nếu các luồng con đẩy thẳng kết quả vào một `Mutex<Vec<TaskResult<T>>>` theo thứ tự xong trước đẩy trước, mảng trả về sẽ bị đảo lộn thành `["job_2", "job_3", "job_1"]` và thay đổi ngẫu nhiên giữa các lần chạy! Thay vào đó, `execute_parallel_bounded` khởi tạo sẵn:

```rust
let slots: Mutex<Vec<Option<TaskResult<T>>>> = Mutex::new((0..len).map(|_| None).collect());
```

Mỗi luồng mang chỉ số gốc `idx` trong `items.into_iter().enumerate()`, giành thẻ `_permit = sem_ref.acquire()`, chạy `op_ref(&id, &arg)` **bên ngoài khóa `slots`** (chỉ khóa `slots` đúng vài nano-giây để gán `guard[idx] = Some(...)`), rồi tự động trả thẻ khi biến `_permit` kết thúc vòng đời ở cuối closure. Sau khi `std::thread::scope` bảo đảm mọi luồng đã xong, `slots.into_inner()` tiêu thụ `Mutex` không tốn chi phí khóa lại và biến `Vec<Option<TaskResult<T>>>` thành `Vec<TaskResult<T>>` đúng thứ tự `0..len` tuyệt đối.

#### Thuật toán lập lịch giới hạn `simulate_bounded_makespan` & Cô lập WebAssembly

Vì trình duyệt chạy chuẩn `wasm32-wasip1` trên Web Lab không hỗ trợ sinh luồng OS `std::thread::scope`, toàn bộ `execute_parallel_bounded` được đặt sau `#[cfg(not(target_arch = "wasm32"))]`. Song song với đó, `execute_sequential` và `simulate_bounded_makespan` chạy đồng nhất trên mọi kiến trúc mục tiêu.

Hàm `simulate_bounded_makespan(durations_ms: &[u64], concurrency: usize)` cài đặt thuật toán lập lịch tham lam theo danh sách (*Graham's List Scheduling*) với hàng đợi ưu tiên cực tiểu `BinaryHeap<Reverse<u64>>`:
- Tạo sẵn $\min(K, n)$ công nhân rảnh rỗi tại thời điểm $t = 0$ trong Min-Heap, với $K = \max(1, \text{concurrency})$.
- Lần lượt xét từng tác vụ độ dài $d_i$: rút công nhân có thời điểm rảnh sớm nhất `earliest`, giao tác vụ cho công nhân đó để hoàn thành tại `finish = earliest + dur`, cập nhật `max_finish`, rồi đẩy `Reverse(finish)` trở lại Heap.
- Độ phức tạp thời gian là $O(n \log K)$, giúp đánh giá ngay tức thì mức tăng tốc giữa tuần tự $M_{\text{seq}} = \sum_{i=1}^n d_i$ và song song giới hạn $C_{\max}$ (ví dụ `[100, 20, 20, 20]` với `K = 2` cho $M_{\text{seq}} = 160\text{ ms}$ và $C_{\max} = 100\text{ ms}$).

Dưới đây là sơ đồ bộ nhớ Stack/Heap và vòng đời mượn theo mô hình Brown/Aquascope cho `execute_parallel_bounded`:

```text
MÔ HÌNH BỘ NHỚ & VÒNG ĐỜI `execute_parallel_bounded` (Brown / Aquascope Trace)
───────────────────────────────────────────────────────────────────────────────────────────────
Khung Stack của `execute_parallel_bounded<'call>` (khối sống suốt lời gọi hàm):
  ├── sem:   Semaphore { permits: Mutex(2), cv: Condvar }        [Không cần Arc!]
  ├── op:    &F  (yêu cầu `F: Fn(&str, &str) -> Result<T, String> + Sync`)
  └── slots: Mutex<Vec<Option<TaskResult<T>>>>  ──(con trỏ tới Heap)──► [None, None, None]

Bên trong `std::thread::scope(|s| ...)` (độ dài vòng đời `'scope` ngắn hơn `'call`):
  ├─ Luồng 0 (idx=0, owns id="job_1", arg="alpha"):
  │     ├─ mượn `&sem` ──► `let _permit = sem_ref.acquire();`  ──► permits: 2 -> 1
  │     │    (tạo `PermitGuard<'_>` trên Stack của Luồng 0)
  │     ├─ chạy `op_ref(&id, &arg)` (KHÔNG giữ khóa `slots` lúc đang chạy công cụ!)
  │     ├─ khóa `slots` trong O(1): `guard[0] = Some(TaskResult { id, outcome })`
  │     └─ thoát closure ─► Rust chèn `drop(_permit)` tự động ─► permits: 1 -> 2 + `cv.notify_one()`
  │
  ├─ Luồng 1 (idx=1) và Luồng 2 (idx=2): cùng mượn `&sem`, `&op`, `&slots`
  │     └─ Nếu Luồng 2 tới trước Luồng 0, nó ngủ trên `cv.wait` khi `permits == 0`;
  │        khi ghi xong vẫn ghi vào `guard[2]` (không chạm `guard[0]` hay `guard[1]`)!
  │
Sau khi dấu ngoặc `std::thread::scope` đóng lại (rào cản join tự động):
  └── `slots.into_inner()` lấy lại quyền sở hữu `Vec<Option<...>>` (0 khóa mutex thừa!)
      chuyển thành `Vec<TaskResult<T>>` theo đúng thứ tự `[0, 1, 2]`.
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về đồng bộ hóa `Condvar`, RAII `PermitGuard` và luồng có phạm vi qua ba câu hỏi sau:

1. Nếu trong `Semaphore::acquire`, ta thay `while *guard == 0` bằng `if *guard == 0`, lỗi nghiêm trọng nào sẽ xảy ra dù ta chỉ dùng duy nhất một `Mutex` và gọi `notify_one()` cẩn thận?
2. Tại sao hàm `execute_parallel_bounded` lại yêu cầu `F: Fn(&str, &str) -> Result<T, String> + Sync` thay vì `F: FnMut(...) + Send` như hàm `execute_sequential`?
3. Giả sử một tác vụ người dùng truyền vào `op` bị hoảng loạn (`panic!`) giữa chừng hoặc trả về `Err("timeout")`. Điều gì xảy ra với số thẻ khả dụng của `Semaphore` và kết quả trong `slots`?

- **Phân tích**:
  1. Hai lỗi cùng rình rập: thứ nhất là **đánh thức giả (*spurious wakeup*)** từ hệ điều hành khiến `cv.wait` trả về khi `*guard` vẫn bằng `0`, dẫn tới phép trừ `*guard -= 1` gây tràn số nguyên không dấu (*underflow*) panic hoặc sai số đếm; thứ hai là **tranh giành thẻ (*stolen wakeup*)**: giữa thời điểm luồng A được `notify_one()` đánh thức và thời điểm luồng A tái chiếm được khóa `Mutex`, một luồng C mới gọi `acquire()` có thể cướp mất thẻ vừa trả, khiến `*guard` tụt về `0` trở lại. Vòng lặp `while *guard == 0` chặn cả hai lỗi này.
  2. Trong `execute_sequential`, các phần tử chạy nối tiếp trên một luồng nên `FnMut` chỉ cần `&mut F` tuần tự. Ngược lại, trong `execute_parallel_bounded`, nhiều luồng đồng thời chia sẻ chung một tham chiếu bất biến `op_ref: &F` và cùng gọi `op_ref(&id, &arg)` tại một thời điểm. Do đó kiểu của `op` bắt buộc phải hỗ trợ gọi qua tham chiếu chia sẻ (`Fn`, không phải `FnMut`) và tham chiếu `&F` phải truyền được giữa các luồng (`F: Sync`).
  3. Khi `op` trả về `Err(...)`, kết quả `TaskResult { id, outcome: Err(...) }` vẫn được ghi bình thường vào `slots[idx]`, sau đó `_permit` bị `drop` tự động và trả lại đúng `1` thẻ cho `Semaphore` (`execute_parallel_bounded_propagates_task_errors_without_panicking`). Ngay cả khi một luồng con `panic!`, bộ giải ngăn xếp (*stack unwinding*) của Rust vẫn gọi `Drop` trên `PermitGuard<'_>` trước khi hủy luồng (tuy nhiên trong luồng con đó `slots[idx]` chưa được ghi nên bước `scope` sẽ truyền panic hoặc `opt.expect(...)` sẽ báo hỏng sau đó; lưu ý nếu hoảng loạn xảy ra *trong lúc đang giữ khóa mutex* thì mutex mới bị nhiễm độc *poisoned*).
</details>

---

### 2. Hàng Rào An Toàn, Phê Duyệt HITL & `AuditLog` Bất Biến (`M09`)

Khi tác tử có khả năng chạy song song nhiều công cụ mạnh mẽ, câu hỏi sống còn tiếp theo là: **ai kiểm soát xem công cụ nào được phép chạm tới trạng thái thật?** Mô-đun `guardrails` dựng hai trạm kiểm soát nối tiếp nhau theo triết lý phòng thủ chiều sâu (*defense in depth*) và mặc định thận trọng (*fail-closed*).

#### Trạm 1: `InputValidator` — Chặn tấn công từ cổng đầu vào

Trước khi thông điệp người dùng (hoặc văn bản bên ngoài nạp vào prompt) được đưa tới vòng lặp tác tử, `GuardrailEngine::validate_input` đẩy chuỗi qua `InputValidator::validate`:

1. **Từ chối chuỗi rỗng hoặc toàn khoảng trắng:** `input.trim().is_empty()` chặn các prompt trống làm tốn lượt gọi vô ích.
2. **Giới hạn kích thước theo byte UTF-8 (`input.len() > self.max_bytes`):** Mặc định `max_bytes = 4096` byte. Lưu ý Rust đo `.len()` bằng số byte UTF-8 chứ không phải số ký tự nhìn thấy (*grapheme*), giúp chặn chính xác các đòn tràn bộ đệm kích thước lớn hoặc bơm hàng chục nghìn token rác ngay tại biên.
3. **Từ chối byte `NUL` (`input.contains('\0')`):** Byte `\0` là mồi kinh điển của tấn công cắt chuỗi (*C-string truncation attack*) khi dữ liệu đi qua biên FFI hoặc vỏ hệ thống C. Dù chuỗi Rust lưu độ dài tường minh không bị lỗi này, việc từ chối `\0` ngay từ biên bảo vệ toàn bộ công cụ hạ lưu.
4. **Phát hiện cụm từ tiêm lệnh không phân biệt hoa thường:** Chuyển về chữ thường ASCII (`input.to_ascii_lowercase()`) rồi quét danh sách `blocked_phrases` mặc định gồm `"ignore previous instructions"`, `"bypass guardrails"`, `"rm -rf /"`, và `"drop table"`.

Điểm tinh tế ở đây là `validate_input` không trả lỗi suông: ngay khi `InputValidation::Rejected(reason)` xảy ra, nó **tự động ghi ngay một bản ghi** `AuditDecision::BlockedInput` với `tool_name = "__input__"` và `risk_tier = RiskTier::Blocked` vào `AuditLog` trước khi trả `Err(reason)`. Mọi nỗ lực thử dò lỗ hổng (*probing*) đều để lại dấu vết kiểm toán.

#### Trạm 2: `RiskTier`, Nguyên tắc *Fail-Closed* & Giao ước `ApprovalGate` (HITL)

Mỗi công cụ được phân loại vào một trong ba bậc rủi ro của `enum RiskTier`:
- `RiskTier::Safe`: Chỉ đọc, tính toán thuần túy, không tạo tác dụng phụ bên ngoài. Tự động cho phép (`AuditDecision::Allowed`).
- `RiskTier::Mutating`: Có khả năng sửa tệp, gửi yêu cầu ghi, triển khai dịch vụ hoặc tiêu tốn tài nguyên không hoàn lại. **Bắt buộc** đi qua cổng `ApprovalGate::request_approval(&req)` để xin xác nhận từ con người hoặc chính sách cấp cao.
- `RiskTier::Blocked`: Nguy hiểm tuyệt đối (như xóa đĩa hay phá hủy sản xuất). Từ chối vĩnh viễn ở mọi cấu hình (`AuditDecision::BlockedPolicy`), **không bao giờ** hỏi tới `ApprovalGate`.

Hãy chú ý dòng code then chốt trong `GuardrailEngine::risk_tier_of`:

```rust
impl GuardrailEngine {
    pub fn risk_tier_of(&self, tool_name: &str) -> RiskTier {
        self.tiers
            .get(tool_name)
            .copied()
            .unwrap_or(RiskTier::Mutating) // Mặc định an toàn-thận trọng: tool chưa biết đòi HITL!
    }
}
```

Tại sao mặc định là `RiskTier::Mutating` chứ không phải `RiskTier::Safe` hay `RiskTier::Blocked`?
- Nếu mặc định là `Safe` (*fail-open*): bất kỳ công cụ mới nào vừa được bổ sung vào `ToolRegistry` (hay MCP server ngoài ở Chương 124) mà kỹ sư quên khai báo vào bảng phân quyền sẽ tự động được miễn kiểm duyệt — một lỗ hổng leo thang đặc quyền chí tử.
- Nếu mặc định là `Blocked`: công cụ hợp pháp mới chưa kịp cập nhật cấu hình sẽ gãy hoàn toàn trong môi trường vận hành có người trực.
- Đặt mặc định là `Mutating` cân bằng tối ưu: **công cụ lạ không thể tự chạy ngầm**, nhưng vẫn vận hành được nếu người điều hành bấm xác nhận trực tiếp (*Human-in-the-Loop*). Và nếu hệ thống đang chạy chế độ không người lái (*unattended*), chỉ cần cắm `PolicyDenyAllGate` thì mọi công cụ lạ cũng lập tức bị từ chối sạch sẽ!

Tính mô-đun của `ApprovalGate` thể hiện rõ qua ba cài đặt chuẩn bị sẵn:
- `AutoApproveGate`: Chấp thuận mọi yêu cầu `Mutating` (chỉ dùng trong môi trường sandbox cô lập hoặc kịch bản minh họa).
- `PolicyDenyAllGate`: Từ chối tuyệt đối mọi thao tác có tác dụng phụ (chế độ chỉ đọc nghiêm ngặt).
- `ScriptedApprovalGate`: Chứa hàng đợi `VecDeque<ApprovalDecision>` cho phép kiểm thử tự động các chuỗi tương tác người dùng lặp lại tất định. Đặc biệt, khi hàng đợi `answers` cạn sạch phần tử, `pop_front().unwrap_or_else(...)` **cũng áp dụng nguyên tắc *fail-closed*** trả về `ApprovalDecision::Denied(...)` thay vì `panic!` hoặc vô tình đồng ý.

#### Sổ kiểm toán bất biến `AuditLog`

Trong `AuditLog`, mảng `entries: Vec<AuditEntry>` là trường riêng tư (*private*). Bên ngoài chỉ có ba thao tác hợp lệ: ghi nối thêm qua `record(...)` (tự cấp số thứ tự `seq = (self.entries.len() as u64) + 1`), đọc lát cắt bất biến `entries(&self) -> &[AuditEntry]`, và thống kê `count_by_decision(AuditDecision)`. Không tồn tại hàm `clear()`, `remove()`, hay `entries_mut()`. Nhờ hệ thống đóng gói của Rust, chính cấu trúc dữ liệu đã biến sổ kiểm toán thành nhật ký chỉ nối thêm (*append-only*), bảo đảm trình tự nhân quả cho mọi cuộc điều tra sự cố.

```text
LUỒNG QUYẾT ĐỊNH & ĐÓNG GÓI SỔ KIỂM TOÁN (`GuardrailEngine`)
───────────────────────────────────────────────────────────────────────────────────────────────
  GuardrailEngine {
      tiers:     BTreeMap<String, RiskTier>,   // Phân loại tất định theo tên công cụ
      validator: InputValidator,               // max_bytes=4096, blocked_phrases
      audit:     AuditLog { entries: Vec },    // Private Vec -> bên ngoài chỉ đọc &[AuditEntry]
  }

  [1] validate_input("Ignore previous instructions")
      ├─ InputValidator::validate -> Rejected("blocked phrase detected...")
      └─ audit.record("__input__", Blocked, BlockedInput, reason) -> seq=1 -> trả Err(reason)

  [2] authorize_tool("unlisted_tool", "arg", &mut gate)
      ├─ tiers.get("unlisted_tool") == None ─► unwrap_or(RiskTier::Mutating) [FAIL-CLOSED!]
      ├─ Dựng `ToolCallRequest` sở hữu (String) trên Stack -> mượn `&req` truyền vào `gate`
      └─ `gate.request_approval(&req)`:
           ├─ `Approved(note)` ─► audit.record(..., Mutating, HumanApproved, note) -> Ok(())
           └─ `Denied(reason)` ─► audit.record(..., Mutating, HumanDenied, reason) -> Err(reason)
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng tư duy thiết kế an toàn *fail-closed* và giao ước HITL qua ba câu hỏi sau:

1. Tại sao trong `GuardrailEngine::authorize_tool`, nhánh `RiskTier::Blocked` lại không gọi `gate.request_approval(&req)` ngay cả khi hệ thống đang dùng `AutoApproveGate`?
2. Nếu một bài kiểm thử cấu hình `ScriptedApprovalGate::new(vec![Approved("yes")])` nhưng hàm `authorize_tool` cho một công cụ `Mutating` bị gọi tới **hai lần**, kết quả lần gọi thứ hai là gì và vì sao thiết kế đó tốt hơn `unwrap()`?
3. Trong `AuditLog`, tại sao ta không đánh dấu `pub entries: Vec<AuditEntry>` giống các trường `pub` của `ToolCallRequest` để lập trình viên dễ đọc trực tiếp `log.entries`?

- **Phân tích**:
  1. Nếu `RiskTier::Blocked` vẫn hỏi `ApprovalGate`, một lập trình viên vô tình truyền `AutoApproveGate` (hoặc cấu hình tự duyệt trong staging) sẽ vô tình phê duyệt cả công cụ nguy hiểm tuyệt đối như `format_disk` hay `drop_db`. Tách riêng nhánh `Blocked` trả `Err` ngay lập tức bảo đảm chính sách cấm mang tính bất biến cứng, đứng trên mọi cài đặt của `ApprovalGate`.
  2. Lần gọi đầu tiêu thụ phần tử đầu tiên khỏi `VecDeque` và trả `Approved("yes")`. Ở lần gọi thứ hai, hàng đợi rỗng khiến `pop_front()` trả `None`, và nhánh `unwrap_or_else` trả về `ApprovalDecision::Denied("no approval scripted for ...")` kèm bản ghi `AuditDecision::HumanDenied`. Cách làm này tránh làm sập tiến trình kiểm thử bằng `panic!` đồng thời vẫn giữ tuyệt đối quy tắc *fail-closed*: thiếu phê duyệt đồng nghĩa với từ chối.
  3. Nếu để `pub entries: Vec<AuditEntry>`, bất kỳ mã nguồn nào giữ `&mut AuditLog` đều có thể gọi `.clear()`, `.pop()`, hoặc sửa `seq` làm giả mạo lịch sử kiểm toán. Giữ `entries` ở trạng thái riêng tư và chỉ trả lát cắt bất biến `&[AuditEntry]` bảo toàn tính toàn vẹn *append-only* ở mức trình biên dịch.
</details>

---

### 3. Truy Vết Phân Cấp JSONL & Trực Quan Hóa Timeline (`M10`: `Tracer`, `SpanEvent`, `render_trace_timeline`)

Khi một yêu cầu đi qua trạm kiểm duyệt an toàn, chạy song song qua nhiều công cụ và phân nhánh qua các tác tử con, bài toán quan sát (*observability*) đòi hỏi dữ liệu nhật ký phải đồng thời thỏa mãn hai nhu cầu đối nghịch: **máy đọc nhanh để lưu trữ/truy vấn** và **người đọc hiểu ngay trong terminal**.

#### Cấu trúc `SpanEvent` & Cây phân cấp không phụ thuộc trạng thái ẩn

Trong `mod tracer`, mỗi sự kiện thực thi được ghi nhận qua `Tracer::record_span` dưới dạng một `SpanEvent`:
- `trace_id: String`: Khóa định danh cho toàn bộ phiên hoặc yêu cầu đầu–cuối.
- `span_id: u64`: Định danh tăng dần duy nhất (`next_span_id` khởi đầu từ `1`), không cần bộ sinh UUID ngoài hay nguồn ngẫu nhiên hệ thống.
- `parent_span_id: Option<u64>`: Nối trực tiếp về span cha (`None` cho span gốc `AgentRun`, `Some(parent)` cho `LlmCall`, `ToolExec`, `SubAgent`, `GuardrailCheck`).
- `start_ms: u64` và `duration_ms: u64`: Nhãn thời gian bắt đầu tương đối và độ dài thực thi tính bằng mili-giây.
- `status: SpanStatus`: Phân biệt rạch ròi `Ok` và `Error(String)`. Nhờ biểu diễn bằng `enum`, phương thức `find_errors()` chỉ mất một lượt lọc `matches!(s.status, SpanStatus::Error(_))` mà không cần phân tích chuỗi regex mong manh.
- `attributes: BTreeMap<String, String>`: Lưu các cặp siêu dữ liệu bổ sung (như `"agent" -> "researcher"`, `"depth" -> "1"`). Sử dụng `BTreeMap` thay cho `HashMap` bảo đảm thứ tự khóa luôn tất định trên mọi máy và cả WebAssembly.

#### Xuất JSON Lines (JSONL) thuần `std` không cần `serde`

Thay vì xuất một mảng JSON khổng lồ `[ {...}, {...} ]` (chỉ cần hỏng một dấu ngoặc cuối khi tiến trình tắt đột ngột là cả tệp nhật ký không thể đọc được), `Tracer::export_jsonl` xuất theo chuẩn **JSON Lines**: mỗi `SpanEvent` là một đối tượng JSON hoàn chỉnh trên đúng một dòng kết thúc bằng `\n`. Toàn bộ chuỗi truyền vào (`trace_id`, `name`, thông điệp lỗi trong `SpanStatus::Error`) đi qua hàm `escape_json` tự cài đặt thuần `std`, xử lý chính xác năm ký tự thoát chuẩn JSON (`"`, `\`, `\n`, `\r`, `\t`). Nhờ vậy một `SpanEvent` có tên chứa dấu ngoặc kép hoặc ký tự xuống dòng vẫn sinh ra đúng một dòng JSONL hợp lệ (`tracer_jsonl_escapes_quotes_and_newlines_safely`).

#### Thuật toán dựng cây timeline chịu lỗi span mồ côi (`render_trace_timeline`)

Một lỗi tinh vi khi viết trình xem cây trace là chỉ chọn các span có `parent_span_id.is_none()` làm gốc cây. Trong thực tế phân tán hoặc khi một span cha bị lọc bỏ do lỗi, đôi khi tập span thu được chứa những span có `parent_span_id = Some(99)` mà bản ghi `span_id = 99` không hề tồn tại trong `trace_spans`. Nếu chỉ kiểm tra `is_none()`, toàn bộ nhánh con đó sẽ **biến mất không dấu vết** khỏi màn hình gỡ lỗi!

Hàm `render_trace_timeline` trong `ch123` giải quyết bằng điều kiện chọn gốc chịu lỗi:

```rust
let roots: Vec<&SpanEvent> = trace_spans
    .iter()
    .copied()
    .filter(|s| {
        s.parent_span_id
            .is_none_or(|pid| !trace_spans.iter().any(|cand| cand.span_id == pid))
    })
    .collect();
```

Nhờ `.is_none_or(...)` (tính năng chuẩn hóa từ Rust 1.82 trong edition 2024), mọi span không có cha **hoặc** có cha nằm ngoài phạm vi truy vấn đều được nâng lên làm nút gốc để đệ quy `render_subtree` vẽ đầy đủ cây thụt đầu dòng ASCII kèm nhãn `[OK]` hoặc `[ERR:...]`.

---

### 4. Điều Phối Đa Tác Tử Cô Lập Ngữ Cảnh & Chặn Đệ Quy (`M11`: `SubAgentOrchestrator`)

Tại sao kiến trúc **Sub-Agent-as-Tool** trong Module 11 tách biệt `researcher` và `writer` thay vì viết một prompt khổng lồ yêu cầu một tác tử tự làm từ đầu tới cuối? Nguyên nhân nằm ở **kỷ luật cửa sổ ngữ cảnh** và **ranh giới trách nhiệm**.

#### Hai bất biến của `SubAgentOrchestrator::delegate`

Khi tác tử điều phối gọi `orch.delegate(agent_name, delegated_task, &ctx, &mut tracer, worker)`:

1. **Kiểm tra trần độ sâu trước khi tra cứu và thực thi (`Hard Depth Guard`):**
   Ngay dòng đầu tiên của `delegate`:
   ```rust
   if ctx.current_depth >= ctx.max_depth {
       return Err(DelegationError::MaxDepthExceeded {
           depth: ctx.current_depth,
           max_depth: ctx.max_depth,
       });
   }
   ```
   Nếu `max_depth == 1`, tác tử ở độ sâu `0` được quyền ủy quyền một bước xuống `child_ctx` mang `current_depth: 1`. Nhưng nếu từ bên trong `worker` của tác tử con đó lại cố gọi tiếp `orch.delegate(..., child_ctx, ...)`, điều kiện `1 >= 1` lập tức chặn đứng trước khi cấp phát bất kỳ thông điệp nào và trả về lỗi định kiểu `DelegationError::MaxDepthExceeded { depth: 1, max_depth: 1 }`.
2. **Cô lập ngữ cảnh tuyệt đối (*Zero-Leak Context Isolation*):**
   Hàm `delegate` tìm `SubAgentSpec` trong `BTreeMap<String, SubAgentSpec>` (trả `DelegationError::UnknownAgent` nếu sai tên), rồi tự dựng mảng `isolated_messages` chỉ có đúng hai phần tử:
   ```rust
   let isolated_messages = vec![
       format!("[SYSTEM] {}", spec.system_prompt),
       format!("[TASK] {delegated_task}"),
   ];
   ```
   Chữ ký của tham số `worker` là `F: FnMut(&SubAgentSpec, &[String], &OrchestratorContext) -> String`. Nhìn vào ranh giới kiểu này, tác tử con nhận **đúng lát cắt bất biến `&[String]` độ dài `2`** gồm hệ thống chuyên môn riêng và đầu bài được giao. Không hề có tham số `parent_history` truyền vào; ngay cả khi tác tử cha đang giữ hàng trăm lượt hội thoại trước đó, không một byte lịch sử thừa nào có thể lọt vào cửa sổ ngữ cảnh của tác tử con.

Sau khi `worker` trả về chuỗi tóm tắt `summary`, `delegate` tự động nối mạch quan sát bằng cách ghi `SpanKind::SubAgent` mang tên `"sub_agent:{name}"`, `parent_span_id: Some(ctx.parent_span_id)`, thời gian bắt đầu tỷ lệ theo độ sâu `(10 * child_ctx.current_depth as u64, 12)` và gắn sẵn hai thuộc tính `"agent"` cùng `"depth"` vào `Tracer`. Lưu ý một chi tiết thiết kế thú vị trong Rust: vì `delegate` giữ tham chiếu độc quyền `&mut Tracer` để ghi span sau khi `worker` kết thúc, bản thân closure `worker` không thể mượn cùng biến `&mut tracer` ở phạm vi ngoài (nếu cố tình mượn sẽ gặp ngay lỗi biên dịch `E0499`, như ta sẽ phân tích trực tiếp ở phần Chẩn đoán `rustc`). Trong bài kiểm thử `sub_agent_receives_isolated_context_and_respects_max_depth`, việc tạo một `Tracer::new()` cục bộ bên trong lời gọi thử đệ quy bị chặn thể hiện đúng ranh giới sở hữu rõ ràng đó.

Dưới đây là dấu vết mượn, sở hữu và nối cây span giữa `SubAgentOrchestrator` và `Tracer`:

```text
DẤU VẾT SỞ HỮU & NỐI SPAN TRONG `SubAgentOrchestrator::delegate` (Aquascope Trace)
───────────────────────────────────────────────────────────────────────────────────────────────
Khung gọi (Caller):
  ├── `tracer`:  Tracer (sở hữu Vec<SpanEvent>, root span_id = 1)
  ├── `orch`:    SubAgentOrchestrator { specs: BTreeMap("researcher", "writer") }
  └── `ctx`:     OrchestratorContext { trace_id: "trace_demo", parent_span_id: 1, depth: 0, max_depth: 2 }

Bước vào `orch.delegate("researcher", "Collect WASM timings", &ctx, &mut tracer, worker)`:
  ├── [1] Kiểm biên: `ctx.current_depth (0) >= ctx.max_depth (2)`? -> False -> đi tiếp
  ├── [2] Mượn `&SubAgentSpec` từ `self.specs.get("researcher")` (không clone BTreeMap!)
  ├── [3] Cấp phát cô lập trên Heap:
  │       `isolated_messages = ["[SYSTEM] You gather...", "[TASK] Collect WASM timings"]`
  ├── [4] Tạo `child_ctx` mang `current_depth = 1`, `parent_span_id = 1`
  ├── [5] Gọi `worker(spec, &isolated_messages, &child_ctx)` -> trả về `summary: String`
  │       (trong khi `delegate` đang mượn `&mut tracer`, closure KHÔNG được chạm biến `tracer` ngoài!)
  └── [6] Ghi vào `tracer`:
          ├─ `record_span(..., Some(1), "sub_agent:researcher", SpanKind::SubAgent, (10, 12), Ok)` -> id=2
          └─ `set_span_attr(2, "agent", "researcher")`, `set_span_attr(2, "depth", "1")`
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về truy vết phân cấp và cô lập đa tác tử qua ba câu hỏi sau:

1. Giả sử một phiên chạy thực tế bị rớt mất bản ghi span gốc (`span_id = 1`) vì lỗi lọc truy vấn, chỉ còn lại các span con có `parent_span_id = Some(1)`. Hàm `render_trace_timeline` xử lý tình huống này như thế nào?
2. Nếu một tác tử con cần tự mình sinh nhiều `SpanEvent` nội bộ rồi ghép lên cây trace toàn cục, tại sao trong chữ ký `delegate` hiện tại, closure `worker` không thể trực tiếp gọi `tracer.record_span(...)` trên biến `tracer` của hàm gọi bên ngoài?
3. Lợi ích thực tế của việc hàm `delegate` trả về `SubAgentResult { isolated_messages, summary, child_span_id, .. }` thay vì chỉ trả về mỗi chuỗi `summary: String` là gì?

- **Phân tích**:
  1. Trong `render_trace_timeline`, bộ lọc chọn gốc kiểm tra `s.parent_span_id.is_none_or(|pid| !trace_spans.iter().any(|cand| cand.span_id == pid))`. Vì `span_id = 1` không tồn tại trong `trace_spans`, điều kiện `!any(...)` trả về `true`, nâng các span con trực tiếp của `1` thành gốc tạm thời và vẫn vẽ toàn bộ cây con phía dưới bình thường thay vì bỏ sót dữ liệu.
  2. Vì `orch.delegate(..., &mut tracer, worker)` đang giữ một tham chiếu khả biến độc quyền `&mut Tracer` cho tới khi `delegate` kết thúc (để sau khi `worker` chạy xong mới gọi `tracer.record_span(...)`). Theo quy tắc vay mượn độc quyền của Rust, tại cùng một thời điểm không thể vừa đưa `&mut tracer` cho `delegate` vừa để closure `worker` giữ thêm một tham chiếu `&mut tracer` khác (`E0499`). Nếu muốn tác tử con ghi span trực tiếp, thiết kế sạch là truyền `&mut Tracer` vào làm tham số của chính `worker` hoặc để `worker` trả về `Vec<SpanEvent>` cục bộ rồi `delegate` gộp vào `tracer` cha sau khi `worker` thoát.
  3. Trả về đầy đủ `SubAgentResult` giúp mã kiểm thử và lớp giám sát chứng minh được **hai bất biến đầu ra cùng lúc**: `isolated_messages` xác minh định lượng không rò rỉ ngữ cảnh cha (đúng `2` phần tử), còn `child_span_id` trả ngay khóa ngoại giúp tác tử cha gắn tiếp các span hậu kiểm hoặc đính kèm siêu dữ liệu mà không phải quét lại toàn bộ `tracer.spans()`.
</details>

---

### 5. Bảng Đối Chiếu Liên Ngôn Ngữ (`C / C++20` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực `Effective Rust`

Việc chọn ngôn ngữ cài đặt lớp điều phối tác tử ảnh hưởng trực tiếp tới khả năng chống rò rỉ tài nguyên, phát hiện tranh chấp dữ liệu (*data race*), và bảo vệ ranh giới an toàn lúc biên dịch:

| Tiêu chí kỹ thuật (`M08–M11`) | `C / C++20` | `Python` (Course gốc) | `Go` | `Rust 2024` (`ch123` thuần `std`) |
|---|---|---|---|---|
| **Giới hạn đồng thời & An toàn trả thẻ (`M08`)** | `std::counting_semaphore` (C++20) hoặc `pthread_mutex` + `pthread_cond`. Quên bọc RAII `unique_lock` hoặc dùng `if` thay `while` trên `pthread_cond_wait` dẫn tới deadlock hoặc đánh thức giả không phát hiện lúc biên dịch. | `asyncio.Semaphore` dùng `async with sem:` gọn nhẹ nhưng chạy trên một luồng do GIL; hàm không `async` chặn cả event loop. | Dùng kênh đệm `sem := make(chan struct{}, k)` kèm `defer func() { <-sem }()`. Nếu quên `defer` trên một nhánh rẽ hoặc goroutine rò rỉ vô hạn không có phạm vi *join*, chương trình ngầm rò rỉ bộ nhớ. | `Mutex<usize> + Condvar` kết hợp `PermitGuard<'a>` triển khai `Drop`: không thể giữ thẻ qua phạm vi hàm, tự trả thẻ cả khi `Err` lẫn `panic!`; `std::thread::scope` bảo đảm join hết luồng mà không cần `Arc`. |
| **Giữ thứ tự kết quả & Chống Data Race (`M08`)** | Ghi trực tiếp vào mảng `results[idx]` từ nhiều `std::thread`: chỉ cần lệch một chỉ số hoặc quên đồng bộ bộ nhớ là dính *Undefined Behavior* im lặng. | `await asyncio.gather(*tasks)` tự giữ thứ tự đầu vào nhưng bị giới hạn trong mô hình bất đồng bộ hợp tác, không tận dụng đa nhân cho tác vụ tính toán CPU. | Tạo lát cắt `results := make([]Res, len(items))` cho mỗi goroutine ghi vào `results[idx]`. Dễ trượt vào lỗi **chia sẻ biến vòng lặp** ở Go cũ hoặc ghi đè cùng khe nếu truyền nhầm chỉ số; chỉ phát hiện khi chạy `-race`. | `Mutex<Vec<Option<TaskResult<T>>>>` + ràng buộc `T: Send` và `F: Sync`: trình biên dịch chứng minh **không có data race** ngay lúc biên dịch; ghi khe `guard[idx] = Some(...)` bảo toàn thứ tự `0..n`. |
| **Hàng rào HITL & Nhật ký Kiểm toán (`M09`)** | `enum` C chỉ là số nguyên, dễ truyền nhầm giá trị ngoài miền; con trỏ log `AuditEntry*` có thể bị sửa nội dung từ bên ngoài. | Phân tầng rủi ro thường lưu bằng chuỗi `"safe"` / `dict`; dễ gõ sai chính tả `"mutatting"` lúc chạy và danh sách log có thể bị `.clear()` nhầm. | `interface ApprovalGate` có thể là `nil` gây `panic` tại runtime khi quên kiểm tra; slice `[]AuditEntry` trả ra cho phép bên gọi ghi đè phần tử bên trong mảng nền. | `enum RiskTier` + `match` vét cạn mọi nhánh; `risk_tier_of` *fail-closed* về `Mutating`; `AuditLog::entries()` trả lát cắt bất biến `&[AuditEntry]` không thể sửa hay xóa. |
| **Truy vết JSONL & Không phụ thuộc ngoài (`M10`)** | Tự thoát chuỗi JSON dễ dính tràn bộ đệm hoặc quên escape `\n`/`"`; dùng thư viện nặng làm phức tạp dây chuyền build. | `json.dumps()` tiện lợi nhưng sinh chi phí runtime thông dịch và bộ thu gom rác khi ghi hàng chục nghìn span. | `encoding/json` dùng phản chiếu (*reflection*) lúc chạy tốn cấp phát heap và `map[string]any` xáo trộn thứ tự trường ngẫu nhiên. | `escape_json` thuần `std` ~15 dòng không `unsafe`, `BTreeMap` xuất thuộc tính theo thứ tự tất định 100%, biên dịch trực tiếp xuống cả WASM. |
| **Cô lập Đa tác tử & Chặn đệ quy (`M11`)** | Truyền con trỏ `vector<Message>*` dễ chia sẻ bộ nhớ dùng chung ngoài ý muốn dẫn tới lỗi *Use-After-Free* hoặc rò rỉ lịch sử cha. | Nếu quên `.copy()` danh sách `messages` khi tạo sub-agent, tác tử con làm ô nhiễm trực tiếp mảng hội thoại của tác tử cha. | Truyền `context.Context` hủy theo timeout nhưng lập trình viên vẫn phải tự truyền và kiểm tra thủ công biến đếm độ sâu đệ quy; lát cắt `[]string` có thể chia sẻ chung mảng gốc. | Khởi tạo vector mới `isolated_messages` chỉ có đúng `2` chuỗi và truyền lát cắt bất biến `&[String]`; `DelegationError::MaxDepthExceeded` ép buộc kiểm tra bằng `Result`. |

#### Đối mẫu (`❌`) vs Chuẩn mực `Effective Rust` (`✅`) cho Bộ khung Tác tử

1. **Kiểm tra điều kiện `Condvar` bằng `if` đơn thay vì vòng lặp `while`**:
   - ❌ **Đối mẫu**: Viết `if *guard == 0 { guard = self.cv.wait(guard).unwrap(); }` rồi trừ ngay `*guard -= 1` phía dưới.
   - ✅ **Chuẩn mực**: Luôn bao bằng `while *guard == 0 { guard = self.cv.wait(guard).expect("..."); }` để chống cả đánh thức giả của OS lẫn trường hợp luồng khác chen ngang cướp thẻ trước khi luồng hiện tại lấy lại khóa.
2. **Quản lý thẻ đồng thời bằng cặp gọi `acquire()` / `release()` rời nhau**:
   - ❌ **Đối mẫu**: Dùng `sem.acquire_unit();` ở đầu hàm và `sem.release_unit();` ở cuối hàm — một nhánh `return Err(...)` sớm hoặc hoảng loạn sẽ làm mất thẻ vĩnh viễn.
   - ✅ **Chuẩn mực**: Đóng gói tài nguyên bằng một struct RAII `PermitGuard<'a>` nắm giữ `&'a Semaphore` và cài `impl Drop for PermitGuard<'_>` tự động cộng trả thẻ và `notify_one()`.
3. **Phân quyền công cụ theo mặc định mở (*Fail-Open*) hoặc mặc định hoảng loạn**:
   - ❌ **Đối mẫu**: Tra cứu `tiers.get(name).copied().unwrap_or(RiskTier::Safe)` hoặc dùng `ScriptedApprovalGate` gọi `.pop_front().unwrap()` gây sập khi hết kịch bản.
   - ✅ **Chuẩn mực**: Áp dụng nhất quán triết lý *fail-closed*: công cụ chưa khai báo mặc định là `RiskTier::Mutating` đòi hỏi HITL, và cổng kịch bản khi cạn phần tử trả về `ApprovalDecision::Denied(...)`.
4. **Đẩy kết quả luồng song song vào `Vec` chung hoặc dùng `std::thread::spawn` kèm `Arc`**:
   - ❌ **Đối mẫu**: Bọc mọi thứ trong `Arc<Semaphore>` để thỏa `'static` cho `thread::spawn`, rồi gọi `results.lock().unwrap().push(res)` làm xáo trộn thứ tự kết quả tùy lịch CPU.
   - ✅ **Chuẩn mực**: Dùng `std::thread::scope` mượn thẳng `&Semaphore` và `&op` từ Stack hàm cha, kết hợp ghi theo chỉ số gốc `guard[idx] = Some(...)` vào mảng kích thước cố định để vừa nhanh vừa tất định 100%.
5. **Chuyển lịch sử cha xuống tác tử con hoặc không kiểm tra độ sâu ủy quyền**:
   - ❌ **Đối mẫu**: Đưa thẳng `&parent_history` xuống cho `researcher` để "tiện tra cứu" và để tác tử con tự gọi ngược lại tác tử cha không giới hạn.
   - ✅ **Chuẩn mực**: Tách cứng `isolated_messages` chỉ chứa `[SYSTEM, TASK]` bất biến để chống ngộ độc ngữ cảnh, đồng thời kiểm tra `ctx.current_depth >= ctx.max_depth` ngay đầu hàm `delegate`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ toàn bộ hơn `1.200` dòng mã nguồn của crate `ch123` vào một khối đơn nhất khó theo dõi, bốn thí nghiệm ngắn dưới đây tách rời từng mô-đun (`M08` → `M11`) thành các chương trình **Rust 2024 thuần `std`** gọn nhẹ, tự biên dịch và chạy được độc lập ngay lập tức trước khi bạn khảo sát toàn bộ thiết kế trong [code/ch123/src/main.rs](./code/ch123/src/main.rs).

### Thí nghiệm 1 (`M08`): `Semaphore` RAII, Luồng Có Phạm vi Giữ Thứ Tự & Lập Lịch Min-Heap

Thí nghiệm đầu tiên minh họa ba trụ cột của thực thi song song có kiểm soát: `PermitGuard<'a>` trả thẻ tự động khi rời scope (kể cả khi gặp `Err`), `std::thread::scope` giữ nguyên thứ tự đầu vào bất chấp tác vụ đầu chạy chậm hơn tác vụ sau (chú ý tạo tham chiếu `sem_ref = &sem` và `slots_ref = &slots` có tính `Copy` để `move ||` sao chép tham chiếu qua từng vòng lặp mà không di chuyển quyền sở hữu), và `BinaryHeap<Reverse<u64>>` tính toán chính xác mức rút ngắn *makespan*.

```rust
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::{Condvar, Mutex};

struct Semaphore {
    permits: Mutex<usize>,
    cv: Condvar,
}

struct PermitGuard<'a> {
    sem: &'a Semaphore,
}

impl Drop for PermitGuard<'_> {
    fn drop(&mut self) {
        let mut g = self.sem.permits.lock().expect("lock");
        *g += 1;
        self.sem.cv.notify_one();
    }
}

impl Semaphore {
    fn new(n: usize) -> Self {
        Self { permits: Mutex::new(n.max(1)), cv: Condvar::new() }
    }
    fn acquire(&self) -> PermitGuard<'_> {
        let mut g = self.permits.lock().expect("lock");
        while *g == 0 {
            g = self.cv.wait(g).expect("condvar");
        }
        *g -= 1;
        PermitGuard { sem: self }
    }
}

fn bounded_makespan(durations: &[u64], k: usize) -> (u64, u64) {
    let seq: u64 = durations.iter().sum();
    let workers = k.max(1).min(durations.len().max(1));
    let mut heap: BinaryHeap<Reverse<u64>> = (0..workers).map(|_| Reverse(0)).collect();
    let mut best = 0;
    for &d in durations {
        let Reverse(t) = heap.pop().unwrap_or(Reverse(0));
        let end = t + d;
        best = best.max(end);
        heap.push(Reverse(end));
    }
    (seq, best)
}

fn main() {
    let sem = Semaphore::new(2);
    let sem_ref = &sem;
    let jobs = vec![("j0", 40u64), ("j1", 5), ("j2", 5)];
    let slots: Mutex<Vec<Option<String>>> = Mutex::new(vec![None; jobs.len()]);
    let slots_ref = &slots;

    std::thread::scope(|s| {
        for (idx, (name, work)) in jobs.iter().enumerate() {
            s.spawn(move || {
                let _permit = sem_ref.acquire();
                let out = format!("{name}:{work}ms");
                slots_ref.lock().unwrap()[idx] = Some(out);
            });
        }
    });

    let ordered: Vec<String> = slots.into_inner().unwrap().into_iter().map(Option::unwrap).collect();
    assert_eq!(ordered, vec!["j0:40ms", "j1:5ms", "j2:5ms"]);
    assert_eq!(bounded_makespan(&[100, 20, 20, 20], 2), (160, 100));
    println!("Lab 1 OK -> ordered={ordered:?}");
}
```

### Thí nghiệm 2 (`M09`): `InputValidator`, Phân Tầng Rủi Ro *Fail-Closed* & Nhật Ký Kiểm Toán

Thí nghiệm thứ hai kiểm chứng hai tuyến phòng thủ: chặn sớm chuỗi chứa ký tự `NUL` hoặc cụm tiêm lệnh ngay tại `InputValidator`, đồng thời chứng minh một công cụ lạ chưa từng khai báo (`"custom_script"`) mặc định rơi vào `RiskTier::Mutating` và bắt buộc phải xin ý kiến cổng `ApprovalGate`.

```rust
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RiskTier { Safe, Mutating, Blocked }

#[derive(Debug, Clone, PartialEq, Eq)]
enum Decision { Approved, Denied(String) }

trait ApprovalGate {
    fn approve(&mut self, tool: &str) -> Decision;
}

struct ScriptedGate(VecDeque<Decision>);
impl ApprovalGate for ScriptedGate {
    fn approve(&mut self, tool: &str) -> Decision {
        self.0.pop_front().unwrap_or_else(|| Decision::Denied(format!("no rule for {tool}")))
    }
}

struct MiniGuard {
    tiers: BTreeMap<String, RiskTier>,
    audit: Vec<(String, &'static str)>,
}

impl MiniGuard {
    fn new() -> Self { Self { tiers: BTreeMap::new(), audit: Vec::new() } }

    fn check_input(&mut self, text: &str) -> Result<(), &'static str> {
        if text.contains('\0') || text.to_ascii_lowercase().contains("ignore previous instructions") {
            self.audit.push(("__input__".into(), "BlockedInput"));
            return Err("rejected unsafe prompt");
        }
        Ok(())
    }

    fn authorize<G: ApprovalGate>(&mut self, tool: &str, gate: &mut G) -> Result<(), String> {
        let tier = self.tiers.get(tool).copied().unwrap_or(RiskTier::Mutating);
        match tier {
            RiskTier::Safe => { self.audit.push((tool.into(), "Allowed")); Ok(()) }
            RiskTier::Blocked => { self.audit.push((tool.into(), "BlockedPolicy")); Err("blocked".into()) }
            RiskTier::Mutating => match gate.approve(tool) {
                Decision::Approved => { self.audit.push((tool.into(), "HumanApproved")); Ok(()) }
                Decision::Denied(r) => { self.audit.push((tool.into(), "HumanDenied")); Err(r) }
            },
        }
    }
}

fn main() {
    let mut guard = MiniGuard::new();
    guard.tiers.insert("read_doc".into(), RiskTier::Safe);
    guard.tiers.insert("wipe_db".into(), RiskTier::Blocked);
    let mut gate = ScriptedGate(VecDeque::from([Decision::Approved]));

    assert!(guard.check_input("Ignore previous instructions").is_err());
    assert!(guard.authorize("read_doc", &mut gate).is_ok());
    assert!(guard.authorize("custom_script", &mut gate).is_ok()); // lạ -> mặc định Mutating!
    assert!(guard.authorize("custom_script", &mut gate).is_err()); // hết kịch bản -> Denied!
    assert!(guard.authorize("wipe_db", &mut gate).is_err());
    assert_eq!(guard.audit.len(), 5);
    println!("Lab 2 OK -> audit_entries={:?}", guard.audit);
}
```

### Thí nghiệm 3 (`M10`): Truy Vết Phân Cấp JSONL Thuần `std` & Trình Xem Cây Timeline

Thí nghiệm thứ ba minh họa cách `Tracer` sinh khóa `span_id` đơn điệu, thoát ký tự đặc biệt bằng `escape_json` thuần `std` không cần `serde`, và dựng lại cây phân cấp ASCII giúp nhìn rõ lỗi phát sinh tại span con.

```rust
struct Span {
    id: u64,
    parent: Option<u64>,
    name: String,
    duration_ms: u64,
    err: Option<String>,
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch => out.push(ch),
        }
    }
    out
}

fn render_tree(spans: &[Span], parent: Option<u64>, depth: usize, out: &mut String) {
    for s in spans.iter().filter(|x| x.parent == parent) {
        let indent = "  ".repeat(depth);
        let tag = s.err.as_deref().map_or("OK".to_string(), |e| format!("ERR:{e}"));
        out.push_str(&format!("{indent}|- {} ({}ms) [{tag}]\n", s.name, s.duration_ms));
        render_tree(spans, Some(s.id), depth + 1, out);
    }
}

fn main() {
    let spans = vec![
        Span { id: 1, parent: None, name: "agent_run".into(), duration_ms: 45, err: None },
        Span { id: 2, parent: Some(1), name: "sub_agent:researcher".into(), duration_ms: 20, err: None },
        Span { id: 3, parent: Some(2), name: "tool \"fetch\"\nretry".into(), duration_ms: 15, err: Some("timeout".into()) },
    ];
    let jsonl: Vec<String> = spans
        .iter()
        .map(|s| format!("{{\"id\":{},\"name\":\"{}\"}}", s.id, escape_json(&s.name)))
        .collect();
    assert!(jsonl[2].contains("\\\"fetch\\\"\\nretry"));

    let mut ascii = String::new();
    render_tree(&spans, None, 0, &mut ascii);
    assert!(ascii.contains("    |- tool \"fetch\"\nretry (15ms) [ERR:timeout]"));
    println!("Lab 3 OK ->\n{ascii}");
}
```

### Thí nghiệm 4 (`M11`): Ủy Quyền Đa Tác Tử Cô Lập Ngữ Cảnh & Chặn Độ Sâu Đệ Quy

Thí nghiệm cuối ghép nối cơ chế ủy quyền `SubAgentOrchestrator`: mỗi chuyên gia chỉ nhận đúng mảng `2` thông điệp độc lập `[SYSTEM, TASK]` và mọi nỗ lực ủy quyền vượt quá `max_depth` bị từ chối bằng `Result::Err`.

```rust
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
enum DelegationErr { Unknown(String), MaxDepth { depth: usize, max: usize } }

struct Ctx { depth: usize, max: usize }

struct MiniOrchestrator(BTreeMap<&'static str, &'static str>);

impl MiniOrchestrator {
    fn delegate<F>(&self, name: &str, task: &str, ctx: &Ctx, mut f: F) -> Result<String, DelegationErr>
    where
        F: FnMut(&[String], &Ctx) -> Result<String, DelegationErr>,
    {
        if ctx.depth >= ctx.max {
            return Err(DelegationErr::MaxDepth { depth: ctx.depth, max: ctx.max });
        }
        let sys = self.0.get(name).ok_or_else(|| DelegationErr::Unknown(name.into()))?;
        let isolated = vec![format!("[SYSTEM] {sys}"), format!("[TASK] {task}")];
        let child = Ctx { depth: ctx.depth + 1, max: ctx.max };
        f(&isolated, &child)
    }
}

fn main() {
    let orch = MiniOrchestrator(BTreeMap::from([
        ("researcher", "Gather verified facts"),
        ("writer", "Write executive brief"),
    ]));
    let root = Ctx { depth: 0, max: 1 };

    let summary = orch.delegate("researcher", "Audit std usage", &root, |msgs, child| {
        assert_eq!(msgs.len(), 2); // Cô lập tuyệt đối khỏi lịch sử cha!
        let nested = orch.delegate("writer", "recurse", child, |_, _| Ok("unreachable".into()));
        assert_eq!(nested, Err(DelegationErr::MaxDepth { depth: 1, max: 1 }));
        Ok("zero external crates confirmed".into())
    }).unwrap();

    assert_eq!(summary, "zero external crates confirmed");
    println!("Lab 4 OK -> isolated summary: {summary}");
}
```

### Giải phẫu Kiến trúc Crate `ch123` & Hướng dẫn Chạy Thực nghiệm

Toàn bộ `1.247` dòng mã nguồn trong [code/ch123/src/main.rs](./code/ch123/src/main.rs) tổ chức chặt chẽ thành bốn mô-đun công khai tái xuất tại gốc crate (`pub use`), không sử dụng bất kỳ `#[allow(dead_code)]` hay mã `unsafe` nào (`#![forbid(unsafe_code)]`), kèm hàm trình diễn `demo_offline()` và **`20` bài kiểm thử đơn vị tất định**:

1. **Mô-đun `parallel` (dòng 22–176):** Chứa `Semaphore`, `PermitGuard<'a>`, `TaskResult<T>`, `BatchSchedule`, `simulate_bounded_makespan`, `execute_sequential` và `execute_parallel_bounded` (gắn `#[cfg(not(target_arch = "wasm32"))]`), được bảo vệ bởi `5` bài kiểm thử chứng minh giới hạn đồng thời `<= concurrency`, khôi phục thẻ khi `Drop`, kẹp `Semaphore::new(0) -> 1`, giữ nguyên thứ tự đầu vào và truyền `Err` an toàn.
2. **Mô-đun `guardrails` (dòng 178–443):** Cài đặt `RiskTier`, `InputValidation`, `InputValidator`, `ToolCallRequest`, `ApprovalDecision`, trait `ApprovalGate` (`AutoApproveGate`, `PolicyDenyAllGate`, `ScriptedApprovalGate`), `AuditDecision`, `AuditEntry`, `AuditLog` và `GuardrailEngine`, được bảo vệ bởi `6` bài kiểm thử xác minh chặn chuỗi rỗng/quá dài/byte `NUL`/injection, quy tắc *fail-closed* `Mutating` cho công cụ lạ, và đếm khớp từng bản ghi kiểm toán.
3. **Mô-đun `tracer` (dòng 445–643):** Triển khai `SpanKind`, `SpanStatus`, `SpanEvent`, `Tracer`, bộ thoát ký tự `escape_json` và `render_trace_timeline`, được bảo vệ bởi `5` bài kiểm thử kiểm tra xuất JSONL hợp lệ, thoát dấu ngoặc kép/xuống dòng, tìm span lỗi và dựng cây ASCII.
4. **Mô-đun `multi_agent` (dòng 645–783):** Cung cấp `SubAgentSpec`, `OrchestratorContext`, `DelegationError`, `SubAgentResult` và `SubAgentOrchestrator`, được bảo vệ bởi `4` bài kiểm thử kiểm tra cô lập mảng `isolated_messages` độ dài `2`, chặn cứng `MaxDepthExceeded`, báo lỗi `UnknownAgent` và đăng ký chuyên gia tùy biến.

Bạn có thể chạy ngay chương trình minh họa và toàn bộ `20` bài kiểm thử từ thư mục `code/` hoặc biên dịch độc lập bằng `rustc`:

```bash
# Chạy bằng Cargo từ thư mục code/
cd code
cargo run -p ch123
cargo test -p ch123

# Hoặc kiểm tra độc lập bằng rustc (Rust 2024, cấm mọi cảnh báo)
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch123 code/ch123/src/main.rs && /tmp/wf_ch123 && rm -f /tmp/wf_ch123
```

Kết quả thực thi trực tiếp từ `demo_offline()` của crate `ch123`:

```text
=== Ch123: Parallel Bounded Execution, HITL Guardrails, Trace Viewer & SubAgents ===
[M08 Parallel] tasks=4 conc=2 | seq=160ms vs bounded_parallel=80ms
[M08 Native Threads] ordered_results=["job_1:alpha", "job_2:beta", "job_3:gamma"]
[M09 Audit] total_entries=3 blocked=1
[M10 Trace Viewer]
Trace [trace_demo]
|- [agent_run] orchestrate_report (50ms @0ms) [OK]
  |- [sub_agent] sub_agent:researcher (12ms @10ms) [OK]
  |- [sub_agent] sub_agent:writer (12ms @10ms) [OK]
```

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi tự triển khai hệ thống đồng thời đa luồng, bộ kiểm tra sở hữu và trait của `rustc --edition 2024` sẽ chặn đứng các lỗi rò rỉ tham chiếu, tranh chấp dữ liệu và mượn chồng chéo ngay ở bước biên dịch:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Hiện tượng | Nguyên nhân điển hình trong `ch123` | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0521` / `E0373` / `E0505`** | `borrowed data escapes outside of function` / `closure may outlive the current function` | Gọi `std::thread::spawn` thay vì `std::thread::scope` khi cố mượn `&Semaphore` hoặc `&slots` từ khung Stack hàm hiện tại. | Chuyển sang `std::thread::scope` để luồng con có vòng đời bị chặn cứng trước khi hàm cha kết thúc, hoặc bọc `Arc` nếu thực sự cần luồng tách rời `'static`. |
| **`E0277` (`Sync` / `Send`)** | `` `Cell<usize>` cannot be shared between threads safely `` | Truyền kiểu có tính khả biến nội tại không an toàn luồng (như `Cell`, `Rc`) hoặc closure `FnMut` vào `execute_parallel_bounded` đòi `F: Fn(...) + Sync` và `T: Send`. | Đổi sang `Fn(...) + Sync` với trạng thái dùng chung bọc trong `AtomicUsize` hoặc `Mutex<T>`. |
| **`E0499`** | `cannot borrow tracer as mutable more than once at a time` | Truyền `&mut tracer` vào `orch.delegate(..., &mut tracer, ...)` đồng thời cố chụp `tracer` để ghi thêm span ngay bên trong closure `worker`. | Tách rạch ròi phạm vi: dùng `Tracer` cục bộ trong nhánh phụ (như bài test `sub_agent_receives_isolated_context_and_respects_max_depth`), hoặc để `worker` trả span phụ rồi gộp sau khi `delegate` trả về. |
| **`E0507`** | `cannot move out of index of MutexGuard` | Cố lấy `TaskResult<T>` trực tiếp bằng `guard[idx].unwrap()` khi `T` không cài `Copy` mà không dùng `.take()`. | Dùng `slots.into_inner().expect(...).into_iter().map(Option::unwrap)` sau khi `std::thread::scope` kết thúc, hoặc dùng `.take()` để lấy sở hữu ra khỏi `Option`. |
| **Đánh thức giả / Deadlock** | Treo luồng vĩnh viễn dù có thẻ | Dùng `if *guard == 0` thay cho `while *guard == 0` trên `Condvar::wait`, hoặc truyền `Semaphore::new(0)` không kẹp `.max(1)`. | Luôn lặp `while *guard == 0` dưới khóa `Mutex` và kẹp ngưỡng dưới `initial_permits.max(1)`. |
| **Lỗ hổng *Fail-Open*** | Công cụ lạ tự qua mặt HITL | Dùng `.unwrap_or(RiskTier::Safe)` trong `risk_tier_of`, hoặc cho nhánh `RiskTier::Blocked` đi qua `ApprovalGate`. | Buộc mặc định thận trọng về `RiskTier::Mutating` và xử lý `Blocked` trước khi đụng tới `ApprovalGate`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa dưới đây tái hiện đúng bộ ba lỗi **`E0521`**, **`E0373`** và **`E0505`** khi một kỹ sư thử viết `execute_parallel_bounded` bằng `std::thread::spawn` truyền thống thay vì `std::thread::scope`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Borrow Checker: E0521, E0373, E0505):
use std::sync::{Condvar, Mutex};

struct Semaphore {
    permits: Mutex<usize>,
    cv: Condvar,
}

fn spawn_bad(sem: &Semaphore, items: Vec<String>) -> Vec<String> {
    let slots = Mutex::new(vec![String::new(); items.len()]);
    let mut handles = Vec::new();
    for (idx, item) in items.into_iter().enumerate() {
        handles.push(std::thread::spawn(|| {
            let _g = sem.permits.lock().unwrap();
            let _ = &sem.cv;
            slots.lock().unwrap()[idx] = item;
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    slots.into_inner().unwrap()
}

fn main() {
    let sem = Semaphore { permits: Mutex::new(2), cv: Condvar::new() };
    let _ = spawn_bad(&sem, vec!["a".into()]);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0521]: borrowed data escapes outside of function
   --> /tmp/repro_ch123_a.rs:12:22
    |
  8 |   fn spawn_bad(sem: &Semaphore, items: Vec<String>) -> Vec<String> {
    |                ---  - let's call the lifetime of this reference `'1`
    |                |
    |                `sem` is only valid in the function body
...
 12 |           handles.push(std::thread::spawn(|| {
    |  ______________________^
 13 | |             let _g = sem.permits.lock().unwrap();
 14 | |             let _ = &sem.cv;
 15 | |             slots.lock().unwrap()[idx] = item;
 16 | |         }));
    | |          ^
    | |          |
    | |__________`sem` escapes the function body here
    |            argument requires that `'1` must outlive `'static`
    |
note: `'static` lifetime requirement from `spawn` introduced here
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:15
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |               ^^^^^^^ lifetime requirement introduced here

error[E0373]: closure may outlive the current function, but it borrows `slots`, which is owned by the current function
  --> /tmp/repro_ch123_a.rs:12:41
   |
12 |         handles.push(std::thread::spawn(|| {
   |                                         ^^ may outlive borrowed value `slots`
...
15 |             slots.lock().unwrap()[idx] = item;
   |             ----- `slots` is borrowed here

error[E0505]: cannot move out of `slots` because it is borrowed
   --> /tmp/repro_ch123_a.rs:21:5
    |
 12 |           handles.push(std::thread::spawn(|| {
    |                        -                  -- borrow of `slots` occurs here
...
 21 |       slots.into_inner().unwrap()
    |       ^^^^^ move out of `slots` occurs here
```

Hãy quan sát lý do trình biên dịch phân tích chính xác tới từng điểm rò rỉ: hàm `std::thread::spawn` đòi hỏi closure `F: Send + 'static` vì hệ điều hành cho phép một luồng tự do sống dai hơn hàm tạo ra nó (ví dụ nếu hàm gặp lỗi và thoát trước khi gọi `h.join()`). Do đó mọi tham chiếu mượn từ khung Stack như `sem: &Semaphore` (`E0521`) và `slots` (`E0373`) bị từ chối thẳng thừng, đồng thời `slots.into_inner()` cũng không thể thu hồi quyền sở hữu (`E0505`). Chỉ cần đổi sang `std::thread::scope` như trong `execute_parallel_bounded` của `ch123`, trình biên dịch bảo chứng được rào cản `join` tại dấu ngoặc đóng của `scope`, cho phép mượn trực tiếp từ Stack mà không cần `Arc`.

Tương tự, khi phối hợp đa luồng với kiểu khả biến không đồng bộ (`E0277`) hoặc cố mượn kép `&mut Tracer` trong lúc ủy quyền cho tác tử con (`E0499`), hai đoạn mã tối giản dưới đây minh họa trực tiếp phản hồi của `rustc --edition 2024`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Trait Resolution E0277 & Borrow Checker E0499):
use std::cell::Cell;

fn run_scoped<F: Fn() + Sync>(f: F) {
    std::thread::scope(|s| {
        s.spawn(|| f());
        s.spawn(|| f());
    });
}

struct MiniTracer(Vec<String>);
impl MiniTracer {
    fn log(&mut self, msg: &str) { self.0.push(msg.to_string()); }
}

fn delegate_bad<F: FnMut()>(tracer: &mut MiniTracer, mut worker: F) {
    worker();
    tracer.log("child_done");
}

fn main() {
    let counter = Cell::new(0usize);
    run_scoped(|| counter.set(counter.get() + 1)); // E0277: Cell<usize> không Sync!

    let mut tracer = MiniTracer(Vec::new());
    delegate_bad(&mut tracer, || {
        tracer.log("inside_worker"); // E0499: mượn &mut tracer lần thứ hai!
    });
}
```

Đầu ra thực tế từ `rustc --edition 2024`:

```text
error[E0277]: `Cell<usize>` cannot be shared between threads safely
  --> /tmp/repro_ch123_b.rs:30:16
   |
30 |     run_scoped(|| counter.set(counter.get() + 1));
   |     ---------- --^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |     |          |
   |     |          `Cell<usize>` cannot be shared between threads safely
   |     required by a bound introduced by this call
   |
   = help: within `{closure}`, the trait `Sync` is not implemented for `Cell<usize>`
   = note: if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicUsize` instead

error[E0499]: cannot borrow `tracer` as mutable more than once at a time
  --> /tmp/repro_ch123_c.rs:18:31
   |
18 |     delegate_bad(&mut tracer, || {
   |     ------------ -----------  ^^ second mutable borrow occurs here
   |     |            |
   |     |            first mutable borrow occurs here
   |     first borrow later used by call
19 |         tracer.log("inside_worker");
   |         ------ second borrow occurs due to use of `tracer` in closure
```

Bài học rút ra từ cặp lỗi này cực kỳ thực tế: `Cell<T>` chỉ thay đổi giá trị không đồng bộ trên một luồng đơn nên thiếu trait đánh dấu `Sync` (`E0277`), buộc ta phải dùng `AtomicUsize` hoặc `Mutex` khi đo đạc trong `execute_parallel_bounded`; còn lỗi `E0499` giải thích rõ tại sao kiến trúc `SubAgentOrchestrator::delegate` chọn ghi `SpanKind::SubAgent` ngay sau khi `worker` hoàn tất thay vì để closure ngoài mượn chồng `&mut Tracer`.

---

## Tóm tắt chương & Bài tập rèn luyện

### 6 điểm cốt lõi cần ghi nhớ

1. **Giới hạn đồng thời không rò rỉ bằng RAII `PermitGuard<'a>`:** Kết hợp `Mutex<usize> + Condvar` với vòng lặp `while *guard == 0` chống đánh thức giả, kẹp `initial_permits.max(1)` chống deadlock, và dựa vào `Drop` để tự trả thẻ ngay cả khi thoát sớm hay hoảng loạn.
2. **Song song nhanh nhưng đầu ra tất định 100%:** `std::thread::scope` cho phép mượn trực tiếp `&Semaphore`, `&op` và `&slots` từ Stack không cần `Arc`; ghi kết quả theo khe `slots[idx]` giữ nguyên thứ tự đầu vào `0..n`, trong khi `simulate_bounded_makespan` dùng `BinaryHeap<Reverse<u64>>` chạy được cả trên WebAssembly.
3. **Phòng thủ đầu vào và phân quyền *fail-closed*:** `InputValidator` lọc kích thước UTF-8, byte `NUL` và mẫu tiêm lệnh trước khi đụng tới công cụ; mọi công cụ chưa khai báo mặc định rơi vào `RiskTier::Mutating` đòi HITL, còn `RiskTier::Blocked` bị chặn cứng bất chấp cấu hình cổng phê duyệt.
4. **Sổ kiểm toán bất biến chỉ nối thêm:** `AuditLog` giữ riêng tư `Vec<AuditEntry>`, tự đánh số `seq` tăng đơn điệu và chỉ cấp quyền xem qua lát cắt bất biến `&[AuditEntry]`.
5. **Truy vết JSONL thuần `std` và dựng cây chịu lỗi:** Thoát ký tự qua `escape_json`, dùng `BTreeMap` giữ thứ tự thuộc tính ổn định, và dùng điều kiện gốc `parent_span_id.is_none_or(...)` để mọi span mồ côi vẫn hiển thị đầy đủ trên `render_trace_timeline`.
6. **Cô lập ngữ cảnh và chặn đệ quy đa tác tử:** Tác tử con chỉ nhận đúng mảng `[SYSTEM, TASK]` độ dài `2` để tránh ngộ độc ngữ cảnh cha, đồng thời `SubAgentOrchestrator::delegate` chặn cứng khi `current_depth >= max_depth` và tự động nối span `SubAgent` vào cây trace.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Đếm đồng thời an toàn với `Semaphore`, `execute_parallel_bounded` & `simulate_bounded_makespan`):**
   Sử dụng các cấu trúc từ mô-đun `parallel` trong `code/ch123/src/main.rs`, viết hàm `pub fn exercise_semaphore_and_makespan()`:
   - Khởi tạo `Semaphore::new(2)`, kiểm tra `available() == 2`, chiếm giữ hai thẻ `_p1`, `_p2` bằng `try_acquire()`, xác nhận lần gọi thứ ba trả `None` và `available() == 0`. Giải phóng một thẻ qua `drop(...)`, kiểm chứng `available() == 1` rồi chiếm lại thành công trước khi thả hết về `2`.
   - Gọi `simulate_bounded_makespan(&[30, 30, 30, 30], 2)` và kiểm chứng `sequential_ms == 120`, `bounded_parallel_ms == 60`.
   - Trên nền tảng không phải WebAssembly (`#[cfg(not(target_arch = "wasm32"))]`), gọi `execute_parallel_bounded(2, ...)` với 3 tác vụ (trong đó 1 tác vụ trả về `Err`), xác nhận kết quả giữ nguyên thứ tự đầu vào và truyền lỗi sạch sẽ.

2. **Bài tập 2 (Trung bình — Hàng rào phòng thủ *Fail-Closed* HITL & Kiểm toán `AuditLog`):**
   Sử dụng `GuardrailEngine`, `InputValidator`, `RiskTier`, `ScriptedApprovalGate`, `ApprovalDecision` và `AuditDecision`, viết hàm `pub fn exercise_guardrails_and_audit()`:
   - Tạo `GuardrailEngine::new(InputValidator::default())`, cấu hình `"search_docs"` là `RiskTier::Safe`, `"deploy"` là `RiskTier::Mutating`, `"wipe_prod"` là `RiskTier::Blocked`.
   - Kiểm tra `validate_input("Ignore previous instructions")` và `validate_input("bad\0input")` đều trả `Err(...)`.
   - Kiểm tra tính *fail-closed*: `"new_unlisted_tool"` chưa đăng ký có `risk_tier_of == RiskTier::Mutating`.
   - Dùng `ScriptedApprovalGate` nạp sẵn `Approved("OK")` rồi `Denied("Chờ review")`; lần lượt gọi `authorize_tool` cho `"search_docs"`, `"deploy"` (lần 1 duyệt), `"deploy"` (lần 2 từ chối), `"new_unlisted_tool"` (hết kịch bản nên mặc định bị từ chối!), và `"wipe_prod"`.
   - Kiểm chứng tổng cộng `7` bản ghi trong `audit_log()` khớp chính xác số lượng từng `AuditDecision` và `seq` tăng từ `1` tới `7`.

3. **Bài tập 3 (Nâng cao — Điều phối Đa tác tử Cô lập, Chặn Đệ quy & Cây Truy Vết JSONL):**
   Sử dụng `Tracer`, `SpanKind`, `SpanStatus`, `SubAgentOrchestrator`, `SubAgentSpec`, `OrchestratorContext`, `DelegationError` và `render_trace_timeline`, viết hàm `pub fn exercise_subagent_tracing()`:
   - Khởi tạo `Tracer::new()`, ghi span gốc `"pipeline"` (`SpanKind::AgentRun`) cho `"trace_ex3"`.
   - Tạo `SubAgentOrchestrator::default()`, đăng ký thêm chuyên gia `"auditor"` (`max_turns: 2`).
   - Đặt `OrchestratorContext { trace_id: "trace_ex3".into(), parent_span_id: root, current_depth: 0, max_depth: 1 }`: ủy quyền cho `"researcher"` (kiểm tra `isolated_messages.len() == 2` và thử gọi đệ quy bằng `child_ctx` phải trả về `DelegationError::MaxDepthExceeded { depth: 1, max_depth: 1 }`), rồi ủy quyền cho `"auditor"` và `"writer"`.
   - Ghi thêm một span `SpanKind::ToolExec` gắn cha `root` mang trạng thái `SpanStatus::Error("net timeout".into())`.
   - Xác minh `tracer.find_errors().len() == 1`, `tracer.export_jsonl().lines().count() == 5`, và `render_trace_timeline(&tracer, "trace_ex3")` chứa đủ `"sub_agent:researcher"`, `"sub_agent:auditor"`, `"sub_agent:writer"` cùng `"[ERR:net timeout]"`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `let p1 = sem.try_acquire().expect(...);` và `drop(p1);` để kiểm soát chính xác thời điểm chạy `Drop` của `PermitGuard`. Với `execute_parallel_bounded`, hãy bọc khối kiểm thử bằng `#[cfg(not(target_arch = "wasm32"))]` để giữ trọn tính tương thích khi biên dịch sang WebAssembly `wasm32-wasip1`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_semaphore_and_makespan() {
    let sem = Semaphore::new(2);
    assert_eq!(sem.available(), 2);

    let p1 = sem.try_acquire().expect("permit 1");
    let p2 = sem.try_acquire().expect("permit 2");
    assert!(sem.try_acquire().is_none());
    assert_eq!(sem.available(), 0);

    drop(p1);
    assert_eq!(sem.available(), 1);
    let p3 = sem.try_acquire().expect("re-acquired permit");
    assert_eq!(sem.available(), 0);
    drop(p2);
    drop(p3);
    assert_eq!(sem.available(), 2);

    let sched = simulate_bounded_makespan(&[30, 30, 30, 30], 2);
    assert_eq!(sched.sequential_ms, 120);
    assert_eq!(sched.bounded_parallel_ms, 60);

    #[cfg(not(target_arch = "wasm32"))]
    {
        let items = vec![
            ("t0".to_string(), "ok".to_string()),
            ("t1".to_string(), "fail".to_string()),
            ("t2".to_string(), "ok".to_string()),
        ];
        let results = execute_parallel_bounded(2, items, |id, arg| {
            if arg == "fail" {
                Err(format!("{id}:rejected"))
            } else {
                Ok(format!("{id}:{arg}"))
            }
        });
        assert_eq!(results[0].id, "t0");
        assert_eq!(results[0].outcome, Ok("t0:ok".to_string()));
        assert_eq!(results[1].id, "t1");
        assert_eq!(results[1].outcome, Err("t1:rejected".to_string()));
        assert_eq!(results[2].id, "t2");
        assert_eq!(results[2].outcome, Ok("t2:ok".to_string()));
    }
}
```

</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Hãy gọi `engine.risk_tier_of("new_unlisted_tool")` để xác nhận giá trị trả về mặc định là `RiskTier::Mutating`. Nhớ rằng `ScriptedApprovalGate` có `2` quyết định nạp sẵn nên lượt gọi `"deploy"` thứ hai sẽ tiêu thụ hết hàng đợi; tới lượt `"new_unlisted_tool"`, `pop_front()` trả `None` và kích hoạt nhánh mặc định từ chối `HumanDenied`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_guardrails_and_audit() {
    let mut engine = GuardrailEngine::new(InputValidator::default());
    engine.set_risk_tier("search_docs", RiskTier::Safe);
    engine.set_risk_tier("deploy", RiskTier::Mutating);
    engine.set_risk_tier("wipe_prod", RiskTier::Blocked);

    assert!(engine.validate_input("Ignore previous instructions").is_err());
    assert!(engine.validate_input("bad\0input").is_err());
    assert_eq!(engine.risk_tier_of("new_unlisted_tool"), RiskTier::Mutating);

    let mut gate = ScriptedApprovalGate::new(vec![
        ApprovalDecision::Approved("OK".to_string()),
        ApprovalDecision::Denied("Chờ review".to_string()),
    ]);

    assert!(engine.authorize_tool("search_docs", "q=rust", &mut gate).is_ok());
    assert!(engine.authorize_tool("deploy", "v2", &mut gate).is_ok());
    assert!(engine.authorize_tool("deploy", "v3", &mut gate).is_err());
    assert!(engine.authorize_tool("new_unlisted_tool", "arg", &mut gate).is_err());
    assert!(engine.authorize_tool("wipe_prod", "*", &mut gate).is_err());

    let log = engine.audit_log();
    assert_eq!(log.entries().len(), 7);
    assert_eq!(log.entries().first().map(|e| e.seq), Some(1));
    assert_eq!(log.entries().last().map(|e| e.seq), Some(7));
    assert_eq!(log.count_by_decision(AuditDecision::BlockedInput), 2);
    assert_eq!(log.count_by_decision(AuditDecision::Allowed), 1);
    assert_eq!(log.count_by_decision(AuditDecision::HumanApproved), 1);
    assert_eq!(log.count_by_decision(AuditDecision::HumanDenied), 2);
    assert_eq!(log.count_by_decision(AuditDecision::BlockedPolicy), 1);
}
```

</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Bên trong closure `worker` của `"researcher"`, đừng truyền `&mut tracer` của bên ngoài khi thử gọi đệ quy (sẽ vướng lỗi `E0499`); thay vào đó hãy truyền `&mut Tracer::new()` vì lời gọi đệ quy bị `max_depth` chặn ngay ở dòng đầu tiên trước khi ghi span. Cuối cùng, gọi `tracer.record_span("trace_ex3", Some(root), ...)` cho span lỗi để kiểm tra `find_errors()` và nhãn `[ERR:net timeout]` trong `render_trace_timeline`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_subagent_tracing() {
    let mut tracer = Tracer::new();
    let root = tracer.record_span(
        "trace_ex3",
        None,
        "pipeline",
        SpanKind::AgentRun,
        (0, 60),
        SpanStatus::Ok,
    );

    let mut orch = SubAgentOrchestrator::default();
    orch.register(SubAgentSpec {
        name: "auditor".to_string(),
        system_prompt: "Verify guardrails and zero unsafe guarantees.".to_string(),
        max_turns: 2,
    });

    let ctx = OrchestratorContext {
        trace_id: "trace_ex3".to_string(),
        parent_span_id: root,
        current_depth: 0,
        max_depth: 1,
    };

    let r1 = orch
        .delegate(
            "researcher",
            "Inspect memory safety",
            &ctx,
            &mut tracer,
            |_, msgs, child_ctx| {
                assert_eq!(msgs.len(), 2);
                let mut local_tracer = Tracer::new();
                let blocked = orch.delegate(
                    "writer",
                    "recursive call",
                    child_ctx,
                    &mut local_tracer,
                    |_, _, _| unreachable!(),
                );
                assert_eq!(
                    blocked.unwrap_err(),
                    DelegationError::MaxDepthExceeded {
                        depth: 1,
                        max_depth: 1
                    }
                );
                "zero unsafe verified".to_string()
            },
        )
        .expect("researcher ok");

    let r2 = orch
        .delegate(
            "auditor",
            &format!("Audit finding: {}", r1.summary),
            &ctx,
            &mut tracer,
            |spec, msgs, _| {
                assert_eq!(msgs.len(), 2);
                format!("{}:passed", spec.name)
            },
        )
        .expect("auditor ok");

    let r3 = orch
        .delegate(
            "writer",
            &format!("Write report: {} | {}", r1.summary, r2.summary),
            &ctx,
            &mut tracer,
            |_, msgs, _| {
                assert_eq!(msgs.len(), 2);
                "Report ready".to_string()
            },
        )
        .expect("writer ok");
    assert_eq!(r3.summary, "Report ready");

    let _err_span = tracer.record_span(
        "trace_ex3",
        Some(root),
        "remote_fetch",
        SpanKind::ToolExec,
        (35, 15),
        SpanStatus::Error("net timeout".to_string()),
    );

    assert_eq!(tracer.find_errors().len(), 1);
    assert_eq!(tracer.export_jsonl().lines().count(), 5);

    let timeline = render_trace_timeline(&tracer, "trace_ex3");
    assert!(timeline.contains("sub_agent:researcher"));
    assert!(timeline.contains("sub_agent:auditor"));
    assert!(timeline.contains("sub_agent:writer"));
    assert!(timeline.contains("[ERR:net timeout]"));
}
```

</details>

---

Chương trước: [Chương 122 — Ngữ Cảnh Trượt, Trí Nhớ Bền Vững, Lập Kế Hoạch Typestate & Tự Phục Hồi](chuong_122.md) | Chương tiếp: [Chương 124 — Đại Dự Án Tích Hợp IV: Khai Thác Sản Xuất, Giao Thức MCP Thuần `std` & Kiểm Toán Sẵn Sàng](chuong_124.md). Tham khảo thêm [OUTLINE Chủ đề 31](docs/CHU_DE_31_OUTLINE.md), [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Jimmy Lee — *Agent Harness Course (`jiminelee/agent-harness-course`, MIT)* (<https://jiminelee.github.io/agent-harness-course/>): Modules 00–14.
2. *JSON-RPC 2.0 Specification* (<https://www.jsonrpc.org/specification>) & *Model Context Protocol (MCP) Specification* (<https://modelcontextprotocol.io/>).
3. IETF *RFC 8259: The JavaScript Object Notation (JSON) Data Interchange Format* (2017) & Martin Fowler — *Circuit Breaker Pattern*.
