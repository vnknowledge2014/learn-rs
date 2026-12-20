# Chương 130: Cổng GAP Hợp nhất, Khám phá Lũy tiến & Định tuyến System-1 (Unified GAP Gateway, Progressive Discovery & System-1 Routing)

> **Chủ đề 33 — Kiến trúc Giao thức Agent Hiệu năng cao (GraphProtocol GAP v1.5.1, Apache-2.0):** Toàn bộ năm chương `ch130`–`ch134` chuyển thể **clean-room từ đầu** các nguyên lý cốt lõi của **GraphProtocol (`vnknowledge2014/GraphProtocol` v1.5.1 / Milestones M17–M20)** sang Rust 2024 thuần `std` (`0` crate ngoài, `#![forbid(unsafe_code)]`, chạy tất định ngoại tuyến và sẵn sàng cho `wasm32-wasip1`). Trong sản xuất, hãy đánh giá bản triển khai gốc hoặc crate chuyên dụng (`tokio`, `hyper`, `rkyv`, `cedar-policy`); mục tiêu ở đây là hiểu tường tận từng bất biến toán học và hệ thống.

## Giới thiệu & Mục tiêu học tập

Khi mở rộng hệ thống AI Agent từ vài công cụ đơn lẻ lên hàng trăm hoặc hàng nghìn năng lực (MCP tools, REST/GraphQL APIs, CLI cục bộ), kiến trúc gửi thẳng toàn bộ JSON schema vào `system_prompt` (*Direct-MCP*) sụp đổ vì hai nút thắt chí mạng:

1. **Bùng nổ Context Window & Trôi chú ý (Context Bloat)**: Tại mốc $N = 1{,}000$ công cụ, *Direct-MCP* ngốn khoảng **203,421 token** chỉ để mô tả chữ ký hàm trước khi agent kịp đọc câu hỏi của người dùng! Chi phí tiền xử lý KV-cache tăng tuyến tính $O(N)$, còn độ chính xác chọn đúng tool giảm mạnh do nhiễu giữa các mô tả na ná nhau.
2. **Độ trễ định tuyến & Truy vấn N+1 trong đồ thị công cụ**: Dùng LLM sinh chữ chỉ để chọn một trong các hàm đã biết tiêu tốn hàng trăm mili-giây và hàng chục `output_tokens` dễ hallucinate tên hàm; trong khi resolver lồng nhau làm bùng nổ hàng loạt truy vấn trùng lặp tới backend.

**GraphProtocol (`GAP v1.4.0`)** giải quyết đồng thời cả hai vấn đề bằng một **Unified Capability Graph** kết hợp năm cơ chế hợp đồng chặt chẽ — tất cả đều có thể chứng minh và kiểm thử trong [code/ch130/src/main.rs](./code/ch130/src/main.rs):

| Thành phần (`ch130`) | Bất biến GAP v1.4.0 | Số liệu thực chứng tham chiếu (GAP Benchmark) |
|---|---|---|
| `SchemaCatalog` & `SnapshotRegistry` | Schema hợp nhất đa nguồn, rollback nguyên tử | Băm SHA-256 bất biến theo thứ tự đăng ký |
| `ProgressiveDirectory` | Khám phá lũy tiến `discover -> describe -> invoke` | Hằng số **`651` token tĩnh** cho $N \in \{10\dots 1{,}000\}$ |
| `measure_crossover` (`ADR-017`) | Trung thực về điểm hòa vốn với Prompt Cache | Direct-MCP thắng khi $N \le 50$ có KV-cache (`547` vs `4,692`) |
| `DataLoaderBatcher` | Khử trùng lặp theo lô chống N+1 (`INV-18`) | Gom khóa duy nhất, giữ lỗi cục bộ từng phần tử |
| `confluent_tree_fold` | Gộp cây nhị phân kết hợp $O(\log N)$ tầng (`FLOW-013`) | Kết quả bất biến dù chia shard bất kỳ |
| `System1Router` (`Query.gap.decide`) | Phân loại không sinh token + kiềm chế (`INV-17`) | **`output_tokens == 0`**, tham chiếu `95.24%`–`97.22%` ở `0.887 ms` p95 |

