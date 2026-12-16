# Chương 124: Đại Dự Án Tích Hợp IV — Khai Thác Sản Xuất, Giao Thức MCP Thuần std & Kiểm Toán Sẵn Sàng (Capstone IV: Production Agent Harness, Pure-std MCP & Readiness Audit)

## Giới thiệu & Mục tiêu học tập

> **Chuyển thể sạch hoàn toàn sang Rust 2024 thuần `std` (0 crate ngoài, `#![forbid(unsafe_code)]`)** từ **Modules 12–14** của khóa học [Agent Harness Course (`jiminelee/agent-harness-course`, MIT)](https://jiminelee.github.io/agent-harness-course/). Đây là **Đại Dự Án Tích Hợp IV (Capstone IV)** khép lại **Chủ đề 31**, hợp nhất quản lý phiên bản prompt (`PromptRegistry`), kế toán chi phí số nguyên `MicroUsd(u64)`, bộ đệm yêu cầu FNV-1a chuẩn hóa khóa (`RequestCache`), giao thức **MCP JSON-RPC 2.0 thuần `std`** với lệnh khám phá không tốn token (`inspect_tools`), và cổng kiểm toán 7 tiêu chí sẵn sàng sản xuất (`ProductionReadinessReport`) — chạy tất định ngoại tuyến và sẵn sàng cho cả native lẫn `wasm32-wasip1`.

Ở ba chương trước ([Chương 121](./chuong_121.md), [Chương 122](./chuong_122.md) và [Chương 123](./chuong_123.md)), chúng ta đã lắp ráp từng mảnh ghép cốt lõi của một tác tử thông minh: từ vòng lặp gọi công cụ định kiểu, ghim ngữ cảnh và trí nhớ bền vững, lập kế hoạch DAG theo Typestate, cho tới thực thi song song có giới hạn, hàng rào HITL, truy vết JSONL và điều phối đa tác tử. Tuy nhiên, trong thực tế kỹ nghệ phần mềm AI, khoảng cách giữa một bản mẫu chạy tốt trên máy lập trình viên và một hệ thống phục vụ lưu lượng sản xuất nằm ở **bốn lớp phòng vệ kinh tế và vận hành** mà hầu hết nguyên mẫu đều bỏ qua:

1. **Rò rỉ hóa đơn & Sai số cộng dồn dấu phẩy động IEEE-754**: Một vòng lặp tác tử mất kiểm soát hoặc gọi lại liên hoàn khi thiếu trần ngân sách cứng có thể đốt cạn hạn mức API trong vài chục phút. Đáng ngại hơn, nếu hệ thống hạch toán chi phí từng lượt gọi nhỏ (ví dụ `0,000150 USD`) bằng kiểu số thực `f64`, sai số biểu diễn nhị phân (`0.1 + 0.2 != 0.3`) sẽ tích tụ qua hàng trăm nghìn giao dịch khiến sổ cái nội bộ lệch khỏi hóa đơn nhà cung cấp. Tệ hơn nữa, nhiều bản cài đặt ngây thơ cộng dồn chi phí *trước* khi kiểm tra trần ngân sách hoặc bỏ qua trường hợp tràn số khi nhân số lượng token lớn, làm hỏng tính toàn vẹn của sổ kế toán ngay tại thời điểm mạch ngắt kích hoạt.
2. **Ngộ độc bộ đệm sau khi nâng cấp Prompt & Khóa băm không chuẩn hóa**: Đội vận hành chỉnh sửa câu lệnh hệ thống từ `v1` lên `v2` để sửa một lỗi suy luận, nhưng bộ đệm phản hồi vẫn tiếp tục trả về câu trả lời cũ của `v1` vì khóa băm chỉ tính trên câu hỏi người dùng và tên mô hình. Song song đó, nếu danh sách tên công cụ truyền vào khóa đệm được giữ nguyên theo thứ tự ngẫu nhiên của bảng băm (như `HashSet` hay `dict` không sắp xếp), hai yêu cầu giống hệt nhau về ngữ nghĩa chỉ đảo vị trí công cụ (`["b", "a"]` so với `["a", "b"]`) sẽ tạo ra hai khóa khác nhau, đánh sập tỉ lệ trúng đệm (`cache hit rate`).
3. **Xung đột thư viện phụ thuộc & "Thuế Token Khám phá Công cụ" (Module 13)**: Trong giáo trình gốc viết bằng Python (`agent_harness/`), ngay tại Module 13 học viên đụng phải một bài học sản xuất kinh điển: kéo gói `mcp` vào cùng dự án đang dùng `openai` làm bùng phát xung đột phiên bản thư viện truyền tải bất đồng bộ (`httpx`, `anyio`, `pydantic`). Đồng thời, nhiều kiến trúc sơ khai đẩy nguyên văn hàng chục đặc tả JSON công cụ vào ngữ cảnh LLM hoặc bắt LLM tự thăm dò năng lực máy chủ công cụ, làm tiêu tốn hàng nghìn token chỉ cho bước kiểm tra chữ ký trước khi thực sự giải quyết bài toán. Giao thức **Model Context Protocol (MCP)** trên nền **JSON-RPC 2.0 thuần `std`** kết hợp `inspect_tools` giải quyết cả hai vấn đề: loại bỏ 100% phụ thuộc ngoài và khám phá toàn bộ danh sách công cụ ở mức **0 token LLM**.
4. **Khoảng trống từ bản mẫu tới hệ thống sản xuất (Module 14 Production Gap)**: Nhiều đội ngũ triển khai vẫn rà soát mức độ sẵn sàng vận hành bằng bảng kiểm Markdown tĩnh trong tài liệu, để rồi vô tình đưa lên môi trường thật cấu hình `budget_cap = 0`, vòng lặp không chặn bước tối đa, tắt truy vết `tracing`, hoặc quên ghim phiên bản prompt. Khi chuyển bảng kiểm 7 hạng mục của Module 14 thành kiểu dữ liệu thực thi `ProductionReadinessReport::evaluate`, hệ thống có thể tự động từ chối khởi chạy ngay tại bước kiểm định tích hợp liên tục (CI).

Chương 124 kế thừa trực tiếp kỷ luật số học chính xác và tránh bẫy số thực ở [Chương 03](./chuong_03.md), cơ chế sở hữu và mượn ở [Chương 05](./chuong_05.md)–[Chương 08](./chuong_08.md), phân loại lỗi bằng `Result<T, E>` ở [Chương 11](./chuong_11.md), tính tất định của `BTreeMap` ở [Chương 29](./chuong_29.md)–[Chương 30](./chuong_30.md), kiểm thử bất biến ở [Chương 55](./chuong_55.md), kinh tế học bộ nhớ đệm ngữ cảnh ở [Chương 86](./chuong_86.md), phong bì công cụ và tầng chống ô nhiễm MCP ở [Chương 87](./chuong_87.md), độ bền giao thức tác tử ở [Chương 89](./chuong_89.md), kiến trúc lõi thuần ở [Chương 120](./chuong_120.md) và toàn bộ chuỗi Modules 00–11 trong [Chương 121](./chuong_121.md)–[Chương 123](./chuong_123.md) (tra cứu thuật ngữ chuẩn hóa Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md) và bức tranh thiết kế toàn chủ đề tại [OUTLINE Chủ đề 31](./docs/CHU_DE_31_OUTLINE.md)).

Kiến trúc hợp nhất trong crate [code/ch124/src/main.rs](./code/ch124/src/main.rs) kết nối năm mô-đun công khai thành một đường ống điều phối khép kín, tách bạch ranh giới giữa chuẩn bị ngữ cảnh, bộ đệm, gọi công cụ MCP, tính cước LLM và kiểm toán cấu hình:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                       AGENT HARNESS HỢP NHẤT — CAPSTONE IV (M12–M14)                   │
│                                                                                        │
│  [0] ProductionReadinessReport::evaluate(&HarnessConfig)                               │
│      └─ Kiểm tra 7 cổng kỹ thuật trước khi vận hành (score == 7 mới sẵn sàng)          │
│                                                                                        │
│  [1] PromptRegistry (v1, v2, rollback)                                                 │
│      └─ Tra active_template -> render(vars) -> kiểm thiếu {placeholder} trước khi gọi  │
│                                                                                        │
│  [2] InMemoryMcpClient::list_tools ──► CacheKey::canonical (FNV-1a 64-bit)             │
│      └─ Sắp xếp tool_names -> gắn prompt_version -> tra RequestCache                   │
│         ├─ HIT  ──► Trả kết quả ngay: cost = 0 MicroUsd, KHÔNG gọi MCP/LLM             │
│         └─ MISS ──► [3] InMemoryMcpClient::call_tool (nếu có mcp_call)                 │
│                         └─ JSON-RPC 2.0 (-32601 / -32602 / -32603)                     │
│                     [4] llm_fn(&rendered_prompt, mcp_out) -> (reply, TokenUsage)       │
│                     [5] CostTracker::record_usage (u128 -> MicroUsd + cầu dao)         │
│                         ├─ CapExceeded -> TRẢ LỖI, KHÔNG cộng spent, KHÔNG cache       │
│                         └─ Ok(cost)    -> Ghi sổ cái -> Lưu vào RequestCache           │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

Bảng dưới đây ánh xạ từng mô-đun trong khóa học gốc vào kiến trúc Rust 2024 của [code/ch124/src/main.rs](./code/ch124/src/main.rs):

| Nguồn gốc (`agent-harness-course`) | Mô-đun Rust 2024 (`ch124`) | Thành phần cốt lõi | Bất biến kỹ thuật & Vấn đề được giải quyết |
|---|---|---|---|
| `module12` (`prompts.py`) | `pub mod prompts` | `PromptTemplate`, `PromptError`, `PromptRegistry` | Kiểm đủ mọi giữ chỗ `{placeholder}` trước khi gọi LLM; hỗ trợ chuyển phiên bản và `rollback` tức thì |
| `module12` (`cost.py`) | `pub mod cost` | `MicroUsd(u64)`, `ModelPricing`, `TokenUsage`, `CostTracker`, `BudgetError` | Kế toán số nguyên vi-USD (`1 USD = 1_000_000 MicroUsd`); nhân trong `u128`; ngắt cầu dao trước khi ghi sổ |
| `module12` (`cache.py`) | `pub mod cache` | `fnv1a_64`, `CacheKey`, `CacheStats`, `RequestCache` | Khóa chuẩn hóa sắp xếp `tool_names` và gắn `prompt_version`; đối chiếu chuỗi canonical chống đụng độ băm |
| `module13` (`tool_server.py`, `inspect_tools.py`) | `pub mod mcp` | `McpToolSpec`, `JsonRpcRequest`, `JsonRpcResponse`, `JsonRpcError`, `McpToolServer`, `InMemoryMcpClient`, `inspect_tools` | Cài đặt JSON-RPC 2.0 thuần `std` không xung đột dependency; `inspect_tools` khám phá schema tốn `0` token LLM |
| `module12` (`harness.py`, `config.py`) & `module14` | `pub mod harness` | `HarnessConfig`, `AgentHarness`, `HarnessTurnResult`, `HarnessError`, `ReadinessCheck`, `ProductionReadinessReport` | Hợp nhất đường ống thực thi `run_turn`; tự động hóa 7 cổng kiểm toán sản xuất |

Toàn bộ thiết kế của crate được bảo vệ bởi **năm bất biến vận hành cốt lõi**, xác minh liên tục bằng `20` bài kiểm thử đơn vị tất định:
1. **Không rò rỉ mẫu chưa điền (`Fail-Fast Template Validation`)**: Mọi lời gọi `run_turn` đều xác thực `active_template` và điền đủ giữ chỗ hợp lệ `{key}` trước khi chạm tới bộ đệm, công cụ MCP hay mô hình.
2. **Nhất quán sổ cái ngân sách (`Atomic Budget Circuit Breaker`)**: Khi tổng chi dự kiến vượt `budget_cap` hoặc thiếu bảng giá mô hình, `CostTracker::record_usage` trả lỗi trước khi cập nhật `total_spent` và `events`, đồng thời `AgentHarness::run_turn` không chèn kết quả thất bại vào `RequestCache`.
3. **Vô hiệu hóa bộ đệm theo phiên bản & Thứ tự bất biến (`Canonical Versioned Caching`)**: Khóa chuẩn hóa luôn sắp xếp danh sách công cụ và nhúng trực tiếp `prompt_version`, bảo đảm tăng phiên bản prompt lập tức bỏ qua mọi phản hồi cũ của phiên bản trước.
4. **Khám phá công cụ không tốn suy luận (`Zero-Token MCP Discovery`)**: `inspect_tools` chỉ giao tiếp qua phương thức `initialize` và `tools/list` của JSON-RPC 2.0, tách biệt hoàn toàn lớp kiểm kê công cụ khỏi lượt gọi mô hình ngôn ngữ.
5. **Kiểm toán sẵn sàng thực thi bằng mã (`Executable 7-Gate Audit`)**: Mọi yếu tố an toàn vận hành (trần ngân sách, dung lượng cache, giới hạn bước `1..=32`, HITL, tracing, ghim prompt, xác thực MCP) đều được đánh giá tường minh qua `ProductionReadinessReport::evaluate`.

Mục tiêu học tập:
- Thiết kế sổ quản lý phiên bản prompt kiểm tra giữ chỗ và phục hồi phiên bản an toàn.
- Cài đặt hệ thống kế toán chi phí dùng số nguyên vi-USD với cầu dao ngắt ngân sách nguyên tử.
- Xây dựng bộ đệm yêu cầu tất định bằng hàm băm FNV-1a và khóa chuẩn hóa danh sách công cụ.
- Triển khai giao thức máy chủ và khách MCP theo chuẩn JSON-RPC 2.0 hoàn toàn bằng thư viện chuẩn.
- Hợp nhất đường ống điều phối tác tử và viết bộ kiểm toán cấu hình sẵn sàng sản xuất bảy tiêu chí.

