# Chương 133: Đại Dự Án Tích Hợp V — Giao thức Nhị phân GAPB, Cache Hai Tầng & Kênh Bật Tắt Nóng (Capstone V: GAPB Binary Wire, Two-Tier Fast-Path & Hot-Toggle Transports)

> **Capstone V — Tổng hợp trọn vẹn GraphProtocol (`GAP v1.5.1` / Milestones M17–M20, `RUN-106..108`, `CUA-014..015`):** Nếu các chương trước lần lượt dựng đồ thị năng lực + System-1 (Chương 130), hàng rào Zero-Trust (Chương 131) và lõi vòng đệm LMAX Disruptor (Chương 132), thì chương **Capstone V** ghép toàn bộ các lớp đó sau cánh cổng dây nhị phân **`GAPB v1`**, **Two-Tier Fast-Path Cache**, **`0–3` kênh truyền tải bật tắt nóng**, **`Thread-Per-Core` Sharding**, hai chốt tích hợp **M19 (`CUA-014` & `CUA-015`)** và bản vá **M20 (`GAPB_KNOWN_FLAGS_MASK`, `RUN-060`, `GatewayAdmission`)** trong [code/ch133/src/main.rs](./code/ch133/src/main.rs).

## Giới thiệu & Mục tiêu học tập

Sau khi tối ưu bên trong tiến trình bằng Safe-Rust Disruptor, nút thắt cổ chai tiếp theo chuyển ngay ra **biên giới dây mạng (Wire Framing) và bộ phân tích cú pháp (Parser)**:
- Định dạng NDJSON (JSON phân cách xuống dòng) dễ đọc cho con người nhưng đòi hỏi quét chuỗi từng byte để tìm dấu xuống dòng, escape ký tự, giải mã base64 hoặc parse JSON lặp lại trước khi biết request đó thậm chí đã được cache kết quả hay chưa!
- Trong các tác vụ đọc lặp đi lặp lại (*read-heavy agent loops*), việc bỏ qua toàn bộ tầng parse khi trúng hàm băm SHA-256 của khung dây (**Pre-Parse ResponseCache**) mang lại bước nhảy tốc độ hàng chục lần so với đường đi lạnh (*cold path*).

Kiến trúc tổng hợp **`GapGatewayV14`** trong [code/ch133/src/main.rs](./code/ch133/src/main.rs) mô hình hóa chính xác các số đo từ **GraphProtocol Milestone M17**:

| Cơ chế (`ch133`) | Đặc tả chính thức GAP v1.4.0 | Số liệu thực chứng (GAP Benchmark M17) |
|---|---|---|
| `GAPB v1` Wire Frame | Header **10 byte big-endian**: `GAPB` + `ver=1` + `flags` + `u32 len` | Giới hạn chuẩn `DEFAULT_MAX_FRAME_BYTES = 4 MiB` |
| Auto-Negotiation & `PipelinedStreamTracker` | Byte `{` -> NDJSON; `GAPB` -> nhị phân + ghép kênh `stream_id` | **`47,147.3 ops/s`** (`20.1 us` p50, **`2.07x`** vs NDJSON `22,813.5`) |
| Tier-1 `OperationCache` | Cache kế hoạch thao tác đã biên dịch theo `(tenant, gen, op)` | **`3,883.9 ops/s`** (`239.4 us` p50, `1.33x` vs `2,928.2` cold) |
| Tier-2 `ResponseCache` (Pre-Parse) | Hit thẳng SHA-256 khung dây, cô lập `(tenant, role, gen)` | **`102,921.4 ops/s`** (`8.8 us` p50, **`35.15x`** vs cold) |
| `TransportModes` (`0–3`) & `RuntimeProfile` | Bật tắt nóng `0..=3` kênh; chia shard `ThreadPerCore` | `ThreadPerCore 4 shards`: **`23,544.5 ops/s`** (`0` lỗi, `0.29 ms` drain) |

