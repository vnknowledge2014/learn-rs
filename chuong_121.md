# Chương 121: Từ Một Lời Gọi LLM Đến Vòng Lặp Tác Tử & Sổ Đăng Ký Công Cụ Định Kiểu (From Single LLM Call to Agent Loop & Typed Tool Registry)

> **Chuyển thể sạch hoàn toàn sang Rust 2024 thuần `std` (0 crate ngoài)** từ **Modules 00–03** của khóa học [Agent Harness Course (`jiminelee/agent-harness-course`, MIT)](https://jiminelee.github.io/agent-harness-course/). Mọi thử nghiệm mặc định chạy ngoại tuyến và tất định qua `MockLlmProvider` (tương thích `wasm32-wasip1`); trên máy cục bộ native, cờ `--ollama` kết nối trực tiếp tới `127.0.0.1:11434/v1/chat/completions` bằng `std::net::TcpStream` mà không cần bất kỳ thư viện HTTP hay JSON bên ngoài nào.

> **Vị trí trong Lộ trình Agentic AI:** **Chủ đề 31 (Ch 121–124)** là **Fast-Track Thực chiến** (từ 1 lời gọi LLM tới vòng lặp công cụ, Typestate DAG, Semaphore + HITL, JSONL Tracer, MCP JSON-RPC & kiểm toán 7 điểm). Đối chiếu vai trò với Ch 43–47, Ch 56, Ch 86–91 và Ch 113–120 tại [ROADMAP.md](./ROADMAP.md).

---

## Giới thiệu & Mục tiêu học tập

Một mô hình ngôn ngữ lớn (Large Language Model — LLM) đứng một mình giống như một chuyên gia bị khóa trong căn phòng kín không có máy tính bỏ túi, không có đồng hồ và không có cánh tay tương tác với thế giới bên ngoài. Khi bạn hỏi một mô hình thuần túy câu hỏi tưởng như đơn giản: *"4 worker cần mỗi worker 1.5 GB RAM thì tổng cộng bao nhiêu MB?"* hoặc *"Tính giá trị chính xác của `(4829 * 173) / 13`"*, mô hình không hề thực thi phép nhân trên bộ xử lý số học ALU của CPU. Nó chỉ dự đoán chuỗi token có xác suất xuất hiện cao nhất theo trọng số đã huấn luyện — và rất dễ trả về `"Khoảng 6000 MB"` (nhầm hệ thập phân `1000` thay vì bội nhị phân `1024`) hoặc lệch vài chữ số ở phép chia dài.

Để biến một mô hình sinh văn bản đơn lượt thành một **tác tử AI (AI Agent)** giải quyết được bài toán kỹ thuật thật, chúng ta phải bao quanh mô hình một **khung điều phối tác tử (Agent Harness)**. Nếu bạn đã từng làm quen với ranh giới tách rời *Lõi Thuần Hàm* và *Vỏ Mệnh Lệnh* từ [Chương 20](chuong_20.md), [Chương 56](chuong_56.md), hay bộ khung sản xuất ở [Chương 86](chuong_86.md)–[Chương 87](chuong_87.md) và [Chương 120](chuong_120.md), thì **Chủ đề 31** (khởi đầu bằng Chương 121 này) giải phẫu từng khớp nối của kiến trúc harness từ phiên bản tối giản nhất: bắt đầu bằng một lời gọi API trần (**Module 00**), tiến tới vòng lặp hội thoại đa lượt (**Module 01**), gắn công cụ tính toán an toàn đầu tiên (**Module 02**), rồi khép kín bằng sổ đăng ký đa công cụ định kiểu có cơ chế tự phục hồi lỗi (**Module 03**).

Trong thực tế triển khai hệ thống tác tử, việc ghép nối vội vàng theo kiểu hướng dẫn nhập môn Python thường dẫn tới **bốn sự cố kỹ thuật nghiêm trọng**:

1. **Ảo giác số học và sai lệch đơn vị nhị phân (M00 Baseline Blindness)**: Khi thiếu công cụ tính toán, LLM phải đoán kết quả từ không gian ngữ nghĩa của bộ tách từ *Byte-Pair Encoding*. Những con số bị cắt thành các mảnh token rời rạc khiến mô hình thường xuyên làm tròn sai hoặc nhầm lẫn giữa đơn vị thập phân (`1000`) và đơn vị bộ nhớ nhị phân (`1024`). Không có vòng phản hồi kiểm chứng, sai số này đi thẳng ra phản hồi cuối cùng của người dùng.
2. **Lỗ hổng thực thi mã tùy ý (`eval()`) và bom lồng ghép JSON (DoS)**: Nhiều tài liệu Python minh họa công cụ máy tính bằng cách truyền chuỗi biểu thức từ LLM thẳng vào hàm `eval(expr)`. Chỉ một câu lệnh tiêm nhiễm ngữ cảnh (*Prompt Injection*) cũng đủ khiến tác tử thực thi mã hệ điều hành tùy ý. Song song đó, một bộ phân tích JSON đệ quy không giới hạn độ sâu sẽ kích hoạt tràn ngăn xếp (*Stack Overflow*) khi gặp chuỗi hàng nghìn dấu `[` lồng nhau, còn việc tuần tự hóa khóa JSON bằng `HashMap` ngẫu nhiên (`RandomState`) sẽ làm xáo trộn thứ tự khóa ở mỗi lần chạy, phá hỏng kiểm thử snapshot và bộ đệm tiền tố *KV-cache*.
3. **Sập tiến trình khi mô hình gọi nhầm công cụ hoặc lệch giao thức `tool_call_id`**: Mô hình ngôn ngữ có thể bịa ra tên công cụ không tồn tại, gửi thiếu trường bắt buộc trong JSON, hoặc phát sinh chuỗi `function.arguments` bị hỏng cú pháp. Nếu khung điều phối gọi `.unwrap()` hoặc tung ngoại lệ không kiểm soát, toàn bộ dịch vụ sẽ sụp đổ. Tệ hơn, nếu lịch sử hội thoại không ghép nối đúng thông điệp trợ lý chứa `tool_calls` với từng phản hồi `Role::Tool` mang `tool_call_id` khớp 1-1, các cổng API tương thích OpenAI sẽ từ chối yêu cầu với lỗi `400 Bad Request`.
4. **Hỏng dữ liệu mạng ở `Transfer-Encoding: chunked`, lệch `Content-Length` UTF-8 và Surrogate Pair**: Khi giao tiếp trực tiếp qua `TcpStream` HTTP/1.1 mà không dùng thư viện bọc ngoài, máy chủ có thể chia thân phản hồi JSON thành nhiều mảnh hex rời rạc (*chunked encoding*). Nếu bộ gửi yêu cầu tính `Content-Length` bằng số ký tự thay vì số byte UTF-8 (đặc biệt với tiếng Việt có dấu 3 byte mỗi ký tự), máy chủ sẽ treo chờ đọc phần thân còn thiếu. Ngược lại, nếu bộ đọc JSON không giải mã được cặp surrogate UTF-16 (như `\uD83E\uDD80` cho ký tự `'🦀'`), chuỗi Unicode sẽ bị lỗi hoặc mất ký tự.

Kế thừa nền tảng bộ nhớ Stack/Heap và I/O từ [Chương 05](chuong_05.md), quy tắc sở hữu và vay mượn ở [Chương 06](chuong_06.md)–[Chương 07](chuong_07.md), xử lý lỗi bằng `Result` ở [Chương 11](chuong_11.md), thiết kế `trait` ở [Chương 12](chuong_12.md) và giao thức mạng ở [Chương 65](chuong_65.md), crate `ch121` giải quyết triệt để cả bốn vấn đề trên bằng **100% Rust 2024 thuần `std`**, `#![forbid(unsafe_code)]`, chạy tất định hoàn toàn ngoại tuyến mà vẫn kết nối được tới Ollama thật chỉ với một cờ dòng lệnh. Bảng dưới đây tóm tắt lộ trình bốn module hội tụ trong chương này:

| Module gốc (`agent-harness-course`) | Trọng tâm Python gốc | Thành phần Rust 2024 trong `ch121` | Nâng cấp an toàn kiểu & hệ thống |
|---|---|---|---|
| **Module 00:** Why a Harness? | `module00_baseline.py` — 1 lời gọi LLM, 0 công cụ | `engine::run_baseline` + `BaselineReport` | Đối chiếu trực diện 1 lượt gọi không schema với vòng lặp tác tử |
| **Module 01:** Minimal Agent Loop | `module01_agent_loop.py` — vòng `while` + `list[dict]` | `engine::AgentLoop` + `Vec<Message>` + `AgentOutcome` | Ép kiểu `Role`, giữ cặp `tool_call_id`, chặn treo bằng `max_steps` |
| **Module 02:** Your First Tool | `module02_first_tool.py` — máy tính + schema thô | `tools::eval_math_expr` + `CalculatorTool` | Thay `eval()` bằng văn phạm đệ quy xuống 3 tầng, chặn độ sâu `64` |
| **Module 03:** Tool Registry | `module03_tool_registry.py` — dict công cụ + `try/except` | `tools::ToolRegistry` + `mod json` + `OllamaTcpProvider` | `BTreeMap` tất định, JSON RFC-8259 tự viết, HTTP chunked qua `TcpStream` |

Mục tiêu học tập của chương này:
- Phân biệt lời gọi LLM đơn lẻ với vòng lặp tác tử đa lượt có phản hồi.
- Xây dựng bộ phân tích JSON RFC-8259 thuần `std` dùng `BTreeMap` tất định.
- Thiết kế đường nối `LlmProvider` tách biệt `MockLlmProvider` khỏi tầng vận chuyển `TcpStream`.
- Cài đặt bộ tính toán đệ quy xuống có giới hạn độ sâu thay cho `eval`.
- Đóng gói `ToolRegistry` biến mọi lỗi công cụ thành chuỗi phản hồi chống hoảng loạn.
- Giải mã phản hồi HTTP/1.1 phân mảnh và tham số JSON lồng chuỗi chuẩn OpenAI.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm bắt bản chất kiến trúc của `ch121` trước khi đi sâu vào từng cấu trúc dữ liệu Rust, hãy hình dung sự khác biệt giữa **một cuộc gọi điện thoại hỏi nhẩm một chiều (M00 Baseline)** và **một Phòng Điều phối Hội chẩn Chuẩn hóa (M01–M03 Agent Harness)**:

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────┐
│      HÌNH TƯỢNG: CHUYÊN GIA TRONG PHÒNG KÍN (M00) VS PHÒNG ĐIỀU PHỐI CÔNG CỤ (M01–M03)      │
├─────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                             │
│  [M00: Gọi điện hỏi nhẩm 1 lần]                                                             │
│   Khách hàng ──▶ Chuyên gia (không máy tính, không bảng tra) ──▶ "Khoảng 6000 MB..."        │
│                                                                                             │
│  [M01–M03: Phòng Điều phối qua 4 Khớp nối Chuẩn hóa]                                        │
│   1. PHIẾU ĐẶT LỆNH CHUẨN MỰC (`mod json`):                                                 │
│      • Mọi phiếu yêu cầu đều viết theo mẫu RFC-8259, mục sắp xếp theo bảng chữ cái          │
│        (`BTreeMap`), cấm tập tin lồng quá 128 lớp, đọc hiểu cả ký tự đặc biệt UTF-16.       │
│                                                                                             │
│   2. CỬA SỔ GIAO NHẬN ĐỘC LẬP (`mod provider` — `LlmProvider`):                             │
│      • Cửa sổ mô phỏng (`MockLlmProvider`): Chuyên gia diễn tập theo kịch bản có sẵn        │
│        với sổ ghi chép mọi câu hỏi đã gửi đi (`recorded_requests`).                         │
│      • Cửa sổ trực tuyến (`OllamaTcpProvider`): Đường dây riêng nối thẳng máy chủ Ollama    │
│        qua HTTP/1.1 `TcpStream`, tự ráp các mảnh thư phân đoạn (`chunked`).                 │
│                                                                                             │
│   3. TỦ DỤNG CỤ GẮN THẺ TỪ & CẦU DAO CHỐNG NỔ (`mod tools` — `ToolRegistry`):               │
│      • Chuyên gia không được chạm vào bảng mạch hệ thống (`không eval()`). Chỉ được bấm     │
│        3 thiết bị an toàn: Máy tính cơ học (`calculator`), Bảng quy đổi (`unit_convert`),   │
│        và Máy đếm văn bản (`text_stats`).                                                   │
│      • Nếu chuyên gia yêu cầu máy không tồn tại hoặc bấm sai nút, thủ kho không dập cầu     │
│        dao làm mất điện cả tòa nhà (`panic!`), mà trả lại phiếu báo lỗi ghi rõ nguyên nhân. │
│                                                                                             │
│   4. NHÂN VIÊN ĐIỀU PHỐI VÒNG LẶP (`mod engine` — `AgentLoop`):                             │
│      • Theo dõi tối đa `max_steps` nhịp trao đổi; luôn dán đúng mã biên nhận `call_id`      │
│        vào từng kết quả công cụ để chuyên gia tự sửa sai ở lượt tiếp theo.                  │
└─────────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn khớp nối này tạo thành một vòng phản hồi khép kín có ranh giới rõ ràng:
- **Bộ não (`LlmProvider`)** chỉ đề xuất hành động hoặc kết luận văn bản; nó không bao giờ tự thực thi phép tính hay chạm thẳng vào bộ nhớ của công cụ.
- **Sổ công cụ (`ToolRegistry`)** không biết mô hình ngôn ngữ phía sau là gì; nó chỉ nhận `JsonValue`, kiểm tra nghiêm ngặt điều kiện biên và luôn trả về `String` an toàn cho vòng lặp đọc lại.
- **Vòng lặp (`AgentLoop`)** giữ nhịp đồng bộ giữa hai bên, bảo đảm lịch sử hội thoại luôn đúng thứ tự giao thức và dừng an toàn nếu chạm trần `max_steps`.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Từ M00 Baseline Tới M01 Agent Loop: Giao thức Hội thoại & Chia Mượn Tham chiếu

Điểm khởi đầu của khóa học *Agent Harness* là đặt hai hàm cạnh nhau để chứng minh sự khác biệt giữa **một lần sinh văn bản** và **một vòng lặp điều phối**. Trong module `engine` của `code/ch121/src/main.rs`, phiên bản **M00 Baseline** được thu gọn thành `run_baseline`:

```rust,ignore
pub fn run_baseline<P: LlmProvider>(
    provider: &mut P,
    system_prompt: &str,
    task: &str,
) -> Result<BaselineReport, ProviderError> {
    let msgs = vec![Message::system(system_prompt), Message::user(task)];
    let resp = provider.chat(&msgs, &[])?;
    let answer = resp
        .content
        .unwrap_or_else(|| "(không có câu trả lời trực tiếp)".to_string());
    Ok(BaselineReport {
        answer,
        had_tool_calls: !resp.tool_calls.is_empty(),
        steps: 1,
    })
}
```

Quan sát tham số thứ hai của `provider.chat(&msgs, &[])`: đó là một lát cắt rỗng `&[]` thay cho danh sách lược đồ công cụ. Vì `run_baseline` không gửi `ToolSchema`, không có `ToolRegistry` và không có vòng lặp `for`, mọi sai sót số học ở câu trả lời đầu tiên đều trở thành kết quả cuối cùng với `steps = 1`.

Ngược lại, `AgentLoop<'a, P: LlmProvider>` biến cuộc hội thoại thành một **máy trạng thái đa lượt có giới hạn (`max_steps`)** như sơ đồ thực thi từng bước dưới đây:

```text
MÁY TRẠNG THÁI & DẤU VẾT THỰC THI CỦA `AgentLoop::run` (M01–M03)
──────────────────────────────────────────────────────────────────────────────────────────
  Khởi tạo:
    history = [ Message::system(system_prompt), Message::user(user_task) ]
    schemas = registry.schemas()   <── Lấy 1 lần trước vòng lặp, thứ tự chữ cái cố định!

  Lặp `step` từ 1 đến `config.max_steps`:
    │
    ├──► Gọi `provider.chat(&history, &schemas)?`
    │       (Nếu nhà cung cấp lỗi mạng/rỗng kịch bản -> thoát sớm `Err(ProviderError)`)
    │
    ├──► Nhánh A: `resp.tool_calls.is_empty()` == true
    │       ├─ Đẩy `Message::assistant_text(&answer)` vào `history`
    │       └─ Trả về `Ok(AgentOutcome::Completed { final_answer, steps_taken, history, trace })`
    │
    └──► Nhánh B: `resp.tool_calls` có N lời gọi [call_1, ..., call_N]
            ├─ 1. BẮT BUỘC đẩy `Message::assistant_tool_calls(note, resp.tool_calls)` TRƯỚC!
            │     (Giữ nguyên biến `last_message` nếu `note` không rỗng)
            ├─ 2. Với từng `call` theo đúng thứ tự:
            │     ├─ `output = registry.dispatch(&call.name, &call.arguments)`
            │     ├─ Ghi `StepRecord { step, tool_calls, tool_outputs }` vào `trace`
            │     └─ Đẩy `Message::tool_result(&call.id, output)` (khớp 1-1 `call.id`!)
            └─ Quay lại bước `step + 1` với `history` đã mang quan sát mới

  Nếu vượt quá `config.max_steps` mà vẫn chưa kết thúc:
    └──► Trả về `Ok(AgentOutcome::MaxStepsExceeded { steps_taken, history, last_message })`
```

Hai quyết định thiết kế trong `AgentLoop` mang đậm dấu ấn của hệ thống kiểu và bộ kiểm tra vay mượn (*Borrow Checker*) của Rust:

1. **Phân tách quyền mượn giữa `provider: &'a mut P` và `registry: &'a ToolRegistry`**: Khi thực thi vòng lặp, `provider.chat(...)` cần quyền mượn độc quyền `&mut P` vì `MockLlmProvider` phải rút phần tử khỏi `VecDeque` và ghi nhật ký `recorded_requests`, còn `OllamaTcpProvider` cần thao tác I/O mạng. Ngược lại, `registry` chỉ đóng vai trò bảng tra cứu tĩnh các công cụ đã đăng ký nên chỉ cần tham chiếu chia sẻ bất biến `&'a ToolRegistry`. Nhờ hai trường nằm tách biệt trên cấu trúc `AgentLoop<'a, P>`, trình biên dịch dễ dàng chứng minh hai tham chiếu không xung đột (*disjoint field borrows*), cho phép mượn `&mut *self.provider` và `&*self.registry` trong cùng thân vòng lặp mà không cần `RefCell` hay khóa `Mutex`.
2. **Bất biến thứ tự giao thức `(Assistant tool_calls -> Tool tool_result)` và vật liệu hóa `schemas` một lần**: Các API hội thoại tương thích OpenAI quy định nghiêm ngặt rằng mọi tin nhắn có vai `Role::Tool` phải đứng sau tin nhắn `Role::Assistant` chứa danh sách `tool_calls` và mang đúng `tool_call_id` khớp với `call.id`. Cấu trúc `AgentLoop::run` cưỡng chế quy tắc này ngay trong luồng lệnh: `history.push(Message::assistant_tool_calls(...))` luôn chạy trước vòng lặp `for call in &resp.tool_calls`. Đồng thời, vector `schemas = self.registry.schemas()` được lấy một lần duy nhất trước vòng lặp `for` vì `ToolRegistry` lưu bằng `BTreeMap` nên thứ tự danh sách công cụ luôn bất biến qua mọi lượt — nền tảng quan trọng để giữ ổn định tiền tố *KV-cache* khi bạn nâng cấp lên [Chương 86](chuong_86.md) và [Chương 124](chuong_124.md).

---

### 2. Bộ Phân Tích & Tuần Tự Hóa JSON RFC-8259 Thuần `std` (`mod json`)

Mọi giao tiếp giữa mô hình ngôn ngữ và công cụ đều đi qua định dạng JSON. Thay vì kéo vào hàng chục phụ thuộc ngoài như `serde` và `serde_json`, `ch121` tự xây dựng trọn vẹn module `json` theo chuẩn RFC-8259 bằng thuần `std` nhằm đạt hai mục tiêu: tương thích tuyệt đối với môi trường biên dịch WebAssembly tối giản và kiểm soát hoàn toàn mọi hành vi biên.

#### Tại sao chọn `BTreeMap` thay cho `HashMap` trong `JsonValue::Object`?

Trong Rust chuẩn, `std::collections::HashMap` sử dụng thuật toán băm SipHash-1-3 kèm hạt giống ngẫu nhiên `RandomState` sinh mới ở mỗi lần khởi chạy tiến trình để chống tấn công va chạm băm (*HashDoS*). Hệ quả là khi bạn tuần tự hóa một `HashMap` thành chuỗi JSON, thứ tự các khóa `"a"`, `"z"`, `"words"`, `"lines"` sẽ thay đổi ngẫu nhiên sau mỗi lần chạy chương trình! Điều này gây ra hai tai họa cho một khung tác tử:
- **Kiểm thử snapshot bị gãy ngẫu nhiên**: Một bài test so sánh chuỗi JSON thu được từ `TextStatsTool` không thể dựa vào phép so sánh chuỗi `==` nếu thứ tự trường nhảy lung tung.
- **Trượt bộ đệm tiền tố (*KV-Cache Miss*) và hỏng băm bộ nhớ đệm**: Chỉ cần hai trường trong phần mô tả `ToolSchema` đổi chỗ cho nhau giữa hai lượt chạy, toàn bộ tiền tố prompt phía sau vị trí thay đổi sẽ trượt cache hoàn toàn trên máy chủ suy luận LLM.

Ngược lại, `JsonValue::Object(BTreeMap<String, JsonValue>)` lưu khóa trên cây B có thứ tự từ điển tăng dần cố định. Dù đầu vào JSON viết `{"z":1,"a":2}` hay `{"a":2,"z":1}`, lời gọi `.to_json_string()` luôn xuất chính xác `{"a":2,"z":1}` trên mọi kiến trúc CPU từ x86-64, ARM64 tới `wasm32-wasip1`.

Hãy quan sát cách Rust bố trí dữ liệu của `JsonValue` và `Parser<'a>` trên Stack và Heap theo sơ đồ kiểu Aquascope dưới đây:

```text
BỐ CỤC BỘ NHỚ & QUYỀN SỞ HỮU [R W O] TRONG `parse_json(input: &str)`
──────────────────────────────────────────────────────────────────────────────────────────
  input: &str  (Fat Pointer: ptr | len)                       [ R  -  - ] (Chỉ đọc, 0 sao chép)
     │
     ▼
  Parser<'a> { bytes: input.as_bytes(), pos: 0, depth: 0 }
     │   (Mượn lát cắt byte `&'a [u8]`; dùng chỉ số `pos` nên không cấp phát `Vec<char>`)
     │
     ├──► Gặp `123.5` ──► JsonValue::Number(123.5)            (Nằm gọn trên Stack, 0 Heap)
     │
     ├──► Gặp `"rust"` ─► JsonValue::String(String)           [ R  W  O ]
     │                     Stack: { ptr | len=4 | cap=4 } ──► Heap: [ r | u | s | t ]
     │
     └──► Gặp `{"a":1}` ► JsonValue::Object(BTreeMap)         [ R  W  O ]
                           Stack: { root_ptr | len=1 }    ──► Heap: Node("a" -> Number(1.0))
```

#### Những cạm bẫy tinh vi của RFC-8259 đã được xử lý trong `Parser<'a>`

Nhìn lướt qua, phân tích JSON có vẻ dễ, nhưng đặc tả RFC-8259 ẩn chứa ít nhất bốn bẫy thực tế mà `code/ch121/src/main.rs` giải quyết tường minh:

1. **Phân tích trực tiếp trên lát cắt byte `&[u8]` và giải mã UTF-8 an toàn**: Thay vì gọi `input.chars().collect::<Vec<char>>()` (tốn `4` byte Heap cho mỗi ký tự thay vì duyệt tại chỗ), `Parser` giữ `bytes: &'a [u8]`. Khi gặp ký tự ASCII `< 0x80` trong chuỗi, bộ phân tích đẩy thẳng `first as char`. Khi gặp byte dẫn đầu đa byte `>= 0x80` (như chữ tiếng Việt `'ế'`), hàm `utf8_char_width(first)` xác định số byte (`2`, `3`, hoặc `4`) rồi kiểm tra lát cắt bằng `std::str::from_utf8` trước khi nối vào chuỗi kết quả, nhờ đó mọi ký tự UTF-8 hợp lệ được giữ nguyên vẹn mà không cắt rách biên ký tự.
2. **Giải mã cặp Surrogate UTF-16 (`\uD800`–`\uDFFF`)**: Các ký tự ngoài mặt phẳng cơ bản (*Basic Multilingual Plane*, mã điểm `> U+FFFF`), ví dụ biểu tượng con cua Rust `'🦀'` (`U+1F980`), thường được JSON biểu diễn bằng cặp escape surrogate `\uD83E\uDD80`. Nếu chỉ giải mã từng cụm 4 chữ số hex riêng lẻ, `char::from_u32(0xD83E)` sẽ trả về `None` vì các mã surrogate đơn lẻ không phải là Unicode scalar hợp lệ! Đoạn mã trong `parse_string` phát hiện dải high surrogate `0xD800..=0xDBFF`, bắt buộc phải có `\u` theo sau bởi low surrogate `0xDC00..=0xDFFF`, rồi ghép thành Unicode scalar chuẩn theo biểu thức `0x10000 + (((code - 0xD800) << 10) | (low - 0xDC00))`.
3. **Ngữ pháp số nghiêm ngặt và tuần tự hóa số nguyên sạch**: Chuẩn RFC-8259 cấm các số nguyên có số `0` đứng đầu như `01` (chỉ cho phép `0` đơn lẻ hoặc `1..=9` đi kèm chữ số kế tiếp) và cấm dấu chấm thập phân đứng chơ vơ như `1.` không có chữ số theo sau. Bộ phân tích `parse_number` kiểm tra đúng quy tắc này, giải mã cả số mũ khoa học (`1.5e2`, `-2e-1`) rồi kiểm tra `n.is_finite()` để chặn tràn `f64` thành vô cực. Ở chiều ngược lại, `write_compact` kiểm tra `!n.is_finite()` để xuất `"null"` (vì JSON không có `NaN` hay `Infinity`) và tự động rút gọn số nguyên trong khoảng `[-1e15, 1e15]` có phần lẻ bằng `0.0` thành dạng `i64` sạch sẽ (`42` thay vì `42.0`).
4. **Phòng thủ bom lồng ghép (`depth >= 128`) và rác ở đuôi chuỗi**: Mỗi khi bước vào `parse_array` hoặc `parse_object`, `self.depth` tăng lên `1` và giảm lại khi thoát dấu `]` hoặc `}`. Nếu `self.depth >= 128`, bộ phân tích từ chối ngay thay vì để đệ quy làm cạn bộ nhớ Stack của tiến trình. Cuối cùng, sau khi đọc xong giá trị gốc, `parse_json` bỏ qua khoảng trắng đuôi và xác minh `p.pos == p.bytes.len()` để bác bỏ mọi chuỗi thừa như `{"a":1} trailing`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát bốn đầu vào JSON dưới đây khi đưa qua `parse_json` và `.to_json_string()` trong `ch121`:
1. `r#"{"z":1,"a":"\uD83E\uDD80"}"#`
2. `r#"{"count":01}"#`
3. Chuỗi gồm `140` dấu `[` lồng với `140` dấu `]` (`"[".repeat(140) + &"]".repeat(140)`)
4. Giá trị nội bộ `JsonValue::Number(f64::NAN)` khi gọi `.to_json_string()`

Hãy dự đoán kết quả trả về cho từng trường hợp trước khi mở phần phân tích.

- **Phân tích**:
  1. Cặp `\uD83E\uDD80` là high surrogate `0xD83E` và low surrogate `0xDC00..=0xDFFF` (`0xDD80`), ghép thành `U+1F980` (`'🦀'`). Do `JsonValue::Object` dùng `BTreeMap`, khóa `"a"` được xếp trước `"z"`, nên `.to_json_string()` xuất chính xác `{"a":"🦀","z":1}`.
  2. Trả về `Err(JsonError)`! Sau khi `parse_number` đọc xong ký tự `'0'`, nó không đọc tiếp chữ số `'1'`. Khi quay về `parse_object`, parser kỳ vọng dấu `','` hoặc `'}'` nhưng lại gặp `'1'`, nên báo lỗi cú pháp theo đúng chuẩn RFC-8259 cấm số `0` dẫn đầu.
  3. Trả về `Err(JsonError { message: "JSON nesting depth exceeded 128", .. })`. Ở lớp ngoặc thứ `129` (`depth == 128`), `parse_value` chặn đệ quy ngay lập tức, bảo vệ hoàn toàn Call Stack trước tấn công từ chối dịch vụ.
  4. Chuẩn JSON không hỗ trợ `NaN` hay `Infinity`; hàm `write_compact` kiểm tra `!n.is_finite()` và xuất ra `"null"`, bảo đảm đầu ra luôn là JSON hợp lệ mà mọi bộ phân tích chuẩn đều đọc được.
</details>

---

### 3. Đường Nối `LlmProvider`, `MockLlmProvider` & Giao Thức HTTP/1.1 Trên `TcpStream` (`mod provider`)

Trong kiến trúc phần mềm, một **đường nối năng lực (*Seam*)** là ranh giới trừu tượng cho phép thay thế hoàn toàn hạ tầng bên dưới (mạng thật vs bộ mô phỏng ngoại tuyến) mà không cần sửa một dòng code nào trong vòng lặp điều phối `AgentLoop`. Trong `ch121`, ranh giới đó là trait chỉ có một phương thức duy nhất:

```rust,ignore
pub trait LlmProvider {
    fn chat(
        &mut self,
        messages: &[Message],
        tools: &[ToolSchema],
    ) -> Result<LlmResponse, ProviderError>;
}
```

#### Hai triển khai đối xứng: `MockLlmProvider` (WASM/CI) vs `OllamaTcpProvider` (Native `TcpStream`)

1. **`MockLlmProvider` — Hộp đen tất định phục vụ kiểm thử trắng**: Cấu trúc này giữ một hàng đợi `responses: VecDeque<LlmResponse>` (lấy ở đầu với độ phức tạp `O(1)` qua `pop_front`) cùng hai trường ghi vết công khai `recorded_requests: Vec<Vec<Message>>` và `recorded_tool_names: Vec<Vec<String>>`. Nhờ hai sổ ghi vết này, bộ test đơn vị không chỉ kiểm tra *kết quả cuối* của tác tử, mà còn kiểm chứng từng khung dữ liệu trao đổi: lượt 1 đã gửi đúng danh sách tên công cụ chưa, lượt 2 có mang thông điệp `Role::Tool` chứa chuỗi lỗi và đúng `tool_call_id` hay chưa. Khi hàng đợi cạn mà vòng lặp vẫn gọi tiếp, nhà cung cấp trả về `Err(ProviderError::EmptyScript)` rõ ràng.
2. **`OllamaTcpProvider` — Khách HTTP/1.1 thuần `std` cô lập khỏi WASM**: Mục tiêu biên dịch `wasm32-wasip1` (dùng để chạy mã nguồn trên trình duyệt) không cho phép mở socket mạng tùy ý bằng `std::net::TcpStream`. Do đó toàn bộ `OllamaTcpProvider` và nhánh `--ollama` trong `main()` đều nằm sau thuộc tính biên dịch có điều kiện `#[cfg(not(target_arch = "wasm32"))]`. Trên máy native, `OllamaTcpProvider::chat` tự tuần tự hóa payload OpenAI-compatible (`model`, `stream: false`, `messages`, và `tools` nếu không rỗng) thành chuỗi JSON, thiết lập `read_timeout` và `write_timeout` (`60` giây) để không bị treo vĩnh viễn khi máy chủ đứng, rồi ghi trực tiếp bản tin HTTP/1.1 thô vào `TcpStream`.

#### Ba chi tiết giao thức HTTP/1.1 và OpenAI dễ sai nhất

- **Độ dài `Content-Length` tính bằng byte (`payload.len()`), tuyệt đối không tính bằng `.chars().count()`**: Khi câu hỏi người dùng chứa tiếng Việt như `"Tính tổng RAM"`, mỗi ký tự có dấu chiếm `2`–`3` byte UTF-8. Đặc tả HTTP/1.1 quy định `Content-Length` là **số octet (byte)** của thân thông điệp. Dùng `payload.len()` trong Rust trả về chính xác số byte UTF-8; nếu viết nhầm `payload.chars().count()`, giá trị `Content-Length` sẽ nhỏ hơn độ dài thực tế, khiến máy chủ Ollama cắt cụt thẻ đóng JSON `}` ở cuối và trả lỗi `400 Bad Request`.
- **`Connection: close` và giải mã `Transfer-Encoding: chunked`**: Thay vì phải cài đặt máy trạng thái *HTTP Keep-Alive* phức tạp dựa vào `Content-Length` khi đọc luồng TCP, `OllamaTcpProvider` gửi header `Connection: close`. Máy chủ sẽ tự đóng chiều ghi ngay sau khi gửi hết phản hồi, giúp lệnh `stream.read_to_end(&mut raw)` kết thúc tự nhiên ở EOF. Với các máy chủ phản hồi theo chế độ `Transfer-Encoding: chunked` (tên header được kiểm tra không phân biệt hoa thường nhờ *let-chain* Rust 2024 `if let Some((k, v)) = line.split_once(':') && ...`), hàm `decode_chunked_body` bóc lần lượt từng đoạn:

```text
LUỒNG BYTE PHẢN HỒI HTTP/1.1 CHUNKED & GIẢI MÃ DOUBLE-ENCODED JSON
──────────────────────────────────────────────────────────────────────────────────────────
  [HTTP Head]  "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"
                  ├─ Tìm `\r\n\r\n` tách phần đầu và phần thân
                  └─ Quét status code = 200; bật cờ `is_chunked = true`

  [Chunk 1]    "23\r\n{\"choices\":[{\"finish_reason\":\"stop\",\r\n"
                  └─ Đọc hex "23" (35 byte) ──► chép đúng 35 byte vào `out`, nhảy qua `\r\n`

  [Chunk 2]    "2d\r\n\"message\":{\"role\":\"assistant\",\"content\":\"OK\"}}]}\r\n"
                  └─ Đọc hex "2d" (45 byte) ──► nối tiếp vào `out`

  [Chunk End]  "0\r\n\r\n"
                  └─ Độ dài == 0 ──► dừng sạch, trả về chuỗi JSON hợp nhất!

  [OpenAI ToolCall Payload] (Lớp JSON lồng chuỗi)
    "function": { "name": "calculator", "arguments": "{\"expression\":\"5*5\"}" }
                                                       ▲
                                                       └── `JsonValue::String`, cần gọi
                                                           `parse_json(s)` lần 2 để bóc thành
                                                           `JsonValue::Object` định kiểu!
```

- **Bóc lớp JSON lồng chuỗi trong `function.arguments`**: Một đặc thù nổi tiếng của định dạng OpenAI Chat Completions là trường `arguments` bên trong `tool_calls[i].function` không phải là một đối tượng JSON trực tiếp mà là **một chuỗi văn bản chứa JSON đã được escape** (`"{\"expression\":\"5*5\"}"`). Hàm `parse_openai_chat_completion` xử lý linh hoạt cả hai dạng: nếu là `JsonValue::String(s)`, nó gọi `parse_json(s)` lần thứ hai để thu về `JsonValue::Object`; nếu nhà cung cấp đã trả sẵn `JsonValue::Object` thì giữ nguyên; còn nếu LLM sinh ra chuỗi JSON tham số bị lỗi cú pháp, hàm tự hạ cánh an toàn về `JsonValue::object(vec![])` thay vì làm hỏng cả lượt gọi — nhường quyền báo lỗi thiếu tham số cho `ToolRegistry::dispatch` để mô hình đọc và tự sửa ở lượt kế tiếp.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Giả sử bạn gửi yêu cầu qua `OllamaTcpProvider` chứa câu hỏi tiếng Việt `"Đổi 6 GB sang MB"` và máy chủ Ollama trả về phản hồi có header `Transfer-Encoding: chunked` với một `tool_call` mà trường `function.arguments` có giá trị chuỗi `"{\"value\":6,\"from\":\"gb\",\"to\":\"mb\"}"` (hoặc một chuỗi hỏng `"{value: 6"`).

1. Điều gì xảy ra nếu lập trình viên sửa `payload.len()` thành `payload.chars().count()` trong header `Content-Length`?
2. Tại sao `decode_chunked_body` lại cắt chuỗi `size_line.split(';').next()` trước khi gọi `usize::from_str_radix(..., 16)`?
3. Khi `function.arguments` nhận chuỗi hỏng `"{value: 6"`, vì sao `parse_openai_chat_completion` chọn trả về đối tượng rỗng thay vì `Err(ProviderError::InvalidResponse)`?

- **Phân tích**:
  1. Chuỗi `"Đổi 6 GB sang MB"` có `16` ký tự Unicode (`chars().count()`), nhưng vì `'Đ'` (`2` byte) và `'ổ'` (`3` byte) là ký tự đa byte nên tổng số byte UTF-8 (`.len()`) lớn hơn `16`. Nếu ghi `Content-Length` bằng số ký tự, máy chủ chỉ đọc bấy nhiêu byte đầu rồi dừng, làm phần đuôi JSON bị cắt cụt và gây lỗi `400 Bad Request`.
  2. Theo RFC 9112 (HTTP/1.1), dòng kích thước chunk có thể đính kèm phần mở rộng sau dấu chấm phẩy (ví dụ `2a;ext=val\r\n`). Việc tách `.split(';').next()` giúp bộ phân tích bỏ qua chunk extension hợp lệ mà vẫn đọc đúng số byte thập lục phân `2a`.
  3. Khi LLM tự sinh sai cú pháp JSON trong `arguments`, hạ cánh về `JsonValue::object(vec![])` giúp vòng lặp tác tử **không bị chết yểu bởi `ProviderError`**. Ngay sau đó, `ToolRegistry::dispatch` gọi `UnitConvertTool::execute(&empty_obj)`, phát hiện thiếu trường `'value'`, rồi trả `"Error [tool=unit_convert]: invalid arguments: missing numeric 'value'"` vào `Role::Tool`. LLM nhìn thấy thông báo lỗi rõ ràng này và tự viết lại JSON hợp lệ ở lượt tiếp theo!
</details>

---

### 4. Máy Tính Đệ Quy Xuống An Toàn, Vtable `Box<dyn Tool>` & `ToolRegistry` (`mod tools`)

Một nguyên tắc bất di bất dịch trong **Kỹ nghệ Bộ khung (*Harness Engineering*)** là: *mô hình ngôn ngữ chỉ nhìn thấy tên, mô tả và lược đồ JSON (`ToolSchema`); tuyệt đối không bao giờ trao cho nó quyền thực thi mã tùy ý*.

#### Tại sao `eval_math_expr` đánh bại `eval()`?

Khi viết công cụ máy tính bằng Python, nhiều lập trình viên dùng `eval(expression)`. Ngay cả khi đặt bộ lọc thô sơ, những lỗ hổng phản chiếu như `__import__('os').popen('id').read()` vẫn thường xuyên qua mặt được danh sách chặn. Trong `ch121`, hàm `eval_math_expr` thay thế hoàn toàn cơ chế thông dịch động bằng một **bộ phân tích đệ quy xuống (Recursive Descent Parser)** cài đặt đúng văn phạm phi ngữ cảnh (CFG) ba tầng ưu tiên toán tử:

```text
Expr   := Term   ( ('+' | '-') Term )*         // Ưu tiên thấp nhất (trái -> phải)
Term   := Factor ( ('*' | '/' | '%') Factor )* // Ưu tiên trung bình (trái -> phải)
Factor := ('+' | '-') Factor                   // Dấu đơn ngôi (+5, -5)
        | '(' Expr ')'                         // Nhóm ngoặc (tăng depth, chặn >= 64)
        | Number                               // Số thực thập phân (chữ số & tối đa 1 dấu '.')
```

Ba rào chắn bảo vệ được gài trực tiếp vào `MathParser<'a>`:
- **Không có cơ chế định danh hay gọi hàm**: Bộ phân tích chỉ chấp nhận chữ số, dấu chấm, khoảng trắng, ngoặc đơn và 5 toán tử số học (`+`, `-`, `*`, `/`, `%`). Mọi ký tự khác lập tức trả về `ToolError::InvalidArguments("unexpected character ...")`.
- **Chặn chia/modulo cho `0.0` và kiểm tra kết quả hữu hạn**: Thay vì để phép chia `10.0 / 0.0` trong IEEE-754 lặng lẽ tạo ra `f64::INFINITY` hay `0.0 / 0.0` tạo `NaN` đánh lừa LLM, `parse_term` trả `Err(ToolError::ExecutionFailed("division by zero"))` hoặc `"modulo by zero"`, và `eval_math_expr` kiểm tra lại `!val.is_finite()` ở cuối cùng.
- **Chặn tràn ngăn xếp do ngoặc sâu (`depth >= 64`) và rác ở đuôi**: Mỗi lần gặp `'('`, `self.depth` tăng `1`; chạm ngưỡng `64` sẽ dừng an toàn bằng `ToolError::InvalidArguments` thay vì sập stack. Sau khi thoát `parse_expr()`, nếu vẫn còn ký tự thừa như `"2 + 3 abc"`, hàm từ chối ngay vì `parser.pos != parser.bytes.len()`.

#### Kiến trúc bộ nhớ `ToolRegistry`: Fat Pointer, Vtable tĩnh & Đa hình `dyn Tool`

Mọi công cụ trong `ch121` đều thực thi trait `Tool`:

```rust,ignore
pub trait Tool {
    fn schema(&self) -> ToolSchema;
    fn execute(&self, args: &JsonValue) -> Result<String, ToolError>;
}
```

Để chứa nhiều kiểu công cụ khác nhau (`CalculatorTool`, `UnitConvertTool`, `TextStatsTool`, cộng thêm công cụ người dùng tự đăng ký) bên trong cùng một sổ đăng ký, `ToolRegistry` lưu chúng dưới dạng `tools: BTreeMap<String, Box<dyn Tool>>`. Hãy quan sát bố cục bộ nhớ thực tế của sổ đăng ký này:

```text
BỐ CỤC BỘ NHỚ `ToolRegistry` (STACK, HEAP & BẢNG PHƯƠNG THỨC ẢO .RODATA)
──────────────────────────────────────────────────────────────────────────────────────────
  STACK (`ToolRegistry`)                 HEAP (BTreeMap Nodes)           .RODATA (Vtable Tĩnh)
  ┌─────────────────────────────┐
  │ tools: BTreeMap<String,     │
  │          Box<dyn Tool>>     │──► Node 0: key = "calculator"
  └─────────────────────────────┘     val = FatPtr(data_ptr, vptr) ────► Vtable<CalculatorTool>
                                            (data_ptr: ZST, 0B Heap!)     { drop, size, align,
                                                                            schema, execute }
                                     Node 1: key = "text_stats"
                                      val = FatPtr(data_ptr, vptr) ────► Vtable<TextStatsTool>
                                                                          { drop, size, align,
                                     Node 2: key = "unit_convert"           schema, execute }
                                      val = FatPtr(data_ptr, vptr) ────► Vtable<UnitConvertTool>
                                                                          { drop, size, align,
                                                                            schema, execute }
```

Sơ đồ trên làm sáng tỏ ba đặc tính kỹ thuật cốt lõi của Rust:
1. **Con trỏ béo 2 từ (`Box<dyn Tool>`) và ZST không cấp phát dữ liệu thừa**: Vì các kiểu triển khai `Tool` khác nhau có kích thước khác nhau (hoặc bằng `0` byte như `CalculatorTool` — *Zero-Sized Type*), ta không thể đặt `dyn Tool` trực tiếp trong `BTreeMap` (`E0277`) mà phải bọc qua `Box<dyn Tool>`. Con trỏ béo này gồm 2 từ (`16` byte trên 64-bit, `8` byte trên `wasm32`): con trỏ dữ liệu và con trỏ tới bảng phương thức ảo *vtable* tĩnh nằm sẵn trong phân vùng `.rodata`. Với ZST như `CalculatorTool`, Rust thậm chí không xin thêm bất kỳ byte dữ liệu nào trên Heap cho phần thân struct!
2. **Điều kiện tương thích đối tượng (`dyn`-compatibility)**: Vì mỗi *vtable* phải chứa một số lượng con trỏ hàm cố định tại thời điểm biên dịch, trait `Tool` không được phép chứa phương thức có tham số kiểu generic (`fn parse<T>(&self)`) hay trả về `Self`. Nếu vi phạm, trình biên dịch lập tức báo lỗi `E0038`.
3. **Thứ tự từ điển tất định & Cơ chế `dispatch` không hoảng loạn**: `BTreeMap` bảo đảm `registry.names()` luôn trả về `["calculator", "text_stats", "unit_convert"]` và `registry.schemas()` luôn cố định thứ tự truyền lên LLM. Khi `AgentLoop` gọi `registry.dispatch(&call.name, &call.arguments)`, mọi `Err(ToolError)` từ `dispatch_result` (kể cả `NotFound`, `InvalidArguments`, hay `ExecutionFailed`) được chuyển hóa thành chuỗi có cấu trúc `"Error [tool={name}]: {err}"`. Nhờ vậy, một lỗi ngớ ngẩn của mô hình ngôn ngữ trở thành một dữ liệu quan sát hữu ích ở lượt hội thoại kế tiếp thay vì giết chết tiến trình.

Hai công cụ còn lại trong `ToolRegistry::with_defaults()` cũng minh họa kỷ luật định kiểu chặt chẽ:
- **`UnitConvertTool`**: Xử lý tách biệt phép chuyển đổi nhiệt độ theo phương trình tuyến tính (`c`, `f`, `k`, có hệ số cộng bù `+32` và `+273.15` nên không thể dùng phép nhân tỷ lệ đơn thuần) khỏi bảng tra hệ số thống nhất `FACTORS` cho ba nhóm tách rời: `length`, `mass`, và `data` (dữ liệu nhị phân tính theo bội `1024.0` — `b`, `kb`, `mb`, `gb`). Thử đổi chéo nhóm như `kg -> km` bị chặn ngay bằng `ToolError::InvalidArguments`.
- **`TextStatsTool`**: Đếm số từ tách theo khoảng trắng (`words`), số từ phân biệt không tính hoa thường qua `BTreeSet<String>` (`unique_words`), số dòng (`lines`), và đặc biệt đếm số ký tự Unicode bằng `text.chars().count()` thay vì `text.len()` (đếm byte thô) — tránh đếm sai gấp 2–3 lần trên văn bản tiếng Việt có dấu!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xét hai tình huống trên `tools` và `engine`:
1. Khi gọi `eval_math_expr("-5 + (12 / 3) % 3")`, thứ tự thực thi qua các hàm `parse_expr` -> `parse_term` -> `parse_factor` diễn ra như thế nào và kết quả bằng bao nhiêu?
2. Trong `demo_offline()`, ở lượt 1, mô hình gọi đồng thời hai công cụ `nonexistent_tool` và `calculator("4 * 1.5")`. Tại sao vòng lặp không dừng lại ở công cụ đầu tiên bị lỗi, và lượt 2 nhìn thấy gì trong `history`?
3. Nếu ai đó thêm dòng `fn inspect_as<T>(&self) -> Option<T>;` vào `pub trait Tool`, `ToolRegistry` sẽ gặp lỗi biên dịch nào?

- **Phân tích**:
  1. `parse_expr` gọi `parse_term` -> `parse_factor`, đọc dấu `'-'` đơn ngôi rồi gọi lại `parse_factor` đọc `5` được `-5.0`. Quay lại `parse_expr` gặp `'+'`, tiếp tục gọi `parse_term` để tính vế phải `(12 / 3) % 3`: `parse_factor` gặp `'('` nên tăng `depth`, tính `12 / 3 = 4.0`, đóng ngoặc giảm `depth`, rồi `parse_term` gặp `'%'` nên tính `4.0 % 3.0 = 1.0`. Cuối cùng `parse_expr` cộng `-5.0 + 1.0 = -4.0`.
  2. Vì `AgentLoop::run` duyệt `for call in &resp.tool_calls` và gọi `self.registry.dispatch(...)` (hàm trả `String` không bao giờ trả `Err` hay `panic!`), công cụ 1 sinh chuỗi `"Error [tool=nonexistent_tool]: unknown tool 'nonexistent_tool'"` còn công cụ 2 vẫn chạy bình thường ra `"6"`. Cả hai kết quả được đóng gói thành hai `Message::tool_result` gắn đúng `call_1` và `call_2`, bảo toàn 100% tính toàn vẹn giao thức cho lượt 2.
  3. Trình biên dịch báo lỗi **`E0038: the trait Tool is not dyn compatible`** tại kiểu `Box<dyn Tool>` vì một phương thức generic `<T>` không thể được cố định kích thước vào bảng phương thức ảo *vtable* tĩnh (trừ khi gắn ràng buộc `where Self: Sized` để loại nó khỏi đối tượng trait).
</details>

---

### 5. Đối Chiếu Liên Ngôn Ngữ & Chuẩn Mực Rust 2024 (*Effective Rust*)

Bảng đối chiếu dưới đây lý giải vì sao kiến trúc `ch121` loại bỏ được cả lớp lỗi runtime vốn phổ biến khi viết tác tử AI trên `C/C++`, `Python` hay `Go`:

| Khía cạnh thiết kế | `C / C++` | `Python` (`agent-harness-course` gốc) | `Go` | `Rust 2024` (`ch121`) |
|---|---|---|---|---|
| **Tuần tự hóa JSON & Thứ tự khóa** | Thư viện ngoài (`nlohmann::json`), dễ tràn bộ đệm nếu tự viết `char*` | `dict` giữ thứ tự chèn nhưng dễ lẫn kiểu động; `json.dumps(..., sort_keys=True)` phải nhớ bật | `map[string]any` cố ý **xáo trộn ngẫu nhiên** thứ tự khóa khi duyệt | `JsonValue::Object(BTreeMap)` **bắt buộc thứ tự từ điển tất định** ngay ở cấu trúc dữ liệu |
| **Tính toán biểu thức số học** | Tự viết hoặc nhúng Lua/exprtk; con trỏ sai dễ *Use-After-Free* | Hay lạm dụng `eval(expr)` gây nguy cơ **thực thi mã tùy ý (RCE)** | Không có `eval`; phải viết tay parser hoặc kéo package ngoài | Bộ phân tích đệ quy xuống **CFG 3 tầng** có trần độ sâu `64`, an toàn bộ nhớ tuyệt đối |
| **Đa hình Công cụ & Lỗi gọi hàm** | Đa hình qua con trỏ ảo thủ công, rò rỉ bộ nhớ nếu quên `virtual ~Tool()` | Duck typing; gọi sai trường hoặc thiếu công cụ nổ ngoại lệ `KeyError`/`TypeError` | `interface{}` / `any` cần ép kiểu thủ công ở mọi nơi | `Box<dyn Tool>` + `enum ToolError` -> `dispatch` luôn trả chuỗi lỗi chuẩn không panic |
| **Quản lý lịch sử hội thoại** | Mảng động con trỏ dễ sai vòng đời và mất bộ nhớ | `list[dict]` tự do: dễ quên `tool_call_id` hoặc viết nhầm `"roel"` | `[]Message` struct nhưng thiếu `enum` tổng kiểm tra đầy đủ nhánh | `enum Role` + `Message` builders cưỡng chế ghép cặp `Assistant` và `Tool` lúc biên dịch |
| **Cô lập Mạng & Chạy trên WASM** | Khó biên dịch chéo mượt giữa native socket và WASI | Không chạy trực tiếp thuần `stdlib` trong WASI nhẹ trên trình duyệt | Có WASI nhưng runtime GC làm phình kích thước tệp `.wasm` | `#[cfg(not(target_arch = "wasm32"))]` tách `OllamaTcpProvider`, lõi `ch121` chạy mượt trên `wasm32-wasip1` |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `HashMap` cho dữ liệu JSON hoặc lược đồ gửi LLM**:
   - ❌ **Đối mẫu**: Lưu `JsonValue::Object(HashMap<String, JsonValue>)` hoặc bảng công cụ bằng `HashMap<String, Box<dyn Tool>>` -> mỗi lần chạy chương trình lại sinh ra chuỗi JSON và danh sách tool khác thứ tự, làm hỏng kiểm thử snapshot và trượt toàn bộ *KV-cache* tiền tố.
   - ✅ **Chuẩn mực**: Dùng **`BTreeMap`** cho cả `JsonValue::Object` lẫn `ToolRegistry::tools` để mọi đầu ra JSON và thứ tự `ToolSchema` luôn tất định 100%.
2. **Đo `Content-Length` bằng số ký tự hoặc gọi `eval` cho biểu thức**:
   - ❌ **Đối mẫu**: Viết `format!("Content-Length: {}", body.chars().count())` (cắt cụt JSON tiếng Việt có dấu trên socket HTTP) hoặc giao chuỗi từ LLM cho trình thông dịch lệnh.
   - ✅ **Chuẩn mực**: Luôn dùng **`body.len()`** (byte UTF-8) cho độ dài giao thức mạng và phân tích biểu thức số học bằng **văn phạm đệ quy xuống có giới hạn độ sâu**.
3. **Dùng `.unwrap()` / `panic!` khi công cụ nhận sai tham số từ LLM**:
   - ❌ **Đối mẫu**: `let expr = args.get("expression").unwrap().as_str().unwrap();` — chỉ một lần mô hình gửi sai tên khóa là đánh sập cả máy chủ.
   - ✅ **Chuẩn mực**: Tách `dispatch_result(...) -> Result<String, ToolError>` và bọc bằng `dispatch(...) -> String` trả thông điệp `"Error [tool=...]: ..."` vào `Message::tool_result` để LLM tự sửa sai.
4. **Trộn lẫn lời gọi mạng `TcpStream` trực tiếp vào trong `AgentLoop`**:
   - ❌ **Đối mẫu**: Viết cứng kết nối HTTP vào thân vòng lặp `AgentLoop::run`, khiến bộ kiểm thử không thể chạy khi mất mạng hoặc trên `wasm32-wasip1`.
   - ✅ **Chuẩn mực**: Trừu tượng hóa qua `trait LlmProvider`, tiêm `MockLlmProvider` cho mọi bài kiểm thử đơn vị tất định và đặt `OllamaTcpProvider` sau `#[cfg(not(target_arch = "wasm32"))]`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc thụ động hàng nghìn dòng mã nguồn cùng lúc, hãy chạy lần lượt **5 thí nghiệm độc lập** dưới đây (mỗi đoạn đều biên dịch và chạy ngay bằng `rustc --edition 2024`) để tự tay kiểm chứng từng khớp nối kiến trúc trước khi mở toàn bộ crate `code/ch121/src/main.rs`.

### Thí nghiệm 1: Đối Chiếu M00 (Gọi 1 Lần) Với M01 (Vòng Lặp Có Phản Hồi)

Thí nghiệm này mô phỏng sự khác biệt giữa việc chỉ gọi mô hình một lần không công cụ và một vòng lặp 2 bước nơi `Agent` yêu cầu tra cứu trước khi chốt câu trả lời.

```rust
use std::collections::VecDeque;

#[derive(Debug, Clone)]
enum TurnReply {
    UseTool { id: String, expr: String },
    Final(String),
}

fn run_single_shot(replies: &mut VecDeque<TurnReply>) -> String {
    match replies.pop_front().unwrap() {
        TurnReply::Final(text) => text,
        TurnReply::UseTool { .. } => "Không có vòng lặp để thực thi công cụ!".to_string(),
    }
}

fn run_mini_loop(replies: &mut VecDeque<TurnReply>, max_steps: usize) -> Vec<String> {
    let mut history = vec!["User: Tính 4 * 1536 MB".to_string()];
    for step in 1..=max_steps {
        match replies.pop_front() {
            Some(TurnReply::UseTool { id, expr }) => {
                let result = if expr == "4 * 1536" { "6144" } else { "Error: unknown" };
                history.push(format!("Step {step} Tool({id}): {expr} => {result}"));
            }
            Some(TurnReply::Final(ans)) => {
                history.push(format!("Step {step} Final: {ans}"));
                return history;
            }
            None => break,
        }
    }
    history
}

fn main() {
    let mut baseline = VecDeque::from([TurnReply::Final("Ước lượng khoảng 6000 MB".into())]);
    println!("[M00] {}", run_single_shot(&mut baseline));

    let mut scripted = VecDeque::from([
        TurnReply::UseTool { id: "c1".into(), expr: "4 * 1536".into() },
        TurnReply::Final("Tổng dung lượng chính xác là 6144 MB.".into()),
    ]);
    let trace = run_mini_loop(&mut scripted, 4);
    assert_eq!(trace.len(), 3);
    for line in trace {
        println!("[M01] {line}");
    }
}
```

### Thí nghiệm 2: Khóa Tất Định Với `BTreeMap` & Giải Mã Cặp Surrogate UTF-16

Thí nghiệm nhỏ kiểm chứng tính bất biến thứ tự khóa của `BTreeMap` khi xuất JSON và công thức ghép cặp high/low surrogate UTF-16 để khôi phục ký tự ngoài mặt phẳng cơ bản như `'🦀'`.

```rust
use std::collections::BTreeMap;

fn decode_surrogate_pair(high: u16, low: u16) -> Option<char> {
    if !(0xD800..=0xDBFF).contains(&high) || !(0xDC00..=0xDFFF).contains(&low) {
        return None;
    }
    let cp = 0x10000 + (((high as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
    char::from_u32(cp)
}

fn serialize_object(map: &BTreeMap<String, String>) -> String {
    let entries: Vec<String> = map
        .iter()
        .map(|(k, v)| format!("\"{k}\":\"{v}\""))
        .collect();
    format!("{{{}}}", entries.join(","))
}

fn main() {
    let crab = decode_surrogate_pair(0xD83E, 0xDD80).expect("surrogate pair hợp lệ");
    assert_eq!(crab, '🦀');

    let mut obj = BTreeMap::new();
    obj.insert("z_last".to_string(), "1".to_string());
    obj.insert("a_icon".to_string(), crab.to_string());

    // BTreeMap luôn đưa "a_icon" lên trước "z_last" bất kể thứ tự chèn
    let json = serialize_object(&obj);
    assert_eq!(json, r#"{"a_icon":"🦀","z_last":"1"}"#);
    println!("JSON tất định: {json}");
}
```

### Thí nghiệm 3: Văn Phạm Đệ Quy Xuống 3 Tầng Cho `CalculatorTool` (Không `eval`)

Thí nghiệm này cài đặt rút gọn đầy đủ thứ tự ưu tiên `+`/`-`, `*`/`/`, dấu ngoặc và chặn chia cho `0` bằng bộ phân tích đệ quy xuống thuần `std`.

```rust
struct MiniMath<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> MiniMath<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_expr(&mut self) -> Result<f64, &'static str> {
        let mut lhs = self.parse_term()?;
        loop {
            self.skip_ws();
            match self.bytes.get(self.pos).copied() {
                Some(b'+') => { self.pos += 1; lhs += self.parse_term()?; }
                Some(b'-') => { self.pos += 1; lhs -= self.parse_term()?; }
                _ => return Ok(lhs),
            }
        }
    }

    fn parse_term(&mut self) -> Result<f64, &'static str> {
        let mut lhs = self.parse_factor()?;
        loop {
            self.skip_ws();
            match self.bytes.get(self.pos).copied() {
                Some(b'*') => { self.pos += 1; lhs *= self.parse_factor()?; }
                Some(b'/') => {
                    self.pos += 1;
                    let rhs = self.parse_factor()?;
                    if rhs == 0.0 { return Err("division by zero"); }
                    lhs /= rhs;
                }
                _ => return Ok(lhs),
            }
        }
    }

    fn parse_factor(&mut self) -> Result<f64, &'static str> {
        if self.depth >= 64 { return Err("depth exceeded"); }
        self.skip_ws();
        match self.bytes.get(self.pos).copied() {
            Some(b'(') => {
                self.pos += 1;
                self.depth += 1;
                let inner = self.parse_expr()?;
                self.depth -= 1;
                self.skip_ws();
                if self.bytes.get(self.pos).copied() != Some(b')') {
                    return Err("missing ')'");
                }
                self.pos += 1;
                Ok(inner)
            }
            Some(b'0'..=b'9') => {
                let start = self.pos;
                while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                    self.pos += 1;
                }
                std::str::from_utf8(&self.bytes[start..self.pos])
                    .unwrap()
                    .parse::<f64>()
                    .map_err(|_| "bad number")
            }
            _ => Err("unexpected token"),
        }
    }
}

fn eval_safe(s: &str) -> Result<f64, &'static str> {
    let mut p = MiniMath { bytes: s.as_bytes(), pos: 0, depth: 0 };
    let v = p.parse_expr()?;
    p.skip_ws();
    if p.pos != p.bytes.len() { return Err("trailing token"); }
    Ok(v)
}

fn main() {
    assert_eq!(eval_safe("2 + 3 * (4 + 6)"), Ok(32.0));
    assert_eq!(eval_safe("10 / (5 - 5)"), Err("division by zero"));
    assert_eq!(eval_safe("rm_rf()"), Err("unexpected token"));
    println!("Safe parser OK: 2 + 3 * (4 + 6) = {}", eval_safe("2 + 3 * (4 + 6)").unwrap());
}
```

### Thí nghiệm 4: Đa Hình `Box<dyn Tool>` & Phục Hồi Lỗi An Toàn Trong `Registry`

Thí nghiệm này minh họa cách hai struct khác nhau được lưu chung trong `BTreeMap<String, Box<dyn MiniTool>>` và cách hàm `dispatch` biến mọi lỗi thành chuỗi phản hồi thay vì `panic!`.

```rust
use std::collections::BTreeMap;

trait MiniTool {
    fn name(&self) -> &'static str;
    fn run(&self, arg: &str) -> Result<String, String>;
}

struct DoubleTool;
impl MiniTool for DoubleTool {
    fn name(&self) -> &'static str { "double" }
    fn run(&self, arg: &str) -> Result<String, String> {
        let n: i64 = arg.trim().parse().map_err(|_| format!("'{arg}' is not an integer"))?;
        Ok((n * 2).to_string())
    }
}

struct UpperTool;
impl MiniTool for UpperTool {
    fn name(&self) -> &'static str { "upper" }
    fn run(&self, arg: &str) -> Result<String, String> {
        if arg.is_empty() { return Err("empty text".into()); }
        Ok(arg.to_uppercase())
    }
}

struct MiniRegistry(BTreeMap<&'static str, Box<dyn MiniTool>>);

impl MiniRegistry {
    fn register<T: MiniTool + 'static>(&mut self, tool: T) {
        self.0.insert(tool.name(), Box::new(tool));
    }
    fn dispatch(&self, name: &str, arg: &str) -> String {
        match self.0.get(name) {
            Some(tool) => match tool.run(arg) {
                Ok(out) => out,
                Err(e) => format!("Error [tool={name}]: {e}"),
            },
            None => format!("Error [tool={name}]: unknown tool '{name}'"),
        }
    }
}

fn main() {
    let mut reg = MiniRegistry(BTreeMap::new());
    reg.register(UpperTool);
    reg.register(DoubleTool);

    let keys: Vec<&str> = reg.0.keys().copied().collect();
    assert_eq!(keys, vec!["double", "upper"]);
    assert_eq!(reg.dispatch("double", "21"), "42");
    assert_eq!(reg.dispatch("double", "abc"), "Error [tool=double]: 'abc' is not an integer");
    assert_eq!(reg.dispatch("drop_db", "*"), "Error [tool=drop_db]: unknown tool 'drop_db'");
    println!("Registry OK: {:?} -> {}", keys, reg.dispatch("upper", "rust 2024"));
}
```

### Thí nghiệm 5: Giải Mã Phản Hồi HTTP/1.1 `Transfer-Encoding: chunked`

Thí nghiệm cuối ghép nối hai mảnh hex HTTP chunked lại thành thân thông điệp hoàn chỉnh không cần bất kỳ crate mạng ngoài nào.

```rust
fn decode_chunked(raw: &[u8]) -> Result<String, &'static str> {
    let mut idx = 0;
    let mut out = Vec::new();
    while idx < raw.len() {
        let line_end = raw[idx..]
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or("missing CRLF")?;
        let line = std::str::from_utf8(&raw[idx..idx + line_end]).map_err(|_| "bad utf8")?;
        let hex = line.split(';').next().unwrap_or("").trim();
        let len = usize::from_str_radix(hex, 16).map_err(|_| "bad hex")?;
        idx += line_end + 2;
        if len == 0 {
            return String::from_utf8(out).map_err(|_| "body not utf8");
        }
        if idx + len > raw.len() {
            return Err("truncated chunk");
        }
        out.extend_from_slice(&raw[idx..idx + len]);
        idx += len;
        if raw[idx..].starts_with(b"\r\n") {
            idx += 2;
        }
    }
    Err("missing zero chunk")
}

fn main() {
    let p1 = r#"{"ok":"#;
    let p2 = r#"true,"msg":"Xin chào"}"#;
    let wire = format!("{:x};tag=1\r\n{}\r\n{:x}\r\n{}\r\n0\r\n\r\n", p1.len(), p1, p2.len(), p2);
    let body = decode_chunked(wire.as_bytes()).expect("chunked parse");
    assert_eq!(body, r#"{"ok":true,"msg":"Xin chào"}"#);
    println!("Decoded chunked body: {body}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([code/ch121/src/main.rs](code/ch121/src/main.rs))**: Chứa trọn vẹn động cơ 4 module thuần `std` (`2.020` dòng, `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]`, `22` unit tests tất định). Bảng dưới đây định vị nhanh từng phân hệ trong crate:

| Phân hệ trong `code/ch121/src/main.rs` | Các kiểu & hàm công khai chính | Trách nhiệm cốt lõi |
|---|---|---|
| **`mod json`** | `JsonValue`, `JsonError`, `parse_json`, `escape_json_string` | Phân tích/tuần tự hóa RFC-8259 với `BTreeMap` tất định, surrogate UTF-16 và trần độ sâu `128` |
| **`mod provider`** | `Role`, `ToolCall`, `Message`, `ToolSchema`, `LlmResponse`, `ProviderError`, `LlmProvider`, `MockLlmProvider`, `OllamaTcpProvider`, `decode_chunked_body`, `parse_http_response`, `parse_openai_chat_completion` | Tách biệt hoàn toàn logic vòng lặp khỏi tầng truyền tải; hỗ trợ test mô phỏng ngoại tuyến và `TcpStream` HTTP/1.1 |
| **`mod tools`** | `ToolError`, `Tool`, `ToolRegistry`, `eval_math_expr`, `CalculatorTool`, `UnitConvertTool`, `TextStatsTool` | Sổ công cụ đa hình `Box<dyn Tool>`, máy tính đệ quy xuống thay `eval`, chuyển đổi đơn vị & thống kê UTF-8 |
| **`mod engine`** | `BaselineReport`, `run_baseline`, `AgentConfig`, `StepRecord`, `AgentOutcome`, `AgentLoop` | Đối chiếu M00 (`steps = 1`) với M01–M03 vòng lặp đa lượt có hồi phục lỗi và giới hạn `max_steps` |
| **`demo_offline`, `main`, `mod tests`** | `22` unit tests bao phủ toàn bộ 4 module | Chạy so sánh M00 vs M01–M03 ngay lập tức ngoại tuyến hoặc kết nối Ollama thật qua `--ollama` |

### Thực hành chạy & kiểm chứng `ch121`

Chạy minh họa ngoại tuyến và toàn bộ 22 unit tests (không cần mạng hay Ollama):

```bash
cd code
cargo run -p ch121
cargo test -p ch121
```

Hoặc kiểm chứng độc lập bằng `rustc` (Edition 2024, mọi cảnh báo đều coi là lỗi):

```bash
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch121 code/ch121/src/main.rs && /tmp/wf_ch121 && rm -f /tmp/wf_ch121
```

Nếu máy cục bộ đang chạy Ollama cùng mô hình hỗ trợ tool calling (ví dụ `gemma4:e4b`), chạy trực tiếp qua HTTP/1.1 `TcpStream`:

```bash
cd code
cargo run -p ch121 -- --ollama gemma4:e4b "Calculate (24 * 7) + 12 using calculator, then answer briefly."
```

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi tự tay mở rộng `ToolRegistry`, `AgentLoop` hoặc bộ phân tích JSON, bạn sẽ thường xuyên gặp năm lỗi kinh điển sau của `rustc`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi trong bối cảnh `ch121` | Cách khắc phục nhanh |
|---|---|---|---|
| **E0038** | `the trait 'Tool' is not dyn compatible` | Thêm phương thức generic `<T>` hoặc trả về `Self` vào `trait Tool` dùng cho `Box<dyn Tool>` | Giữ chữ ký `fn(&self, &JsonValue) -> Result<String, ToolError>` không generic, hoặc gắn `where Self: Sized` nếu chỉ dùng cho kiểu cụ thể |
| **E0277** | `the size for values of type 'dyn Tool' cannot be known at compilation time` | Cố lưu trực tiếp `BTreeMap<String, dyn Tool>` thay vì bọc con trỏ sở hữu có kích thước cố định | Bọc qua `Box<dyn Tool>` (`16` byte fat pointer trên 64-bit) |
| **E0502** | `cannot borrow 'history' as mutable because it is also borrowed as immutable` | Vừa giữ một lát cắt hay phần tử mượn từ `history` (`let first = &history[0]`), vừa gọi `history.push(...)` | Thu thập dữ liệu cần thiết (`clone` hoặc kết thúc tầm vực biến mượn) trước khi sửa `history` |
| **E0382** | `borrow of moved value: 'resp.content'` | Truyền `resp.content` (di chuyển sở hữu) vào `last_message` rồi dùng lại ở nhánh sau mà không `.clone()` | Dùng `resp.content.clone()` khi giữ `note`, hoặc `.take()` có chủ đích khi chỉ dùng một lần |
| **E0308** | `mismatched types: expected 'String', found 'Result<String, ToolError>'` | Trả thẳng `tool.execute(args)` bên trong `ToolRegistry::dispatch` thay vì đối chiếu `match` | Dùng `match self.dispatch_result(name, args)` để định dạng `Err(err)` thành `"Error [tool=...]: {err}"` |

### Chẩn đoán Thực tế `E0038` & `E0502` Khi Mở Rộng `Tool` và `AgentLoop`

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
use std::collections::BTreeMap;

trait BadTool {
    fn name(&self) -> &'static str;
    fn parse_arg<T>(&self, key: &str) -> Option<T>; // E0038: hàm generic làm trait mất khả năng dyn!
}

struct BadRegistry {
    tools: BTreeMap<String, Box<dyn BadTool>>,
}

fn push_while_borrowing(history: &mut Vec<String>) {
    let first = &history[0]; // mượn bất biến bắt đầu tại đây
    history.push(format!("reply to {first}")); // E0502: vừa mượn &mut để push trong khi `first` còn sống!
}
```

