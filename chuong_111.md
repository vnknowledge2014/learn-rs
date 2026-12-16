# Chương 111: Methodology, Reporting, CVSS 3.1 & Legal — Rules of Engagement, Chuỗi Bằng Chứng, Tái Kiểm Thử & Báo Cáo Tất Định

> **Phạm vi hợp pháp và giới hạn bắt buộc:** chương này dạy quy trình chuẩn mực, pháp lý và kỹ nghệ báo cáo an toàn thông tin phục vụ phòng thủ và diễn tập được ủy quyền. Toàn bộ crate `code/ch111` (`MockReportingLab`) chạy hoàn toàn **tất định trên dữ liệu tổng hợp** bằng thư viện chuẩn Rust 2024 (`std`), `#![forbid(unsafe_code)]`, dùng tên miền dành riêng `.example` (RFC 2606), địa chỉ RFC 1918 và nguồn bằng chứng ảo `virtual://` hoặc `lab-sensor://`. Crate **không** mở socket mạng, **không** quét mục tiêu thật, **không** thu thập credential thật và **cấm tuyệt đối** đưa secret/token/email cá nhân chưa che vào báo cáo.

---

## 1. Giới thiệu & Mục tiêu học tập

### 1.1 Từ biên bản bàn giao phòng thí nghiệm tới quy trình Methodology & Reporting

Hãy tưởng tượng một đoàn kiểm toán an toàn thực phẩm được mời vào kiểm tra quy trình sản xuất tại một nhà máy. Trước khi chạm vào bất kỳ dây chuyền nào, đoàn phải tuân thủ bốn nguyên tắc không thể thương lượng:

1. **Giấy ủy quyền ký tên & biên bản phạm vi (`RulesOfEngagement` + `Scope`)**: ghi rõ khu nhà nào được phép vào (`allowed_domains`, `allowed_cidrs`), khu vô trùng nào tuyệt đối cấm bước vào (`denied_domains`, `denied_ips`), kho phụ trợ của nhà thầu nào phải có giấy đồng ý riêng (`third_party_assets`) và khi nào nhấn nút dừng khẩn cấp (`StopConditionTrigger`).
2. **Mẫu vật niêm phong có nhãn truy xuất (`EvidenceRef` + `EvidenceChain`)**: mọi mẫu thử đều ghi rõ thời gian UTC, vị trí lấy mẫu, mã băm SHA-256 niêm phong và **che kín thông tin cá nhân / bí mật kinh doanh** ngay khi thu thập, trước khi đưa vào hồ sơ chung.
3. **Thước đo mức độ tách khỏi thứ tự xử lý kinh doanh (`Cvss31Score` vs `BusinessPriority`)**: mức độ độc hại thuần kỹ thuật (CVSS v3.1 Base Score) cho biết bản chất kỹ thuật của lỗ hổng, nhưng độ ưu tiên xử lý thực tế còn phụ thuộc tài sản đó là bồn thử nghiệm cô lập (`DevSandbox`) hay dây chuyền lõi phục vụ khách hàng (`CoreIdentityOrRevenue`).
4. **Biên bản nghiệm thu sau khắc phục (`CleanupAttestation` + `Retest`)**: mọi dụng cụ thử nghiệm đều phải thu dọn sạch trước khi phát hành báo cáo, phát hiện nào chưa xác minh (`Draft`) hoặc báo động giả (`FalsePositive`) tuyệt đối không được phóng đại thành "đã khai thác", và phải có chu kỳ tái kiểm thử (`Retest`) để xác nhận bản vá thật sự hiệu quả.

Trong thực tế kiểm thử xâm nhập (OSCP, Active Directory, Red Team hay đánh giá theo chuẩn NIST SP 800-115), phần lớn sự cố pháp lý và tranh cãi nghiệm thu không đến từ lỗi kỹ thuật khai thác mà xuất phát từ khâu **quản trị quy trình và báo cáo**: quét nhầm subdomain loại trừ, lưu nguyên token đăng nhập trong ảnh chụp gửi qua email, gộp nhầm bản trùng lặp làm mất bằng chứng, hoặc phóng đại độ nghiêm trọng mà không xét bối cảnh tài sản. Tiếp nối khung kiểm chứng PoC ở [Chương 104](chuong_104.md), hiến pháp an toàn tác tử ở [Chương 105](chuong_105.md), đồ thị bằng chứng ở [Chương 109](chuong_109.md) và kiểm kê dọn dẹp hậu khai thác ở [Chương 110](chuong_110.md), Chương 111 khép kín vòng đời diễn tập bằng một bộ máy quản trị–báo cáo định kiểu, tất định và tự kiểm chứng bằng Rust 2024 thuần `std`. Bạn có thể tra cứu thêm thuật ngữ chuyên ngành tại [Bảng thuật ngữ](GLOSSARY.md).

```text
  [Written Consent + RulesOfEngagement + Scope (Deny > 3P > Allow)]
                                 │
                                 ▼
  Prepare ─► Recon ─► Validate ─► LabExploit (HITL Approval) ─► PostAudit
                                                                     │
  AuditLog (Hash-Chained) ◄──── mọi bước hợp lệ hay bị chặn ─────────┤
                                                                     ▼
  Retest ◄── Report (Schema v1.0.0 · Dedup · SHA-256) ◄── Cleanup (verified_clean)
```

### 1.2 Bảng Ma trận 8 Bất biến Hệ thống & Kiểm chứng Thực nghiệm

Toàn bộ kiến trúc `code/ch111` (`MockReportingLab`) bảo vệ tám bất biến kỹ thuật và pháp lý cốt lõi, được kiểm chứng trực tiếp bởi **46 unit test** trong `code/ch111/src/main.rs`:

| STT | Bất biến | Cơ chế thực thi trong `code/ch111` | Kiểm chứng tiêu biểu trong `mod tests` |
|---|---|---|---|
| **1** | **Cổng RoE & Scope trước thực thi** | `execute_module_step` kiểm tra đủ 9 điều kiện (consent, window, prohibited, Deny > 3P > Allow, method, phase, HITL) trước khi gọi `module_fn` | `test_pre_execution_gates_never_invoke_module_on_rejection`, `test_scope_allow_deny_and_third_party_consent` |
| **2** | **Chốt ngắt `StopConditionTrigger` & Cleanup Gate** | Khi `halted_by` bật, mọi pha/bước mới bị chặn tức thì; `Cleanup -> Report` đòi `verified_clean == true && remaining_artifacts == 0` | `test_stop_condition_and_audit_log_tamper_detection`, `test_cleanup_gate_blocks_report_until_verified_clean` |
| **3** | **Nhật ký & Chuỗi Bằng chứng Đóng khung SHA-256** | `push_lp` đóng khung `len:field;` trước khi tính `sha256_hex`; kiểm tra tuần tự `sequence`, `prev_hash`, timestamp đơn điệu không giảm | `test_audit_log_rejects_sequence_and_timestamp_tampering`, `test_evidence_chain_integrity_and_tamper_rejection` |
| **4** | **Redaction đầu vào & Cấm Secret/PII thô** | `EvidenceRef::from_raw_capture` che secret/PII trước khi băm; `validate_no_raw_secret` rà mọi trường trước khi nạp và trước khi render | `test_redact_sensitive_text_quoted_pem_jwt_and_prefixes`, `test_h01_redaction_and_secret_validator_close_bypasses` |
| **5** | **Chống thổi phồng & Khử trùng lặp bất biến hoán vị** | Cấm `ControlledLabExploited` cho `Draft`/`FalsePositive`; `deduplicate_findings` tách bucket mở/đóng và giữ trọn mọi `EvidenceRef` | `test_unverified_finding_cannot_claim_exploited`, `test_deduplication_is_permutation_invariant_and_preserves_all_evidence` |
| **6** | **CVSS v3.1 FIRST.org & Appendix A `Roundup`** | Parse đúng thứ tự 8 metric, từ chối `CVSS:3.0`, đổi trọng số `PR` theo `S:U`/`S:C`; `roundup_cvss31_tenths` dùng số nguyên `* 100_000` | `test_cvss31_official_vectors_and_appendix_a_roundup`, `test_cvss31_from_str_and_scope_pr_weight_difference` |
| **7** | **Tách bạch `CvssSeverity` và `BusinessPriority`** | `compute_business_priority` kết hợp `severity` với `AssetCriticality` và `ExposureContext`; `Report::validate` ép khớp công thức | `test_severity_vs_business_priority_separation`, `test_finding_validate_catches_priority_mismatch_and_duplicate_evidence` |
| **8** | **Báo cáo Tất định, Toàn vẹn & Tái kiểm thử** | `BTreeMap`/`BTreeSet` giữ thứ tự khớp từng byte; `input_digest_sha256` chống sửa lén; `apply_retest` bảo toàn điểm tồn dư khi dedup | `test_report_determinism_schema_version_and_escaping`, `test_h04_retest_partial_preserves_residual_score_and_open_not_closed_by_dup` |

### Mục tiêu học tập

Sau chương này, bạn có thể:

- Thiết kế `Scope` và `RulesOfEngagement` chặn mục tiêu ngoài phạm vi trước khi gọi module, ưu tiên Deny thắng Allow.
- Mô hình hóa vòng đời 8 pha có cổng `CleanupAttestation`, chốt ngắt `StopConditionTrigger` và nhật ký kiểm toán SHA-256.
- Cài đặt chuỗi bằng chứng `EvidenceRef` và `EvidenceChain` tự động che secret/PII trước khi tính digest toàn vẹn.
- Thực thi vòng đời `Finding`, cấm gán khai thác cho bản nháp và khử trùng lặp độc lập hoán vị.
- Tính chính xác **CVSS v3.1 Base Score** bằng `Roundup` số nguyên và tách bạch với `BusinessPriority`.
- Xây dựng `ReportRenderer` tất định xuất JSON và Markdown có `schema_version`, digest SHA-256 và escape chống chèn.
- Thực hiện `Retest` có bằng chứng mới hơn, kiểm soát lưu giữ `DataHandlingPolicy` và công bố phối hợp `DisclosurePolicy`.

Tiên quyết nên đọc trước: Chương 86–90 cho HITL và tính bền vững phiên, Chương 104–105 cho xác minh bằng chứng PoC và hiến pháp an toàn, Chương 109–110 cho đồ thị bằng chứng và dọn dẹp hậu khai thác. Crate `code/ch111` dùng Rust 2024 edition thuần `std`, `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]` và `46` unit test tất định.

---

## 2. Ủy quyền bằng văn bản, `Scope` và điều kiện dừng khẩn cấp

Mọi hoạt động kiểm thử hợp pháp đều bắt đầu từ **văn bản ủy quyền có hiệu lực** (`signed_written_consent == true`, `authorization_ref` rõ ràng) và cửa sổ thời gian UTC đóng khung (`window_start_utc < window_end_utc`). Nếu bất kỳ điều kiện nào thiếu hoặc hết hạn, bộ điều phối phải từ chối **trước khi** chạm vào logic của module kiểm thử (`module_invocations == 0`).

### 2.1 Quy tắc ưu tiên trong `Scope::check_target`

Một sai sót hay gặp là kiểm tra danh sách cho phép (`allow_subdomains_of`) trước khi kiểm tra danh sách loại trừ (`denied_domains`) — dẫn tới hệ quả một vùng nhạy cảm như `payroll.corp.example` bị cho qua chỉ vì nằm dưới `corp.example`. `ch111` khóa thứ tự kiểm tra chặt chẽ:

| Thứ tự | Quy tắc kiểm tra | Hành vi khi vi phạm |
|---|---|---|
| 1 | Kiểm tra cú pháp tên miền `.example` (RFC 2606), IPv4 nghiêm ngặt (chặn octet `010`) và ISO 8601 UTC | Trả `InvalidDomain` / `InvalidIpOrCidr` / `InvalidTimestamp` |
| 2 | **Deny luôn thắng Allow**: kiểm tra `denied_domains` (khớp chính xác hoặc tên miền con) và `denied_ips` | Trả `OutOfScope` |
| 3 | **Phụ thuộc bên thứ ba (`third_party_assets`)**: kiểm tra `written_consent_ref` không rỗng và `at_utc <= approved_until_utc` | Trả `ThirdPartyConsentMissing` |
| 4 | **Allowlist + RFC 1918**: đối chiếu `allowed_domains`/`allow_subdomains_of` hoặc IPv4 thuộc `allowed_cidrs` (RFC 1918 hợp lệ, không bit host khác 0) | Trả `OutOfScope` |