Mục tiêu học tập sau chương này:
- Tự tay mã hóa và giải mã chuẩn xác khung **10-byte big-endian `GAPB v1`** cùng các cờ `0x01` (Batch), `0x02` (Request), `0x04` (Response) kèm kiểm tra biên an toàn chống OOM.
- Nắm vững cơ chế tự động thương lượng ở byte đầu tiên (**`{` NDJSON vs `GAPB` nhị phân**) và ghép kênh bất đồng bộ theo `stream_id`.
- Thiết kế **Two-Tier Fast-Path Cache (`RUN-106..108`)** không bao giờ cache nhầm `Mutation` và không bao giờ rò rỉ dữ liệu giữa hai `(tenant, role, generation)`.
- Hợp nhất trọn vẹn đồ thị Chủ đề 33 trong **`GapGatewayV14`**: từ phân quyền Cedar, tách shard, cache hai tầng đến sổ cái biên lai SHA-256.

---

## 1. Kiến trúc Khung nhị phân GAPB v1 (gap-proto/src/wire.rs)

Mỗi gói tin `GAPB v1` trên Unix Domain Socket (UDS) hoặc TCP luôn mở đầu bằng đúng **10 byte tiêu đề cố định** theo thứ tự byte **big-endian**:

```text
  Offset:   0   1   2   3     4       5      6   7   8   9     10 .. 10+len
          +---+---+---+---+-------+-------+----+---+---+----+--------------------+
  Field:  | G | A | P | B |  ver  | flags | payload_len (BE)|  Payload nhị phân  |
          +---+---+---+---+-------+-------+----+---+---+----+--------------------+
            Magic = *b"GAPB"  = 1   Bitmask    u32 big-endian   <= 4 MiB (Mặc định)
                                     0x01 = BATCH
                                     0x02 = REQUEST
                                     0x04 = RESPONSE
```

Ba nguyên tắc phòng thủ bắt buộc trong `decode_gapb_frame`:
1. **Kiểm tra ma trận cờ (`ConflictingFlags`)**: Một khung hợp lệ phải bật đúng một trong hai cờ `GAPB_FLAG_REQUEST (0x02)` hoặc `GAPB_FLAG_RESPONSE (0x04)`. Nếu vừa bật cả hai (`0x06`) hoặc tắt cả hai (`0x00`), bộ giải mã từ chối ngay tức khắc!
2. **Chặn tràn bộ nhớ trước cấp phát (`DEFAULT_MAX_FRAME_BYTES`)**: Ngay khi đọc 4 byte `payload_len` (còn chưa cấp phát `Vec`), nếu `len > max_frame_bytes` (mặc định `4 * 1024 * 1024` byte = `4 MiB`), hàm trả `WireError::FrameTooLarge` ngay lập tức để chống tấn công cạn RAM từ một header giả mạo `0xFFFF_FFFF`.
3. **Từ chối byte rác dư thừa (`cur.pos != cur.data.len()`)**: Sau khi đọc xong bản ghi bên trong, nếu vẫn còn byte thừa bên trong `payload_len` thì gói tin bị đánh dấu `MalformedPayload` chống kỹ thuật giấu payload (*framing smuggling*).

### Auto-Negotiation & `stream_id` Pipelining trên cùng một Socket

Tại hàm `auto_negotiate_framing(peek: &[u8])`:
- Nếu byte đầu tiên là **`b'{'`**, server nhận diện ngay giao thức **NDJSON** thân thiện cho debug/CLI;
- Nếu 4 byte đầu khớp **`b"GAPB"`**, server chuyển sang đường ống nhị phân **GAPB v1**.
- Nhờ trường **`stream_id: u64`** gắn trong cả `GapWireRequest` lẫn `GapWireResponse`, một kết nối UDS duy nhất có thể bắn liên tiếp `16` yêu cầu gối đầu (*pipelining*, benchmark `uds_gapb_pipelined_16` đạt **`47,147.3 ops/s`**, gấp **`2.07x`** NDJSON tuần tự) hoặc gói trọn vào một `GapWireBatchRequest` (`43,345.8 ops/s`), và `PipelinedStreamTracker` ghép đúng từng phản hồi về yêu cầu gốc bất chấp thứ tự hoàn tất đảo ngược!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Tại sao `decode_gapb_frame` kiểm tra `len > max_frame_bytes` **trước** khi gọi `bytes[GAPB_HEADER_LEN..total]` và tại sao hàm lại trả về cả `(GapWireMessage, usize)` thay vì chỉ trả `GapWireMessage`?