Đầu ra chẩn đoán tiêu biểu từ `rustc`:

```text
error[E0038]: the trait `BadTool` is not dyn compatible
  --> src/main.rs:10:29
   |
6  |     fn parse_arg<T>(&self, key: &str) -> Option<T>;
   |        --------- method `parse_arg` has generic type parameters
...
10 |     tools: BTreeMap<String, Box<dyn BadTool>>,
   |                             ^^^^^^^^^^^^^^^^ `BadTool` is not dyn compatible
   |
   = help: consider moving `parse_arg` to another trait or adding `where Self: Sized`

error[E0502]: cannot borrow `*history` as mutable because it is also borrowed as immutable
  --> src/main.rs:15:5
   |
14 |     let first = &history[0];
   |                  ------- immutable borrow occurs here
15 |     history.push(format!("reply to {first}"));
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
   |     help: construct the formatted String first so `first` ends before `history.push(...)`
```

Cách sửa cho `E0502` rất gọn: gán `let msg = format!("reply to {}", history[0]);` xong rồi mới gọi `history.push(msg);` — khi `format!` kết thúc, tham chiếu bất biến chấm dứt (*Non-Lexical Lifetimes*, xem [Chương 08](chuong_08.md)), nhường quyền mượn `&mut` cho `push`. Còn với `E0038`, hãy tách phương thức giải mã generic thành hàm tự do hoặc phương thức trên `JsonValue` thay vì đặt trong trait dùng qua `dyn`.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Vòng phản hồi quyết định chất lượng tác tử**: `run_baseline` (M00) chỉ có một lượt gọi không công cụ nên dễ mắc ảo giác số học; `AgentLoop` (M01–M03) biến kết quả thực thi công cụ và cả thông báo lỗi thành quan sát ở lượt kế tiếp trong giới hạn `max_steps`.
2. **Tính tất định nhờ `BTreeMap` và JSON RFC-8259 tự chủ**: Bộ phân tích thuần `std` dùng `BTreeMap` bảo đảm thứ tự khóa cố định phục vụ kiểm thử snapshot và bộ đệm tiền tố, đồng thời xử lý trọn vẹn số khoa học, cặp surrogate UTF-16 (`🦀`) và giới hạn lồng nhau `128` cấp.
3. **Đường nối `LlmProvider` tách logic khỏi vận chuyển**: Một trait duy nhất nối liền `MockLlmProvider` (ngoại tuyến, ghi vết đầy đủ, chạy trên WASM) với `OllamaTcpProvider` (HTTP/1.1 thô qua `TcpStream`, đọc được `Transfer-Encoding: chunked` và tính `Content-Length` chuẩn theo byte UTF-8).
4. **An toàn tuyệt đối thay cho `eval()`**: `eval_math_expr` cài đặt văn phạm đệ quy xuống ba tầng với trần ngoặc `64` và kiểm tra chia/modulo cho `0`, loại bỏ hoàn toàn rủi ro thực thi mã tùy ý.
5. **Lỗi công cụ là dữ liệu, không phải lý do để `panic!`**: `ToolRegistry::dispatch` chuyển đổi mọi `ToolError` thành chuỗi `"Error [tool=...]: ..."` gắn đúng `tool_call_id` để LLM tự hiệu chỉnh mà không sập tiến trình.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Tự Xây Công Cụ Chuẩn Hóa Tham Số Trong `ToolRegistry`)**:
   Triển khai hàm `pub fn exercise_custom_tool_dispatch()` định nghĩa `struct KvFormatterTool` thực thi `trait Tool` với tên `"kv_format"`, nhận mảng chuỗi `"items"` và nối thành chuỗi `"item0 | item1 | ..."`. Nếu thiếu mảng `"items"` hoặc có phần tử không phải chuỗi, trả về `Err(ToolError::InvalidArguments(...))`. Đăng ký vào `ToolRegistry::with_defaults()`, kiểm chứng `registry.names()` có `4` công cụ, gọi đúng tham số cho ra `"rust | 2024 | std"`, và gọi sai kiểu (`"items": 42`) qua `dispatch` trả chuỗi bắt đầu bằng `"Error [tool=kv_format]:"`.