Mục tiêu học tập sau chương này:
- Thiết kế được đồ thị năng lực hợp nhất (`SchemaCatalog`) kèm xác thực tham số fail-closed và quản lý thế hệ bất biến (`SnapshotRegistry`).
- Hiểu rõ tại sao *Progressive Discovery* giữ chi phí prompt tĩnh ở mức hằng số `651` token và khi nào nên giữ *Direct-MCP* theo kết quả âm trung thực `ADR-017`.
- Áp dụng `DataLoaderBatcher` (`INV-18`) để triệt tiêu truy vấn N+1 và `confluent_tree_fold` (`FLOW-013`) để song song hóa tổng hợp dữ liệu không lệch kết quả.
- Xây dựng bộ định tuyến **System-1 (`Query.gap.decide`)** dùng softmax hiệu chỉnh nhiệt độ và ngưỡng kiềm chế (*Abstention Gate*) bảo đảm `output_tokens == 0`.

---

## 1. Unified Capability Graph & SnapshotRegistry Nguyên tử

Thay vì để Agent nói ba thứ tiếng riêng lẻ (MCP JSON-RPC, flags dòng lệnh CLI, payload HTTP nội bộ), cổng **Unified GAP Gateway** chuẩn hóa mọi năng lực thành các nút `OperationSpec` định kiểu mạnh (`Query`, `Mutation`, `Subscription`, `CliAdapter`). Mỗi nút khai báo rõ ràng:
- `fields: Vec<SchemaField>`: tên trường, kiểu (`Str`, `Int`, `Bool`, `JsonObject`), bắt buộc (`required`) và cờ dữ liệu nhạy cảm (`pii`) để tầng bảo mật (Chương 131) tự động che chắn khi ghi log hoặc phát sự kiện.
- `validate_args`: từ chối sớm (fail-closed) mọi tham số thiếu, sai kiểu, hoặc **trường lạ không nằm trong schema** (`UnknownField`) nhằm chặn tham số tiêm ẩn từ prompt injection.

```text
  +--------------------+     publish(catalog)     +------------------------+
  |   SchemaCatalog    | -----------------------> |   SnapshotRegistry     |
  |  (BTreeMap đã      |                          |  gen=1 [pinned client] |
  |   chuẩn hóa tên)   |                          |  gen=2 [active Arc]    |
  +--------------------+                          +------------------------+
            |                                                |
            | canonical_digest()                             | rollback(1)
            v                                                v
  SHA-256 cố định bất kể thứ tự chèn          Chuyển active_gen tức thì O(1)
                                              Không cắt ngang request gen=2
```

Điểm tinh tế của `SnapshotRegistry` là mọi phiên khám phá đều đọc từ một `Arc<SchemaSnapshot>` bất biến. Khi quản trị viên cập nhật catalog (công bố `gen = 2`), các tác vụ đang chạy dở trên `gen = 1` tiếp tục dùng con trỏ `pin(1)` không bị xé rách dữ liệu giữa đường (*schema tearing*). Nếu phiên bản mới gặp lỗi triển khai, lệnh `rollback(1)` chỉ trỏ lại biến `active_gen = 1` trong $O(1)$ mà không khóa bất kỳ độc giả nào.

---

## 2. Progressive Discovery & Bài học trung thực ADR-017

Ở quy mô lớn ($N = 200$ đến $1{,}000+$ công cụ), việc nhét toàn bộ mô tả tham số vào system prompt vừa đắt đỏ vừa làm giảm tỉ lệ chọn đúng của LLM (*Lost in the Middle*). Kiến trúc **Progressive Discovery** của GraphProtocol thay thế danh sách $N$ định nghĩa bằng **đúng 3 primitive tĩnh bất biến**:

1. `gap.discover(query, cursor, limit)`: tìm kiếm theo từ khóa/ngữ nghĩa có phân trang con trỏ tất định, chỉ trả về ID, namespace và dòng tóm tắt ngắn.
2. `gap.describe(id)`: chỉ tải đầy đủ danh sách trường và ràng buộc cho `1..3` ứng cử viên vừa lọc.
3. `gap.invoke(id, args)`: xác thực kiểu trên snapshot đang ghim và thực thi thao tác.