---

## Hình tượng hóa đời sống

Để nắm bắt mối liên kết chặt chẽ giữa năm mô-đun của `ch124`, hãy hình dung toàn bộ `AgentHarness` như **Trung tâm Kiểm soát Xuất xưởng & Cổng Hải quan Hàng không (`Production Flight & Cargo Terminal`)**. Một hãng vận tải chuyên nghiệp không bao giờ cho máy bay cất cánh chỉ vì động cơ nổ máy được trong xưởng thử nghiệm; mỗi chuyến bay thương mại đều phải đi qua năm trạm kiểm soát nối tiếp nhau:

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
│  TRUNG TÂM KIỂM SOÁT XUẤT XƯỞNG HÀNG KHÔNG = HỆ THỐNG `AgentHarness` CAPSTONE IV                │
│                                                                                                 │
│  ① SỔ KHUÔN TEM CÓ ĐÁNH SỐ (`PromptRegistry`)                                                   │
│     • Thẻ lên tàu mẫu v2 cần đủ `{gate}` và `{seat}`. Quên điền `{seat}` ──► CHẶN TẠI QUẦY!     │
│     • Nếu mẫu v2 phát hiện lỗi in ấn ──► Gạt cần `rollback` về ngay mẫu v1 đã kiểm chứng.       │
│                                                                                                 │
│  ② KHO LƯU TRỮ DÁN NHÃN CHUẨN HÓA (`RequestCache` + `CacheKey::canonical`)                      │
│     • Hai kiện hàng cùng nội dung nhưng liệt kê công cụ `[b, a]` vs `[a, b]`:                   │
│       Hệ thống xếp lại bảng chữ cái `[a, b]` rồi băm FNV-1a ──► TRÙNG NGĂN KHO (Cache Hit!).    │
│     • Vừa nâng khuôn tem từ `v1` lên `v2`? Nhãn mới mang `pv=2` ──► TỰ BỎ QUA HÀNG CŨ `pv=1`!   │
│     • Kho đầy `max_entries`? Đẩy đúng thùng có số thứ tự nhập `seq` nhỏ nhất ra ngoài.          │
│                                                                                                 │
│  ③ CỔNG HẢI QUAN SOI BẢN KÊ KHAI MIỄN PHÍ (`McpToolServer` + `inspect_tools`)                   │
│     • `initialize` + `tools/list` giống việc đọc bảng kê khai hải quan trên màn hình:           │
│       Biết rõ tàu có 3 cần cẩu nào và cần giấy tờ gì mà KHÔNG cần nổ động cơ phản lực (0 token) │
│     • Gửi sai tên lệnh (`-32601`), thiếu tham số (`-32602`), hay cần cẩu kẹt (`-32603`):        │
│       Phân loại lỗi minh bạch ngay tại cổng giao thức JSON-RPC 2.0.                             │
│                                                                                                 │
│  ④ ĐỒNG HỒ CƯỚC PHÍ VI-XU & CẦU DAO ĐIỆN (`CostTracker` + `MicroUsd(u64)`)                      │
│     • Tính cước tới từng phần triệu USD (1 xu = 10.000 micro-USD) để sổ sách khớp từng xu.      │
│     • Trước khi trừ quỹ `total_spent`, cầu dao cộng thử `projected = spent + cost`:             │
│       Nếu vượt hạn mức ──► NGẮT MẠCH TRƯỚC KHI RÚT TIỀN, đồng thời hủy lưu thùng hàng vào kho!  │
│                                                                                                 │
│  ⑤ BẢNG 7 ĐÈN XANH TRƯỚC GIỜ LĂN BÁNH (`ProductionReadinessReport`)                             │
│     • Ngân sách > 0? Cache bật? Số bước 1..=32? Có phi công duyệt HITL? Hộp đen tracing bật?    │
│       Prompt đã ghim? Công cụ MCP đã kiểm kê? Phải sáng đủ 7/7 đèn mới bật cờ `ready_for_prod`  │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Năm hình ảnh trên hé lộ triết lý cốt lõi của Capstone IV: **hệ thống sản xuất không dựa vào hy vọng rằng mô hình ngôn ngữ sẽ cư xử ngoan ngoãn**. Thay vào đó, mỗi ranh giới — từ biến giữ chỗ trên văn bản, đồng hồ đếm chi phí vi-xu, nhãn khóa bộ đệm, hợp đồng thông điệp công cụ cho tới bảng đèn xanh khởi động — đều được khóa bằng kiểu dữ liệu tường minh và quy tắc từ chối sớm (*fail-fast*).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 1. Quản Lý Phiên Bản Prompt & Rào Chắn Placeholder (`PromptRegistry`)

Trong mã nguồn Python ở Module 12, việc định dạng prompt thường dùng chuỗi mẫu `.format(**vars)` hoặc f-string trực tiếp. Cách làm này mang hai rủi ro nghiêm trọng khi vận hành: thứ nhất, nếu prompt có ví dụ JSON chứa cặp ngoặc nhọn rỗng `{}` hoặc tên khóa có dấu gạch ngang `{bad-key}`, hàm `.format()` trong Python lập tức ném ngoại lệ `KeyError` hoặc `ValueError` ngay lúc chạy; thứ hai, khi thay đổi nội dung prompt mới gặp sự cố ngoài thực tế, lập trình viên phải sửa mã nguồn và triển khai lại mới quay được về phiên bản cũ.

Mô-đun `prompts` trong [code/ch124/src/main.rs](./code/ch124/src/main.rs) khắc phục triệt để cả hai điểm yếu bằng cặp cấu trúc `PromptTemplate` và `PromptRegistry`:

- **Lưu trữ đa phiên bản tất định**: `PromptRegistry` giữ hai bảng `BTreeMap`: `versions: BTreeMap<String, Vec<PromptTemplate>>` lưu lịch sử tăng dần cho từng định danh `id`, và `active: BTreeMap<String, u32>` ghi nhận phiên bản đang kích hoạt. Mỗi lần gọi `register_version(id, template)`, phiên bản mới nhận số `next_ver = list.last().map_or(1, |t| t.version + 1)` và tự động trở thành phiên bản hoạt động hiện hành.
- **Chuyển phiên bản và `rollback` một bước an toàn**: Hàm `set_active(id, version)` xác minh cả sự tồn tại của `id` (`PromptError::NotFound`) lẫn sự tồn tại của `version` (`PromptError::VersionNotFound`). Hàm `rollback(id)` kiểm tra điều kiện biên `cur <= 1`: nếu đang ở bản đầu tiên thì trả `Err(PromptError::CannotRollback(id))`, còn nếu `cur > 1` thì hạ về `cur - 1` qua `set_active`.
- **Trình trích xuất giữ chỗ thông minh (`extract_placeholders`)**: Thay vì dùng biểu thức chính quy nặng nề hay thư viện ngoài, hàm quét một lượt qua mảng byte `tpl.as_bytes()`:
  1. Khi gặp byte `b'{'`, hàm tìm vị trí byte `b'}'` gần nhất phía sau.
  2. Lấy lát cắt `inner = &tpl[i + 1..i + 1 + end_rel]`.
  3. Chỉ công nhận `inner` là một giữ chỗ hợp lệ khi `!inner.is_empty()` và mọi byte đều là chữ cái/chữ số ASCII hoặc dấu gạch dưới (`b.is_ascii_alphanumeric() || b == b'_'`), rồi đưa vào `BTreeSet<String>` (đảm bảo thứ tự từ điển cố định khi báo lỗi thiếu biến).
  4. Nhờ điều kiện lọc định danh ASCII này, các chuỗi JSON minh họa như `{}` hay `{bad-key}` nằm bên trong nội dung prompt **được bỏ qua an toàn** thay vì bị hiểu nhầm là biến bắt buộc phải truyền (được khóa chặt bởi bài test `prompt_registry_ignores_empty_or_non_identifier_braces`).
  5. Khi `render` thực thi, nó đối chiếu từng giữ chỗ trong `BTreeSet` với `var_map` trước khi thay thế chuỗi, trả `Err(PromptError::MissingPlaceholder(ph))` ngay lập tức nếu thiếu bất kỳ biến nào.

Một lưu ý kỹ thuật đáng chú ý dành cho người học nâng cao: trong hàm `render`, vòng lặp `for (k, v) in vars { rendered = rendered.replace(&format!("{{{k}}}"), v); }` thay thế tuần tự từng cặp khóa–giá trị trên chuỗi `rendered`. Với dữ liệu thông thường, cách làm này ngắn gọn và đủ nhanh; nhưng nếu giá trị `v` của biến thứ nhất vô tình chứa nguyên văn chuỗi `{bien_thu_hai}` trong văn bản do người dùng nhập, vòng lặp thay thế tuần tự ở lượt tiếp theo có thể thay tiếp vào bên trong `v`. Khi cần chống tuyệt đối việc chèn lồng biến đầu vào người dùng trong hệ thống lớn, giải pháp mở rộng chuẩn mực là dùng trình thay thế một lượt (*single-pass scanner*) giống logic của `extract_placeholders` để sao chép thẳng giá trị vào `String::with_capacity`.

---

### 2. Kế Toán Chi Phí Số Nguyên `MicroUsd(u64)` & Cầu Dao Ngân Sách (`CostTracker`)

Tại sao mọi hệ thống tính phí đám mây và thanh toán tài chính nghiêm túc đều cấm tuyệt đối việc cộng dồn tiền bằng số thực dấu phẩy động (`f64`)? Trong chuẩn nhị phân IEEE-754 (đã giải phẫu ở [Chương 03](./chuong_03.md)), phân số thập phân `0.1` (`1/10`) là một dãy bit tuần hoàn vô hạn nên không thể biểu diễn chính xác trong `f64`. Cộng dồn `0.000150` hàng trăm nghìn lần tạo ra sai số trôi (*floating-point drift*) không thể tái lập khi đổi thứ tự phép cộng (vì phép cộng dấu phẩy động không có tính kết hợp!).

Mô-đun `cost` thay thế hoàn toàn số thực bằng kiểu bọc số nguyên dương **`MicroUsd(pub u64)`**, biểu diễn phần triệu đô la Mỹ:
- `1 USD = 1_000_000 MicroUsd` (`MicroUsd::MICRO_PER_USD`).
- `1 cent = 10_000 MicroUsd` (`MicroUsd::from_usd_cents`).
- Sức chứa cực đại của `u64` là $2^{64} - 1 \approx 1{,}844 \times 10^{19}$ micro-USD, tương đương hơn **18 nghìn tỷ USD** — dư sức kế toán chi phí ở quy mô toàn cầu mà không mất một bit chính xác nào.

Công thức định giá trong `CostTracker::estimate_cost` tính riêng chi phí token đầu vào và đầu ra theo đơn giá mỗi triệu token (`ModelPricing { input_per_million, output_per_million }`):

$$\text{cost}_{\mu\text{USD}} = \left\lfloor \frac{N_{\text{in}} \cdot R_{\text{in}}}{10^6} \right\rfloor + \left\lfloor \frac{N_{\text{out}} \cdot R_{\text{out}}}{10^6} \right\rfloor$$

Điểm tinh tế quyết định độ an toàn của phép tính này nằm ở việc **nâng rộng lên `u128` trước khi nhân**:
```rust,ignore
let in_cost = (usage.input_tokens as u128 * p.input_per_million as u128)
    / MicroUsd::MICRO_PER_USD as u128;
let out_cost = (usage.output_tokens as u128 * p.output_per_million as u128)
    / MicroUsd::MICRO_PER_USD as u128;
let total = (in_cost + out_cost).min(u64::MAX as u128) as u64;
```
Nếu nhân trực tiếp bằng `u64`, một lô xử lý lớn gồm $10^7$ token ở đơn giá cao $2 \times 10^9$ micro-USD/M sẽ tạo tích trung gian $2 \times 10^{16}$ hoặc lớn hơn vượt `u64::MAX` $\approx 1{,}84 \times 10^{19}$ rồi gây hoảng loạn (`panic`) ở bản debug hoặc bọc vòng im lặng ở bản `--release`! Nâng sang `u128` (tầm chứa tới $3{,}4 \times 10^{38}$) rồi chia trước khi kẹp `.min(u64::MAX as u128)` loại bỏ hoàn toàn nguy cơ tràn số trung gian.

Khi ghi nhận chi phí qua `CostTracker::record_usage`, cầu dao cắt mạch hoạt động theo trình tự **kiểm tra nguyên tử trước khi đột biến**:
1. Tính `cost = self.estimate_cost(model, usage)?` — nếu mô hình chưa đăng ký giá, trả ngay `Err(BudgetError::UnknownModelPricing(...))` và không thêm gì vào `events`.
2. Tính `projected = self.total_spent.checked_add(cost)` — nếu cộng vào làm tràn `u64`, trả ngay `Err(BudgetError::CapExceeded { ... })`.
3. Kiểm tra `if projected > self.budget_cap` — nếu vượt trần ngân sách, trả ngay `Err(BudgetError::CapExceeded { spent: self.total_spent, attempted: cost, cap: self.budget_cap })`.
4. **Chỉ khi vượt qua cả ba chốt chặn**, hàm mới gán `self.total_spent = projected` và đẩy bản ghi vào `self.events`. Nhờ vậy, khi bị cầu dao ngắt, số tiền đã tiêu (`total_spent()`) và lịch sử (`event_count()`) giữ nguyên vẹn 100%, không bị trừ oan chi phí của lượt gọi bị chặn.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về `PromptRegistry` và kế toán số nguyên `MicroUsd(u64)` qua ba câu hỏi sau:

1. Tại sao hàm `extract_placeholders` trong `prompts` lại yêu cầu phần bên trong cặp `{...}` chỉ chứa chữ cái/số ASCII hoặc dấu gạch dưới `_`, và điều gì xảy ra nếu thay vào đó ta coi mọi cặp `{...}` là một giữ chỗ?
2. Trong `CostTracker::estimate_cost`, tại sao kết quả cho `input_tokens = 1` với `input_per_million = 150_000` (giá `"economy-model"` = `0.15 USD / 1M`) lại bằng `MicroUsd(0)`? Đặc tính làm tròn xuống (*floor division*) này có ý nghĩa gì về mặt thiết kế?
3. Giả sử một lập trình viên viết lại `CostTracker::record_usage` theo thứ tự: cộng `self.total_spent += cost;` trước, rồi mới kiểm tra `if self.total_spent > self.budget_cap { return Err(...); }`. Lỗi nghiêm trọng nào sẽ xảy ra trong một tác tử chạy vòng lặp có khả năng phục hồi lỗi?

- **Phân tích**:
  1. Nội dung prompt hệ thống thường chứa các ví dụ JSON mẫu (ví dụ `"Trả về {} hoặc mẫu { \"status\": \"ok\" }"`) hoặc các khóa mang ký tự đặc biệt như `{bad-key}`. Nếu coi mọi `{...}` là biến giữ chỗ bắt buộc, `render()` sẽ báo lỗi `MissingPlaceholder` giả trên chính tài liệu hướng dẫn JSON hợp lệ. Giới hạn giữ chỗ theo quy tắc định danh (`alphanumeric | '_'`) giữ ranh giới sạch giữa biến khuôn mẫu và văn bản JSON/cấu hình đi kèm.
  2. Vì `1 * 150_000 / 1_000_000 = 0` trong phép chia nguyên, chi phí dưới 1 phần triệu USD bị cắt phần dư xuống `0` (trên thực tế, tổng số token một lượt gọi thực thường từ vài trăm đến vài nghìn nên giá trị tích dương rất nhanh). Nếu hệ thống thanh toán thật yêu cầu làm tròn lên (*ceiling*) theo từng request để không bao giờ đánh giá thấp hóa đơn, ta chỉ cần viết `(tokens * rate + 999_999) / 1_000_000`.
  3. Nếu cộng `total_spent` trước khi kiểm tra trần ngân sách rồi trả `Err(CapExceeded)`, giả sử tầng điều phối bắt lỗi đó và chuyển sang chạy nốt một công cụ dự phòng rẻ hơn (hoặc gọi `remaining_budget()` để ghi log kiểm toán), sổ cái đã bị **ghi khống** cả khoản tiền của giao dịch bị từ chối! Điều này vi phạm bất biến kế toán cơ bản: giao dịch bị chặn không được làm thay đổi số dư.
</details>

---

### 3. Bộ Đệm Yêu Cầu Tất Định: FNV-1a 64-bit, Khóa Chuẩn Hóa & Thay Thế Tuần Tự (`RequestCache`)

Ở quy mô vận hành thực tế, một tỷ lệ lớn các lượt gọi tác tử lặp lại cùng một cấu hình hệ thống và câu hỏi người dùng (ví dụ kiểm thử hồi quy, tác vụ cron định kỳ, hoặc nhiều người dùng hỏi cùng một truy vấn tra cứu chuẩn hóa). Bộ đệm `RequestCache` giúp trả lời tức thì với chi phí **`0 MicroUsd`** mà không gọi lại mô hình hay công cụ MCP. Để bộ đệm này không gây lỗi sai ngữ nghĩa hoặc giảm tỷ lệ trúng đệm một cách vô lý, mô-đun `cache` áp dụng ba cơ chế kỹ thuật chặt chẽ:

1. **Thuật toán băm FNV-1a 64-bit thuần `std` (`fnv1a_64`)**:
   - Sử dụng cặp hằng số chuẩn FNV-1a 64-bit: giá trị khởi tạo `FNV_OFFSET = 0xcbf2_9ce4_8422_2325` và số nguyên tố FNV `FNV_PRIME = 0x0100_0000_01b3`.
   - Với từng byte `b` của chuỗi đầu vào, thuật toán thực hiện **XOR trước, nhân mô-đun $2^{64}$ sau**:
     $$h_{i+1} = (h_i \oplus b_i) \times \text{FNV\_PRIME} \pmod{2^{64}}$$
   - Khác với `std::collections::hash_map::RandomState` (vốn tự sinh khóa ngẫu nhiên mỗi tiến trình để chống HashDoS), `fnv1a_64` hoàn toàn **tất định 100%** giữa mọi lần chạy, mọi hệ điều hành và cả trên `wasm32-wasip1`. Chỉ cần đổi 1 bit đầu vào (`"learn-rs"` so với `"learn-rt"`), giá trị băm 64-bit thay đổi hoàn toàn.
   - Đồng thời, cần phân biệt rõ vai trò: FNV-1a là hàm băm **phi mật mã** (*non-cryptographic*) cực nhanh cho đánh chỉ mục bảng đệm, không thay thế SHA-256 ([Chương 70](./chuong_70.md)) khi cần kiểm toàn vẹn mật mã chống giả mạo.
2. **Khóa chuẩn hóa bất biến thứ tự & Nhúng phiên bản (`CacheKey::canonical`)**:
   - Đầu vào gồm `(model, prompt_version, user_input, tool_names)`.
   - Hàm tạo bản sao `sorted_tools`, gọi `sorted_tools.sort_unstable()` theo thứ tự từ điển, rồi lắp chuỗi chuẩn hóa:
     `"m={model}|pv={prompt_version}|t=[{sorted_tools}]|q={user_input}"`.
   - Nhờ bước chuẩn hóa này, tập công cụ `["b", "a"]` và `["a", "b"]` cho ra cùng một `canonical` và cùng một mã băm `hash`. Ngược lại, chỉ cần nâng `prompt_version` từ `1` lên `2`, mọi khóa mới mang `pv=2` nên **tự động vô hiệu hóa toàn bộ mục đệm cũ của `v1`** mà không cần xóa sạch bộ đệm của các prompt khác!
3. **Phòng vệ đụng độ băm & Chính sách đẩy phần tử (`RequestCache`)**:
   - Khi tra cứu `RequestCache::get(&mut self, key: &CacheKey)`: hàm tìm trong `BTreeMap<u64, CacheSlot>` theo `key.hash`, nhưng **bắt buộc kiểm tra `slot.canonical == key.canonical`** trước khi xác nhận Cache Hit! Nhờ chốt kiểm tra kép này, ngay cả trong xác suất $2^{-64}$ xảy ra va chạm băm giữa hai khóa khác nhau, `RequestCache` vẫn coi là Cache Miss và tuyệt đối không trả nhầm câu trả lời của yêu cầu khác.
   - Khi khởi tạo `RequestCache::new(max_entries)`, dung lượng được kẹp bằng `max_entries.max(1)` để tránh trường hợp truyền `0` gây lỗi không lưu nổi phần tử hoặc lặp vô hạn khi tìm slot đẩy.
   - Khi chèn một khóa mới (`!self.slots.contains_key(&key.hash)`) vào bộ đệm đã đầy (`self.slots.len() >= self.max_entries`), `RequestCache::insert` tìm phần tử có chỉ số tuần tự `seq` nhỏ nhất (nhập vào sớm nhất — chính sách **FIFO** theo dấu thời gian logic đơn điệu `next_seq`) để loại bỏ và tăng biến đếm `evictions += 1`. Lưu ý điểm đánh đổi: vì `get()` chỉ đọc tham chiếu và không cập nhật `seq`, chính sách hiện tại là **FIFO** tất định; nếu chuyển sang **LRU** (Least Recently Used), chỉ cần cập nhật `slot.seq = next_seq` khi Hit.
   - Cuối cùng, `clear(&mut self)` xóa toàn bộ `self.slots` nhưng **giữ nguyên các bộ đếm lịch sử `hits`, `misses`, `evictions`** để báo cáo đo lường (`CacheStats`) không bị mất dấu vết sau sự kiện dọn bộ đệm.

---

### 4. Giao Thức MCP JSON-RPC 2.0 Thuần `std` & Khám Phá 0-Token (`McpToolServer`, `InMemoryMcpClient`, `inspect_tools`)

Trong bức tranh tổng thể của ngành tác tử AI hiện đại, **Model Context Protocol (MCP)** đóng vai trò chuẩn giao tiếp mở giữa ứng dụng điều phối (*Host/Client*) và các máy chủ cung cấp công cụ hoặc tài nguyên bên ngoài (*MCP Server*). Phía dưới bề mặt thư viện Python hay TypeScript, tầng vận chuyển chuẩn của MCP thực chất chỉ là **JSON-RPC 2.0** trao đổi các bản tin yêu cầu (`id`, `method`, `params`) và phản hồi (`id`, `result` hoặc `error { code, message }`).

Mô-đun `mcp` trong `ch124` chứng minh rằng ta không cần kéo bất kỳ SDK cồng kềnh nào mới nói được đúng ngữ nghĩa giao thức MCP:

- **Mô hình thông điệp tường minh**:
  - `McpToolSpec`: đặc tả công cụ gồm `name`, `description`, và danh sách tên tham số bắt buộc `required_params: Vec<String>`.
  - `JsonRpcRequest`: gồm `id: u64`, `method: String`, `params: BTreeMap<String, String>`.
  - `JsonRpcError`: gồm `code: i32` và `message: String`.
  - `JsonRpcResponse`: gồm `id: u64` và `result: Result<String, JsonRpcError>` — biểu diễn bằng `Result` của Rust để không thể vừa có `result` vừa có `error` cùng lúc như các JSON dict lỏng lẻo.
- **Ba phương thức vòng đời & Mã lỗi chuẩn JSON-RPC 2.0 trong `McpToolServer::handle_request`**:
  1. `"initialize"`: Bắt tay phiên bản giao thức, trả chuỗi nhận diện `"protocolVersion=2024-11-05;server=learn-rs-mcp"`.
  2. `"tools/list"`: Duyệt `BTreeMap<String, RegisteredMcpTool>` theo thứ tự từ điển tên công cụ, trả bảng kê khai các đặc tả `McpToolSpec` (`echo`, `word_count`, `kv_lookup` mặc định hoặc công cụ tùy biến đăng ký qua `register_tool`).
  3. `"tools/call"`: Gọi `handle_tool_call(&req.params)` qua ba lớp kiểm tra tuần tự:
     - Thiếu khóa `"name"` → trả mã `-32602` (*Invalid params*).
     - Tên công cụ không tồn tại trong `self.tools` → trả mã `-32602` (*Invalid params*).
     - Thiếu bất kỳ khóa nào trong `tool.spec.required_params` → trả mã `-32602` (*Invalid params*).
     - Chỉ khi đủ tham số bắt buộc, máy chủ mới gọi `(tool.handler)(params)`; nếu thân hàm xử lý trả `Err(msg)` (ví dụ chia cho 0 hoặc khóa metadata lạ), lỗi được bọc thành mã `-32603` (*Internal error*).
  4. Mọi phương thức khác ngoài ba tên trên → trả ngay mã `-32601` (*Method not found*).
- **Khám phá công cụ tốn 0 token (`inspect_tools`)**:
  - Tương đương kịch bản `inspect_tools.py` ở Module 13 của khóa học gốc, hàm `inspect_tools(client: &mut InMemoryMcpClient)` gọi tuần tự `client.initialize()` rồi `client.list_tools()`, thu về `Vec<McpToolSpec>` và định dạng bằng `format_inspection_report`.
  - Toàn bộ thao tác kiểm kê năng lực máy chủ công cụ diễn ra ở **tầng hạ tầng giao thức**, **không gửi bất kỳ prompt nào lên LLM** và tốn đúng `0 MicroUsd`.

Cũng như phần `render` của `PromptRegistry`, ta nên nhận thức rõ một đánh đổi thiết kế ở bản thu gọn `ch124`: `McpToolServer::handle_request` đóng gói danh sách công cụ trong `"tools/list"` dưới dạng các dòng phân tách bằng ký tự `|` (`"{name}|{description}|{required_params}"`) để giữ tối giản trong phạm vi in-memory `std`. Điều này ngầm giả định tên và mô tả công cụ không chứa ký tự `|` hoặc xuống dòng `\n`. Khi nâng cấp lên tầng vận chuyển `stdio` hoặc HTTP thật qua ranh giới tiến trình, bạn chỉ cần nối vào trình phân tích JSON RFC-8259 thuần `std` đã xây dựng từ [Chương 121](./chuong_121.md) để thay phần khung dây `|` bằng mảng JSON chuẩn mà vẫn giữ nguyên toàn bộ chữ ký `McpToolServer` và `JsonRpcResponse`.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm tra ba chi tiết thiết kế quan trọng của `RequestCache` và giao thức `mcp`:

1. Trong `RequestCache::get`, vì sao hệ thống đã tra cứu theo khóa `key.hash: u64` trong `BTreeMap` rồi mà vẫn phải viết thêm điều kiện `if slot.canonical == key.canonical`?
2. Khi một công cụ tính toán `"div"` (chia hai số nguyên) nhận đủ hai tham số `"a" = "10"` và `"b" = "0"`, rồi thân hàm xử lý trả về `Err("divide by zero".into())`, máy chủ `McpToolServer` trả mã lỗi JSON-RPC là `-32603` hay `-32602`? Nếu gọi thiếu tham số `"b"`, mã lỗi lại là bao nhiêu? Vì sao sự phân tách hai mã lỗi này hữu ích cho tầng điều phối?
3. Giả sử một lập trình viên đăng ký thêm một công cụ mới vào `McpToolServer` sau khi `AgentHarness` đã chạy Turn 1 và lưu phản hồi vào `RequestCache`. Ở Turn 2 với **cùng câu hỏi người dùng và cùng phiên bản prompt**, Turn 2 sẽ Cache Hit hay Cache Miss? Tại sao?

