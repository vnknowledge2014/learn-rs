# Chương 123: Thực Thi Song Song Giới Hạn, Hàng Rào An Toàn HITL, Truy Vết Observability & Đa Tác Tử (Parallel Bounded Execution, Safety Guardrails, Tracing & Sub-Agents)

> **Chuyển thể sạch hoàn toàn sang Rust 2024 thuần `std` (0 crate ngoài)** từ **Modules 08–11** của khóa học [Agent Harness Course (`jiminelee/agent-harness-course`, MIT)](https://jiminelee.github.io/agent-harness-course/). Chương này triển khai `Semaphore` từ `Mutex + Condvar` kèm RAII guard, hàng rào phân tầng rủi ro với Human-in-the-Loop (HITL), bộ ghi trace JSONL + trình xem dòng thời gian ASCII, và bộ điều phối đa tác tử cô lập ngữ cảnh — tất cả tương thích `wasm32-wasip1`.

Khi một tác tử biết tự lập kế hoạch và tự phục hồi lỗi (Chương 122), bước tiếp theo để đưa nó vào môi trường doanh nghiệp là giải quyết bốn bài toán vận hành thực tế:
1. **Hiệu năng đồng thời có kiểm soát (M08):** Gọi nhiều công cụ cùng lúc mà không làm sập API vì quá tải luồng/kết nối.
2. **An toàn vận hành & HITL (M09):** Không phải công cụ nào cũng bình đẳng — đọc file khác hoàn toàn xóa dữ liệu hay triển khai production.
3. **Khả năng quan sát & gỡ lỗi (M10):** Khi chuỗi tác tử rẽ nhánh sai, ta cần nhật ký span cha-con chuẩn JSONL để tái dựng chính xác diễn biến.
4. **Phân vai đa tác tử (M11):** Tách việc thu thập dữ liệu (`researcher`) khỏi việc viết báo cáo (`writer`) mà **không làm bẩn ngữ cảnh** của nhau và không để xảy ra đệ quy vô hạn.

---

## Mục tiêu chương

- Tự tay xây dựng `Semaphore` thuần `std` bằng `Mutex<usize> + Condvar` và mẫu RAII `PermitGuard` tự trả thẻ ngay cả khi có lỗi sớm.
- Triển khai `execute_parallel_bounded` giữ **nguyên thứ tự đầu vào** đồng thời khống chế trần đồng thời `<= concurrency` trên native (`std::thread::scope`) và mô phỏng lịch tối ưu `simulate_bounded_makespan` chạy được trên cả WASM.
- Thiết kế `GuardrailEngine` gồm `InputValidator` chống prompt injection, 3 tầng rủi ro (`Safe`, `Mutating`, `Blocked`), trait `ApprovalGate` (HITL), và `AuditLog` ghi chép toàn bộ quyết định.
- Xây dựng `Tracer` xuất JSONL phân cấp (`trace_id`, `span_id`, `parent_span_id`) kèm `render_trace_timeline` trực quan hóa ASCII.
- Cài đặt `SubAgentOrchestrator` bảo đảm mỗi sub-agent nhận ngữ cảnh cô lập hoàn toàn và bị chặn cứng tại `max_depth`.

---

## 1. Kiến Trúc Tác Tử Đã Lên Đời: Song Song, Có Phanh & Có Đèn Soi

```
  User Prompt ──▶ InputValidator ──(BlockedInput -> AuditLog)
                       │ Valid
                       ▼
              Plan / Dispatch ──▶ GuardrailEngine::authorize_tool
                       │             ├── Safe     -> Allowed
                       │             ├── Mutating -> ApprovalGate (HITL)
                       │             └── Blocked  -> BlockedPolicy
                       ▼
       Bounded Parallelism (Semaphore <= K permits)
                       │
         ┌─────────────┴─────────────┐
         ▼                           ▼
  SubAgent("researcher")      SubAgent("writer")
  [Ngữ cảnh cô lập + max_depth]
         │                           │
         └─────────────┬─────────────┘
                       ▼
            Tracer (JSONL + ASCII Timeline)
```

| Module gốc (`agent-harness-course`) | Thành phần Rust 2024 (`ch123`) | Bất biến cốt lõi |
|---|---|---|
| `module08_parallel_execution.py` | `Semaphore`, `PermitGuard`, `simulate_bounded_makespan`, `execute_parallel_bounded` | Trả thẻ khi `Drop`; kết quả trả về đúng thứ tự `0..n` bất kể luồng nào xong trước |
| `module09_guardrails.py` | `InputValidator`, `RiskTier`, `ApprovalGate`, `GuardrailEngine`, `AuditLog` | Công cụ chưa khai báo mặc định là `Mutating` (bắt buộc hỏi người), không tự ý nâng thành `Safe` |
| `module10_observability.py` | `Tracer`, `SpanEvent`, `export_jsonl`, `render_trace_timeline` | Mọi lỗi span (`SpanStatus::Error`) đều truy vấn nhanh và hiển thị rõ trên cây timeline |
| `module11_multi_agent.py` | `SubAgentOrchestrator`, `OrchestratorContext`, `DelegationError` | Sub-agent chỉ nhận `[system_prompt, delegated_task]` và bị chặn nếu `current_depth >= max_depth` |

---

## 2. `Semaphore` Từ `Mutex + Condvar` & Thuật Toán Lịch Giới Hạn (`M08`)

Trong Python, `asyncio.Semaphore` bảo vệ số lượng coroutine gọi đồng thời. Khi xuống Rust thuần `std` (không kéo `tokio`), một **Semaphore đếm kinh điển** chỉ cần chưa tới 40 dòng dùng `Mutex<usize>` và `Condvar` kết hợp **RAII (`Drop`)**:

```rust,ignore
pub struct PermitGuard<'a> {
    sem: &'a Semaphore,
}

impl Drop for PermitGuard<'_> {
    fn drop(&mut self) {
        let mut guard = self.sem.permits.lock().expect("semaphore lock poisoned");
        *guard += 1;
        self.sem.cv.notify_one();
    }
}
```

Điểm sáng của mẫu `PermitGuard` so với `acquire() / release()` thủ công: bất kể hàm công cụ trả về `Ok`, `Err`, hay hoảng loạn (`panic`), Rust **tự động thực thi `drop(_permit)` khi rời scope**, hoàn trả vé ngay cho luồng đang chờ nên **không bao giờ rò rỉ semaphore**.

Ngoài ra, trong `execute_parallel_bounded`, các luồng con trong `std::thread::scope` không đẩy kết quả vào `Vec` chung theo thứ tự ai xong trước (gây xáo trộn), mà ghi vào **đúng khe `slots[idx]` theo chỉ số gốc**. Vì vậy dữ liệu trả về vừa chạy song song nhanh hơn vừa giữ thứ tự tất định 100%.

---

## 3. Hàng Rào Bảo Vệ, Phê Duyệt HITL & `AuditLog` (`M09`)

Hệ thống `GuardrailEngine` chia lớp phòng thủ làm hai trạm:
1. **Trạm đầu vào (`InputValidator`):** Kiểm tra độ dài `max_bytes`, từ chối byte `NUL` (`\0`) và các mẫu chuỗi tấn công kinh điển như `"ignore previous instructions"`, `"bypass guardrails"`, `"rm -rf /"`, `"drop table"`. Mọi yêu cầu bị từ chối đều ghi `AuditDecision::BlockedInput` vào `AuditLog`.
2. **Trạm phân quyền công cụ (`RiskTier` + `ApprovalGate`):**
   - `RiskTier::Safe`: Cho phép thực thi ngay (`Allowed`).
   - `RiskTier::Blocked`: Từ chối tuyệt đối mọi cấu hình (`BlockedPolicy`).
   - `RiskTier::Mutating`: Gọi tới trait `ApprovalGate::request_approval`. Trên production, trait này kết nối UI xác nhận của người vận hành (Human-in-the-Loop); trong kiểm thử tự động, ta bơm `ScriptedApprovalGate` hoặc `PolicyDenyAllGate`.

**Nguyên tắc mặc định thận trọng (Fail-Closed):** Nếu gọi một công cụ chưa từng cấu hình trong bảng phân loại `tiers`, `risk_tier_of()` trả về `RiskTier::Mutating` thay vì `Safe`.

---

## 4. Truy Vết Phân Cấp JSONL & Trực Quan Hóa Timeline (`M10`)

Khi tác tử thất bại ở bước thứ 9 trong một chuỗi đa tác tử, nhật ký `println!` rời rạc gần như vô dụng. `Tracer` lưu từng sự kiện dưới dạng `SpanEvent` mang:
- `trace_id`: định danh chung cho cả phiên chạy.
- `span_id` và `parent_span_id`: tạo thành cây cha → con (ví dụ `agent_run` → `sub_agent:researcher` → `tool_exec`).
- `start_ms`, `duration_ms` và `status` (`Ok` hoặc `Error(String)`).

Chỉ với hai phương thức:
- `export_jsonl()` xuất định dạng JSON Lines gọn nhẹ sẵn sàng nạp vào trình phân tích ngoài.
- `render_trace_timeline(&tracer, trace_id)` dựng cây thụt đầu dòng ASCII ngay trong terminal, tô rõ điểm tắc nghẽn và nhánh phát sinh lỗi `[ERR:...]`.

---

## 5. Đa Tác Tử Cô Lập Ngữ Cảnh & Chống Đệ Quy (`M11`)

Vì sao mô hình **Sub-Agent-as-Tool** (`researcher` -> `writer`) hiệu quả hơn nhồi tất cả vào một agent khổng lồ?
1. **Cô lập ngữ cảnh (Context Isolation):** Tác tử con (`SubAgentSpec`) chỉ nhìn thấy mảng `[system_prompt riêng của chuyên gia, nhiệm vụ được ủy quyền]`. Toàn bộ lịch sử nháp dài dòng của tác tử cha không lọt vào cửa sổ token của tác tử con.
2. **Chống bùng nổ đệ quy:** Nếu tác tử A ủy quyền cho B, B lại gọi C vượt quá `max_depth`, `SubAgentOrchestrator::delegate` chặn cứng và trả `Err(DelegationError::MaxDepthExceeded { depth, max_depth })`.
3. **Liên kết quan sát:** Mỗi lượt ủy quyền tự động ghi một span `SpanKind::SubAgent` nối về `parent_span_id` trong `Tracer`.

---

## 6. Chạy Demo & Kiểm Thử `ch123`

```bash
cd code
cargo run -p ch123
cargo test -p ch123
```

---

## 7. Bài Tập Thực Hành

### Bài 1 — Đếm Đồng Thời An Toàn Với `Semaphore` & So Sánh Makespan

Viết hàm `pub fn exercise_semaphore_and_makespan()`:
1. Khởi tạo `Semaphore::new(2)`, chiếm giữ 2 thẻ `_p1`, `_p2` bằng `try_acquire()` và xác nhận lần gọi thứ 3 trả về `None` và `available() == 0`. Đưa `_p1` ra khỏi scope (hoặc `drop(_p1)`) và xác minh `available() == 1` rồi chiếm lại thành công.
2. Gọi `simulate_bounded_makespan(&[30, 30, 30, 30], 2)`, xác minh `sequential_ms == 120` và `bounded_parallel_ms == 60`.

<details><summary>Gợi ý</summary>

Dùng khối `{ let _p1 = sem.try_acquire().unwrap(); ... }` để kiểm nghiệm tự động giải phóng thẻ qua `Drop`.

</details>

<details><summary>Lời giải</summary>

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
}
```

</details>

---

### Bài 2 — Hàng Rào Phân Quyền HITL & Kiểm Toán `AuditLog`

Viết hàm `pub fn exercise_guardrails_and_audit()`:
1. Tạo `GuardrailEngine::new(InputValidator::default())`, cấu hình `"search_docs"` là `RiskTier::Safe`, `"deploy"` là `RiskTier::Mutating`, `"wipe_prod"` là `RiskTier::Blocked`.
2. Kiểm tra `validate_input("Ignore previous instructions")` phải trả `Err(...)`.
3. Tạo `ScriptedApprovalGate` trả `Approved("OK")` rồi `Denied("Chờ review")`. Thực thi liên tiếp `authorize_tool` trên `"search_docs"`, `"deploy"` (lần 1 được duyệt), `"deploy"` (lần 2 bị từ chối), và `"wipe_prod"`.
4. Kiểm chứng `audit_log().entries().len() == 5` (1 input bị chặn + 4 lệnh tool) và đếm đúng từng loại `AuditDecision`.

<details><summary>Gợi ý</summary>

`audit_log().count_by_decision(...)` giúp đếm nhanh số bản ghi theo biến thể của `AuditDecision`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_guardrails_and_audit() {
    let mut engine = GuardrailEngine::new(InputValidator::default());
    engine.set_risk_tier("search_docs", RiskTier::Safe);
    engine.set_risk_tier("deploy", RiskTier::Mutating);
    engine.set_risk_tier("wipe_prod", RiskTier::Blocked);

    assert!(engine.validate_input("Ignore previous instructions").is_err());

    let mut gate = ScriptedApprovalGate::new(vec![
        ApprovalDecision::Approved("OK".to_string()),
        ApprovalDecision::Denied("Chờ review".to_string()),
    ]);

    assert!(engine.authorize_tool("search_docs", "q=rust", &mut gate).is_ok());
    assert!(engine.authorize_tool("deploy", "v2", &mut gate).is_ok());
    assert!(engine.authorize_tool("deploy", "v3", &mut gate).is_err());
    assert!(engine.authorize_tool("wipe_prod", "*", &mut gate).is_err());

    let log = engine.audit_log();
    assert_eq!(log.entries().len(), 5);
    assert_eq!(log.count_by_decision(AuditDecision::BlockedInput), 1);
    assert_eq!(log.count_by_decision(AuditDecision::Allowed), 1);
    assert_eq!(log.count_by_decision(AuditDecision::HumanApproved), 1);
    assert_eq!(log.count_by_decision(AuditDecision::HumanDenied), 1);
    assert_eq!(log.count_by_decision(AuditDecision::BlockedPolicy), 1);
}
```