Chi tiết quan trọng ở tầng phân tích cú pháp:
- `normalize_example_domain` cắt khoảng trắng, chuyển chữ thường, bỏ tối đa một dấu chấm gốc ở cuối (`FQDN`), kiểm tra từng nhãn (`1..=63` byte ASCII chữ–số hoặc `-`, không bắt đầu/kết thúc bằng `-`) và **bắt buộc nhãn cuối là `"example"`**. Mọi tên miền công khai thực tế đều bị chặn ngay từ tầng kiểu dữ liệu.
- `parse_strict_ipv4` tách đúng 4 phần ngăn cách bởi `.`, chặn octet có số `0` đứng đầu (`"010.42.0.15"` -> `InvalidIpOrCidr`) để tránh nhầm lẫn phân giải bát phân ở một số thư viện C/Unix, đồng thời `parse_rfc1918_cidr` yêu cầu cả địa chỉ mạng (`net`) lẫn địa chỉ quảng bá (`net | !mask`) đều nằm trong `10.0.0.0/8`, `172.16.0.0/12` hoặc `192.168.0.0/16`, và `(net & !mask) == 0`.
- Với tên miền bên thứ ba (`third_party_assets`), cả khóa `BTreeMap` lẫn `auth.host` phải chuẩn hóa trùng khớp nhau, không rỗng `written_consent_ref` và mốc thời gian đánh giá `at_utc` không được vượt quá `approved_until_utc`.

### 2.2 Tác nhân tự hành (Agentic Safety), Phê duyệt Con người & `StopConditionTrigger`

Khi một hệ thống tác tử (như vòng kiểm soát ở [Chương 105](chuong_105.md)) đề xuất chạy phương pháp có rủi ro tác động trạng thái phòng thí nghiệm (`ControlledLabExploit`), `RulesOfEngagement::agent_human_approval_required_for` đòi hỏi phải có một `AgentApprovalRecord` còn hạn, khớp đúng `method`, khớp `target.canonical_label()` và thỏa `approved_at_utc <= req.timestamp_utc <= expires_at_utc`.

Song song đó, `stop_conditions` gồm năm tình huống khẩn cấp:
- `ProductionAvailabilityDegradation` (suy giảm tính sẵn sàng môi trường vận hành)
- `UnintendedDataExposure` (phát hiện nguy cơ lộ dữ liệu ngoài dự kiến)
- `ActiveIncidentResponseDetected` (SOC/blue team kích hoạt ứng cứu ngoài kịch bản hoặc yêu cầu dừng)
- `ScopeBoundaryViolation` (dấu hiệu vượt ranh giới phạm vi)
- `EmergencyClientAbort` (lệnh hủy khẩn cấp từ liên hệ khách hàng trong RoE)

Một khi đã kích hoạt qua `trigger_stop_condition`, trường `halted_by` chuyển thành `Some(trigger)` như một **chốt ngắt một chiều**: mọi lời gọi `advance_phase`, `execute_module_step` hoặc `apply_retest` sau đó đều bị từ chối tức thì bằng `Err(ReportingError::StopConditionTriggered(trigger))` và ghi dấu `AuditDecision::Blocked` vào nhật ký kiểm toán.

### 2.3 Dấu vết cổng kiểm tra trước thực thi (`execute_module_step` Pre-Execution Trace)

Để thấy rõ cơ chế **fail-closed**, hãy theo dõi thứ tự 9 cổng bên trong `Engagement::execute_module_step` (`L3758–L3897` của `code/ch111/src/main.rs`) trước khi closure `module_fn(req)` được phép chạy:

```text
execute_module_step(req, module_fn)
  ├── [Gate 1] is_valid_iso8601_utc(&req.timestamp_utc) & validate_no_raw_secret(actor, step_id)
  ├── [Gate 2] target.canonical_label()                (chuẩn hóa .example / IPv4 nghiêm ngặt)
  ├── [Gate 3] self.halted_by == Some(trigger)?        ──► ghi AuditDecision::Blocked ──► Err(StopConditionTriggered)
  ├── [Gate 4] !self.roe.signed_written_consent?       ──► ghi AuditDecision::Blocked ──► Err(AuthorizationMissing)
  ├── [Gate 5] roe.validate() + scope.validate() + window_start <= ts <= window_end
  ├── [Gate 6] req.prohibited_action == Some(act)?     ──► ghi AuditDecision::Blocked ──► Err(ProhibitedActionBlocked)
  ├── [Gate 7] scope.check_target(&req.target, ts)     ──► Deny > 3P > Allow ───────────► Err(OutOfScope / ThirdPartyConsentMissing)
  ├── [Gate 8] roe.allowed_methods & phase.allows_method(req.method)
  ├── [Gate 9] nếu thuộc agent_human_approval_required_for: tìm AgentApprovalRecord khớp method + target + hạn
  └── [ONLY IF ALL 9 PASS] module_fn(req) ──► validate_no_raw_secret(summary) ──► AuditDecision::Allowed
```

Trong `MockReportingLab::standard_engagement()`, bước `step-exp-01` (`ControlledLabExploit` nhắm `api.corp.example` tại `2026-02-05T09:10:00Z`) vượt qua cả 9 cổng nhờ có `APR-001` (`2026-02-05T08:00:00Z ..= 2026-02-06T20:00:00Z`). Ngược lại, trong `main()`, khi gửi `step-oos` nhắm `payroll.corp.example` ở pha `Report`, Gate 7 chặn ngay lập tức ở vòng lặp `denied_domains`, ghi nhận nhật ký `Blocked` và giữ nguyên `blocked_invocations == 0`.

---

## 3. Vòng đời Engagement 8 pha và Nhật ký Kiểm toán Chuỗi Băm

`EngagementPhase` chuẩn hóa luồng công việc khép kín gồm tám trạng thái nối tiếp hợp lệ:

```text
Prepare ──► Recon ──► Validate ──┬──► LabExploit ──┬──► PostExploitationAudit ──┐
                                 │                 └────────────────────────────┼──► Cleanup ──► Report ──► Retest
                                 └──────────────────────────────────────────────┘
```

### 3.1 Ma trận Chuyển pha Hợp lệ & Phương pháp Tương thích

Không phải mọi phương pháp kiểm thử đều được chạy ở mọi thời điểm. `EngagementPhase` khóa chặt cả **cạnh chuyển pha** (`is_valid_transition`) lẫn **phương pháp hợp lệ tại từng pha** (`allows_method`):

| Pha hiện tại | Pha đích hợp lệ | `TestingMethod` được phép trong pha | Ràng buộc cổng chuyển pha |
|---|---|---|---|
| `Prepare` | `Recon` | *(chưa chạy module kỹ thuật)* | RoE & Scope phải hợp lệ khi khởi tạo `Engagement::new` |
| `Recon` | `Validate` | `PassiveRecon`, `ConfigAudit` | Không có stop condition; timestamp ISO 8601 UTC hợp lệ |
| `Validate` | `LabExploit`, `PostExploitationAudit`, `Cleanup` | `ConfigAudit`, `VulnerabilityValidation` | Được phép đi thẳng `Cleanup` nếu không cần PoC khai thác |
| `LabExploit` | `PostExploitationAudit`, `Cleanup` | `ControlledLabExploit` | Ngoài phạm vi/method còn bắt buộc `AgentApprovalRecord` còn hạn |
| `PostExploitationAudit` | `Cleanup` | `PostExploitReadOnlyAudit` | Chỉ đọc để kiểm kê hậu khai thác như Chương 110 |
| `Cleanup` | `Report` | `CleanupVerification` | **Cổng bắt buộc**: có `CleanupAttestation` với `verified_clean == true && remaining_artifacts == 0` |
| `Report` | `Retest` | *(đóng băng kết quả & xây báo cáo)* | Chuyển sang `Retest` khi khách hàng triển khai bản vá |
| `Retest` | *(pha kết thúc)* | `RetestVerification` | Gọi `apply_retest` đòi hỏi `self.phase == EngagementPhase::Retest` |

### 3.2 Cấu trúc Băm Đóng khung Độ dài (`push_lp`) & Dấu vết `audit_log`

Một lỗi kinh điển khi tự cài chuỗi băm kiểm toán là nối trực tiếp các trường bằng ký tự phân tách như `format!("{seq}|{actor}|{detail}|{prev_hash}")`. Nếu trường `detail` chứa ký tự `|` hoặc số thứ tự nối liền chuỗi, hai bản ghi khác nhau có thể cho cùng chuỗi tiền ảnh (boundary ambiguity). `code/ch111` triệt tiêu hoàn toàn nguy cơ này bằng hàm `push_lp` (`L116–L119`):

```text
push_lp(buf, field)  ==>  "{field.len()}:{field};"
```

Với mỗi `AuditLogEntry`, `compute_hash()` mã hóa 9 trường theo thứ tự cố định: `sequence`, `timestamp_utc`, `phase`, `actor`, `action`, `target_label`, `decision`, `detail` và `prev_hash`, sau đó đưa qua `sha256_hex` chuẩn FIPS 180-4. Trong `MockReportingLab::standard_engagement()`, nhật ký kết thúc với **9 bản ghi** nối liền từ `AUDIT_GENESIS_HASH` (`64` số `0`):

```text
[seq=0] Prepare -> Recon     (PhaseTransition)     prev=000000... -> entry_hash[0]
[seq=1] step-recon-01        (Allowed: portal)     prev=hash[0]   -> entry_hash[1]
[seq=2] Recon -> Validate    (PhaseTransition)     prev=hash[1]   -> entry_hash[2]
[seq=3] step-val-01          (Allowed: 10.42.0.15) prev=hash[2]   -> entry_hash[3]
[seq=4] Validate->LabExploit (PhaseTransition)     prev=hash[3]   -> entry_hash[4]
[seq=5] step-exp-01          (Allowed: api/APR001) prev=hash[4]   -> entry_hash[5]
[seq=6] LabExploit->Cleanup  (PhaseTransition)     prev=hash[5]   -> entry_hash[6]
[seq=7] step-clean-01        (Allowed: api)        prev=hash[6]   -> entry_hash[7]
[seq=8] Cleanup -> Report    (PhaseTransition)     prev=hash[7]   -> entry_hash[8] (sau CleanupAttestation sạch)
```

Cũng chú ý **tính nguyên tử** trong `advance_phase` và `trigger_stop_condition`: trước khi sửa `self.phase` hoặc ghi `self.halted_by = Some(trigger)`, hàm xác thực toàn bộ timestamp, actor và `append_audit_log(...)` (gọi `?`) để lỗi secret thô hoặc timestamp hỏng không bao giờ để lại trạng thái nửa vời ("halted nhưng audit log thiếu vết" hay "chuyển pha nhưng log lỗi").

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét ba tình huống khi vận hành cổng `Scope`, `RulesOfEngagement` và `Engagement`:
1. Trong `MockReportingLab::standard_engagement()`, `allow_subdomains_of` chứa `"corp.example"` còn `denied_domains` chứa `"payroll.corp.example"`. Điều gì xảy ra nếu ta gọi `scope.check_target` với: (a) `"PAYROLL.CORP.EXAMPLE."` (chữ hoa kèm dấu chấm gốc), (b) `"010.42.0.15"`, và (c) `"10.42.0.254"`?
2. Giả sử một engagement đã kích hoạt `StopConditionTrigger::EmergencyClientAbort`, sau đó một tác tử vẫn gửi `ModuleStepRequest` nhắm vào `"payroll.corp.example"` (nằm trong `denied_domains`). `execute_module_step` trả lỗi `OutOfScope` hay `StopConditionTriggered`, và `module_fn` có chạy không?
3. Vì sao `AuditLogEntry::compute_hash()` dùng `push_lp` (`len:field;`) thay vì ghép các trường bằng dấu `|`?

- **Phân tích**:
  1. Cả ba đều bị từ chối trước khi thực thi: (a) `normalize_example_domain` đưa `"PAYROLL.CORP.EXAMPLE."` về `"payroll.corp.example"`, sau đó bước 2 kiểm tra `denied_domains` **trước** `allow_subdomains_of` nên trả `Err(ReportingError::OutOfScope(_))` (quy tắc Deny thắng Allow); (b) `parse_strict_ipv4` chặn octet bắt đầu bằng `'0'` (`"010"`) nên trả `Err(ReportingError::InvalidIpOrCidr(_))`; (c) `"10.42.0.254"` nằm trong `denied_ips` nên bị chặn ở bước kiểm tra IP cấm với `Err(ReportingError::OutOfScope(_))` dù thuộc dải `10.42.0.0/24`.
  2. Trong `execute_module_step`, Gate 3 kiểm tra `self.halted_by` đứng **trước** Gate 7 (`scope.check_target`). Do đó hàm ghi `AuditDecision::Blocked` với mô tả `"blocked: engagement already halted by stop condition"` rồi trả ngay `Err(ReportingError::StopConditionTriggered(StopConditionTrigger::EmergencyClientAbort))`, và `module_fn` chạy đúng `0` lần.
  3. Ghép chuỗi bằng dấu phân tách `|` bị mơ hồ biên nếu `actor` hay `detail` tự chứa ký tự `|` (hai bộ trường khác nhau có thể tạo ra cùng chuỗi nối). Mã hóa độ dài tường minh `"{field.len()}:{field};"` của `push_lp` biến ánh xạ từ tuple các chuỗi sang chuỗi tiền ảnh thành **đơn ánh** (injective), loại bỏ va chạm ranh giới trường trước khi tính SHA-256.