- **Phân tích**:
  1. Hàm băm `fnv1a_64` nén một chuỗi độ dài tùy ý thành số nguyên 64-bit. Theo nguyên lý chuồng bồ câu (*pigeonhole principle*), hai chuỗi `canonical` khác nhau vẫn có xác suất đụng độ cùng giá trị `u64`. Kiểm tra `slot.canonical == key.canonical` biến `RequestCache` thành bộ kiểm tra bằng chuỗi chính xác tuyệt đối, bảo đảm không bao giờ trả nhầm kết quả của prompt hay câu hỏi khác chỉ vì trùng hash.
  2. Thiếu tham số `"b"` bị chặn ngay tại lớp kiểm tra chữ ký giao thức của `handle_tool_call` nên trả **`-32602`** (*Invalid params* — lỗi hình thức trước khi chạy handler). Ngược lại, đủ tham số nhưng `"b" = "0"` gây lỗi nghiệp vụ bên trong thân closure của tool nên được `handle_tool_call` ánh xạ sang **`-32603`** (*Internal error* — lỗi thực thi). Nhờ tách hai mã lỗi này, tầng tác tử biết ngay khi nào nên sửa lại tham số JSON (`-32602`) và khi nào nên đổi chiến lược hoặc báo cáo lỗi công cụ (`-32603`).
  3. Turn 2 sẽ **Cache Miss**! Bởi ngay bước đầu của `AgentHarness::run_turn`, hệ thống gọi `self.mcp.list_tools()`, thu thập toàn bộ danh sách tên công cụ hiện có trên server và đưa vào `CacheKey::canonical(..., &tool_names)`. Thêm một công cụ mới làm thay đổi chuỗi `t=[...]` trong `canonical`, dẫn đến khóa băm mới — ép tác tử suy luận lại vì tập công cụ khả dụng đã mở rộng.
</details>

---

### 5. Hợp Nhất `AgentHarness::run_turn` & Kiểm Toán 7 Hạng Mục Sản Xuất (`ProductionReadinessReport`)

Điểm hội tụ của toàn bộ Chương 124 nằm trong mô-đun `harness`, nơi `AgentHarness` nối cả bốn thành phần (`PromptRegistry`, `CostTracker`, `RequestCache`, `InMemoryMcpClient`) thành một chu trình xử lý một lượt gọi chuẩn mực `AgentHarness::run_turn`:

1. **Bước 1 — Tra cứu & kiểm tra khuôn mẫu prompt (`prompts`)**: Gọi `active_template` để lấy `prompt_version`, sau đó gọi `render(prompt_id, vars)`. Nếu thiếu prompt hoặc thiếu bất kỳ biến `{placeholder}` nào, hàm thoát ngay với `Err(HarnessError::Prompt(...))` trước khi chạm vào MCP, cache hay mô hình.
2. **Bước 2 — Thu thập tập công cụ hiện hành & dựng khóa đệm (`mcp` + `cache`)**: Gọi `self.mcp.list_tools()` lấy danh sách tên công cụ mới nhất, truyền cùng `(model, prompt_version, user_input)` vào `CacheKey::canonical`.
3. **Bước 3 — Kiểm tra bộ đệm (`RequestCache::get`)**: Nếu trúng đệm (`Some(cached)`), trả về ngay `Ok(HarnessTurnResult { cache_hit: true, cost: MicroUsd(0), mcp_output: None, ... })`. Closure `llm_fn` và lời gọi `mcp_call` **không hề được thực thi**.
4. **Bước 4 — Gọi công cụ MCP tùy chọn (`mcp_call`)**: Nếu người gọi truyền `Some((tool_name, args))`, thực thi `self.mcp.call_tool(tool_name, args)`. Lỗi JSON-RPC được chuyển thành `Err(HarnessError::Mcp(...))` trước khi gọi mô hình.
5. **Bước 5 — Suy luận LLM & Thanh toán trước khi ghi đệm (`llm_fn` → `CostTracker` → `RequestCache`)**: Gọi `llm_fn(&rendered_prompt, mcp_output)` nhận `(reply, usage)`, rồi **gọi `self.cost.record_usage(&self.config.model, usage)` TRƯỚC `self.cache.insert(...)`**. Nếu chi phí vượt `budget_cap`, hàm trả `Err(HarnessError::Budget(BudgetError::CapExceeded { ... }))` mà **không lưu câu trả lời vượt ngân sách vào bộ đệm** — tránh kịch bản lượt sau bỗng dưng lấy miễn phí một câu trả lời vốn chưa từng được phép thanh toán!

Ở tầng kiểm toán trước triển khai (Module 14), `ProductionReadinessReport::evaluate(&HarnessConfig)` biến toàn bộ tiêu chuẩn vận hành thành 7 cổng kiểm tra tự động:

| # | Mã cổng (`ReadinessCheck::id`) | Điều kiện đạt (`passed`) | Ý nghĩa chống sự cố sản xuất |
|---|---|---|---|
| 1 | `"budget_cap_enforced"` | `cfg.budget_cap.0 > 0` | Cấm triển khai tác tử không có trần ngân sách cứng (`0` đồng nghĩa với không giới hạn trần) |
| 2 | `"request_cache_enabled"` | `cfg.cache_capacity > 0` | Bảo đảm bộ đệm được bật để giảm chi phí và độ trễ cho yêu cầu lặp |
| 3 | `"bounded_step_loop"` | `(1..=32).contains(&cfg.max_steps)` | Chặn cấu hình `0` bước (tác tử chết) hoặc quá `32` bước (vòng lặp chạy mất kiểm soát) |
| 4 | `"hitl_guardrails_active"` | `cfg.hitl_enabled` | Bắt buộc bật hàng rào xác nhận con người cho công cụ biến đổi trạng thái ([Chương 123](./chuong_123.md)) |
| 5 | `"structured_tracing_enabled"` | `cfg.tracing_enabled` | Bảo đảm thu thập được dấu vết span JSONL phục vụ điều tra sự cố |
| 6 | `"prompt_version_pinned"` | `cfg.prompt_version_pinned` | Khóa cứng phiên bản prompt để tránh trôi hành vi âm thầm giữa các lần triển khai |
| 7 | `"mcp_tools_pre_inspected"` | `cfg.mcp_discovery_verified` | Xác nhận đã chạy `inspect_tools` kiểm chứng chữ ký máy chủ công cụ trước giờ mở luồng |

Chỉ khi cả bảy cổng đều đạt (`score_out_of_7 == 7`), cờ `ready_for_prod` mới nhận giá trị `true`. Nếu chỉ một cổng tắt (chẳng hạn `tracing_enabled = false`), `score_out_of_7` tụt xuống `6` và `ready_for_prod` lập tức chuyển thành `false` — biến danh sách kiểm tra của Module 14 thành hàng rào tự động trong pipeline CI/CD.

---

### 6. Sơ Đồ Bộ Nhớ & Dấu Vết Thực Thi (*Aquascope Layout* & *Execution Trace*)

Ở cấp độ biểu diễn bộ nhớ trên kiến trúc `64`-bit (`usize = 8` byte), [code/ch124/src/main.rs](./code/ch124/src/main.rs) kết hợp các kiểu giá trị gọn nhẹ cài `Copy` nằm hoàn toàn trên Stack với các cấu trúc sở hữu trên Heap được phân tách quyền rõ rệt (`R = Read`, `W = Write`, `O = Own`). Đáng chú ý nhất là **tối ưu hóa khe trống (*niche optimization*)** trên trường `mcp_output: Option<String>` của `HarnessTurnResult`: vì `String` chứa con trỏ `NonNull<u8>` không bao giờ mang giá trị `0`, trình biên dịch Rust dùng chính giá trị `0` đó để biểu diễn `None`, giữ kích thước `Option<String>` đúng bằng `24` byte (bằng đúng `size_of::<String>()`, không tốn thêm `8` byte tag!).

```text
MÃ NGUỒN RUST (code/ch124/src/main.rs)               QUYỀN AQUASCOPE          BỐ CỤC STACK & HEAP 64-BIT
───────────────────────────────────────────────────┼────────────────────────┼─────────────────────────────────────
// PHẦN A: KIỂU GIÁ TRỊ CÀI `Copy` TRÊN STACK (0 cấp phát Heap)
1. let cap = MicroUsd::from_usd_cents(10);         │ cap: [R - O] (Copy)    STACK cap: 8 byte (u64 = 100_000)
2. let usage = TokenUsage { input: 1000, out: 500};│ usage: [R - O] (Copy)  STACK usage: 16 byte (2 × u64)
3. let price = ModelPricing { in: 150k, out: 600k};│ price: [R - O] (Copy)  STACK price: 16 byte (2 × u64)

// PHẦN B: KHÓA CHUẨN HÓA & VÙNG NHỚ ĐỆM
4. let k = CacheKey::canonical(m, v, q, &tools);   │ m, q, tools: [R]       STACK k: 32 byte
                                                   │ k: [R - O]             { hash: 8B | canonical: String 24B }
                                                   │                        HEAP: chuỗi "m=...|pv=...|t=[...]|q=..."
5. cache.insert(&k, &reply);                       │ k: [R], cache: [R W]   HEAP BTreeMap<u64, CacheSlot>
                                                   │                        Mỗi CacheSlot: 56B (2×String 48B + seq 8B)

// PHẦN C: TRAIT OBJECT TRONG MCP SERVER (Con trỏ béo Data | Vtable)
6. srv.register_tool(spec, |p| ...);               │ spec, handler: [move]  RegisteredMcpTool: 88 byte
                                                   │                        { spec: McpToolSpec (72B),
                                                   │                          handler: Box<dyn Fn> (16B: data|vtable) }
                                                   │                        HEAP: closure state + McpToolSpec strings

// PHẦN D: KẾT QUẢ LƯỢT CHẠY TỐI ƯU NICHE
7. let res: HarnessTurnResult = harness.run_turn();│ res: [R - O]           STACK res: 88 byte (aligned 8)
                                                   │                        { rendered_prompt: 24B, response: 24B,
                                                   │                          mcp_output: Option<String> (24B — NICHE!),
                                                   │                          cost: 8B, prompt_version: 4B,
                                                   │                          cache_hit: 1B + 3B padding }
```

Dưới đây là **dấu vết thực thi từng bước** khi vận hành `AgentHarness` qua bốn pha liên tiếp — Turn 1 trúng hụt bộ đệm (Miss), Turn 2 trúng bộ đệm (Hit), nâng cấp phiên bản prompt `v1 -> v2` làm mất hiệu lực bộ đệm, và Turn 4 bị cầu dao ngân sách chặn đứng:

```text
DẤU VẾT THỰC THI `AgentHarness::run_turn` (từ Turn 1 đến Ngắt Cầu Dao)
──────────────────────────────────────────────────────────────────────────────────────────────────
Cấu hình đầu vào: model = "economy-model" (0.15 USD/1M in, 0.60 USD/1M out) | cap = 1_000 MicroUsd
                  MCP tools = ["echo", "kv_lookup", "word_count"]

[PHA 1] Turn 1: prompt v1 ("Role: {role}"), q = "runtime?", mcp_call = Some("kv_lookup", key="runtime")
  ├─ 1. prompts.render -> "Role: Rust Auditor" (v1 hợp lệ)
  ├─ 2. mcp.list_tools -> ["echo", "kv_lookup", "word_count"]
  ├─ 3. CacheKey::canonical -> "m=economy-model|pv=1|t=[echo,kv_lookup,word_count]|q=runtime?"
  ├─ 4. cache.get -> None (MISS; misses = 1)
  ├─ 5. mcp.call_tool("kv_lookup") -> Ok("rust-2024-std")
  ├─ 6. llm_fn(...) -> ("Verified: rust-2024-std", TokenUsage { in: 1_000, out: 500 })
  ├─ 7. cost.record_usage -> in = 150, out = 300 -> tổng = 450 MicroUsd <= 1_000 (OK! spent = 450)
  └─ 8. cache.insert(key, "Verified: rust-2024-std") (seq = 1; entries = 1)

[PHA 2] Turn 2: CÙNG đầu vào, prompt vẫn v1
  ├─ 1..3. Dựng lại đúng CacheKey ("...|pv=1|...")
  ├─ 4. cache.get -> Some("Verified: rust-2024-std") (HIT; hits = 1; canonical == canonical!)
  └─ TRẢ VỀ NGAY: cache_hit = true, cost = 0 MicroUsd, mcp_output = None (`llm_fn` KHÔNG CHẠY!)

[PHA 3] Nâng cấp Prompt: `harness.prompts.register_version("default_agent", "V2 Role: {role}")`
  ├─ prompts.active["default_agent"] đổi từ 1 ──► 2
  ├─ Turn 3 với CÙNG q = "runtime?":
  │    └─ CacheKey::canonical -> "...|pv=2|..." ≠ "...|pv=1|..." ──► TỰ ĐỘNG CACHE MISS!
  └─ `llm_fn` chạy với prompt mới v2; sau khi tính phí thành công (450 + 450 = 900 <= 1_000), lưu seq = 2.

[PHA 4] Turn 4: Câu hỏi mới "heavy", `llm_fn` báo tiêu thụ cost = 500 MicroUsd
  ├─ projected = 900 + 500 = 1_400 > 1_000 (`budget_cap`)
  ├─ cost.record_usage TRẢ VỀ `Err(BudgetError::CapExceeded { spent: 900, attempted: 500, cap: 1_000 })`
  └─ HÀM THOÁT NGAY LẬP TỨC: `total_spent` VẪN LÀ 900 MicroUsd, câu trả lời mới KHÔNG vào RequestCache!
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về bố cục bộ nhớ, thứ tự điều phối `run_turn` và vòng đời bộ đệm qua ba câu hỏi sau:

1. Tại sao trường `mcp_output: Option<String>` bên trong `HarnessTurnResult` chỉ chiếm `24` byte trên kiến trúc `64`-bit (bằng đúng kích thước `String`) thay vì `32` byte, trong khi trường `handler: Box<dyn Fn(...)>` bên trong `RegisteredMcpTool` lại chiếm `16` byte thay vì `8` byte?
2. Trong dấu vết 4 pha ở trên, sau khi nâng prompt lên `v2` ở Pha 3 (khi `cache_capacity = 64` và kho chưa bị đẩy slot cũ), nếu đội vận hành phát hiện prompt `v2` có vấn đề và gọi `harness.prompts.rollback("default_agent")` quay về `v1`, lượt gọi tiếp theo với `q = "runtime?"` sẽ Cache Hit hay Cache Miss?
3. Điều gì xảy ra nếu một lập trình viên đảo ngược hai dòng cuối của `AgentHarness::run_turn` — gọi `self.cache.insert(&cache_key, &reply)` **trước** rồi mới gọi `self.cost.record_usage(&self.config.model, usage)?`?

- **Phân tích**:
  1. `String` chứa con trỏ `NonNull<u8>` trỏ tới vùng đệm Heap và được trình biên dịch bảo đảm không bao giờ bằng `0`. Nhờ **tối ưu hóa khe trống (*niche optimization*)**, Rust dùng chính giá trị địa chỉ `0` làm thẻ đánh dấu biến thể `None`, giúp `Option<String>` gọn đúng `24` byte (`ptr | cap | len`). Ngược lại, `Box<dyn Fn(...)>` là **con trỏ béo (*fat pointer*)** gồm hai con trỏ `8` byte: một con trỏ trỏ tới trạng thái dữ liệu đã đóng gói của closure trên Heap và một con trỏ trỏ tới bảng hàm ảo (*vtable*) của trait `Fn` — tổng cộng `16` byte.
  2. Lượt gọi ngay sau khi `rollback` về `v1` sẽ **Cache Hit** tức thì với chi phí `0 MicroUsd`! Vì nâng cấp lên `v2` chỉ tạo thêm một mục mới mang `pv=2` chứ không xóa mục `pv=1` (vốn vẫn nằm yên trong `RequestCache` với `seq = 1` cho đến khi bị đẩy do đầy dung lượng). Đây là lợi ích lớn trong sản xuất: quay đầu về phiên bản prompt ổn định không chỉ khôi phục hành vi mà còn tận dụng lại ngay bộ đệm ấm đã tích lũy trước đó.
  3. Nếu chèn vào bộ đệm trước khi ghi nhận chi phí, một lượt gọi vượt trần ngân sách vẫn trả về `Err(HarnessError::Budget(BudgetError::CapExceeded { .. }))` ở lần đầu tiên, **nhưng câu trả lời đã lén lút nằm sẵn trong `RequestCache`**. Ngay ở lần gọi thứ hai với cùng câu hỏi, `run_turn` sẽ trúng bộ đệm ở Bước 3 và trả về kết quả miễn phí — tạo ra lỗ hổng vượt rào ngân sách nghiêm trọng!
</details>

---

### 7. Bảng Đối Chiếu Liên Ngôn Ngữ (`C/C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn Mực *Effective Rust*

