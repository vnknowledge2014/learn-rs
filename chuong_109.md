# Chương 109: Agentic OSINT & Evidence Graph — ReAct Harness, Sáu Nguồn Passive Giả, Provenance & Báo Cáo Tái Lập

> **Phạm vi hợp pháp và giới hạn bắt buộc:** chương này phục vụ học tập phòng thủ và điều tra bề mặt tấn công trong phạm vi được ủy quyền bằng kỹ nghệ tác tử. `MockOSINTAgent` chỉ chạy trên dữ liệu tổng hợp trong bộ nhớ: mọi tên miền đều dùng TLD dành riêng `.example` (RFC 2606), mọi địa chỉ IP đều thuộc dải riêng tư RFC 1918 (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`) và mọi địa chỉ liên hệ đều là role mailbox tổ chức (`security@corp.example`). Crate **không** mở socket, **không** gọi API WHOIS/DNS/CT/GitHub/Wayback thật, **không** thu thập hoặc suy diễn dữ liệu cá nhân (PII), **không** thực hiện active probing và **không** lưu bí mật thật.

## 1. Giới thiệu & Mục tiêu học tập

### 1.1 Từ ban biên tập điều tra tới đồ thị bằng chứng có nguồn

Hãy tưởng tượng một ban biên tập kiểm chứng tin tức điều tra một công ty giả định. Họ có sáu kho lưu trữ công khai độc lập: sổ đăng ký kinh doanh, bản đồ tên miền, sổ nhật ký chứng chỉ, kho mã nguồn công khai, hồ sơ truyền thông chính thức của tổ chức và kho lưu trữ web cũ từ năm trước.

Nếu giao việc này cho một thực tập sinh vội vàng không có kỷ luật:

1. Thực tập sinh có thể gọi điện thẳng vào phòng máy chủ nội bộ thay vì chỉ đọc hồ sơ công khai (vượt ranh giới passive sang active).
2. Thấy hai trang ghi khác nhau — sổ hiện tại ghi văn phòng đã đóng, kho lưu trữ năm ngoái ghi vẫn đang mở — thực tập sinh tự ý xóa dòng cũ đi cho "đẹp báo cáo".
3. Mất điện giữa chừng khi đọc tới kho thứ tư, khởi động lại rồi đọc lại từ đầu và tính gộp thành hai công ty trùng nhau.
4. Viết một câu kết luận ấn tượng trong báo cáo mà không đính kèm trích dẫn hồ sơ nào.

Một **tác tử OSINT an toàn (Agentic OSINT)** phải vận hành như một ban biên tập có sổ kiểm toán: mọi câu hỏi đều có phạm vi ủy quyền, mọi quan sát đều truy ngược tới nguồn gốc, mọi mâu thuẫn được giữ nguyên thay vì tẩy xóa, dừng giữa chừng có thể tiếp tục từ điểm kiểm soát, và bất kỳ phát biểu nào thiếu bằng chứng đều bị từ chối trước khi xuất bản.

```text
Seed Scope (.example + passive-only)
   │
   ▼
ReAct Loop: Observe ─► Decide ─► ToolRegistry (6 nguồn mock) ─► Validate
   │                                                               │
   ├──► Hết budget (max_steps / max_tool_calls) ──► Halt an toàn   │
   ├──► Lỗi tạm thời (TimeoutOnce) ───────────────► Checkpoint     │
   │                                                               ▼
   └──────────────────────────────────────────────► EvidenceGraph (Supports / Contradicts / SameAs)
                                                          │
                                                          ▼
                                                    OsintReport (Fact / Inference / Conflict / Unknown)
```

### Mục tiêu học tập

Sau chương này, bạn có thể:

- Phân biệt ranh giới pháp lý và kỹ thuật giữa thu thập thụ động, active probing và giảm thiểu dữ liệu riêng tư.
- Thiết kế vòng lặp ReAct có phanh ngân sách kép, khử trùng mục tiêu chuẩn hóa và điểm dừng tường minh.
- Xây dựng `ToolRegistry` định kiểu kiểm tra schema vào/ra, allowlist nguồn và mô phỏng lỗi tạm thời để kiểm thử phục hồi.
- Mô hình hóa sáu nguồn thụ động giả (`Whois`, `Dns`, `CtLogs`, `GitHub`, `SocialMetadata`, `Wayback`) thành chuỗi `Observation → Evidence → Entity`.
- Hợp nhất thực thể qua cạnh `SameAs` không nhân đôi bằng chứng và bảo toàn mâu thuẫn qua cạnh `Contradicts`.
- Lưu và phục hồi tiến trình từng `Stage` qua `Checkpoint` gắn SHA-256, bảo đảm đầu ra JSON/Markdown trùng khớp từng byte.
- Phân tách rõ `Fact`, `Inference`, `Conflict` và `Unknown` trong `OsintReport`, tự động chặn `UnsupportedClaim` và `ConflictedFactClaim`.

Tiên quyết nên đọc trước: Chương 25–30 cho cấu trúc dữ liệu/đồ thị, Chương 65 cho DNS/mạng nền tảng và Chương 86–91 cho kỹ nghệ harness tác tử (đặc biệt StateGraph, HITL, Checkpoint/WAL và đánh giá trích dẫn). Crate `ch109` dùng Rust 2024 edition, thuần `std`, `#![forbid(unsafe_code)]`, không thuộc tính `#[allow(dead_code)]`, không có dependency ngoài.

---

## 2. Phạm vi, ranh giới thụ động và giảm thiểu dữ liệu riêng tư

### 2.1 Bốn hàng rào trước khi gọi bất kỳ công cụ nào

Trong kỹ nghệ OSINT có ủy quyền, công cụ mạnh không có nghĩa là được phép truy vấn tùy tiện. `OsintScope` đóng vai trò cổng kiểm tra bắt buộc cho từng `ToolRequest`:

| Rào kiểm tra | Quy tắc trong `ch109` | Lỗi trả về nếu vi phạm |
|---|---|---|
| Định danh đợt kiểm tra | `request.engagement_id == scope.engagement_id` | `OsintError::OutOfScope` |
| Ranh giới thụ động | `request.mode == CollectionMode::Passive` (cấm tuyệt đối `ActiveProbe`) | `OsintError::ActiveProbeProhibited` |
| Phạm vi tên miền & org | Tên miền chuẩn hóa kết thúc `.example` và thuộc `root_domains`; org thuộc `allowed_org_handles` | `OsintError::OutOfScope` / `InvalidDomain` |
| Nguồn được phép | `request.source` nằm trong cả `scope.allowed_sources` và `ToolRegistry` | `OsintError::ToolNotAllowed` |

Ngay cả khi một caller cố sửa cờ `scope.allow_active_probing = true`, hàm `scope.validate()` vẫn từ chối với `ActiveProbeProhibited`. Đây là phòng vệ theo thiết kế (defense-in-depth): mô hình không chứa đường thực thi cho active probing.

### 2.2 Chuẩn hóa định danh, RFC 1918 và cấm PII/Secret thô

Nhiều lỗ hổng trong tác tử thu thập thông tin đến từ việc so sánh chuỗi thô chưa chuẩn hóa hoặc vô tình lưu dữ liệu nhạy cảm:

1. **Tên miền (`normalize_example_domain`)**: chuyển ASCII về chữ thường, cắt tối đa một dấu chấm `.` ở cuối FQDN (`API.CORP.EXAMPLE.` thành `api.corp.example`), từ chối khoảng trắng, chuỗi rỗng, nhãn bắt đầu/kết thúc bằng `-` và từ chối mọi TLD ngoài `.example`.
2. **Địa chỉ IP (`is_rfc1918_ipv4`)**: kiểm tra chính xác bốn octet thập phân (không nhận số 0 đứng đầu kiểu octal như `010.0.0.1`), chỉ chấp nhận `10.0.0.0/8`, `172.16.0.0/12` (`172.16..=172.31`) và `192.168.0.0/16`. Các địa chỉ ranh giới như `172.15.255.255`, `172.32.0.1`, `127.0.0.1` hay `8.8.8.8` đều bị chặn bằng `InvalidRfc1918Ip`.
3. **Giảm thiểu dữ liệu cá nhân (`PersonalDataProhibited`)**: từ chối toàn bộ thuộc tính liên quan tới con người (`person_name`, `full_name`, `phone`, `ssn`, `home_address`, `personal_email`, `employee_name`) và mọi email không nằm trong danh sách role mailbox tổ chức (`security@`, `noc@`, `hostmaster@`, `cert-admin@`, `ops@`, `abuse@`, `postmaster@`) thuộc miền trong scope. Ví dụ `alice.nguyen@corp.example` bị chặn ngay tại lớp kiểm tra bản ghi.
4. **Kiểm soát secret (`RawSecretProhibited`)**: mọi thuộc tính chứa tên nhạy cảm (`secret`, `token`, `api_key`, `password`, `private_key`, `credential`) bắt buộc mang giá trị `SYNTHETIC-REDACTED-NOT-A-SECRET`. Hệ thống cũng quét tiền tố token phổ biến (như khóa API hay header xác thực) trên toàn bộ bản ghi và báo cáo.

### 2.3 Thí nghiệm tự chạy 1: Chuẩn hóa `.example` và biên giới IPv4 RFC 1918 thuần `std`

Đoạn mã độc lập dưới đây tái hiện đúng hai hàng rào chuẩn hóa đầu tiên của `ch109`: cắt đúng một dấu `.` cuối FQDN về chữ thường trong TLD `.example`, và từ chối mọi địa chỉ IPv4 octal (`010.0.0.1`) hay nằm ngoài ba dải riêng tư RFC 1918.

```rust
fn parse_example_domain_demo(raw: &str) -> Result<String, &'static str> {
    if raw.is_empty() || raw.chars().any(char::is_whitespace) {
        return Err("tên miền rỗng hoặc chứa khoảng trắng");
    }
    let lowered = raw.to_ascii_lowercase();
    let stripped = lowered.strip_suffix('.').unwrap_or(&lowered);
    if stripped.ends_with('.') || !stripped.ends_with(".example") || stripped.len() <= 8 {
        return Err("ngoài hậu tố dành riêng .example");
    }
    let labels: Vec<&str> = stripped.split('.').collect();
    if labels.iter().any(|l| {
        l.is_empty()
            || l.starts_with('-')
            || l.ends_with('-')
            || !l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }) {
        return Err("nhãn tên miền không hợp lệ");
    }
    Ok(stripped.to_string())
}

fn is_rfc1918_strict(ip: &str) -> bool {
    let parts: Vec<&str> = ip.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    let mut octets = [0u8; 4];
    for (slot, part) in octets.iter_mut().zip(parts) {
        if part.is_empty()
            || part.len() > 3
            || !part.bytes().all(|b| b.is_ascii_digit())
            || (part.len() > 1 && part.starts_with('0'))
        {
            return false;
        }
        let Ok(v) = part.parse::<u8>() else {
            return false;
        };
        *slot = v;
    }
    let [a, b, _, _] = octets;
    a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168)
}

fn main() {
    assert_eq!(parse_example_domain_demo("API.CORP.EXAMPLE.").unwrap(), "api.corp.example");
    assert!(parse_example_domain_demo("corp.com").is_err());
    assert!(is_rfc1918_strict("172.16.0.1"));
    assert!(!is_rfc1918_strict("172.15.255.255"));
    assert!(!is_rfc1918_strict("010.0.0.1"));
    println!("Scope normalization demo OK");
}
```

---

## 3. Vòng lặp ReAct có phanh và đối chiếu kiến trúc phòng sạch

### 3.1 Sáu bước trong mỗi vòng lặp và cơ chế phanh kép

Vòng lặp ReAct (Reasoning and Acting) trong tác tử tự hành dễ gặp hai lỗi kinh điển: lặp vô hạn khi hai nguồn trỏ qua lại lẫn nhau, hoặc đốt sạch hạn ngạch lời gọi khi mở rộng đồ thị quá sâu. `MockOSINTAgent` đặt ba chốt chặn cứng:

- **Chuẩn hóa khóa vòng lặp (`visited_calls`)**: lưu cặp `(SourceKind, canonical_target)` đã chuẩn hóa. Nếu một nguồn cố đưa lại `API.CORP.EXAMPLE.` sau khi `api.corp.example` đã xử lý, tác tử nhận diện trùng khóa và ghi `AgentAction::SkipVisited` thay vì gọi lại tool.
- **Ngân sách kép (`max_steps`, `max_tool_calls`)**: tách riêng số bước suy luận/kiểm soát (`steps_used`) và số lần thực thi công cụ (`tool_calls_used`). Khi chạm một trong hai ngưỡng trước khi gọi tool tiếp theo, tác tử chuyển ngay sang `StopReason::BudgetExhausted`, ghi nhận các mục tiêu còn dở trong `unknowns` và xuất báo cáo hợp lệ với dữ liệu đã thu được.
- **Chặn target khám phá ngoài scope (`enqueue_discovered`)**: các target do một công cụ phát hiện (ví dụ subdomain trong CT logs hay org handle trong WHOIS) vẫn phải đi qua `canonicalize_target` theo `OsintScope`; mọi tên miền ngoài phạm vi bị bỏ qua ngay ở hàng đợi mở rộng.

### 3.2 Tham khảo kiến trúc clean-room

Thiết kế của `ch109` tiếp thu nguyên lý kiến trúc từ bốn dự án OSINT nguồn mở theo hướng phòng sạch (viết mới hoàn toàn bằng Rust 2024 thuần `std`, không sao chép mã nguồn):

| Dự án tham khảo | Ý tưởng kiến trúc cốt lõi | Áp dụng trong `code/ch109` |
|---|---|---|
| **SYNINT** | Tác tử local-first và đường ống nhiều chặng lưu checkpoint khôi phục được | Mô hình 6 `Stage` tuần tự + `Checkpoint` gắn `input_hash` SHA-256 |
| **SpiderFoot (fork)** | Sổ đăng bạ module định kiểu theo loại dữ liệu vào/ra | Trait `OsintTool` + `ToolRegistry` kiểm tra `ToolTargetKind` và allowlist |
| **argus-os** | Điều phối chuỗi công cụ mở rộng có kiểm soát từ seed ban đầu | `discovered_targets` quay về hàng đợi `pending_targets` sau khi qua `OsintScope` |
| **agentic-osint-agent** | Kết hợp vòng lặp tác tử với đồ thị bằng chứng và báo cáo có trích dẫn | `EvidenceGraph` tách `Fact` / `Inference` / `Conflict` / `Unknown` và `OsintReport::validate` |

### 3.3 Dấu vết trạng thái (`State Trace`) của `MockOSINTAgent::standard()`

Để thấy vòng lặp ReAct vận hành tất định ra sao trên fixture `corp.example`, hãy lần theo diễn tiến thực tế của hàng đợi `pending_targets` (`VecDeque`), tập đã thăm `visited_calls` (`BTreeSet`) và `action_trace` (`26` hành động, `steps_used = 22`, `tool_calls_used = 22`) qua từng giai đoạn:

```text
Stage 1: ScopeValidation
  └─ act[0] ValidateScope
       • chuẩn hóa seed -> pending_targets = [(Domain, "corp.example")], seeds_remaining = 1

Stage 2: SeedCollection (xử lý target hạt giống đầu tiên)
  └─ pop/front (Domain, "corp.example"), planned_sources_for(Domain) = [Whois, Dns, CtLogs, Wayback]
       • act[1] Whois(corp.example)   -> phát hiện (OrgHandle, "corp-example-labs") -> enqueue
       • act[2] Dns(corp.example)     -> phát hiện api.corp.example, mail.corp.example -> enqueue
       • act[3] CtLogs(corp.example)  -> phát hiện api (đã pending -> bỏ qua!), portal, staging-old -> enqueue
       • act[4] Wayback(corp.example) -> không phát hiện target mới
       • pop_front("corp.example"), seeds_remaining: 1 -> 0 -> đóng SeedCollection, chuyển sang PassiveExpansion

Stage 3: PassiveExpansion (rút lần lượt theo thứ tự FIFO trong pending_targets)
  ├─ (OrgHandle, "corp-example-labs") -> planned_sources = [GitHub, SocialMetadata]
  │    • act[5] GitHub("corp-example-labs")         -> tạo alias_of("org:corp-example"), tái phát hiện api (đã pending -> skip)
  │    • act[6] SocialMetadata("corp-example-labs") -> xác nhận chéo official_domain = corp.example
  ├─ (Domain, "api.corp.example")         -> act[7..10]  (4 nguồn Domain)
  ├─ (Domain, "mail.corp.example")        -> act[11..14] (4 nguồn Domain)
  ├─ (Domain, "portal.corp.example")      -> act[15..18] (4 nguồn Domain)
  └─ (Domain, "staging-old.corp.example") -> act[19..22] (4 nguồn Domain; Wayback phát sinh mâu thuẫn với Dns)

Stage 4..6: Kết thúc vòng lặp
  ├─ act[23] ResolveEntities -> hợp nhất SameAs (org:corp-example-labs -> org:corp-example), dựng cạnh Supports
  ├─ act[24] VerifyGraph     -> graph.validate() (6 sources, 16 entities, 34 observations, 34 evidence, 22 edges)
  └─ act[25] BuildReport     -> OsintReport::validate() (28 facts, 2 inferences, 2 conflicts, 4 unknowns)
```

Nhờ `enqueue_discovered` sắp xếp và khử trùng bằng `sort()` + `dedup()` trước khi kiểm tra `already_pending` và `all_visited`, thứ tự duyệt hàng đợi không bao giờ phụ thuộc vào thứ tự trả về ngẫu nhiên hay hash table. Nếu cùng một miền xuất hiện lại dưới dạng `"API.CORP.EXAMPLE."`, hàm `canonicalize_target` đưa về `"api.corp.example"` nên toàn bộ chi nhánh mở rộng trùng lặp đều bị chặn trước khi tiêu tốn ngân sách gọi công cụ.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét ba tình huống khi vận hành cổng `OsintScope` và vòng lặp ReAct trong `ch109`:
1. Một người dùng sửa cấu hình `scope.allow_active_probing = true` hoặc gửi bản ghi có `a_record = "010.0.0.1"` và `role_contact = "alice.nguyen@corp.example"`. Hệ thống xử lý từng mục như thế nào?
2. Nếu khởi tạo `MockOSINTAgent::standard().with_budget(0, 32)` và chèn sẵn `(SourceKind::Whois, "corp.example")` vào `visited_calls`, vòng lặp sẽ ghi `AgentAction::SkipVisited` hay dừng ngay ở ngưỡng `BudgetExhausted`? Vì sao cần tách hai bộ đếm `steps_used` và `tool_calls_used`?
3. Nếu `MockWhoisTool` trả về một `discovered_targets` trỏ tới `"partner.example"` hoặc `"evil-outside.com"`, điều gì xảy ra ở bước mở rộng hàng đợi?

- **Phân tích**:
  1. Cờ `allow_active_probing = true` vẫn bị `OsintScope::validate()` chặn ngay với `Err(OsintError::ActiveProbeProhibited)` vì nhánh active probing không được phép tồn tại trong mô hình. Chuỗi `"010.0.0.1"` có số `0` đứng đầu (độ dài > 1) nên `is_rfc1918_ipv4` trả `false` (`InvalidRfc1918Ip`), còn `"alice.nguyen@corp.example"` không nằm trong `ALLOWED_ROLE_LOCAL_PARTS` nên bị `validate_role_contact` từ chối bằng `PersonalDataProhibited`.
  2. Vòng lặp kiểm tra điều kiện `self.state.steps_used >= self.max_steps || self.state.tool_calls_used >= self.max_tool_calls` **trước** khi kiểm tra `visited_calls.contains(...)`. Do `max_steps == 0`, agent lập tức chuyển sang `StopReason::BudgetExhausted` với `steps_used == 0` mà không chạy cả bước `SkipVisited`. Việc tách `steps_used` khỏi `tool_calls_used` ngăn kịch bản hai mục tiêu lặp lại `SkipVisited` khiến tác tử quay vòng vô tận mà vẫn chưa chạm `max_tool_calls`.
  3. Trong `enqueue_discovered`, hàm `self.canonicalize_target(tk, &raw)` gọi `scope.validate_domain(...)`. Vì `"partner.example"` và `"evil-outside.com"` không nằm dưới `root_domains` (`corp.example`), lệnh trả `Err` và bị `let Ok(canon) = ... else { continue; }` loại bỏ ngay trước khi vào `pending_targets`, nên số lần gọi công cụ lên các miền ngoài phạm vi luôn bằng `0`.
</details>

---

## 4. ToolRegistry định kiểu và sáu nguồn thụ động giả

### 4.1 Hợp đồng `OsintTool` và kiểm tra schema

Thay vì truyền chuỗi lệnh tự do vào shell hay phân tích HTML không định kiểu, mỗi nguồn là một kiểu triển khai trait `OsintTool`:

- `source_kind() -> SourceKind`: định danh nguồn duy nhất.
- `expected_target_kind() -> ToolTargetKind`: phân tách rạch ròi `Domain` với `OrgHandle` để tránh truyền nhầm tên miền vào tool chỉ nhận handle tổ chức (`SchemaMismatch`).
- `query(&mut self, request: &ToolRequest) -> Result<Vec<RawFindingRecord>, OsintError>`: trả về tập bản ghi đã chuẩn bị sẵn của fixture.

Ngay sau `tool.query(...)`, `ToolRegistry::execute` kiểm chứng từng `RawFindingRecord`: không rỗng, timestamp đúng chuẩn ISO 8601 UTC (`YYYY-MM-DDTHH:MM:SSZ`), `weight_milli <= 1000`, hợp lệ theo RFC 1918/RFC 2606/PII/secret, rồi mới đóng gói thành `ToolResult` kèm `raw_digest` SHA-256. Registry đồng thời theo dõi `invocation_count(source, target)` và cho phép tiêm ba loại lỗi giả qua `SimulatedFault`:

- `TimeoutOnce`: lỗi tạm thời tự biến mất sau một lần kích hoạt, dùng để kiểm chứng `Checkpoint`/`resume`.
- `SourceUnavailable`: lỗi bền bỉ cho tới khi `clear_fault` được gọi.
- `MalformedPayload`: giả lập nguồn trả dữ liệu hỏng để kiểm tra xử lý lỗi.

### 4.2 Đặc tả sáu nguồn thụ động trong `ToolRegistry::standard()`

| Nguồn (`SourceKind`) | `ToolTargetKind` | Vai trò trong fixture `corp.example` | Dữ liệu kiểm chứng trọng điểm |
|---|---|---|---|
| `Whois` | `Domain` | Đăng ký tên miền gốc & tổ chức | Tạo `org:corp-example`, `role:security@corp.example`, phát hiện handle `corp-example-labs` |
| `Dns` | `Domain` | Bản ghi A/MX/CNAME (IP RFC 1918) tại `2026-01-01T00:00:00Z` | `api.corp.example` và `portal.corp.example` cùng về `10.20.30.15`; `staging-old.corp.example` ghi `10.20.30.20` (`decommissioned`) |
| `CtLogs` | `Domain` | Sổ nhật ký chứng chỉ tổng hợp (SAN & trạng thái) | Phát hiện `api`, `portal`, `staging-old`; chứng chỉ `staging-old.corp.example-2025` đang `expired-unrevoked` |
| `GitHub` | `OrgHandle` | Tổ chức & kho mã công khai `corp-example-labs` | Đánh dấu `alias_of("org:corp-example")` cho `SameAs`; `config_secret` mang nhãn `SYNTHETIC-REDACTED-NOT-A-SECRET` |
| `SocialMetadata` | `OrgHandle` | Hồ sơ tổ chức công khai (không có dữ liệu cá nhân) | Xác nhận chéo `official_domain = corp.example` giúp tăng `Confidence` đa nguồn |
| `Wayback` | `Domain` | Ảnh chụp lịch sử tại `2025-06-15T00:00:00Z` | `staging-old.corp.example` ghi `a_record = 10.20.30.99`, `deployment_state = active` — tạo mâu thuẫn có chủ đích với `Dns` |

### 4.3 Đường ống xác thực tám bước trong `ToolRegistry::execute`

Mọi lượt gọi công cụ từ `MockOSINTAgent` hay từ test bên ngoài đều phải đi qua cổng kiểm soát thống nhất `ToolRegistry::execute(&mut self, scope, request, call_id)` theo đúng tám bước tuần tự:

1. **Xác thực phạm vi & chuẩn hóa đầu vào**: gọi `scope.validate_request(request)` để kiểm tra `engagement_id`, chặn `ActiveProbe`, xác nhận nguồn nằm trong `scope.allowed_sources` và chuẩn hóa `target` (`Domain` hoặc `OrgHandle`).
2. **Kiểm tra allowlist tại Registry**: kiểm tra `self.allowed_sources.contains(&request.source)` để hỗ trợ bật/tắt nguồn động lúc chạy (`disallow_source`).
3. **Khớp kiểu đầu vào (`SchemaMismatch`)**: lấy `expected_target_kind()` từ trait `OsintTool`; nếu truyền nhầm `Domain` cho `GitHub` (`OrgHandle`), từ chối ngay trước khi chạm vào dữ liệu nguồn.
4. **Ghi nhận bộ đếm gọi (`invocations`) trước khi mô phỏng lỗi**: tăng `self.invocations[(source, canonical_target)] += 1` ngay trước nhánh `SimulatedFault`, nhờ đó bộ kiểm thử `checkpoint_and_resume` chứng minh chính xác công cụ bị `TimeoutOnce` đã thử `1` lần trước lỗi và chạy lại ở lần thứ `2` sau khi phục hồi.
5. **Kích hoạt lỗi mô phỏng (nếu có)**: `TimeoutOnce` tự gỡ mình khỏi `faults` rồi trả `SimulatedFaultTriggered`; `SourceUnavailable` giữ lỗi bền bỉ cho tới khi `clear_fault`; `MalformedPayload` trả `MalformedResult`.
6. **Cô lập đầu vào đã chuẩn hóa**: tạo `normalized_req` với `target: canonical_target.clone()` để bản thân mỗi `OsintTool::query` chỉ làm việc trên khóa chuẩn hóa, tránh lặp lại lỗi phân biệt hoa thường hay dấu chấm cuối FQDN.
7. **Kiểm chứng từng `RawFindingRecord`**: chạy `validate_raw_record(scope, rec)` để rà đồng bộ ISO 8601 UTC, giới hạn `weight_milli <= 1000`, `EntityId` khớp `canonical_name`, IPv4 RFC 1918, miền `.example`, cấm PII và cấm secret thô.
8. **Đóng dấu `raw_digest` SHA-256**: tính `compute_result_digest` theo thứ tự cố định của mọi trường trong `ToolResult`, tạo dấu vân tay bất biến dùng cho kiểm tra lũy đẳng khi nạp đồ thị và xác thực `Checkpoint`.

---

## 5. Phân giải thực thể: chuẩn hóa, hợp nhất `SameAs` và bảo toàn mâu thuẫn

### 5.1 Quy tắc hợp nhất không mất bằng chứng

Trong thực tế, cùng một tổ chức thường xuất hiện dưới nhiều tên gọi khác nhau: hồ sơ đăng ký ghi `org:corp-example`, còn kho mã nguồn ghi `org:corp-example-labs`. `MockGitHubTool` gắn `alias_of = Some("org:corp-example")`, làm `EvidenceGraph::ingest_result` sinh cạnh `EdgeKind::SameAs`.

Khi chạy `merge_same_as_entities()`:

1. Kiểm tra hai thực thể phải có **cùng `EntityKind`**. Cố gộp một `Domain` vào `Organization` bị chặn ngay bằng `OsintError::AliasMismatch`.
2. Di chuyển thuộc tính và `evidence_ids` từ thực thể phụ sang thực thể chính thông qua `BTreeSet` (không nhân đôi ID bằng chứng), lưu bí danh cũ vào `entity.aliases` và `merged_aliases`.
3. Giữ nguyên cạnh `SameAs` trong đồ thị làm dấu vết kiểm toán; mọi truy vấn `resolve_entity_id` sau này đều tự động quy về thực thể chính.
4. Nếu hai thực thể cùng tên thuộc tính nhưng mang giá trị khác nhau, hàm hợp nhất chuyển thuộc tính đó sang `Conflicted` và sinh cạnh `Contradicts` thay vì ghi đè.

### 5.2 Giữ nguyên mâu thuẫn giữa `Dns` (2026) và `Wayback` (2025)

```text
domain:staging-old.corp.example
  ├─ Dns     (2026-01-01T00:00:00Z): a_record=10.20.30.20, deployment_state=decommissioned
  └─ Wayback (2025-06-15T00:00:00Z): a_record=10.20.30.99, deployment_state=active
        │
        ▼
  ResolutionStatus::Conflicted
   • resolved_value = None
   • giữ nguyên cả 2 AttributeObservation + evidence_ids
   • sinh EdgeKind::Contradicts
   • Confidence giảm xuống mức thấp (<= 450 milli)
```

Một hệ thống ngây thơ thường giữ giá trị mới nhất hoặc giữ giá trị đầu tiên rồi vứt phần còn lại. Cách làm đó che mất dấu vết hạ tầng cũ (thay đổi IP từ `10.20.30.99` sang `10.20.30.20`) và có thể khiến nhóm phòng thủ bỏ sót dịch vụ chưa thu hồi hoàn toàn. Khi gặp ≥ 2 giá trị khác nhau cho cùng một thuộc tính, `AttributeResolution` chuyển `status` sang `Conflicted`, đặt `resolved_value = None` và ghi lý do chi tiết trong `Confidence.rationale`.

### 5.3 Hàng đợi `pending_aliases` và khử trùng `ObsDedupKey` khi gộp `SameAs`

Trong thực tế thu thập đa luồng hoặc khi seed ban đầu là một handle tổ chức (`corp-example-labs`) chạy trước tên miền gốc (`corp.example`), thực thể bí danh `org:corp-example-labs` có thể được nạp vào `EvidenceGraph` **trước** khi thực thể chính `org:corp-example` xuất hiện. Xử lý ngây thơ bằng `unwrap()` hoặc bỏ qua cạnh `SameAs` sẽ làm đứt gãy dấu vết đồng nhất thực thể. `EvidenceGraph` giải quyết tình huống này bằng hai cơ chế phối hợp:

1. **Thăng cấp chậm qua `pending_aliases`**: khi `ingest_result` gặp `rec.alias_of = Some(primary_raw)` mà `primary_raw` chưa có trong `entities`, hàm lưu cặp `(from_raw, resolved_primary) -> (from_kind, BTreeSet<ev_id>)` vào `pending_aliases`. Nếu phiên dừng sớm trước khi thực thể chính xuất hiện, `build_report` ghi nhận một `UnknownGap` với chủ đề `"unresolved_alias_target"`. Ngay khi `org:corp-example` được nạp ở lượt sau, `ingest_result` kiểm tra `ready_pending`, xác minh lại `from_kind == rec.entity_kind` rồi thăng cấp tự động thành cạnh `EdgeKind::SameAs`.
2. **Khử trùng quan sát cùng nguồn giữa các bí danh (`ObsDedupKey`)**: khi `merge_same_as_entities()` gộp `org:corp-example-labs` vào `org:corp-example`, có thể *cùng một nguồn* (ví dụ `src:whois`) đã từng phát hiện cùng bộ 4 khóa `(source_id, attribute, value, observed_at)` trên cả hai tên gọi trước khi gộp. Nếu chỉ nối hai danh sách `candidates`, một nguồn duy nhất sẽ vô tình được tính thành hai phiếu đồng thuận giả tạo! Vì vậy hàm dựng khóa `ObsDedupKey = (source_id, attribute, value, observed_at)`, ưu tiên giữ bản ghi gốc của `primary_id`, lập ánh xạ `ev_remap` từ `dup_ev -> canon_ev`, rồi dùng `std::mem::take(&mut res.candidates)` để khử trùng lặp và cập nhật lại `evidence_ids` trên thực thể, trên `edges` và trên `pending_aliases` trước khi xóa hoàn toàn `dup_ev`/`dup_obs`.

Sau khi hoàn tất mọi bước gộp, `merge_same_as_entities()` gọi `self.build_support_edges()` để nối các thuộc tính tham chiếu chéo (`official_domain`, `san_domain`, `a_record`, `cname_target`, `mx_record`, `role_contact`, `hosted_domain`, `referenced_domain`) thành các cạnh `EdgeKind::Supports` giữa các thực thể đã chuẩn hóa trong đồ thị.

---

## 6. `EvidenceGraph` & `Confidence`: truy vết `Fact → Evidence → Observation → Source`

### 6.1 Biểu diễn `Confidence` tất định bằng phần nghìn (`u16`)

Thay vì lưu trực tiếp `f64` trong các cấu trúc cần so sánh bằng/sắp xếp (dễ gặp sai số biểu diễn dấu phẩy động hoặc `NaN`), `Confidence` lưu trường nội bộ `milli: u16` trong khoảng `0..=1000` kèm trường bắt buộc `rationale: String` không rỗng.

- `Confidence::new(score, rationale)` kiểm tra `score.is_finite()` và `(0.0..=1.0).contains(&score)`.
- Một nguồn đơn lẻ xác nhận giá trị cho độ tin cậy giới hạn tối đa `900` milli (`0.900`).
- Khi ≥ 2 `SourceKind` độc lập cùng đồng thuận một giá trị (ví dụ `Whois`, `GitHub` và `SocialMetadata` cùng trỏ `official_domain = corp.example`), điểm tin cậy tăng thêm phần thưởng đồng thuận nhưng luôn chặn trần tại `980` milli (`0.980`), không bao giờ tự gán `1.000` tuyệt đối cho dữ liệu OSINT.

### 6.2 Ba loại cạnh và bất biến khóa ngoại

`EvidenceGraph` kiểm chứng cấu trúc dữ liệu qua `graph.validate()`:

- Mọi `Evidence` phải trỏ tới `Observation` tồn tại và `SourceRecord` khớp `SourceKind`.
- Mọi `Observation` phải trỏ tới một thực thể hợp lệ (trực tiếp hoặc qua `merged_aliases`) và thực thể đó phải chứa `Evidence.id` tương ứng; không được tồn tại hai quan sát trùng bộ khóa `(source_id, resolved_entity_id, attribute, value, observed_at)`.
- Mọi `GraphEdge` (`Supports`, `Contradicts`, `SameAs`) phải có ít nhất một `evidence_id` tồn tại trong đồ thị và hai đầu mút đều hợp lệ.
- Mọi thuộc tính có nhiều hơn một giá trị ứng viên khác nhau bắt buộc ở trạng thái `Conflicted` và phải có cạnh `Contradicts` đi kèm.

### 6.3 Công thức `Confidence` phần nghìn, nạp nguyên tử & thí nghiệm tự chạy 2

Hàm `AttributeResolution::recompute()` quy đổi độ tin cậy tất định bằng số nguyên `u16` (`0..=1000`) dựa trên số giá trị ứng viên phân biệt $k = \lvert \text{distinct\_values} \rvert$ và số nguồn độc lập $s = \lvert \text{distinct\_sources} \rvert$:

$$
\text{milli} = \begin{cases}
0 & \text{nếu } k = 0 \\
\min(\max_i w_i,\, 900) & \text{nếu } k = 1 \text{ và } s = 1 \\
\min(\max_i w_i + 80,\, 980) & \text{nếu } k = 1 \text{ và } s \ge 2 \\
\min\bigl(\lfloor 1000 / k \rfloor - 150,\, 450\bigr) & \text{nếu } k \ge 2 \text{ (trạng thái } \texttt{Conflicted}\text{)}
\end{cases}
$$

Trong fixture chuẩn `corp.example`:

- Thuộc tính `official_domain` trên `org:corp-example` nhận đồng thuận từ `Whois` ($w = 900$), `GitHub` ($w = 860$, sau hợp nhất `SameAs`) và `SocialMetadata` ($w = 850$): vì $k = 1, s = 3$, ta thu được $\min(900 + 80,\, 980) = 980$ milli (`0.980`).
- Thuộc tính `a_record` và `deployment_state` trên `domain:staging-old.corp.example` nhận $k = 2$ giá trị trái chiều từ `Dns` và `Wayback`: $\min(1000 / 2 - 150,\, 450) = 350$ milli (`0.350`), `resolved_value = None`.

Ở tầng cập nhật đồ thị, `EvidenceGraph::ingest_result` giải quyết bẫy lỗi giữa lô (*mid-batch atomicity*) bằng cách dựng bản sao tạm `let mut staged = self.clone();`, kiểm chứng `raw_digest`, `call_id` (trả `Ok(())` và tăng `duplicate_ingest_skips` nếu trùng nguyên vẹn, hoặc `DuplicateSource` nếu trùng `call_id` nhưng sai `raw_digest`), nạp toàn bộ `records` vào `staged`, và chỉ ghi `*self = staged;` ở dòng cuối sau khi mọi ràng buộc đều hợp lệ. Nhờ đó, nếu bản ghi thứ hai trong một `ToolResult` gây lỗi `AliasMismatch` hay PII, bản ghi thứ nhất cũng không bị rò rỉ vào đồ thị gốc.

#### Thí nghiệm tự chạy 2: Tính toán `Confidence` phần nghìn và tổng hợp tất định với `BTreeMap`

```rust
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
enum MiniStatus {
    Confirmed,
    Conflicted,
}

fn compute_resolution(observations: &[(&str, &str, u16)]) -> (MiniStatus, Option<String>, u16) {
    let values: BTreeSet<&str> = observations.iter().map(|(_, v, _)| *v).collect();
    let sources: BTreeSet<&str> = observations.iter().map(|(s, _, _)| *s).collect();
    if values.len() == 1 {
        let max_w = observations.iter().map(|(_, _, w)| *w).max().unwrap_or(500);
        let milli = if sources.len() >= 2 {
            max_w.saturating_add(80).min(980)
        } else {
            max_w.min(900)
        };
        let val = (*values.iter().next().unwrap()).to_string();
        (MiniStatus::Confirmed, Some(val), milli)
    } else {
        let milli = (1000u16 / values.len() as u16)
            .saturating_sub(150)
            .min(450);
        (MiniStatus::Conflicted, None, milli)
    }
}

fn main() {
    let mut attrs = BTreeMap::new();
    let official = compute_resolution(&[
        ("whois", "corp.example", 900),
        ("github", "corp.example", 860),
        ("social_metadata", "corp.example", 850),
    ]);
    let staging_ip = compute_resolution(&[
        ("dns", "10.20.30.20", 850),
        ("wayback", "10.20.30.99", 650),
    ]);
    attrs.insert("official_domain", official);
    attrs.insert("staging_a_record", staging_ip);

    assert_eq!(
        attrs["official_domain"],
        (MiniStatus::Confirmed, Some("corp.example".to_string()), 980)
    );
    assert_eq!(
        attrs["staging_a_record"],
        (MiniStatus::Conflicted, None, 350)
    );
    let keys: Vec<&str> = attrs.keys().copied().collect();
    assert_eq!(keys, vec!["official_domain", "staging_a_record"]);
    println!("Confidence & BTreeMap resolution OK: {:?}", attrs);
}
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba kịch bản sau trên `EvidenceGraph`:
1. Một `ToolResult` gồm hai bản ghi: bản ghi 0 hợp lệ cho `domain:sub.corp.example`, bản ghi 1 đặt `entity_id = "org:corp-example"` nhưng khai báo `entity_kind = EntityKind::Domain` (xung đột kiểu). Điều gì xảy ra với `domain:sub.corp.example` trong đồ thị sau khi `ingest_result` trả `Err`?
2. Dùng công thức của `AttributeResolution::recompute()`, tính `milli` cho: (a) thuộc tính `official_domain` nhận đồng thuận từ `Whois` ($w=900$), `GitHub` ($w=860$), `SocialMetadata` ($w=850$); (b) thuộc tính `a_record` trên `staging-old.corp.example` nhận $2$ giá trị khác nhau từ `Dns` và `Wayback`.
3. Nếu kết quả từ `MockGitHubTool` (`org:corp-example-labs` mang `alias_of = "org:corp-example"`) được nạp vào `EvidenceGraph` **trước** khi kết quả `MockWhoisTool` (tạo `org:corp-example`) xuất hiện, trạng thái nào lưu thông tin chờ và cạnh `SameAs` hình thành ở thời điểm nào?

- **Phân tích**:
  1. Do `ingest_result` thao tác hoàn toàn trên bản sao `let mut staged = self.clone();`, lỗi `AliasMismatch` ở bản ghi 1 làm hàm trả về `Err` ngay trước dòng `*self = staged;`. Vì vậy `domain:sub.corp.example` **không hề tồn tại** trong `self` (`assert_eq!(graph, before)`), giữ nguyên tính nguyên tử cho toàn bộ lô.
  2. (a) Vì $k = 1$ giá trị duy nhất (`"corp.example"`) và $s = 3 \ge 2$ nguồn độc lập, $\text{milli} = \min(900 + 80,\, 980) = 980$ (`0.980`). (b) Vì $k = 2$ giá trị khác nhau, $\text{milli} = \min(\lfloor 1000 / 2 \rfloor - 150,\, 450) = 350$ (`0.350`), kèm `status = ResolutionStatus::Conflicted` và `resolved_value = None`.
  3. Lúc mới nạp `GitHub`, `org:corp-example` chưa có trong `entities`, nên `register_alias` ghi cặp `(org:corp-example-labs, org:corp-example)` vào `pending_aliases` (và chưa sinh cạnh `SameAs`). Nếu dừng sớm ở đó, `build_report` báo `UnknownGap` chủ đề `unresolved_alias_target`. Khi `Whois` nạp `org:corp-example` ở lượt kế tiếp, `ingest_result` dò `ready_pending` và thăng cấp cặp chờ này thành cạnh `EdgeKind::SameAs` ngay lập tức.
</details>

---

## 7. Đường ống theo giai đoạn và khôi phục bằng `Checkpoint`

```text
Stage 1: ScopeValidation  ──► Stage 2: SeedCollection  ──► Stage 3: PassiveExpansion
                                                                   │
Stage 6: ReportGeneration ◄── Stage 5: GraphVerification ◄── Stage 4: EntityResolution
```

Mỗi `Checkpoint` lưu trạng thái ở ranh giới sạch ngay trước khi thực thi công cụ tiếp theo, bao gồm:

- `version`: bằng `CHECKPOINT_VERSION` (`1`).
- `engagement_id`: khóa phạm vi đợt kiểm tra.
- `input_hash`: băm SHA-256 của cấu hình `OsintScope`, `seed_targets`, `max_steps` và `max_tool_calls`.
- `stage_statuses`: bản đồ `BTreeMap<Stage, StageStatus>` (`Pending`, `InProgress`, `Completed`, `Halted`).
- `state`: `AgentState` lưu `seeds_remaining`, `pending_targets`, `visited_calls`, `steps_used`, `tool_calls_used`, `action_trace`.
- `completed_calls`: các `ToolResult` đã hoàn tất kèm `raw_digest` SHA-256.
- `graph`: bản sao `EvidenceGraph` tại thời điểm checkpoint.

Khi gọi `agent.resume(&checkpoint)`:

1. Xác thực `version`, `engagement_id`, `input_hash` khớp cấu hình hiện tại (nếu đổi scope hoặc budget giữa chừng, `resume` từ chối bằng `InvalidCheckpoint`).
2. Tính lại SHA-256 cho từng `ToolResult` trong `completed_calls`, kiểm tra lại từng bản ghi bằng `validate_raw_record` và gọi `checkpoint.graph.validate()`.
3. Bỏ qua mọi `(source, target)` đã nằm trong `completed_calls`: công cụ đã chạy thành công ở lần trước **không bao giờ** được gọi lại (`invocation_count` giữ nguyên) và không nạp lại vào đồ thị (`duplicate_ingest_skips == 0`).
4. Tiếp tục thực thi phần còn lại theo đúng thứ tự tất định, cho ra chuỗi `render_json()` và `render_markdown()` khớp từng byte với lượt chạy thông suốt từ đầu.

### 7.1 Ảnh chụp `pre_call_cp` và tám hàng rào chống giả mạo trong `resume()`

Một chi tiết quyết định tính đúng đắn khi phục hồi sự cố trong `drive_pipeline()` là vị trí chụp `Checkpoint`: ngay trước khi gọi `self.registry.execute(&self.scope, &req, &call_id)`, động cơ lưu `let pre_call_cp = self.snapshot_checkpoint(&input_hash);`. Nếu `execute` trả về `Err(SimulatedFaultTriggered)`, nhánh lỗi ghi `self.last_checkpoint = Some(pre_call_cp);`, đặt `stop_reason = Some(StopReason::SourceFailure)` và đánh dấu `StageStatus::Halted`. Nhờ chụp ảnh **trước** lời gọi lỗi thay vì sau khi một phần biến đếm thay đổi, checkpoint không bao giờ ghi nhầm mục tiêu vừa lỗi vào `visited_calls` hay `completed_calls`.

Khi chuyển sang một tiến trình mới (`recovered.resume(&cp)`), `resume()` kiểm tra tuần tự tám bất biến trước khi nhận trạng thái vào `self`:

1. **Khớp phiên bản và phạm vi**: `checkpoint.version == CHECKPOINT_VERSION` (`1`) và `checkpoint.engagement_id == self.scope.engagement_id`.
2. **Toàn vẹn cấu hình (`input_hash`)**: tính lại SHA-256 trên scope hiện tại, `seed_targets`, `max_steps`, `max_tool_calls`; mọi sai lệch cấu hình giữa hai lần chạy đều trả `InvalidCheckpoint`.
3. **Tính hợp lý của bộ đếm**: bắt buộc `tool_calls_used >= completed_calls.len()` và `steps_used >= completed_calls.len()`.
4. **Xác thực lại từng `ToolResult` đã lưu**: tính lại `compute_result_digest`, đối chiếu `raw_digest`, kiểm tra `allowed_sources`, `expected_target_kind`, định dạng `call_id = "{source}:{canonical_target}"` và chạy lại `validate_raw_record` trên từng bản ghi.
5. **Chuẩn hóa hàng đợi `pending_targets`**: mọi mục tiêu đang chờ trong checkpoint phải hợp lệ theo `OsintScope` và đã ở dạng chuẩn hóa.
6. **Đối chiếu 1-1 `completed_calls` ↔ `graph.ingested_calls`**: số lượng và cặp `(call_id, raw_digest)` phải khớp tuyệt đối giữa sổ cuộc gọi và đồ thị bằng chứng.
7. **Tính nhất quán của máy trạng thái `StageStatus`**: cấm đánh dấu `PassiveExpansion == Completed` khi vẫn còn `pending_targets` (trừ trường hợp `BudgetExhausted`), cấm đánh dấu giai đoạn thu thập hoàn tất khi `completed_calls` rỗng mà seed có tool, và bắt buộc mọi seed phải hiện diện trong `pending_targets` hoặc `visited_calls` khi `ScopeValidation == Completed`.
8. **Toàn vẹn khóa ngoại đồ thị**: gọi `checkpoint.graph.validate()?` trước khi cho phép chạy tiếp từ `drive_pipeline()`.

---

## 8. `OsintReport`: tách bạch `Fact`, `Inference`, `Conflict`, `Unknown` & chống ảo giác

Một báo cáo có trách nhiệm phân biệt rạch ròi bốn lớp thông tin (và gắn `generated_at = "2026-01-01T00:00:00Z"` cố định để tái lập từng byte):

| Mục báo cáo | Điều kiện được đưa vào | Kiểm tra bắt buộc trong `OsintReport::validate` |
|---|---|---|
| `facts` | Thuộc tính đơn trị đang `ResolutionStatus::Confirmed` | Phải có `evidence_ids` không rỗng, khớp đúng thuộc tính & giá trị trên `Entity`; **cấm** lấy từ `Conflicted` (`ConflictedFactClaim`) |
| `inferences` | Kết luận tổng hợp đa nguồn (VD: liên kết `org:corp-example` với `corp.example`, hoặc `portal` trỏ về `api`) | Bắt buộc có **≥ 2 `evidence_ids`** hợp lệ tồn tại trong đồ thị (`UnsupportedClaim`) |
| `conflicts` | Thuộc tính đang `ResolutionStatus::Conflicted` | Giữ đủ ứng viên hai phía, ≥ 2 `evidence_ids`, đối chiếu đồ thị đúng trạng thái `Conflicted` |
| `unknowns` | Thiếu dữ liệu hoặc nằm ngoài giới hạn passive | VD: `mail.corp.example` thiếu chứng chỉ trong CT logs, hoặc secret redacted chưa biết đã xoay vòng chưa |

Cả `render_json()` và `render_markdown()` đều xử lý thoát ký tự (escaping): dấu `"`, `\`, tab/newline và ký tự điều khiển `< 0x20` trong JSON; dấu `|`, `<`, `>`, `` ` `` và xuống dòng trong bảng Markdown để dữ liệu tổng hợp không thể phá vỡ cấu trúc báo cáo hay chèn thẻ HTML ngoài ý muốn.

### 8.1 Chuỗi kiểm chứng chống ảo giác trong `OsintReport::validate` và thứ tự thoát ký tự

Không một kết luận nào được phép xuất bản nếu chỉ tự khai báo chữ ký hợp lệ: `OsintReport::validate(&self, graph)` kiểm tra chéo năm lớp ràng buộc trực tiếp lên `EvidenceGraph`:

1. **Khớp `Fact` tới từng ứng viên thuộc tính**: mỗi `ReportClaim` trong `facts` phải trỏ tới thực thể tồn tại (sau `resolve_entity_id`), thuộc tính phải ở trạng thái `ResolutionStatus::Confirmed`, `claimed_value` phải khớp đúng `resolved_value`, và mọi ID trong `evidence_ids` phải gắn trực tiếp trên `attr_res.candidates` của đúng thuộc tính đó (cấm mượn ID của thuộc tính khác hoặc bịa ID ngoài đồ thị).
2. **Chống suy luận bắc cầu mù quáng ở `Inference`**: mỗi `Inference` bắt buộc có **$\ge 2$ `evidence_ids`**, tất cả bằng chứng phải thuộc về thực thể đích hoặc thực thể kề 1 bước qua `graph.edges()` (`connected_entities`), ít nhất một bằng chứng gắn trực tiếp với `(entity_id, attribute)`, và **không bất kỳ bằng chứng nào** được phép trỏ tới một quan sát thuộc thuộc tính đang `Conflicted` (nếu vi phạm sẽ bị chặn bằng `ConflictedFactClaim` ngay cả ở phần `inferences`).
3. **Đối ứng 1-1 mọi `Conflict` với đồ thị**: mọi thuộc tính đang `Conflicted` trên `EvidenceGraph` bắt buộc phải xuất hiện đúng một lần trong `report.conflicts`, giữ nguyên đủ tập `candidates` và tập `evidence_ids` khớp từng trường (`value`, `observed_at`, `source_kind`, `evidence_id`); mọi hành vi xóa bớt, sửa giá trị hoặc nhân đôi ứng viên đều bị chặn.
4. **Ràng buộc an toàn `Unknown` và `DefensiveRemediation`**: quét cấm secret thô trong toàn bộ `topic`, `reason`, `target`, `control`, `action`, đồng thời bắt buộc mỗi `remediation` phải có ít nhất một `evidence_id` tồn tại trong `graph.evidence()`.
5. **Thứ tự thoát ký tự trong `markdown_escape`**: hàm thoát ký tự `\` thành `\\` **trước** khi thoát `|` thành `\|`, `<` thành `&lt;`, `>` thành `&gt;` và `` ` `` thành `` \` ``. Nếu đảo thứ tự thoát `|` trước `\`, chuỗi đầu vào như `r"a\|b"` sẽ bị nhân đôi dấu gạch thành `r"a\\|b"`, làm dấu `|` mất khả năng escape và phá vỡ cột bảng Markdown.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xem xét ba tình huống liên quan tới `Checkpoint`/`resume` và xác thực `OsintReport`:
1. Giả sử tại bước gọi `Dns("api.corp.example")`, `ToolRegistry` bắn lỗi `SimulatedFault::TimeoutOnce`. Nếu lập trình viên chụp checkpoint *sau* khi kiểm tra kết quả lỗi thay vì dùng `pre_call_cp` chụp *trước* `execute`, lỗi gì có thể phát sinh nếu một bước trung gian đã sửa `visited_calls` hoặc bộ đếm? Và khi `recovered.resume(&cp)` chạy lại trên một agent mới tinh, `invocation_count(Whois, "corp.example")` trên `recovered.registry` bằng bao nhiêu?
2. Một tác tử chèn một `Inference` hợp lệ cho thuộc tính `official_domain` (`Confirmed`) nhưng mượn thêm một `evidence_id` thuộc thuộc tính `a_record` (`Conflicted`) của thực thể hàng xóm `staging-old.corp.example`, hoặc mượn bằng chứng từ một thực thể cô lập không có cạnh nối. `OsintReport::validate` trả về lỗi gì trong mỗi trường hợp?
3. Với `engagement_id = "ENG-\"|\"<script>\n1"` (lưu ý `markdown_escape` chạy trên chuỗi này) và giá trị ô bảng `r"a\|b"`, vì sao kiểm thử `markdown_escape_escapes_backslash_before_pipe` đòi hỏi kết quả chính xác là `r"a\\\|b"`?

- **Phân tích**:
  1. Nếu chụp trạng thái sau khi đã sửa `visited_calls` hoặc `steps_used` trước khi gọi tool, checkpoint sau lỗi sẽ ghi nhận nhầm mục tiêu bị lỗi là "đã thăm" hoặc khiến `tool_calls_used` lệch với `completed_calls`, dẫn tới bỏ sót `Dns("api.corp.example")` khi khôi phục hoặc bị `resume()` từ chối bằng `InvalidCheckpoint`. Với `pre_call_cp`, trạng thái checkpoint sạch ngay trước cuộc gọi lỗi, nên khi `recovered` (một instance mới) chạy `resume(&cp)`, `Whois("corp.example")` đã nằm trong `completed_calls` và không bao giờ bị gọi lại (`invocation_count == 0`), trong khi tổng kết quả cuối khớp từng byte với lượt chạy thông suốt.
  2. Khi bằng chứng thuộc về thuộc tính đang ở trạng thái `Conflicted` trên thực thể trong đồ thị, `validate` chặn ngay bằng `Err(OsintError::ConflictedFactClaim { .. })` để ngăn dùng quan sát đang tranh chấp làm chỗ dựa cho suy luận mới. Còn nếu bằng chứng thuộc về thực thể cô lập không nằm trong `connected_entities` (tập thực thể đích + các nút kề qua `graph.edges()`), `validate` trả `Err(OsintError::UnsupportedClaim(_))`.
  3. Vì `markdown_escape` duyệt từng ký tự `ch` theo ánh xạ đơn lẻ một lần: `\` trở thành `\\` và `|` trở thành `\|`. Với hai ký tự liên tiếp `\|` trong `r"a\|b"`, đầu ra đúng phải là `\\` ghép với `\|`, tức `r"a\\\|b"`, đảm bảo trình phân tích Markdown diễn giải `\\` là một dấu gạch chéo ngược nghĩa đen và `\|` là dấu gạch đứng đã thoát thay vì đường phân cách cột bảng.
</details>

---

## 9. Đánh giá định lượng & Kiểm soát phòng thủ bề mặt lộ lọt

### 9.1 Bộ chỉ số đánh giá (`EvaluationMetrics`)

`MockOSINTAgent::evaluate(&report)` đo lường chất lượng vận hành dựa trên golden fixture `corp.example`:

- `sources_covered`: số nguồn trong 6 `SourceKind` thực sự tham gia thu thập (`6/6`).
- `unsupported_claim_count`: luôn bằng `0` sau `OsintReport::validate`.
- `duplicate_entity_or_evidence_count`: số lần nạp trùng bị chặn; bằng `0` trên lượt chạy chuẩn hoặc sau `resume`.
- `completeness_milli` / `completeness()`: tỷ lệ bao phủ cả 6 nguồn, 6 thực thể golden và phát hiện được mâu thuẫn (`1.000`).
- `budget_exhausted`: đánh dấu rõ khi báo cáo đến từ phiên dừng sớm do giới hạn ngân sách.

### 9.2 Chuyển hóa phát hiện thành khắc phục cho Blue Team

Giá trị lớn nhất của OSINT thụ động trong một tổ chức là nhìn lại bề mặt lộ lọt của chính mình trước khi kẻ tấn công khai thác:

| Phát hiện trong fixture | Rủi ro vận hành ngoài đời | Biện pháp phòng thủ & kiểm tra lại (`DefensiveRemediation`) |
|---|---|---|
| `cert:staging-old.corp.example-2025` có `cert_status = expired-unrevoked` | Chứng chỉ hết hạn/cũ vẫn nằm trong CT logs công khai làm lộ tên dịch vụ nội bộ hoặc quy ước đặt tên staging | Thu hồi chứng chỉ nếu khóa có nguy cơ lộ, rà soát vòng đời cấp phát tự động (ACME) và cập nhật danh mục tài sản |
| `staging-old.corp.example` mâu thuẫn `Dns` (`decommissioned`, `10.20.30.20`) vs `Wayback` (`active`, `10.20.30.99`) | Bản ghi DNS cũ trỏ vào hạ tầng cũ/không còn kiểm soát dẫn tới nguy cơ subdomain takeover hoặc nhầm lẫn phạm vi | Đối chiếu sổ quản lý tài sản nội bộ được ủy quyền; xóa bản ghi A/CNAME treo nếu dịch vụ đã ngừng |
| `repo:corp-example-labs/public-sdk` chứa `config_secret = SYNTHETIC-REDACTED-NOT-A-SECRET` | Token hoặc khóa cấu hình từng xuất hiện trong lịch sử commit công khai không thể tự biến mất chỉ bằng xóa dòng mới nhất | Coi là chưa an toàn cho tới khi xoay vòng/thu hồi secret trong kho nội bộ, quét toàn bộ lịch sử git và bật pre-commit secret scanning |
| `mail.corp.example` thiếu chứng chỉ trên CT logs | Thiếu khả năng quan sát trạng thái mã hóa kênh hoặc dịch vụ chưa thống nhất chuẩn TLS | Kiểm tra nội bộ cấu hình STARTTLS/TLS trên hạ tầng được ủy quyền (không dùng active probe từ tác tử thụ động) |

### 9.3 Đối chiếu liên ngôn ngữ & chuẩn mực `Effective Rust 2024`

Bảng dưới đây đối chiếu cách tiếp cận thiết kế `ch109` bằng Rust 2024 thuần `std` với các ngôn ngữ thường dùng để viết khung điều phối OSINT (`C / C++`, `Python`, `Go`):

| Khía cạnh kỹ thuật | `C / C++` | `Python` (wrapper tác tử phổ biến) | `Go` | `Rust 2024` (`ch109`) |
|---|---|---|---|---|
| **Ràng buộc scope & chế độ thụ động** | Thường kiểm tra cờ `bool` phân tán, dễ bỏ sót một nhánh socket khi mở rộng plugin | Kiểm tra chuỗi bằng regex lúc runtime; dễ lọt lỗi hoa thường hoặc quên chặn `ActiveProbe` | `interface` kiểm tra tại runtime nhưng vẫn cho phép gọi `net.Dial` ở package phụ | `OsintScope::validate_request` + `ToolTargetKind` ép kiểu trước gọi, mô hình không chứa đường socket hay active probe |
| **Thứ tự đồ thị & tái lập từng byte** | `std::unordered_map` phụ thuộc hàm băm và thứ tự cấp phát bộ nhớ | `dict` giữ thứ tự chèn (nhạy cảm với thứ tự trả về từ nguồn bất đồng bộ) | `map[string]T` **cố ý xáo trộn ngẫu nhiên** thứ tự duyệt ở mỗi lần chạy | **`BTreeMap` / `BTreeSet` toàn phần** đảm bảo thứ tự thực thể, cạnh, JSON và Markdown khớp từng byte |
| **Điểm tin cậy (`Confidence`)** | `double` dễ truyền `NaN`/`Inf` hoặc lệch chữ số thập phân | `float` kèm chuẩn hóa mềm; `0.1 + 0.2 != 0.3` dễ phá test snapshot | `float64` cần hàm dung sai thủ công | `Confidence { milli: u16 }` (`0..=1000`) kiểm tra `is_finite()` + bắt buộc `rationale` không rỗng |
| **Tính nguyên tử khi nạp đồ thị** | Cập nhật con trỏ tại chỗ; lỗi giữa lô dễ để lại đồ thị nửa vời hoặc rò rỉ bộ nhớ | Đột biến `dict`/`list` tại chỗ khi không bọc rollback thủ công | Phải sao chép sâu thủ công từng map/slice để tránh rách trạng thái | `let mut staged = self.clone(); ... *self = staged;` bảo đảm nguyên tử toàn bộ lô kết quả |
| **Bảo toàn mâu thuẫn & chống ảo giác** | Ghi đè trường cấu trúc hoặc chọn giá trị sau cùng | Thường giữ bản ghi mới nhất hoặc để LLM tự tóm tắt tự do | Tự viết validator thủ công, không có kiểu bất biến tại compile-time | Trạng thái `ResolutionStatus::Conflicted` + `EdgeKind::Contradicts` + `OsintReport::validate` chặn `ConflictedFactClaim` |
| **Phục hồi `Checkpoint`** | Tuần tự hóa nhị phân phụ thuộc ABI/endianness nếu không chuẩn hóa | `pickle` mang rủi ro thực thi mã tùy ý và không gắn hash cấu hình | `encoding/json` với `map` không tất định nếu thiếu sort khóa | `Checkpoint` gắn `input_hash` SHA-256 + kiểm tra chéo 8 bất biến + `raw_digest` từng cuộc gọi |

#### Đối mẫu (`❌`) vs Chuẩn mực `Effective Rust 2024` (`✅`)

1. **Dùng `HashMap` và so sánh `f64` thô trong đồ thị bằng chứng**:
   - ❌ **Đối mẫu**: Lưu `entities`, `sources`, `completed_calls` trong `HashMap` (hạt giống `RandomState` làm JSON/Markdown đổi thứ tự mỗi lần chạy) và biểu diễn độ tin cậy bằng `f64` thô không chặn `NaN` hay kiểm tra ngưỡng `[0.0, 1.0]`.
   - ✅ **Chuẩn mực**: Dùng **`BTreeMap` / `BTreeSet`** xuyên suốt `EvidenceGraph`, `Checkpoint`, `OsintReport` để tái lập từng byte, và đóng gói `Confidence` bằng **`milli: u16`** (`0..=1000`) kèm xác thực `score.is_finite()` và `rationale` khác rỗng.
2. **Đột biến trực tiếp `EvidenceGraph` trong vòng lặp nạp bản ghi (`ingest_result`)**:
   - ❌ **Đối mẫu**: Gọi `self.entities.insert(...)` ngay ở bản ghi đầu tiên trong lô `result.records`; nếu bản ghi thứ hai gây `AliasMismatch` hoặc chứa secret thô, đồ thị giữ lại nửa lô đầu bị nhiễm bẩn.
   - ✅ **Chuẩn mực**: Staging trên bản sao `let mut staged = self.clone();`, kiểm chứng toàn bộ bản ghi và bí danh trước khi hoán đổi `*self = staged;` ở bước commit cuối cùng.
3. **Ghi đè giá trị cũ khi nguồn mới khác biệt hoặc `.clone()` dư thừa khi khử trùng**:
   - ❌ **Đối mẫu**: `entity.attributes.insert(attr, new_res)` làm biến mất dấu vết IP lịch sử từ `Wayback`, hoặc giữ lại `let old = res.candidates.clone();` khi lọc trùng lặp sau gộp `SameAs`.
   - ✅ **Chuẩn mực**: Chuyển sang `ResolutionStatus::Conflicted` với `resolved_value = None` và sinh cạnh `EdgeKind::Contradicts`; khi lọc lại danh sách ứng viên trong `merge_same_as_entities`, dùng **`std::mem::take(&mut res.candidates)`** để di chuyển quyền sở hữu zero-copy.
4. **Thoát chuỗi Markdown sai thứ tự và chấp nhận octet IPv4 bắt đầu bằng `0`**:
   - ❌ **Đối mẫu**: Thay `|` thành `\|` trước khi thay `\` thành `\\` (biến `r"a\|b"` thành chuỗi sai làm hỏng bảng Markdown), hoặc chỉ gọi `part.parse::<u8>()` khiến `"010.0.0.1"` lọt qua bộ lọc RFC 1918.
   - ✅ **Chuẩn mực**: Thoát `\` **trước** `|`, `<`, `>`, `` ` `` trong `markdown_escape`, và chặn ngay `part.len() > 1 && part.starts_with('0')` cùng `!part.bytes().all(|b| b.is_ascii_digit())` trong `is_rfc1918_ipv4`.
5. **Mượn lồng ghép giữa `agent.graph()` và `agent.run()`, hoặc truyền move `Checkpoint`**:
   - ❌ **Đối mẫu**: Giữ biến `let g = agent.graph();` rồi gọi tiếp `agent.run()` (`E0502`), hoặc định nghĩa `resume(checkpoint: Checkpoint)` theo giá trị khiến caller mất quyền sở hữu sau lần thử đầu tiên.
   - ✅ **Chuẩn mực**: Thu hẹp tầm vực tham chiếu bất biến `&EvidenceGraph` trước khi gọi phương thức `&mut self`, và nhận `&Checkpoint` qua tham chiếu bất biến để kiểm chứng nhiều kịch bản khôi phục độc lập.

---

## 10. Crate, demo và bảng lỗi biên dịch thường gặp

### 10.1 Public API và bất biến

Mã nguồn đầy đủ nằm tại [`code/ch109/src/main.rs`](code/ch109/src/main.rs) (`6.081` dòng, `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]`, `51` unit test tất định), manifest tại [`code/ch109/Cargo.toml`](code/ch109/Cargo.toml). Các định danh trung tâm và bản đồ phân hệ:

| API | Vai trò |
|---|---|
| `SourceKind`, `OsintTool`, `ToolRequest`, `ToolResult`, `ToolRegistry` | Giao thức định kiểu cho 6 nguồn passive, kiểm tra `ToolTargetKind`, allowlist và `SimulatedFault` |
| `Entity`, `EntityId`, `Observation`, `Evidence`, `EvidenceGraph`, `Confidence` | Đồ thị bằng chứng truy vết nguồn gốc, hợp nhất `SameAs`, bảo toàn `Conflicted`/`Contradicts` |
| `AgentState`, `AgentAction`, `Stage`, `Checkpoint`, `MockOSINTAgent` | Vòng lặp ReAct có phanh ngân sách kép, phát hiện chu trình chuẩn hóa và `resume` tất định |
| `OsintReport`, `EvaluationMetrics` | Tách `Fact` / `Inference` / `Conflict` / `Unknown` / `DefensiveRemediation`, chống `UnsupportedClaim`, xuất Markdown/JSON |

| Phân hệ trong `code/ch109/src/main.rs` | Phạm vi dòng | Thành phần cốt lõi |
|---|---|---|
| **1. SHA-256 & Lỗi tường minh** | `L42–L214` | `sha256_hex` (FIPS 180-4 thuần `std`), `OsintError` (`23` biến thể lỗi tường minh) |
| **2. Chuẩn hóa, Scope & Privacy** | `L216–L505` | `normalize_example_domain`, `normalize_org_handle`, `is_rfc1918_ipv4`, `is_valid_iso8601_utc`, `validate_no_raw_secret`, `OsintScope` |
| **3. Registry & 6 Nguồn Passive** | `L507–L1538` | `SourceKind`, `ToolRequest`, `RawFindingRecord`, `ToolResult`, `validate_raw_record`, `OsintTool`, `ToolRegistry`, `Mock*Tool` |
| **4. `EvidenceGraph` & `Confidence`** | `L1540–L2520` | `Confidence` (`milli: u16`), `AttributeResolution`, `ingest_result` nguyên tử, `merge_same_as_entities`, `validate` |
| **5. `Stage`, `Checkpoint` & `OsintReport`** | `L2522–L3298` | `Stage`, `AgentAction`, `AgentState`, `Checkpoint`, `OsintReport::validate`, `render_markdown`, `render_json` |
| **6. `MockOSINTAgent` & Demo** | `L3300–L4186` | `EvaluationMetrics`, `MockOSINTAgent` (`run`, `resume`, `drive_pipeline`, `build_report`, `evaluate`), `main` |
| **7. Bộ kiểm thử đơn vị tất định** | `L4188–L6081` | `51` unit test bao phủ ranh giới scope, PII/secret, hợp nhất `SameAs`, mâu thuẫn, ngân sách, `Checkpoint`/tampering và thoát ký tự |

Mọi tập hợp và ánh xạ đều dùng `BTreeMap` / `BTreeSet`; thời gian sử dụng hằng số `FIXED_TIMESTAMP` (`2026-01-01T00:00:00Z`) và `ARCHIVE_TIMESTAMP` (`2025-06-15T00:00:00Z`). Hai lần chạy độc lập hoặc một lần chạy bị ngắt `TimeoutOnce` rồi `resume` đều cho kết quả giống nhau từng byte.

### 10.2 Chạy demo và kiểm thử

```bash
cd code
cargo run -p ch109 --locked
cargo test -p ch109 --locked
cargo clippy -p ch109 --all-targets --locked -- -D warnings
```

Hoặc kiểm chứng trực tiếp một tệp độc lập bằng `rustc` (Edition 2024, mọi cảnh báo đều coi là lỗi):

```bash
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch109 code/ch109/src/main.rs && /tmp/wf_ch109 && rm -f /tmp/wf_ch109
```

Output thực tế của demo:

```text
MockOSINTAgent — 100% synthetic, passive-only, std-only, không network/API/PII
Active probe guard: blocked(ActiveProbeProhibited)
Sources covered: 6/6; entities: 16; edges: 22
Merged alias (SameAs): org:corp-example-labs -> org:corp-example (aliases=1)
Conflicts preserved: 2; facts: 28; inferences: 2; unknowns: 4
Checkpoint/resume byte-identical: true; duplicate_count=0
Budget guard: stop_reason=BudgetExhausted
Evaluation: completeness=1.000; unsupported_claims=0; duplicates=0
```

Crate hiện có **51 unit test** bao phủ: vector SHA-256 (`"abc"` và chuỗi rỗng), chuẩn hóa tên miền `.example`/FQDN và org handle, ranh giới IPv4 RFC 1918, kiểm tra định dạng timestamp ISO 8601 UTC, chặn `ActiveProbe`/ngoài scope/sai engagement/disallowed source/unregistered tool/schema mismatch, lọc PII và secret thô (cả chữ thường), nạp kết quả nguyên tử (`ingest_result`), bất biến `Confidence`, toàn bộ 6 nguồn mock và đồng thuận đa nguồn, gộp `SameAs` lũy đẳng/khác kiểu/khử trùng quan sát cùng nguồn giữa các bí danh/giữ mâu thuẫn/xử lý bí danh trỏ tới thực thể chưa thu thập (`unresolved_alias_target`), phát hiện chu trình chuẩn hóa (`SkipVisited`), cạn ngân sách `max_steps`/`max_tool_calls`/ngân sách 0, `Checkpoint`/`resume` (cùng instance, sang instance mới, chống sửa bẩn bộ đếm/giai đoạn/hàng đợi/seed/đồ thị/nguồn bị cấm), `OsintReport::validate` (thiếu bằng chứng, bằng chứng giả, nâng khống mâu thuẫn kể cả ở inference, giá trị inference sai lệch, bỏ sót/sửa/trùng bản ghi `ConflictRecord`, sửa trùng claim ID, remediation thiếu evidence), JSON/Markdown escaping (kể cả ký tự `\`) và replay tất định.

### 10.3 Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Lỗi | Ví dụ nguyên nhân trong bài tập | Cách sửa |
|---|---|---|
| `E0053` — method signature mismatch | Triển khai `OsintTool::query(&self, ...)` thiếu `mut` | Đổi chữ ký thành `fn query(&mut self, request: &ToolRequest) -> Result<Vec<RawFindingRecord>, OsintError>` |
| `E0308` — mismatched types | Truyền `&str` vào `ToolResult::new` nơi hàm nhận `Vec<RawFindingRecord>`, hoặc quên `EntityId(...)` | Bọc chuỗi trong `EntityId("...".to_string())` và truyền `vec![...]` đúng kiểu |
| `E0502` — cannot borrow as mutable | Đang giữ `let g = agent.graph();` rồi gọi `agent.run()` cần `&mut agent` | Đọc `agent.graph()` trong phạm vi hẹp trước hoặc sau khi `run()`/`resume()` xong |
| `E0382` — borrow of moved value | Dùng lại `checkpoint` sau khi truyền theo giá trị, hoặc dùng `agent` sau move | `resume(&cp)` nhận tham chiếu `&Checkpoint`; truyền `&cp` thay vì move |
| `E0599` — no method named `len` | Gọi `confidence.value` như trường hoặc gọi `agent.graph.entities()` thiếu `()` | Dùng method `confidence.value()` / `confidence.milli()` và `agent.graph().entities()` |
| `E0603` — private field access | Đọc trực tiếp `graph.entities` hay `confidence.milli` từ module ngoài | Gọi accessor công khai `graph.entities()`, `graph.edges()`, `confidence.milli()` |
| `E0277` — `?` conversion error | Hàm bài tập trả `Result<(), OsintError>` nhưng lại dùng `.expect` hoặc lỗi khác | Đặt kiểu trả về `Result<(), Box<dyn std::error::Error>>` cho hàm bài tập |
| `E0716` — temporary value dropped | Lấy `&RawFindingRecord` từ `vec![...]` tạm thời | Gán `let rec = RawFindingRecord::new(...);` vào biến trước khi tham chiếu |
| `E0425` — cannot find value `FIXED_TIMESTAMP` | Quên `use` hằng số hoặc tự viết chuỗi ngày sai định dạng | Dùng trực tiếp hằng số `FIXED_TIMESTAMP` hoặc `ARCHIVE_TIMESTAMP` của crate |

#### Chẩn đoán thực tế `E0502` & `E0053` khi mở rộng `MockOSINTAgent` và `OsintTool`

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
struct BadTool;
impl OsintTool for BadTool {
    fn source_kind(&self) -> SourceKind { SourceKind::Dns }
    fn expected_target_kind(&self) -> ToolTargetKind { ToolTargetKind::Domain }
    // E0053: thiếu `&mut self` trong chữ ký trait `OsintTool::query`
    fn query(&self, _req: &ToolRequest) -> Result<Vec<RawFindingRecord>, OsintError> {
        Ok(Vec::new())
    }
}

fn borrow_conflict_demo(agent: &mut MockOSINTAgent) {
    let g = agent.graph(); // mượn bất biến `&EvidenceGraph` bắt đầu tại đây
    let _report = agent.run().unwrap(); // E0502: gọi `&mut agent` trong khi `g` vẫn còn sống!
    println!("entities={}", g.entities().len());
}
```

Đầu ra chẩn đoán tiêu biểu từ `rustc`:

```text
error[E0053]: method `query` has an incompatible type for trait
  --> src/main.rs:6:14
   |
6  |     fn query(&self, _req: &ToolRequest) -> Result<Vec<RawFindingRecord>, OsintError> {
   |              ^^^^^ types differ in mutability
   |
   = note: expected signature `fn(&mut BadTool, &ToolRequest) -> Result<Vec<RawFindingRecord>, OsintError>`
              found signature `fn(&BadTool, &ToolRequest) -> Result<Vec<RawFindingRecord>, OsintError>`

error[E0502]: cannot borrow `*agent` as mutable because it is also borrowed as immutable
  --> src/main.rs:13:19
   |
12 |     let g = agent.graph();
   |             ----- immutable borrow occurs here
13 |     let _report = agent.run().unwrap();
   |                   ^^^^^^^^^^^ mutable borrow occurs here
14 |     println!("entities={}", g.entities().len());
   |                             - immutable borrow later used here
```

Cách sửa triệt để: đổi chữ ký `query(&mut self, ...)` theo đúng trait `OsintTool`, và hoàn tất việc đọc `agent.graph()` **trước** hoặc **sau** khi gọi `agent.run()` để vùng sống của tham chiếu bất biến `g` kết thúc theo quy tắc *Non-Lexical Lifetimes*.

---

## 11. Bài tập rèn luyện

### Bài 1 — Thêm custom mock `OsintTool` và kiểm chứng hàng rào scope/passive

Viết một kiểu `struct CustomPassiveDnsTool;` cài `OsintTool` cho `SourceKind::Dns` (nhận `ToolTargetKind::Domain`), chỉ trả về một `RawFindingRecord` cho `corp.example` với IP `10.20.30.50`. Đăng ký vào một `ToolRegistry` mới, chứng minh query `API.CORP.EXAMPLE.` thành công (và được chuẩn hóa về `api.corp.example` hoặc `corp.example`), query `other.example` trả `OutOfScope`, và yêu cầu `CollectionMode::ActiveProbe` bị chặn bằng `ActiveProbeProhibited`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `OsintScope::standard()` và `ToolRegistry::new(scope.allowed_sources.clone())`, rồi gọi `registry.register(CustomPassiveDnsTool)`. Sử dụng `ToolRequest::passive(...).with_mode(CollectionMode::ActiveProbe)` để kiểm tra chặn active probe.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_custom_tool_and_scope_guard() -> Result<(), Box<dyn std::error::Error>> {
    struct CustomPassiveDnsTool;
    impl OsintTool for CustomPassiveDnsTool {
        fn source_kind(&self) -> SourceKind {
            SourceKind::Dns
        }
        fn expected_target_kind(&self) -> ToolTargetKind {
            ToolTargetKind::Domain
        }
        fn query(&mut self, request: &ToolRequest) -> Result<Vec<RawFindingRecord>, OsintError> {
            Ok(vec![RawFindingRecord::new(
                &format!("domain:{}", request.target),
                EntityKind::Domain,
                &request.target,
                "a_record",
                "10.20.30.50",
                FIXED_TIMESTAMP,
                850,
            )])
        }
    }

    let scope = OsintScope::standard();
    let mut reg = ToolRegistry::new(scope.allowed_sources.clone());
    reg.register(CustomPassiveDnsTool);

    let ok_req = ToolRequest::passive(
        ENGAGEMENT_ID,
        SourceKind::Dns,
        ToolTargetKind::Domain,
        "API.CORP.EXAMPLE.",
    );
    let result = reg.execute(&scope, &ok_req, "custom-dns-api")?;
    assert_eq!(result.canonical_target, "api.corp.example");
    assert_eq!(result.records.len(), 1);

    let out_req = ToolRequest::passive(
        ENGAGEMENT_ID,
        SourceKind::Dns,
        ToolTargetKind::Domain,
        "other.example",
    );
    assert!(matches!(
        reg.execute(&scope, &out_req, "custom-out"),
        Err(OsintError::OutOfScope(_))
    ));

    let active_req = ToolRequest::passive(
        ENGAGEMENT_ID,
        SourceKind::Dns,
        ToolTargetKind::Domain,
        "corp.example",
    )
    .with_mode(CollectionMode::ActiveProbe);
    assert_eq!(
        reg.execute(&scope, &active_req, "custom-active"),
        Err(OsintError::ActiveProbeProhibited)
    );
    Ok(())
}
```

</details>

### Bài 2 — Chuẩn hóa định danh và gộp thực thể `SameAs` không nhân đôi bằng chứng

Chuẩn hóa `"PORTAL.CORP.EXAMPLE."` và `"Corp-Example-Labs"`. Sau đó chạy `Whois` trên `"corp.example"` và `GitHub` trên `"corp-example-labs"`, nạp vào `EvidenceGraph` (nạp lại kết quả `GitHub` thêm một lần nữa để kiểm chứng lũy đẳng), rồi gọi `merge_same_as_entities()` và xác minh `org:corp-example` chứa bí danh `org:corp-example-labs` mà không tạo bản sao bằng chứng.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `normalize_example_domain`, `normalize_org_handle`, `EvidenceGraph::ingest_result` và `EvidenceGraph::merge_same_as_entities`. Gọi `graph.validate()?` sau khi gộp.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_normalize_and_same_as_merge() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        normalize_example_domain("PORTAL.CORP.EXAMPLE.")?,
        "portal.corp.example"
    );
    assert_eq!(normalize_org_handle("Corp-Example-Labs")?, "corp-example-labs");

    let scope = OsintScope::standard();
    let mut reg = ToolRegistry::standard();
    let whois = reg.execute(
        &scope,
        &ToolRequest::passive(
            ENGAGEMENT_ID,
            SourceKind::Whois,
            ToolTargetKind::Domain,
            "corp.example",
        ),
        "ex2-whois",
    )?;
    let github = reg.execute(
        &scope,
        &ToolRequest::passive(
            ENGAGEMENT_ID,
            SourceKind::GitHub,
            ToolTargetKind::OrgHandle,
            "corp-example-labs",
        ),
        "ex2-github",
    )?;

    let mut graph = EvidenceGraph::new();
    graph.ingest_result(&scope, &whois)?;
    graph.ingest_result(&scope, &github)?;
    graph.ingest_result(&scope, &github)?;
    assert_eq!(graph.duplicate_ingest_skips(), 1);

    let merged = graph.merge_same_as_entities()?;
    assert_eq!(merged, 1);
    assert_eq!(graph.merge_same_as_entities()?, 0);
    graph.validate()?;

    let org = graph
        .entities()
        .get(&EntityId("org:corp-example".to_string()))
        .expect("merged org");
    assert!(org
        .aliases
        .contains(&EntityId("org:corp-example-labs".to_string())));
    assert_eq!(
        org.attributes
            .get("role_contact")
            .and_then(|r| r.resolved_value.as_deref()),
        Some("security@corp.example")
    );
    Ok(())
}
```

</details>

### Bài 3 — Bảo toàn mâu thuẫn `Contradicts` và chặn nâng khống thành `Fact`

Chạy `MockOSINTAgent::standard()`, kiểm chứng thuộc tính `a_record` của `domain:staging-old.corp.example` đang ở trạng thái `ResolutionStatus::Conflicted` với `resolved_value == None` và có cạnh `EdgeKind::Contradicts`. Sau đó thử thêm một `ReportClaim` vào `report.facts` để tự chọn giá trị `"10.20.30.20"` cho thuộc tính đó và chứng minh `report.validate(agent.graph())` trả về `OsintError::ConflictedFactClaim`.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Đọc `agent.graph().entities()` và `agent.graph().edges()`. Khi dựng `ReportClaim` giả, dùng một `evidence_id` có thật trên thuộc tính đó (ví dụ `"ev:dns:staging-old.corp.example:0"`) để chứng minh validator chặn đúng lỗi mâu thuẫn thay vì chỉ lỗi thiếu ID.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_preserve_conflict_and_reject_fact_promotion()
-> Result<(), Box<dyn std::error::Error>> {
    let mut agent = MockOSINTAgent::standard();
    let report = agent.run()?;

    let staging_id = EntityId("domain:staging-old.corp.example".to_string());
    let staging = agent
        .graph()
        .entities()
        .get(&staging_id)
        .expect("staging-old exists");
    let a_record = staging.attributes.get("a_record").expect("a_record");
    assert_eq!(a_record.status, ResolutionStatus::Conflicted);
    assert_eq!(a_record.resolved_value, None);
    assert_eq!(a_record.candidates.len(), 2);
    assert!(agent.graph().edges().iter().any(|e| {
        e.kind == EdgeKind::Contradicts && e.from == staging_id && e.attribute == "a_record"
    }));

    let dns_ev_id = a_record
        .candidates
        .iter()
        .find(|c| c.source_kind == SourceKind::Dns)
        .expect("dns candidate")
        .evidence_id
        .clone();

    let mut forged = report;
    forged.facts.push(ReportClaim {
        claim_id: "fact:promoted-conflict".to_string(),
        entity_id: staging_id,
        attribute: "a_record".to_string(),
        claimed_value: "10.20.30.20".to_string(),
        statement: "tự ý chọn IP mới bất chấp dữ liệu Wayback".to_string(),
        confidence: Confidence::from_milli(900, "tự khẳng định")?,
        evidence_ids: BTreeSet::from([dns_ev_id]),
    });
    assert!(matches!(
        forged.validate(agent.graph()),
        Err(OsintError::ConflictedFactClaim { .. })
    ));
    Ok(())
}
```

</details>

### Bài 4 — Ngắt giả bằng `TimeoutOnce`, phục hồi bằng `Checkpoint` và kiểm tra trùng khớp từng byte

Chạy một `MockOSINTAgent::standard()` hoàn chỉnh để lấy báo cáo chuẩn. Tạo một agent thứ hai tiêm `SimulatedFault::TimeoutOnce` vào `(SourceKind::Dns, "api.corp.example")`, xác nhận `run()` dừng và lưu `Checkpoint`. Dùng một agent thứ ba hoàn toàn mới gọi `resume(&checkpoint)` và chứng minh `Whois` trên `corp.example` không bị gọi lại (`invocation_count == 0`), `duplicate_ingest_skips() == 0`, đồng thời cả `render_json()` lẫn `render_markdown()` khớp từng byte với báo cáo chuẩn.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Dùng `agent.registry.inject_fault(...)`, `agent.last_checkpoint()`, rồi `recovered.resume(&cp)?`.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_checkpoint_resume_determinism() -> Result<(), Box<dyn std::error::Error>> {
    let mut baseline = MockOSINTAgent::standard();
    let baseline_report = baseline.run()?;

    let mut faulty = MockOSINTAgent::standard();
    faulty.registry.inject_fault(
        SourceKind::Dns,
        "api.corp.example",
        SimulatedFault::TimeoutOnce,
    );
    assert!(matches!(
        faulty.run(),
        Err(OsintError::SimulatedFaultTriggered {
            source: SourceKind::Dns,
            fault: SimulatedFault::TimeoutOnce,
        })
    ));
    let cp = faulty
        .last_checkpoint()
        .expect("checkpoint saved")
        .clone();

    let mut recovered = MockOSINTAgent::standard();
    let resumed_report = recovered.resume(&cp)?;
    assert_eq!(
        recovered
            .registry
            .invocation_count(SourceKind::Whois, "corp.example"),
        0
    );
    assert_eq!(recovered.graph().duplicate_ingest_skips(), 0);
    assert_eq!(baseline_report.render_json(), resumed_report.render_json());
    assert_eq!(
        baseline_report.render_markdown(),
        resumed_report.render_markdown()
    );
    Ok(())
}
```

</details>

### Bài 5 — Sinh báo cáo escaped an toàn và chặn `UnsupportedClaim`

Xác thực báo cáo từ `MockOSINTAgent::standard()` bằng `report.validate(agent.graph())`, sau đó chứng minh việc xóa `evidence_ids` trên một `Fact` khiến `validate` trả `UnsupportedClaim`. Cuối cùng, dựng một `OsintReport` chứa chuỗi `"ENG-\"|\"<script>\n1"` trong `engagement_id`, gọi `render_json()` và `render_markdown()` để xác nhận ký tự đặc biệt đã được escape an toàn.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Clone `report`, gọi `.evidence_ids.clear()` trên `facts[0]` để kiểm tra `UnsupportedClaim`. Trong bản báo cáo kiểm tra escape, giữ `generated_at = FIXED_TIMESTAMP.to_string()` và kiểm tra kết quả chuỗi JSON/Markdown.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_report_escaping_and_citation_check() -> Result<(), Box<dyn std::error::Error>> {
    let mut agent = MockOSINTAgent::standard();
    let report = agent.run()?;
    report.validate(agent.graph())?;

    let mut unsupported = report.clone();
    unsupported.facts[0].evidence_ids.clear();
    assert!(matches!(
        unsupported.validate(agent.graph()),
        Err(OsintError::UnsupportedClaim(_))
    ));

    let escaped_report = OsintReport {
        schema_version: REPORT_SCHEMA_VERSION.to_string(),
        engagement_id: "ENG-\"|\"<script>\n1".to_string(),
        generated_at: FIXED_TIMESTAMP.to_string(),
        input_hash: report.input_hash,
        stop_reason: StopReason::Completed,
        facts: Vec::new(),
        inferences: Vec::new(),
        conflicts: Vec::new(),
        unknowns: Vec::new(),
        remediations: Vec::new(),
    };

    let json = escaped_report.render_json();
    let md = escaped_report.render_markdown();
    assert!(json.contains("\\\"|\\\"<script>\\n1"));
    assert!(!md.contains("<script>"));
    assert!(md.contains("\\|"));
    assert!(md.contains("&lt;script&gt;"));
    Ok(())
}
```

</details>

---

## 12. Tóm tắt, checklist lab và nguồn chuẩn

- Tác tử OSINT thụ động phải khóa scope trước khi chạy công cụ: chỉ miền `.example` được ủy quyền, IP RFC 1918 trong fixture tổng hợp và role contact tổ chức; nghiêm cấm active probing, PII và secret thô.
- Vòng lặp ReAct cần phanh kép (`max_steps`, `max_tool_calls`) và kiểm tra chu trình trên định danh đã chuẩn hóa (`lowercase` + cắt dấu chấm cuối FQDN).
- `ToolRegistry` tách bạch schema từng nguồn (`Domain` vs `OrgHandle`), kiểm soát allowlist và hỗ trợ mô phỏng lỗi tạm thời/bền bỉ.
- Hợp nhất `SameAs` giữ nguyên bằng chứng không nhân đôi; xung đột dữ liệu giữa các nguồn (như `Dns` vs `Wayback`) được giữ nguyên hai phía bằng `Conflicted` và `Contradicts`.
- `Checkpoint` có `input_hash` SHA-256 và xác thực đồ thị giúp phục hồi sau sự cố không gọi lại công cụ đã commit và tái tạo kết quả khớp từng byte.
- `OsintReport::validate` tách rõ `Fact`, `Inference` (≥ 2 bằng chứng), `Conflict` và `Unknown`, chặn nâng khống mâu thuẫn thành sự thật và escape an toàn đầu ra Markdown/JSON.

Checklist khi áp dụng nguyên lý này vào **dự án phòng thủ hoặc lab được ủy quyền**:

- [ ] Có văn bản phạm vi rõ `root_domains`, `allowed_org_handles`, nguồn thu thập được phép và điều kiện dừng.
- [ ] Tắt và chặn hoàn toàn cơ chế active probing trong đường ống thu thập thụ động.
- [ ] Áp dụng privacy minimization: không lưu email/tên/điện thoại cá nhân khi mục tiêu chỉ là kiểm kê hạ tầng tổ chức.
- [ ] Không đưa secret/token thô vào log, đồ thị hay báo cáo; mọi phát hiện lộ secret cũ phải kiểm tra xoay vòng.
- [ ] Lưu provenance đầy đủ cho mọi quan sát (`Source -> Observation -> Evidence -> Entity`).
- [ ] Không bao giờ xóa lặng lẽ bản ghi lịch sử khi nguồn mới mâu thuẫn với nguồn cũ.
- [ ] Kiểm thử chế độ `Checkpoint`/`resume` với lỗi ngắt giữa chừng để bảo đảm không nhân đôi dữ liệu.
- [ ] Chạy `cargo test -p ch109 --locked`, Clippy và các kiểm tra tài liệu trước khi sửa giáo trình.

### Nguồn chuẩn và đọc tiếp

- [RFC 2606 — Reserved Top Level DNS Names](https://www.rfc-editor.org/rfc/rfc2606): TLD `.example` dành riêng cho tài liệu và kiểm thử.
- [RFC 1918 — Address Allocation for Private Internets](https://www.rfc-editor.org/rfc/rfc1918): các dải địa chỉ IPv4 riêng tư `10/8`, `172.16/12`, `192.168/16`.
- [RFC 9162 — Certificate Transparency Version 2.0](https://www.rfc-editor.org/rfc/rfc9162): cơ chế nhật ký chứng chỉ công khai.
- [RFC 7480 — HTTP Usage in Registration Data Access Protocol (RDAP)](https://www.rfc-editor.org/rfc/rfc7480): chuẩn truy vấn thông tin đăng ký miền hiện đại thay thế WHOIS văn bản thuần.
- [SYNINT](https://github.com/gs-ai/SYNINT), [SpiderFoot fork](https://github.com/poppopjmp/spiderfoot), [argus-os](https://github.com/AXRoux/argus-os) và [agentic-osint-agent](https://github.com/thunderstornX/agentic-osint-agent): các kho kiến trúc tham chiếu theo kỷ luật phòng sạch.

Chương trước: [Chương 108 — Active Directory Attack Paths & Detection](chuong_108.md). Tiếp tục theo [ROADMAP](ROADMAP.md) và outline Phần II; không có liên kết tới chương chưa được publish.

---

## Tài liệu gốc & Đọc thêm

1. IEEE Computer Society — *IEEE 802.11 Wireless LAN MAC & PHY Specifications* & Jens Steube — *PMKID Clientless Attack Model*.
2. FIRST.org — *Common Vulnerability Scoring System (CVSS) v3.1 Specification Document* & NIST *SP 800-115: Technical Guide to Information Security Testing*.
3. MITRE Corporation — *ATT&CK Enterprise Matrix* (<https://attack.mitre.org/>) & Will Schroeder et al. — *Active Directory Attack Path Graph Theory*.