**Phân tích:** Thứ nhất, nếu không giới hạn `max_frame_bytes` trước khi cộng `GAPB_HEADER_LEN + len`, kẻ tấn công gửi 10 byte header có `len = u32::MAX` có thể gây tràn phép cộng trên hệ 32-bit (`wasm32`) hoặc đẩy ứng dụng vào vòng lặp cấp phát `4 GiB` vô ích. Thứ hai, trả về `usize` (`total` byte đã tiêu thụ) cho phép gọi `decode_gapb_frame` liên tiếp trên một buffer dòng chảy chứa nhiều khung nối đuôi nhau (`&stream[n1..]`) mà không cần cấp phát cắt mảng trung gian!

</details>

---

## 2. Two-Tier Fast-Path Cache (RUN-106..108) & Ranh giới Bảo mật

Để chạm ngưỡng hơn một trăm nghìn truy vấn mỗi giây (**`102,921.4 ops/s`** ở `8.8 us` p50 — gấp **`35.15x`** đường đi không cache `2,928.2 ops/s`), `TwoTierFastPathCache` chia việc tăng tốc thành **hai tầng bảo vệ chặt chẽ**:

```text
  Raw GAPB Bytes + Context(tenant_id, role, active_generation)
        |
        v
  [Tầng 2: ResponseCache] Tra khóa (tenant, role, gen, SHA-256(raw_bytes))
        |-- HIT  --> Trả CachedWirePayload ngay lập tức! (8.8 us p50, bỏ qua parse query)
        |-- MISS v
  Giải mã khung + Cedar RBAC (Tenant Isolation + Forbid > Permit)
        |
        v
  [Tầng 1: OperationCache] Tra khóa (tenant, gen, operation_name)
        |-- HIT  --> Tái sử dụng CachedOperationPlan (239.4 us p50)
        |-- MISS --> Cold parse đầy đủ + ghi kết quả (CHỈ cache Query 200 OK!)
```

### Quy tắc sắt bất di bất dịch của Tier-2 Pre-Parse Cache:
1. **Khóa cache bắt buộc bao gồm `(tenant_id, principal_role, generation, wire_sha256)`**: Nếu chỉ băm `raw_bytes` thuần túy, Tenant B gửi cùng một truy vấn đọc sẽ nhận lọt bản ghi riêng của Tenant A, hoặc người dùng vai trò `guest` sẽ ăn ké kết quả có quyền cao của `admin`!
2. **Không bao giờ ghi `Mutation` hay mã lỗi vào `ResponseCache`**: Chú ý trong `put_pre_parse_response`, điều kiện `if is_mutation || payload.status_code != 200 { return false; }` khóa cứng mọi lệnh ghi và phản hồi lỗi tạm thời.
3. **Vô hiệu hóa nguyên tử theo thế hệ (`advance_generation`)**: Ngay khi `SnapshotRegistry` (Chương 130) chuyển lên `gen + 1`, mọi khóa thuộc thế hệ cũ đều tự động miss và bị dọn bằng `invalidate_stale_generations`.

```rust,ignore
// ❌ PHẢN MẪU: Pre-Parse Cache chỉ dùng SHA-256 của byte dây -> Rò rỉ xuyên tenant & role!
fn unsafe_preparse_lookup(cache: &BTreeMap<[u8; 32], Vec<u8>>, wire: &[u8]) -> Option<&Vec<u8>> {
    cache.get(&sha256(wire)) // Tenant B nhận sạch phản hồi bí mật của Tenant A!
}
```