Kết quả đo đạc của GraphProtocol cho thấy khung prompt tĩnh cho 3 công cụ khám phá này luôn cố định ở mức **`651` token** dù catalog chứa `10` hay `1,000` thao tác — tiết kiệm tới ~97% ngân sách token đầu vào so với `203,421` token của Direct-MCP ở mốc `1,000` tool.

### Bẫy kỹ thuật & Kết quả âm trung thực ADR-017

Kỹ sư thiếu kinh nghiệm thường áp dụng mù quáng *Progressive Discovery* cho mọi hệ thống, kể cả những agent chỉ có `10` đến `50` công cụ cố định! Báo cáo **ADR-017** của GraphProtocol ghi nhận một thực nghiệm âm quan trọng: khi Prompt Prefix được giữ ổn định trong **KV Cache** của nhà cung cấp LLM:

| Quy mô catalog ($N$) | Direct-MCP (có KV Cache) | Progressive GAP (lượt đầu hoàn chỉnh) | Kết luận kiến trúc (`ADR-017`) |
|---|---|---|---|
| $N = 10$ | **547 token** | 4,692 token | Direct-MCP thắng rõ rệt (ít round-trip hơn) |
| $N = 50$ | **2,385 token** | 4,728 token | Direct-MCP vẫn thắng nhờ KV Cache tái dùng schema |
| $N = 1{,}000$ | 203,421 token | **651 tĩnh / ~4,832 lượt** | Progressive GAP áp đảo cả chi phí lẫn độ chính xác |

Bài học cốt lõi: trong `ProgressiveDirectory::measure_crossover`, luôn cân nhắc hai ngưỡng: quy mô nhỏ ít thay đổi + có KV Cache → dùng *Direct-MCP*; catalog lớn ($N \ge 100$) hoặc danh sách công cụ đổi liên tục theo người dùng/tenant (vốn làm hỏng KV Cache mỗi lượt) → dùng *Progressive GAP*.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử hệ thống chỉ có `18` công cụ tài chính ổn định quanh năm, chạy qua API hỗ trợ Prompt Caching, nhưng mỗi khách hàng có quyền bật/tắt khác nhau làm thứ tự danh sách tool xáo trộn mỗi request. Theo góc nhìn *Progressive Discovery* và *ADR-017*, tại sao trường hợp này vẫn nên dùng `SnapshotRegistry` có thứ tự tất định (`BTreeMap`) hoặc cân nhắc tách phần quyền ở tầng thực thi?

**Phân tích:** Prompt Cache đòi hỏi chuỗi byte tiền tố giống hệt nhau từng bit! Nếu thứ tự công cụ thay đổi theo từng request, KV Cache bị xóa bỏ hoàn toàn và Direct-MCP phải trả 100% chi phí `18 x ~200 = ~3,600` token mỗi lượt. Chuẩn hóa danh sách bằng `BTreeMap` trong `SchemaCatalog` bảo toàn prefix bất biến cho Prompt Cache, còn việc chặn quyền theo tenant nên thực hiện bằng Policy Engine ở lúc chạy (Chương 131) thay vì xáo trộn định nghĩa tool trong prompt.

</details>

---

## 3. DataLoaderBatcher (INV-18) — Chặt đứt truy vấn N+1

Khi một chuỗi kế hoạch agent yêu cầu kiểm tra trạng thái `20` đơn hàng hoặc nạp hồ sơ của `50` nút phụ thuộc, việc gọi hàm resolver từng phần tử sẽ phát sinh $N$ cuộc gọi mạng/DB riêng biệt (*bài toán N+1*), đồng thời lặp lại công việc nếu cùng một khóa xuất hiện nhiều lần trong cùng một wave.

**`DataLoaderBatcher` (bất biến `INV-18`)** gom toàn bộ khóa còn thiếu cache trong một bước thực thi thành các tập duy nhất (`BTreeSet`), cắt theo `max_batch_size` để không làm nghẽn gói backend, rồi ánh xạ ngược kết quả `Result<V, String>` theo đúng thứ tự yêu cầu ban đầu.

```rust,ignore
// ❌ PHẢN MẪU: Giải quyết từng khóa riêng lẻ -> N+1 lượt gọi, không khử trùng lặp,
// và một lỗi đơn lẻ làm sập toàn bộ danh sách kết quả.
fn fetch_all_naive(keys: &[u64]) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(keys.len());
    for &k in keys {
        out.push(backend_get_single(k)?); // Chết toàn lô nếu 1 khóa lỗi!
    }
    Ok(out)
}
```