Việc đóng gói một harness tác tử sẵn sàng sản xuất phơi bày rõ rệt sự đánh đổi giữa bốn hệ sinh thái ngôn ngữ công nghiệp:

| Tiêu chí kỹ thuật | `C / C++` (Nhúng / Engine hiệu năng cao) | `Python` (`agent-harness-course` M12–14) | `Go` (Dịch vụ hạ tầng cloud) | `Rust 2024` (`ch124` — thuần `std`) |
|---|---|---|---|---|
| **Kế toán chi phí (`Cost`)** | Tự bọc `uint64_t`; tràn số nguyên không dấu âm thầm bọc vòng nếu thiếu kiểm tra trước mỗi phép toán | Thường dùng `float` mặc định (lệch IEEE-754) hoặc phải nhớ nhập `Decimal` với chi phí hiệu năng cao hơn | Dễ dùng `float64` gây trôi; số nguyên `uint64` không có kiểm tra tràn ở phép cộng mặc định | **`MicroUsd(u64)`** kết hợp nâng rộng **`u128`** và **`checked_add`**; ranh giới lỗi ép xử lý qua `Result<_, BudgetError>` |
| **Phụ thuộc MCP & Triển khai** | Cần liên kết thư viện JSON ngoài (`nlohmann/json`, `yyjson`) và tự quản lý bộ nhớ chuỗi | Dễ đụng độ phiên bản giữa `openai`, `mcp`, `pydantic`, `httpx` trong cùng môi trường ảo | Phụ thuộc `encoding/json` chuẩn gọn nhưng phải dùng struct tag & con trỏ interface trống `any` | **0 crate ngoài**, `#![forbid(unsafe_code)]`; JSON-RPC 2.0 thuần `std` gói gọn trong một nhị phân tĩnh |
| **Khóa đệm & Tính tất định** | Thứ tự `std::unordered_map` không ổn định; dễ rò rỉ hoặc treo con trỏ chuỗi khi quản lý slot đệm | `dict` & `set` dùng hash randomization theo tiến trình (`PYTHONHASHSEED`), dễ làm xáo trộn thứ tự công cụ | Phép duyệt `map` trong Go **cố tình ngẫu nhiên hóa mỗi vòng lặp** — phải luôn ép `slices.Sort` thủ công | **`BTreeMap` / `BTreeSet`** giữ thứ tự từ điển tất định tự nhiên; `fnv1a_64` kết hợp kiểm tra trùng `canonical` |
| **Hợp đồng lỗi & Thu hồi** | Mã lỗi rời rạc hoặc ngoại lệ C++ dễ bỏ sót tại ranh giới tầng | Ngoại lệ runtime (`KeyError`, `ValueError`, lỗi mạng) chỉ lộ khi chạm đúng nhánh lúc đang chạy | Trả cặp `(res, err)`; người gọi dễ bỏ qua kiểm tra `err` hoặc nhận `nil` không tường minh | **`HarnessError` phân nhánh đóng** (`Prompt` / `Budget` / `Mcp`) buộc khớp đầy đủ lúc biên dịch |
| **Khả năng di động đa đích** | Phụ thuộc trình biên dịch và ABI từng hệ điều hành khi đóng gói plugin | Cần cả trình thông dịch CPython + cây dependency khi chạy trên edge/sandbox | Nhị phân tĩnh kèm runtime Goroutine + GC vài MB; hỗ trợ WASI còn hạn chế | Biên dịch đồng nhất cho **x86_64, ARM64 và `wasm32-wasip1`** chạy trực tiếp trong sandbox trình duyệt |

#### Chuẩn mực Effective Rust cho Production Harness (`❌` vs `✅`)

1. **Hạch toán chi phí bằng `f64` và nhân trực tiếp trên `u64` trước khi chia**:
   - ❌ **Đối mẫu**: Lưu `total_spent: f64` hoặc tính `(tokens * rate_per_million) / 1_000_000` trong `u64`, rồi cộng `total_spent += cost` trước khi kiểm tra vượt ngưỡng ngân sách.
   - ✅ **Chuẩn mực**: Đóng gói đơn vị bất biến **`MicroUsd(u64)`** (`Display` định dạng `{whole}.{frac:06} USD`), ép kiểu sang **`u128`** trước khi nhân, dùng `checked_add` để tính `projected`, và chỉ ghi nhận vào `total_spent` sau khi xác nhận `projected <= budget_cap`.
2. **Lưu bộ đệm trước khi thanh toán hoặc bỏ quên phiên bản prompt và thứ tự công cụ**:
   - ❌ **Đối mẫu**: Tạo khóa bộ đệm chỉ từ `(model, user_input)`, giữ nguyên thứ tự tập công cụ từ bảng băm ngẫu nhiên, hoặc chèn vào cache trước khi gọi `CostTracker::record_usage`.
   - ✅ **Chuẩn mực**: Sắp xếp bất biến danh sách công cụ (`sort_unstable()`), nhúng trực tiếp **`prompt_version`** vào `CacheKey::canonical`, và đặt lời gọi `self.cost.record_usage(...)` **trước** `self.cache.insert(...)` để lượt gọi bị chặn ngân sách không bao giờ lọt vào bộ đệm.
3. **Tin tưởng tuyệt đối vào mã băm 64-bit mà không đối chiếu khóa gốc**:
   - ❌ **Đối mẫu**: Chỉ lưu `BTreeMap<u64, String>` ánh xạ thẳng `hash -> response`. Khi hai yêu cầu khác nhau vô tình trùng mã băm FNV-1a 64-bit, hệ thống trả nhầm dữ liệu nhạy cảm của người dùng khác.
   - ✅ **Chuẩn mực**: Lưu cả `canonical: String` bên trong `CacheSlot` và kiểm tra **`slot.canonical == key.canonical`** trong `RequestCache::get` để bảo đảm tính đúng đắn tuyệt đối.
4. **Gửi mẫu prompt chứa `{placeholder}` chưa điền sang mô hình ngôn ngữ**:
   - ❌ **Đối mẫu**: Thay thế chuỗi bằng `.replace(...)` mù quáng mà không kiểm tra xem còn biến `{...}` nào chưa được cung cấp hay không, hoặc dùng bộ tách đơn giản làm hỏng luôn chuỗi JSON mẫu `{}` đi kèm.
   - ✅ **Chuẩn mực**: Phân tích trước toàn bộ giữ chỗ định danh (`is_ascii_alphanumeric() || '_'`), bỏ qua dấu ngoặc rỗng `{}` và khóa không phải định danh `{bad-key}`, từ chối sớm bằng `PromptError::MissingPlaceholder`, và luôn chuẩn bị sẵn cơ chế `rollback` về phiên bản ổn định.
5. **Đốt token LLM để thăm dò công cụ & rà soát sẵn sàng bằng tài liệu tĩnh**:
   - ❌ **Đối mẫu**: Bắt tác tử gọi LLM hỏi *"Bạn thấy máy chủ MCP có những công cụ nào?"* hoặc duy trì checklist Markdown rời rạc tách khỏi mã cấu hình.
   - ✅ **Chuẩn mực**: Dùng **`inspect_tools`** (`initialize` + `tools/list`) kiểm kê toàn bộ `McpToolSpec` với **0 token LLM**, và mã hóa 7 tiêu chí kiểm định thành **`ProductionReadinessReport::evaluate(&HarnessConfig)`** chạy tự động trong kiểm thử và trước khi khởi động dịch vụ.

---

## Mã nguồn minh họa & Thí nghiệm từng bước

Thay vì đổ toàn bộ `1.377` dòng mã của [code/ch124/src/main.rs](./code/ch124/src/main.rs) vào một khối khổng lồ khó đọc, năm thí nghiệm độc lập dưới đây bóc tách từng mô-đun của Capstone IV thành các chương trình Rust 2024 thuần `std` ngắn gọn, biên dịch và chạy ngay lập tức. Sau khi kiểm chứng từng mảnh ghép, phần tổng kết cuối mục trình bày cấu trúc đầy đủ của crate `ch124` cùng đầu ra thực tế khi chạy toàn hệ thống.

### Thí nghiệm 1: Quản Lý Phiên Bản Prompt, Lọc Giữ Chỗ & `rollback` Tức Thì (`PromptRegistry`)

Thí nghiệm đầu tiên minh họa cơ chế quản lý vòng đời prompt: đăng ký liên tiếp `v1 -> v2`, phát hiện lỗi thiếu biến `{level}` trước khi gửi suy luận, bỏ qua an toàn các cặp ngoặc JSON `{}` hoặc `{bad-key}`, và lùi nhanh về `v1` bằng `rollback`.

```rust
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
enum PromptError {
    NotFound(String),
    VersionNotFound { id: String, version: u32 },
    CannotRollback(String),
    MissingPlaceholder(String),
}

#[derive(Debug, Clone)]
struct PromptTemplate {
    version: u32,
    template: String,
}

#[derive(Default)]
struct PromptRegistry {
    versions: BTreeMap<String, Vec<PromptTemplate>>,
    active: BTreeMap<String, u32>,
}

impl PromptRegistry {
    fn register_version(&mut self, id: &str, template: &str) -> u32 {
        let list = self.versions.entry(id.to_string()).or_default();
        let ver = list.last().map_or(1, |t| t.version + 1);
        list.push(PromptTemplate { version: ver, template: template.to_string() });
        self.active.insert(id.to_string(), ver);
        ver
    }

    fn rollback(&mut self, id: &str) -> Result<u32, PromptError> {
        let cur = *self.active.get(id).ok_or_else(|| PromptError::NotFound(id.to_string()))?;
        if cur <= 1 {
            return Err(PromptError::CannotRollback(id.to_string()));
        }
        let prev = cur - 1;
        let list = self.versions.get(id).ok_or_else(|| PromptError::NotFound(id.to_string()))?;
        if !list.iter().any(|t| t.version == prev) {
            return Err(PromptError::VersionNotFound { id: id.to_string(), version: prev });
        }
        self.active.insert(id.to_string(), prev);
        Ok(prev)
    }

    fn render(&self, id: &str, vars: &[(&str, &str)]) -> Result<(u32, String), PromptError> {
        let ver = *self.active.get(id).ok_or_else(|| PromptError::NotFound(id.to_string()))?;
        let tpl = self.versions[id].iter().find(|t| t.version == ver).unwrap();
        let var_map: BTreeMap<&str, &str> = vars.iter().copied().collect();
        for ph in extract_placeholders(&tpl.template) {
            if !var_map.contains_key(ph.as_str()) {
                return Err(PromptError::MissingPlaceholder(ph));
            }
        }
        let mut out = tpl.template.clone();
        for (k, v) in vars {
            out = out.replace(&format!("{{{k}}}"), v);
        }
        Ok((ver, out))
    }
}

fn extract_placeholders(tpl: &str) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    let bytes = tpl.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{'
            && let Some(end_rel) = bytes[i + 1..].iter().position(|&b| b == b'}')
        {
            let inner = &tpl[i + 1..i + 1 + end_rel];
            if !inner.is_empty() && inner.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                keys.insert(inner.to_string());
            }
            i += 1 + end_rel + 1;
            continue;
        }
        i += 1;
    }
    keys
}

fn main() {
    let mut reg = PromptRegistry::default();
    assert_eq!(reg.register_version("auditor", "Check {crate} (json: {} / {bad-key})"), 1);
    assert_eq!(reg.register_version("auditor", "Deep audit {crate} at {level}"), 2);

    // Chặn thiếu placeholder ở v2 trước khi chạm LLM
    assert_eq!(
        reg.render("auditor", &[("crate", "ch124")]),
        Err(PromptError::MissingPlaceholder("level".into()))
    );

    // Rollback tức thì về v1 và xác nhận bỏ qua {} / {bad-key}
    assert_eq!(reg.rollback("auditor"), Ok(1));
    let (ver, rendered) = reg.render("auditor", &[("crate", "ch124")]).unwrap();
    assert_eq!(ver, 1);
    assert_eq!(rendered, "Check ch124 (json: {} / {bad-key})");
    println!("Thí nghiệm 1 OK: active=v{ver}, rendered='{rendered}'");
}
```