```rust
// ✅ CHUẨN GAP RUN-106..108: Gắn chặt ranh giới (tenant, role, gen) vào khóa băm trước-parse.
pub fn safe_preparse_probe(
    cache: &mut TwoTierFastPathCache,
    tenant: &str,
    role: &str,
    gen_id: u64,
    wire: &[u8],
) -> Option<CachedWirePayload> {
    cache.get_pre_parse_response(tenant, role, gen_id, wire)
}
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Tại sao trong `GapGatewayV14::handle_raw_gapb`, bước kiểm tra `tenant_id.is_empty() || tenant_id != principal_tenant` phải chạy **trước cả** bước tra cứu `cache.get_pre_parse_response(...)`?

**Phân tích:** Kẻ tấn công ở `globex` có thể giả mạo gửi kèm trường header yêu cầu `"tenant_id = acme"` trên kết nối đã xác thực là `"principal_tenant = globex"`. Nếu kiểm tra cache dùng `"tenant_id"` từ request trước khi đối chiếu với danh tính đã xác thực `"principal_tenant"`, nó sẽ nhận được `Tier-2 Hit` của nạn nhân `acme`! Khóa chặt danh tính ngay cửa vào buộc mọi mạo danh bật `403 denied-tenant` trước khi chạm tới bất kỳ tầng cache nào.

</details>

---

## 3. TransportModes (0–3 Hot Toggle) & Thread-Per-Core Sharding

Khác với nhiều Gateway cứng nhắc ép buộc mở toàn bộ cổng HTTP/gRPC khi khởi động, GraphProtocol thiết kế **`TransportModes`** cho phép bật tắt nóng từ **`0` đến tối đa `3`** kênh truyền tải đồng thời (`Http11KeepAlive`, `UdsGapb`, `SharedMemoryRing`, `SseSubscriptions`):
- **`0` kênh bật**: Gateway chạy như thư viện nhúng thuần trong tiến trình (*in-process*, cực hữu dụng trên `wasm32` hoặc bộ kiểm thử nhúng).
- **`1..=3` kênh bật**: Cho phép mở nóng kênh UDS `GAPB` hoặc tắt kênh SSE ngay lúc đang phục vụ (`enable` / `disable`) mà không reset `active_generation` hay mất bộ nhớ đệm! Vượt quá trần `3` kênh đồng thời sẽ bị từ chối rõ ràng để kiểm soát tài nguyên.

Về kiến trúc luồng thực thi (**`RuntimeProfile`**), Milestone M17 cho thấy chế độ **`ThreadPerCore { shards: 4 }`** (mỗi lõi giữ trạng thái riêng, định tuyến cố định theo FNV-1a trên `tenant_id` qua `route_shard`) đạt tới **`23,544.5 ops/s`** (`319.9 us` p50, **`0` yêu cầu thất bại**, xả sạch hàng đợi dừng trong **`0.29 ms`**) trên HTTP/1.1 Keep-Alive mà tránh được hiện tượng nhảy lõi đánh mất L1/L2 cache của `WorkStealing`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Điều gì khiến `RuntimeProfile::ThreadPerCore` định tuyến `tenant_id` qua hàm băm tất định (FNV-1a modulo `shards`) thay vì dùng round-robin ngẫu nhiên?

**Phân tích:** Khi mọi truy vấn của cùng một `tenant_id` luôn đổ vào đúng một shard cố định, bản sao `TwoTierFastPathCache` và hàng đợi của tenant đó nằm yên tại **cùng một lõi CPU (Cache Affinity)** — tối đa hóa hit rate cả trên L1 cache lẫn `ResponseCache`, đồng thời tránh khóa chéo giữa các shard. (Trong hệ thống thực tế có tenant quá lớn gây lệch tải, ta bổ sung thêm phân mảnh theo `(tenant_id, op_name)`).

</details>

---

## 4. Toàn cảnh Chủ đề 33 — Bản đồ Unified GapGatewayV14

Kết thúc phần lõi `GapGatewayV14`, hãy nhìn lại toàn bộ hành trình 5 chương xây dựng hoàn chỉnh hệ thống **GAP v1.5.1** bằng Rust 2024 thuần `std`, `#![forbid(unsafe_code)]` (tiếp nối bằng **Chương 134** cho Semantic-First Computer Use):