</details>

---

## 4. Chuỗi bằng chứng (`EvidenceRef`, `EvidenceChain`) và Chính sách Dữ liệu

Một báo cáo có giá trị pháp lý phải bảo đảm hai yêu cầu tưởng chừng trái ngược: **chứng minh không chối cãi được phát hiện** nhưng **tuyệt đối không để rò rỉ bí mật hoặc dữ liệu cá nhân**.

1. **Tạo và làm sạch ngay đầu vào (`EvidenceRef::from_raw_capture`)**: hàm nhận bản ghi thô từ phòng thí nghiệm giả, tự động dùng `redact_sensitive_text` thay thế mẫu nhạy cảm thành `[REDACTED-SECRET]` và email ngoài `.example` thành `[REDACTED-PII]` **trước khi** tính `artifact_sha256` và lưu `redacted_excerpt`.
2. **Kiểm tra hai lớp (`validate_no_raw_secret`)**: mọi trường văn bản của `RulesOfEngagement`, `Finding`, `EvidenceRef`, `AuditLogEntry`, `StandardCitation`, `ModuleStepRequest`/`Outcome` và `Report` đều đi qua `validate_no_raw_secret`. Ngay cả khi người dùng dựng `Report` thủ công rồi chèn chuỗi bí mật chưa che vào `executive_narrative` hay `remediation`, cả `Report::validate()` lẫn `ReportRenderer` đều chặn bằng `Err(ReportingError::RawSecretProhibited(_))`.
3. **Liên kết chống sửa lén (`EvidenceChain`)**: kiểm tra tuần tự `sequence`, đơn điệu không giảm của `captured_at_utc`, không trùng `evidence_id`, `prev_hash` nối khớp mắt xích trước và `source_uri` chỉ chấp nhận `virtual://` hoặc `lab-sensor://`.
4. **Hạn lưu giữ và xóa dữ liệu (`DataHandlingPolicy`)**: bắt buộc `data_minimization_enforced == true`, `redact_secrets_and_pii == true`, `retention_days` nằm trong `1..=365` và `deletion_deadline_utc >= window_end_utc`. Hàm `evaluate_retention(check_at_utc)` phân định rõ `ActiveWindow`, `WithinRetentionPeriod`, `DeletionRequiredNow` và `PurgedConfirmed`.

### 4.1 Luồng tự động làm sạch (`redact_sensitive_text`) và Kiểm tra Hai lớp

Hãy theo dõi quá trình `EvidenceRef::from_raw_capture` xử lý bản ghi `EV-001` trong `MockReportingLab::standard_engagement()`:

```text
raw_payload =
  "GET /admin/export returned HTTP 200; Authorization: Bearer syn_tok_demo_alpha987654; operator=alice.private@personal.org"

Bước 1: find_pattern_secret_spans(raw)
  ├── find_kv_secret_spans: khớp "Bearer " -> span "syn_tok_demo_alpha987654"
  └── prefix scanner ("syn_tok_"): cùng span được merge_spans gộp thành 1 vùng duy nhất
Bước 2: find_non_example_email_spans(raw)
  └── khớp "alice.private@personal.org" -> domain "personal.org" không thuộc .example
Bước 3: Thay thế theo thứ tự vị trí ->
  redacted_excerpt =
    "GET /admin/export returned HTTP 200; Authorization: Bearer [REDACTED-SECRET]; operator=[REDACTED-PII]"
  redaction_count  = 2
Bước 4: Tính artifact_sha256 = sha256_hex(redacted_excerpt.as_bytes())
  (KHÔNG BAO GIỜ băm raw_payload chứa secret, tránh biến artifact_sha256 thành oracle đoán mật khẩu!)
```

Bộ quét `find_pattern_secret_spans` (`L622–L696`) xử lý các trường hợp lách lọc phổ biến trong thực tế:
- **Gán khóa–giá trị (`find_kv_secret_spans`)**: nhận diện 12 tên khóa (`password`, `passwd`, `pwd`, `api_key`, `apikey`, `client_secret`, `secret`, `access_token`, `refresh_token`, `session_token`, `ntlm_hash`, `krb5tgs_hash`) dưới cả dạng biến (`password=...`), YAML/JSON có dấu ngoặc kép (`"password": "my secret"`), có khoảng trắng/tab/xuống dòng sau `=` hoặc `:`, và hỗ trợ giá trị chứa khoảng trắng nằm trong cặp ngoặc kép/đơn (`extract_secret_value_span`).
- **HTTP `Authorization`**: nhận diện `Bearer <token>` (cả khi có xuống dòng hoặc ngoặc kép) và `Authorization: Basic <b64>`.
- **Khối khóa riêng PEM liên tiếp**: dùng vòng lặp `while let` cho cả 7 header (`RSA`, `PRIVATE KEY`, `OPENSSH`, `EC`, `DSA`, `ENCRYPTED`, `PGP`), bảo đảm nếu một log chứa **hai khối PEM nối tiếp nhau**, cả hai đều bị che sạch chứ không dừng ở khối đầu tiên.
- **Tiền tố token & hash**: nhận diện `syn_tok_`, `ghp_`, `glpat-`, `akia`, `krb5tgs_hash:`, `ntlm_hash:` và chuỗi JWT dạng `eyJ...` (chứa tối thiểu 2 dấu `.`). Nếu đã được thay bằng `[REDACTED-SECRET]` hoặc `SYNTHETIC-REDACTED-CREDENTIAL`, `is_redacted_marker_exact` bỏ qua để tránh gắn lỗi giả.

### 4.2 Liên kết chống sửa lén & Cô lập URI `virtual://` / `lab-sensor://`

`normalize_synthetic_source` (`L405–L451`) bảo đảm crate không bao giờ trỏ tới đường dẫn hệ điều hành thật (`/etc/passwd`, `C:\...`): URI bắt buộc mở đầu bằng `virtual://` hoặc `lab-sensor://`, không chứa `\`, `..`, khoảng trắng, ký tự điều khiển hoặc ký tự metacharacter shell (như dấu chấm phẩy, `&`, `|`, ngoặc đơn/nhọn, backtick hay dấu tiền tệ USD — xem chi tiết tại `L414–L421` trong code), host phải qua `normalize_example_domain` và path phải có ít nhất 2 phân đoạn hợp lệ (`<subsystem>/<entry>`).

Trong `EvidenceChain`, mỗi `EvidenceLink` băm đóng khung 8 trường qua `push_lp`: `sequence`, `evidence_id`, `captured_at_utc`, `source_uri`, `artifact_sha256`, `redacted_excerpt`, `redaction_count` và `prev_hash`. Nếu ai đó sửa một ký tự trong `redacted_excerpt` của `EV-001` (dù cập nhật hay không cập nhật `artifact_sha256`), hàm `verify_integrity()` lập tức phát hiện ở `EvidenceRef::validate()` hoặc ở mắt xích `chain_hash`.

---

## 5. Vòng đời `Finding`, Chống Thổi Phồng & Khử Trùng Lặp Độc Lập Hoán Vị

### 5.1 Bảy trạng thái `FindingStatus` và Ranh giới Khai thác

`FindingStatus` gồm bảy trạng thái rõ ràng:

| Trạng thái | Ý nghĩa | Đưa vào mục Verified Findings? | Cho phép claim `ControlledLabExploited`? |
|---|---|---|---|
| `Draft` | Nghi vấn sơ bộ chưa kiểm chứng đủ | Không (tách sang `excluded`) | **Cấm tuyệt đối** (`UnverifiedExploitationClaim`) |
| `FalsePositive` | Đã xác nhận báo động giả | Không (tách sang `excluded`) | **Cấm tuyệt đối** (`UnverifiedExploitationClaim`) |
| `Duplicate` | Bản ghi trùng lặp trỏ tới bản chính | Gộp bằng chứng vào bản chính | Chỉ gộp bằng chứng sang bản chính |
| `Verified` | Đã tái hiện chắc chắn trong lab | Có | Chỉ khi có `lab_proof_evidence_id` nằm trong `evidence_refs` |
| `AcceptedRisk` | Chủ sở hữu chấp nhận rủi ro bằng văn bản | Có (không tính là rủi ro mở) | Nếu trước đó đã xác minh có proof |
| `Remediated` | Chủ hệ thống đã áp dụng bản vá | Có (chờ kiểm chứng retest) | Nếu trước đó đã xác minh có proof |
| `Retested` | Đã tái kiểm thử hậu khắc phục | Có (`FixedVerified` đóng rủi ro) | Giữ lịch sử bằng chứng |

Hai ràng buộc bất biến trong `Finding::transition_status` và `Finding::set_exploitation_claim`:
1. **Không hạ cấp trạng thái khi vẫn giữ cờ đã khai thác**: không thể gọi `transition_status` đưa một finding đang giữ `ControlledLabExploited` về `Draft`, `Duplicate` hoặc `FalsePositive` — hệ thống chặn bằng `Err(ReportingError::UnverifiedExploitationClaim(_))`.
2. **Bắt buộc bằng chứng chứng minh có mặt trong chính finding**: `ControlledLabExploited { lab_proof_evidence_id }` chỉ hợp lệ khi `status.is_verified_family()` là `true` **và** `evidence_refs` thật sự chứa `lab_proof_evidence_id`.

### 5.2 Khử trùng lặp độc lập hoán vị (`deduplicate_findings`)

Nhiều công cụ quét khác nhau thường báo cùng một nguyên nhân gốc trên nhiều URL hoặc IP. Nếu chỉ lấy "bản ghi đầu tiên gặp trong mảng", thứ tự quét thay đổi sẽ làm đổi kết quả báo cáo. `deduplicate_findings` loại bỏ hoàn toàn sự phụ thuộc thứ tự đó:

1. Xác thực từng `Finding` đối với `EvidenceChain` (đảm bảo mọi `evidence_id` có thật và khớp nội dung/digest, không trùng `finding_id`).
2. Kiểm tra liên kết `duplicate_of` tường minh: cấm tự trỏ chính nó, cấm trỏ tới ID không tồn tại, cấm dây chuyền `A -> B -> C` và cấm trỏ tới bản ghi `Draft`/`FalsePositive` chưa xác minh.
3. Tách riêng `Draft` và `FalsePositive` vào `excluded_non_actionable` (sắp xếp theo `finding_id` tăng dần).
4. Gom nhóm các bản ghi hợp lệ theo cặp khóa `((rule_id, root_cause_key, primary_component), is_open_risk)`: chữ ký kỹ thuật được chuẩn hóa chữ thường qua `fingerprint()`, còn `open_bucket = f.status.is_open_risk(f.retest.as_ref())` tách rạch ròi finding **còn mở** (`Verified`, `Retested(StillVulnerable)`, `Retested(PartiallyMitigated)`) khỏi finding **đã đóng** (`Retested(FixedVerified)`, `Remediated`, `AcceptedRisk`). Nhờ vậy, một bản `Retested(FixedVerified)` đã vá ở môi trường A không bao giờ vô tình đóng mất bản `Verified` đang mở của môi trường khác!
5. Trong từng nhóm, sắp xếp nội bộ theo `(verification_rank giảm dần, cvss_score giảm dần, finding_id tăng dần)` để chọn đúng một bản ghi đại diện bất biến theo hoán vị.
6. Gộp toàn bộ `evidence_refs` (báo lỗi `DeduplicationConflict` nếu cùng `evidence_id` nhưng sai lệch nội dung/digest), `affected_assets`, `citation_ids`, `merged_duplicate_ids`, bảo toàn `ControlledLabExploited`, lấy mức criticality/exposure/CVSS cao nhất (trừ trường hợp bản chính đã `Retested` còn bản gộp chưa retest thì `preserve_retested_score` giữ nguyên `residual_vector` tồn dư!) rồi tính lại `BusinessPriority`.

### 5.3 Dấu vết cơ học trên bộ `F-101..F-105` (`State Trace`)

Khi `MockReportingLab::standard_engagement()` gọi `build_report()`, `deduplicate_findings` biến đổi 5 bản ghi đầu vào bất kể bạn đưa vào theo thứ tự xuôi `[F-101..F-105]` hay đảo ngược `[F-105..F-101]` như sau:

```text
Đầu vào (5 findings):
  F-101 [Verified,  AUTHZ-ADMIN-BYPASS,   EV-001, Core+Internet,  CVSS 9.8] ──┐
  F-102 [Duplicate -> F-101,              EV-002, 10.42.0.15]               ──┼─► Gộp thành canonical F-101
  F-103 [Verified,  DEV-SANDBOX-CONSOLE,  EV-003, Sandbox+Lab,    CVSS 9.8] ────► Canonical F-103 (P3-Scheduled)
  F-104 [Verified,  WEB-MISSING-CSP,      EV-004, Core+Internet,  CVSS 6.1] ────► Canonical F-104 (P1-Immediate)
  F-105 [Draft,     BANNER-HEURISTIC,     EV-005, Internal+Auth,  CVSS 3.7] ────► Tách vào excluded_non_actionable