```rust
// ✅ CHUẨN GAP INV-18: Dùng DataLoaderBatcher gom khóa duy nhất, giữ thứ tự và lỗi cục bộ.
pub fn resolve_orders_batched(ids: &[u64]) -> (Vec<Result<u64, String>>, BatchStats) {
    let mut batcher = DataLoaderBatcher::new(16);
    let results = batcher.load_many(ids, |unique_batch| {
        unique_batch
            .iter()
            .map(|&id| {
                if id == 0 {
                    (id, Err("invalid id".to_string()))
                } else {
                    (id, Ok(id * 100))
                }
            })
            .collect()
    });
    (results, batcher.last_stats())
}
```

> **Lưu ý cô lập Cache (`clear_cache`):** Không bao giờ dùng chung một `DataLoaderBatcher` đã chứa dữ liệu cache giữa hai tenant khác nhau hoặc hai `SnapshotRegistry` generation khác nhau. Trong GraphProtocol, cache của `DataLoaderBatcher` chỉ sống trong phạm vi một request đơn lẻ (per-request scope) hoặc bị xóa ngay khi ranh giới tenant/generation thay đổi.

---

## 4. Confluent Binary Tree-Fold (FLOW-013)

Khi các sub-agent hoàn thành song song `K` mảnh phân tích hoặc thu thập `N` sự kiện kiểm toán, bước tổng hợp kết quả (`reduce`) thường mắc phải sai lầm cổ điển: viết `iter().fold(init, merge)` tuyến tính. Cách viết này có hai nhược điểm:
1. Chuỗi phụ thuộc dữ liệu tuyến tính độ sâu $O(N)$ khiến không thể gộp song song từng cặp.
2. Nếu phép gộp có chi phí tăng theo kích thước bộ tích lũy (hoặc làm tròn/cắt bớt ngưỡng), cách gom nhóm khác nhau giữa 2 máy worker với 4 máy worker sẽ ra hai kết quả khác nhau!

**Bất biến `FLOW-013` (Confluent Binary Tree-Fold)** ép phép tổng hợp phải đi qua cây nhị phân cân bằng $O(\log_2 N)$ tầng bằng một toán tử **kết hợp (*associative*)**:

```text
  Lá:        [x0]    [x1]    [x2]    [x3]    [x4]
               \      /        \      /        |
  Tầng 1:      [m(0,1)]        [m(2,3)]       [x4]
                    \             /            |
  Tầng 2:             [m(0..3)]               [x4]
                           \                  /
  Gốc (Tầng 3):              [m(0..4) kết quả]
```

Hàm `confluent_tree_fold(items, map_leaf, merge)` chia từng cặp kế tiếp nhau ở mỗi lớp cho đến khi còn đúng 1 phần tử gốc. Với 16 phần tử, cây chỉ cao `4` tầng; bất kể hệ thống chia trước thành shard `(5, 11)` hay `(4, 4, 4, 4)`, kết quả cuối cùng vẫn khớp chính xác với một lần fold toàn phần khi `merge` thỏa mãn tính kết hợp $(a \oplus b) \oplus c = a \oplus (b \oplus c)$.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Điều gì xảy ra nếu bạn truyền vào `confluent_tree_fold` một hàm `merge(a, b)` thực hiện phép trừ `(a - b)` hoặc phép tính trung bình cộng giản đơn `(a + b) / 2`?

**Phân tích:** Cả phép trừ và phép trung bình cộng hai số đều **KHÔNG có tính kết hợp**! Ví dụ với dãy `[10, 20, 40]`: nếu gộp cặp đầu trước sẽ ra `((10 + 20)/2 + 40)/2 = 27.5`, còn gộp cặp sau trước ra `(10 + (20 + 40)/2)/2 = 20.0`. Để tính trung bình bằng `confluent_tree_fold`, phần tử lá phải map thành cặp bất biến `(sum, count)` rồi `merge` bằng `(sum_a + sum_b, count_a + count_b)` — phép cộng từng thành phần trên Monoid này mới thực sự kết hợp và confluent!

</details>

---

## 5. System-1 Non-Generative Routing (Query.gap.decide — INV-17)