```text
  +------------------------------------------------------------------------+
  | CHƯƠNG 133 (CAPSTONE V): GAPB v1 Binary + Two-Tier Cache + Shards      |
  |   10B Big-Endian Header | Auto-Negotiate ({ / GAPB) | 0..3 Transports  |
  +------------------------------------------------------------------------+
       |                                                         ^
       v                                                         | (35.15x)
  +------------------------------------------------------------------------+
  | CHƯƠNG 131: Zero-Trust Defense-in-Depth                                |
  |   Cedar Forbid>Permit>Deny | Tenant INV-04/09 | Spotlighting | Egress  |
  +------------------------------------------------------------------------+
       |                                                         ^
       v                                                         | (125x)
  +------------------------------------------------------------------------+
  | CHƯƠNG 132: Safe-Rust LMAX Disruptor Engine (RUN-100..105)             |
  |   CachePadded<64B> | SPSC/MPSC/SPMC | Diamond 3-Lane WAL | Coalescer   |
  +------------------------------------------------------------------------+
       |                                                         ^
       v                                                         | (651 tok)
  +------------------------------------------------------------------------+
  | CHƯƠNG 130: Unified Capability Graph & System-1 Routing                |
  |   SnapshotRegistry | Progressive Discovery (ADR-017) | DataLoader | S1 |
  +------------------------------------------------------------------------+
```

---

## 5. Tích hợp Computer Use M19 — Bỏ qua Cache & Thứ bậc Ưu tiên (CUA-014, CUA-015)

Trong **GAP v1.5.0 (Milestone M19)**, khi cổng `GapGatewayV14` phục vụ đồng thời cả API có cấu trúc lẫn thao tác trình duyệt/desktop (xem chi tiết tại [Chương 134](./chuong_134.md)), hai ràng buộc bảo vệ phải được áp ngay tại tầng định tuyến và cache:

1. **Loại trừ truy vấn UI sống khỏi `ResponseCache` (`CUA-007`, `CUA-014`)**: Ảnh chụp màn hình hoặc cây trợ năng (`AXTree`) biến đổi liên tục theo từng miligiây — trả về bản cache cũ gây nhấp chuột sai nút hoặc rò rỉ dữ liệu phiên khác! Mọi thao tác được đánh dấu bằng `mark_live_ui_op` hoặc mang tiền tố `browser.` / `computer.` luôn đi qua nhánh **`"live-ui-bypass"`**, từ chối cả đọc lẫn ghi `ResponseCache` (kể cả khi cache bị bơm sẵn bản ghi trùng SHA-256) nhưng vẫn giữ nguyên `active_generation` đang ghim và quyền phủ quyết Cedar `Forbid`.
2. **Thứ bậc ưu tiên thực thi `ExecutionTier` (`CUA-015`)**: Bộ định tuyến `gap-route` luôn ưu tiên đường đi có cấu trúc và tất định nhất trước khi chạm vào GUI:
   `StructuredApi` (API/SQL/gRPC/CLI) `<` `WebMcp` `<` `BrowserAx` `<` `ComputerAx` `<` `ScreenshotFallback`.
   Hàm `select_preferred_tier` chọn ứng cử viên có thứ bậc nhỏ nhất và phá hòa theo tên tăng dần một cách tất định.

### Bản vá gia cố Milestone M20 (GAP v1.5.1): Khung GAPB & Cổng Gateway

Bản vá **`GAP v1.5.1` (`M20`, `c2a0ef7`, `8c01842`)** bổ sung năm chốt an toàn cho tầng giao thức và gateway:
1. **`GAPB_KNOWN_FLAGS_MASK = 0x07`**: `decode_gapb_frame` từ chối mọi bit cờ dự trữ/lạ (`0x08..0xFF`) và khung payload rỗng (`len == 0`).
2. **Số học chống tràn `checked_add`**: kiểm tra biên `GAPB_HEADER_LEN.checked_add(len)` và `self.pos.checked_add(len)` trong `Cursor::read_bytes` chống tràn số trên đích 32-bit/`wasm32`.
3. **`GatewayAdmission`**: giới hạn backpressure `max_inflight` cho yêu cầu đang xử lý đồng thời.
4. **`enforce_max_response_bytes` (`RUN-060`)**: chặn phản hồi vượt trần cấu hình trước khi đóng gói gửi về khách.
5. **Cô lập `snapshot.tenant_id` hai lớp & bắt buộc `Idempotency-Key`**: `check_snapshot_tenant_isolation` đảm bảo `principal_tenant == request_tenant == snapshot_tenant`, còn `validate_mutation_idempotency` chặn mọi đột biến thiếu khóa chống lặp.