Kết quả sau sort_canonical_findings (open desc, priority desc, cvss desc, id asc):
  1. F-101 | P1-Immediate | 9.8 (Critical) | evidence_refs=[EV-001, EV-002] | assets=[10.42.0.15, api.corp.example] | merged=[F-102]
  2. F-104 | P1-Immediate | 6.1 (Medium)   | evidence_refs=[EV-004]         | assets=[portal.corp.example]
  3. F-103 | P3-Scheduled | 9.8 (Critical) | evidence_refs=[EV-003]         | assets=[sandbox.corp.example]
  Excluded: [(F-105, Draft)]
```

Chú ý một điểm cực kỳ giá trị trong thứ tự đầu ra: **`F-104` (`6.1 Medium`) đứng trên `F-103` (`9.8 Critical`)** vì `F-104` có `business_priority = P1-Immediate` trong khi `F-103` nằm trong `DevSandbox + IsolatedLabOnly` nên là `P3-Scheduled`.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét ba tình huống liên quan đến chuỗi bằng chứng và khử trùng lặp `Finding`:
1. Vì sao `EvidenceRef::from_raw_capture` chạy `redact_sensitive_text` **trước** khi tính `artifact_sha256`? Nếu kẻ xấu chỉnh một ký tự trong `redacted_excerpt` của `EV-001` sau khi đã nạp vào `EvidenceChain`, `Report::validate()` chặn ở tầng nào?
2. Chuyện gì xảy ra nếu một kỹ sư: (a) tạo `Finding` ở trạng thái `Draft` rồi gọi `set_exploitation_claim(ExploitationClaim::ControlledLabExploited { ... })`, hoặc (b) chuyển một `Finding` đang `Verified` có `ControlledLabExploited` sang `FindingStatus::FalsePositive` bằng `transition_status`?
3. Giả sử hai `Finding` cùng `(rule_id, root_cause_key, primary_component)`: bản `F-201` đã `Retested(FixedVerified)` ở máy chủ thứ nhất, còn bản `F-202` mới phát hiện ở trạng thái `Verified` trên máy chủ thứ hai. Tại sao `deduplicate_findings` không gộp `F-202` vào `F-201`, và điều gì xảy ra nếu `F-201` và `F-202` cùng tham chiếu `EV-X` nhưng khác `redacted_excerpt`?

- **Phân tích**:
  1. Nếu băm `raw_payload` trước khi che, mã `artifact_sha256` công khai trong báo cáo có thể bị dùng làm oracle kiểm tra ngoại tuyến mật khẩu/token ngắn (ví dụ brute-force token ngắn). Băm `redacted_excerpt` bảo đảm `artifact_sha256` chỉ niêm phong phần nội dung đã làm sạch và kiểm chứng được bởi người nhận báo cáo. Nếu ai đó sửa `redacted_excerpt` mà không đổi digest, `EvidenceRef::validate()` phát hiện `artifact_sha256` không khớp ngay; nếu sửa cả `artifact_sha256` lẫn `redacted_excerpt`, `Report::validate()` sẽ bắt mismatch giữa `evidence_refs` và `evidence_manifest` hoặc mismatch `input_digest_sha256`, còn `EvidenceChain::verify_integrity()` bắt đứt `chain_hash`.
  2. Cả hai thao tác đều bị từ chối với `Err(ReportingError::UnverifiedExploitationClaim(_))`: ở (a) vì `!self.status.is_verified_family()`, và ở (b) vì `transition_status` cấm chuyển sang trạng thái ngoài nhóm `Verified` (`Draft`/`Duplicate`/`FalsePositive`) khi `exploitation_claim` vẫn là `ControlledLabExploited`.
  3. `deduplicate_findings` dùng khóa nhóm `((rule_id, root_cause_key, primary_component), open_bucket)` với `open_bucket = f.status.is_open_risk(f.retest.as_ref())`. Vì `F-201` (`Retested(FixedVerified)`) có `open_bucket == false` còn `F-202` (`Verified`) có `open_bucket == true`, chúng nằm ở hai nhóm tách biệt để rủi ro mở của `F-202` không bị đóng oan. Nếu hai bản ghi cùng nhóm dùng chung `evidence_id` nhưng nội dung hoặc digest khác nhau (`existing != ev`), `merge_evidence_vecs` lập tức dừng và trả `Err(ReportingError::DeduplicationConflict(_))`.
</details>

---

## 6. CVSS v3.1 Base Score Chuẩn FIRST.org & `BusinessPriority`

Tiêu chuẩn **FIRST.org CVSS v3.1** định nghĩa điểm Base từ tám metric cơ sở theo đúng thứ tự chuẩn:

$$\text{AV} \to \text{AC} \to \text{PR} \to \text{UI} \to \text{S} \to \text{C} \to \text{I} \to \text{A}$$

| Metric | Mã hợp lệ & Trọng số chuẩn FIRST.org CVSS v3.1 |
|---|---|
| Attack Vector (`AV`) | `N` = `0.85` · `A` = `0.62` · `L` = `0.55` · `P` = `0.20` |
| Attack Complexity (`AC`) | `L` = `0.77` · `H` = `0.44` |
| Privileges Required (`PR`) | `N` = `0.85` · `L` = `0.62` (`S:U`) / `0.68` (`S:C`) · `H` = `0.27` (`S:U`) / `0.50` (`S:C`) |
| User Interaction (`UI`) | `N` = `0.85` · `R` = `0.62` |
| Confidentiality / Integrity / Availability (`C`/`I`/`A`) | `H` = `0.56` · `L` = `0.22` · `N` = `0.00` |

### 6.1 Bộ phương trình CVSS v3.1 và mẹo tránh lỗi dấu phẩy động ở Appendix A

1. **Impact Sub-Score (ISS)**:
   $$\text{ISS} = 1 - (1 - \text{C}) \times (1 - \text{I}) \times (1 - \text{A})$$
2. **Impact**:
   - Nếu `Scope` là Unchanged (`S:U`):
     $$\text{Impact} = 6.42 \times \text{ISS}$$
   - Nếu `Scope` là Changed (`S:C`):
     $$\text{Impact} = 7.52 \times (\text{ISS} - 0.029) - 3.25 \times (\text{ISS} - 0.02)^{15}$$
3. **Exploitability**:
   $$\text{Exploitability} = 8.22 \times \text{AV} \times \text{AC} \times \text{PR} \times \text{UI}$$
4. **Base Score**: nếu $\text{Impact} \le 0$ thì điểm là `0.0`; ngược lại với `S:U` là $\text{Roundup}(\min(\text{Impact} + \text{Exploitability}, 10))$ và với `S:C` là $\text{Roundup}(\min(1.08 \times (\text{Impact} + \text{Exploitability}), 10))$.

> **Cạm bẫy float trong Appendix A:** nếu cài `Roundup(x)` bằng `(x * 10.0).ceil() / 10.0`, lỗi biểu diễn IEEE 754 khiến `0.1 + 0.2 = 0.30000000000000004` bị làm tròn vống lên `0.4` thay vì `0.3`! Vì vậy Appendix A của FIRST.org yêu cầu nhân `input * 100_000.0`, làm tròn thành số nguyên gần nhất (`int_input`), chỉ tăng bậc khi `int_input % 10_000 != 0` và lưu `score_tenths: u8` (`0..=100`) để mọi phép so sánh và sắp xếp hoàn toàn chính xác.

| Vector CVSS v3.1 kiểm chứng | Điểm chuẩn (`score_tenths`) | Severity chuẩn | Ghi chú |
|---|---:|---|---|
| `AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H` | `9.8` (`98`) | `Critical` | Vector chuẩn RCE/AuthZ qua mạng không xác thực |
| `CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:C/C:H/I:H/A:H` | `10.0` (`100`) | `Critical` | Scope Changed đẩy kịch trần |
| `CVSS:3.1/AV:N/AC:L/PR:H/UI:N/S:C/C:H/I:H/A:H` | `9.1` (`91`) | `Critical` | So sánh trực tiếp tác động tăng trọng số `PR:H` khi `S:C` |
| `CVSS:3.1/AV:N/AC:L/PR:H/UI:N/S:U/C:H/I:H/A:H` | `7.2` (`72`) | `High` | Cùng vector trên nhưng `S:U` làm `PR:H = 0.27` |
| `CVSS:3.1/AV:L/AC:L/PR:N/UI:R/S:U/C:H/I:H/A:H` | `7.8` (`78`) | `High` | Cục bộ + tương tác người dùng |
| `CVSS:3.1/AV:N/AC:L/PR:N/UI:R/S:C/C:L/I:L/A:N` | `6.1` (`61`) | `Medium` | Điển hình Stored/Reflected XSS vượt origin |
| `CVSS:3.1/AV:P/AC:H/PR:H/UI:R/S:U/C:L/I:N/A:N` | `1.6` (`16`) | `Low` | Đòi hỏi tiếp cận vật lý + nhiều điều kiện |
| `CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:N` | `0.0` (`0`) | `None` | Không tác động C/I/A |

### 6.2 Phân biệt `CvssSeverity` với `BusinessPriority`

CVSS đo mức độ nghiêm trọng kỹ thuật **độc lập với tài sản**. Một lỗ hổng `9.8 Critical` nằm trong container sandbox cô lập không dữ liệu thật (`DevSandbox` + `IsolatedLabOnly`) có thể chỉ được xếp lịch `P3-Scheduled`, trong khi một lỗ hổng `6.1 Medium` trên hệ thống lõi định danh công khai Internet (`CoreIdentityOrRevenue` + `InternetFacing`) được `compute_business_priority` đẩy lên `P1-Immediate`. `Finding::validate()` và `Report::validate()` buộc trường `business_priority` luôn khớp công thức tính để không ai tự ý sửa nhãn ưu tiên.

### 6.3 Giải tay từng bước hai vector chuẩn & ma trận `BusinessPriority`

Để kiểm chứng các công thức trên bằng tay, ta lần lượt tính hai cặp vector quan trọng nhất trong `code/ch111`:

1. **Vector chuẩn `F-101` (`AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H`)**:
   - $\text{ISS} = 1 - (1 - 0.56)^3 = 1 - 0.44^3 = 1 - 0.085184 = 0.914816$
   - $\text{Impact} = 6.42 \times 0.914816 = 5.87311872$
   - $\text{Exploitability} = 8.22 \times 0.85 \times 0.77 \times 0.85 \times 0.85 = 3.88703955$
   - Tổng trước làm tròn: $5.87311872 + 3.88703955 = 9.76015827$
   - Qua `roundup_cvss31_tenths(9.76015827)`: $\text{int\_input} = 976\,016$; vì $976\,016 \bmod 10\,000 = 6\,016 \ne 0$, kết quả là $(976\,016 / 10\,000) + 1 = 98 \to \mathbf{9.8}$ (`Critical`).

2. **Tác động của `Scope Changed` lên cùng vector `PR:H` (`S:U` vs `S:C`)**:
   - Khi `S:U` (`CVSS:3.1/AV:N/AC:L/PR:H/UI:N/S:U/C:H/I:H/A:H`): $\text{Impact} = 5.87311872$, $\text{PR} = 0.27 \implies \text{Exploitability} = 8.22 \times 0.85 \times 0.77 \times 0.27 \times 0.85 = 1.23470668$. Tổng $= 7.1078254 \to \text{Roundup} = \mathbf{7.2}$ (`High`).
   - Khi `S:C` (`CVSS:3.1/AV:N/AC:L/PR:H/UI:N/S:C/C:H/I:H/A:H`):
     - $\text{Impact} = 7.52 \times (0.914816 - 0.029) - 3.25 \times (0.914816 - 0.02)^{15} \approx 6.661336 - 3.25 \times 0.188643 \approx 6.048246$
     - $\text{PR}$ nhảy từ `0.27` lên `0.50` $\implies \text{Exploitability} = 8.22 \times 0.85 \times 0.77 \times 0.50 \times 0.85 = 2.28649388$
     - Nhân hệ số `1.08`: $1.08 \times (6.048246 + 2.286494) = 9.001519 \to \text{int\_input} = 900\,152 \to \text{Roundup} = \mathbf{9.1}$ (`Critical`)!

3. **Ánh xạ `compute_business_priority` (`sev_pts + crit_adj + exp_adj`)**:
   - Điểm cơ sở: `None -> P4` ngay; `Low=1`, `Medium=2`, `High=3`, `Critical=4`.
   - Điều chỉnh tài sản (`crit_adj`): `DevSandbox = -2`, `InternalTool = 0`, `CoreIdentityOrRevenue = +1`.
   - Điều chỉnh phơi lộ (`exp_adj`): `IsolatedLabOnly = -1`, `AuthenticatedInternal = 0`, `InternetFacing = +1`.
   - Ngưỡng phân tầng: `>= 4 -> P1-Immediate`, `3 -> P2-Accelerated`, `1..=2 -> P3-Scheduled`, `<= 0 -> P4-Backlog`.
   - Đối chiếu ba finding chuẩn: `F-101` ($4+1+1=6 \to$ `P1`), `F-104` ($2+1+1=4 \to$ `P1`), `F-103` ($4-2-1=1 \to$ `P3`).

---

## 7. Trình kết xuất Báo cáo Tất định (`Report`, `ReportRenderer`)

Một báo cáo chuyên nghiệp cần phục vụ cả hai nhóm người đọc:

- **`render_executive_markdown`**: tóm tắt điều hành (metadata ủy quyền, hạn lưu giữ/xóa, bảng đếm theo mức độ, danh sách xếp hạng ưu tiên) mà không làm loãng người đọc quản lý bằng chi tiết kỹ thuật thô.
- **`render_technical_markdown`**: đầy đủ phạm vi, chứng nhận dọn dẹp (`CleanupAttestation`), từng phát hiện kèm tài sản ảnh hưởng, danh sách duplicate đã gộp, bước tái hiện trong lab, impact, remediation, cleanup, detection, bằng chứng SHA-256, lịch sử retest và trích dẫn chuẩn (`citations`).
- **`render_json`**: đầu ra JSON tất định có cấu trúc đầy đủ (`schema_version = "1.0.0"`, `input_digest_sha256` bao phủ toàn bộ nội dung báo cáo, `excluded_non_actionable`, `findings`, `retest`, `citations`).

Cả bốn hàm render (`render_json`, `render_executive_markdown`, `render_technical_markdown`, `render_markdown`) đều gọi `report.validate()?` trước khi xuất chuỗi, bảo đảm không bao giờ render ra một báo cáo chưa kiểm chứng, thiếu `CleanupAttestation`, lệch `ExecutiveSummary`, sai `input_digest_sha256` hoặc chứa secret thô.

### 7.1 Thứ tự thoát ký tự chống Markdown/JSON Injection & Toàn vẹn Digest

Nếu dữ liệu kiểm thử (ví dụ banner HTTP, tiêu đề finding hoặc tên endpoint) chứa ký tự điều khiển hay cú pháp đánh dấu, trình kết xuất thiếu phòng vệ sẽ bị **chèn cấu trúc giả (report injection)**:
- **`escape_json_string`**: bọc ngoặc kép, thoát `"` và `\` trước, chuyển `\n`, `\r`, `\t` và mã hóa mọi byte điều khiển `< 0x20` (như `\x07`) thành dạng `\u0007` chuẩn RFC 8259.
- **`escape_markdown_inline`**: thoát dấu gạch chéo ngược `\` **trước tiên** cùng 12 ký tự định dạng/tiền tệ (`*`, `_`, `[`, `]`, `<`, `>`, `|`, `&`, `#`, `~`, dấu backtick và ký hiệu tiền tệ USD) để chuỗi nhập từ máy quét không thể tạo cột bảng giả hay chèn thẻ HTML `<script>`.
- **`escape_markdown_block`**: chạy `escape_markdown_inline` xong vẫn kiểm tra thêm tiền tố đầu dòng của đoạn (`-`, `+`, hoặc số thứ tự `1.`, `1)`) để đoạn văn xuôi `executive_narrative` / `methodology_overview` không biến thành danh sách đánh số ngoài ý muốn.
- **`escape_markdown_code`**: dành riêng cho chuỗi nằm trong cặp backtick đơn của Markdown, đổi ký tự backtick thành dấu nháy đơn `'` và chuyển ký tự xuống dòng thành khoảng trắng để không bao giờ đóng sớm vùng mã inline.
- **`Report::compute_digest()`**: đóng khung độ dài `push_lp` qua toàn bộ metadata, `cleanup_attestation`, `scope_summary`, mọi trường của từng `Finding` (kể cả `retest`), `excluded_non_actionable_ids`, `evidence_manifest` và `citations`, rồi tính SHA-256. Sửa một chữ cái ở `remediation` khiến `report.validate()` trả ngay `Err(ReportingError::ReportSchemaInvalid(_))`.