Không phải yêu cầu nào cũng cần gọi một LLM sinh hàng trăm token suy luận để chọn hàm gọi. Đối với bài toán phân loại tuyến xử lý (*route classification*) trên tập các `RouteCandidate` đã đăng ký, GraphProtocol tách riêng cơ chế **`Query.gap.decide` (System-1 Router)** theo bất biến **`INV-17`**:

1. **Tuyệt đối không sinh chữ (`output_tokens == 0`)**: Hệ thống chỉ tính điểm khớp token (giống bộ mã hóa SystemOne / Laya nhẹ), chia theo nhiệt độ hiệu chỉnh `temperature` và chuẩn hóa bằng **Softmax** thành phân phối xác suất theo đơn vị *basis points* (`0..=10_000` tương ứng `0.00%..=100.00%`).
2. **Thà im lặng còn hơn đoán mò (*Abstention Gate*)**: Nếu xác suất cao nhất `top_bps < min_confidence_bps` **hoặc** khoảng cách giữa ứng cử viên hạng 1 và hạng 2 (`margin_bps = top_bps - second_bps`) nhỏ hơn `min_margin_bps`, router **từ chối chọn đại**, trả về `DecisionOutcome::InsufficientEvidence { fallback_to_planner: true, output_tokens: 0 }` để nhường quyền về bộ lập kế hoạch System-2 (LLM đầy đủ).

Trong bộ chuẩn `G-S1` của GraphProtocol v1.4.0, bộ phân loại phi sinh chữ đạt độ chính xác top-1 `95.24%` trên tập test (`97.22%` trên held-out) ở độ trễ p95 **`0.887 ms`** với đúng **`0` token sinh ra**.

```text
  Query ("issue refund")
        |
        v  tokenize + raw_logit per RouteCandidate
  Softmax((score - max) / T)  --->  top_bps & margin_bps
                                        |
              +-------------------------+-------------------------+
              | top_bps >= min_conf                               | thấp hơn ngưỡng
              | && margin_bps >= min_margin                       | hoặc 2 nhánh hòa
              v                                                   v
   Selected(op_id, output_tokens=0)             InsufficientEvidence(fallback_to_planner=true,
   ~0.887 ms, 0 LLM output tokens               output_tokens=0 -> chuyển về System-2)
```

### Mở rộng Milestone M18 (GAP v1.4.1 / v1.5.0): Ba họ System-1, NOUL & Conformal Prediction

Trên bản nâng cấp **GAP v1.4.1 (M18, `ADR-054`, `RTE-047..051`, `RTE-067`)**, lớp định tuyến `System1Router` mở rộng sang ba họ nhà cung cấp đối xứng mà vẫn giữ nguyên đường dẫn legacy (chỉ phát cảnh báo khi `profile = "prod"`):

| Họ provider (`RouterProviderFamily`) | Tiền tố khóa `model_id()` | Model mặc định | Trạng thái ở `prod` |
|---|---|---|---|
| `GeminiDecisions` | `gemini:*` | `gemini-decision-2` | Chuẩn hiện hành (`gemini_decision_1` cảnh báo) |
| `JevLts` | `jev:*` | `jev-1.16.0` | Chuẩn hiện hành (`jev` / `jev-latest` cảnh báo) |
| `LayaServe` | `laya-serve:*` | `vega-u` (`head_max_len = 73,728`) | Chuẩn hiện hành (`POST /v1/systemone`) |
| `ReceptronLayaLegacy` | `receptron-laya:*` | `laya-legacy` | Legacy deprecated (`POST /systemOne`, cảnh báo) |

Ba bất biến M18 quan trọng nhất được cài trực tiếp trong [code/ch130/src/main.rs](./code/ch130/src/main.rs):
1. **Câu hỏi nhị phân `NOUL` (`decide_noul`)**: nhận tiêu chí bắt buộc đủ 2 khóa phân biệt `{"true", "false"}` qua `NoulCriteria::validate()`, trả về xác suất `prob_true_bps` trong `[0..=10_000]` với **`output_tokens == 0`**.
2. **Hiệu chỉnh Conformal (`AnswerCalibratedMeta`)**: `decide_calibrated` ưu tiên `answer_confidence_bps` thay vì entropy thô, sinh tập dự đoán `conformal_set` đạt khối lượng mục tiêu, và ghi nhận hai cờ `truncated` (cắt input vượt `max_len` kẹp `[64..=131_072]`) cùng **`unbound`** (chỉ mang tính thông tin — không bao giờ chặn tác vụ chỉ vì `unbound == true`).
3. **Vô hiệu hóa hiệu chỉnh theo `model_id()` (`CalibrationTable`, `RTE-067`)**: đổi phiên bản model hoặc đổi họ provider sẽ xóa nhiệt độ cũ tất định để không trộn thông số giữa hai bộ phân loại khác nhau.