---

## Bảng lỗi thường gặp & Cách xử lý

| Triệu chứng / Lỗi (`WireError`, Cache Bug, Sharding) | Nguyên nhân gốc rễ | Giải pháp chuẩn GAP M17 |
|---|---|---|
| `WireError::FrameTooLarge` ngay khi đọc header | Header khai báo độ dài `> DEFAULT_MAX_FRAME_BYTES` (4 MiB) | Từ chối trước khi cấp phát `Vec` để chống DoS OOM |
| `WireError::ConflictingFlags` trên gói tin tự chế | Thiếu cờ hoặc bật đồng thời cả `REQUEST` (`0x02`) và `RESPONSE` (`0x04`) | Chỉ định rõ đúng 1 chiều thông điệp, cộng thêm `0x01` nếu là Batch |
| Người dùng thường nhận dữ liệu cache của `admin` | Khóa Tier-2 thiếu `principal_role` hoặc `tenant_id` trong `RespCacheKey` | Luôn định danh đủ `(tenant, role, generation, wire_sha256)` |
| Giao dịch `Mutation` bị bỏ qua ở lượt gọi thứ 2 | Cho phép ghi kết quả `mutation` vào `ResponseCache` | Cấm tuyệt đối cache mọi `is_mutation == true` hoặc `status != 200` |
| Dữ liệu cũ vẫn trả về sau khi cập nhật `SchemaCatalog` | Quên gọi `invalidate_stale_generations` khi nâng generation | Gắn liền `advance_generation` với bước dọn sạch cả Tier-1 & Tier-2 |

---

## Bài tập thực hành

### Bài tập 1: Bộ giải mã dòng `GAPB v1` nhiều khung liên tiếp (`decode_all_gapb_frames`)

Viết hàm `decode_all_gapb_frames(mut stream: &[u8]) -> Result<Vec<GapWireMessage>, WireError>` lặp tuần tự gọi `decode_gapb_frame(stream, DEFAULT_MAX_FRAME_BYTES)` để giải mã sạch một luồng byte chứa nhiều khung nối đuôi nhau cho đến khi `stream.is_empty()`.

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn decode_all_gapb_frames(mut stream: &[u8]) -> Result<Vec<GapWireMessage>, WireError> {
    let mut out = Vec::new();
    while !stream.is_empty() {
        let (msg, consumed) = decode_gapb_frame(stream, DEFAULT_MAX_FRAME_BYTES)?;
        out.push(msg);
        stream = &stream[consumed..];
    }
    Ok(out)
}

#[cfg(test)]
mod ex1_tests {
    use super::*;

    #[test]
    fn decode_stream_of_three_frames() {
        let mut buf = Vec::new();
        for sid in 1..=3u64 {
            let f = encode_gapb_frame(
                &GapWireMessage::Request(GapWireRequest {
                    stream_id: sid,
                    query: "query{ping}".into(),
                    operation_name: "ping".into(),
                    variables_json: vec![],
                    extensions_json: vec![],
                    idempotency_key: format!("k{sid}"),
                    headers: vec![],
                    media_type: "application/json".into(),
                }),
                DEFAULT_MAX_FRAME_BYTES,
            )
            .unwrap();
            buf.extend_from_slice(&f);
        }
        let msgs = decode_all_gapb_frames(&buf).unwrap();
        assert_eq!(msgs.len(), 3);
    }
}
```

</details>

### Bài tập 2: Thương lượng đa giao thức ở cửa ngõ (`negotiate_and_classify`)

Viết hàm `negotiate_and_classify(wire: &[u8]) -> Result<&'static str, WireError>` sử dụng `auto_negotiate_framing(wire)` để phân loại: trả về `"ndjson"` nếu là JSON text; nếu là `GAPB`, giải mã tiếp header bằng `decode_gapb_frame` để trả về `"gapb-batch-request"`, `"gapb-request"`, `"gapb-batch-response"` hoặc `"gapb-response"`.

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn negotiate_and_classify(wire: &[u8]) -> Result<&'static str, WireError> {
    match auto_negotiate_framing(wire)? {
        WireFramingMode::Ndjson => Ok("ndjson"),
        WireFramingMode::GapbBinaryV1 => {
            let (msg, _) = decode_gapb_frame(wire, DEFAULT_MAX_FRAME_BYTES)?;
            Ok(match msg {
                GapWireMessage::Request(_) => "gapb-request",
                GapWireMessage::Response(_) => "gapb-response",
                GapWireMessage::BatchRequest(_) => "gapb-batch-request",
                GapWireMessage::BatchResponse(_) => "gapb-batch-response",
            })
        }
    }
}

