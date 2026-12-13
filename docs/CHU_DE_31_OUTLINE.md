# Chủ đề 31: Tác Tử Trí Tuệ Nhân Tạo Thực Chiến Bằng Rust Thuần `std` — Từ Vòng Lặp Đầu Tiên Tới Khai Thác Sản Xuất (Chuyển thể từ `jiminelee/agent-harness-course`, Modules 00–14)

- **Trạng thái:** Đang triển khai (`ch121`–`ch124`)
- **Phạm vi chương:** `chuong_121.md` → `chuong_124.md` (Phần III — Chuyên sâu, ngay sau `chuong_120.md`)
- **Ngôn ngữ & Công cụ:** Rust 2024 edition, **100% thuần `std` (0 crate ngoài)**, `#![forbid(unsafe_code)]`, tương thích đầy đủ cả native (`TcpStream`, `std::thread::spawn`, file I/O) lẫn `wasm32-wasip1` trên Web Lab (`#[cfg(not(target_arch = "wasm32"))]`)

---

## 1. Bất biến Thiết kế Clean-Room & Tính Chính Xác Kỹ Thuật

1. **Tất định ngoại tuyến (Offline Deterministic by Default):** Mọi lệnh `cargo run -p ch12N` và `cargo test` đều chạy ngay lập tức không cần Ollama hay internet thông qua `MockLlmProvider` / in-memory fixture. Trên native target, `ch121` hỗ trợ thêm cờ `--ollama` gọi trực tiếp `http://127.0.0.1:11434/v1/chat/completions` bằng `std::net::TcpStream` + trình phân tích HTTP/1.1 & JSON RFC-8259 tự viết.
2. **An toàn kiểu tĩnh thay kiểm tra động Python:** Thay cho chuỗi dict/f-string dễ vỡ ở runtime của Python, bản Rust áp dụng `enum JsonValue`, `Result<T, E>` phân loại lỗi rõ ràng, Typestate `PlanSession<Draft | Executing | Done>`, RAII permit trên `Semaphore`, và `MicroUsd(u64)` tính toán chi phí bằng số nguyên (1 USD = 1.000.000 micro-USD) để triệt tiêu sai số dấu phẩy động IEEE-754.
3. **Cô lập WASM (`wasm32-wasip1`):** Mọi lời gọi mạng (`TcpStream`), luồng OS (`std::thread::spawn`), và đường dẫn đĩa ngoài sandbox đều nằm sau `#[cfg(not(target_arch = "wasm32"))]` để toàn bộ mã nguồn biên dịch và chạy trực tiếp trên trình biên dịch `rustc.wasm` trong trình duyệt.
4. **Không dùng `#![allow(dead_code)]`:** Toàn bộ `struct`, `enum`, hàm công khai đều được gọi trực tiếp từ `main()` demo, bài test đơn vị hoặc bài tập lời giải.

---

## 2. Nguồn Gốc Chuyển Thể Đã Xác Minh (Verified Source Provenance)

- **Kho nguồn:** `https://github.com/jiminelee/agent-harness-course`
- **Tài liệu khóa học:** `https://jiminelee.github.io/agent-harness-course/`
- **Giấy phép:** MIT License
- **Commit HEAD tham chiếu:** `46847ae58cf091d9557d31d0c3d272f901ad2b8e` (`2026-12-07T12:19:21Z`, `"Point book GitHub icon to repository"`)