---

## 8. Quy trình Tái Kiểm Thử (`Retest`), Pháp lý & Đạo đức Vận hành

- **Tái kiểm thử có bằng chứng (`Engagement::apply_retest`)**: chỉ chạy khi engagement đã chuyển sang pha `Retest`, yêu cầu bằng chứng mới `captured_at_utc >=` mốc bằng chứng mới nhất trước đó của finding, không chấp nhận ghi chú trống hoặc secret thô, và phân rõ ba kết quả: `FixedVerified` (đóng rủi ro mở), `PartiallyMitigated { residual_vector }` (cập nhật CVSS tồn dư và tính lại `BusinessPriority`) hoặc `StillVulnerable` (vẫn giữ trạng thái rủi ro mở).
- **Công bố có trách nhiệm & Hủy dữ liệu (`DisclosurePolicy` + `evaluate_retention`)**: mọi liên hệ đều dùng địa chỉ vai trò tổ chức thuộc `.example` (không thu thập PII cá nhân), tôn trọng cửa sổ phối hợp khắc phục (`coordination_window_days` / `embargo_until_utc`) và kiểm tra trạng thái lưu giữ để bảo đảm xóa sạch dữ liệu kiểm thử đúng hạn.

### 8.1 Dấu vết State Trace cho `Retest` & Đánh giá Lưu giữ Dữ liệu

Theo dõi diễn biến trạng thái trong `main()` (`L4710–L4733`) sau khi `MockReportingLab::standard_engagement()` đã xuất báo cáo ban đầu:

```text
1. eng.advance_phase(EngagementPhase::Retest, "2026-02-13T09:50:00Z", "operator")
   └── audit_log[9]: PhaseTransition (Report -> Retest)
2. eng.apply_retest("F-101", EV-RETEST-101 @ 2026-02-13T10:00:00Z, FixedVerified, ...)
   ├── kiểm tra halted_by == None, phase == Retest, 2026-02-13T10:00:00Z >= 2026-02-05T09:11:00Z
   ├── evidence_chain.append(EV-RETEST-101)  --> sequence=5
   ├── F-101.status = Retested; F-101.retest = Some(FixedVerified); F-101.is_open_risk = false
   └── audit_log[10]: FindingRetested (F-101)
3. eng.build_report("2026-02-13T10:30:00Z", "Báo cáo sau tái kiểm thử")
   ├── executive_summary.retested_fixed_count = 1
   ├── F-101 có F-102 (Duplicate) gộp từ đầu -> giữ đủ [EV-001, EV-002, EV-RETEST-101]
   └── input_digest_sha256[..16] = "124f45b5cecae2fb"
```

Cơ chế `evaluate_retention(check_at_utc)` ánh xạ tuyến tính bốn giai đoạn tuân thủ `DataHandlingPolicy`:
- Nếu `self.data_purged == true`: luôn trả `PurgedConfirmed` (kể cả khi kiểm tra sau hạn xóa, miễn dữ liệu đã hủy).
- Nếu `check_at_utc <= window_end_utc` (`2026-02-14T23:59:59Z`): `ActiveWindow`.
- Nếu `window_end_utc < check_at_utc <= deletion_deadline_utc` (`2026-05-15T23:59:59Z`): `WithinRetentionPeriod`.
- Nếu `check_at_utc > deletion_deadline_utc` mà `data_purged == false`: `DeletionRequiredNow` (báo hiệu cần xóa ngay để tuân thủ hợp đồng).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xét ba tình huống về CVSS v3.1, phân loại ưu tiên và tái kiểm thử:
1. Vì sao công thức đơn giản `(x * 10.0).ceil() / 10.0` cho kết quả sai với `x = 0.1 + 0.2`, trong khi `roundup_cvss31_tenths(0.1 + 0.2)` trả về `3` (`0.3`)?
2. Tại sao trong `MockReportingLab::standard_engagement()`, `F-104` (`CVSS 6.1 Medium`) được xếp `P1-Immediate` đứng trước `F-103` (`CVSS 9.8 Critical`, `P3-Scheduled`)? Chuyện gì xảy ra nếu biên tập viên sửa tay `f103.business_priority = BusinessPriority::P1Immediate` trước khi gọi `ReportRenderer::render_json`?
3. Giả sử `F-104` được gọi `apply_retest` với `RetestOutcome::PartiallyMitigated { residual_vector }` (`CVSS 2.0 Low`), nhưng trong mảng `raw_findings` còn một bản ghi khác cùng `(rule_id, root_cause_key, primary_component)` đang ở trạng thái `Verified` (`CVSS 6.1 Medium`, `retest: None`). Trong `deduplicate_findings`, bản ghi nào làm đại diện và điểm tồn dư `2.0` của `F-104` có bị ghi đè ngược thành `6.1` không?

- **Phân tích**:
  1. Trong chuẩn IEEE 754 `f64`, `0.1 + 0.2 = 0.30000000000000004`; nhân `10.0` thành `3.0000000000000004` rồi gọi `.ceil()` sẽ vọt lên `4.0` (`0.4`). Hàm `roundup_cvss31_tenths` theo Appendix A nhân `100_000.0` rồi `.round()` thành số nguyên `30_000`; vì `30_000 % 10_000 == 0` nên giữ nguyên `30_000 / 10_000 = 3` (`0.3`).
  2. `compute_business_priority` tính `rank = sev_pts + crit_adj + exp_adj`: `F-104` nằm trên `CoreIdentityOrRevenue (+1)` và `InternetFacing (+1)` nên $2 + 1 + 1 = 4 \ge 4 \implies$ `P1-Immediate`, còn `F-103` nằm trong `DevSandbox (-2)` và `IsolatedLabOnly (-1)` nên $4 - 2 - 1 = 1 \implies$ `P3-Scheduled`. Nếu sửa tay `business_priority`, `ReportRenderer::render_json` gọi `report.validate()?`, kích hoạt `Finding::validate_shape()` và từ chối bằng `Err(ReportingError::ReportSchemaInvalid(_))`.
  3. Cả `F-104` (`Retested(PartiallyMitigated)`) và bản `Verified` kia đều có `is_open_risk == true`, nên chúng rơi vào cùng nhóm. `F-104` có `verification_rank() = 6` (`Retested`) lớn hơn `3` (`Verified`), nên `F-104` được chọn làm bản chính (`canonical`). Khi gộp bản `Verified` chưa retest vào `F-104`, điều kiện `preserve_retested_score = canonical.status == FindingStatus::Retested && other.retest.is_none()` bằng `true`, ngăn không cho `other.cvss_vector` (`6.1`) ghi đè lên `residual_vector` (`2.0`) đã tái kiểm thử của `F-104`.
</details>

---

## 9. Đối chiếu Liên ngôn ngữ & Chuẩn mực `Effective Rust 2024`

### 9.1 Bảng đối chiếu liên ngôn ngữ & kiến trúc

Bảng dưới đây đối chiếu cách tiếp cận thiết kế hệ thống quản trị–báo cáo `ch111` bằng Rust 2024 thuần `std` với `Python`, `Go` và `C / C++`:

| Khía cạnh thiết kế | `Python` (script tự động báo cáo) | `Go` (CLI kiểm thử & export) | `C / C++` (công cụ hệ thống) | `Rust 2024` (`crate ch111`) |
|---|---|---|---|---|
| **Thực thi cổng RoE & Scope trước module** | Dựa vào decorator hoặc `if` rời rạc; dễ sót nhánh gọi HTTP/scanner khi thêm plugin | `interface` dễ bị caller bỏ qua cổng kiểm tra nếu gọi thẳng hàm thực thi | Con trỏ hàm thiếu cơ chế đóng gói cổng kiểm tra; lỗi thứ tự Allow/Deny dễ trượt qua | `execute_module_step` ép mọi closure đi qua đủ 9 cổng RoE/Scope/HITL trước khi chạy |
| **CVSS v3.1 & Làm tròn Appendix A** | Thường viết `math.ceil(x * 10) / 10` dẫn tới sai số `0.1 + 0.2 -> 0.4` | `math.Ceil(x*10)/10` mắc lỗi IEEE 754 tương tự nếu không tự nhân `100_000` | `ceil(x * 10.0)` dễ lệch kết quả theo cờ tối ưu hóa trình biên dịch (`-ffast-math`) | `roundup_cvss31_tenths` nhân `100_000` thành `u64` và lưu `score_tenths: u8` tất định |
| **Redaction & Chống lọt Secret/PII** | Thường làm ở bước xuất template cuối cùng; dữ liệu trung gian và hash vẫn chứa secret thô | Phải tự rà regex ở từng struct; dễ sót một trường như `verifier_note` hay `citation` | Khó phân tích span UTF-8 an toàn khi thay chuỗi độ dài khác nhau trên bộ đệm tĩnh | `from_raw_capture` che trước khi băm; `validate_no_raw_secret` phủ toàn bộ RoE, Finding, Audit & Report |
| **Thứ tự tất định & Khử trùng lặp** | `set` hoặc thứ tự trả về bất đồng bộ làm thay đổi bản đại diện và thứ tự asset | Duyệt `map[string]T` bị runtime Go **xáo trộn ngẫu nhiên**, phá vỡ diff báo cáo | `std::unordered_map` phụ thuộc địa chỉ bộ nhớ; dễ mất bằng chứng khi gộp bản trùng | `BTreeMap`/`BTreeSet` toàn phần + khóa chuẩn `(verification_rank, cvss, id)` độc lập hoán vị |
| **Chống sửa lén & Trạng thái hợp lệ** | Dùng chuỗi trạng thái tự do (`"draft"`, `"exploited"`) nên dễ phóng đại nhầm finding chưa xác minh | Struct công khai cho phép sửa `Status` mà không kiểm tra `EvidenceRefs` đi kèm | Không có enum đại số khóa chuyển trạng thái; dễ quên `CleanupAttestation` trước khi xuất | `FindingStatus`, `EngagementPhase`, `ExploitationClaim` ép bất biến ở tầng API và digest SHA-256 |