#[cfg(test)]
mod ex2_tests {
    use super::*;

    #[test]
    fn classify_both_transports() {
        assert_eq!(negotiate_and_classify(b"{\"op\":\"ping\"}\n"), Ok("ndjson"));
        let bin = encode_gapb_frame(
            &GapWireMessage::BatchResponse(GapWireBatchResponse {
                batch_id: 1,
                responses: vec![],
            }),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        assert_eq!(negotiate_and_classify(&bin), Ok("gapb-batch-response"));
    }
}
```

</details>

### Bài tập 3: Kiểm toán nâng cấp thế hệ trên `GapGatewayV14` không làm mất quyền

Viết hàm `upgrade_gateway_snapshot(gw: &mut GapGatewayV14, new_gen: u64, role: &str, op: &str, wire: &[u8]) -> bool` bật thế hệ mới qua `gw.advance_generation(new_gen)`, kiểm tra xem Tier-2 cache cũ cho `("acme", role, wire)` có đã bị dọn sạch hay chưa (trả về `true` nếu đúng là đã cache miss sau khi nâng cấp).

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn upgrade_gateway_snapshot(
    gw: &mut GapGatewayV14,
    new_gen: u64,
    role: &str,
    _op: &str,
    wire: &[u8],
) -> bool {
    gw.advance_generation(new_gen);
    gw.cache
        .get_pre_parse_response("acme", role, new_gen, wire)
        .is_none()
}

#[cfg(test)]
mod ex3_tests {
    use super::*;

    #[test]
    fn upgrade_invalidates_tier2_cache() {
        let mut gw = GapGatewayV14::new(1, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("agent", "orders.get", false);
        let wire = encode_gapb_frame(
            &GapWireMessage::Request(GapWireRequest {
                stream_id: 1,
                query: "query { orders }".into(),
                operation_name: "orders.get".into(),
                variables_json: vec![],
                extensions_json: vec![],
                idempotency_key: "1".into(),
                headers: vec![],
                media_type: "application/json".into(),
            }),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let _ = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert!(upgrade_gateway_snapshot(&mut gw, 2, "agent", "orders.get", &wire));
    }
}
```

</details>

---

## Tài liệu gốc & Đọc thêm

1. `vnknowledge2014/GraphProtocol` (`GAP v1.5.1` / Milestones M17–M20, Apache-2.0) — *crates/gap-proto/src/wire.rs (`GAPB`), RUN-106..108 Fast-Path Cache, Thread-Per-Core Sharding, TransportModes, CUA-014/015 & M20 Wire/Gateway Hardening*.
2. IETF RFC 9112 / gRPC Wire Framing Concepts — thiết kế chiều dài khung nhị phân xác định trước và ghép kênh `stream_id` chống Head-of-Line Blocking ở tầng ứng dụng.
3. Quay lại mở đầu Chủ đề 33: [Chương 130: Unified GAP Gateway, Progressive Discovery & System-1 Non-Generative Routing](./chuong_130.md).
4. Tiếp theo (`GAP v1.5.0` / Milestone M19): [Chương 134: Điều khiển Máy tính & Trình duyệt Ngữ nghĩa — W3C WebMCP, RFC 6455 & Panic-Free UI Graph](./chuong_134.md).
