# Chương 124: Đại Dự Án Tích Hợp IV — Khai Thác Sản Xuất, Giao Thức MCP Thuần std & Kiểm Toán Sẵn Sàng (Capstone IV: Production Agent Harness, Pure-std MCP & Readiness Audit)

> **Chuyển thể sạch hoàn toàn sang Rust 2024 thuần `std` (0 crate ngoài)** từ **Modules 12–14** của khóa học [Agent Harness Course (`jiminelee/agent-harness-course`, MIT)](https://jiminelee.github.io/agent-harness-course/). Đây là **Đại Dự Án Tích Hợp IV (Capstone IV)** hợp nhất quản lý phiên bản prompt, kế toán chi phí chính xác bằng số nguyên `MicroUsd(u64)`, bộ đệm yêu cầu FNV-1a chuẩn hóa khóa, máy chủ/khách **MCP JSON-RPC 2.0 thuần `std`** với khám phá công cụ không tốn token (`inspect_tools`), và bộ kiểm toán 7 tiêu chí sẵn sàng sản xuất (`ProductionReadinessReport`).

Ở ba chương trước (`ch121`–`ch123`), chúng ta đã dựng từng khớp nối kỹ thuật từ vòng lặp công cụ đến hàng rào an toàn, truy vết và đa tác tử. Câu hỏi cuối cùng của khóa học gốc (`Modules 12–14`) là: **Làm sao đóng gói tất cả thành một gói thư viện `agent_harness` chạy tin cậy khi đưa vào khai thác thực tế?**

Trong Python, gói `agent_harness/` gặp phải một bài học thực tế đau đầu ngay tại `Module 13`: xung đột phiên bản giữa thư viện `openai` và `mcp`, cộng với nguy cơ trôi dấu phẩy động khi cộng chi phí hàng nghìn lượt gọi và thất bại bất ngờ khi nâng cấp prompt không gắn phiên bản. Bản chuyển thể Rust 2024 trong `ch124` giải quyết triệt để mọi điểm gãy đó chỉ với `std`.

---

## Mục tiêu chương

- Xây dựng `PromptRegistry` có đánh số phiên bản tự động, kiểm tra **tất cả giữ chỗ `{placeholder}` trước khi gọi LLM** và hỗ trợ `rollback` về phiên bản trước đó.
- Cài đặt `CostTracker` dùng kiểu số nguyên `MicroUsd(u64)` (1 USD = 1.000.000 micro-USD) thay cho `f64`, kết hợp cầu dao cắt mạch ngân sách (`BudgetError::CapExceeded`) không trừ nhầm chi phí khi bị chặn.
- Xây dựng `RequestCache` với thuật toán băm FNV-1a 64-bit và khóa chuẩn hóa (`CacheKey::canonical`) bất biến trước thứ tự khai báo danh sách công cụ.
- Tự triển khai giao thức **Model Context Protocol (MCP) JSON-RPC 2.0 thuần `std`** gồm `McpToolServer`, `InMemoryMcpClient` và lệnh `inspect_tools` khám phá toàn bộ schema công cụ với **0 token LLM**.
- Tổng hợp toàn bộ thành `AgentHarness` và đánh giá mức độ sẵn sàng vận hành qua `ProductionReadinessReport::evaluate` theo lộ trình 7 điểm của Module 14.

---

## 1. Kiến Trúc Hợp Nhất Capstone IV (`M12–M14`)

```
                       PromptRegistry (v1, v2, rollback)
                                      │ render + kiểm {placeholder}
                                      ▼
  Request ──▶ CacheKey::canonical (FNV-1a 64-bit) ──(Hit)──▶ 0 MicroUsd
                                      │ Miss
                                      ▼
                       InMemoryMcpClient::call_tool
                       (JSON-RPC 2.0: initialize / tools/list / tools/call)
                                      │
                                      ▼
                       Provider Call + CostTracker::record_usage
                       (MicroUsd exact integer + budget circuit breaker)
                                      │
                                      ▼
                    ProductionReadinessReport (7 tiêu chí Module 14)
```

| Module gốc (`agent-harness-course`) | Thành phần Rust 2024 (`ch124`) | Vấn đề thực tế được giải quyết |
|---|---|---|
| `module12` (`agent_harness/prompts.py`) | `prompts::PromptRegistry` | Không bao giờ gửi nhầm chuỗi `{biến_chưa_điền}` ra LLM; có `rollback` tức thì |
| `module12` (`agent_harness/cost.py`) | `cost::{MicroUsd, CostTracker}` | Loại bỏ sai số `0.1 + 0.2 != 0.3` của float; cầu dao ngắt trước khi chi vượt ngưỡng |
| `module12` (`agent_harness/cache.py`) | `cache::{fnv1a_64, CacheKey, RequestCache}` | Cache hit bất chấp thứ tự sắp xếp công cụ; loại phần tử cũ nhất khi đầy dung lượng |
| `module13` (`tool_server.py`, `inspect_tools.py`) | `mcp::{McpToolServer, InMemoryMcpClient, inspect_tools}` | Không xung đột dependency như Python `mcp`; kiểm tra chữ ký tool tốn **0 token** |
| `module14_production_roadmap.md` | `harness::ProductionReadinessReport` | Tự động hóa checklist 7 cổng kỹ thuật thay vì rà soát thủ công |

---

## 2. Kế Toán Chi Phí Số Nguyên `MicroUsd` & `PromptRegistry` (`M12`)

### Vì sao tuyệt đối không dùng `f64` để cộng dồn chi phí LLM?

Mỗi lượt gọi model nhỏ chỉ tốn vài phần nghìn USD (ví dụ `0.000150 USD`). Khi cộng dồn hàng trăm nghìn lượt gọi trong `f64`, sai số làm tròn tích tụ khiến kiểm toán tài chính lệch với hóa đơn nhà cung cấp. Giải pháp chuẩn công nghiệp trong `ch124` là đơn vị **`MicroUsd(pub u64)`**:
- `1 USD = 1_000_000 MicroUsd`
- `1 cent = 10_000 MicroUsd`
- Phép nhân `tokens * rate` chạy trong miền `u128` rồi mới chia `1_000_000`, tránh tràn số cả với lô hàng chục triệu token.

Khi gọi `CostTracker::record_usage`, bộ theo dõi tính `projected = total_spent + cost`. Nếu `projected > budget_cap`, hàm trả `Err(BudgetError::CapExceeded { ... })` **trước khi cập nhật `total_spent`**, giữ trạng thái sổ cái hoàn toàn nhất quán.

### Phiên bản Prompt & Hủy hiệu lực Cache an toàn

Một lỗi ẩn cực kỳ khó tìm trong thực tế là sửa nội dung prompt hệ thống nhưng bộ nhớ đệm vẫn trả về câu trả lời cũ của prompt v1! Trong `AgentHarness::run_turn`, khóa đệm `CacheKey::canonical` **gắn trực tiếp `prompt_version` vào chuỗi băm FNV-1a**, đồng thời sắp xếp danh sách tên công cụ MCP trước khi băm. Nâng cấp `prompts.register_version(...)` lên `v2` sẽ **tự động vô hiệu hóa toàn bộ cache của `v1`** ngay lập tức.

---

## 3. Giao Thức MCP JSON-RPC 2.0 Thuần `std` (`M13`)

Trong Module 13 của khóa học Python, học viên tách công cụ ra máy chủ độc lập (`MCP Server`) và dùng tiện ích `inspect_tools` để thăm dò năng lực server trước khi cấp quyền cho LLM. `mod mcp` tái hiện trọn vẹn mô hình Client–Server đó bằng **JSON-RPC 2.0 thuần `std`**:

- **Ba phương thức chuẩn:** `"initialize"`, `"tools/list"`, và `"tools/call"`.
- **Mã lỗi chuẩn JSON-RPC:**
  - `-32601`: Phương thức không tồn tại (`Method not found`).
  - `-32602`: Thiếu tên công cụ `"name"`, gọi tool lạ, hoặc thiếu tham số bắt buộc trong `required_params`.
  - `-32603`: Lỗi phát sinh trong thân hàm xử lý công cụ.
- **Khám phá miễn phí (`inspect_tools`):** Gọi trực tiếp `initialize` rồi `tools/list` qua `InMemoryMcpClient` để in báo cáo chữ ký tất cả công cụ mà **không hề kích hoạt bất kỳ lời gọi LLM nào**.

---

## 4. Kiểm Toán Lộ Trình Sản Xuất 7 Hạng Mục (`M14`)

Module 14 kết lại khóa học bằng bản đối chiếu khoảng cách giữa bản mẫu giáo trình và hệ thống vận hành sản xuất. Thay vì để dưới dạng gạch đầu dòng tĩnh, `ch124` mã hóa thành `ProductionReadinessReport::evaluate(&HarnessConfig)` chấm điểm 7 bất biến:

1. `budget_cap_enforced`: Có trần ngân sách `MicroUsd > 0`.
2. `request_cache_enabled`: Bộ đệm bật dung lượng `> 0`.
3. `bounded_step_loop`: Số bước tối đa giới hạn an toàn `1..=32`.
4. `hitl_guardrails_active`: Bật hàng rào phê duyệt cho thao tác biến đổi trạng thái.
5. `structured_tracing_enabled`: Bật thu thập span phục vụ truy vết.
6. `prompt_version_pinned`: Khóa phiên bản prompt đang chạy.
7. `mcp_tools_pre_inspected`: Đã chạy `inspect_tools` xác thực danh sách công cụ MCP.

---

## 5. Chạy Capstone IV & Toàn Bộ Chủ Đề 31

```bash
cd code
cargo run -p ch124
cargo test -p ch124
```

Kiểm thử đồng loạt toàn bộ Chủ đề 31 (`ch121`–`ch124`):

```bash
cd code
cargo test -p ch121 -p ch122 -p ch123 -p ch124
```

---

## 6. Bài Tập Thực Hành

### Bài 1 — Quản Lý Phiên Bản Prompt & Cầu Dao Chi Phí `MicroUsd`

Viết hàm `pub fn exercise_prompts_and_budget()`:
1. Tạo `PromptRegistry::new()`, đăng ký hai phiên bản cho `"reviewer"`: v1 là `"Review {crate}"`, v2 là `"Audit {crate} at {level}"`. Xác nhận gọi `render` ở v2 mà thiếu `"level"` sẽ trả `Err(PromptError::MissingPlaceholder(_))`. Sau đó gọi `rollback("reviewer")` để quay về v1 và `render("reviewer", &[("crate", "ch124")])` thành công.
2. Tạo `CostTracker::new(MicroUsd(500))` và gán bảng giá cho `"fast-llm"` (`input_per_million: 1_000_000`, `output_per_million: 2_000_000`). Ghi nhận tiêu thụ lần 1 (`100` input + `150` output = `400` micro-USD) thành công (`remaining_budget() == MicroUsd(100)`), rồi thử ghi thêm lần 2 (`100` input + `50` output = `200` micro-USD) và xác nhận cầu dao chặn trả `Err(BudgetError::CapExceeded { .. })` với `total_spent()` giữ nguyên `MicroUsd(400)`.

<details><summary>Gợi ý</summary>

Với `rate = 1_000_000` micro-USD cho 1 triệu token, mỗi token đúng bằng `1 MicroUsd`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_prompts_and_budget() {
    let mut reg = PromptRegistry::new();
    let v1 = reg.register_version("reviewer", "Review {crate}");
    let v2 = reg.register_version("reviewer", "Audit {crate} at {level}");
    assert_eq!(v1, 1);
    assert_eq!(v2, 2);

    assert!(matches!(
        reg.render("reviewer", &[("crate", "ch124")]),
        Err(PromptError::MissingPlaceholder(k)) if k == "level"
    ));

    let rolled = reg.rollback("reviewer").expect("rollback to v1");
    assert_eq!(rolled, 1);
    assert_eq!(
        reg.render("reviewer", &[("crate", "ch124")]).expect("render v1"),
        "Review ch124"
    );

    let mut tracker = CostTracker::new(MicroUsd(500));
    tracker.set_pricing(
        "fast-llm",
        ModelPricing {
            input_per_million: 1_000_000,
            output_per_million: 2_000_000,
        },
    );
    let spent1 = tracker
        .record_usage(
            "fast-llm",
            TokenUsage {
                input_tokens: 100,
                output_tokens: 150,
            },
        )
        .expect("within cap");
    assert_eq!(spent1, MicroUsd(400));
    assert_eq!(tracker.remaining_budget(), MicroUsd(100));

    let err = tracker
        .record_usage(
            "fast-llm",
            TokenUsage {
                input_tokens: 100,
                output_tokens: 50,
            },
        )
        .unwrap_err();
    assert!(matches!(err, BudgetError::CapExceeded { .. }));
    assert_eq!(tracker.total_spent(), MicroUsd(400));
}
```

</details>

---

### Bài 2 — Máy Chủ MCP Thuần `std` & Khám Phá Công Cụ Không Cần LLM

Viết hàm `pub fn exercise_pure_std_mcp_server()`:
1. Dựng một `McpToolServer::new()`, đăng ký công cụ `"sum_pair"` nhận tham số bắt buộc `"a"` và `"b"` trả tổng hai số nguyên `i64` (trả `Err(...)` nếu không parse được).
2. Bọc server vào `InMemoryMcpClient::new(srv)`, gọi `inspect_tools(&mut client)` để lấy danh sách spec và xác nhận `tools.len() == 1`, tên công cụ `"sum_pair"`.
3. Gọi `client.call_tool("sum_pair", {"a": "19", "b": "23"})` trả về `"42"`, và gọi thiếu `"b"` trả mã lỗi JSON-RPC `-32602`.

<details><summary>Gợi ý</summary>

Dùng `std::collections::BTreeMap` để dựng map tham số cho `client.call_tool`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_pure_std_mcp_server() {
    use std::collections::BTreeMap;

    let mut srv = McpToolServer::new();
    srv.register_tool(
        McpToolSpec {
            name: "sum_pair".to_string(),
            description: "Add two 64-bit integers cleanly".to_string(),
            required_params: vec!["a".to_string(), "b".to_string()],
        },
        |params| {
            let a: i64 = params["a"].parse().map_err(|_| "invalid a".to_string())?;
            let b: i64 = params["b"].parse().map_err(|_| "invalid b".to_string())?;
            Ok((a + b).to_string())
        },
    );

    let mut client = InMemoryMcpClient::new(srv);
    let specs = inspect_tools(&mut client).expect("inspect ok");
    assert_eq!(specs.len(), 1);
    assert_eq!(specs[0].name, "sum_pair");

    let mut ok_args = BTreeMap::new();
    ok_args.insert("a".to_string(), "19".to_string());
    ok_args.insert("b".to_string(), "23".to_string());
    assert_eq!(client.call_tool("sum_pair", ok_args).expect("sum"), "42");

    let mut bad_args = BTreeMap::new();
    bad_args.insert("a".to_string(), "19".to_string());
    let err = client.call_tool("sum_pair", bad_args).unwrap_err();
    assert_eq!(err.code, -32602);
}
```

</details>

---

### Bài 3 — Vòng Đời Cache Khi Nâng Cấp Prompt & Kiểm Toán 7 Tiêu Chí Sản Xuất

Viết hàm `pub fn exercise_harness_cache_and_readiness()`:
1. Khởi tạo `AgentHarness` với `HarnessConfig::default()`, đăng ký prompt `"default_agent"` bản v1 `"Mode: {mode}"`.
2. Gọi `harness.run_turn(&[("mode", "fast")], "status?", None, ...)` 2 lần liên tiếp với cùng đầu vào — xác nhận lần 1 `cache_hit == false`, lần 2 `cache_hit == true` và hàm `llm_fn` chỉ bị gọi đúng 1 lần.
3. Đăng ký phiên bản v2 `"ModeV2: {mode}"` lên `"default_agent"`, gọi lại `run_turn` với cùng câu hỏi `"status?"` — xác nhận cache bị vô hiệu hóa (`cache_hit == false`, `prompt_version == 2`).
4. Kiểm chứng `ProductionReadinessReport::evaluate(&harness.config)` đạt `score_out_of_7 == 7` và `ready_for_prod == true`, sau đó tắt `tracing_enabled = false` thì điểm giảm xuống `6` và `ready_for_prod == false`.

<details><summary>Gợi ý</summary>

Mỗi lần gọi `harness.prompts.register_version("default_agent", ...)` tự động đặt phiên bản vừa đăng ký làm bản active mới nhất.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_harness_cache_and_readiness() {
    let mut prompts = PromptRegistry::new();
    prompts.register_version("default_agent", "Mode: {mode}");
    let client = InMemoryMcpClient::new(McpToolServer::with_defaults());
    let mut harness = AgentHarness::new(HarnessConfig::default(), prompts, client);

    let mut calls = 0usize;
    let first = harness
        .run_turn(&[("mode", "fast")], "status?", None, |p, _| {
            calls += 1;
            (format!("ok:{p}"), TokenUsage::default())
        })
        .expect("turn 1");
    assert!(!first.cache_hit);

    let second = harness
        .run_turn(&[("mode", "fast")], "status?", None, |_, _| {
            calls += 1;
            ("should_not_run".to_string(), TokenUsage::default())
        })
        .expect("turn 2 cached");
    assert!(second.cache_hit);
    assert_eq!(calls, 1);

    harness
        .prompts
        .register_version("default_agent", "ModeV2: {mode}");
    let third = harness
        .run_turn(&[("mode", "fast")], "status?", None, |p, _| {
            calls += 1;
            (format!("ok:{p}"), TokenUsage::default())
        })
        .expect("turn 3 cache miss after prompt bump");
    assert!(!third.cache_hit);
    assert_eq!(third.prompt_version, 2);
    assert_eq!(calls, 2);

    let ready = ProductionReadinessReport::evaluate(&harness.config);
    assert_eq!(ready.score_out_of_7, 7);
    assert!(ready.ready_for_prod);

    let mut degraded = harness.config.clone();
    degraded.tracing_enabled = false;
    let weak = ProductionReadinessReport::evaluate(&degraded);
    assert_eq!(weak.score_out_of_7, 6);
    assert!(!weak.ready_for_prod);
}
```

</details>

---

Chương trước: [Chương 123 — Thực Thi Song Song Giới Hạn, Hàng Rào An Toàn HITL, Truy Vết Observability & Đa Tác Tử](chuong_123.md). Khám phá toàn cảnh tại [OUTLINE Chủ đề 31](docs/CHU_DE_31_OUTLINE.md), [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).