### 9.2 Hộp Đối mẫu (`❌`) vs Chuẩn mực `Effective Rust 2024` (`✅`)

Năm cặp đối mẫu dưới đây minh họa các sai lầm hay gặp nhất khi lập trình công cụ Methodology & Reporting:

**1. Làm tròn CVSS bằng `f64` thô vs Số nguyên nhân `100_000` theo Appendix A:**

```rust,ignore
// ❌ ĐỐI MẪU: Nhân 10.0 rồi ceil trực tiếp — dính bẫy IEEE 754 (0.1 + 0.2 => 0.4 thay vì 0.3)!
fn naive_roundup(x: f64) -> f64 {
    if x <= 0.0 { 0.0 } else { (x * 10.0).ceil() / 10.0 }
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Nhân 100_000, làm tròn nguyên rồi kiểm tra phần dư 10_000, lưu tenths (u8)
pub fn safe_roundup_tenths(input: f64) -> u8 {
    if input <= 0.0 {
        return 0;
    }
    let int_input = (input * 100_000.0).round() as u64;
    let tenths = if int_input.is_multiple_of(10_000) {
        int_input / 10_000
    } else {
        (int_input / 10_000) + 1
    };
    tenths.min(100) as u8
}
```

**2. Kiểm tra Allowlist trước Denylist & Băm payload thô trước khi Redact:**

```rust,ignore
// ❌ ĐỐI MẪU: Cho qua theo allow_subdomains_of trước nên payroll.corp.example lọt lưới,
// và tính sha256 trên raw_payload làm lộ dấu vân tay secret thô!
fn bad_gate(domain: &str, raw_payload: &str) -> bool {
    let allowed = domain.ends_with("corp.example");
    let _digest = sha256_hex(raw_payload.as_bytes());
    allowed && !domain.eq("payroll.corp.example")
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Deny luôn thắng Allow; redact trước khi tính digest SHA-256
pub fn check_domain_deny_first(
    domain: &str,
    denied_zones: &[&str],
    allowed_zones: &[&str],
) -> bool {
    let d = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let matches_zone = |zone: &str| d == zone || d.ends_with(&format!(".{zone}"));
    if denied_zones.iter().any(|z| matches_zone(z)) {
        return false;
    }
    allowed_zones.iter().any(|z| matches_zone(z))
}
```

**3. Nối chuỗi trực tiếp khi băm & Dùng `HashMap` làm xáo trộn JSON/Markdown:**

```rust,ignore
// ❌ ĐỐI MẪU: Nối trực tiếp "|" gây va chạm ranh giới trường và HashMap phá tính tất định!
use std::collections::HashMap;
fn bad_audit_payload(actor: &str, detail: &str, meta: &HashMap<String, String>) -> String {
    let mut s = format!("{actor}|{detail}");
    for (k, v) in meta { s.push_str(&format!("|{k}={v}")); }
    s
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Đóng khung độ dài `len:field;` và dùng BTreeMap cho thứ tự khóa cố định
use std::collections::BTreeMap;
use std::fmt::Write;

pub fn push_length_prefixed(buf: &mut String, field: &str) {
    let _ = write!(buf, "{}:{field};", field.len());
}

pub fn canonical_meta_payload(actor: &str, detail: &str, meta: &BTreeMap<String, String>) -> String {
    let mut buf = String::new();
    push_length_prefixed(&mut buf, actor);
    push_length_prefixed(&mut buf, detail);
    for (k, v) in meta {
        push_length_prefixed(&mut buf, k);
        push_length_prefixed(&mut buf, v);
    }
    buf
}
```

**4. Cho phép gắn `ControlledLabExploited` tự do & Gộp chung finding mở/đóng khi Dedup:**
- ❌ **Đối mẫu**: Khai báo hàm khởi tạo hoặc cập nhật `finding.exploited = true;` không đối chiếu `status`, và gom trùng lặp chỉ theo `(rule_id, root_cause_key, primary_component)`. Nếu bản `F-201` ở server A đã `Retested(FixedVerified)`, bản `F-202` mới phát hiện (`Verified`) bị gộp chung sẽ biến mất khỏi danh sách rủi ro mở!
- ✅ **Chuẩn mực**: Dùng phương thức có kiểm soát (`set_exploitation_claim`) buộc `status.is_verified_family() && evidence_refs.contains(proof_id)` và đánh khóa nhóm `((rule_id, root_cause_key, primary_component), status.is_open_risk(retest))` để tách rạch ròi rủi ro còn mở với rủi ro đã đóng.

**5. Thoát ký tự Markdown sai thứ tự & Quên kiểm tra tiền tố block (`-`, `1.`):**
- ❌ **Đối mẫu**: Thay `|` thành `\|` rồi mới thay `\` thành `\\`, khiến `a|b` biến thành `a\\|b` (dấu `\` thoát chính nó, còn `|` lại tách cột bảng!). Tương tự, bỏ qua tiền tố `- ` hoặc `1. ` ở đầu `executive_narrative` cho phép chuỗi nhập biến thành mục danh sách giả.
- ✅ **Chuẩn mực**: Trong `escape_markdown_inline`, thoát `\` **trước** toàn bộ ký tự đặc biệt còn lại; trong `escape_markdown_block`, xử lý thêm tiền tố `-`, `+`, `1.`, `1)` ngay đầu dòng.

---

## 10. Mã nguồn minh họa thực chiến (`code/ch111`)

### 10.1 Bản đồ phân hệ & Public API trong `code/ch111/src/main.rs`

Mã nguồn đầy đủ nằm tại [code/ch111/src/main.rs](code/ch111/src/main.rs) (`6.307` dòng, `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]`, `46` unit test tất định), manifest tại [code/ch111/Cargo.toml](code/ch111/Cargo.toml). Bảng dưới đây định vị trọn vẹn các phân hệ theo phạm vi dòng:

| Phân hệ trong `code/ch111/src/main.rs` | Phạm vi dòng | Kiểu dữ liệu & Hàm trọng tâm | Vai trò cốt lõi |
|---|---|---|---|
| **0. Băm SHA-256 & Đóng khung** | `L34–L119` | `sha256_hex`, `push_lp` | Triển khai FIPS 180-4 thuần `std` và mã hóa độ dài `len:field;` chống va chạm biên |
| **1. Lỗi, Validators & Redaction** | `L121–L793` | `ReportingError` (`24` biến thể), `normalize_example_domain`, `parse_strict_ipv4`, `parse_rfc1918_cidr`, `is_valid_iso8601_utc`, `normalize_synthetic_source`, `redact_sensitive_text`, `validate_no_raw_secret` | Chuẩn hóa `.example` / RFC 1918 / UTC / `virtual://` và lọc secret/PII nhiều định dạng |
| **2. Scope, RoE & Pha 8 bước** | `L795–L1378` | `TargetAsset`, `ThirdPartyAuthorization`, `Scope`, `RulesOfEngagement`, `EngagementPhase`, `AgentApprovalRecord`, `AuditLogEntry`, `CleanupAttestation`, `DataHandlingPolicy`, `DisclosurePolicy`, `RetentionDisposition` | Quản trị ủy quyền, thứ tự Deny > 3P > Allow, phê duyệt HITL, cổng dọn dẹp và lưu giữ dữ liệu |
| **3. Chuỗi Bằng chứng Niêm phong** | `L1380–L1589` | `EvidenceRef`, `EvidenceLink`, `EvidenceChain` | Redact trước khi băm SHA-256, nối chuỗi chống sửa lén và kiểm tra tính toàn vẹn |
| **4. CVSS v3.1 & Business Priority** | `L1591–L2040` | `AttackVector`..`ImpactMetric`, `CvssSeverity`, `roundup_cvss31_tenths`, `Cvss31Vector`, `Cvss31Score`, `AssetCriticality`, `ExposureContext`, `BusinessPriority`, `compute_business_priority` | Tính CVSS v3.1 chuẩn FIRST.org + Appendix A `Roundup` và tách khỏi mức ưu tiên kinh doanh |
| **5. Vòng đời `Finding` & Dedup** | `L2042–L2629` | `FindingStatus`, `ExploitationClaim`, `RetestOutcome`, `RetestRecord`, `StandardCitation`, `Finding`, `DeduplicationResult`, `deduplicate_findings` | Chặn gán khai thác khi chưa xác minh, khử trùng lặp độc lập hoán vị và giữ đủ bằng chứng |
| **6. `Report` & `ReportRenderer`** | `L2631–L3554` | `ExecutiveSummary`, `Report` (`compute_digest`, `validate`), `ReportRenderer` (`render_json`, `render_executive_markdown`, `render_technical_markdown`, `render_markdown`) | Kết xuất tất định đa góc nhìn kèm kiểm tra `schema_version`, digest SHA-256 và escape an toàn |
| **7. Bộ điều phối & Fixture Lab** | `L3556–L4734` | `Engagement`, `standard_citations`, `MockReportingLab::standard_engagement`, `main` | Thực thi 9 cổng trước module, ghi audit log, `apply_retest`, `evaluate_retention` và demo end-to-end |
| **8. Bộ kiểm thử đơn vị (`46` tests)** | `L4736–L6307` | `mod tests` (`test_cvss31_parser_rejects...` đến `test_roe_rejects_bad_window...`) | Bao phủ NIST SHA-256, RFC 2606/1918, bypass redaction, CVSS Appendix A, dedup, retest và escape |

### 10.2 Chạy thử demo và bộ kiểm thử

```bash
cd code
cargo run -p ch111 --locked
cargo test -p ch111 --locked
cargo clippy -p ch111 --all-targets --locked -- -D warnings
```

Hoặc kiểm chứng trực tiếp một tệp độc lập bằng `rustc` (Edition 2024, mọi cảnh báo đều coi là lỗi):

```bash
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch111 code/ch111/src/main.rs && /tmp/wf_ch111 && rm -f /tmp/wf_ch111
```

Output thực tế của demo:

```text
MockReportingLab — 100% synthetic governance, evidence chain, CVSS 3.1 & deterministic reporting
Out-of-scope gate: blocked=true; module_invocations=0
CVSS 3.1 check: std=9.8 (Critical) | scope_changed_high_pr=9.1 (Critical)
Report verified=3 excluded=1 f101_evidence=2 f101_priority=P1-Immediate f103_priority=P3-Scheduled replay_identical=true
Retest verified fixed=1 digest_prefix=124f45b5cecae2fb
```

Crate hiện có **46 unit test** bao phủ toàn bộ đường thành công, đường lỗi và trường hợp biên: băm SHA-256 khớp vector NIST, chuẩn hóa miền `.example` và CIDR RFC 1918 chặt, cô lập URI `virtual://`/`lab-sensor://`, 12 vector CVSS v3.1 chuẩn cùng `Roundup` Appendix A (`0.1 + 0.2 -> 0.3`), từ chối vector `CVSS:3.0` hoặc sai thứ tự metric, tách bạch `CvssSeverity` với `BusinessPriority`, ưu tiên Deny > 3P > Allow, chặn mọi bước ngoài scope/hết hạn/chưa phê duyệt HITL với `0` lần gọi module, tính nguyên tử của `advance_phase` / `StopConditionTrigger` và `AuditLogEntry` framing theo độ dài chống giả mạo, cổng `CleanupAttestation` chặn xuất báo cáo khi còn tàn dư, tự động redaction secret (kể cả JSON key/value, dấu cách trong ngoặc kép ở cả assignment lẫn `Bearer`, khoảng trắng/xuống dòng sau Bearer/=, nhiều khối PEM liên tiếp, JWT, email ngoài `.example`), từ chối mọi assertion `ControlledLabExploited` ở `Draft`/`FalsePositive`, bất biến hoán vị và tách nhóm mở/đóng của `deduplicate_findings`, cập nhật `Retest` bảo toàn điểm tồn dư khi gộp trùng lặp, `evaluate_retention`, và kiểm chứng toàn vẹn + escape block/inline/code + tất định trên cả JSON lẫn Markdown.

### 10.3 Bảng tra cứu compiler error thường gặp (`E0xxx`) & Chẩn đoán `rustc`