> **Ghi chú vận hành Linux từ M18:** Trên Linux, luồng worker có thể gặp tràn ngăn xếp **`1.8 MiB`** nếu lưu mảng `OnceLock<T>` cỡ lớn của `LockFreeLog` trực tiếp trên stack. Bản vá upstream chuyển sang `Box<[OnceLock<T>]>` (cấp phát heap) và bọc `Box::pin` cho các chuyển chế độ `EmbeddedGateway`. Ngoài ra, `gap-net` bổ sung `ParsedEndpoint::parse_http_or_https` với TLS fail-closed (`pqc_tls_mode = "hybrid_preferred"`).

### Bản vá gia cố Milestone M20 (GAP v1.5.1): 100% Safe Rust, chặn NaN và lỗi clamp

Bản vá bảo mật **`GAP v1.5.1` (`M20`, commit `8c01842305`)** đóng toàn bộ các lỗ hổng soundness cuối cùng ở tầng định tuyến và suy luận System-1:
1. **Loại bỏ ngoại lệ `unsafe` cuối cùng (`40/40` crate `#![forbid(unsafe_code)]`, `UNS-001..005`)**: Trong `crates/gap-s1/src/candle/mmap.rs`, FFI `mmap`/`munmap` được thay hoàn toàn bằng đọc `std::fs` có giới hạn an toàn (`symlink_metadata`, `O_NOFOLLOW`, kiểm tra `(dev, ino)` trên Unix và `.take(MAX_MMAP_BYTES + 1)`).
2. **Sửa lỗi panic `first >= 65` của `gap-route` (`safe_fetch_limit`)**: Trước M20, `element_count.clamp(first * 8, 512)` gây panic `min > max` khi `first >= 65`! Bản vá kẹp `min_fetch = capped_first.saturating_mul(8).min(512)` trước khi `clamp`; đồng thời `discover` kẹp `limit.clamp(1, 512)` và cộng bão hòa `cursor.saturating_add(...)`.
3. **Chặn fail-open `NaN`/`±inf` (`sanitize_temperature`, `conformal_select_checked`)**: Mọi nhiệt độ không hữu hạn đều rơi về `0.05`, còn tập dự đoán Conformal từ chối fail-closed nếu bất kỳ xác suất hoặc `target_mass` nào là `NaN`, `±inf` hay số âm.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Trong `System1Router::decide`, tại sao khi tính hàm mũ của Softmax ta lại lấy `(s - max_raw) / temperature` thay vì tính trực tiếp `exp(s / temperature)`?

**Phân tích:** Đây là kỹ thuật ổn định số học kinh điển (*Log-Sum-Exp trick*): khi `s / T` lớn (ví dụ > 709 trên `f64`), `exp(s / T)` bị tràn lên `+inf` rồi phép chia `inf / inf` cho ra `NaN` làm hỏng hoàn toàn bộ chọn! Trừ đi `max_raw` khiến số mũ lớn nhất luôn bằng `exp(0.0) = 1.0`, triệt tiêu nguy cơ tràn số mà vẫn bảo toàn nguyên vẹn tỉ lệ phân phối xác suất đầu ra theo tính bất biến dịch chuyển của Softmax.

</details>

---

## Bảng lỗi thường gặp & Cách xử lý

