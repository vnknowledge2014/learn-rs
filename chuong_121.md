# Chương 121: Từ Một Lời Gọi LLM Đến Vòng Lặp Tác Tử & Sổ Đăng Ký Công Cụ Định Kiểu (From Single LLM Call to Agent Loop & Typed Tool Registry)

> **Chuyển thể sạch hoàn toàn sang Rust 2024 thuần `std` (0 crate ngoài)** từ **Modules 00–03** của khóa học [Agent Harness Course (`jiminelee/agent-harness-course`, MIT)](https://jiminelee.github.io/agent-harness-course/). Mọi thử nghiệm mặc định chạy ngoại tuyến và tất định qua `MockLlmProvider`; khi cần gọi mô hình thật trên máy cục bộ, cờ `--ollama` kết nối thẳng tới `127.0.0.1:11434/v1/chat/completions` bằng `std::net::TcpStream` mà không cần bất kỳ thư viện HTTP hay JSON bên ngoài nào.

Một mô hình ngôn ngữ lớn (LLM) trần trụi giống như một chuyên gia bị khóa trong phòng kín không có máy tính bỏ túi: khi bạn hỏi `(4829 * 173) / 13` hoặc `4 worker x 1.5 GB bằng bao nhiêu MB`, mô hình chỉ đoán theo xác suất token chứ không thực sự tính toán. Khi đặt thêm một **khung điều phối tác tử (agent harness)** bao quanh — gồm bộ phân tích JSON, vòng lặp hội thoại đa lượt, và sổ đăng ký công cụ định kiểu — mô hình trở thành bộ não lập luận có khả năng gọi công cụ thật, đọc kết quả trả về và tự sửa lỗi nếu truyền sai tham số.

Chương này mở đầu **Chủ đề 31** bằng bốn nấc tiến hóa nền tảng: **M00 Baseline** (gọi LLM một lần) → **M01 Minimal Agent Loop** (vòng lặp đa lượt) → **M02 First Typed Tool** (công cụ đầu tiên an toàn không `eval`) → **M03 Tool Registry & Error Recovery** (điều phối đa công cụ và chuẩn hóa lỗi).

---

## Mục tiêu chương

- Phân biệt rành mạch giới hạn của một lời gọi LLM đơn lẻ (`run_baseline`) với một vòng lặp tác tử có công cụ (`AgentLoop`).
- Tự tay thiết kế bộ phân tích và tuần tự hóa **JSON RFC-8259 thuần `std`** với thứ tự khóa tất định (`BTreeMap`) hỗ trợ escape ký tự UTF-16 surrogate pair.
- Xây dựng trait `LlmProvider` tách biệt hoàn toàn logic điều phối khỏi tầng vận chuyển — chạy `MockLlmProvider` trên WASM/CI và `OllamaTcpProvider` qua HTTP/1.1 `TcpStream` trên máy thật.
- Triển khai `CalculatorTool` bằng bộ phân tích biểu thức số học đệ quy xuống (recursive descent parser), triệt tiêu rủi ro bảo mật của `eval()` trong Python.
- Đóng gói `ToolRegistry` không hoảng loạn (`panic`): mọi lỗi công cụ lạ hoặc sai kiểu tham số đều được biến thành thông điệp chuẩn để LLM tự hiệu chỉnh ở lượt tiếp theo.

---

## 1. Bức Tranh Tổng Thể: Từ M00 Baseline Đến M03 Harness

Hãy tưởng tượng sự khác biệt giữa việc **nhắn một tin nhắn nhờ bạn đoán nhẩm** (Module 00) và việc **trao đổi qua lại bên bàn làm việc có sẵn máy tính và bảng quy đổi** (Modules 01–03):

```
[M00: Baseline — 1 lần gọi, 0 công cụ]
  User ──▶ LLM (chỉ đoán từ trọng số) ──▶ "Khoảng 6000 MB..." (dễ sai bội 1024)

[M01–M03: Agent Harness Loop — tối đa max_steps lượt]
  System + User ──▶ ┌────────────────────────────────────┐
                    │         LlmProvider::chat          │
                    └───────────────┬────────────────────┘
                                    │
                       ┌────────────┴────────────┐
                       │                         │
                tool_calls trống          có tool_calls
                       │                         │
                       ▼                         ▼
             AgentOutcome::Completed     ToolRegistry::dispatch
                                                 │
                                    (OK hoặc "Error [tool=...]")
                                                 │
                                                 ▼
                                     Message::tool_result ──▶ quay lại LLM
```

Điểm mấu chốt khiến khóa học gốc nhấn mạnh từ module đầu tiên: **Harness không làm mô hình thông minh hơn trong mỗi lần phát ngôn, mà cung cấp cơ chế vòng phản hồi (feedback loop) + khả năng hành động trên thế giới thực.**

---

## 2. Chuyển Thể Kiến Trúc Python Sang Rust 2024 Thuần `std`

Trong phiên bản Python gốc (`agent-harness-course`), mã nguồn phụ thuộc thư viện `openai`, `eval()` hoặc `dict` không ép kiểu tĩnh. Khi đưa vào hệ thống Rust thuần `std` (`#![forbid(unsafe_code)]`), mọi ranh giới mập mờ ở runtime được chuyển lên hệ thống kiểu ngay lúc biên dịch:

| Khái niệm Python (`M00–M03`) | Thiết kế Rust 2024 trong `ch121` | Lợi thế kỹ thuật |
|---|---|---|
| `json.loads` / `json.dumps` | `json::JsonValue` + `parse_json` dùng `BTreeMap` | Khóa luôn sắp xếp bảng chữ cái, prompt cache & test tất định 100% |
| `openai.OpenAI` + httpx | Trait `LlmProvider` + `MockLlmProvider` + `OllamaTcpProvider` | Tách biệt logic tác tử; chạy được trên `wasm32-wasip1` không mạng |
| `eval(expr)` trong calculator | `eval_math_expr` đệ quy xuống có giới hạn độ sâu `64` | Không bao giờ thực thi mã tùy ý, chặn tràn ngăn xếp (DoS) |
| `dict` lịch sử hội thoại tự do | `Vec<Message>` với `Role::{System, User, Assistant, Tool}` | Không thể thiếu `tool_call_id` hay nhầm tên trường thông điệp |
| `try / except` rải rác | `ToolRegistry::dispatch` trả chuỗi lỗi chuẩn `"Error [tool=...]: ..."` | Công cụ không bao giờ làm sập vòng lặp khi LLM gọi nhầm tên |

---

## 3. Phân Tích JSON RFC-8259 & Khả Năng Tương Thích WASM

Vì crate `ch121` không dùng bất kỳ crate ngoài nào, `mod json` tự phân tích toàn bộ JSON hợp lệ: `null`, `bool`, số dấu phẩy động kèm số mũ khoa học (`1.5e2`, `-2e-1`), chuỗi UTF-8 kèm escape `\uXXXX` và cặp surrogate (ví dụ `\uD83E\uDD80` thành biểu tượng con cua Rust), mảng và đối tượng lồng nhau tối đa 128 cấp.

Một điểm thiết kế quan trọng là `JsonValue::Object` lưu bằng `BTreeMap<String, JsonValue>` thay vì `HashMap`:
- Thứ tự khóa khi gọi `.to_json_string()` luôn cố định ở mọi lần chạy, trên mọi hệ điều hành.
- Tránh hoàn toàn hành vi nhiễu ngẫu nhiên từ `RandomState` của `HashMap`, giúp kiểm thử snapshot và bộ đệm yêu cầu (ở Chương 124) hoạt động tin cậy tuyệt đối.

```rust,ignore
use ch121::json::{JsonValue, parse_json};

let v = parse_json(r#"{"z":1,"a":"xin chao\nrust"}"#).expect("JSON hợp lệ");
// BTreeMap tự chuẩn hóa thứ tự khóa "a" trước "z"
assert_eq!(v.to_json_string(), r#"{"a":"xin chao\nrust","z":1}"#);
```

---

## 4. Tầng `LlmProvider`: Từ Mô Phỏng Tất Định Tới `OllamaTcpProvider`

Trait `LlmProvider` chỉ có đúng một phương thức đồng bộ gọn nhẹ:

```rust,ignore
pub trait LlmProvider {
    fn chat(
        &mut self,
        messages: &[Message],
        tools: &[ToolSchema],
    ) -> Result<LlmResponse, ProviderError>;
}
```

Nhờ ranh giới nhỏ gọn này:
1. **`MockLlmProvider`** nhận vào danh sách phản hồi dựng sẵn (`Vec<LlmResponse>`), đồng thời ghi lại toàn bộ `recorded_requests` và `recorded_tool_names` gửi đi. Nhờ vậy, bài test có thể kiểm chứng chính xác từng lượt: lượt 1 gửi schema nào, lượt 2 có mang kết quả `Role::Tool` khớp `tool_call_id` hay không.
2. **`OllamaTcpProvider`** được gắn thuộc tính `#[cfg(not(target_arch = "wasm32"))]` để không làm gãy mục tiêu biên dịch WebAssembly `wasm32-wasip1`. Trên máy native, nó mở kết nối `TcpStream::connect(&self.host_port)`, gửi trực tiếp HTTP/1.1 `POST /v1/chat/completions`, và gọi `parse_http_response` + `decode_chunked_body` để đọc cả phản hồi có `Content-Length` lẫn `Transfer-Encoding: chunked`.

Lưu ý phần giải mã `parse_openai_chat_completion`: theo đặc tả OpenAI-compatible, trường `function.arguments` bên trong `tool_calls` thường là **một chuỗi JSON được escape lồng trong JSON**. Hàm phân tích tự bóc lớp chuỗi này bằng `parse_json` để biến thành `JsonValue` định kiểu trước khi trao cho `ToolRegistry`.

---

## 5. Bộ Tính Toán Đệ Quy Xuống & Sổ Đăng Ký `ToolRegistry`

Trong Python, cách viết nhanh nhất cho công cụ máy tính thường dùng `eval(expr)`, nhưng ngay cả khi lọc ký tự, việc giao chuỗi từ LLM cho bộ thông dịch vẫn tiềm ẩn lỗ hổng. Trong `ch121`, hàm `eval_math_expr` cài đặt văn phạm phi ngữ cảnh (CFG) gồm 3 tầng đệ quy:

```
Expr   := Term   ( ('+' | '-') Term )*
Term   := Factor ( ('*' | '/' | '%') Factor )*
Factor := ('+' | '-') Factor | '(' Expr ')' | Number
```

Mỗi lần đi vào ngoặc đơn `(`, bộ đếm `depth` tăng lên và chặn lại ở ngưỡng `64` (`ToolError::InvalidArguments`), đồng thời chia cho `0` hoặc modulo `0` trả về `ToolError::ExecutionFailed("division by zero")`.

Bên cạnh `CalculatorTool`, `ToolRegistry::with_defaults()` đăng ký sẵn:
- **`UnitConvertTool`**: Chuyển đổi tuyến tính cho nhiệt độ (`c`, `f`, `k`) và bảng tra hệ số thống nhất cho độ dài (`mm`, `cm`, `m`, `km`, `ft`, `mi`), khối lượng (`g`, `kg`, `lb`) và dữ liệu nhị phân (`b`, `kb`, `mb`, `gb` theo bội `1024`).
- **`TextStatsTool`**: Đếm số từ, số từ duy nhất không phân biệt hoa thường, tổng ký tự và số dòng — trả kết quả dưới dạng JSON nhỏ gọn.

Khi vòng lặp tác tử gọi `registry.dispatch(&call.name, &call.arguments)`, mọi lỗi (`ToolError::NotFound`, thiếu trường bắt buộc, chia cho 0) được định dạng thành `"Error [tool=...]: ..."` và đưa trở lại lịch sử ở vai `Role::Tool`. LLM nhìn thấy thông điệp lỗi rõ ràng đó và tự sửa tham số ở lượt kế tiếp.

---

## 6. Kiểm Thử & Thực Hành Với `ch121`

Để chạy minh họa ngoại tuyến so sánh M00 Baseline với M01–M03 AgentLoop:

```bash
cd code
cargo run -p ch121
cargo test -p ch121
```

Nếu máy bạn đang chạy Ollama cục bộ cùng mô hình hỗ trợ tool calling (ví dụ `gemma4:e4b`), bạn có thể chạy thẳng với `TcpStream` thật:

```bash
cd code
cargo run -p ch121 -- --ollama gemma4:e4b "Calculate (24 * 7) + 12 using calculator, then answer briefly."
```

---

## 7. Bài Tập Thực Hành

### Bài 1 — Tự Xây Công Cụ Chuẩn Hóa & Tóm Tắt Tham Số Trong `ToolRegistry`

Hãy triển khai hàm `pub fn exercise_custom_tool_dispatch()` thực hiện:
1. Định nghĩa một `struct KvFormatterTool` thực thi trait `Tool` với tên `"kv_format"`, nhận mảng chuỗi `"items"` và nối thành chuỗi `"item0 | item1 | ..."`. Nếu thiếu mảng `"items"` hoặc có phần tử không phải chuỗi, trả về `Err(ToolError::InvalidArguments(...))`.
2. Đăng ký `KvFormatterTool` vào `ToolRegistry::with_defaults()`.
3. Kiểm chứng:
   - `registry.names()` chứa `"kv_format"` cùng 3 công cụ mặc định.
   - Gọi đúng tham số `{"items": ["rust", "2024", "std"]}` cho ra `"rust | 2024 | std"`.
   - Gọi sai tham số (truyền `"items": 42`) qua `dispatch` trả về chuỗi bắt đầu bằng `"Error [tool=kv_format]:"` thay vì `panic`.

<details><summary>Gợi ý</summary>

Dùng `args.get("items").and_then(JsonValue::as_array)` và duyệt bằng `.iter().map(JsonValue::as_str)` để kiểm tra từng phần tử.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_custom_tool_dispatch() {
    struct KvFormatterTool;

    impl Tool for KvFormatterTool {
        fn schema(&self) -> ToolSchema {
            ToolSchema {
                name: "kv_format".to_string(),
                description: "Join a list of strings with ' | '.".to_string(),
                parameters: JsonValue::object(vec![
                    ("type", JsonValue::String("object".to_string())),
                    (
                        "required",
                        JsonValue::array(vec![JsonValue::String("items".to_string())]),
                    ),
                ]),
            }
        }

        fn execute(&self, args: &JsonValue) -> Result<String, ToolError> {
            let arr = args
                .get("items")
                .and_then(JsonValue::as_array)
                .ok_or_else(|| ToolError::InvalidArguments("expected array 'items'".to_string()))?;
            let mut parts = Vec::with_capacity(arr.len());
            for item in arr {
                let s = item.as_str().ok_or_else(|| {
                    ToolError::InvalidArguments("all items must be strings".to_string())
                })?;
                parts.push(s);
            }
            Ok(parts.join(" | "))
        }
    }

    let mut registry = ToolRegistry::with_defaults();
    registry.register(KvFormatterTool);
    assert!(registry.names().contains(&"kv_format".to_string()));
    assert_eq!(registry.names().len(), 4);

    let ok_args = JsonValue::object(vec![(
        "items",
        JsonValue::array(vec![
            JsonValue::String("rust".to_string()),
            JsonValue::String("2024".to_string()),
            JsonValue::String("std".to_string()),
        ]),
    )]);
    assert_eq!(registry.dispatch("kv_format", &ok_args), "rust | 2024 | std");

    let bad_args = JsonValue::object(vec![("items", JsonValue::Number(42.0))]);
    let err_out = registry.dispatch("kv_format", &bad_args);
    assert!(err_out.starts_with("Error [tool=kv_format]:"));
}
```

</details>

---

### Bài 2 — Kiểm Chứng Baseline Không Có Công Cụ Và Vòng Lặp Phục Hồi Lỗi

Hãy viết hàm `pub fn exercise_baseline_vs_recovery_loop()` sử dụng `MockLlmProvider` để chứng minh hai hành vi cốt lõi của harness:
1. `run_baseline` gửi `tools` rỗng (`recorded_tool_names[0].is_empty()`) và chỉ thực hiện đúng 1 bước (`steps == 1`).
2. `AgentLoop` chạy với kịch bản 3 lượt:
   - Lượt 1: Mô hình gọi nhầm công cụ `"calc_wrong"` (không tồn tại).
   - Lượt 2: Mô hình nhận thông báo lỗi từ `Role::Tool` và sửa lại thành gọi `"calculator"` với biểu thức `"(15 + 5) * 3"`.
   - Lượt 3: Mô hình chốt câu trả lời `"Kết quả chính xác là 60"`.
   Xác minh `steps_taken == 3`, kết quả bước 2 là `"60"`, và `final_answer` chứa `"60"`.

<details><summary>Gợi ý</summary>

Dùng `MockLlmProvider::new(vec![...])` và `AgentLoop::new(&mut mock, &registry, AgentConfig::default())`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_baseline_vs_recovery_loop() {
    let mut base_mock = MockLlmProvider::new(vec![LlmResponse::text("Tôi đoán khoảng 55.")]);
    let report = run_baseline(&mut base_mock, "Assistant", "Tính (15 + 5) * 3").expect("baseline");
    assert_eq!(report.steps, 1);
    assert!(!report.had_tool_calls);
    assert!(base_mock.recorded_tool_names[0].is_empty());

    let registry = ToolRegistry::with_defaults();
    let mut mock = MockLlmProvider::new(vec![
        LlmResponse::with_tool_calls(vec![ToolCall {
            id: "c_err".to_string(),
            name: "calc_wrong".to_string(),
            arguments: JsonValue::object(vec![]),
        }]),
        LlmResponse::with_tool_calls(vec![ToolCall {
            id: "c_ok".to_string(),
            name: "calculator".to_string(),
            arguments: JsonValue::object(vec![(
                "expression",
                JsonValue::String("(15 + 5) * 3".to_string()),
            )]),
        }]),
        LlmResponse::text("Kết quả chính xác là 60"),
    ]);

    let mut agent = AgentLoop::new(&mut mock, &registry, AgentConfig::default());
    match agent.run("Tính (15 + 5) * 3").expect("loop must complete") {
        AgentOutcome::Completed {
            final_answer,
            steps_taken,
            trace,
            ..
        } => {
            assert_eq!(steps_taken, 3);
            assert!(trace[0].tool_outputs[0].contains("unknown tool"));
            assert_eq!(trace[1].tool_outputs[0], "60");
            assert!(final_answer.contains("60"));
        }
        AgentOutcome::MaxStepsExceeded { .. } => panic!("unexpected max steps"),
    }
}
```

</details>

---

### Bài 3 — Bộ Phân Tích Chunked HTTP & Trình Tính Toán Biểu Thức Lồng Nhau

Viết hàm `pub fn exercise_http_chunked_and_math_parser()`:
1. Phân tích chuỗi phản hồi HTTP chunked có hai chunk ghép lại thành JSON `{"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"OK"}}]}`, xác nhận `parse_http_response` trả về status `200` và nội dung đúng.
2. Tính giá trị biểu thức `eval_math_expr("((100 - 25) * 2 + 10) / 8")` bằng `20.0`, và chứng minh `eval_math_expr("1 / (4 - 2*2)")` trả `Err(ToolError::ExecutionFailed(_))`.

<details><summary>Gợi ý</summary>

Độ dài mỗi chunk trong HTTP/1.1 viết bằng hệ thập lục phân (`{:x}`) trước `\r\n`, kết thúc bằng chunk `0\r\n\r\n`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_http_chunked_and_math_parser() {
    let part1 = r#"{"choices":[{"finish_reason":"stop","#;
    let part2 = r#""message":{"role":"assistant","content":"OK"}}]}"#;
    let raw = format!(
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n{:x}\r\n{}\r\n0\r\n\r\n",
        part1.len(),
        part1,
        part2.len(),
        part2
    );
    let (status, body) = parse_http_response(raw.as_bytes()).expect("chunked parse");
    assert_eq!(status, 200);
    let parsed = parse_json(&body).expect("json body");
    assert_eq!(
        parsed
            .get("choices")
            .and_then(|c| c.get_index(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(JsonValue::as_str),
        Some("OK")
    );

    let val = eval_math_expr("((100 - 25) * 2 + 10) / 8").expect("valid expr");
    assert!((val - 20.0).abs() < 1e-9);
    assert!(matches!(
        eval_math_expr("1 / (4 - 2*2)"),
        Err(ToolError::ExecutionFailed(_))
    ));
}
```

</details>

---

Chương trước: [Chương 120 — Đại Dự Án Tích Hợp III](chuong_120.md) | Chương tiếp: [Chương 122 — Ngữ Cảnh Trượt, Trí Nhớ Bền Vững, Lập Kế Hoạch & Tự Phục Hồi](chuong_122.md). Tham khảo thêm [OUTLINE Chủ đề 31](docs/CHU_DE_31_OUTLINE.md), [ROADMAP](ROADMAP.md) và [Bảng thuật ngữ](GLOSSARY.md).