### Thí nghiệm 2: Số Học `MicroUsd(u64)`, Cộng Dồn Không Trôi & Cầu Dao Ngân Sách (`CostTracker`)

Thí nghiệm thứ hai chứng minh sự khác biệt giữa số thực `f64` và số nguyên `MicroUsd(u64)`: cộng dồn 10.000 lượt gọi giá `0.000100 USD` cho kết quả chính xác tuyệt đối `1.000000 USD`, tính chi phí lô lớn trong miền `u128` không tràn, và ngắt cầu dao trước khi làm thay đổi `total_spent`.

```rust
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
struct MicroUsd(u64);

impl MicroUsd {
    const MICRO_PER_USD: u64 = 1_000_000;
    fn checked_add(self, rhs: Self) -> Option<Self> {
        self.0.checked_add(rhs.0).map(Self)
    }
}

impl fmt::Display for MicroUsd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:06} USD", self.0 / Self::MICRO_PER_USD, self.0 % Self::MICRO_PER_USD)
    }
}

#[derive(Clone, Copy)]
struct ModelPricing {
    input_per_million: u64,
    output_per_million: u64,
}

#[derive(Clone, Copy)]
struct TokenUsage {
    input_tokens: u64,
    output_tokens: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum BudgetError {
    CapExceeded { spent: MicroUsd, attempted: MicroUsd, cap: MicroUsd },
}

struct CostTracker {
    cap: MicroUsd,
    spent: MicroUsd,
    pricing: BTreeMap<String, ModelPricing>,
}

impl CostTracker {
    fn estimate(&self, model: &str, u: TokenUsage) -> MicroUsd {
        let p = self.pricing[model];
        let in_c = (u.input_tokens as u128 * p.input_per_million as u128) / 1_000_000;
        let out_c = (u.output_tokens as u128 * p.output_per_million as u128) / 1_000_000;
        MicroUsd((in_c + out_c).min(u64::MAX as u128) as u64)
    }

    fn record(&mut self, model: &str, u: TokenUsage) -> Result<MicroUsd, BudgetError> {
        let cost = self.estimate(model, u);
        let projected = self.spent.checked_add(cost).ok_or(BudgetError::CapExceeded {
            spent: self.spent,
            attempted: cost,
            cap: self.cap,
        })?;
        if projected > self.cap {
            return Err(BudgetError::CapExceeded {
                spent: self.spent,
                attempted: cost,
                cap: self.cap,
            });
        }
        self.spent = projected;
        Ok(cost)
    }
}

fn main() {
    let mut pricing = BTreeMap::new();
    pricing.insert(
        "economy".to_string(),
        ModelPricing { input_per_million: 1_000_000, output_per_million: 2_000_000 },
    );
    let mut tracker = CostTracker { cap: MicroUsd(1_000_000), spent: MicroUsd(0), pricing };

    // 10.000 lượt gọi * 100 input token (= 100 micro-USD/lượt) == ĐÚNG 1.000000 USD!
    for _ in 0..10_000 {
        tracker.record("economy", TokenUsage { input_tokens: 100, output_tokens: 0 }).unwrap();
    }
    assert_eq!(tracker.spent.to_string(), "1.000000 USD");

    // Thử chi thêm 1 output token (= 2 micro-USD) -> cầu dao chặn và giữ nguyên sổ cái
    let err = tracker.record("economy", TokenUsage { input_tokens: 0, output_tokens: 1 }).unwrap_err();
    assert!(matches!(err, BudgetError::CapExceeded { spent: MicroUsd(1_000_000), .. }));
    assert_eq!(tracker.spent, MicroUsd(1_000_000));
    println!("Thí nghiệm 2 OK: spent={}, blocked cleanly!", tracker.spent);
}
```

### Thí nghiệm 3: Băm FNV-1a 64-bit, Chuẩn Hóa Thứ Tự Công Cụ & Chống Đụng Độ (`RequestCache`)

Thí nghiệm thứ ba dựng hàm băm `fnv1a_64`, kiểm chứng tính bất biến của `CacheKey::canonical` khi đảo thứ tự danh sách công cụ, chứng minh cơ chế tự vô hiệu hóa khi tăng `prompt_version`, và kiểm tra chính sách đẩy phần tử cũ nhất theo `seq` kèm chốt kiểm tra `canonical == canonical` chống va chạm băm.

```rust
use std::collections::BTreeMap;

fn fnv1a_64(input: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in input.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[derive(Debug, PartialEq, Eq)]
struct CacheKey {
    hash: u64,
    canonical: String,
}

impl CacheKey {
    fn canonical(model: &str, pv: u32, q: &str, tools: &[&str]) -> Self {
        let mut sorted = tools.to_vec();
        sorted.sort_unstable();
        let canonical = format!("m={model}|pv={pv}|t=[{}]|q={q}", sorted.join(","));
        Self { hash: fnv1a_64(&canonical), canonical }
    }
}

struct Slot {
    canonical: String,
    response: String,
    seq: u64,
}

struct RequestCache {
    max_entries: usize,
    next_seq: u64,
    slots: BTreeMap<u64, Slot>,
    evictions: u64,
}

impl RequestCache {
    fn new(cap: usize) -> Self {
        Self { max_entries: cap.max(1), next_seq: 1, slots: BTreeMap::new(), evictions: 0 }
    }

    fn get(&self, key: &CacheKey) -> Option<&str> {
        self.slots
            .get(&key.hash)
            .filter(|s| s.canonical == key.canonical)
            .map(|s| s.response.as_str())
    }

    fn insert(&mut self, key: &CacheKey, resp: &str) {
        if !self.slots.contains_key(&key.hash)
            && self.slots.len() >= self.max_entries
            && let Some(old_h) = self.slots.iter().min_by_key(|(_, s)| s.seq).map(|(&h, _)| h)
        {
            self.slots.remove(&old_h);
            self.evictions += 1;
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.slots.insert(key.hash, Slot {
            canonical: key.canonical.clone(),
            response: resp.to_string(),
            seq,
        });
    }
}

fn main() {
    let k_ab = CacheKey::canonical("economy", 1, "status", &["word_count", "echo"]);
    let k_ba = CacheKey::canonical("economy", 1, "status", &["echo", "word_count"]);
    let k_v2 = CacheKey::canonical("economy", 2, "status", &["echo", "word_count"]);
    assert_eq!(k_ab, k_ba);
    assert_ne!(k_ab.hash, k_v2.hash);

    let mut cache = RequestCache::new(2);
    cache.insert(&k_ab, "ok-v1");
    assert_eq!(cache.get(&k_ba), Some("ok-v1"));
    assert_eq!(cache.get(&k_v2), None); // Nâng prompt v2 tự vô hiệu hóa đệm cũ

    cache.insert(&CacheKey::canonical("economy", 1, "q2", &[]), "ans2");
    cache.insert(&CacheKey::canonical("economy", 1, "q3", &[]), "ans3"); // Đẩy k_ab (seq=1)
    assert_eq!(cache.evictions, 1);
    assert_eq!(cache.get(&k_ab), None);
    println!("Thí nghiệm 3 OK: canonical='{}', evictions={}", k_ab.canonical, cache.evictions);
}
```

### Thí nghiệm 4: Máy Chủ & Khách MCP JSON-RPC 2.0 Thuần `std` Kèm `inspect_tools` 0-Token

Thí nghiệm thứ tư xây dựng máy chủ MCP thu nhỏ (`McpToolServer`) hỗ trợ đầy đủ `"initialize"`, `"tools/list"`, `"tools/call"` và cả ba mã lỗi chuẩn JSON-RPC 2.0 (`-32601`, `-32602`, `-32603`), đồng thời chứng minh `inspect_tools` khám phá toàn bộ danh sách công cụ mà không cần tới mô hình ngôn ngữ.

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
struct McpToolSpec {
    name: String,
    description: String,
    required_params: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct JsonRpcError {
    code: i32,
    message: String,
}

type ToolFn = Box<dyn Fn(&BTreeMap<String, String>) -> Result<String, String>>;

struct RegisteredTool {
    spec: McpToolSpec,
    handler: ToolFn,
}

#[derive(Default)]
struct McpToolServer {
    tools: BTreeMap<String, RegisteredTool>,
}

impl McpToolServer {
    fn register_tool<F>(&mut self, spec: McpToolSpec, handler: F)
    where
        F: Fn(&BTreeMap<String, String>) -> Result<String, String> + 'static,
    {
        self.tools.insert(spec.name.clone(), RegisteredTool { spec, handler: Box::new(handler) });
    }

    fn handle(&self, method: &str, params: &BTreeMap<String, String>) -> Result<String, JsonRpcError> {
        match method {
            "initialize" => Ok("protocolVersion=2024-11-05".to_string()),
            "tools/list" => Ok(self
                .tools
                .values()
                .map(|t| format!("{}|{}|{}", t.spec.name, t.spec.description, t.spec.required_params.join(",")))
                .collect::<Vec<_>>()
                .join("\n")),
            "tools/call" => {
                let name = params.get("name").ok_or_else(|| JsonRpcError {
                    code: -32602,
                    message: "missing param 'name'".into(),
                })?;
                let tool = self.tools.get(name).ok_or_else(|| JsonRpcError {
                    code: -32602,
                    message: format!("unknown tool '{name}'"),
                })?;
                for req in &tool.spec.required_params {
                    if !params.contains_key(req) {
                        return Err(JsonRpcError {
                            code: -32602,
                            message: format!("missing required param '{req}'"),
                        });
                    }
                }
                (tool.handler)(params).map_err(|msg| JsonRpcError { code: -32603, message: msg })
            }
            other => Err(JsonRpcError { code: -32601, message: format!("Method not found: {other}") }),
        }
    }
}

fn inspect_tools_zero_tokens(srv: &McpToolServer) -> Result<Vec<McpToolSpec>, JsonRpcError> {
    let _proto = srv.handle("initialize", &BTreeMap::new())?;
    let raw = srv.handle("tools/list", &BTreeMap::new())?;
    let specs = raw
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let p: Vec<&str> = l.splitn(3, '|').collect();
            McpToolSpec {
                name: p[0].to_string(),
                description: p[1].to_string(),
                required_params: p[2].split(',').filter(|s| !s.is_empty()).map(str::to_string).collect(),
            }
        })
        .collect();
    Ok(specs)
}

fn main() {
    let mut srv = McpToolServer::default();
    srv.register_tool(
        McpToolSpec {
            name: "safe_div".into(),
            description: "Divide two integers".into(),
            required_params: vec!["a".into(), "b".into()],
        },
        |p| {
            let a: i64 = p["a"].parse().map_err(|_| "invalid a".to_string())?;
            let b: i64 = p["b"].parse().map_err(|_| "invalid b".to_string())?;
            if b == 0 { Err("divide by zero".into()) } else { Ok((a / b).to_string()) }
        },
    );

    // 1. Khám phá công cụ với 0 token LLM
    let discovered = inspect_tools_zero_tokens(&srv).unwrap();
    assert_eq!(discovered.len(), 1);

    // 2. Ba mã lỗi JSON-RPC 2.0 chuẩn (-32601, -32602, -32603) & trường hợp hợp lệ
    assert_eq!(srv.handle("bad/method", &BTreeMap::new()).unwrap_err().code, -32601);

    let mut args = BTreeMap::from([("name".into(), "safe_div".into()), ("a".into(), "42".into())]);
    assert_eq!(srv.handle("tools/call", &args).unwrap_err().code, -32602);

    args.insert("b".into(), "0".into());
    assert_eq!(srv.handle("tools/call", &args).unwrap_err().code, -32603);

    args.insert("b".into(), "7".into());
    assert_eq!(srv.handle("tools/call", &args).unwrap(), "6");
    println!("Thí nghiệm 4 OK: discovered={} tool(s), JSON-RPC codes verified!", discovered.len());
}
```

### Thí nghiệm 5: Kiểm Toán 7 Tiêu Chí Sản Xuất (`ProductionReadinessReport`)

Thí nghiệm cuối cùng hiện thực hóa bảng đánh giá 7 cổng kỹ thuật của Module 14 thành mã kiểm định chạy trực tiếp trên cấu hình `HarnessConfig`, chứng minh cấu hình mặc định đạt `7/7` (`ready_for_prod == true`) và tự động phát hiện chính xác từng cổng bị vô hiệu hóa.

```rust
#[derive(Clone)]
struct HarnessConfig {
    budget_cap_micro_usd: u64,
    cache_capacity: usize,
    max_steps: usize,
    hitl_enabled: bool,
    tracing_enabled: bool,
    prompt_version_pinned: bool,
    mcp_discovery_verified: bool,
}