| Triệu chứng / Lỗi (`SchemaError` & Lỗi thiết kế) | Nguyên nhân gốc rễ | Giải pháp chuẩn trong GAP v1.4.0 |
|---|---|---|
| `UnknownField { field }` bị từ chối lúc gọi tool | AI hoặc payload truyền thêm tham số thừa ngoài đặc tả | Từ chối fail-closed tại `SchemaCatalog::validate_args` để chặn parameter pollution |
| KV Prompt Cache hit rate = `0%` ở mỗi lượt gọi | Dùng `HashMap` ngẫu nhiên làm xáo trộn thứ tự danh sách tool | Dùng `BTreeMap` trong `SchemaCatalog` & `SnapshotRegistry` để bất biến thứ tự |
| Agent đang gọi tool thì lỗi thiếu tham số vì vừa deploy bản mới | Sửa trực tiếp schema đang chạy làm lệch dữ liệu giữa chừng | Tạo snapshot thế hệ mới qua `publish()` và giữ `pin(gen_id)` cho phiên đang chạy |
| Tốn `> 4,600` token khám phá dù chỉ có 12 tool cố định | Áp dụng `gap.discover` cho catalog quá nhỏ và ít biến động | Kiểm tra `measure_crossover` (`ADR-017`) và dùng Direct-MCP khi có Prompt Cache |
| Kết quả gộp song song thay đổi theo số worker chạy | Dùng phép toán không kết hợp hoặc fold tuyến tính bị làm tròn | Đóng gói trạng thái thành Monoid kết hợp và gộp bằng `confluent_tree_fold` (`FLOW-013`) |
| System-1 chọn nhầm giữa 2 tool mô tả gần giống nhau | Thiếu kiểm tra biên tách biệt giữa top-1 và top-2 | Áp dụng `min_margin_bps` trong `System1Router::decide` để rút lui về `InsufficientEvidence` |

---

## Bài tập thực hành

### Bài tập 1: Bộ định tuyến `resolve_with_validation` gắn Snapshot và System-1

Viết hàm `route_and_validate(reg: &SnapshotRegistry, router: &System1Router, query: &str, args: &BTreeMap<String, ArgValue>) -> Result<String, String>` sử dụng `System1Router::decide(query)` để chọn thao tác (đảm bảo `output_tokens() == 0`). Nếu chọn được `operation_id`, xác thực tham số trên `reg.active()` qua `SchemaCatalog` tự dựng hoặc kiểm tra trực tiếp trường `required` của `SnapshotRegistry::active().ops` rồi trả về `Ok(operation_id)`. Nếu `InsufficientEvidence` hoặc thiếu trường bắt buộc, trả về `Err(...)` mô tả rõ lý do.

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn route_and_validate(
    reg: &SnapshotRegistry,
    router: &System1Router,
    query: &str,
    args: &BTreeMap<String, ArgValue>,
) -> Result<String, String> {
    let outcome = router.decide(query);
    assert_eq!(outcome.output_tokens(), 0);
    let op_id = match outcome {
        DecisionOutcome::Selected { operation_id, .. } => operation_id,
        DecisionOutcome::InsufficientEvidence { reason, .. } => {
            return Err(format!("fallback_to_planner: {reason}"));
        }
    };

    let snap = reg.active();
    let spec = snap
        .ops
        .get(&op_id)
        .ok_or_else(|| format!("missing op {op_id} in snapshot {}", snap.generation))?;

    for field in &spec.fields {
        match args.get(&field.name) {
            None if field.required => {
                return Err(format!("missing required field '{}'", field.name));
            }
            Some(v) if !v.matches_type(field.field_type) => {
                return Err(format!("type mismatch for '{}'", field.name));
            }
            _ => {}
        }
    }
    Ok(op_id)
}

#[cfg(test)]
mod ex1_tests {
    use super::*;