</details>

---

### Bài 3 — Dây Chuyền Đa Tác Tử & Trình Xem Trace Timeline

Viết hàm `pub fn exercise_subagent_tracing()`:
1. Khởi tạo `Tracer::new()` và ghi span gốc `"pipeline"` (`SpanKind::AgentRun`).
2. Dùng `SubAgentOrchestrator::default()` với `max_depth: 2` ủy quyền lần lượt cho `"researcher"` (kiểm tra mảng `isolated_messages` chỉ có độ dài 2) rồi ủy quyền cho `"writer"` tóm tắt kết quả.
3. Gọi `render_trace_timeline(&tracer, "trace_ex3")` và xác nhận chuỗi kết quả chứa cả `"sub_agent:researcher"` lẫn `"sub_agent:writer"`, đồng thời `tracer.export_jsonl()` có đúng 3 dòng.

<details><summary>Gợi ý</summary>

Dùng `OrchestratorContext { trace_id: "trace_ex3".to_string(), parent_span_id: root, current_depth: 0, max_depth: 2 }`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_subagent_tracing() {
    let mut tracer = Tracer::new();
    let root = tracer.record_span(
        "trace_ex3",
        None,
        "pipeline",
        SpanKind::AgentRun,
        (0, 40),
        SpanStatus::Ok,
    );
    let orch = SubAgentOrchestrator::default();
    let ctx = OrchestratorContext {
        trace_id: "trace_ex3".to_string(),
        parent_span_id: root,
        current_depth: 0,
        max_depth: 2,
    };

    let r1 = orch
        .delegate(
            "researcher",
            "Inspect memory safety",
            &ctx,
            &mut tracer,
            |_, msgs, _| {
                assert_eq!(msgs.len(), 2);
                "zero unsafe verified".to_string()
            },
        )
        .expect("researcher ok");

    let r2 = orch
        .delegate(
            "writer",
            &format!("Write report: {}", r1.summary),
            &ctx,
            &mut tracer,
            |_, msgs, _| {
                assert_eq!(msgs.len(), 2);
                "Report ready".to_string()
            },
        )
        .expect("writer ok");
    assert_eq!(r2.summary, "Report ready");

    let timeline = render_trace_timeline(&tracer, "trace_ex3");
    assert!(timeline.contains("sub_agent:researcher"));
    assert!(timeline.contains("sub_agent:writer"));
    assert_eq!(tracer.export_jsonl().lines().count(), 3);
}
```

</details>

---

Chương trước: [Chương 122 — Ngữ Cảnh Trượt, Trí Nhớ Bền Vững, Lập Kế Hoạch Typestate & Tự Phục Hồi](chuong_122.md) | Chương tiếp: [Chương 124 — Đại Dự Án Tích Hợp IV: Khai Thác Sản Xuất, Giao Thức MCP Thuần `std` & Kiểm Toán Sẵn Sàng](chuong_124.md). Tham khảo thêm [OUTLINE Chủ đề 31](docs/CHU_DE_31_OUTLINE.md), [ROADMAP](ROADMAP.md) và [Bảng thuật ngữ](GLOSSARY.md).