impl Default for HarnessConfig {
    fn default() -> Self {
        Self {
            budget_cap_micro_usd: 250_000,
            cache_capacity: 64,
            max_steps: 8,
            hitl_enabled: true,
            tracing_enabled: true,
            prompt_version_pinned: true,
            mcp_discovery_verified: true,
        }
    }
}

struct ReadinessCheck {
    id: &'static str,
    passed: bool,
}

struct ProductionReadinessReport {
    checks: Vec<ReadinessCheck>,
    score_out_of_7: usize,
    ready_for_prod: bool,
}

impl ProductionReadinessReport {
    fn evaluate(cfg: &HarnessConfig) -> Self {
        let checks = vec![
            ReadinessCheck { id: "budget_cap_enforced", passed: cfg.budget_cap_micro_usd > 0 },
            ReadinessCheck { id: "request_cache_enabled", passed: cfg.cache_capacity > 0 },
            ReadinessCheck { id: "bounded_step_loop", passed: (1..=32).contains(&cfg.max_steps) },
            ReadinessCheck { id: "hitl_guardrails_active", passed: cfg.hitl_enabled },
            ReadinessCheck { id: "structured_tracing_enabled", passed: cfg.tracing_enabled },
            ReadinessCheck { id: "prompt_version_pinned", passed: cfg.prompt_version_pinned },
            ReadinessCheck { id: "mcp_tools_pre_inspected", passed: cfg.mcp_discovery_verified },
        ];
        let score = checks.iter().filter(|c| c.passed).count();
        Self { ready_for_prod: score == checks.len(), score_out_of_7: score, checks }
    }
}

fn main() {
    let prod = ProductionReadinessReport::evaluate(&HarnessConfig::default());
    assert_eq!(prod.score_out_of_7, 7);
    assert!(prod.ready_for_prod);

    let staging = HarnessConfig {
        budget_cap_micro_usd: 0,
        max_steps: 100,
        ..HarnessConfig::default()
    };
    let report = ProductionReadinessReport::evaluate(&staging);
    assert_eq!(report.score_out_of_7, 5);
    assert!(!report.ready_for_prod);
    let failed: Vec<&str> = report.checks.iter().filter(|c| !c.passed).map(|c| c.id).collect();
    assert_eq!(failed, vec!["budget_cap_enforced", "bounded_step_loop"]);
    println!("Thí nghiệm 5 OK: prod=7/7, failed gates={failed:?}");
}
```

### Giải phẫu Crate Hoàn Chỉnh `ch124` & Chạy Kiểm Chứng Toàn Chủ Đề 31

Toàn bộ `1.377` dòng mã nguồn trong [code/ch124/src/main.rs](./code/ch124/src/main.rs) (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, `0` khối `#[allow(dead_code)]`, tương thích cả native lẫn `wasm32-wasip1`) được tổ chức thành năm mô-đun công khai và bảo vệ bằng `20` bài kiểm thử đơn vị tất định:

1. **`pub mod prompts` (`152` dòng)**: Định nghĩa `PromptTemplate`, `PromptError`, `PromptRegistry` cùng `extract_placeholders` lọc định danh ASCII an toàn.
2. **`pub mod cost` (`166` dòng)**: Định nghĩa `MicroUsd(u64)`, `ModelPricing`, `TokenUsage`, `BudgetError` và `CostTracker` dùng tính toán `u128` chống tràn trước khi ngắt cầu dao.
3. **`pub mod cache` (`128` dòng)**: Định nghĩa `fnv1a_64`, `CacheKey::canonical`, `CacheStats` và `RequestCache` với chính sách đẩy phần tử FIFO theo `seq` và kiểm tra trùng `canonical`.
4. **`pub mod mcp` (`237` dòng)**: Triển khai trọn vẹn giao thức MCP JSON-RPC 2.0 thuần `std` (`McpToolServer`, `InMemoryMcpClient`, `inspect_tools`, `format_inspection_report`).
5. **`pub mod harness` (`215` dòng) + `demo_offline()` & `20` unit tests (`451` dòng)**: Kết nối toàn bộ pipeline trong `AgentHarness::run_turn`, chạy trình diễn 3 pha của Capstone IV và kiểm thử mọi ca biên (`CapExceeded`, nâng cấp prompt vô hiệu hóa cache, dung lượng `0` kẹp về `1`, bỏ qua ngoặc `{}`/`{bad-key}`, mã lỗi `-32601`/`-32602`/`-32603`).

Chạy kiểm chứng riêng `ch124` hoặc đồng loạt toàn bộ **Chủ đề 31 (`ch121`–`ch124`)** từ thư mục `code/`:

```bash
cd code
cargo run -p ch124
cargo test -p ch124
cargo test -p ch121 -p ch122 -p ch123 -p ch124
```

Khi chạy `cargo run -p ch124`, kết quả thực thi tất định thu được như sau:

```text
=== Ch124 (Capstone IV): Production Agent Harness & Pure-std MCP ===
MCP Tools Discovered: 3
  - echo (params: [text]): Echo a normalized UTF-8 payload
  - kv_lookup (params: [key]): Read static service metadata by key
  - word_count (params: [text]): Count whitespace-delimited words in text

[M12 Turn 1] cache_hit=false cost=0.000450 USD mcp=Some("rust-2024-std") reply=Verified runtime via MCP: rust-2024-std (prompt v1)
[M12 Turn 2] cache_hit=true cost=0.000000 USD remaining_budget=0.099550 USD
[M14 Readiness] score=7/7 ready_for_prod=true
```

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi hợp nhất nhiều mô-đun có trạng thái đột biến (`PromptRegistry`, `CostTracker`, `RequestCache`, `InMemoryMcpClient`) vào cùng một `struct AgentHarness` và dùng trait object `Box<dyn Fn(...)>` cho công cụ MCP, trình kiểm tra kiểu và trình kiểm tra mượn của `rustc --edition 2024` sẽ chặn ngay lập tức bốn nhóm lỗi kiến trúc phổ biến dưới đây trước khi chương trình kịp chạy:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Hiện tượng | Nguyên nhân trong Production Agent Harness (`ch124`) | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0502`** | `cannot borrow *self as mutable because it is also borrowed as immutable` | Giữ tham chiếu `&str` trả về từ `cache.get()` hoặc `&PromptTemplate` từ `active_template()` rồi gọi tiếp phương thức `&mut self` (như `evict_all` hoặc `register_version`) trong khi tham chiếu cũ vẫn còn sống. | Rút gọn giá trị cần dùng (`to_string()`, `.version`, `.len()`) để kết thúc vùng mượn bất biến trước khi gọi phương thức `&mut self`, hoặc để Rust tách trường rời rạc giữa `self.prompts`, `self.cache`, `self.cost`. |
| **`E0382`** | `use of moved value: args` | Truyền thẳng `BTreeMap<String, String>` vào lời gọi Turn 1 (`run_turn(..., Some(("kv_lookup", kv_args)), ...)`) rồi dùng lại biến `kv_args` cho Turn 2 mà quên nhân bản. | Truyền `kv_args.clone()` ở lượt đầu (như trong `demo_offline` của `ch124`) hoặc thiết kế hàm chỉ mượn `&BTreeMap<String, String>` nếu không cần chuyển quyền sở hữu. |
| **`E0373`** | `closure may outlive the current function, but it borrows env_tag` | Truyền closure vào `McpToolServer::register_tool` (yêu cầu ràng buộc `'static` trong `Box<dyn Fn(...)>`) nhưng closure lại mượn tham chiếu cục bộ thay vì sở hữu dữ liệu. | Thêm từ khóa `move` trước danh sách tham số closure (`move |params| ...`) để chuyển quyền sở hữu biến môi trường vào bên trong closure trên Heap. |
| **`E0277`** | `? couldn't convert the error to HarnessError` | Dùng toán tử `?` trực tiếp trên `PromptError`, `BudgetError` hoặc `JsonRpcError` bên trong hàm trả `Result<_, HarnessError>` khi chưa cài `From<...>`. | Gọi `.map_err(HarnessError::Prompt)` / `.map_err(HarnessError::Budget)` / `.map_err(HarnessError::Mcp)` như trong `AgentHarness::run_turn`, hoặc cài thêm `impl From<E> for HarnessError`. |
| **Tràn số / Đụng độ khóa** | Chi phí bị sai hoặc Cache Hit nhầm trên hai phiên bản prompt khác nhau | Nhân `tokens * rate` trong `u64` cho lô hàng triệu token, dùng `HashMap` không ổn định thứ tự, hoặc quên đưa `prompt_version` vào `CacheKey`. | Nâng rộng sang `u128` khi nhân rồi chia `1_000_000`; sắp xếp `tool_names`, nhúng `prompt_version` và đối chiếu `slot.canonical == key.canonical`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa đầu tiên tái hiện chính xác cặp lỗi **Borrow Checker & Move Semantics (`E0502` & `E0382`)** khi thao tác với bộ đệm tham chiếu chuỗi và truyền tham số `BTreeMap` cho công cụ MCP qua hai lượt gọi liên tiếp:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Borrow Checker & Move: E0502 & E0382):
use std::collections::BTreeMap;

struct MiniCache {
    slots: BTreeMap<u64, String>,
}

impl MiniCache {
    fn get_cached(&self, k: u64) -> Option<&str> {
        self.slots.get(&k).map(|s| s.as_str())
    }
    fn evict_all(&mut self) {
        self.slots.clear();
    }
    fn refresh_on_hit(&mut self, k: u64) -> Option<usize> {
        let hit = self.get_cached(k)?;
        self.evict_all();
        Some(hit.len())
    }
}

fn dispatch_mcp(_tool: &str, _args: BTreeMap<String, String>) {}

fn main() {
    let mut c = MiniCache { slots: BTreeMap::new() };
    let _ = c.refresh_on_hit(1);

    let mut args = BTreeMap::new();
    args.insert("key".to_string(), "runtime".to_string());
    dispatch_mcp("kv_lookup", args);
    dispatch_mcp("kv_lookup", args);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0502]: cannot borrow `*self` as mutable because it is also borrowed as immutable
  --> /tmp/repro_a.rs:16:9
   |
15 |         let hit = self.get_cached(k)?;
   |                   ---- immutable borrow occurs here
16 |         self.evict_all();
   |         ^^^^^^^^^^^^^^^^ mutable borrow occurs here
17 |         Some(hit.len())
   |              --- immutable borrow later used here

error[E0382]: use of moved value: `args`
  --> /tmp/repro_a.rs:30:31
   |
27 |     let mut args = BTreeMap::new();
   |         -------- move occurs because `args` has type `BTreeMap<String, String>`, which does not implement the `Copy` trait
28 |     args.insert("key".to_string(), "runtime".to_string());
29 |     dispatch_mcp("kv_lookup", args);
   |                               ---- value moved here
30 |     dispatch_mcp("kv_lookup", args);
   |                               ^^^^ value used here after move
   |
note: consider changing this parameter type in function `dispatch_mcp` to borrow instead if owning the value isn't necessary
  --> /tmp/repro_a.rs:21:37
   |
21 | fn dispatch_mcp(_tool: &str, _args: BTreeMap<String, String>) {}
   |    ------------ in this function    ^^^^^^^^^^^^^^^^^^^^^^^^ this parameter takes ownership of the value
help: consider cloning the value if the performance cost is acceptable
   |
29 |     dispatch_mcp("kv_lookup", args.clone());
   |                                   ++++++++
```

Chú ý cách `AgentHarness::run_turn` trong `ch124` tránh được `E0502` một cách thanh lịch: khi `self.cache.get(&cache_key)` trả về `Some(cached)` (mượn `&mut self.cache`), hàm lập tức chuyển đổi `cached.to_string()` thành `String` sở hữu rồi trả `Ok(HarnessTurnResult { ... })` ngay lập tức, giải phóng hoàn toàn vùng mượn trên `self.cache`. Tương tự, với trường hợp thiếu `map_err` hoặc quên từ khóa `move` trên closure `'static` của `McpToolServer`, trình biên dịch sinh cặp lỗi **`E0277` & `E0373`**:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (Error Conversion & Closure Lifetime: E0277 & E0373):
use std::collections::BTreeMap;

type ToolFn = Box<dyn Fn(&BTreeMap<String, String>) -> Result<String, String>>;

struct MiniServer {
    tools: BTreeMap<String, ToolFn>,
}

impl MiniServer {
    fn register_tool<F>(&mut self, name: &str, handler: F)
    where
        F: Fn(&BTreeMap<String, String>) -> Result<String, String> + 'static,
    {
        self.tools.insert(name.to_string(), Box::new(handler));
    }
}

#[derive(Debug)]
struct PromptError;

#[derive(Debug)]
enum HarnessError {
    Prompt(PromptError),
}

fn check_prompt() -> Result<(), PromptError> {
    Err(PromptError)
}

fn run_turn_bad() -> Result<(), HarnessError> {
    check_prompt()?;
    Ok(())
}

fn main() {
    let mut srv = MiniServer { tools: BTreeMap::new() };
    let env_tag = String::from("prod");
    srv.register_tool("tag", |_| Ok(env_tag.clone()));
    let _ = run_turn_bad();
}
```

Đầu ra chẩn đoán tương ứng từ `rustc --edition 2024`:

```text
error[E0277]: `?` couldn't convert the error to `HarnessError`
  --> /tmp/repro_b.rs:31:19
   |