| Lỗi | Nguyên nhân hay gặp trong bài tập | Cách sửa |
|---|---|---|
| `E0308` — mismatched types | Truyền `&str` thay vì `TargetAsset::Domain("...".to_string())` vào `check_target` | Bọc chuỗi bằng `TargetAsset::Domain(...)` hoặc `TargetAsset::IpV4(...)` |
| `E0382` — use of moved value | Truyền `ev` vào `eng.add_evidence(ev)` rồi dùng tiếp `ev` trong `Finding` hoặc biến khác | Clone `ev.clone()` ở điểm chuyển sở hữu đầu tiên |
| `E0502` / `E0499` — cannot borrow as mutable | Đang mượn bất biến `&eng.findings` rồi gọi `&mut eng.apply_retest(...)` | Kết thúc phạm vi mượn đọc (hoặc clone trường cần kiểm tra) trước khi gọi phương thức `&mut self` |
| `E0599` — no method named `score` | Gọi `.score()` trên `&str` thay vì phân tích thành `Cvss31Vector` trước | Gọi `Cvss31Vector::parse(...)?.score()` |
| `E0603` — private field access | Cố truy cập trực tiếp `links` bên trong `EvidenceChain` từ bên ngoài crate/module | Dùng phương thức công khai `chain.links()` và `chain.get(id)` |
| `E0061` — wrong number of arguments | Quên tham số `at_utc: &str` khi gọi `scope.check_target(&target, at_utc)` | Bổ sung mốc thời gian ISO 8601 UTC hợp lệ cho kiểm tra chấp thuận bên thứ ba |
| `E0277` — `?` conversion error | Quên kiểu trả về `Result<(), Box<dyn std::error::Error>>` trong hàm bài tập dùng `?` | Khai báo chữ ký hàm trả `Result<(), Box<dyn std::error::Error>>` |
| `E0716` — temporary value dropped | Lấy lát cắt `&str` từ kết quả `render_json(&report)?` tạm không gán biến | Gán `let json = renderer.render_json(&report)?;` trước khi mượn tiếp |

#### Chẩn đoán đa dòng `rustc` thực tế & cách khắc phục

**Tình huống 1 — `E0308`: Truyền thẳng `&str` vào `Scope::check_target` thay vì `TargetAsset`**

```rust,ignore
fn check_host(scope: &Scope) -> Result<(), ReportingError> {
    scope.check_target("auth.corp.example", "2026-02-05T10:00:00Z")
}
```

```text
error[E0308]: mismatched types
  --> src/main.rs:2:24
   |
2  |     scope.check_target("auth.corp.example", "2026-02-05T10:00:00Z")
   |           ------------ ^^^^^^^^^^^^^^^^^^^ expected `&TargetAsset`, found `&str`
   |           |
   |           arguments to this method are incorrect
   |
   = note: expected reference `&TargetAsset`
              found reference `&'static str`
```

Cách sửa chuẩn: bọc đúng biến thể `TargetAsset::Domain("auth.corp.example".to_string())` (hoặc `TargetAsset::IpV4(...)`) và truyền tham chiếu `&target` vào `check_target`.

**Tình huống 2 — `E0502`: Mượn bất biến `&eng.findings` chồng lấn lên lời gọi `&mut eng.apply_retest(...)`**

```rust,ignore
fn inspect_and_retest(eng: &mut Engagement, ev: EvidenceRef) -> Result<(), ReportingError> {
    let f101 = eng.findings.iter().find(|f| f.finding_id == "F-101").unwrap();
    eng.apply_retest("F-101", ev, RetestOutcome::FixedVerified, "fixed", "verifier")?;
    println!("trạng thái cũ: {:?}", f101.status);
    Ok(())
}
```

```text
error[E0502]: cannot borrow `*eng` as mutable because it is also borrowed as immutable
 --> src/main.rs:3:5
  |
2 |     let f101 = eng.findings.iter().find(|f| f.finding_id == "F-101").unwrap();
  |                ------------ immutable borrow occurs here
3 |     eng.apply_retest("F-101", ev, RetestOutcome::FixedVerified, "fixed", "verifier")?;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
4 |     println!("trạng thái cũ: {:?}", f101.status);
  |                                     ----------- immutable borrow later used here
```

Cách sửa chuẩn (Non-Lexical Lifetimes): sao chép giá trị nhỏ (`let old_status = eng.findings.iter()...map(|f| f.status)...;`) để kết thúc vùng mượn `&eng.findings` trước khi gọi `eng.apply_retest(...)`.

**Tình huống 3 — `E0382`: Dùng lại `EvidenceRef` sau khi đã move vào `add_evidence`**

```rust,ignore
fn attach_evidence(eng: &mut Engagement, ev: EvidenceRef) -> Result<Vec<EvidenceRef>, ReportingError> {
    eng.add_evidence(ev)?;
    Ok(vec![ev])
}
```

```text
error[E0382]: use of moved value: `ev`
 --> src/main.rs:3:13
  |