| Module gốc (`agent-harness-course`) | Nội dung Python gốc | Chương & Crate Rust (`learn-rs`) | Nâng cấp kiến trúc Rust 2024 thuần `std` |
|---|---|---|---|
| **Module 00:** Why a Harness? | `module00_baseline.py` — 1 lời gọi LLM, không vòng lặp, không công cụ | **Chương 121 (`ch121`)** | `run_baseline` đối chiếu trực diện với `AgentLoop`; JSON parser RFC-8259 thuần `std` |
| **Module 01:** Minimal Agent Loop | `module01_agent_loop.py` — lịch sử hội thoại nhiều lượt | **Chương 121 (`ch121`)** | `ConversationHistory`, trạng thái `TurnOutcome`, giới hạn `max_steps` |
| **Module 02:** Your First Tool | `module02_first_tool.py` — tool calling + `calculator` | **Chương 121 (`ch121`)** | Trait `Tool` định kiểu + trình phân tích biểu thức số học đệ quy xuống (recursive descent, không `eval`) |
| **Module 03:** Tool Registry & Multiple Tools | `module03_tool_registry.py` — registry + xử lý lỗi tool | **Chương 121 (`ch121`)** | `ToolRegistry` quản lý schema JSON, dispatch chuẩn hóa, cộng `OllamaTcpProvider` trên `TcpStream` |
| **Module 04:** Context Management | `module04_context_management.py` — tóm tắt bước cũ, ghim task gốc | **Chương 122 (`ch122`)** | `ContextManager` với bất biến ghim `System` + `OriginalGoal` + cửa sổ trượt + nén bước trung gian |
| **Module 05:** Persistent Memory | `module05_persistent_memory.py` — CRUD `memory.json` qua nhiều phiên | **Chương 122 (`ch122`)** | Trait `MemoryStore` + `InMemoryStore` + `JsonFileStore` ghi nguyên tử (native) & tìm kiếm từ khóa |
| **Module 06:** Planning & Task Decomposition | `module06_planning.py` — mẫu `Plan -> Execute -> Synthesize` | **Chương 122 (`ch122`)** | Typestate `PlanSession<Draft \| Executing \| Done>` + kiểm tra DAG không chu trình (Kahn's topo) |
| **Module 07:** Error Recovery & Self-Correction | `module07_error_recovery.py` — retry limit + vòng phản biện | **Chương 122 (`ch122`)** | `ErrorClass` (`Transient` / `MalformedToolCall` / `Fatal`), `RetryPolicy` & `ReflectionRunner` |
| **Module 08:** Parallel Execution & Performance | `module08_parallel_execution.py` — `asyncio.Semaphore`, đo tuần tự vs song song | **Chương 123 (`ch123`)** | `Semaphore` từ `Mutex<usize> + Condvar` + RAII `PermitGuard`, thực thi song song `std::thread::scope` & `BatchSchedule` |
| **Module 09:** Guardrails & Safety | `module09_guardrails.py` — HITL xác nhận, kiểm đầu vào, audit log | **Chương 123 (`ch123`)** | `RiskTier` (`Safe`/`Mutating`/`Blocked`), `InputValidator`, trait `ApprovalGate` & `AuditLog` bất biến |
| **Module 10:** Observability & Debugging | `module10_observability.py` — trace có cấu trúc JSON & CLI xem trace | **Chương 123 (`ch123`)** | `Tracer` xuất JSONL phân cấp `TraceId`/`SpanId` + `render_trace_timeline` trực quan hóa ASCII |
| **Module 11:** Multi-Agent & Orchestration | `module11_multi_agent.py` — sub-agent làm công cụ (researcher + writer) | **Chương 123 (`ch123`)** | `SubAgentTool` ngữ cảnh cô lập hoàn toàn + chống đệ quy vô hạn `max_depth` + nối span cha-con |
| **Module 12:** Practical Deployment | `module12_practical_deployment.py` & gói `agent_harness/` (`cost`, `cache`, `prompts`, `tools`, `loop`, `config`) | **Chương 124 (`ch124`)** | Thống nhất `PromptRegistry`, `CostTracker` (`MicroUsd(u64)`), `RequestCache` (FNV-1a), và `AgentHarness` |
| **Module 13:** MCP External Tools | `module13_mcp_tools.py`, `tool_server.py`, `inspect_tools.py` | **Chương 124 (`ch124`)** | Giao thức MCP JSON-RPC 2.0 thuần `std`: `McpToolServer`, `InMemoryMcpClient`, và `inspect_tools` |
| **Module 14:** Production Roadmap | Checklist chuyển đổi từ giáo trình sang vận hành sản xuất | **Chương 124 (`ch124`)** | `ProductionReadinessReport` đánh giá 7 hạng mục kỹ thuật tự động trên cấu hình `HarnessConfig` |

---

## 3. Đồ Thị Phụ Thuộc Khái Niệm (Dependency Graph)

```
  [Ch 121] M0–M3: RFC-8259 JSON + ToolRegistry + AgentLoop + OllamaTcpProvider
         │
         ▼
  [Ch 122] M4–M7: ContextManager + MemoryStore + PlanSession<Typestate> + ReflectionRunner
         │
         ▼
  [Ch 123] M8–M11: Mutex/Condvar Semaphore + Guardrails/HITL + JSONL Tracer + SubAgentTool
         │
         ▼
  [Ch 124] M12–M14 (Capstone IV): PromptRegistry + MicroUsd CostTracker + RequestCache
                                  + MCP JSON-RPC 2.0 (inspect_tools) + ProductionReadinessReport
```

---

## 4. Ma Trận Không Trùng Lặp Với Các Chương Hiện Có

| Chủ đề đã có trong `learn-rs` | Trách nhiệm của chương cũ | Ranh giới của Chủ đề 31 (`ch121`–`ch124`) |
|---|---|---|
| **Ch 56** (Khung tác tử cơ bản) & **Ch 86–91** (Tương tác LLM nâng cao) | Khái niệm cốt lõi Rust, hàng đợi thông điệp, và API mạng cấp ứng dụng | Xây dựng một **động cơ Harness 15 mô-đun hoàn chỉnh theo trục thực hành từ zero-tool đến production** với chuẩn JSON-RPC 2.0 MCP, cost accounting số nguyên, và typestate planner |
| **Ch 113–120** (Chủ đề 30: Functional Agentic Studio) | Tái dựng lại 7 sản phẩm AI thương mại (`OpenCode`, `Pi`, `OpenSEO`, `OpenDesign`...) theo kiến trúc Functional Core / Imperative Shell | Bổ trợ theo chiều **giải phẫu sư phạm từ bài toán tối giản M00 → M14**: mỗi cơ chế (nén ngữ cảnh, retry, HITL, sub-agent, cache, MCP discovery) được cô lập để học viên tự tay lắp ráp từng khớp nối |

---

## 5. Cấu Trúc Bắt Buộc Cho Mỗi Chương

Mỗi chương `chuong_121.md` → `chuong_124.md` phải tuân thủ đầy đủ:
1. Blockquote mở đầu ghi rõ nguồn chuyển thể MIT (`jiminelee/agent-harness-course`) và triết lý thuần `std` không crate ngoài.
2. Mục tiêu học tập + phép ẩn dụ đời thường bằng ASCII + bảng ánh xạ Python -> Rust 2024.
3. Giải phẫu bất biến dữ liệu, kiểu dữ liệu tường minh, và ví dụ mã Rust biên dịch sạch.
4. Hướng dẫn chạy kiểm chứng ngoại tuyến (`cargo run -p ch12N`, `cargo test -p ch12N`) và tùy chọn thực chiến Ollama (ở `ch121`).
5. **3 bài tập thực hành** kèm khối `<details><summary>Lời giải ...</summary>` biên dịch độc lập cùng crate qua `scripts/check-book-code.py`.
6. Thanh điều hướng chân trang liên kết chương trước/sau, `ROADMAP.md`, `PHU_LUC_A_FANTASY_LAND.md`, và `GLOSSARY.md`.
