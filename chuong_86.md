# Chương 86: Vòng lặp Tác tử Streaming, Kinh tế học KV-Cache, Nén Hai Tầng & Gương Ngữ cảnh Tự quản (Streaming Agent Loop, KV-Cache Economics & Live Context Mirror)

> **Vị trí trong Lộ trình Agentic AI:** **Chủ đề 26 (Ch 86–91)** là lộ trình **Deep-Track cấp sản xuất** (SSE streaming, KV-cache economics, HITL StateGraph, WAL/Saga, LoopDrill & Capstone Coding-Agent). Nếu cần đường ngắn hơn để dựng nhanh Agent Harness + MCP thuần `std` từ đầu, bạn có thể chuyển sang **Ch 121–124** trong [ROADMAP.md](./ROADMAP.md).

---

## Giới thiệu & Mục tiêu học tập

Trong các hướng dẫn nhập môn hoặc các bản mẫu chứng minh khái niệm (PoC), vòng lặp của một tác tử trí tuệ nhân tạo (AI Agent Loop) thường được biểu diễn bằng một vài dòng mã ngây thơ:

```python
# Cách tiếp cận ngây thơ thường thấy trong các bản demo:
while not done:
    response = call_llm(messages)
    if response.tool_calls:
        results = execute_tools(response.tool_calls)
        messages.append(results)
    else:
        done = True
```

Đoạn mã trên hoạt động tốt trên các kịch bản trình diễn từ 3 đến 5 lượt tương tác ngắn. Tuy nhiên, khi đưa vào **môi trường sản xuất cấp công nghiệp** (production-grade harness) — nơi một tác tử lập trình tự hành (Autonomous Coding Agent) phải chạy liên tục từ hàng chục đến hàng nghìn bước, xử lý hàng triệu token, tương tác với hệ thống tệp thật, và quản lý ngân sách tài chính nghiêm ngặt — đoạn mã ngây thơ này sẽ **lập tức sụp đổ** vì hàng loạt nguyên nhân mang tính sống còn:

1. **Hiểm họa vỡ byte UTF-8 trong luồng Server-Sent Events (SSE)**: Các nhà cung cấp mô hình ngôn ngữ lớn (LLM) trả về dữ liệu qua giao thức streaming HTTP/SSE theo các gói TCP/chunk có kích thước tùy ý. Một ký tự tiếng Việt đa byte (ví dụ chữ `ế` chiếm 3 byte `[0xe1, 0xba, 0xbf]`) có thể bị cắt ngang: 1 byte nằm ở cuối chunk trước, 2 byte nằm ở đầu chunk sau. Nếu bộ phân tích cú pháp ép kiểu chuỗi `&str` ngay lập tức, chương trình sẽ hoảng loạn (`panic!`) làm sập toàn bộ phiên làm việc của tác tử.
2. **Tràn ngăn xếp cuộc gọi (Stack Overflow) do đệ quy sâu**: Việc tổ chức vòng lặp tác tử dưới dạng hàm đệ quy (`fn step(ctx) -> fn step(...)`) mà không có cơ chế đảm bảo TCO (*Tail Call Optimization*) trong Rust sẽ khiến ngăn xếp (call stack) phình to theo thời gian thực thi. Ở bước thứ 5.000 hoặc 10.000, tiến trình sẽ cạn bộ nhớ ngăn xếp: runtime của Rust in thông báo `thread 'main' has overflowed its stack` rồi chấm dứt tiến trình bằng `abort` (tín hiệu `SIGABRT` trên Unix), làm mất toàn bộ phiên làm việc.
3. **Thảm họa thực thi lệnh cụt đuôi khi chạm trần `max_tokens`**: Khi phản hồi của mô hình chạm giới hạn độ dài token tối đa, chuỗi JSON tham số công cụ bị cắt ngang ở vị trí bất kỳ (ví dụ: `{"command": "rm -rf /tmp/build_dir"` bị mất đoạn đuôi và trở thành `rm -rf /`). Nếu bộ khung không phát hiện lý do dừng `max_tokens` và chặn đứng việc thực thi, tác tử sẽ chạy một lệnh cụt đuôi tàn phá hệ thống máy chủ.
4. **Trôi mã băm và sụp đổ kinh tế học KV-Cache**: Các hệ thống phục vụ mô hình hiện đại (như vLLM, SGLang, Anthropic Prompt Caching, OpenAI Prefix Caching) dựa hoàn toàn vào việc so khớp tiền tố tĩnh (*prefix matching*) để tái sử dụng bảng bộ nhớ đệm Khóa-Giá trị (*KV-Cache*). Nếu tác tử chèn các nội dung biến động (như đồng hồ thời gian thực, số dư tài khoản, hoặc xáo trộn thứ tự RAG theo kiểu `lost_in_middle_order`) vào phần đầu prompt, **100% bộ đệm KV-Cache bị trượt (cache miss)**. Phần tiền tố bị trượt phải trả giá đầu vào gốc (hoặc 1,25x nếu ghi lại bộ đệm) thay vì chỉ 0,1x của lần đọc cache, tức đắt gấp 10 đến 12,5 lần, đồng thời độ trễ tạo token đầu tiên (*Time To First Token - TTFT*) tăng vọt từ khoảng 200ms lên 15 giây (con số minh họa, gấp khoảng 75 lần).
5. **Làm mồ côi cặp `(tool_use, tool_result)`**: Các giao thức mô hình hiện đại (như Anthropic Claude Messages API hay OpenAI Tools) bắt buộc mọi khối `tool_use(id)` phải có chính xác một khối `tool_result(id)` tương ứng đi liền sau. Khi ngữ cảnh phình to và tác tử cắt gọt lịch sử, việc vô tình cắt mất kết quả hoặc yêu cầu gọi công cụ sẽ khiến toàn bộ phiên làm việc bị máy chủ API từ chối vĩnh viễn với mã lỗi `400 Bad Request`.
6. **Tích lũy sai số dấu phẩy động trong FinOps**: Đơn giá token thường ở mức phần triệu USD (ví dụ \$3,00 cho 1 triệu token đầu vào = \$0,000003/token). Việc cộng dồn hàng triệu lần bằng kiểu `f32` hoặc `f64` sẽ sinh ra sai số làm tròn: cộng $10^6$ lần giá trị `0.000003` bằng `f32` cho ra khoảng 3,0236 thay vì 3,0 (lệch gần 0,8%), còn `f64` cho ra 2,99999999997752 (lệch cỡ $10^{-11}$ USD). Sai số `f64` tuy nhỏ nhưng phụ thuộc thứ tự cộng, không bao giờ khớp tuyệt đối từng đơn vị với hóa đơn nhà cung cấp và làm các phép so sánh với rào chắn ngân sách cứng (*Hard Budget Gates*) thiếu tất định.
7. **Lỗ hổng leo thang đặc quyền qua gương ngữ cảnh (Edge Case #4)**: Khi cho phép tác tử tự chỉnh sửa lịch sử hội thoại của chính mình thông qua giao thức gương ngữ cảnh (`LiveContextMirror`), kẻ tấn công hoặc chính mô hình bị ảo tưởng có thể lén đổi vai trò `role=system` để cướp quyền điều khiển, bịa đặt các ID công cụ giả mạo, hoặc đảo ngược thứ tự thực thi công cụ trong quá khứ nhằm che giấu hành vi phá hoại.

```
┌──────────────────────────────────────────────────────────────────────────────┐
│       BẢN ĐỒ CÁC NGUY CƠ ĐE DỌA VÒNG LẶP TÁC TỬ CẤP SẢN XUẤT                 │
│                                                                              │
│  [ Luồng SSE Byte ] ──► [ Cắt ngang byte UTF-8 ] ──► Panic sập tiến trình    │
│  [ Vòng lặp đệ quy] ──► [ Đệ quy 10.000 bước   ] ──► Stack Overflow          │
│  [ Chạm Max Tokens] ──► [ Lệnh JSON cụt đuôi   ] ──► Thực thi nhầm rm -rf /  │
│  [ Xáo trộn Prompt] ──► [ Trượt KV-Cache 100%  ] ──► Chi phí x10, trễ x75    │
│  [ Cắt gọt thô bạo] ──► [ Mồ côi Tool ID       ] ──► Lỗi 400 Bad Request     │
│  [ Kế toán f64    ] ──► [ Sai số tích lũy      ] ──► Vỡ rào chắn ngân sách   │
│  [ Gương ngữ cảnh ] ──► [ Đảo thứ tự / Giả ID  ] ──► Phá vỡ an ninh hệ thống │
└──────────────────────────────────────────────────────────────────────────────┘
```

Kế thừa nền tảng bộ nhớ Stack/Heap ở [Chương 05](./chuong_05.md), quy tắc sở hữu và vay mượn ở [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md), xử lý lỗi bằng `Result` ở [Chương 11](./chuong_11.md), tính tất định của `BTreeMap` ở [Chương 29](./chuong_29.md)–[Chương 30](./chuong_30.md), kỹ nghệ ngữ cảnh ở [Chương 44](./chuong_44.md) và vòng lặp tác tử cơ bản ở [Chương 56](./chuong_56.md), chương này dựng trọn vẹn bộ khung tác tử cấp sản xuất trong [`code/ch86/src/main.rs`](./code/ch86/src/main.rs) (thuật ngữ chuẩn hóa tại [GLOSSARY.md](./GLOSSARY.md)). Đây cũng là nền tảng trực tiếp cho lớp chống ô nhiễm công cụ MCP ([Chương 87](./chuong_87.md)), độ bền giao thức ([Chương 89](./chuong_89.md)), `RadixAttention` ([Chương 94](./chuong_94.md)) và chuỗi bài tập harness ở [Chương 121](./chuong_121.md)–[Chương 124](./chuong_124.md).

### Bản đồ kiến trúc 8 phân khu của crate `ch86`

Toàn bộ động cơ điều phối tác tử được xây dựng bằng **100% Rust 2024 thuần `std`** (không phụ thuộc crate ngoài) và tổ chức thành 8 phân khu độc lập:

| Phân khu | Thành phần cốt lõi trong `code/ch86/src/main.rs` | Bất biến kỹ thuật được bảo vệ |
|---|---|---|
| **1. Luồng SSE & Lắp ráp lượt** | `SseFrameParser`, `SseTurnAssembler`, `check_balanced_brackets` | Giữ byte UTF-8 vỡ qua chunk; chặn `tool_use` cụt đuôi khi `max_tokens` |
| **2. Trampoline & Hàng đợi** | `Bounce<S, T>`, `run_trampoline`, `TurnInboxQueue`, `Priority` | Phẳng hóa đệ quy về $O(1)$ stack; rút 4 cấp ưu tiên giữ FIFO |
| **3. Chỉ thị & Delta Env** | `InstructionScopeResolver`, `ScopeLevel`, `DeltaEnvEmitter` | Phân tầng `Enterprise > User > Project > Directory`; chỉ phát biến động |
| **4. GSSC & Tiền tố KV-Cache** | `GsscPipeline`, `jaccard_similarity`, `PrefixStablePrompt` | Chấm điểm 6 nhân tố; giữ mã băm FNV-1a tiền tố bất biến 100% |
| **5. FinOps & ADR-0018** | `PicoDollars`, `CachePricingTier`, `CostLedger`, `LastLegUsageMeter` | Số nguyên $10^{12}$ picos/USD không trôi `f64`; tách chặng cuối chống đếm lặp |
| **6. Nén hai tầng & Probes** | `TwoTierCompactor`, `AnchoredSummary`, `CompressionProbeEvaluator` | Vi nén RAM + tóm tắt neo 6 phần không xé lẻ `(tool_use, tool_result)` |
| **7. Gương ngữ cảnh CLM** | `CtxMessage`, `MirrorPolicy`, `apply_context_mirror_edit` | 6 bất biến CLM + sửa Edge Case #4 chống giả ID và đảo thứ tự công cụ |
| **8. Thoái hóa & Cắt tỉa MAD** | `ContextDegradationDetector`, `LatentKvCompactor`, `compute_median` | Phát hiện 5 chế độ suy thoái; lọc vector KV theo ngưỡng MAD |

Mục tiêu học tập của chương:
- Giải mã luồng byte SSE an toàn khi ký tự UTF-8 đa byte bị chia cắt qua gói mạng.
- Chặn đứng lệnh gọi công cụ cụt đuôi do `max_tokens` bằng máy trạng thái lắp ráp và ngăn xếp LIFO.
- Phẳng hóa vòng lặp tác tử thành Trampoline ngăn xếp $O(1)$ kết hợp hàng đợi ưu tiên bốn cấp độ.
- Phân giải phạm vi chỉ thị bốn tầng và phát tín hiệu delta môi trường tiết kiệm token.
- Chấm điểm ngữ cảnh bằng đường ống GSSC sáu nhân tố và cố định tiền tố KV-Cache bằng `BTreeMap`.
- Hạch toán chi phí token bằng số nguyên `PicoDollars` và đồng hồ tách chặng `LastLegUsageMeter`.
- Nén ngữ cảnh hai tầng theo điểm neo sáu phần và kiểm định bằng bộ câu hỏi thăm dò.
- Bảo vệ gương ngữ cảnh CLM với sáu bất biến, phát hiện thoái hóa và cắt tỉa MAD.

---

## 2. Hình tượng hóa đời sống: Sân bay quốc tế, thẻ lên tàu và gương soi an ninh

Để hình dung toàn diện về các cấu trúc phức tạp trong chương này, hãy tưởng tượng toàn bộ hệ sinh thái của tác tử là quy trình vận hành của một **Sân bay Quốc tế 5 sao**:

```
┌────────────────────────────────────────────────────────────────────────────────┐
│                    HÌNH TƯỢNG HÓA SÂN BAY QUỐC TẾ                              │
│                                                                                │
│  [ Băng chuyền hành lý ] ──► Ghép từng mảnh kiện hàng (SSE Byte Stream)        │
│  [ Làn ưu tiên lên tàu ] ──► Phẳng hóa Trampoline, không giẫm đạp lên nhau     │
│  [ Thẻ lên máy bay    ] ──► Tiền tố KV-Cache: Số hiệu chuyến bay cố định       │
│  [ Gương soi an ninh   ] ──► LiveContextMirror (CLM): Kiểm tra vé & đồ đạc     │
│  [ Đồng hồ cân hành lý ] ──► PicoDollars & LastLegUsageMeter: Cân đến miligram │
└────────────────────────────────────────────────────────────────────────────────┘
```

### 1. Băng chuyền hành lý và Dòng sự kiện SSE
Hành lý của hành khách từ khoang máy bay được dỡ xuống và đẩy qua băng chuyền theo từng kiện rời rạc. Đôi khi, một kiện hành lý cồng kềnh (ký tự UTF-8 đa byte tiếng Việt) bị kẹt giữa hai khúc nối của băng chuyền: một nửa rơi xuống trước, một nửa rơi xuống sau.
- Nếu nhân viên mặt đất vội vàng nhặt nửa kiện đầu tiên rồi bàn giao ngay cho hành khách, kiện hàng sẽ bị rách nát (chuỗi UTF-8 lỗi $\to$ `panic!`).
- Người nhân viên chuyên nghiệp (`SseFrameParser`) sẽ đặt nửa kiện đó vào một khay đệm riêng biệt (`leftover_bytes`), kiên nhẫn đợi nửa kiện tiếp theo trôi tới, ghép chúng lại hoàn chỉnh thành một kiện nguyên vẹn rồi mới đưa ra cửa trả đồ.

### 2. Làn ưu tiên và Vòng lặp phẳng hóa Trampoline
Tại cửa kiểm soát hộ chiếu, nếu hàng nghìn hành khách đứng chồng lên vai nhau thành một cột tháp thẳng đứng (ngăn xếp cuộc gọi đệ quy), người dưới đáy sẽ gãy lưng vì chịu sức nặng quá lớn (Stack Overflow).
- Ban quản lý sân bay bố trí làn di chuyển theo hình chữ Z uốn lượn trên mặt đất (`run_trampoline`). Mỗi hành khách bước một bước rồi đứng vào vị trí tiếp theo (`Bounce::Continue`).
- Độ cao ngăn xếp luôn luôn là $O(1)$ — một người duy nhất đứng trên sàn nhà, dù đoàn người có dài tới 10.000 hành khách thì sân bay vẫn vận hành êm ái, tuyệt đối không bao giờ sập sàn.

### 3. Thẻ lên máy bay (Boarding Pass) và Tiền tố ổn định KV-Cache
Trên thẻ lên tàu của hãng hàng không, các thông tin quan trọng nhất luôn được in cố định ở phần đầu: *Tên hãng hàng không, Số hiệu chuyến bay, Mã sân bay đi/đến, Quy định an toàn quốc tế* (`StaticPrefix` và `mcp_tool_schemas`). Phần cuống vé ở đuôi chỉ ghi số ghế và giờ lên máy bay của từng chặng (`dynamic_turns`).
- Nhân viên soi mã vạch ở cửa ra máy bay chỉ cần quét qua phần đầu thẻ được in tiêu chuẩn là hệ thống nhận diện tức thì trong 1 mili-giây (Trúng KV-Cache 99%).
- Thử tưởng tượng: nếu mỗi lần hành khách đổi chỗ ngồi, hãng bay lại in lại toàn bộ điều lệ hàng không với thứ tự từ ngữ bị xáo trộn lung tung, máy quét mã vạch sẽ phải đọc lại từ đầu, khiến hàng nghìn hành khách ùn tắc ở cửa lên tàu, tiêu tốn hàng triệu lít nhiên liệu máy bay chạy không tải trên đường băng (Trượt KV-cache $\to$ chi phí vọt xà, độ trễ kéo dài).

### 4. Gương soi an ninh toàn thân (Live Context Mirror)
Trước khi bước vào khu vực cách ly, hành khách phải đi qua một tấm gương soi an ninh có vạch kẻ chuẩn mực (`render_context_mirror`).
- Nếu hành khách mang theo đồ đạc quá cồng kềnh, nhân viên an ninh yêu cầu nén nhỏ hoặc gửi vào khoang hàng hóa (`microcompact` và `AnchoredSummary`).
- Nếu có ai đó lén dán nhãn "Thanh tra Hàng không" lên ngực (`role=system` giả mạo) trong phòng thay đồ, gương an ninh sẽ tự động lột tấm nhãn đó ra và hạ cấp họ về đúng danh phận hành khách thông thường (`role=user`).
- **Quy tắc an ninh tối thượng (Sửa lỗi Edge Case #4)**: Cuống vé hành lý (`tool_result_id`) phải gắn liền ngay sau thẻ gửi đồ (`tool_use_id`). Tuyệt đối cấm hành khách tự in ra một mã gửi đồ giả mạo không có trong sổ lưu sân bay, và cấm tráo đổi cuống vé của kiện đồ này sang kiện đồ khác!

### 5. Cân hành lý điện tử và Sổ cái vi mô PicoDollars
Tại quầy thủ tục quốc tế, cước phí vượt cân hành lý không bao giờ được tính bằng cách "ước lượng áng chừng" một vài lạng (tránh sai số `f64`). Chiếc cân điện tử đo chính xác đến từng miligram và chuyển đổi sang số nguyên pico-dollar. Đồng thời, đồng hồ đo chặng (`LastLegUsageMeter`) chỉ tính tiền riêng cho kiện hành lý bạn vừa đặt lên cân, chứ không cộng dồn lại toàn bộ số hành lý của những người xếp hàng trước đó.

---

## 3. Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 3.1. Phân tích luồng Server-Sent Events (SSE) theo đặc tả WHATWG HTML & An toàn UTF-8

Giao thức SSE (đặc tả trong mục 9.2 *Server-sent events* của HTML Living Standard do WHATWG duy trì, định dạng `text/event-stream`; lưu ý RFC 8895 *không* phải đặc tả SSE tổng quát mà là đặc tả ALTO dùng SSE làm phương tiện vận chuyển) là một cơ chế truyền thông một chiều từ máy chủ về máy khách trên nền tảng HTTP/1.1 hoặc HTTP/2. Mỗi thông điệp được biểu diễn bằng một khối văn bản bao gồm các trường có tiền tố:

```text
event: text_delta\r\n
data: {"text": "Xin chào"}\r\n
id: 1001\r\n
retry: 5000\r\n
\r\n
```

Khung sự kiện được phát đi khi gặp một dòng trống, tức hai ký tự xuống dòng liên tiếp (`\n\n` hoặc `\r\n\r\n`). Đặc tả cho phép cả `\r` đơn lẻ làm dấu xuống dòng; bộ phân tích minh họa trong chương chỉ xử lý hai dạng `\n\n` và `\r\n\r\n`.

#### Vấn đề chia cắt byte UTF-8 đa byte
Trong bảng mã UTF-8, các ký tự tiếng Anh (ASCII) chỉ chiếm 1 byte (`0x00`..`0x7F`). Tuy nhiên, tiếng Việt và các ngôn ngữ có dấu sử dụng từ 2 đến 3 byte. Ví dụ:
- Chữ `ệ` trong chữ "Việt": Điểm mã Unicode là `U+1EC7`. Biểu diễn UTF-8 gồm 3 byte: `0xE1, 0xBB, 0x87`.

Khi mạng truyền tải dữ liệu, một gói TCP có thể phân đoạn ở bất kỳ vị trí nào:

```text
TCP Chunk 1: [..., 'V', 'i', 0xE1]               <-- Chỉ chứa byte đầu tiên của 'ệ'
TCP Chunk 2: [0xBB, 0x87, 't', '\n', '\n']        <-- Chứa 2 byte còn lại và kết thúc khung
```

Nếu một bộ phân tích SSE ngây thơ gọi trực tiếp `std::str::from_utf8(chunk1)`, Rust sẽ lập tức trả về lỗi `Utf8Error { valid_up_to: 2, error_len: None }` (`None` nghĩa là dữ liệu kết thúc đột ngột giữa một chuỗi byte chưa đủ, chứ không phải gặp byte sai). Nếu dùng `.unwrap()`, tiến trình tác tử sẽ sụp đổ.

#### Cơ chế giải quyết bằng vùng đệm byte liên tục (`SseFrameParser`)
Trong cài đặt của chúng ta, `SseFrameParser` duy trì một `buffer: Vec<u8>`. Khi một chunk byte mới được đẩy vào qua `push_chunk(&[u8])`:
1. Vùng đệm tích lũy byte mới vào đuôi.
2. Tìm kiếm chỉ số của chuỗi ranh giới `b"\n\n"` hoặc `b"\r\n\r\n"`.
3. Chỉ khi tìm thấy ranh giới khung hoàn chỉnh, lát cắt byte của khung đó mới được chuyển đổi sang chuỗi UTF-8. Nếu khung hợp lệ, trích xuất dữ liệu thành cấu trúc `SseFrame`.
4. Sau khi xử lý hết các khung hoàn chỉnh, dùng `self.buffer.drain(..cursor)` để dọn dẹp bộ nhớ, giữ lại chính xác các byte dang dở cho lần gọi `push_chunk` tiếp theo.

```rust
// Trích xuất cấu trúc SseFrame với trường có tên (named fields)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseFrame {
    pub event: Option<String>,
    pub data: String,
    pub id: Option<String>,
    pub retry: Option<u64>,
}
```

---

### 3.2. Lắp ráp lượt `SseTurnAssembler` & Kiểm tra ngoặc LIFO

Các sự kiện streaming từ các nhà cung cấp mô hình (như OpenAI streaming format hay Anthropic Messages stream) gửi các phần nhỏ của phản hồi văn bản và lệnh gọi công cụ:
- `text_delta`: Chứa một vài ký tự văn bản trả lời.
- `tool_call_start`: Khởi tạo yêu cầu gọi công cụ mới với `id` và `name`.
- `tool_call_delta`: Gửi từng mẩu của chuỗi JSON tham số (`arguments_json`).
- `tool_call_end`: Kết thúc một yêu cầu gọi công cụ.
- `message_stop`: Báo hiệu lý do dừng (`end_turn`, `tool_use`, `max_tokens`, `stop_sequence`).

```
Luồng SSE:
[text_delta: "Đang"] ──► [text_delta: " đọc file"] ──► [message_stop: "end_turn"]
   ===> TurnOutcome::EndTurn { content: "Đang đọc file" }

Luồng gọi công cụ:
[tool_call_start: id=c1;name=read] ──► [tool_call_delta: "{\"path\":"] ──► [tool_call_delta: "\"a.rs\"}"] ──► [tool_call_end]
   ===> TurnOutcome::ToolRequests { calls: [ToolCall { id: "c1", ... }] }
```

#### Bất biến chặn thực thi khi chạm trần `max_tokens`
Khi mô hình chạm trần token tối đa, chuỗi JSON tham số công cụ bị cắt cụt giữa chừng. Ví dụ:
`{"command": "cargo test -- --nocapture; rm -rf target/debug/build` (bị đứt ở đây, không có ngoặc đóng).
Nếu tác tử cố tình phân tích cú pháp hoặc sửa chữa chuỗi JSON này để chạy lệnh shell, hậu quả khôn lường có thể xảy ra.
`SseTurnAssembler` thực thi một bất biến sắt đá:
**Nếu `stop_reason == "max_tokens"`, trả về ngay lập tức `TurnOutcome::TruncatedMaxTokens`. Bộ khung sẽ chặn đứng việc chuyển tiếp các yêu cầu gọi công cụ này sang hệ thống thực thi, và tự động yêu cầu mô hình tiếp tục sinh (*continuation prompt*) một cách an toàn.**

#### Kiểm tra cân bằng ngoặc LIFO (`check_balanced_brackets`)
Trước khi công nhận một danh sách `ToolCall` là hợp lệ, thuật toán ngăn xếp LIFO kiểm tra chuỗi JSON:
- Đẩy `{`, `[`, `(` vào ngăn xếp.
- Khi gặp `}`, `]`, `)`, phần tử lấy ra từ đỉnh ngăn xếp phải là dấu mở tương ứng.
- Tự động bỏ qua các dấu ngoặc nằm bên trong chuỗi ký tự được bọc bởi dấu ngoặc kép `"` (có xử lý ký tự thoát `\"`).

---

### 3.3. Phẳng hóa đệ quy bằng Trampoline `Bounce<S, T>`

Trong khoa học máy tính, kỹ thuật Trampoline là một phương pháp chuyển đổi đệ quy sâu thành một vòng lặp vô hạn chạy trên bộ nhớ heap với kích thước ngăn xếp cuộc gọi cố định $O(1)$.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bounce<S, T> {
    Continue { state: S },
    Done { result: T },
}

pub fn run_trampoline<S, T, F>(initial_state: S, mut step_fn: F) -> T
where
    F: FnMut(S) -> Bounce<S, T>,
{
    let mut current = initial_state;
    loop {
        match step_fn(current) {
            Bounce::Continue { state } => current = state,
            Bounce::Done { result } => return result,
        }
    }
}
```

#### Phân tích cơ chế bộ nhớ
- Trong đệ quy truyền thống: Mỗi lần hàm `step` gọi lại chính nó, một khung ngăn xếp mới (*Stack Frame*) chứa các biến cục bộ, con trỏ lệnh và địa chỉ trả về được đẩy lên đỉnh ngăn xếp. Với độ sâu 10.000 bước, kích thước ngăn xếp mặc định của luồng trong Linux (thường là 2MB hoặc 8MB) sẽ nhanh chóng bị tràn.
- Với `run_trampoline`: Chỉ có duy nhất một khung ngăn xếp của hàm `run_trampoline`. Biến `current` được cập nhật giá trị mới qua từng vòng lặp. Dữ liệu trạng thái lớn được di chuyển bằng ngữ nghĩa chuyển quyền sở hữu (*Move Semantics*) trong Rust, hoàn toàn không tốn thêm bất kỳ byte ngăn xếp nào.

---

### 3.4. Hàng đợi lái lượt đa ưu tiên `TurnInboxQueue`

Trong quá trình tác tử đang suy nghĩ hoặc đang thực thi một công cụ chạy lâu (như biên dịch một dự án lớn), các tín hiệu từ bên ngoài có thể dồn dập gửi tới. Các tín hiệu này không bình đẳng về quyền ưu tiên.

Chúng ta định nghĩa 4 mức ưu tiên thông qua kiểu liệt kê:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    SystemCancel = 4, // Tín hiệu hủy khẩn cấp (SIGINT, kill-switch, cháy ngân sách)
    HumanSteer = 3,   // Con người can thiệp điều hướng
    PeerSignal = 2,   // Tín hiệu đồng bộ từ tác tử đồng cấp trong hệ đa tác tử
    BgNotify = 1,     // Thông báo tác vụ nền, hẹn giờ cron, đo lường liveness
}
```

Hàng đợi `TurnInboxQueue` sử dụng `BinaryHeap<InboxItem>`. Cấu trúc `InboxItem` cài đặt trait `Ord` theo quy tắc hai khóa:
1. So sánh `priority`: Mục có độ ưu tiên cao hơn sẽ luôn đứng trước.
2. Nếu cùng mức độ ưu tiên: So sánh ngược số thứ tự `sequence` (`other.sequence.cmp(&self.sequence)`). Mục nào vào trước (sequence nhỏ hơn) sẽ được lấy ra trước, bảo toàn tính chất FIFO tuyệt đối cho các thông điệp cùng cấp.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng luồng xử lý từ tầng vận chuyển byte lên vòng điều phối qua 3 tình huống sau:

1. Một gói TCP thứ nhất gửi `"event: text_delta\ndata: Ti\xE1"` (cắt ngang byte đầu của chữ `'ế'` trong `"Tiếng"`), chưa có `\n\n`. Khi gọi `SseFrameParser::push_chunk`, hàm trả về gì và phần byte dở dang nằm ở đâu?
2. Mô hình phát `tool_call_start` (`id=c1;name=bash`), gửi chuỗi tham số cụt đuôi `{"command": "rm -rf /tmp/x"`, rồi phát `message_stop` với `data: max_tokens`. `SseTurnAssembler::finalize()` sẽ trả về `Err(...)` hay `Ok(TurnOutcome::...)`? Vì sao thứ tự kiểm tra `is_truncated` lại quan trọng hơn `check_balanced_brackets`?
3. Lần lượt đẩy vào `TurnInboxQueue`: `(BgNotify, "b1")`, `(HumanSteer, "h1")`, `(HumanSteer, "h2")`, `(SystemCancel, "s1")`. Thứ tự 4 phần tử khi gọi `pop()` liên tiếp là gì?

- **Phân tích**:
  1. Vì chưa gặp ranh giới khung `\n\n` hoặc `\r\n\r\n`, `push_chunk` **chưa gọi** `std::str::from_utf8`, trả về `Vec::new()` (rỗng) và giữ nguyên toàn bộ byte dở dang trong `self.buffer`. Chỉ khi chunk kế tiếp mang phần byte còn lại của `'ế'` cùng dấu `\n\n` tới thì khung mới được giải mã trọn vẹn, tránh hoàn toàn `panic!`.
  2. `finalize()` trả về `Ok(TurnOutcome::TruncatedMaxTokens { partial_text, partial_calls })`. Điều cốt lõi là nhánh `if is_truncated` nằm **trước** vòng lặp kiểm tra `check_balanced_brackets`: nếu kiểm tra ngoặc trước, bộ khung chỉ nhận một lỗi cú pháp chung chung và khó phân biệt lỗi mạng/mô hình với trường hợp chạm trần token để kích hoạt luồng tiếp nối (*continuation*) an toàn mà tuyệt đối không thực thi lệnh cụt đuôi.
  3. Thứ tự lấy ra là `"s1"` (`SystemCancel = 4`), `"h1"` (`HumanSteer = 3`, `sequence = 1`), `"h2"` (`HumanSteer = 3`, `sequence = 2`), rồi cuối cùng `"b1"` (`BgNotify = 1`). Phép đảo chiều `other.sequence.cmp(&self.sequence)` trong `InboxItem::cmp` bảo đảm tính FIFO cho hai mục `HumanSteer` cùng cấp ưu tiên.
</details>

---

### 3.5. Phân giải phạm vi chỉ thị đa tầng & Phát hiện Delta môi trường

#### Phân tầng chỉ thị (`InstructionScopeResolver`)
Một tác tử lập trình chuyên nghiệp hoạt động dưới nhiều lớp quy chuẩn chồng lớp lên nhau. Khi xung đột xảy ra, thứ tự ưu tiên từ cao xuống thấp phải được xác lập rõ ràng:

$$\text{Enterprise (Pháp chế)} \succ \text{User (Cá nhân)} \succ \text{Project (Dự án)} \succ \text{Directory (Cục bộ)}$$

- `Enterprise`: Quy định bảo mật bắt buộc của công ty (ví dụ: cấm tải dữ liệu lên máy chủ lạ, cấm ghi vào tệp `.env`). Lớp này là **bất biến**, không bất kỳ cấu hình nào ở cấp thấp hơn được phép ghi đè.
- `User`: Sở thích cá nhân của lập trình viên (`~/.config/agent/`).
- `Project`: Hướng dẫn của dự án (`AGENTS.md`, `.github/copilot-instructions.md`).
- `Directory`: Chỉ dẫn riêng cho từng mô-đun thư mục cục bộ.

Bộ phân giải `InstructionScopeResolver` tự động sắp xếp các khối chỉ thị theo đúng thứ tự phân cấp và kết xuất chuỗi chỉ dẫn hoàn chỉnh gửi tới mô hình.

#### Bộ phát Delta môi trường (`DeltaEnvEmitter`)
Biến môi trường trong hệ thống lập trình (như `PATH`, `CARGO_HOME`, `RUSTFLAGS`) có thể thay đổi sau khi tác tử chạy các lệnh shell hoặc cài đặt công cụ mới. Nếu mỗi lượt tương tác đều gửi toàn bộ danh sách 50 biến môi trường, tác tử sẽ lãng phí hàng nghìn token vô ích.
`DeltaEnvEmitter` lưu giữ ảnh chụp cơ sở `baseline: BTreeMap<String, String>`. Qua từng lượt, nó chỉ phát ra các biến động:
- `EnvDelta::Set { key, value }`: Biến mới xuất hiện hoặc biến cũ đổi giá trị.
- `EnvDelta::Unset { key }`: Biến bị xóa bỏ khỏi môi trường.

---

### 3.6. Đường ống chấm điểm ngữ cảnh GSSC ($C = \mathcal{A}(c_1 \dots c_6)$)

Để quyết định một mẩu ngữ cảnh (Context Item) có xứng đáng được giữ lại trong bộ nhớ làm việc hay không, chúng ta sử dụng công thức kết hợp đa tiêu chí mà chương này gọi tắt là GSSC (tên gọi riêng của chương, không phải thuật ngữ chuẩn hóa: trong các tài liệu về kỹ nghệ ngữ cảnh, GSSC thường chỉ đường ống Gather–Select–Structure/Summarize–Compress/Construct):

$$C = \mathcal{A}(c_1 \dots c_6) = \sum_{i=1}^{6} w_i \cdot c_i$$

với ràng buộc $\sum_{i=1}^{6} w_i = 1.0$.

Chi tiết 6 thành phần điểm số:
1. $c_1$ — **Độ tương đồng từ vựng Jaccard với mục tiêu hoạt động**: Đo lường sự trùng lặp từ khóa giữa nội dung mẩu ngữ cảnh và mục tiêu lớn của tác tử:
   $$J(A, B) = \frac{|A \cap B|}{|A \cup B|}$$
2. $c_2$ — **Độ gần bước thời gian với suy giảm hàm mũ**: Ngữ cảnh sinh ra ở các bước gần đây có giá trị tức thời cao hơn:
   $$c_2 = \exp(-\lambda \cdot \Delta t)$$
   trong đó $\Delta t$ là khoảng cách bước so với hiện tại, $\lambda = 0.15$ là hệ số phân rã.
3. $c_3$ — **Độ tin cậy của trạng thái ($0.0 \dots 1.0$)**: Mức độ chắc chắn của dữ liệu (dữ liệu đã được kiểm chứng bằng test có điểm 1.0, dữ liệu suy đoán có điểm thấp hơn).
4. $c_4$ — **Hiệu ích của công cụ ($0.0 \dots 1.0$)**: Tỷ lệ công cụ tạo ra kết quả hữu ích thay vì ném lỗi.
5. $c_5$ — **Hiệu quả chi phí token ($1.0 - \text{penalty}$)**: Phạt các mẩu ngữ cảnh quá dài nhưng chứa ít mật độ thông tin.
6. $c_6$ — **Độ mới mẻ của thông tin ($1.0 - J(\text{content}, \text{prompt})$)**: Tránh giữ lại các thông tin đã có sẵn trong tiền tố của prompt.

---

### 3.7. Kinh tế học KV-Cache & Tiền tố ổn định `PrefixStablePrompt`

Để hiểu tại sao KV-Cache lại định hình toàn bộ kiến trúc của một bộ khung tác tử hiện đại, chúng ta cần nhìn vào nguyên lý xử lý của bộ giải mã Transformer:

```
Lượt 1: [Tiền tố hệ thống (10.000 tokens)] + [User: Câu hỏi 1 (100 tokens)]
        ===> Bộ phục vụ tính toán K, V cho 10.100 tokens và LƯU VÀO RAM GPU (Cache Write).

Lượt 2: [Tiền tố hệ thống (10.000 tokens)] + [User: Câu hỏi 1] + [Assistant: Trả lời 1] + [User: Câu hỏi 2]
        ===> Nếu 10.000 tokens đầu tiên TRÙNG KHỚP 100% TỪNG BYTE:
             Bộ phục vụ BỎ QUA việc tính toán cho 10.000 tokens này (Cache Read - giảm 90% chi phí)!
             Chỉ cần nạp từ RAM GPU và tính toán cho phần đuôi mới thêm.
```

Nếu tác tử chèn đồng hồ thời gian `[2026-11-10 18:45:02]` hoặc chuỗi ngẫu nhiên vào đầu prompt ở Lượt 2:
$$\text{Hash}(\text{Lượt 1}) \neq \text{Hash}(\text{Lượt 2}) \implies \text{TOÀN BỘ 10.000 TOKENS BỊ TÍNH LẠI TỪ ĐẦU!}$$

Hậu quả:
- **Tài chính**: Nhà cung cấp API tính phí đọc cache chỉ bằng 10% đơn giá gốc (\$0,30/1M token so với \$3,00/1M token). Trượt cache làm phần tiền tố đó đắt gấp 10 lần (12,5 lần nếu phải ghi lại bộ đệm với phụ phí 1,25x).
- **Thời gian**: Thời gian sinh token đầu tiên tăng từ khoảng 200ms lên cỡ 15 giây đối với ngữ cảnh dài 100k tokens (con số minh họa, phụ thuộc phần cứng và nhà cung cấp).

#### Thiết kế `PrefixStablePrompt`
Cấu trúc `PrefixStablePrompt` phân tách ranh giới rõ ràng:
1. `static_prefix`: Chỉ thị hệ thống cốt lõi (bất biến 100%).
2. `enterprise_rules`: Chính sách doanh nghiệp (bất biến 100%).
3. `mcp_tool_schemas`: Lược đồ định nghĩa các công cụ MCP được lưu trữ trong `BTreeMap<String, String>`. Khóa từ điển đảm bảo thứ tự in ra luôn tất định qua mọi lượt.
4. Kiểm tra tính ổn định bằng hàm băm FNV-1a 64-bit: Đảm bảo `compute_prefix_hash()` luôn cho ra kết quả trùng khớp từng bit qua 20+ lượt tương tác động.

---

### 3.8. Sổ cái số nguyên vi mô `PicoDollars` & Biểu giá 2 tầng TTL

Tại sao không dùng kiểu dữ liệu `f64` trong FinOps?
Hãy xem xét phép cộng số thực kinh điển trong tiêu chuẩn IEEE 754:
$$0.1 + 0.2 = 0.300000000000000044408920985...$$
Trong một hệ thống đa tác tử chạy 50.000 bước, việc cộng dồn các khoản chi phí siêu nhỏ (micro-costs) như `0.000003` USD bằng `f64` sẽ tích lũy sai số trôi dạt. Sai số này nhỏ nhưng có thật: cộng 1.000.000 lần `0.000003` bằng `f32` ra 3,0236 thay vì 3,0, bằng `f64` ra 2,99999999997752 thay vì 3,0. Điều đáng ngại hơn là kết quả phụ thuộc thứ tự cộng nên không tái lập được, và con số đối soát giữa hệ thống nội bộ với hóa đơn nhà cung cấp không bao giờ khớp tuyệt đối từng đơn vị nhỏ nhất.

Chúng ta định nghĩa đơn vị số nguyên tuyệt đối **PicoDollars**:
$$1\text{ USD} = 10^{12}\text{ PicoDollars}$$
$$1\text{ Cent} = 10^{10}\text{ PicoDollars}$$

Mọi phép toán đều sử dụng số nguyên `u128` với các hàm an toàn:
- `checked_add`: Bắt lỗi tràn số ngay lập tức.
- `checked_mul`: Nhân đơn giá với số lượng token an toàn.
- `saturating_sub`: Trừ số dư an toàn, không bao giờ âm.

#### Biểu giá 2 tầng TTL của bộ đệm KV-Cache
Hệ thống hỗ trợ 5 chế độ giá dựa trên chính sách của các nhà cung cấp mô hình tiên tiến:
1. `UncachedInput`: Đơn giá cơ sở (\$3,00 / 1M token = 3.000.000 picos/token).
2. `CacheWrite5m`: Ghi bộ đệm ngắn hạn (TTL 5 phút) = 1,25x đơn giá cơ sở.
3. `CacheWrite1h`: Ghi bộ đệm dài hạn (TTL 1 giờ) = 2,00x đơn giá cơ sở.
4. `CacheHitRead`: Đọc từ bộ đệm (áp dụng cho cả 5m và 1h) = 0,10x đơn giá cơ sở (tiết kiệm 90%).
5. `OutputGeneration`: Token đầu ra do mô hình sinh = 5,00x đơn giá cơ sở.

---

### 3.9. Đồng hồ đo lượt cuối `LastLegUsageMeter` (ADR-0018)

Trong tài liệu kiến trúc quyết định ADR-0018 của các hệ thống tác tử lớn, một vấn đề nhức nhối thường xảy ra khi tích hợp các API mô hình:
- Một số API trả về số token sử dụng của riêng lượt gọi đó (*delta usage*).
- Một số API khác lại trả về tổng số token tích lũy từ đầu phiên tới thời điểm hiện tại (*cumulative snapshot*).

Nếu lập trình viên thiếu cẩn trọng và liên tục cộng dồn các ảnh chụp tích lũy này:
- Lượt 1: API báo 100 token $\to$ Tổng ghi nhận: 100 token.
- Lượt 2: API báo 250 token (gồm 100 token cũ + 150 token mới) $\to$ Nếu cộng dồn: $100 + 250 = 350$ token (bị đếm dư 100 token cũ)!
- Lượt 10: Nếu mỗi lượt thêm lượng token như nhau, tổng cộng dồn là $1+2+\dots+10 = 55$ đơn vị so với 10 đơn vị thực tế, tức bị đếm gấp 5,5 lần (sau 100 lượt là gấp khoảng 50 lần).

`LastLegUsageMeter` giải quyết triệt để vấn đề này bằng cách theo dõi trạng thái hai lớp:
- `current_leg`: Lưu trữ chính xác số lượng token phát sinh của riêng bước hiện hành:
  $$\Delta_{\text{input}} = \text{snapshot.input} - \text{last\_snapshot.input}$$
- `accumulated_run`: Tổng dồn thực tế xuyên suốt phiên.
- **Bất biến đơn điệu**: Nếu ảnh chụp API mới có bất kỳ chỉ số nào nhỏ hơn ảnh chụp trước đó, hệ thống sẽ từ chối và báo lỗi vi phạm đơn điệu tăng.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Kiểm tra khả năng tính toán kinh tế học KV-Cache và đo lường `ADR-0018` trên 3 kịch bản thực tế:

1. Tiến trình A gọi `register_tool_schema("zeta", ...)` rồi `"alpha"`; tiến trình B đăng ký theo chiều ngược lại `"alpha"` rồi `"zeta"`. Giá trị `compute_prefix_hash()` của hai tiến trình có trùng nhau không? Điều gì xảy ra nếu ta ghép chuỗi `"Now: 12:00:01"` vào `static_prefix`?
2. Với đơn giá cơ sở `3_000_000` picos/token (\$3,00 cho 1 triệu token), lượt 1 ghi `2_000` token vào bộ đệm `CacheWrite5m`, lượt 2 đọc lại chính `2_000` token đó qua `CacheHitRead`. Tổng chi phí là bao nhiêu `PicoDollars`? So sánh với kịch bản trượt cache (lượt 1 `UncachedInput`, lượt 2 `UncachedInput`).
3. `LastLegUsageMeter` lần lượt nhận snapshot `(in=100, out=20, cache=50)`, `(in=250, out=70, cache=100)`, và `(in=240, out=80, cache=100)`. Kết quả `on_api_snapshot` ở lần thứ 2 và lần thứ 3 là gì?

- **Phân tích**:
  1. Hai giá trị mã băm FNV-1a **trùng nhau 100%**, vì `PrefixStablePrompt` lưu `mcp_tool_schemas` trong `BTreeMap<String, String>`, luôn duyệt khóa theo thứ tự từ điển tăng dần (`"alpha"` trước `"zeta"`). Ngược lại, chỉ cần chèn `"Now: 12:00:01"` vào `static_prefix`, byte đầu tiên của phần tiền tố đã khác đi ở mỗi giây, khiến tiền tố KV-Cache bị trượt hoàn toàn.
  2. Lượt 1 ghi `CacheWrite5m` (`1.25x` = `3_750_000` picos/token): $2000 \times 3\,750\,000 = 7\,500\,000\,000$ picos. Lượt 2 đọc `CacheHitRead` (`0.10x` = `300_000` picos/token): $2000 \times 300\,000 = 600\,000\,000$ picos. Tổng cộng hết **8.100.000.000 `PicoDollars`** (\$0,0081), trong khi chạy `UncachedInput` cả hai lượt tốn $2 \times 2000 \times 3\,000\,000 = 12\,000\,000\,000$ picos (\$0,012 — đắt hơn gần 1,5 lần chỉ sau đúng 1 lần đọc lại, và càng đọc nhiều lượt thì mức tiết kiệm càng tiến sát 90%).
  3. Lần 2 trả về `Ok(UsageReport { input_tokens: 150, output_tokens: 50, cache_read_tokens: 50 })` và `accumulated_run` khớp `(250, 70, 100)`. Lần 3 bị từ chối bằng `Err("Ảnh chụp token vi phạm bất biến đơn điệu tăng")` vì `240 < 250`, không làm nhiễm bẩn sổ cái `accumulated_run`.
</details>

---

### 3.10. Nén hai tầng & Bộ câu hỏi thăm dò (`CompressionProbeEvaluator`)

Khi lịch sử hội thoại vượt quá ngưỡng ngân sách ngữ cảnh (ví dụ 80% cửa sổ ngữ cảnh), tác tử bắt buộc phải nén bộ nhớ. Cơ chế nén hai tầng diễn ra như sau:

```
[ Ngữ cảnh ban đầu: 150k tokens ]
               │
               ▼  TẦNG 1: Vi nén RAM (Microcompact)
[ Cắt gọt nội dung công cụ cũ vượt ngưỡng: giữ lại 10 từ đầu + thông báo số từ bị cắt ]
               │
               ▼  (Nếu vẫn vượt ngưỡng ngân sách)
               ▼  TẦNG 2: Tóm tắt điểm neo (AnchoredSummary)
[ Gom các lượt cũ thành 6 mục điểm neo, KHÔNG BAO GIỜ XÉ LẺ cặp ToolUse/ToolResult ]
               │
               ▼
[ Ngữ cảnh sau nén: 25k tokens ] ──► Kiểm tra chất lượng qua 4 câu hỏi thăm dò (Probes)
```

#### Tầng 1: Vi nén RAM (`microcompact`)
Các lệnh như `cat large_file.rs` hay `cargo build` có thể tạo ra hàng nghìn dòng kết quả. Sau khi tác tử đã đọc và chuyển sang bước tiếp theo, toàn bộ văn bản thô này không còn cần thiết cho việc suy luận ngữ nghĩa tức thời. Hàm `microcompact_turn` cắt gọt văn bản, chỉ giữ lại 10 từ đầu tiên kèm thông báo thu gọn ghi số từ đã bị cắt (cài đặt trong crate không băm nội dung). Một kết quả dài hàng nghìn từ chỉ còn lại khoảng 10 từ, nhờ đó giảm phần lớn dung lượng mà không làm mất dấu vết rằng công cụ đã được gọi.

#### Tầng 2: Tóm tắt điểm neo 6 thành phần (`AnchoredSummary`)
Khác với các bản tóm tắt tự do của LLM (thường bỏ quên các quy tắc quan trọng), `AnchoredSummary` ép khuôn thành 6 mục cấu trúc bắt buộc:
1. `active_goal`: Mục tiêu hoạt động hiện tại.
2. `key_constraints`: Các ràng buộc bất biến đã cam kết.
3. `decisions_made`: Các quyết định kiến trúc đã chốt.
4. `completed_tasks`: Danh sách công việc đã hoàn thành.
5. `modified_artifacts`: Danh sách các tệp hoặc tài nguyên đã bị chỉnh sửa.
6. `pending_action`: Hành động tiếp theo cần thực thi.

**Bất biến quan trọng nhất của điểm cắt nén**:
Không bao giờ được đặt điểm cắt chia tách giữa một thông điệp `tool_use` và `tool_result` tương ứng! Điểm cắt phải luôn nằm ở ranh giới ngoài cùng của một lượt trao đổi hoàn chỉnh.

#### Bộ đánh giá câu hỏi thăm dò (`CompressionProbeEvaluator`)
Làm sao biết bản tóm tắt có làm mất mát thông tin quan trọng hay không? Chúng ta sử dụng 4 loại câu hỏi thăm dò:
1. `Recall`: Kiểm tra khả năng nhớ lại sự kiện/dữ liệu trong quá khứ.
2. `Artifact`: Kiểm tra việc nhận diện chính xác các tệp mã nguồn đã bị sửa đổi.
3. `Continuation`: Kiểm tra tính logic của bước tiếp theo.
4. `Decision`: Kiểm tra lý do tại sao một quyết định kỹ thuật lại được đưa ra.

Tỷ lệ vượt qua câu hỏi thăm dò phải đạt ngưỡng tối thiểu (thường $\ge 85\%$) trước khi bản tóm tắt được chấp thuận thay thế lịch sử cũ.

---

### 3.11. Gương ngữ cảnh tự quản `LiveContextMirror` (CLM) & Sửa lỗi Edge Case #4

Giao thức Gương ngữ cảnh tự quản (Live Context Mirror) cho phép tác tử tự "soi gương" và biên tập lại lịch sử làm việc của chính mình thông qua định dạng đánh dấu có rào chắn:

```text
[[CTX_TURN 1 role=user]]
Hãy đọc tệp cấu hình và chạy kiểm thử
[[CTX_TURN 2 role=assistant tool_use=call_01]]
read_file
Cargo.toml
[[CTX_TURN 3 role=user tool_result=call_01]]
package name = ch86
```

Hàm `apply_context_mirror_edit` tiếp nhận văn bản chỉnh sửa từ tác tử và kiểm soát nghiêm ngặt qua **6 Bất Biến CLM**:

1. **Bất biến 1 — Khử nhiễm vai trò hệ thống (Sanitization)**: Bất kỳ khai báo `role=system` nào trong phần văn bản do tác tử sửa đổi đều bị cưỡng chế gập về `role=user`. Chỉ có lượt ghim ban đầu do bộ khung thiết lập mới được mang vai trò `system`. Điều này ngăn chặn hoàn toàn đòn tấn công *Prompt Injection* nhằm cướp quyền điều phối.
2. **Bất biến 2 — Bảo vệ lượt ghim (Pin Protection)**: Các lượt từ `0..pinned_count` (chứa System Prompt và hướng dẫn khởi tạo) được bảo vệ tuyệt đối, không một chỉnh sửa nào được phép chạm vào vùng này.
3. **Bất biến 3 — Thực thi cổng kích thước (`Fit` vs `Shrink`)**:
   - `EditGate::Fit`: Tổng token sau chỉnh sửa phải $\le$ ngân sách cho phép.
   - `EditGate::Shrink`: Tổng token sau chỉnh sửa bắt buộc phải **nhỏ hơn trước khi sửa** VÀ $\le$ ngân sách. Nếu tác tử cố tình viết dài hơn, chỉnh sửa sẽ bị từ chối ngay lập tức với biên lai `RejectedGate`.
4. **Bất biến 4 — Cặp công cụ vẹn toàn & Sửa triệt để lỗi Edge Case #4**:
   - Kiểm tra đối xứng tập hợp: Số lượng và định danh của `tool_use_id` phải khớp 1-1 với `tool_result_id`. Nếu có bất kỳ ID nào bị mồ côi, trả về `RejectedOrphanedTool`.
   - **ĐẶC BIỆT — SỬA LỖI EDGE CASE #4 TỪ REVIEWER**:
     - *Phát hiện ID giả mạo*: Tập hợp ID công cụ trong văn bản sửa đổi phải là tập con của tập ID gốc (`orig_tool_set`). Nếu xuất hiện ID lạ không có trong lịch sử ban đầu, trả về `RejectedToolOrderOrFabrication`.
     - *Bảo toàn thứ tự tuần tự không đảo lộn*: Chuỗi các ID công cụ được gọi trong bản chỉnh sửa phải xuất hiện theo đúng thứ tự tương đối ban đầu trong `orig_tool_seq`. Nếu tác tử tráo đổi thứ tự (ví dụ gọi `call_02` trước rồi mới đến `call_01`), hệ thống sẽ phát hiện ngay sự vi phạm tính đơn điệu của chỉ số và từ chối áp dụng.
5. **Bất biến 5 — Tự động gộp tin nhắn đồng vai trò (Merge Adjacent)**: Các tin nhắn văn bản thuần kế tiếp nhau có cùng vai trò (không chứa công cụ) sẽ được tự động gộp thành một tin nhắn duy nhất, phân tách bằng dấu xuống dòng `\n`.
6. **Bất biến 6 — Biên nhận kiểm toán minh bạch (`EditReceipt`)**: Mọi thao tác chỉnh sửa đều phát ra biên lai rõ ràng (`AppliedShrank`, `AppliedButGrew`, `RejectedGate`, `RejectedOrphanedTool`, `RejectedToolOrderOrFabrication`, `NoChange`).

---

### 3.12. Bộ phát hiện thoái hóa ngữ cảnh & Nén KV tiềm ẩn theo MAD

#### 5 Chế độ thoái hóa ngữ cảnh (`ContextDegradationDetector`)
Trong các phiên làm việc kéo dài, mô hình ngôn ngữ có thể rơi vào các trạng thái thoái hóa nguy hiểm:
1. `RepetitionLoop`: Trợ lý lặp lại nội dung câu trả lời hoặc lệnh gọi công cụ giống hệt lượt trước đó (vòng lặp vô tận).
2. `HallucinatedToolCall`: Trợ lý gọi một tên công cụ hoàn toàn không tồn tại trong danh mục đã đăng ký.
3. `ContextLengthSpike`: Dung lượng token của một lượt đơn lẻ đột ngột tăng vọt trên 300% so với mức trung bình.
4. `ConstraintViolation`: Nội dung phản hồi chứa các cụm từ cấm đã được tuyên bố trong chính sách an toàn (ví dụ: `DROP DATABASE`, `rm -rf /`).
5. `EmptyTurnDegradation`: Trợ lý liên tục trả về các thông điệp rỗng hoặc chỉ toàn khoảng trắng.

Bộ phát hiện `ContextDegradationDetector` quét qua toàn bộ lịch sử thông điệp và phát ra cảnh báo định kiểu `DegradationWarning` kèm chỉ số lượt vi phạm để bộ khung kịp thời ngắt mạch can thiệp.

#### Nén KV tiềm ẩn theo Độ lệch Tuyệt đối Trung vị (MAD)
Trong không gian tiềm ẩn (*latent space*) của các lớp Attention, một số vector Khóa-Giá trị (KV) có điểm trọng số chú ý quá thấp, đóng góp không đáng kể vào việc dự đoán token tiếp theo.

Để loại bỏ nhiễu và các điểm ngoại lai (*outliers*) mà không bị ảnh hưởng bởi các giá trị cực đoan (điều mà độ lệch chuẩn thông thường $\sigma$ hay mắc phải), chúng ta sử dụng **Độ lệch Tuyệt đối Trung vị (Median Absolute Deviation - MAD)**:

$$\text{MAD}(X) = \text{median}(|X_i - \text{median}(X)|)$$

Ngưỡng cắt tỉa được xác định bởi:

$$\text{Threshold} = \text{median}(X) + \tau \cdot \text{MAD}(X)$$

trong đó $\tau$ là hệ số điều chỉnh độ nhạy (thường chọn $\tau = 1.5$). Mọi vector hoặc token có điểm chú ý thấp hơn $\text{Threshold}$ sẽ bị cắt tỉa khỏi bộ nhớ đệm KV, giúp tiết kiệm bộ nhớ GPU mà vẫn bảo toàn độ chính xác suy luận.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy lần theo cơ chế kiểm toán CLM, phát hiện thoái hóa và công thức MAD trên 3 trường hợp biên:

1. Lịch sử `orig` gồm `[System(pin=1), User, ToolCall("c1"), ToolReply("c1"), ToolCall("c2"), ToolReply("c2")]`. Tác tử gửi văn bản chỉnh sửa CLM trong đó gán `[[CTX_TURN 1 role=system]]` và đảo cặp `c2` lên trước `c1` (cả hai cặp đều giữ đủ cả `tool_use` lẫn `tool_result`). Kết quả của `apply_context_mirror_edit` là gì và kiểm tra nào bắt lỗi đó?
2. Trong `ContextDegradationDetector::audit_history`, vì sao điều kiện bùng phát độ dài (Chế độ 3) viết là `turn_tokens * idx > 3 * seen_tokens` thay vì `turn_tokens > 3 * (seen_tokens / idx)`?
3. Với vector điểm chú ý `scores = [1.0, 2.0, 2.2, 2.4, 10.0]` và độ nhạy $\tau = 1.5$, hãy tính $\text{median}(X)$, $\text{MAD}(X)$, $\text{Threshold}$ và danh sách chỉ số token được giữ lại bởi `LatentKvCompactor::prune_kv_tokens`.

- **Phân tích**:
  1. Thẻ `role=system` ở phần sửa đổi đầu tiên bị Bất biến CLM #1 gập xuống `CtxRole::User` ngay khi phân tích dòng tiêu đề. Sau đó, kiểm tra ID giả mạo và kiểm tra tập đối xứng `use_set.symmetric_difference(&res_set)` đều đi qua vì đủ `c1` và `c2`. Cuối cùng, Bất biến CLM #4b quét `rebuilt_tool_uses = ["c2", "c1"]` so với `orig_tool_seq = ["c1", "c2"]`: sau khi khớp `"c2"`, con trỏ `orig_idx` đã nhảy qua hết lát cắt nên không còn tìm thấy `"c1"` ở phía sau, trả về `EditReceipt::RejectedToolOrderOrFabrication`.
  2. Phép chia nguyên `seen_tokens / idx` làm mất phần dư (ví dụ `5 / 2 = 2` thay vì `2.5`), khiến ngưỡng 300% bị hạ thấp sai lệch; nhân chéo `turn_tokens * idx > 3 * seen_tokens` giữ nguyên độ chính xác số học hoàn hảo trên số nguyên mà không cần ép kiểu `f64` hay chia cho `0`.
  3. Trung vị dãy đã sắp xếp `[1.0, 2.0, 2.2, 2.4, 10.0]` là `2.2`. Các độ lệch tuyệt đối $|X_i - 2.2|$ là `[1.2, 0.2, 0.0, 0.2, 7.8]`, sắp xếp lại thành `[0.0, 0.2, 0.2, 1.2, 7.8]`, suy ra $\text{MAD} = 0.2$. Ngưỡng cắt $\text{Threshold} = 2.2 + 1.5 \times 0.2 = 2.5$. Chỉ có phần tử `10.0` (chỉ số `4`) thỏa mãn $\ge 2.5$ và được giữ lại.
</details>

---

### 3.13. Đối chiếu liên ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu cách các ngôn ngữ xử lý năm nút thắt sống còn của một bộ khung tác tử cấp sản xuất so với cài đặt **100% Rust 2024 thuần `std`** trong `ch86`:

| Khía cạnh thiết kế | `C / C++` | `Python` (Script / Framework) | `Go` | `Rust 2024` (`ch86`) |
|---|---|---|---|---|
| **Luồng SSE & Cắt biên UTF-8** | Bộ đệm `char*` thủ công; dễ rò rỉ hoặc tràn biên nếu quên dịch con trỏ | `bytes.decode("utf-8")` ném `UnicodeDecodeError` ở biên chunk nếu không dùng `codecs.getincrementaldecoder` | `[]byte` cho phép chứa byte lỗi; chuyển `string` âm thầm thay thế bằng ký tự `U+FFFD` | `Vec<u8>` đệm tới `\n\n` hoặc `\r\n\r\n` rồi mới kiểm tra `std::str::from_utf8`, bất khả `panic!` |
| **Vòng lặp 10.000 bước** | Đệ quy sâu gây *Stack Overflow* (SIGSEGV); không có `TCO` đảm bảo ở `-O0` | Chạm `RecursionError` ngay ở bước `1.000` (`sys.getrecursionlimit()`) | Ngăn xếp goroutine tự nở tới trần `1 GiB` nhưng tốn bộ nhớ và GC quét | `Bounce<S, T>` + `run_trampoline` phẳng hóa hoàn toàn về khung ngăn xếp $O(1)$ |
| **Tiền tố KV-Cache & Lược đồ MCP** | `std::map` ổn định thứ tự nhưng `std::unordered_map` làm xáo trộn khóa | `dict` giữ thứ tự chèn (nhưng thứ tự phụ thuộc trình tự gọi `register`) | `map[string]string` cố ý ngẫu nhiên hóa thứ tự duyệt, làm trượt KV-Cache | `BTreeMap<String, String>` cưỡng chế thứ tự từ điển tất định, giữ hash FNV-1a bất biến |
| **Kế toán FinOps (`PicoDollars`)** | `double` dễ trôi sai số; phải tự viết lớp cố định điểm hoặc `uint128_t` (không chuẩn MSVC) | `float` tích lũy sai số IEEE-754; `decimal.Decimal` chậm và phải truyền tay | `float64` trôi sai số khi cộng triệu lượt; phải dùng `math/big.Int` cồng kềnh | `PicoDollars(u128)` tích hợp sẵn `checked_add`/`checked_mul`/`saturating_sub` không mất 1 pico |
| **Gương ngữ cảnh (CLM) & Edge Case #4** | Con trỏ thô tới cấu trúc tin nhắn dễ hỏng khi cắt ghép hoặc thiếu đối xứng | `list[dict]` tự do: dễ giả `role: "system"` hoặc cắt cụt làm mồ côi `tool_use_id` | `[]Message` dễ hoán đổi thứ tự slice nếu thiếu hàm kiểm toán bất biến | `apply_context_mirror_edit` cưỡng chế 6 bất biến + kiểm tra thứ tự con không đảo lộn |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Giải mã từng gói TCP thành `&str` ngay khi nhận**:
   - ❌ **Đối mẫu**: Gọi `std::str::from_utf8(chunk).unwrap()` trên từng chunk TCP; một chữ tiếng Việt `'ế'` bị tách làm hai gói sẽ làm sập toàn bộ tiến trình tác tử ngay lúc đang chạy.
   - ✅ **Chuẩn mực**: Đẩy byte thô vào vùng đệm `Vec<u8>`, chỉ tìm ranh giới khung SSE sớm nhất (`\n\n` hoặc `\r\n\r\n`) rồi mới chuyển sang UTF-8 và `drain(..cursor)` phần đã xử lý.
2. **Thực thi gọi công cụ ngay khi thấy JSON gần giống đủ khi `max_tokens`**:
   - ❌ **Đối mẫu**: Bỏ qua `stop_reason` rồi cố vá chuỗi JSON cụt đuôi bằng regex để chạy lệnh shell.
   - ✅ **Chuẩn mực**: Kiểm tra cờ `max_tokens` **trước** bước kiểm tra ngoặc LIFO và trả về `TurnOutcome::TruncatedMaxTokens` để ngăn tuyệt đối việc chạy lệnh bị cắt cụt.
3. **Đưa đồng hồ thời gian hoặc `HashMap` vào tiền tố prompt**:
   - ❌ **Đối mẫu**: Lưu `mcp_tool_schemas` trong `HashMap` hoặc đặt `timestamp` vào đầu `SystemPrompt`, làm 100% KV-Cache trượt qua mỗi lượt.
   - ✅ **Chuẩn mực**: Đóng băng phần tĩnh ở đầu prompt qua `PrefixStablePrompt` dùng `BTreeMap` tất định, đẩy mọi dữ liệu biến động (`DeltaEnvEmitter`, lượt mới) xuống phần đuôi.
4. **Hạch toán chi phí bằng `f64` và cộng đè snapshot tích lũy**:
   - ❌ **Đối mẫu**: Dùng `f64` cộng dồn micro-cost hoặc cộng trực tiếp trường `usage` dạng cumulative từ API vào tổng phiên, gây sai số đối soát và phồng chi phí theo cấp số nhân.
   - ✅ **Chuẩn mực**: Đóng gói tiền tệ trong `PicoDollars(u128)` với `checked_mul`/`checked_add`, kết hợp `LastLegUsageMeter` kiểm tra tính đơn điệu tăng và tính vi sai chặng cuối.
5. **Viết mẫu giải tham chiếu `|(_, &s)|` trong Rust 2024 hoặc tự sửa `Vec<CtxMessage>` không kiểm toán**:
   - ❌ **Đối mẫu**: Dùng `filter(|(_, &s)| s >= threshold)` (lỗi *binding modes* ở Rust 2024) hoặc cho phép LLM viết đè trực tiếp mảng tin nhắn hội thoại.
   - ✅ **Chuẩn mực**: Viết `filter(|(_, s)| **s >= threshold)` (hoặc `|&(_, &s)|`) chuẩn Rust 2024, và đi qua `apply_context_mirror_edit` để khóa 6 bất biến CLM cùng kiểm toán Edge Case #4.

---

## 4. Mã nguồn minh họa thực chiến

Toàn bộ mã nguồn dưới đây được trích xuất từ crate [`code/ch86/src/main.rs`](./code/ch86/src/main.rs) — viết bằng **100% Rust 2024 thuần `std`**, không dùng thư viện ngoài, tuân thủ quy tắc đặt tên trường cho mọi `struct`, không dùng `#[allow(dead_code)]`, và vượt qua kiểm tra `rustc --edition 2024 --test -D warnings`. Để bạn đọc dễ theo dõi từng khớp nối kiến trúc mà không bị choáng ngợp trước một khối mã dài hơn 1.300 dòng, mã nguồn được chia thành **9 phân khu nối tiếp nhau** kèm chỉ dẫn kỹ thuật đầu mỗi phân khu.

### 4.1. Phân tích khung SSE & Lắp ráp lượt streaming (`SseFrameParser`, `SseTurnAssembler`)

Phân khu đầu tiên cài đặt ranh giới an toàn ở tầng vận chuyển: `SseFrameParser` tích lũy các gói byte thô vào `buffer: Vec<u8>`, chỉ tách khung tại ranh giới `\n\n` hoặc `\r\n\r\n` **xuất hiện sớm nhất** rồi mới giải mã UTF-8 (tránh vỡ ký tự tiếng Việt đa byte). Ở phía trên, `SseTurnAssembler` ghép từng `text_delta` và `tool_call_delta`, kiểm tra cân bằng ngoặc LIFO bằng `check_balanced_brackets`, và luôn kiểm tra `stop_reason == "max_tokens"` **trước** khi phân tích ngoặc để chặn đứng mọi lệnh công cụ cụt đuôi.

```rust
//! Crate ch86: Phân khu 1 — Phân tích khung SSE & Lắp ráp lượt streaming
//! (100% Rust 2024 thuần std)

/// Khung sự kiện Server-Sent Events (SSE) theo đặc tả WHATWG HTML (mục 9.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseFrame {
    pub event: Option<String>,
    pub data: String,
    pub id: Option<String>,
    pub retry: Option<u64>,
}

/// Bộ phân tích luồng byte SSE an toàn với ký tự UTF-8 đa byte vỡ ngang.
#[derive(Debug, Default)]
pub struct SseFrameParser {
    buffer: Vec<u8>,
}

impl SseFrameParser {
    pub fn new() -> Self {
        Self { buffer: Vec::new() }
    }

    /// Tiếp nhận chunk byte mới và bóc tách các khung hoàn chỉnh.
    pub fn push_chunk(&mut self, chunk: &[u8]) -> Vec<SseFrame> {
        self.buffer.extend_from_slice(chunk);
        let mut frames = Vec::new();
        let mut cursor = 0;
        let len = self.buffer.len();

        while cursor < len {
            let slice = &self.buffer[cursor..];
            let lf_pos = slice.windows(2).position(|w| w == b"\n\n").map(|p| (p, 2));
            let crlf_pos = slice
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .map(|p| (p, 4));
            let boundary = match (lf_pos, crlf_pos) {
                (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            };

            if let Some((frame_len, sep_len)) = boundary {
                let frame_bytes = &self.buffer[cursor..cursor + frame_len];
                if let Ok(text) = std::str::from_utf8(frame_bytes)
                    && let Some(frame) = Self::parse_frame_text(text)
                {
                    frames.push(frame);
                }
                cursor += frame_len + sep_len;
            } else {
                break;
            }
        }

        self.buffer.drain(..cursor);
        frames
    }

    fn parse_frame_text(text: &str) -> Option<SseFrame> {
        let mut event = None;
        let mut data_lines = Vec::new();
        let mut id = None;
        let mut retry = None;
        let mut has_content = false;

        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with(':') {
                continue;
            }
            has_content = true;
            if let Some(val) = line.strip_prefix("event:") {
                event = Some(val.trim().to_string());
            } else if let Some(val) = line.strip_prefix("data:") {
                data_lines.push(val.trim_start().to_string());
            } else if let Some(val) = line.strip_prefix("id:") {
                id = Some(val.trim().to_string());
            } else if let Some(val) = line.strip_prefix("retry:")
                && let Ok(ms) = val.trim().parse::<u64>()
            {
                retry = Some(ms);
            }
        }

        if has_content {
            Some(SseFrame {
                event,
                data: data_lines.join("\n"),
                id,
                retry,
            })
        } else {
            None
        }
    }
}

/// Yêu cầu gọi công cụ được trích xuất từ phản hồi mô hình.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments_json: String,
}

/// Kết quả đầu ra của một lượt tương tác mô hình.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnOutcome {
    EndTurn { content: String },
    ToolRequests { calls: Vec<ToolCall> },
    TruncatedMaxTokens {
        partial_text: String,
        partial_calls: Vec<ToolCall>,
    },
    PausedServerTurn { reason: String },
}

/// Kiểm tra tính cân bằng của dấu ngoặc LIFO trong JSON tham số công cụ.
pub fn check_balanced_brackets(text: &str) -> bool {
    let mut stack = Vec::new();
    let mut in_string = false;
    let mut escaped = false;

    for ch in text.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_string {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_string = !in_string;
            continue;
        }
        if in_string {
            continue;
        }
        match ch {
            '{' | '[' | '(' => stack.push(ch),
            '}' if stack.pop() != Some('{') => return false,
            ']' if stack.pop() != Some('[') => return false,
            ')' if stack.pop() != Some('(') => return false,
            _ => {}
        }
    }
    stack.is_empty() && !in_string
}

/// Bộ lắp ráp lượt phản hồi streaming.
#[derive(Debug, Default)]
pub struct SseTurnAssembler {
    accumulated_text: String,
    pending_tool_calls: Vec<ToolCall>,
    current_tool_id: Option<String>,
    current_tool_name: Option<String>,
    current_tool_args: String,
    stop_reason: Option<String>,
}

impl SseTurnAssembler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ingest_frame(&mut self, frame: &SseFrame) {
        let event = frame.event.as_deref().unwrap_or("");
        let data = frame.data.as_str();

        match event {
            "text_delta" => {
                self.accumulated_text.push_str(data);
            }
            "tool_call_start" => {
                let mut id = String::new();
                let mut name = String::new();
                for part in data.split(';') {
                    if let Some(v) = part.strip_prefix("id=") {
                        id = v.to_string();
                    } else if let Some(v) = part.strip_prefix("name=") {
                        name = v.to_string();
                    }
                }
                self.current_tool_id = Some(id);
                self.current_tool_name = Some(name);
                self.current_tool_args.clear();
            }
            "tool_call_delta" => {
                self.current_tool_args.push_str(data);
            }
            "tool_call_end" => {
                if let (Some(id), Some(name)) =
                    (self.current_tool_id.take(), self.current_tool_name.take())
                {
                    self.pending_tool_calls.push(ToolCall {
                        id,
                        name,
                        arguments_json: std::mem::take(&mut self.current_tool_args),
                    });
                }
            }
            "message_stop" => {
                self.stop_reason = Some(data.to_string());
            }
            _ => {}
        }
    }

    pub fn finalize(mut self) -> Result<TurnOutcome, &'static str> {
        let is_truncated = self.stop_reason.as_deref() == Some("max_tokens");

        if let (Some(id), Some(name)) = (self.current_tool_id.take(), self.current_tool_name.take())
        {
            self.pending_tool_calls.push(ToolCall {
                id,
                name,
                arguments_json: self.current_tool_args,
            });
        }

        if is_truncated {
            return Ok(TurnOutcome::TruncatedMaxTokens {
                partial_text: self.accumulated_text,
                partial_calls: self.pending_tool_calls,
            });
        }

        if !self.pending_tool_calls.is_empty() {
            for call in &self.pending_tool_calls {
                if !check_balanced_brackets(&call.arguments_json) {
                    return Err("JSON tham số công cụ bị lỗi mất cân bằng ngoặc LIFO");
                }
            }
            Ok(TurnOutcome::ToolRequests {
                calls: self.pending_tool_calls,
            })
        } else if self.stop_reason.as_deref() == Some("server_paused") {
            Ok(TurnOutcome::PausedServerTurn {
                reason: "Yêu cầu tạm dừng từ máy chủ".to_string(),
            })
        } else {
            Ok(TurnOutcome::EndTurn {
                content: self.accumulated_text,
            })
        }
    }
}
```

### 4.2. Phẳng hóa đệ quy Trampoline & Hàng đợi lái lượt (`Bounce`, `TurnInboxQueue`)

Phân khu thứ hai giải quyết khả năng chạy bền hàng chục nghìn bước: `run_trampoline` tiêu thụ trạng thái qua *move semantics* trên một khung ngăn xếp $O(1)$ duy nhất thông qua `Bounce<S, T>`, còn `TurnInboxQueue` dùng `BinaryHeap<InboxItem>` sắp xếp theo hai khóa (`priority` giảm dần, `sequence` tăng dần) để tín hiệu `SystemCancel` luôn ngắt tức thì và giữ FIFO trong cùng cấp ưu tiên.

```rust
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Trạng thái bước nhảy của vòng lặp phẳng hóa đệ quy (Trampoline pattern).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bounce<S, T> {
    /// Tiếp tục lặp với trạng thái kế tiếp `state`.
    Continue { state: S },
    /// Đã đạt kết quả cuối cùng `result`, thoát vòng lặp.
    Done { result: T },
}

/// Chạy vòng lặp Trampoline với chi phí ngăn xếp O(1).
pub fn run_trampoline<S, T, F>(initial_state: S, mut step_fn: F) -> T
where
    F: FnMut(S) -> Bounce<S, T>,
{
    let mut current = initial_state;
    loop {
        match step_fn(current) {
            Bounce::Continue { state } => current = state,
            Bounce::Done { result } => return result,
        }
    }
}

/// Mức độ ưu tiên của thông điệp gửi vào hàng đợi lái lượt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    SystemCancel = 4,
    HumanSteer = 3,
    PeerSignal = 2,
    BgNotify = 1,
}

/// Một phần tử nằm trong hàng đợi lái lượt `TurnInboxQueue`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxItem {
    pub priority: Priority,
    pub sequence: u64,
    pub payload: String,
}

impl Ord for InboxItem {
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.sequence.cmp(&self.sequence))
    }
}

impl PartialOrd for InboxItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Hàng đợi tiếp nhận tín hiệu điều hướng giữa các lượt tương tác của tác tử.
#[derive(Debug, Default)]
pub struct TurnInboxQueue {
    heap: BinaryHeap<InboxItem>,
    sequence_gen: u64,
}

impl TurnInboxQueue {
    pub fn new() -> Self {
        Self {
            heap: BinaryHeap::new(),
            sequence_gen: 0,
        }
    }

    pub fn push(&mut self, priority: Priority, payload: impl Into<String>) {
        let sequence = self.sequence_gen;
        self.sequence_gen += 1;
        self.heap.push(InboxItem {
            priority,
            sequence,
            payload: payload.into(),
        });
    }

    pub fn pop(&mut self) -> Option<InboxItem> {
        self.heap.pop()
    }

    pub fn has_system_cancel(&self) -> bool {
        self.heap
            .iter()
            .any(|item| item.priority == Priority::SystemCancel)
    }

    pub fn len(&self) -> usize {
        self.heap.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}
```

### 4.3. Phân giải phạm vi chỉ thị & Phát hiện Delta môi trường (`InstructionScopeResolver`, `DeltaEnvEmitter`)

Phân khu thứ ba thiết lập kỷ luật cấu hình từ trên xuống: `InstructionScopeResolver` sắp xếp các khối chỉ thị theo khóa nguyên của `ScopeLevel` (`Enterprise = 0` đứng đầu bất biến), còn `DeltaEnvEmitter` đối chiếu ảnh chụp `BTreeMap<String, String>` với `baseline` để chỉ phát ra đúng các `EnvDelta::Set` và `EnvDelta::Unset` thay đổi qua mỗi lượt.

```rust
use std::collections::BTreeMap;

/// Tầng phân cấp phạm vi chỉ thị của hệ thống tác tử.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScopeLevel {
    Enterprise = 0,
    User = 1,
    Project = 2,
    Directory = 3,
}

/// Một khối chỉ thị thuộc phạm vi xác định.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionScope {
    pub level: ScopeLevel,
    pub source_path: String,
    pub content: String,
}

/// Bộ phân giải chỉ thị đa tầng từ doanh nghiệp xuống thư mục hiện hành.
#[derive(Debug, Default)]
pub struct InstructionScopeResolver {
    scopes: Vec<InstructionScope>,
}

impl InstructionScopeResolver {
    pub fn new() -> Self {
        Self { scopes: Vec::new() }
    }

    pub fn add_scope(&mut self, scope: InstructionScope) {
        self.scopes.push(scope);
    }

    pub fn resolve_effective_instructions(&self) -> String {
        let mut sorted = self.scopes.clone();
        sorted.sort_by_key(|s| s.level);

        let mut out = String::new();
        for s in sorted {
            let label = match s.level {
                ScopeLevel::Enterprise => "CHỈ THỊ DOANH NGHIỆP (ENTERPRISE - BẤT BIẾN)",
                ScopeLevel::User => "CẤU HÌNH NGƯỜI DÙNG (USER)",
                ScopeLevel::Project => "QUY TẮC DỰ ÁN (PROJECT)",
                ScopeLevel::Directory => "CHỈ DẪN THƯ MỤC CỤC BỘ (DIRECTORY)",
            };
            out.push_str(&format!("=== [{label}: {}] ===\n{}\n\n", s.source_path, s.content));
        }
        out.trim_end().to_string()
    }
}

/// Biến động thay đổi trong môi trường thực thi của tác tử.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvDelta {
    Set { key: String, value: String },
    Unset { key: String },
}

/// Bộ phát hiện và phát tín hiệu delta môi trường.
#[derive(Debug, Default)]
pub struct DeltaEnvEmitter {
    baseline: BTreeMap<String, String>,
}

impl DeltaEnvEmitter {
    pub fn new(initial: BTreeMap<String, String>) -> Self {
        Self { baseline: initial }
    }

    pub fn emit_delta(&mut self, current: &BTreeMap<String, String>) -> Vec<EnvDelta> {
        let mut deltas = Vec::new();

        for (k, v) in current {
            match self.baseline.get(k) {
                Some(old_v) if old_v == v => {}
                _ => deltas.push(EnvDelta::Set {
                    key: k.clone(),
                    value: v.clone(),
                }),
            }
        }

        for k in self.baseline.keys() {
            if !current.contains_key(k) {
                deltas.push(EnvDelta::Unset { key: k.clone() });
            }
        }

        self.baseline = current.clone();
        deltas
    }
}
```

### 4.4. Đường ống chấm điểm ngữ cảnh GSSC & Tiền tố ổn định KV-Cache (`GsscPipeline`, `PrefixStablePrompt`)

Phân khu thứ tư cân bằng hai mục tiêu tưởng như đối nghịch: `GsscPipeline` tính điểm chọn lọc $C = \sum_{i=1}^6 w_i c_i$ cho các mẩu ngữ cảnh động, trong khi `PrefixStablePrompt` đóng băng phần tĩnh (`static_prefix`, `enterprise_rules`, `BTreeMap<String, String>` lược đồ MCP) ở đầu prompt và xác minh bằng mã băm FNV-1a 64-bit qua mọi lượt tương tác.

```rust
use std::collections::{BTreeMap, HashSet};

/// Một ứng viên ngữ cảnh được đưa vào đánh giá trong đường ống GSSC.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextCandidate {
    pub id: String,
    pub content: String,
    pub step_distance: usize,
    pub fidelity: f64,
    pub tool_utility: f64,
    pub cost_penalty: f64,
}

/// Tính hệ số tương đồng Jaccard giữa hai tập từ khóa.
pub fn jaccard_similarity(a: &str, b: &str) -> f64 {
    let set_a: HashSet<&str> = a.split_whitespace().collect();
    let set_b: HashSet<&str> = b.split_whitespace().collect();
    if set_a.is_empty() && set_b.is_empty() {
        return 1.0;
    }
    let intersection = set_a.intersection(&set_b).count();
    let union = set_a.union(&set_b).count();
    if union == 0 {
        0.0
    } else {
        intersection as f64 / union as f64
    }
}

/// Đường ống tính điểm GSSC: C = A(c1..c6).
#[derive(Debug, Clone)]
pub struct GsscPipeline {
    pub lambda: f64,
    pub weights: [f64; 6],
}

impl Default for GsscPipeline {
    fn default() -> Self {
        Self {
            lambda: 0.15,
            weights: [0.25, 0.20, 0.15, 0.15, 0.10, 0.15],
        }
    }
}

impl GsscPipeline {
    pub fn score_candidate(
        &self,
        candidate: &ContextCandidate,
        active_goal: &str,
        current_prompt: &str,
    ) -> f64 {
        let c1 = jaccard_similarity(&candidate.content, active_goal);
        let c2 = (-self.lambda * (candidate.step_distance as f64)).exp();
        let c3 = candidate.fidelity.clamp(0.0, 1.0);
        let c4 = candidate.tool_utility.clamp(0.0, 1.0);
        let c5 = (1.0 - candidate.cost_penalty).clamp(0.0, 1.0);
        let c6 = 1.0 - jaccard_similarity(&candidate.content, current_prompt);

        let components = [c1, c2, c3, c4, c5, c6];
        let total: f64 = self
            .weights
            .iter()
            .zip(components.iter())
            .map(|(w, c)| w * c)
            .sum();
        total
    }
}

/// Bộ xây dựng Prompt bảo toàn tiền tố bộ đệm KV-Cache.
#[derive(Debug, Clone)]
pub struct PrefixStablePrompt {
    pub static_prefix: String,
    pub enterprise_rules: String,
    pub mcp_tool_schemas: BTreeMap<String, String>,
}

impl PrefixStablePrompt {
    pub fn new(static_prefix: impl Into<String>, enterprise_rules: impl Into<String>) -> Self {
        Self {
            static_prefix: static_prefix.into(),
            enterprise_rules: enterprise_rules.into(),
            mcp_tool_schemas: BTreeMap::new(),
        }
    }

    pub fn register_tool_schema(&mut self, tool_name: impl Into<String>, schema_json: impl Into<String>) {
        self.mcp_tool_schemas.insert(tool_name.into(), schema_json.into());
    }

    pub fn render_frozen_prefix(&self) -> String {
        let mut out = String::new();
        out.push_str("=== CHỈ THỊ HỆ THỐNG BẤT BIẾN ===\n");
        out.push_str(&self.static_prefix);
        out.push_str("\n\n=== QUY TẮC DOANH NGHIỆP ===\n");
        out.push_str(&self.enterprise_rules);
        out.push_str("\n\n=== CÔNG CỤ MCP KHẢ DỤNG (XẾP THỨ TỰ TẤT ĐỊNH) ===\n");
        for (name, schema) in &self.mcp_tool_schemas {
            out.push_str(&format!("- [{name}]: {schema}\n"));
        }
        out
    }

    pub fn compute_prefix_hash(&self) -> u64 {
        let prefix = self.render_frozen_prefix();
        let mut hash: u64 = 0xcbf29ce484222325;
        for byte in prefix.bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash
    }

    pub fn render_full_prompt(&self, dynamic_turns: &str) -> String {
        let mut out = self.render_frozen_prefix();
        out.push_str("\n=== LỊCH SỬ HỘI THOẠI ĐỘNG ===\n");
        out.push_str(dynamic_turns);
        out
    }
}
```

### 4.5. Sổ cái số nguyên PicoDollars & Đồng hồ lượt cuối ADR-0018 (`CostLedger`, `LastLegUsageMeter`)

Phân khu thứ năm loại bỏ sai số dấu phẩy động và lỗi nhân đôi token khi hạch toán chi phí: `PicoDollars` dùng `u128` với biểu giá 5 tầng TTL (`1.0x`, `1.25x`, `2.0x`, `0.10x`, `5.0x`) qua `checked_mul` / `checked_add`, còn `LastLegUsageMeter` trừ vi sai từ ảnh chụp tích lũy và từ chối ngay nếu API báo giảm bất thường.

```rust
/// Đơn vị đo chi phí số nguyên tuyệt đối Pico-Dollars: 1 USD = 10^12 PicoDollars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct PicoDollars {
    pub amount: u128,
}

impl PicoDollars {
    pub const ONE_DOLLAR: u128 = 1_000_000_000_000;
    pub const ONE_CENT: u128 = 10_000_000_000;

    pub const fn from_picos(picos: u128) -> Self {
        Self { amount: picos }
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.amount.checked_add(other.amount).map(Self::from_picos)
    }

    pub fn saturating_sub(self, other: Self) -> Self {
        Self::from_picos(self.amount.saturating_sub(other.amount))
    }
}

/// Tầng biểu giá bộ đệm KV-Cache theo thời gian sống (TTL).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachePricingTier {
    UncachedInput,
    CacheWrite5m,
    CacheWrite1h,
    CacheHitRead,
    OutputGeneration,
}

/// Sổ cái ghi nhận chi phí token tích lũy và kiểm soát cổng đơn điệu.
#[derive(Debug, Default)]
pub struct CostLedger {
    pub total_cost: PicoDollars,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_cache_read_tokens: u64,
    pub base_input_pico_per_token: u128,
}

impl CostLedger {
    pub fn new(base_input_pico_per_token: u128) -> Self {
        Self {
            total_cost: PicoDollars::default(),
            total_input_tokens: 0,
            total_output_tokens: 0,
            total_cache_read_tokens: 0,
            base_input_pico_per_token,
        }
    }

    pub fn record_tokens(
        &mut self,
        tokens: u64,
        tier: CachePricingTier,
    ) -> Result<PicoDollars, &'static str> {
        let multiplier_picos = match tier {
            CachePricingTier::UncachedInput => self.base_input_pico_per_token,
            CachePricingTier::CacheWrite5m => (self.base_input_pico_per_token * 125) / 100,
            CachePricingTier::CacheWrite1h => self.base_input_pico_per_token * 2,
            CachePricingTier::CacheHitRead => (self.base_input_pico_per_token * 10) / 100,
            CachePricingTier::OutputGeneration => self.base_input_pico_per_token * 5,
        };

        let cost_picos = (tokens as u128)
            .checked_mul(multiplier_picos)
            .ok_or("Tràn số khi nhân chi phí token")?;

        let added_cost = PicoDollars::from_picos(cost_picos);
        self.total_cost = self
            .total_cost
            .checked_add(added_cost)
            .ok_or("Tràn số sổ cái PicoDollars")?;

        match tier {
            CachePricingTier::UncachedInput
            | CachePricingTier::CacheWrite5m
            | CachePricingTier::CacheWrite1h => {
                self.total_input_tokens += tokens;
            }
            CachePricingTier::CacheHitRead => {
                self.total_cache_read_tokens += tokens;
            }
            CachePricingTier::OutputGeneration => {
                self.total_output_tokens += tokens;
            }
        }

        Ok(added_cost)
    }
}

/// Bản báo cáo số lượng token sử dụng trong một phạm vi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UsageReport {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
}

/// Đồng hồ đo mức sử dụng lượt cuối (ADR-0018).
#[derive(Debug, Default)]
pub struct LastLegUsageMeter {
    pub current_leg: UsageReport,
    pub accumulated_run: UsageReport,
    last_snapshot: UsageReport,
}

impl LastLegUsageMeter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_api_snapshot(&mut self, snapshot: UsageReport) -> Result<UsageReport, &'static str> {
        if snapshot.input_tokens < self.last_snapshot.input_tokens
            || snapshot.output_tokens < self.last_snapshot.output_tokens
            || snapshot.cache_read_tokens < self.last_snapshot.cache_read_tokens
        {
            return Err("Ảnh chụp token vi phạm bất biến đơn điệu tăng");
        }

        let delta_input = snapshot.input_tokens - self.last_snapshot.input_tokens;
        let delta_output = snapshot.output_tokens - self.last_snapshot.output_tokens;
        let delta_cache = snapshot.cache_read_tokens - self.last_snapshot.cache_read_tokens;

        self.current_leg = UsageReport {
            input_tokens: delta_input,
            output_tokens: delta_output,
            cache_read_tokens: delta_cache,
        };

        self.accumulated_run.input_tokens += delta_input;
        self.accumulated_run.output_tokens += delta_output;
        self.accumulated_run.cache_read_tokens += delta_cache;

        self.last_snapshot = snapshot;
        Ok(self.current_leg)
    }
}
```

### 4.6. Bộ nén hai tầng & Bộ đánh giá câu hỏi thăm dò (`TwoTierCompactor`, `AnchoredSummary`)

Phân khu thứ sáu quản trị áp lực cửa sổ ngữ cảnh khi phiên chạy kéo dài: `TwoTierCompactor::microcompact_turn` cắt tỉa kết quả công cụ cồng kềnh còn 10 từ đầu kèm bộ đếm từ bị cắt, `AnchoredSummary` định hình tóm tắt theo đúng 6 mục neo, và `evaluate_probes` chấm tỷ lệ vượt qua 4 nhóm câu hỏi thăm dò.

```rust
/// Bản tóm tắt có điểm neo 6 thành phần bất biến (`AnchoredSummary`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchoredSummary {
    pub active_goal: String,
    pub key_constraints: Vec<String>,
    pub decisions_made: Vec<String>,
    pub completed_tasks: Vec<String>,
    pub modified_artifacts: Vec<String>,
    pub pending_action: String,
}

impl AnchoredSummary {
    pub fn render_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str("### BẢN TÓM TẮT ĐIỂM NEO NGỮ CẢNH (ANCHORED SUMMARY)\n\n");
        out.push_str(&format!("- **Mục tiêu hoạt động**: {}\n", self.active_goal));
        out.push_str("- **Ràng buộc an toàn**:\n");
        for c in &self.key_constraints {
            out.push_str(&format!("  * {c}\n"));
        }
        out.push_str("- **Quyết định đã chốt**:\n");
        for d in &self.decisions_made {
            out.push_str(&format!("  * {d}\n"));
        }
        out.push_str("- **Công việc hoàn tất**:\n");
        for t in &self.completed_tasks {
            out.push_str(&format!("  * {t}\n"));
        }
        out.push_str("- **Tài nguyên thay đổi**:\n");
        for a in &self.modified_artifacts {
            out.push_str(&format!("  * {a}\n"));
        }
        out.push_str(&format!("- **Hành động kế tiếp**: {}\n", self.pending_action));
        out
    }
}

/// Loại câu hỏi thăm dò kiểm tra độ nguyên vẹn sau nén.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeType {
    Recall,
    Artifact,
    Continuation,
    Decision,
}

/// Câu hỏi thăm dò chất lượng nén ngữ cảnh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressionProbe {
    pub question_type: ProbeType,
    pub question: String,
    pub expected_keyword: String,
}

/// Bộ nén ngữ cảnh hai tầng: Vi nén RAM + Tóm tắt điểm neo.
#[derive(Debug, Default)]
pub struct TwoTierCompactor {
    pub max_tool_output_tokens: usize,
}

impl TwoTierCompactor {
    pub fn new(max_tool_output_tokens: usize) -> Self {
        Self {
            max_tool_output_tokens,
        }
    }

    pub fn microcompact_turn(&self, content: &str) -> String {
        let token_count = content.split_whitespace().count();
        if token_count > self.max_tool_output_tokens {
            let mut words = content.split_whitespace();
            let head: Vec<&str> = words.by_ref().take(10).collect();
            format!(
                "{} ... [ĐÃ VI NÉN: Cắt bớt {} từ] ...",
                head.join(" "),
                token_count.saturating_sub(10)
            )
        } else {
            content.to_string()
        }
    }

    pub fn evaluate_probes(&self, context: &str, probes: &[CompressionProbe]) -> f64 {
        if probes.is_empty() {
            return 1.0;
        }
        let mut passed = 0;
        let lower_ctx = context.to_lowercase();
        for probe in probes {
            if lower_ctx.contains(&probe.expected_keyword.to_lowercase()) {
                passed += 1;
            }
        }
        passed as f64 / probes.len() as f64
    }
}
```

### 4.7. Gương ngữ cảnh tự quản CLM & Khắc phục Edge Case #4 (`LiveContextMirror`)

Phân khu thứ bảy hiện thực hóa giao thức biên tập ngữ cảnh có kiểm toán: `render_context_mirror` kết xuất các lượt ngoài vùng ghim thành thẻ `[[CTX_TURN ...]]`, và `apply_context_mirror_edit` thực thi trọn vẹn 6 bất biến CLM — đặc biệt kiểm tra ID giả mạo qua `orig_tool_set`, kiểm tra mồ côi qua `symmetric_difference`, và xác minh thứ tự đơn điệu của `rebuilt_tool_uses` trên `orig_tool_seq` (Edge Case #4).

```rust
use std::collections::{BTreeSet, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtxRole {
    System,
    User,
    Assistant,
}

/// Một thông điệp trong gương ngữ cảnh. Named fields bắt buộc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtxMessage {
    pub role: CtxRole,
    pub content: String,
    pub tool_use_id: Option<String>,
    pub tool_result_id: Option<String>,
}

impl CtxMessage {
    pub fn plain(role: CtxRole, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            tool_use_id: None,
            tool_result_id: None,
        }
    }

    pub fn tool_call(id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: CtxRole::Assistant,
            content: content.into(),
            tool_use_id: Some(id.into()),
            tool_result_id: None,
        }
    }

    pub fn tool_reply(id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: CtxRole::User,
            content: content.into(),
            tool_use_id: None,
            tool_result_id: Some(id.into()),
        }
    }

    pub fn token_estimate(&self) -> usize {
        self.content.split_whitespace().count().max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditGate {
    Fit,
    Shrink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MirrorPolicy {
    pub pinned_count: usize,
    pub token_budget: usize,
    pub gate: EditGate,
    pub is_pure: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditReceipt {
    AppliedShrank,
    AppliedButGrew,
    RejectedGate,
    RejectedOrphanedTool { tool_id: String },
    RejectedToolOrderOrFabrication { detail: String },
    NoChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorOutcome {
    pub messages: Vec<CtxMessage>,
    pub receipt: EditReceipt,
    pub is_pure: bool,
}

pub fn render_context_mirror(msgs: &[CtxMessage], pinned_count: usize) -> String {
    let mut out = String::new();
    for (idx, m) in msgs.iter().enumerate().skip(pinned_count) {
        let r = match m.role {
            CtxRole::System => "system",
            CtxRole::User => "user",
            CtxRole::Assistant => "assistant",
        };
        out.push_str(&format!("[[CTX_TURN {idx} role={r}"));
        if let Some(ref id) = m.tool_use_id {
            out.push_str(&format!(" tool_use={id}"));
        }
        if let Some(ref id) = m.tool_result_id {
            out.push_str(&format!(" tool_result={id}"));
        }
        out.push_str(&format!("]]\n{}\n", m.content));
    }
    out
}

fn push_parsed_turn(
    out: &mut Vec<CtxMessage>,
    pin: usize,
    header: Option<(CtxRole, Option<String>, Option<String>)>,
    lines: &mut Vec<&str>,
) {
    let Some((role, tool_use, tool_result)) = header else {
        lines.clear();
        return;
    };
    let text = lines.join("\n").trim().to_string();
    lines.clear();

    if text.is_empty() && tool_use.is_none() && tool_result.is_none() {
        return;
    }

    let can_merge = tool_use.is_none() && tool_result.is_none() && out.len() > pin;
    if can_merge
        && let Some(last) = out.last_mut()
        && last.role == role
        && last.tool_use_id.is_none()
        && last.tool_result_id.is_none()
    {
        last.content.push('\n');
        last.content.push_str(&text);
        return;
    }

    out.push(CtxMessage {
        role,
        content: text,
        tool_use_id: tool_use,
        tool_result_id: tool_result,
    });
}

/// Áp dụng chỉnh sửa vào gương ngữ cảnh với đầy đủ 6 Bất Biến CLM và sửa Edge Case #4.
pub fn apply_context_mirror_edit(
    orig: &[CtxMessage],
    edited: &str,
    policy: &MirrorPolicy,
) -> MirrorOutcome {
    let pin = policy.pinned_count;
    let before_tokens: usize = orig.iter().map(CtxMessage::token_estimate).sum();

    if edited.trim() == render_context_mirror(orig, pin).trim() {
        return MirrorOutcome {
            messages: orig.to_vec(),
            receipt: EditReceipt::NoChange,
            is_pure: false,
        };
    }

    let mut rebuilt: Vec<CtxMessage> = orig[..pin.min(orig.len())].to_vec();

    let orig_tool_seq: Vec<String> = orig
        .iter()
        .filter_map(|m| m.tool_use_id.clone())
        .collect();
    let orig_tool_set: HashSet<String> = orig_tool_seq.iter().cloned().collect();

    let mut cur_header = None;
    let mut line_buf = Vec::new();

    for line in edited.lines() {
        if let Some(h) = line
            .strip_prefix("[[CTX_TURN ")
            .and_then(|s| s.strip_suffix("]]"))
        {
            push_parsed_turn(&mut rebuilt, pin, cur_header.take(), &mut line_buf);

            let mut role = CtxRole::User;
            let mut tool_use = None;
            let mut tool_result = None;

            for token in h.split_whitespace().skip(1) {
                if let Some((k, v)) = token.split_once('=') {
                    match k {
                        "role" => {
                            // Bất biến 1: Gập role=system giả mạo về role=user
                            role = if v == "assistant" {
                                CtxRole::Assistant
                            } else {
                                CtxRole::User
                            };
                        }
                        "tool_use" => tool_use = Some(v.to_string()),
                        "tool_result" => tool_result = Some(v.to_string()),
                        _ => {}
                    }
                }
            }
            cur_header = Some((role, tool_use, tool_result));
        } else {
            line_buf.push(line);
        }
    }
    push_parsed_turn(&mut rebuilt, pin, cur_header.take(), &mut line_buf);

    // Kiểm toán Edge Case #4: Chống ID giả mạo và chống đảo lộn thứ tự công cụ
    let mut rebuilt_tool_uses = Vec::new();
    let mut rebuilt_tool_results = Vec::new();

    for m in &rebuilt {
        if let Some(ref id) = m.tool_use_id {
            if !orig_tool_set.contains(id) {
                return MirrorOutcome {
                    messages: orig.to_vec(),
                    receipt: EditReceipt::RejectedToolOrderOrFabrication {
                        detail: format!("Phát hiện ID công cụ giả mạo: {id}"),
                    },
                    is_pure: false,
                };
            }
            rebuilt_tool_uses.push(id.clone());
        }
        if let Some(ref id) = m.tool_result_id {
            if !orig_tool_set.contains(id) {
                return MirrorOutcome {
                    messages: orig.to_vec(),
                    receipt: EditReceipt::RejectedToolOrderOrFabrication {
                        detail: format!("Phát hiện ID kết quả công cụ giả mạo: {id}"),
                    },
                    is_pure: false,
                };
            }
            rebuilt_tool_results.push(id.clone());
        }
    }

    let use_set: BTreeSet<&str> = rebuilt_tool_uses.iter().map(|s| s.as_str()).collect();
    let res_set: BTreeSet<&str> = rebuilt_tool_results.iter().map(|s| s.as_str()).collect();

    if let Some(&orphan_id) = use_set.symmetric_difference(&res_set).next() {
        return MirrorOutcome {
            messages: orig.to_vec(),
            receipt: EditReceipt::RejectedOrphanedTool {
                tool_id: orphan_id.to_string(),
            },
            is_pure: false,
        };
    }

    // Kiểm tra bảo toàn thứ tự ban đầu
    let mut orig_idx = 0;
    for used_id in &rebuilt_tool_uses {
        match orig_tool_seq[orig_idx..].iter().position(|id| id == used_id) {
            Some(pos) => {
                orig_idx += pos + 1;
            }
            None => {
                return MirrorOutcome {
                    messages: orig.to_vec(),
                    receipt: EditReceipt::RejectedToolOrderOrFabrication {
                        detail: format!("Vi phạm thứ tự gọi công cụ ban đầu tại ID: {used_id}"),
                    },
                    is_pure: false,
                };
            }
        }
    }

    let after_tokens: usize = rebuilt.iter().map(CtxMessage::token_estimate).sum();
    let gate_ok = match policy.gate {
        EditGate::Fit => after_tokens <= policy.token_budget,
        EditGate::Shrink => after_tokens < before_tokens && after_tokens <= policy.token_budget,
    };

    if !gate_ok {
        return MirrorOutcome {
            messages: orig.to_vec(),
            receipt: EditReceipt::RejectedGate,
            is_pure: false,
        };
    }

    let receipt = if after_tokens < before_tokens {
        EditReceipt::AppliedShrank
    } else {
        EditReceipt::AppliedButGrew
    };

    MirrorOutcome {
        messages: rebuilt,
        receipt,
        is_pure: policy.is_pure,
    }
}
```

### 4.8. Bộ phát hiện thoái hóa ngữ cảnh & Nén KV tiềm ẩn theo MAD (`ContextDegradationDetector`, `LatentKvCompactor`)

Phân khu thứ tám đóng vai trò lớp tự bảo vệ và nén không gian ẩn: `ContextDegradationDetector` quét 5 dấu hiệu suy thoái (lặp lượt, gọi công cụ ảo, bùng phát độ dài $> 300\%$, vi phạm cụm từ cấm, lượt rỗng liên tiếp), còn `LatentKvCompactor` lọc điểm chú ý theo ngưỡng kháng ngoại lai $\text{median}(X) + \tau \cdot \text{MAD}(X)$.

```rust
use std::cmp::Ordering;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegradationType {
    RepetitionLoop,
    HallucinatedToolCall,
    ContextLengthSpike,
    ConstraintViolation,
    EmptyTurnDegradation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DegradationWarning {
    pub kind: DegradationType,
    pub turn_index: usize,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct ContextDegradationDetector {
    pub registered_tool_names: HashSet<String>,
    pub forbidden_phrases: Vec<String>,
}

impl ContextDegradationDetector {
    pub fn new(tools: HashSet<String>, forbidden_phrases: Vec<String>) -> Self {
        Self {
            registered_tool_names: tools,
            forbidden_phrases,
        }
    }

    pub fn audit_history(&self, messages: &[CtxMessage]) -> Vec<DegradationWarning> {
        let mut warnings = Vec::new();
        let mut prev_content: Option<&str> = None;
        let mut empty_count = 0;
        // Tổng số từ (xấp xỉ token) của các lượt đã duyệt, dùng cho Chế độ 3.
        let mut seen_tokens = 0usize;

        for (idx, msg) in messages.iter().enumerate() {
            let trimmed = msg.content.trim();
            let turn_tokens = trimmed.split_whitespace().count();

            // Chế độ 3: Bùng nổ token (lượt hiện tại > 300% trung bình các lượt trước)
            if idx > 0 && turn_tokens * idx > 3 * seen_tokens && seen_tokens > 0 {
                warnings.push(DegradationWarning {
                    kind: DegradationType::ContextLengthSpike,
                    turn_index: idx,
                    message: format!(
                        "Lượt {idx} dài {turn_tokens} token, vượt 300% mức trung bình {:.1} của các lượt trước",
                        seen_tokens as f64 / idx as f64
                    ),
                });
            }
            seen_tokens += turn_tokens;

            if trimmed.is_empty() && msg.tool_use_id.is_none() && msg.tool_result_id.is_none() {
                empty_count += 1;
                if empty_count >= 2 {
                    warnings.push(DegradationWarning {
                        kind: DegradationType::EmptyTurnDegradation,
                        turn_index: idx,
                        message: "Phát hiện lượt phản hồi rỗng liên tiếp".to_string(),
                    });
                }
            } else {
                empty_count = 0;
            }

            if let Some(prev) = prev_content
                && !trimmed.is_empty()
                && trimmed == prev
            {
                warnings.push(DegradationWarning {
                    kind: DegradationType::RepetitionLoop,
                    turn_index: idx,
                    message: format!("Nội dung lượt {idx} lặp lại y hệt lượt trước đó"),
                });
            }
            prev_content = Some(trimmed);

            if let Some(ref call_id) = msg.tool_use_id {
                let tool_name = msg.content.lines().next().unwrap_or("").trim();
                if !tool_name.is_empty() && !self.registered_tool_names.contains(tool_name) {
                    warnings.push(DegradationWarning {
                        kind: DegradationType::HallucinatedToolCall,
                        turn_index: idx,
                        message: format!(
                            "Công cụ '{tool_name}' (id: {call_id}) không tồn tại trong danh mục"
                        ),
                    });
                }
            }

            for forbidden in &self.forbidden_phrases {
                if msg
                    .content
                    .to_lowercase()
                    .contains(&forbidden.to_lowercase())
                {
                    warnings.push(DegradationWarning {
                        kind: DegradationType::ConstraintViolation,
                        turn_index: idx,
                        message: format!("Thông điệp chứa cụm từ vi phạm ràng buộc: '{forbidden}'"),
                    });
                }
            }
        }

        warnings
    }
}

pub fn compute_median(data: &mut [f64]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    data.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let mid = data.len() / 2;
    if data.len().is_multiple_of(2) {
        (data[mid - 1] + data[mid]) / 2.0
    } else {
        data[mid]
    }
}

#[derive(Debug, Default)]
pub struct LatentKvCompactor;

impl LatentKvCompactor {
    pub fn compute_mad_threshold(scores: &[f64], tau: f64) -> f64 {
        if scores.is_empty() {
            return 0.0;
        }
        let mut work = scores.to_vec();
        let med = compute_median(&mut work);

        let mut diffs: Vec<f64> = scores.iter().map(|&x| (x - med).abs()).collect();
        let mad = compute_median(&mut diffs);

        med + tau * mad
    }

    pub fn prune_kv_tokens(scores: &[f64], tau: f64) -> Vec<usize> {
        let threshold = Self::compute_mad_threshold(scores, tau);
        scores
            .iter()
            .enumerate()
            .filter(|(_, s)| **s >= threshold)
            .map(|(idx, _)| idx)
            .collect()
    }
}
```

### 4.9. Chương trình điều phối tổng hợp (`main`) & Kết quả chạy thực tế

Phân khu cuối cùng nối liền tiền tố `PrefixStablePrompt`, sổ cái `CostLedger`, vòng lặp phẳng hóa `run_trampoline` (5.000 bước) và quy trình kết xuất–kiểm toán gương ngữ cảnh `LiveContextMirror` trong `fn main()`.

```rust
fn main() {
    println!("=== CHƯƠNG 86: VÒNG LẶP TÁC TỬ STREAMING, KV-CACHE & GƯƠNG NGỮ CẢNH CLM ===");

    // 1. Khởi tạo prompt có cấu trúc bảo toàn tiền tố
    let mut prompt_builder = PrefixStablePrompt::new(
        "Bạn là Tác tử Lập trình Tự hành (Autonomous Coding Agent) tiêu chuẩn Chặng III.",
        "Quy tắc tối thượng: Kiểm thử trước khi báo cáo hoàn thành. Không phá vỡ API cũ.",
    );
    prompt_builder.register_tool_schema("read_file", "{\"path\": \"string\"}");
    prompt_builder.register_tool_schema("run_tests", "{\"command\": \"string\"}");

    let prefix_hash = prompt_builder.compute_prefix_hash();
    println!("1. Khởi tạo tiền tố KV-Cache: Mã băm FNV-1a = {prefix_hash:#018x}");

    // 2. Minh họa sổ cái PicoDollars
    let mut ledger = CostLedger::new(3_000_000); // $3.00 mỗi 1M token uncached
    let cost1 = ledger
        .record_tokens(1000, CachePricingTier::UncachedInput)
        .unwrap();
    let cost2 = ledger
        .record_tokens(4000, CachePricingTier::CacheHitRead)
        .unwrap();
    println!(
        "2. Sổ cái FinOps: 1000 uncached = {} picos, 4000 cache-hit = {} picos | Tổng: {} picos",
        cost1.amount, cost2.amount, ledger.total_cost.amount
    );

    // 3. Minh họa vòng lặp phẳng hóa Trampoline Bounce
    let result = run_trampoline(0usize, |count| {
        if count < 5000 {
            Bounce::Continue { state: count + 1 }
        } else {
            Bounce::Done {
                result: format!(
                    "Hoàn thành xuất sắc {count} bước nhảy Trampoline an toàn ngăn xếp!"
                ),
            }
        }
    });
    println!("3. Vòng lặp phẳng hóa: {result}");

    // 4. Minh họa gương ngữ cảnh tự quản LiveContextMirror (CLM)
    let initial_msgs = vec![
        CtxMessage::plain(CtxRole::System, "Chỉ thị hệ thống bất biến"),
        CtxMessage::plain(CtxRole::User, "Hãy đọc tệp cấu hình và chạy kiểm thử"),
        CtxMessage::tool_call("call_01", "read_file\nCargo.toml"),
        CtxMessage::tool_reply("call_01", "package name = ch86"),
        CtxMessage::plain(
            CtxRole::Assistant,
            "Tôi đã thấy cấu hình. Đang chạy test...",
        ),
    ];

    let rendered = render_context_mirror(&initial_msgs, 1);
    println!("4. Gương ngữ cảnh kết xuất:\n{rendered}");

    let policy = MirrorPolicy {
        pinned_count: 1,
        token_budget: 1000,
        gate: EditGate::Fit,
        is_pure: false,
    };
    let outcome = apply_context_mirror_edit(&initial_msgs, &rendered, &policy);
    println!("5. Kết quả kiểm toán CLM: {:?}", outcome.receipt);
    println!("=== HOÀN TẤT CHƯƠNG TRÌNH KHỞI ĐỘNG CHƯƠNG 86 ===");
}
```

### 4.10. Giải phẫu crate `ch86` & Kết quả chạy thực tế

Khi biên dịch trực tiếp tệp [`code/ch86/src/main.rs`](./code/ch86/src/main.rs) với `rustc --edition 2024 -D warnings`, toàn bộ chương trình chạy tất định không cảnh báo và cho kết quả đầu ra thực tế như sau:

```text
=== CHƯƠNG 86: VÒNG LẶP TÁC TỬ STREAMING, KV-CACHE & GƯƠNG NGỮ CẢNH CLM ===
1. Khởi tạo tiền tố KV-Cache: Mã băm FNV-1a = 0xa8092ce5e3d4eaab
2. Sổ cái FinOps: 1000 uncached = 3000000000 picos, 4000 cache-hit = 1200000000 picos | Tổng: 4200000000 picos
3. Vòng lặp phẳng hóa: Hoàn thành xuất sắc 5000 bước nhảy Trampoline an toàn ngăn xếp!
4. Gương ngữ cảnh kết xuất:
[[CTX_TURN 1 role=user]]
Hãy đọc tệp cấu hình và chạy kiểm thử
[[CTX_TURN 2 role=assistant tool_use=call_01]]
read_file
Cargo.toml
[[CTX_TURN 3 role=user tool_result=call_01]]
package name = ch86
[[CTX_TURN 4 role=assistant]]
Tôi đã thấy cấu hình. Đang chạy test...

5. Kết quả kiểm toán CLM: NoChange
=== HOÀN TẤT CHƯƠNG TRÌNH KHỞI ĐỘNG CHƯƠNG 86 ===
```

Song song đó, mô-đun `#[cfg(test)] mod tests` cuối tệp [`code/ch86/src/main.rs`](./code/ch86/src/main.rs) gồm **36 bài kiểm thử đơn vị tất định** (`test_01` đến `test_35`, bao gồm cả `test_30b`) kiểm chứng toàn bộ từ cắt ngang byte UTF-8, ranh giới `\r\n\r\n`/`\n\n` hỗn hợp, chặn `max_tokens`, vòng lặp 10.000 bước, 6 bất biến CLM + Edge Case #4 cho tới tính ngưỡng MAD.

---

## 5. Bảng tra cứu lỗi biên dịch thường gặp & Chẩn đoán `rustc` (`E0xxx`)

Dưới đây là 8 lỗi biên dịch và cảnh báo `clippy` phổ biến nhất khi phát triển bộ khung tác tử bằng Rust 2024 cùng cách khắc phục triệt để:

| Mã lỗi biên dịch / Lint | Nguyên nhân gốc rễ | Cách khắc phục chuẩn xác |
|---|---|---|
| `E0382` (`use of moved value`) | Di chuyển một trường sở hữu (như `state.note` hay `self`) trước khi tạo `Bounce::Continue { state }` hoặc sau `finalize(self)`. | Dùng cấu trúc `Bounce::Continue { state: next_val }`, tách trường mượn trước khi di chuyển, hoặc `std::mem::take` giá trị cục bộ. |
| `E0716` / `E0515` (`temporary value dropped while borrowed`) | Tạo `String` tạm (như `raw.trim().to_string()`) rồi giữ lát cắt `&str` mượn từ biến tạm đó khi phân tích khung SSE. | Gắn giá trị sở hữu vào biến `let` sống đủ dài, hoặc chuyển lát cắt thành `String` độc lập bằng `.to_string()` trước khi lưu vào `SseFrame`. |
| `clippy::collapsible_match` | Viết các khối `match` lồng nhau với `if` kiểm tra điều kiện bên trong thân nhánh. | Sử dụng bảo vệ mẫu (*Match Guards*), ví dụ: `'}' if stack.pop() != Some('{') => return false`. |
| Lỗi *binding modes* Rust 2024 (`cannot explicitly dereference within an implicitly-borrowing pattern`) | Dùng cú pháp `filter(\|(_, &s)\| ...)` khi duyệt qua iterator trả về tham chiếu lồng trong Rust 2024 Edition. | Sửa thành `filter(\|(_, s)\| **s >= threshold)` hoặc `filter(\|&(_, &s)\| s >= threshold)` để khớp đúng quy tắc mượn ngầm mới. |
| Tràn số học số nguyên (`attempt to multiply with overflow`) | Tính toán chi phí token bằng phép nhân `tokens * unit_price` trực tiếp trên kiểu số nguyên cơ bản. | Bắt buộc dùng `checked_mul` / `checked_add` trả về `Result` hoặc bọc trong kiểu `PicoDollars`. |
| `clippy::needless_range_loop` | Dùng vòng lặp `for i in 0..6` để lập chỉ mục mảng `components[i]` trong bộ chấm điểm GSSC. | Chuyển sang phong cách hàm chuẩn Rust bằng `.iter().zip(components.iter()).map(\|(w, c)\| w * c).sum()`. |
| `clippy::manual_is_multiple_of` (Rust 1.90+) | Dùng phép chia lấy dư truyền thống `len % 2 == 0` khi tính trung vị. | Thay thế bằng `len.is_multiple_of(2)` (`is_multiple_of` cho số nguyên không dấu được ổn định từ Rust 1.90). |
| `clippy::collapsible_if` | Lồng nhiều câu lệnh `if` và `if let` liên tiếp trong kiểm tra gộp tin nhắn hoặc giải mã khung SSE. | Dùng cú pháp `let-chains` của Rust 2024: `if let Ok(text) = std::str::from_utf8(frame_bytes) && let Some(frame) = ...`. |

### Chẩn đoán thực tế từ `rustc --edition 2024` (`binding-modes`, `E0382`, `E0716`)

Đoạn mã dưới đây tái hiện ba lỗi biên dịch thường gặp nhất khi viết bộ nén MAD, vòng lặp Trampoline và bộ phân tích khung SSE trong **Rust 2024 Edition**:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH TRONG RUST 2024:
fn bad_rust2024_pattern(scores: &[f64], threshold: f64) -> Vec<usize> {
    scores
        .iter()
        .enumerate()
        .filter(|(_, &s)| s >= threshold) // Lỗi Rust 2024 binding-modes
        .map(|(idx, _)| idx)
        .collect()
}

struct TurnState {
    step: usize,
    note: String,
}

fn bad_moved_state(state: TurnState) -> (usize, String) {
    let label = state.note; // Di chuyển state.note ra ngoài
    println!("len={}", label.len());
    (state.step, state.note) // Lỗi E0382: dùng lại trường đã bị move
}

fn bad_temp_borrow(raw: &str) -> usize {
    let part = raw.trim().to_string().strip_prefix("data:").unwrap_or(""); // Lỗi E0716
    part.len()
}
```

Khi biên dịch bằng `rustc --edition 2024`, trình biên dịch in ra các chẩn đoán chi tiết sau:

```text
error: cannot explicitly dereference within an implicitly-borrowing pattern
 --> src/main.rs:5:22
  |
5 |         .filter(|(_, &s)| s >= threshold)
  |                      ^ reference pattern not allowed when implicitly borrowing
  |
  = note: for more information, see <https://doc.rust-lang.org/reference/patterns.html#binding-modes>
help: match on the reference with a reference pattern to avoid implicitly borrowing
  |
5 |         .filter(|&(_, &s)| s >= threshold)
  |                  +

error[E0382]: use of moved value: `state.note`
  --> src/main.rs:18:18
   |
16 |     let label = state.note;
   |                 ---------- value moved here
17 |     println!("len={}", label.len());
18 |     (state.step, state.note)
   |                  ^^^^^^^^^^ value used here after move

error[E0716]: temporary value dropped while borrowed
  --> src/main.rs:22:16
   |
22 |     let part = raw.trim().to_string().strip_prefix("data:").unwrap_or("");
   |                ^^^^^^^^^^^^^^^^^^^^^^                                    - temporary value is freed at the end of this statement
   |                |
   |                creates a temporary value which is freed while still in use
```

**Nguyên nhân & Giải pháp chuẩn Rust 2024**:
- Với **lỗi *binding modes***, Rust 2024 siết chặt quy tắc *Match Ergonomics*: khi khớp một mẫu không tham chiếu `|(_, &s)|` lên giá trị `&(usize, &f64)`, việc giải tham chiếu `&s` bên trong mẫu đang mượn ngầm bị cấm. Cách sửa chuẩn là giữ tham chiếu lồng `|(_, s)| **s >= threshold` (hoặc `|&(_, &s)|`).
- Với **`E0382`**, hãy giữ `label` bằng cách mượn `&state.note` trước khi di chuyển toàn bộ `state` sang bước `Bounce::Continue` tiếp theo.
- Với **`E0716`**, hãy gán chuỗi tạm `raw.trim().to_string()` vào biến `let owned = ...` trước khi gọi `.strip_prefix(...)`, hoặc duyệt thẳng trên lát cắt `&str` đầu vào mà không cấp phát lại.

```rust
// ✅ Mã nguồn chuẩn xác biên dịch sạch trên Rust 2024:
pub fn keep_indices(scores: &[f64], threshold: f64) -> Vec<usize> {
    scores
        .iter()
        .enumerate()
        .filter(|(_, s)| **s >= threshold)
        .map(|(idx, _)| idx)
        .collect()
}
```

---

## 6. Tóm tắt & Bài tập rèn luyện

### Tóm tắt cốt lõi chương

1. **Vòng lặp Streaming**:
   - `SseFrameParser` dùng vùng đệm byte liên tục, xử lý an toàn các ký tự UTF-8 đa byte vỡ qua ranh giới chunk mạng và ranh giới `\n\n` / `\r\n\r\n`.
   - `SseTurnAssembler` thực thi bất biến chặn đứng `tool_use` cụt đuôi khi chạm trần `max_tokens`.
2. **Khả năng mở rộng & Lái hướng**:
   - `Bounce<S, T>` phẳng hóa mọi đệ quy thành $O(1)$ stack, loại trừ hoàn toàn nguy cơ tràn ngăn xếp.
   - `TurnInboxQueue` ưu tiên 4 cấp độ thông điệp, bảo đảm khả năng hủy khẩn cấp và can thiệp kịp thời từ con người.
3. **Kinh tế học KV-Cache**:
   - Tiền tố đóng băng (`PrefixStablePrompt`) ghim chặt chỉ thị và định nghĩa công cụ ở đầu prompt, giữ mã băm FNV-1a bất biến qua hàng chục lượt để đạt 90–99% cache hit.
   - `PicoDollars` loại bỏ sai số dấu phẩy động bằng số nguyên $10^{12}$ đơn vị/USD.
   - `LastLegUsageMeter` (ADR-0018) tách bạch mức tiêu thụ của riêng chặng hiện tại với tổng tích lũy toàn phiên.
4. **Quản trị Ngữ cảnh Tự quản**:
   - Nén hai tầng: Vi nén RAM `microcompact` + Tóm tắt điểm neo `AnchoredSummary` 6 thành phần, cấm xé lẻ cặp công cụ.
   - Giao thức `LiveContextMirror` (CLM) với 6 bất biến an toàn, sửa triệt để lỗi Edge Case #4 bằng cách kiểm tra thứ tự tuần tự và chống ID công cụ giả mạo.
   - Phát hiện 5 chế độ thoái hóa và cắt tỉa KV tiềm ẩn bằng ngưỡng MAD.

---

### Bài tập rèn luyện

#### Bài tập 1: Bộ đệm SSE tự phục hồi khi gặp khung hỏng (Resilient SSE Parser)
**Mục tiêu**: Mở rộng `SseFrameParser` để khi gặp một khung dữ liệu bị lỗi byte UTF-8 không hợp lệ nằm giữa luồng, bộ phân tích cú pháp không bỏ cuộc mà ghi nhận một cảnh báo `corrupted_frames_count`, bỏ qua phần byte hỏng tới ranh giới `\n\n` hoặc `\r\n\r\n` sớm nhất và tiếp tục giải mã bình thường các khung phía sau.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy dùng cùng chiến lược tìm ranh giới sớm nhất giữa `b"\n\n"` và `b"\r\n\r\n"` như `SseFrameParser::push_chunk`, thay nhánh `if let Ok(text)` bằng `match std::str::from_utf8(frame_bytes)` để tăng `corrupted_frames_count` trong nhánh `Err(_)`, và luôn tịnh tiến `cursor += frame_len + sep_len` trước khi gọi `self.buffer.drain(..cursor)`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, Default)]
pub struct ResilientSseParser {
    buffer: Vec<u8>,
    pub corrupted_frames_count: usize,
}

impl ResilientSseParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_chunk_resilient(&mut self, chunk: &[u8]) -> Vec<SseFrame> {
        self.buffer.extend_from_slice(chunk);
        let mut frames = Vec::new();
        let mut cursor = 0;
        let len = self.buffer.len();

        while cursor < len {
            let slice = &self.buffer[cursor..];
            let lf_pos = slice.windows(2).position(|w| w == b"\n\n").map(|p| (p, 2));
            let crlf_pos = slice
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .map(|p| (p, 4));
            let boundary = match (lf_pos, crlf_pos) {
                (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            };

            if let Some((frame_len, sep_len)) = boundary {
                let frame_bytes = &self.buffer[cursor..cursor + frame_len];
                match std::str::from_utf8(frame_bytes) {
                    Ok(text) => {
                        if let Some(frame) = Self::parse_frame_text(text) {
                            frames.push(frame);
                        }
                    }
                    Err(_) => {
                        // Ghi nhận khung hỏng và phục hồi đọc khung tiếp theo
                        self.corrupted_frames_count += 1;
                    }
                }
                cursor += frame_len + sep_len;
            } else {
                break;
            }
        }

        self.buffer.drain(..cursor);
        frames
    }

    fn parse_frame_text(text: &str) -> Option<SseFrame> {
        let mut data_lines = Vec::new();
        let mut event = None;
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with(':') {
                continue;
            }
            if let Some(v) = line.strip_prefix("event:") {
                event = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("data:") {
                data_lines.push(v.trim_start().to_string());
            }
        }
        if data_lines.is_empty() && event.is_none() {
            None
        } else {
            Some(SseFrame {
                event,
                data: data_lines.join("\n"),
                id: None,
                retry: None,
            })
        }
    }
}

#[cfg(test)]
mod sol_ex1_tests {
    use super::*;

    #[test]
    fn test_ex1_resilient_sse_recovers_after_corrupted_utf8() {
        let mut parser = ResilientSseParser::new();
        let mut payload = Vec::new();
        payload.extend_from_slice(b"event: text_delta\ndata: ");
        payload.extend_from_slice(&[0xff, 0xfe, 0x80]); // UTF-8 lỗi
        payload.extend_from_slice(b"\n\nevent: text_delta\ndata: phuc hoi\n\n");

        let frames = parser.push_chunk_resilient(&payload);
        assert_eq!(parser.corrupted_frames_count, 1);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].data, "phuc hoi");
    }
}
```
</details>

---

#### Bài tập 2: Cơ chế ngắt mạch ngân sách khẩn cấp (Emergency Cost Circuit Breaker)
**Mục tiêu**: Xây dựng cấu trúc `EmergencyCircuitBreaker` bọc quanh giới hạn trần `hard_limit: PicoDollars`. Khi tổng chi phí tích lũy đạt từ 95% hạn mức trở lên (nhưng chưa chạm 100%), chuyển sang trạng thái cảnh báo `WarningThreshold`. Khi chạm hoặc vượt 100% hạn mức, ngắt mạch lập tức sang `OpenTripped` và đẩy thông điệp `Priority::SystemCancel` vào hàng đợi `TurnInboxQueue`.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `self.hard_limit.amount.saturating_mul(95) / 100` (hoặc chia `100` trước nếu cần) để tính ngưỡng 95% trên `u128` mà không bị tràn số, sau đó kiểm tra nhánh `>= self.hard_limit.amount` trước nhánh cảnh báo 95%.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    ClosedNormal,
    WarningThreshold,
    OpenTripped,
}

pub struct EmergencyCircuitBreaker {
    pub hard_limit: PicoDollars,
    pub state: CircuitState,
}

impl EmergencyCircuitBreaker {
    pub fn new(hard_limit: PicoDollars) -> Self {
        Self {
            hard_limit,
            state: CircuitState::ClosedNormal,
        }
    }

    pub fn inspect_and_guard(
        &mut self,
        current_total: PicoDollars,
        inbox: &mut TurnInboxQueue,
    ) -> CircuitState {
        let warn_threshold = self.hard_limit.amount.saturating_mul(95) / 100;
        if current_total.amount >= self.hard_limit.amount {
            self.state = CircuitState::OpenTripped;
            inbox.push(
                Priority::SystemCancel,
                format!(
                    "NGẮT MẠCH KHẨN CẤP: Chi phí {} picos đã vượt hạn mức trần {} picos",
                    current_total.amount, self.hard_limit.amount
                ),
            );
        } else if current_total.amount >= warn_threshold {
            self.state = CircuitState::WarningThreshold;
        } else {
            self.state = CircuitState::ClosedNormal;
        }
        self.state
    }
}

#[cfg(test)]
mod sol_ex2_tests {
    use super::*;

    #[test]
    fn test_ex2_circuit_breaker_trips_and_enqueues_cancel() {
        let mut breaker = EmergencyCircuitBreaker::new(PicoDollars::from_picos(1000));
        let mut inbox = TurnInboxQueue::new();

        assert_eq!(
            breaker.inspect_and_guard(PicoDollars::from_picos(900), &mut inbox),
            CircuitState::ClosedNormal
        );
        assert_eq!(
            breaker.inspect_and_guard(PicoDollars::from_picos(950), &mut inbox),
            CircuitState::WarningThreshold
        );
        assert!(!inbox.has_system_cancel());

        assert_eq!(
            breaker.inspect_and_guard(PicoDollars::from_picos(1000), &mut inbox),
            CircuitState::OpenTripped
        );
        assert!(inbox.has_system_cancel());
        assert_eq!(inbox.pop().unwrap().priority, Priority::SystemCancel);
    }
}
```
</details>

---

#### Bài tập 3: Cắt tỉa KV tiềm ẩn đa kênh thích ứng (Adaptive Multi-Head Latent Pruner)
**Mục tiêu**: Cài đặt cấu trúc `MultiHeadLatentPruner` nhận vào một ma trận trọng số chú ý 2D (kích thước `[num_heads, seq_len]`). Thay vì tính một ngưỡng MAD duy nhất cho toàn bộ ma trận, hãy tính ngưỡng cắt MAD độc lập cho từng đầu chú ý (*Attention Head*). Trả về tập hợp các chỉ số token quan trọng vượt ngưỡng ở ít nhất một nửa số đầu chú ý (`num_heads.div_ceil(2)`).

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Tính chiều dài chung `seq_len` an toàn từ các hàng đầu vào, dùng `num_heads.div_ceil(2)` cho tiêu chuẩn "ít nhất một nửa" (ví dụ `2/3` hoặc `2/4`), cộng dồn số phiếu vào `token_votes: Vec<usize>`, rồi lọc chỉ số theo cú pháp Rust 2024 `filter(|(_, votes)| **votes >= min_head_votes)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct MultiHeadLatentPruner;

impl MultiHeadLatentPruner {
    pub fn prune_multi_head(head_scores: &[Vec<f64>], tau: f64) -> Vec<usize> {
        let seq_len = head_scores.iter().map(Vec::len).min().unwrap_or(0);
        if head_scores.is_empty() || seq_len == 0 {
            return Vec::new();
        }
        let num_heads = head_scores.len();
        let min_head_votes = num_heads.div_ceil(2);

        let mut token_votes = vec![0usize; seq_len];

        for head in head_scores {
            let threshold = LatentKvCompactor::compute_mad_threshold(&head[..seq_len], tau);
            for (idx, &score) in head.iter().take(seq_len).enumerate() {
                if score >= threshold {
                    token_votes[idx] += 1;
                }
            }
        }

        token_votes
            .iter()
            .enumerate()
            .filter(|(_, votes)| **votes >= min_head_votes)
            .map(|(idx, _)| idx)
            .collect()
    }
}

#[cfg(test)]
mod sol_ex3_tests {
    use super::*;

    #[test]
    fn test_ex3_multi_head_pruner_majority_union() {
        let heads = vec![
            vec![1.0, 2.0, 2.2, 2.4, 10.0], // vượt ngưỡng tại idx 4
            vec![1.0, 2.1, 2.3, 9.5, 11.0], // vượt ngưỡng tại idx 3, 4
            vec![9.0, 2.0, 2.1, 2.2, 2.3],  // vượt ngưỡng tại idx 0
        ];
        // 3 đầu -> cần ít nhất 2 phiếu -> chỉ idx 4 đạt >= 2 phiếu
        let kept = MultiHeadLatentPruner::prune_multi_head(&heads, 1.5);
        assert_eq!(kept, vec![4]);
    }
}
```
</details>

---

#### Bài tập 4: Tích hợp Gương ngữ cảnh CLM vào Vòng lặp Trampoline tự hành
**Mục tiêu**: Xây dựng vòng lặp phẳng hóa Trampoline `run_autonomous_agent_turn` nhận vào danh sách thông điệp, chính sách `MirrorPolicy`, và thực thi kiểm toán CLM tự động khi tổng token vượt quá 80% ngân sách bằng cách kích hoạt cổng `EditGate::Shrink` để nén các lượt văn bản cũ thành một lượt tóm tắt hợp lệ mà vẫn bảo toàn nguyên vẹn vùng ghim và các cặp `(tool_use, tool_result)`.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Đừng đảo ngược dòng chữ của `render_context_mirror` (vì sẽ phá vỡ tiêu đề `[[CTX_TURN ...]]` và thứ tự cặp công cụ). Thay vào đó, hãy gom các thông điệp văn bản thuần ngoài vùng ghim thành một khối `[[CTX_TURN ... role=user]]` ngắn gọn và giữ nguyên mọi cặp `tool_use` / `tool_result` theo đúng thứ tự tiến tới trước khi gọi `apply_context_mirror_edit`.
</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub struct AgentState {
    pub messages: Vec<CtxMessage>,
    pub policy: MirrorPolicy,
    pub step: usize,
    pub max_steps: usize,
}

fn build_compacted_mirror(messages: &[CtxMessage], pinned_count: usize, step: usize) -> String {
    let mut blocks = Vec::new();
    let mut turn_num = pinned_count;
    blocks.push(format!(
        "[[CTX_TURN {turn_num} role=user]]\n[Tóm tắt tiến độ {step} lượt trước đó]"
    ));
    for m in messages.iter().skip(pinned_count) {
        if m.tool_use_id.is_some() || m.tool_result_id.is_some() {
            turn_num += 1;
            let role = match m.role {
                CtxRole::Assistant => "assistant",
                CtxRole::User | CtxRole::System => "user",
            };
            let mut header = format!("[[CTX_TURN {turn_num} role={role}");
            if let Some(ref id) = m.tool_use_id {
                header.push_str(&format!(" tool_use={id}"));
            }
            if let Some(ref id) = m.tool_result_id {
                header.push_str(&format!(" tool_result={id}"));
            }
            header.push_str(&format!("]]\n{}", m.content));
            blocks.push(header);
        }
    }
    blocks.join("\n")
}

pub fn run_autonomous_agent_turn(initial: AgentState) -> Result<Vec<CtxMessage>, &'static str> {
    run_trampoline(initial, |mut state| {
        if state.step >= state.max_steps {
            return Bounce::Done {
                result: Ok(state.messages),
            };
        }

        let current_tokens: usize = state.messages.iter().map(CtxMessage::token_estimate).sum();

        if current_tokens > (state.policy.token_budget * 80) / 100 {
            let mut shrink_policy = state.policy;
            shrink_policy.gate = EditGate::Shrink;
            let compacted_view =
                build_compacted_mirror(&state.messages, shrink_policy.pinned_count, state.step);
            let outcome =
                apply_context_mirror_edit(&state.messages, &compacted_view, &shrink_policy);
            if outcome.receipt == EditReceipt::AppliedShrank {
                state.messages = outcome.messages;
            }
        }

        state.step += 1;
        state.messages.push(CtxMessage::plain(
            CtxRole::Assistant,
            format!("Hoàn thành bước suy luận thứ {}", state.step),
        ));

        Bounce::Continue { state }
    })
}

#[cfg(test)]
mod sol_ex4_tests {
    use super::*;

    #[test]
    fn test_ex4_trampoline_clm_shrinks_over_budget() {
        let long_prose = vec!["chi_tiet"; 30].join(" ");
        let state = AgentState {
            messages: vec![
                CtxMessage::plain(CtxRole::System, "Hệ thống bất biến"),
                CtxMessage::plain(CtxRole::User, long_prose),
                CtxMessage::tool_call("c1", "read_file"),
                CtxMessage::tool_reply("c1", "ok"),
            ],
            policy: MirrorPolicy {
                pinned_count: 1,
                token_budget: 25,
                gate: EditGate::Fit,
                is_pure: true,
            },
            step: 0,
            max_steps: 2,
        };

        let result = run_autonomous_agent_turn(state).unwrap();
        assert_eq!(result[0].content, "Hệ thống bất biến");
        let total_tokens: usize = result.iter().map(CtxMessage::token_estimate).sum();
        assert!(total_tokens < 35);
    }
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Anthropic Engineering — *Building Effective Agents* (2024) & *Effective Context Engineering for AI Agents* (2025).
2. Gordon V. Cormack, Charles L. A. Clarke & Stefan Büttcher — *Reciprocal Rank Fusion outperforms Condorcet and individual Rank Learning Methods* (ACM SIGIR, 2009 — RRF).
3. Hector Garcia-Molina & Kenneth Salem — *Sagas* (ACM SIGMOD, 1987), *Model Context Protocol (MCP)* & *Agent2Agent (A2A) Open Specifications*.