2. **Bài tập 2 (Kiểm Chứng Baseline Không Công Cụ & Vòng Lặp Phục Hồi Lỗi)**:
   Viết hàm `pub fn exercise_baseline_vs_recovery_loop()` dùng `MockLlmProvider` chứng minh `run_baseline` gửi danh sách `tools` rỗng và chạy đúng `1` bước; đồng thời chạy `AgentLoop` theo kịch bản 3 lượt (lượt 1 gọi nhầm `"calc_wrong"`, lượt 2 nhận thông báo `"unknown tool"` từ `Role::Tool` và sửa thành gọi `"calculator"` tính `"(15 + 5) * 3"`, lượt 3 chốt đáp án chứa `"60"`), xác minh `steps_taken == 3` và `trace[1].tool_outputs[0] == "60"`.

3. **Bài tập 3 (Giải Mã Chunked HTTP, Bóc OpenAI ToolCall & Tính Biểu Thức Lồng Nhau)**:
   Viết hàm `pub fn exercise_http_chunked_and_math_parser()` dựng phản hồi HTTP/1.1 `Transfer-Encoding: chunked` gồm 2 chunk ghép lại thành JSON chứa `tool_calls` gọi `"calculator"` với biểu thức `"((100 - 25) * 2 + 10) / 8"`, giải mã qua `parse_http_response` và `provider::parse_openai_chat_completion`, rồi đưa chuỗi biểu thức trích xuất được vào `eval_math_expr` để xác nhận kết quả bằng `20.0` và chứng minh `eval_math_expr("1 / (4 - 2*2)")` trả `Err(ToolError::ExecutionFailed(_))`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `args.get("items").and_then(JsonValue::as_array)` và duyệt từng phần tử qua `JsonValue::as_str`. Nếu thiếu hoặc sai kiểu, trả `Err(ToolError::InvalidArguments(...))` để `ToolRegistry::dispatch` tự bọc thành `"Error [tool=kv_format]: ..."`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Khởi tạo `MockLlmProvider::new(vec![...])` cho hai lượt gọi công cụ (lượt 1 sai tên, lượt 2 sửa đúng) và một lượt trả văn bản cuối; dùng `AgentLoop::new(&mut mock, &registry, AgentConfig::default())` và đối chiếu `trace` cùng `steps_taken`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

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

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Độ dài từng chunk trong HTTP/1.1 viết bằng hex (`{:x}`) trước `\r\n`, kết thúc bằng `0\r\n\r\n`. Sau khi `parse_http_response` trả về thân JSON, gọi `provider::parse_openai_chat_completion(&body)` để lấy `tool_calls[0].arguments.get("expression")` rồi truyền vào `eval_math_expr`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_http_chunked_and_math_parser() {
    let part1 = r#"{"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","#;
    let part2 = r#""content":"","tool_calls":[{"id":"c_math","type":"function","function":{"name":"calculator","arguments":"{\"expression\":\"((100 - 25) * 2 + 10) / 8\"}"}}]}}]}"#;
    let raw = format!(
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n{:x}\r\n{}\r\n0\r\n\r\n",
        part1.len(),
        part1,
        part2.len(),
        part2
    );
    let (status, body) = parse_http_response(raw.as_bytes()).expect("chunked parse");
    assert_eq!(status, 200);
    let completion = provider::parse_openai_chat_completion(&body).expect("openai completion");
    assert_eq!(completion.tool_calls.len(), 1);
    let expr = completion.tool_calls[0]
        .arguments
        .get("expression")
        .and_then(JsonValue::as_str)
        .expect("expression string");

    let val = eval_math_expr(expr).expect("valid expr");
    assert!((val - 20.0).abs() < 1e-9);
    assert!(matches!(
        eval_math_expr("1 / (4 - 2*2)"),
        Err(ToolError::ExecutionFailed(_))
    ));
}
```

</details>

---

Chương trước: [Chương 120 — Đại Dự Án Tích Hợp III](chuong_120.md) | Chương tiếp: [Chương 122 — Ngữ Cảnh Trượt, Trí Nhớ Bền Vững, Lập Kế Hoạch Typestate & Tự Phục Hồi](chuong_122.md). Tham khảo thêm [OUTLINE Chủ đề 31](docs/CHU_DE_31_OUTLINE.md), [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Jimmy Lee — *Agent Harness Course (`jiminelee/agent-harness-course`, MIT)* (<https://jiminelee.github.io/agent-harness-course/>): Modules 00–14.
2. *JSON-RPC 2.0 Specification* (<https://www.jsonrpc.org/specification>) & *Model Context Protocol (MCP) Specification* (<https://modelcontextprotocol.io/>).
3. IETF *RFC 8259: The JavaScript Object Notation (JSON) Data Interchange Format* (2017) & Martin Fowler — *Circuit Breaker Pattern*.