1 | fn attach_evidence(eng: &mut Engagement, ev: EvidenceRef) -> Result<Vec<EvidenceRef>, ReportingError> {
  |                                          -- move occurs because `ev` has type `EvidenceRef`, which does not implement the `Copy` trait
2 |     eng.add_evidence(ev)?;
  |                      -- value moved here
3 |     Ok(vec![ev])
  |             ^^ value used here after move
```

Cách sửa chuẩn: truyền `ev.clone()` ở điểm chuyển sở hữu đầu tiên (`eng.add_evidence(ev.clone())?;`) để `ev` còn nguyên vẹn đưa vào `Finding.evidence_refs`.

---

## 11. Bài tập rèn luyện

### Bài 1 — Thực thi cổng `Scope`, văn bản ủy quyền và `StopConditionTrigger`

Viết hàm `pub fn exercise_roe_scope_and_stop_gate() -> Result<(), Box<dyn std::error::Error>>`:
1. Khởi tạo `MockReportingLab::standard_engagement()?` và chứng minh `check_target` cho phép `auth.corp.example` nhưng từ chối `payroll.corp.example` (`OutOfScope`) và `legacy-sso.vendor.example` (`ThirdPartyConsentMissing`).
2. Chuyển bản sao sang pha `Recon`, thử chạy `execute_module_step` nhắm `payroll.corp.example`, xác nhận trả `Err(ReportingError::OutOfScope(_))` và số lần gọi closure thực tế bằng `0`.
3. Gọi `trigger_stop_condition` với `StopConditionTrigger::EmergencyClientAbort`, sau đó chứng minh cả `advance_phase(EngagementPhase::Retest, ...)` lẫn `verify_audit_log()` hoạt động đúng thiết kế (bước mới bị chặn ngay lập tức, nhật ký audit vẫn nguyên vẹn).

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `eng.scope.check_target(&TargetAsset::Domain(...), "2026-02-05T10:00:00Z")` và biến đếm `let mut module_calls = 0usize;` bên trong closure truyền vào `execute_module_step`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_roe_scope_and_stop_gate() -> Result<(), Box<dyn std::error::Error>> {
    let mut eng = MockReportingLab::standard_engagement()?;
    let at = "2026-02-05T10:00:00Z";

    assert!(
        eng.scope
            .check_target(&TargetAsset::Domain("auth.corp.example".to_string()), at)
            .is_ok()
    );
    assert!(matches!(
        eng.scope
            .check_target(&TargetAsset::Domain("payroll.corp.example".to_string()), at),
        Err(ReportingError::OutOfScope(_))
    ));
    assert!(matches!(
        eng.scope
            .check_target(&TargetAsset::Domain("legacy-sso.vendor.example".to_string()), at),
        Err(ReportingError::ThirdPartyConsentMissing(_))
    ));

    let mut oos_eng = eng.clone();
    oos_eng.phase = EngagementPhase::Recon;
    let mut module_calls = 0usize;
    let step_res = oos_eng.execute_module_step(
        &ModuleStepRequest {
            step_id: "ex1-oos".to_string(),
            actor: "recon-agent".to_string(),
            method: TestingMethod::PassiveRecon,
            target: TargetAsset::Domain("payroll.corp.example".to_string()),
            timestamp_utc: "2026-02-05T10:05:00Z".to_string(),
            prohibited_action: None,
        },
        |_| {
            module_calls += 1;
            Ok("unreachable".to_string())
        },
    );
    assert!(matches!(step_res, Err(ReportingError::OutOfScope(_))));
    assert_eq!(module_calls, 0);

    eng.trigger_stop_condition(
        StopConditionTrigger::EmergencyClientAbort,
        "2026-02-12T18:00:00Z",
        "client-ciso",
        "Halt requested during drill",
    )?;
    assert!(matches!(
        eng.advance_phase(EngagementPhase::Retest, "2026-02-12T18:01:00Z", "operator"),
        Err(ReportingError::StopConditionTriggered(
            StopConditionTrigger::EmergencyClientAbort
        ))
    ));
    eng.verify_audit_log()?;
    Ok(())
}
```

</details>

---

### Bài 2 — Kiểm chứng vector CVSS 3.1, Appendix A `Roundup` và `BusinessPriority`

Viết hàm `pub fn exercise_cvss31_vectors_and_priority() -> Result<(), Box<dyn std::error::Error>>`:
1. Parse và kiểm tra đúng `score_tenths` cho các vector chuẩn:
   - `AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H` → `98` (`Critical`)
   - `CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:C/C:H/I:H/A:H` → `100` (`Critical`)
   - `CVSS:3.1/AV:N/AC:L/PR:H/UI:N/S:C/C:H/I:H/A:H` → `91` (`Critical`)
   - `CVSS:3.1/AV:N/AC:L/PR:H/UI:N/S:U/C:H/I:H/A:H` → `72` (`High`)
   - `CVSS:3.1/AV:N/AC:L/PR:N/UI:R/S:C/C:L/I:L/A:N` → `61` (`Medium`)
   - `CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:N` → `0` (`None`)
2. Kiểm tra `roundup_cvss31_tenths(0.1 + 0.2) == 3`, `4.00 -> 40`, `4.02 -> 41`, và từ chối `CVSS:3.0/...` lẫn vector sai thứ tự metric.
3. Chứng minh hai chiều tách biệt: `Critical` trong `DevSandbox + IsolatedLabOnly` trả `P3Scheduled`, còn `Medium` trong `CoreIdentityOrRevenue + InternetFacing` trả `P1Immediate`.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `Cvss31Vector::parse(...)`, `.score()`, `roundup_cvss31_tenths(...)` và `compute_business_priority(...)`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_cvss31_vectors_and_priority() -> Result<(), Box<dyn std::error::Error>> {
    let expected = [
        ("AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H", 98u8, CvssSeverity::Critical),
        ("CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:C/C:H/I:H/A:H", 100, CvssSeverity::Critical),
        ("CVSS:3.1/AV:N/AC:L/PR:H/UI:N/S:C/C:H/I:H/A:H", 91, CvssSeverity::Critical),
        ("CVSS:3.1/AV:N/AC:L/PR:H/UI:N/S:U/C:H/I:H/A:H", 72, CvssSeverity::High),
        ("CVSS:3.1/AV:N/AC:L/PR:N/UI:R/S:C/C:L/I:L/A:N", 61, CvssSeverity::Medium),
        ("CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:N", 0, CvssSeverity::None),
    ];
    for (vec_str, tenths, sev) in expected {
        let score = Cvss31Vector::parse(vec_str)?.score();
        assert_eq!(score.score_tenths, tenths);
        assert_eq!(score.severity, sev);
    }

    assert_eq!(roundup_cvss31_tenths(0.1 + 0.2), 3);
    assert_eq!(roundup_cvss31_tenths(4.00), 40);
    assert_eq!(roundup_cvss31_tenths(4.02), 41);
    assert!(matches!(
        Cvss31Vector::parse("CVSS:3.0/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"),
        Err(ReportingError::InvalidCvssVector(_))
    ));
    assert!(matches!(
        Cvss31Vector::parse("AC:L/AV:N/PR:N/UI:N/S:U/C:H/I:H/A:H"),
        Err(ReportingError::InvalidCvssVector(_))
    ));

    assert_eq!(
        compute_business_priority(
            CvssSeverity::Critical,
            AssetCriticality::DevSandbox,
            ExposureContext::IsolatedLabOnly
        ),
        BusinessPriority::P3Scheduled
    );
    assert_eq!(
        compute_business_priority(
            CvssSeverity::Medium,
            AssetCriticality::CoreIdentityOrRevenue,
            ExposureContext::InternetFacing
        ),
        BusinessPriority::P1Immediate
    );
    Ok(())
}
```

</details>

---

### Bài 3 — Khử trùng lặp độc lập hoán vị và chặn claim khai thác chưa xác minh

Viết hàm `pub fn exercise_dedup_permutation_and_claim_guard() -> Result<(), Box<dyn std::error::Error>>`:
1. Từ `MockReportingLab::standard_engagement()?`, lấy `eng.findings` rồi đảo ngược thứ tự vào một `Vec<Finding>` mới, gọi `deduplicate_findings` trên cả hai thứ tự và chứng minh `canonical_findings` + `excluded_non_actionable` khớp hoàn toàn nhau (gồm cả `F-101` giữ đủ 2 `EvidenceRef` từ `F-102`).
2. Clone một `Finding` ở trạng thái `Draft` và thử gắn `ControlledLabExploited`, xác nhận bị từ chối bằng `Err(ReportingError::UnverifiedExploitationClaim(_))`.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `eng.findings.iter().cloned().rev().collect::<Vec<_>>()` và `set_exploitation_claim`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_dedup_permutation_and_claim_guard() -> Result<(), Box<dyn std::error::Error>> {
    let eng = MockReportingLab::standard_engagement()?;
    let forward = eng.findings.clone();
    let reversed: Vec<Finding> = eng.findings.iter().cloned().rev().collect();

    let res_fwd = deduplicate_findings(&forward, &eng.evidence_chain)?;
    let res_rev = deduplicate_findings(&reversed, &eng.evidence_chain)?;
    assert_eq!(res_fwd, res_rev);
    assert_eq!(res_fwd.canonical_findings.len(), 3);
    assert_eq!(res_fwd.excluded_non_actionable.len(), 1);

    let f101 = res_fwd
        .canonical_findings
        .iter()
        .find(|f| f.finding_id == "F-101")
        .ok_or("thiếu F-101")?;
    assert_eq!(f101.evidence_refs.len(), 2);
    assert!(f101.merged_duplicate_ids.contains("F-102"));

    let mut draft = res_fwd.excluded_non_actionable[0].clone();
    assert_eq!(draft.status, FindingStatus::Draft);
    assert!(matches!(
        draft.set_exploitation_claim(ExploitationClaim::ControlledLabExploited {
            lab_proof_evidence_id: draft.evidence_refs[0].evidence_id.clone()
        }),
        Err(ReportingError::UnverifiedExploitationClaim(_))
    ));
    Ok(())
}
```

</details>

---

### Bài 4 — Tự động che secret/PII, cổng `schema_version` và kết xuất tất định

Viết hàm `pub fn exercise_redaction_and_deterministic_render() -> Result<(), Box<dyn std::error::Error>>`:
1. Nạp một bản ghi giả bằng `EvidenceRef::from_raw_capture` chứa cả `password="DemoLabSecret99"`, `Authorization: Bearer syn_tok_alpha001122` và `user=tester@other-org.test`, xác minh chuỗi bí mật và email ngoài `.example` đều bị che sạch (`redaction_count == 3`) và `validate()` đạt.
2. Tạo `Report` từ `MockReportingLab::standard_engagement()?`, render qua `ReportRenderer` (JSON, Executive Markdown, Technical Markdown), chứng minh render 2 lần cho cùng byte và không rò chuỗi bí mật thô nào.
3. Sửa `report.schema_version = "0.9.0".to_string()` và chứng minh `render_json` từ chối trước khi xuất.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Dùng `EvidenceRef::from_raw_capture`, `eng.build_report(...)`, `ReportRenderer::render_json`, `render_executive_markdown`, `render_technical_markdown`.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_redaction_and_deterministic_render() -> Result<(), Box<dyn std::error::Error>> {
    let ev = EvidenceRef::from_raw_capture(
        "EV-EX4",
        "2026-02-05T12:00:00Z",
        "virtual://portal.corp.example/auth/dump",
        "Header Bearer syn_tok_alpha001122 | config password=\"DemoLabSecret99\" | user=tester@other-org.test",
    )?;
    assert_eq!(ev.redaction_count, 3);
    assert!(!ev.redacted_excerpt.contains("syn_tok_alpha001122"));
    assert!(!ev.redacted_excerpt.contains("DemoLabSecret99"));
    assert!(!ev.redacted_excerpt.contains("other-org.test"));
    ev.validate()?;

    let eng = MockReportingLab::standard_engagement()?;
    let report = eng.build_report(REPORT_GENERATED_UTC, "Exercise 4 Report")?;
    let renderer = ReportRenderer;

    let j1 = renderer.render_json(&report)?;
    let j2 = renderer.render_json(&report)?;
    let exec = renderer.render_executive_markdown(&report)?;
    let tech = renderer.render_technical_markdown(&report)?;
    assert_eq!(j1, j2);
    assert!(j1.contains("\"schema_version\": \"1.0.0\""));
    assert!(exec.contains("# Executive Security Report"));
    assert!(tech.contains("## Verified Findings"));

    let mut wrong_schema = report;
    wrong_schema.schema_version = "0.9.0".to_string();
    assert!(matches!(
        renderer.render_json(&wrong_schema),
        Err(ReportingError::ReportSchemaInvalid(_))
    ));
    Ok(())
}
```

</details>

---

### Bài 5 — Tái kiểm thử `Retest`, đánh giá lưu giữ/xóa và chống sửa lén báo cáo

Viết hàm `pub fn exercise_retest_retention_and_tamper_guard() -> Result<(), Box<dyn std::error::Error>>`:
1. Chuyển `MockReportingLab::standard_engagement()?` sang pha `Retest`, áp dụng `RetestOutcome::FixedVerified` cho `F-101` và `RetestOutcome::PartiallyMitigated` với vector thấp hơn cho `F-104`, chứng minh `retested_fixed_count == 1` và `F-104` tự động hạ `BusinessPriority` tương ứng.
2. Kiểm tra `evaluate_retention` ở ba mốc thời gian (`WithinRetentionPeriod`, `DeletionRequiredNow`, rồi sau khi bật `data_purged = true` → `PurgedConfirmed`).
3. Sửa một trường nội dung trong `Report` (`remediation`) và chứng minh `report.validate()` trả lỗi `ReportSchemaInvalid`.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Cần tạo `EvidenceRef::from_raw_capture` có timestamp không sớm hơn bằng chứng trước của finding rồi gọi `eng.apply_retest(...)`.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_retest_retention_and_tamper_guard() -> Result<(), Box<dyn std::error::Error>> {
    let mut eng = MockReportingLab::standard_engagement()?;
    eng.advance_phase(EngagementPhase::Retest, "2026-02-13T09:00:00Z", "operator")?;

    let ev_fixed = EvidenceRef::from_raw_capture(
        "EV-EX5-101",
        "2026-02-13T10:00:00Z",
        "virtual://api.corp.example/http/retest-fixed",
        "Verified HTTP 403 returned on /admin/export without admin claim",
    )?;
    eng.apply_retest(
        "F-101",
        ev_fixed,
        RetestOutcome::FixedVerified,
        "Confirmed fail-closed RBAC fix",
        "verifier",
    )?;

    let ev_partial = EvidenceRef::from_raw_capture(
        "EV-EX5-104",
        "2026-02-13T10:15:00Z",
        "virtual://portal.corp.example/headers/retest-csp",
        "CSP enforced with minor report-only exception",
    )?;
    let low_vec = Cvss31Vector::parse("CVSS:3.1/AV:L/AC:H/PR:H/UI:R/S:U/C:L/I:N/A:N")?;
    eng.apply_retest(
        "F-104",
        ev_partial,
        RetestOutcome::PartiallyMitigated {
            residual_vector: low_vec,
        },
        "Residual impact lowered to Low",
        "verifier",
    )?;

    let report = eng.build_report("2026-02-13T11:00:00Z", "Retest Verification Report")?;
    assert_eq!(report.executive_summary.retested_fixed_count, 1);
    let f104 = report
        .findings
        .iter()
        .find(|f| f.finding_id == "F-104")
        .ok_or("thiếu F-104")?;
    assert_eq!(f104.business_priority, BusinessPriority::P2Accelerated);

    assert_eq!(
        eng.evaluate_retention("2026-03-01T00:00:00Z")?,
        RetentionDisposition::WithinRetentionPeriod
    );
    assert_eq!(
        eng.evaluate_retention("2026-06-01T00:00:00Z")?,
        RetentionDisposition::DeletionRequiredNow
    );
    eng.data_purged = true;
    assert_eq!(
        eng.evaluate_retention("2026-06-01T00:00:00Z")?,
        RetentionDisposition::PurgedConfirmed
    );

    let mut tampered = report;
    tampered.findings[0].remediation.push_str(" tampered");
    assert!(matches!(
        tampered.validate(),
        Err(ReportingError::ReportSchemaInvalid(_))
    ));
    Ok(())
}
```

</details>

---

## 12. Tóm tắt, checklist lab và nguồn chuẩn

- **Ủy quyền & phạm vi (`RulesOfEngagement` + `Scope`)** luôn đứng trước mọi thao tác kỹ thuật: luật Deny thắng Allow, phụ thuộc bên thứ ba bắt buộc có văn bản còn hạn, thao tác rủi ro của tác tử cần `AgentApprovalRecord` và `StopConditionTrigger` ngắt ngay khi kích hoạt.
- **Chuỗi bằng chứng (`EvidenceRef` + `EvidenceChain`)** tự động che secret/PII, đóng dấu SHA-256 trước khi nạp và từ chối xuất báo cáo nếu bất kỳ trường nào chứa chuỗi bí mật thô.
- **Chất lượng phát hiện & điểm CVSS 3.1**: cấm gắn `ControlledLabExploited` cho `Draft`/`FalsePositive`; `deduplicate_findings` độc lập hoán vị và giữ trọn mọi `EvidenceRef`; CVSS v3.1 dùng công thức FIRST.org cùng `Roundup` nhân `100.000` (cho `9.8` với `AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H`) và tách khỏi `BusinessPriority`.
- **Báo cáo tất định & vòng đời sau kiểm thử**: bắt buộc `CleanupAttestation` sạch trước khi sang `Report`, `schema_version` chuẩn, escape chống chèn JSON/Markdown, `Retest` có bằng chứng mới hơn và theo dõi `DataHandlingPolicy` tới thời điểm hủy dữ liệu.

Checklist trước khi bàn giao một engagement mô phỏng hoặc kiểm thử trong **lab được ủy quyền**:

- [ ] Có văn bản chấp thuận bằng chữ ký (`signed_written_consent`), danh sách Allow/Deny đầy đủ và chấp thuận riêng cho mọi phụ thuộc bên thứ ba.
- [ ] Gắn cổng kiểm tra phạm vi, khung giờ và phê duyệt con người (HITL) **trước khi** module kiểm thử được gọi.
- [ ] Chuẩn hóa và che kín toàn bộ secret, token, hash và email cá nhân khỏi mọi bằng chứng, log audit và báo cáo.
- [ ] Kiểm thử toàn bộ vector CVSS v3.1 với `Roundup` Appendix A; trình bày riêng `CvssSeverity` và `BusinessPriority`.
- [ ] Xác nhận `Draft`/`FalsePositive` bị loại khỏi danh sách đã xác minh và mọi duplicate sau khử trùng lặp giữ nguyên đủ `EvidenceRef`.
- [ ] Hoàn thành `CleanupAttestation` sạch trước khi xuất báo cáo, theo dõi hạn xóa dữ liệu và chạy `cargo test -p ch111 --locked`, Clippy cùng các kiểm tra tài liệu.

### Nguồn chuẩn và đọc tiếp

- [FIRST.org — Common Vulnerability Scoring System v3.1 Specification & Appendix A](https://www.first.org/cvss/v3.1/specification-document): phương trình Base Score, trọng số `PR` theo `Scope` và thuật toán `Roundup` số nguyên.
- [NIST SP 800-115 — Technical Guide to Information Security Testing and Assessment](https://csrc.nist.gov/publications/detail/sp/800-115/final): lập kế hoạch, Rules of Engagement, thực thi kiểm thử và quy trình báo cáo.
- [ISO/IEC 29147 — Vulnerability Disclosure](https://www.iso.org/standard/72311.html): chuẩn mực tiếp nhận và công bố lỗ hổng có phối hợp.
- [OWASP Web Security Testing Guide (WSTG)](https://owasp.org/www-project-web-security-testing-guide/): chuẩn danh mục kiểm thử ứng dụng web và cấu trúc trích dẫn phát hiện.
- [RFC 2606 — Reserved Top Level DNS Names](https://www.rfc-editor.org/rfc/rfc2606) và [FIPS 180-4 — Secure Hash Standard](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf): tên miền giả định `.example` và SHA-256 dùng cho bằng chứng & audit log.

Chương trước: [Chương 110 — Post-Exploitation & Persistence Audit](chuong_110.md) · Chương tiếp theo: [Chương 112 — Red Team Capstone II](chuong_112.md). Tiếp tục theo [ROADMAP](ROADMAP.md).

---

## Tài liệu gốc & Đọc thêm

1. IEEE Computer Society — *IEEE 802.11 Wireless LAN MAC & PHY Specifications* & Jens Steube — *PMKID Clientless Attack Model*.
2. FIRST.org — *Common Vulnerability Scoring System (CVSS) v3.1 Specification Document* & NIST *SP 800-115: Technical Guide to Information Security Testing*.
3. MITRE Corporation — *ATT&CK Enterprise Matrix* (<https://attack.mitre.org/>) & Will Schroeder et al. — *Active Directory Attack Path Graph Theory*.