30 | fn run_turn_bad() -> Result<(), HarnessError> {
   |                      ------------------------ expected `HarnessError` because of this
31 |     check_prompt()?;
   |     --------------^ the trait `From<PromptError>` is not implemented for `HarnessError`
   |     |
   |     this can't be annotated with `?` because it has type `Result<_, PromptError>`
   |
note: `HarnessError` needs to implement `From<PromptError>`
  --> /tmp/repro_b.rs:22:1
   |
22 | enum HarnessError {
   | ^^^^^^^^^^^^^^^^^
   = note: the question mark operation (`?`) implicitly performs a conversion on the error value using the `From` trait

error[E0373]: closure may outlive the current function, but it borrows `env_tag`, which is owned by the current function
  --> /tmp/repro_b.rs:38:30
   |
38 |     srv.register_tool("tag", |_| Ok(env_tag.clone()));
   |                              ^^^    ------- `env_tag` is borrowed here
   |                              |
   |                              may outlive borrowed value `env_tag`
   |
note: function requires argument type to outlive `'static`
  --> /tmp/repro_b.rs:38:5
   |
38 |     srv.register_tool("tag", |_| Ok(env_tag.clone()));
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
help: to force the closure to take ownership of `env_tag` (and any other referenced variables), use the `move` keyword
   |
38 |     srv.register_tool("tag", move |_| Ok(env_tag.clone()));
   |                              ++++
```

Nguyên nhân gốc của `E0373` là rõ ràng: `McpToolServer` lưu trữ `ToolFn = Box<dyn Fn(...) + 'static>`, đồng nghĩa mỗi handler công cụ có thể sống lâu hơn hàm đã đăng ký nó. Nếu không có `move`, closure chỉ giữ tham chiếu `&env_tag` trỏ vào Stack frame sắp bị giải phóng khi `main()` hay hàm khởi tạo kết thúc; Rust chặn đứng nguy cơ con trỏ lơ lửng ngay lúc biên dịch. Còn với `E0277`, `ch124` chủ động gọi `.map_err(HarnessError::Prompt)` tại ranh giới tầng thay vì ẩn chuyển đổi ngầm, giúp người đọc nhận ra ngay nguồn phát sinh lỗi trên từng bước của `run_turn`.

---

## Tóm tắt chương & Bài tập rèn luyện

### 6 điểm cốt lõi cần ghi nhớ

1. **Quản lý phiên bản prompt là bất biến đầu vào**: `PromptRegistry` đảm bảo mọi giữ chỗ định danh `{key}` đều được cung cấp trước khi gọi LLM, bỏ qua an toàn các cặp ngoặc rỗng `{}` hay khóa lạ `{bad-key}`, và hỗ trợ `rollback` tức thì về phiên bản ổn định trước đó.
2. **Kế toán chi phí sản xuất tuyệt đối không dùng `f64`**: Kiểu `MicroUsd(u64)` nhân trong miền `u128` rồi mới chia `1_000_000`, kết hợp cầu dao `checked_add` + kiểm tra `projected <= budget_cap` trước khi cập nhật `total_spent`, loại bỏ hoàn toàn sai số trôi dấu phẩy động và lỗi ghi khống sổ cái.
3. **Khóa đệm phải chuẩn hóa và gắn phiên bản**: `CacheKey::canonical` sắp xếp danh sách công cụ (`sort_unstable`) và nhúng trực tiếp `prompt_version`, khiến bản nâng cấp prompt tự động vô hiệu hóa bộ đệm cũ, trong khi `slot.canonical == key.canonical` ngăn triệt để va chạm băm FNV-1a 64-bit.
4. **MCP JSON-RPC 2.0 thuần `std` khám phá công cụ với 0 token**: `McpToolServer` và `InMemoryMcpClient` cài đặt đầy đủ bắt tay `initialize`, liệt kê `tools/list`, thực thi `tools/call` với mã lỗi chuẩn (`-32601`, `-32602`, `-32603`), cho phép `inspect_tools` kiểm kê năng lực máy chủ mà không tiêu tốn một token suy luận nào.
5. **Thứ tự thực thi trong `AgentHarness::run_turn` bảo vệ ngân sách lẫn bộ đệm**: Xác thực prompt → tra bộ đệm → gọi MCP → gọi LLM → kiểm tra và trừ ngân sách → mới chèn vào bộ đệm; bất kỳ lỗi `CapExceeded` nào cũng hủy bước ghi cache.
6. **Sẵn sàng sản xuất phải kiểm định được bằng mã (`ProductionReadinessReport`)**: 7 hạng mục của Module 14 (ngân sách, cache, trần bước `1..=32`, HITL, tracing, ghim prompt, xác thực MCP) trở thành cổng tự động trả `ready_for_prod == true` chỉ khi đạt đủ `7/7`.

---

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Quản Lý Phiên Bản Prompt & Cầu Dao Chi Phí `MicroUsd`)**:
   Sử dụng `PromptRegistry`, `PromptError`, `CostTracker`, `MicroUsd`, `ModelPricing`, `TokenUsage` và `BudgetError` của crate `ch124` để viết hàm `pub fn exercise_prompts_and_budget()` kèm kiểm thử `#[test]` và `pub fn main()`:
   - Tạo `PromptRegistry::new()`, đăng ký hai phiên bản cho `"reviewer"`: v1 là `"Review {crate}"`, v2 là `"Audit {crate} at {level}"`. Xác nhận gọi `render` ở v2 mà thiếu `"level"` trả `Err(PromptError::MissingPlaceholder(_))`. Sau đó gọi `rollback("reviewer")` để quay về v1 và `render("reviewer", &[("crate", "ch124")])` thành công.
   - Tạo `CostTracker::new(MicroUsd(500))` và gán bảng giá cho `"fast-llm"` (`input_per_million: 1_000_000`, `output_per_million: 2_000_000`). Ghi nhận tiêu thụ lần 1 (`100` input + `150` output = `400` micro-USD) thành công (`remaining_budget() == MicroUsd(100)`), rồi thử ghi thêm lần 2 (`100` input + `50` output = `200` micro-USD) và xác nhận cầu dao chặn trả `Err(BudgetError::CapExceeded { .. })` với `total_spent()` giữ nguyên `MicroUsd(400)`.

2. **Bài tập 2 (Trung bình — Máy Chủ MCP Thuần `std` & Khám Phá Công Cụ Không Cần LLM)**:
   Sử dụng `McpToolServer`, `McpToolSpec`, `InMemoryMcpClient` và `inspect_tools` của crate `ch124` để viết hàm `pub fn exercise_pure_std_mcp_server()` kèm kiểm thử `#[test]` và `pub fn main()`:
   - Dựng một `McpToolServer::new()`, đăng ký công cụ `"sum_pair"` nhận tham số bắt buộc `"a"` và `"b"` trả tổng hai số nguyên `i64` (trả `Err(...)` nếu không parse được).
   - Bọc server vào `InMemoryMcpClient::new(srv)`, gọi `inspect_tools(&mut client)` để lấy danh sách spec và xác nhận `tools.len() == 1`, tên công cụ `"sum_pair"`, và số lượt gọi giao thức `client.calls_made == 2` (`initialize` + `tools/list`).
   - Gọi `client.call_tool("sum_pair", {"a": "19", "b": "23"})` trả về `"42"`, gọi thiếu `"b"` trả mã lỗi JSON-RPC `-32602`, và gọi với `"b": "abc"` trả mã lỗi JSON-RPC `-32603`.

3. **Bài tập 3 (Nâng cao — Vòng Đời Cache Khi Nâng Cấp Prompt, Ngắt Ngân Sách & Kiểm Toán 7 Tiêu Chí)**:
   Sử dụng `AgentHarness`, `HarnessConfig`, `HarnessError`, `PromptRegistry`, `McpToolServer`, `InMemoryMcpClient`, `ProductionReadinessReport`, `BudgetError`, `MicroUsd` và `TokenUsage` của crate `ch124` để viết hàm `pub fn exercise_harness_cache_and_readiness()` kèm một bộ lọc kiểm toán `pub fn blocking_gates(cfg: &HarnessConfig) -> Vec<&'static str>`, `#[test]` và `pub fn main()`:
   - Khởi tạo `AgentHarness` với `HarnessConfig::default()`, đăng ký prompt `"default_agent"` bản v1 `"Mode: {mode}"`.
   - Gọi `harness.run_turn(&[("mode", "fast")], "status?", None, ...)` 2 lần liên tiếp với cùng đầu vào — xác nhận lần 1 `cache_hit == false`, lần 2 `cache_hit == true` và hàm `llm_fn` chỉ bị gọi đúng 1 lần.
   - Đăng ký phiên bản v2 `"ModeV2: {mode}"` lên `"default_agent"`, gọi lại `run_turn` với cùng câu hỏi `"status?"` — xác nhận cache bị vô hiệu hóa (`cache_hit == false`, `prompt_version == 2`).
   - Kiểm chứng `ProductionReadinessReport::evaluate(&harness.config)` đạt `score_out_of_7 == 7` và `ready_for_prod == true`; sau đó tắt `tracing_enabled = false` và `max_steps = 64` để xác nhận `score_out_of_7 == 5`, `ready_for_prod == false` và `blocking_gates(&degraded)` trả về đúng `["bounded_step_loop", "structured_tracing_enabled"]`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Với `rate = 1_000_000` micro-USD cho 1 triệu token, mỗi token đầu vào đúng bằng `1 MicroUsd`; còn với `output_per_million = 2_000_000`, mỗi token đầu ra đúng bằng `2 MicroUsd`. Chú ý kiểm tra `tracker.total_spent() == MicroUsd(400)` ngay sau khi nhánh gọi thứ hai trả `Err(BudgetError::CapExceeded { .. })` để chứng minh cầu dao không trừ nhầm sổ cái.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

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

#[test]
fn exercise_1_prompts_and_budget_verified() {
    exercise_prompts_and_budget();
}

pub fn main() {
    exercise_prompts_and_budget();
    println!("Bài tập 1 hoàn tất: PromptRegistry rollback + CostTracker cầu dao MicroUsd hoạt động chuẩn xác!");
}
```

</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `std::collections::BTreeMap` để dựng map tham số cho `client.call_tool`. Lưu ý sự khác nhau giữa hai mã lỗi: thiếu khóa bắt buộc `"b"` được `McpToolServer::handle_tool_call` chặn trước khi chạy handler nên trả `-32602`, còn truyền `"b": "abc"` lọt vào thân closure `parse::<i64>()` thất bại nên được bọc thành `-32603`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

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
    assert_eq!(client.calls_made, 2);

    let mut ok_args = BTreeMap::new();
    ok_args.insert("a".to_string(), "19".to_string());
    ok_args.insert("b".to_string(), "23".to_string());
    assert_eq!(client.call_tool("sum_pair", ok_args).expect("sum"), "42");

    let mut missing_args = BTreeMap::new();
    missing_args.insert("a".to_string(), "19".to_string());
    let err_missing = client.call_tool("sum_pair", missing_args).unwrap_err();
    assert_eq!(err_missing.code, -32602);

    let mut parse_err_args = BTreeMap::new();
    parse_err_args.insert("a".to_string(), "19".to_string());
    parse_err_args.insert("b".to_string(), "abc".to_string());
    let err_parse = client.call_tool("sum_pair", parse_err_args).unwrap_err();
    assert_eq!(err_parse.code, -32603);
}

#[test]
fn exercise_2_pure_std_mcp_verified() {
    exercise_pure_std_mcp_server();
}

pub fn main() {
    exercise_pure_std_mcp_server();
    println!("Bài tập 2 hoàn tất: MCP server thuần std + inspect_tools + mã lỗi -32602/-32603 đạt chuẩn!");
}
```

</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Mỗi lần gọi `harness.prompts.register_version("default_agent", ...)` tự động nâng số phiên bản và đặt phiên bản mới làm active, làm chuỗi `CacheKey::canonical` đổi từ `pv=1` sang `pv=2`. Với `blocking_gates`, chỉ cần gọi `ProductionReadinessReport::evaluate(cfg)`, lọc `checks.into_iter().filter(|c| !c.passed)` và trích `c.id`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn blocking_gates(cfg: &HarnessConfig) -> Vec<&'static str> {
    ProductionReadinessReport::evaluate(cfg)
        .checks
        .into_iter()
        .filter(|c| !c.passed)
        .map(|c| c.id)
        .collect()
}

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
    assert!(blocking_gates(&harness.config).is_empty());

    let degraded = HarnessConfig {
        max_steps: 64,
        tracing_enabled: false,
        ..harness.config.clone()
    };
    let weak = ProductionReadinessReport::evaluate(&degraded);
    assert_eq!(weak.score_out_of_7, 5);
    assert!(!weak.ready_for_prod);
    assert_eq!(
        blocking_gates(&degraded),
        vec!["bounded_step_loop", "structured_tracing_enabled"]
    );
}

#[test]
fn exercise_3_harness_cache_and_readiness_verified() {
    exercise_harness_cache_and_readiness();
}

pub fn main() {
    exercise_harness_cache_and_readiness();
    println!("Bài tập 3 hoàn tất: Cache invalidation khi nâng prompt + kiểm toán 7 cổng sẵn sàng!");
}
```

</details>

---

Chương trước: [Chương 123 — Thực Thi Song Song Giới Hạn, Hàng Rào An Toàn HITL, Truy Vết Observability & Đa Tác Tử](chuong_123.md). Khám phá toàn cảnh tại [OUTLINE Chủ đề 31](docs/CHU_DE_31_OUTLINE.md), [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Jimmy Lee — *Agent Harness Course (`jiminelee/agent-harness-course`, MIT)* (<https://jiminelee.github.io/agent-harness-course/>): Modules 00–14.
2. *JSON-RPC 2.0 Specification* (<https://www.jsonrpc.org/specification>) & *Model Context Protocol (MCP) Specification* (<https://modelcontextprotocol.io/>).
3. IETF *RFC 8259: The JavaScript Object Notation (JSON) Data Interchange Format* (2017) & Martin Fowler — *Circuit Breaker Pattern*.