    #[test]
    fn route_and_validate_checks_snapshot_fields() {
        let cat = demo_catalog();
        let reg = SnapshotRegistry::new(&cat);
        let router = System1Router::new(
            vec![RouteCandidate {
                operation_id: "orders.get_status".into(),
                canonical_phrases: vec!["check order status".into()],
                intent_tags: vec!["order".into()],
            }],
            0.3,
            6_000,
            1_000,
        );

        let mut args = BTreeMap::new();
        assert!(route_and_validate(&reg, &router, "check order status", &args).is_err());

        args.insert("order_id".into(), ArgValue::Str("ORD-99".into()));
        assert_eq!(
            route_and_validate(&reg, &router, "check order status", &args).as_deref(),
            Ok("orders.get_status")
        );
    }
}
```

</details>

### Bài tập 2: Tính trung bình kết hợp bằng `confluent_tree_fold` (`FLOW-013`)

Viết hàm `confluent_mean_latencies_us(samples: &[u64]) -> Option<(u64, u64)>` trả về `(tong_us, so_luong)` thông qua `confluent_tree_fold` sao cho kết quả đồng nhất dù chia thành 1 khối hay nhiều shard ghép lại.

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn confluent_mean_latencies_us(samples: &[u64]) -> Option<(u64, u64)> {
    confluent_tree_fold(
        samples,
        |&lat| (lat, 1u64),
        |a, b| (a.0 + b.0, a.1 + b.1),
    )
    .map(|(acc, _stats)| acc)
}

#[cfg(test)]
mod ex2_tests {
    use super::*;

    #[test]
    fn mean_monoid_is_shard_invariant() {
        let data = vec![120u64, 240, 180, 300, 150, 210, 90];
        let full = confluent_mean_latencies_us(&data).unwrap();
        let left = confluent_mean_latencies_us(&data[..3]).unwrap();
        let right = confluent_mean_latencies_us(&data[3..]).unwrap();
        assert_eq!(full, (left.0 + right.0, left.1 + right.1));
        assert_eq!(full.0 / full.1, 184);
    }
}
```

</details>

### Bài tập 3: Kiểm toán điểm hòa vốn ADR-017 trên catalog động

Viết hàm `recommend_discovery_mode(cat: &SchemaCatalog, prompt_cached: bool) -> &'static str` sử dụng `SnapshotRegistry` và `ProgressiveDirectory::measure_crossover(1, prompt_cached)` để quyết định: trả về `"direct-mcp-cached"` nếu `report.direct_wins_cached_small` đúng, ngược lại trả về `"progressive-gap"`.

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn recommend_discovery_mode(cat: &SchemaCatalog, prompt_cached: bool) -> &'static str {
    let reg = SnapshotRegistry::new(cat);
    let dir = ProgressiveDirectory::from_snapshot(reg.active());
    let report = dir.measure_crossover(1, prompt_cached);
    if report.direct_wins_cached_small {
        "direct-mcp-cached"
    } else {
        "progressive-gap"
    }
}

#[cfg(test)]
mod ex3_tests {
    use super::*;

    #[test]
    fn adr017_mode_recommendation() {
        let small = demo_catalog();
        assert_eq!(recommend_discovery_mode(&small, true), "direct-mcp-cached");
        assert_eq!(recommend_discovery_mode(&small, false), "progressive-gap");

        let mut large = SchemaCatalog::new();
        for i in 0..300 {
            large
                .register(OperationSpec {
                    id: format!("ns.op_{i:04}"),
                    namespace: "ns".into(),
                    kind: CapabilityKind::Query,
                    summary: "synthetic op".into(),
                    tags: vec![],
                    fields: vec![SchemaField::new("id", FieldType::Str, true, false)],
                    estimated_direct_tokens: 200,
                })
                .unwrap();
        }
        assert_eq!(recommend_discovery_mode(&large, true), "progressive-gap");
    }
}
```

</details>

---

## Tài liệu gốc & Đọc thêm

1. `vnknowledge2014/GraphProtocol` (`GAP v1.5.1`, Milestones M17–M20, Apache-2.0) — *Unified Gateway, Progressive Discovery (ADR-017), DataLoader Batching (INV-18), Confluent Tree-Fold (FLOW-013), System-1 Routing (INV-17 / G-S1), NOUL/Conformal & CalibrationTable (ADR-054, RTE-047..051, RTE-067), Safe `gap-s1` & M20 `gap-route` hardening*.
2. GraphQL Foundation — *GraphQL Over HTTP & DataLoader Pattern* (batching và khử trùng lặp khóa trên một tick thực thi).
3. Daniel Kahneman — *Thinking, Fast and Slow*: nền tảng nhận thức cho việc tách biệt định tuyến System-1 tốc độ mili-giây (`output_tokens == 0`) khỏi System-2 lập kế hoạch đắt đỏ.
4. Tiếp theo: [Chương 131: Zero-Trust Agent Governance — Cedar RBAC, Rule-of-Two Taint, SSRF CIDR & Chained Receipts](./chuong_131.md).
