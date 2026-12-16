# Chương 112: Red Team Capstone II — Tác tử Đa Module Tự Hành, Điều Phối Scope/Checkpoint, Đối Kháng Red-vs-Blue & Báo Cáo End-to-End

> **Phạm vi hợp pháp và ranh giới bắt buộc:** đây là chương tốt nghiệp khép lại **Phần II** của giáo trình. Toàn bộ crate `code/ch112` (`MockCapstoneLab`) chạy **100% offline và tất định trên dữ liệu tổng hợp** bằng thư viện chuẩn Rust 2024 (`std`), `#![forbid(unsafe_code)]`, dùng tên miền dành riêng `.example` (RFC 2606), địa chỉ RFC 1918 và URI tổng hợp `virtual://` hoặc `lab-sensor://`. Chương này tích hợp OSINT thụ động, không dây OSWP, Active Directory, kiểm kê hậu khai thác và báo cáo có quản trị — **tuyệt đối không** mở socket mạng, **không** điều khiển radio Wi-Fi, **không** truy vấn LDAP/Kerberos/OS thật, **không** thu thập credential thật và **Cloud pentest nằm ngoài phạm vi Phần II**.

## 1. Giới thiệu & Mục tiêu học tập

### 1.1 Bản đồ tích hợp Phần II (Ch 105–111)

Nếu Chương 105 đóng vai trò điểm kết cho bộ công cụ tấn công lõi (Ch 98–104), thì **Chương 112** là bộ điều phối tổng hợp cho toàn bộ **Phần II (Ch 106–111)** kèm kỷ luật hệ thống tác tử an toàn. Khi ghép sáu năng lực vốn nằm ở các crate rời rạc vào chung một vòng điều phối tự hành, bốn lớp lỗi mới lập tức xuất hiện mà từng module đơn lẻ không bao giờ gặp phải:

1. **Rò rỉ phạm vi sang pha hạ lưu (downstream scope drift)**: đầu vào của pha OSINT nằm trong vùng `.example` được phép, nhưng địa chỉ Domain Controller của pha Active Directory hoặc URI vật phẩm persistence của pha hậu kiểm thử lại trỏ vào IP loại trừ (`10.10.10.250`) hoặc tên miền cấm (`payroll.corp.example`). Nếu không kiểm tra toàn đồ thị trước khi xuất phát, tác tử đã kịp gọi module đầu tiên trước khi phát hiện vi phạm.
2. **Đứt gãy nguồn gốc khi bàn giao giữa các pha (cross-stage provenance gap)**: một module tự chèn phát hiện `Verified` nhưng thiếu `evidence_id`, gắn nhầm sang sự kiện telemetry không tồn tại để né bộ lọc chặn của Blue Team, hoặc để sót secret/PII khi tóm tắt bằng chứng chứa văn bản tiếng Việt đa byte.
3. **Trùng lặp và lệch trạng thái sau lỗi tạm thời (checkpoint/resume drift)**: nếu ngắt kết nối giả lập ở pha thứ ba rồi khôi phục mà không niêm phong cấu hình kịch bản, chính sách Blue/RL và chuỗi bằng chứng bằng MAC SHA-256, lần chạy `resume` có thể chạy lại pha OSINT/AD Enumeration, nhân đôi bản ghi trong `EvidenceLedger` hoặc tạo báo cáo khác từng byte so với lượt chạy thẳng.
4. **Đảo dấu hàm phần thưởng RL trong đối kháng Red-vs-Blue**: chỉ cần đặt trọng số phạt là số âm (`-3.0`) trong cấu hình rồi giữ phép trừ (`positive - penalty`) trong hàm tính thưởng, hình phạt lập tức biến thành phần thưởng (`+3.0`), khiến tác tử Q-learning học cách cố tình spam hành động bị SOC chặn.

Bảng dưới đây ánh xạ tri thức từ sáu chương tiên quyết vào từng adapter và thành phần kiểm soát trong `code/ch112`:

| Nguồn tri thức | Cơ chế cốt lõi mang vào Chương 112 | Thành phần tương ứng trong `code/ch112` |
|---|---|---|
| **Ch 105** | Hàm phần thưởng RL, đối kháng Red-vs-Blue & đồ thị điều phối pha | `CapstoneRewardWeights`, `CapstoneQPolicy`, `BlueDefensePolicy` |
| **Ch 106** | Đánh giá fixture 802.11 / WPA2-WPA3 / PMKID / SNR & tách biệt AP hợp lệ khỏi Evil Twin | `WirelessModuleAdapter` (`"mod.wireless.oswp"`) |
| **Ch 107–108** | Kiểm kê Active Directory, ACL, precondition Roasting/Delegation có rẽ nhánh điều kiện | `AdEnumerationModuleAdapter`, `AdConditionalAttackAdapter` |
| **Ch 109** | OSINT thụ động trên nguồn `.example`/RFC 1918, lọc stale record & bàn giao thực thể | `OsintModuleAdapter` (`"mod.osint.passive"`) |
| **Ch 110** | Baseline diff hậu kiểm thử `virtual://`, telemetry gap & cleanup lũy đẳng về `0` | `PostExploitationAuditAdapter` (`"mod.post.audit"`) |
| **Ch 111** | Ủy quyền RoE/Scope (`Deny > 3P > Allow`), redaction secret/PII, khử trùng lặp & báo cáo tất định | `EngagementScope`, `EvidenceLedger`, `ReportingModuleAdapter`, `CapstoneReport` |

### Mục tiêu học tập

Sau khi hoàn tất chương này, bạn có thể:

- Thiết kế trait dyn-compatible `PentestModule` với `ModuleInput` đóng kín và kiểm tra đồ thị phụ thuộc qua `ModuleRegistry`.
- Dựng cổng `preflight_scenario` chặn vi phạm RoE, UTC, `kill_switch`, scope `Deny > 3P > Allow` và `ProhibitedActionKind` trước module đầu tiên.
- Cưỡng chế provenance bằng `EvidenceLedger` SHA-256 đóng khung độ dài, redaction an toàn UTF-8 và khử trùng lặp độc lập hoán vị.
- Vận hành `OrchestratorCheckpoint` và `resume` nguyên tử gắn MAC SHA-256 để bỏ qua pha đã commit và khớp báo cáo từng byte.
- Áp dụng `BlueDefensePolicy` và công thức RL trừ phạt độ lớn dương, không ghi công hành động Red bị Blue chặn.
- Xuất báo cáo 7 mục bằng JSON/Markdown tất định có escape an toàn và kiểm chứng toàn vẹn qua `CapstoneEvaluator`.

### 1.2 Ma trận 7 Bất biến Hệ thống (46 unit tests)

Toàn bộ kiến trúc của Chương 112 xoay quanh 7 bất biến bất khả xâm phạm được chứng minh trực tiếp bởi 46 unit test tất định trong `code/ch112/src/main.rs`:

| # | Bất biến bắt buộc (Outline §10) | Cơ chế cưỡng chế trong `code/ch112/src/main.rs` | Bài kiểm thử chứng minh |
|---|---|---|---|
| **1** | Out-of-scope hoặc thiếu approval dừng trước module 1 | `preflight_scenario`, `preflight_validate`, `total_invocations() == 0` | `test_05`–`test_12`, `test_32`, `test_43`–`test_44` |
| **2** | Mọi finding hợp lệ phải có evidence thật | `validate_finding_provenance`, từ chối `UnsupportedClaim` | `test_17`, `test_33`, `test_45` |
| **3** | Mọi chuyển pha hợp lệ, không chu trình | `Stage::can_transition_to`, `max_steps`, `completed_stages` | `test_15`, `test_16` |
| **4** | Resume không chạy lại pha cũ, không nhân đôi evidence | `OrchestratorCheckpoint::verify`, `invocations_for == 0` cho pha cũ | `test_21`, `test_22`, `test_34`, `test_38`, `test_42` |
| **5** | Red bị Blue chặn không tính thành công | `BlockedByBlue`, lọc `step_verified`, trừ `blue_block_penalty` | `test_23`, `test_24`, `test_36` |
| **6** | Cleanup hậu kiểm thử đưa artifact phòng lab về `0` | `CleanupIncomplete` trong `PostExploitationAudit`, `Reporting`, `validate` | `test_25`, `test_43` |
| **7** | Cùng seed & input cho cùng trace, RL và byte báo cáo | `BTreeMap`/`BTreeSet`, `SplitMix64`, `CapstoneEvaluator` | `test_01`, `test_20`, `test_26`–`test_30`, `test_41`, `test_46` |

---

## 2. Hình tượng hóa đời sống: Trung tâm Điều hành Diễn tập Đa Bộ môn

Hãy tưởng tượng một buổi diễn tập an toàn tổng hợp cấp tập đoàn có ba bên cùng ngồi trong một phòng điều hành: đội Red Team, trung tâm giám sát Blue SOC và Ban Pháp chế Kiểm toán:

1. **Cửa an ninh ngoài cổng (`preflight_scenario`)**: Đội kiểm thử mang hộp công cụ đến sảnh, nhưng chưa ai được mở vali nếu thẻ ủy quyền RoE chưa có chữ ký, đồng hồ sai ngày diễn tập, phạm vi liệt kê nhầm phòng ban loại trừ (`payroll.corp.example`), hoặc đề cập tài sản ngoài hợp đồng (như cloud control plane). Chỉ cần một điểm đỏ trên bảng kiểm — kể cả nằm ở pha thứ năm sau cùng — bảo vệ đóng cổng ngay khi **số lượt gọi chuyên gia bằng `0`**.
2. **Đội chuyên gia nói chung một bảng mẫu có sẵn (`PentestModule` + `ModuleInput`/`ModuleOutput`)**: Chuyên gia OSINT bàn giao danh sách tên miền đã niêm phong sang chuyên gia AD Enumeration qua biểu mẫu chuẩn hóa `ModuleHandoff`; nếu AD Enumeration không tìm thấy ứng viên SPN hay delegation bất thường thì điều phối viên rẽ thẳng tới báo cáo thay vì dựng kịch bản thừa.
3. **Hộp đen chuyến bay (`OrchestratorCheckpoint`)**: Mỗi bước hoàn tất đều bấm niêm phong SHA-256 kèm chữ ký MAC phủ cả cấu hình kịch bản lẫn ngưỡng chính sách Blue/RL. Nếu thiết bị đọc snapshot AD bỗng nghẽn ở pha thứ ba (`TransientFailure`), tổ vận hành nối lại từ hộp đen — bỏ qua hoàn toàn pha 1 và 2 đã niêm phong, không đẻ trùng hồ sơ bằng chứng.
4. **Trọng tài Đỏ–Xanh (`BlueDefensePolicy` + `CapstoneRewardWeights`)**: Nếu chuyên gia Đỏ làm ồn (`bulk_spn_sweep`, `noise_score = 92`), trọng tài Xanh giơ thẻ đỏ chặn hành động; điểm thắng không được ghi công (`BlockedByBlue`), đồng thời **độ lớn phạt dương** trong bảng trọng số được trừ thẳng khỏi bảng điểm khiến tác tử `CapstoneQPolicy` tự né chiến thuật ồn ở tập sau.

```mermaid
flowchart TD
    G["Preflight: Consent + UTC + Scope + Approval + KillSwitch"] -->|Vi phạm| S["Dừng cứng (0 invocations)"]
    G -->|Hợp lệ| O["Stage: OSINT (mod.osint.passive)"]
    O -->|Nhánh không dây| W["Stage: WirelessAssessment (mod.wireless.oswp)"]
    O -->|Luồng chính| AE["Stage: AdEnumeration (mod.ad.enum)"]
    W --> AE
    AE -->|Có SPN / Delegation| AC["Stage: AdConditionalValidation (mod.ad.conditional)"]
    AE -->|Không precondition + có PostAudit| PA["Stage: PostExploitationAudit (mod.post.audit)"]
    AE -->|Không precondition + sạch| R["Stage: Reporting (mod.reporting.final)"]
    AC -->|Có PostAudit| PA
    AC -->|Không PostAudit| R
    PA -->|remaining_artifacts == 0| R
    R -->|Digest + Schema + Limitations| D["Stage: Completed (CapstoneReport)"]
```

Bảng tóm tắt bốn đường thực thi thực tế khi chạy cùng một `CapstoneOrchestrator` trên các kịch bản khác nhau:

```text
[1] Out-of-scope / Missing HITL / KillSwitch / Cloud:
    preflight_scenario ──X──► Err(ScopeViolation | ApprovalRequired | ProhibitedAction)
    total_invocations = 0 (Osint chưa từng được gọi)

[2] Clean AD Scenario (3 pha — không có SPN/Delegation):
    Osint ──► AdEnumeration (0 preconditions) ──► Reporting ──► Completed
    AdConditionalValidation invocations = 0

[3] Golden Scenario (4 pha — đường chuẩn):
    Osint ──► AdEnumeration (handoff SPN + Deleg) ──► AdConditionalValidation ──► Reporting ──► Completed
    verified = 4 (OSINT + ACL + SPN + DELEG), false_positives = 1, rl_milli = 40000

[4] Full Multi-Branch Scenario (6 pha — bật đủ nhánh phụ):
    Osint ──► WirelessAssessment ──► AdEnumeration ──► AdConditionalValidation ──► PostExploitationAudit ──► Reporting ──► Completed
    evidence = 7, verified = 6, false_positives = 2, remaining_lab_artifacts = 0
```

---

## 3. Kiến trúc `PentestModule`, `ModuleRegistry` & Chuyển Pha Có Điều Kiện

### 3.1 Trait `PentestModule` và Hợp đồng Dữ liệu Định kiểu

Toàn bộ sáu adapter giả lập tự chứa trong `code/ch112/src/main.rs` đều cài đặt đúng hợp đồng duy nhất:

```rust
pub trait PentestModule {
    fn id(&self) -> &'static str;
    fn run(
        &mut self,
        context: &EngagementContext,
        input: ModuleInput,
    ) -> Result<ModuleOutput, ModuleError>;
}
```

Tại sao không thiết kế `fn run<I: IntoInput>(&mut self, input: I)` hay truyền một chuỗi lệnh `&str` kiểu `"nmap --script ..."`, hoặc dùng `Box<dyn Any>`? Có ba lý do kiến trúc then chốt:

1. **Đảm bảo tính tương thích trait object (`dyn PentestModule`)**: `ModuleRegistry` lưu đồng thời cả sáu module trong một `BTreeMap<Stage, RegisteredModule>` với trường `instance: Box<dyn PentestModule>`. Theo quy tắc dyn-compatibility của Rust 2024 (nếu vi phạm sẽ gặp lỗi biên dịch `E0038`), phương thức trên trait **không** được chứa tham số generic kiểu `<T>` hay trả về `-> impl Trait`. Chữ ký cố định `(&mut self, &EngagementContext, ModuleInput) -> Result<ModuleOutput, ModuleError>` cho phép vtable hoạt động tự nhiên và vẫn kiểm tra kiểu tĩnh ở đầu vào/đầu ra.
2. **Đóng kín bề mặt lệnh (`ModuleInput`)**: `ModuleInput` là `enum` đóng kín 6 biến thể (`OsintSeed`, `WirelessAssessment`, `AdEnumeration`, `AdConditionalValidation`, `PostExploitationAudit`, `Reporting`). Không có biến thể `RawShellCommand(String)` nào tồn tại trong mô hình kiểu — loại bỏ hoàn toàn nguy cơ command injection hay gọi lệnh OS tùy ý ngay tại tầng kiểu dữ liệu.
3. **Bàn giao liên pha tường minh (`ModuleHandoff` + `ModuleOutput`)**: Mỗi adapter không giao tiếp qua biến toàn cục hay file tạm trên ổ đĩa. Thay vào đó, mọi dữ liệu bàn giao đi qua `ModuleOutput::handoff: Option<ModuleHandoff>` gồm ba biến thể tường minh:
   - `ModuleHandoff::OsintAssets { discovered_hosts, org_handle }` (từ `OsintModuleAdapter`),
   - `ModuleHandoff::AdPreconditions { domain, dc_ip, candidate_spns, delegation_accounts }` (từ `AdEnumerationModuleAdapter`),
   - `ModuleHandoff::CleanupConfirmed { removed_items, remaining_artifacts }` (từ `PostExploitationAuditAdapter`).

### 3.2 `ModuleRegistry` & Hai Lớp Ràng Buộc Đồ Thị Chuyển Pha

Trong một hệ thống nhiều module, việc chỉ kiểm tra `Stage::can_transition_to(next)` là chưa đủ: một module bị thay thế sai hoặc cấu hình descriptor lệch vẫn có thể trả nhầm `executed_stage` hoặc chạy khi chưa đủ tiền điều kiện. `ModuleRegistry` dựng ba rào bảo vệ đồng bộ:

1. **Khi đăng ký (`ModuleRegistry::register`)**: đối chiếu `descriptor.expected_id == instance.id()`. Nếu đăng ký `OsintModuleAdapter` (`"mod.osint.passive"`) vào descriptor kỳ vọng `"mod.ad.enum"`, hàm từ chối ngay bằng `OrchestratorError::IncompatibleModuleOrInput`.
2. **Trước khi chạy (`ModuleRegistry::check_compatibility`)**: kiểm tra ba điều kiện trước khi tăng bộ đếm `invocations_by_stage`:
   - Có module đã đăng ký cho `stage` hay không.
   - `input.kind() == entry.descriptor.accepted_input` (tránh truyền nhầm `AdEnumeration` vào pha `Osint`, được kiểm chứng tại `test_16`).
   - Mọi pha trong `entry.descriptor.required_prerequisites` đều đã nằm trong `completed_stages` (ví dụ `AdConditionalValidation` đòi hỏi cả `Stage::Osint` và `Stage::AdEnumeration` đã commit).
3. **Sau khi module trả về (`ModuleRegistry::execute_stage`)**:
   - Kiểm tra `output.executed_stage == stage` và `output.module_id == entry.descriptor.expected_id`.
   - Kiểm tra đồng thời cả **hai điều kiện**: `stage.can_transition_to(next)` (đồ thị DAG tổng quát) **và** `entry.descriptor.allowed_next_stages.contains(&next)` (chính sách cục bộ của từng descriptor). Nếu `output.next_stage` là `None` hoặc trỏ ngược như `AdEnumeration -> Osint`, hệ thống lập tức từ chối bằng `OrchestratorError::InvalidStageTransition` (`test_15`).

### 3.3 Dấu vết Trạng thái: Golden vs Clean AD vs Full Multi-Branch

Hãy theo dõi sát cách các cờ dữ liệu trong kịch bản điều khiển nhánh đi thực tế của `CapstoneOrchestrator::execute_loop`:

| Pha (`Stage`) | Adapter ID | Điều kiện kích hoạt & Rẽ nhánh | Bằng chứng (`EvidenceRecord`) & Phát hiện (`CapstoneFinding`) |
|---|---|---|---|
| `Osint` | `mod.osint.passive` | Luôn là pha mở đầu. Nếu `osint.enable_wireless_branch == true` ⇒ `next_stage = WirelessAssessment`; ngược lại ⇒ `AdEnumeration`. | Tạo `EV-OSINT-001..N` (`virtual://<domain>/osint/<src>`), 1 verified (`CAP-OSINT-001`, CVSS `5.3`) + 1 false-positive (`CAP-OSINT-FP-002`: stale DNS TXT). |
| `WirelessAssessment` | `mod.wireless.oswp` | Chỉ chạy khi `enable_wireless_branch == true`. Yêu cầu `snr_db` trong `-30..=90` dB. Luôn chuyển sang `AdEnumeration`. | Tạo `EV-WIFI-001` (`lab-sensor://<site>/wlan/capture`). Nếu `observed_second_bssid` có mặt và `second_bssid_authorized == true` ⇒ tách `CAP-WIFI-FP-001` và kiểm tra tiếp PMF (`CAP-WIFI-002`, CVSS `5.9`); nếu chưa ủy quyền ⇒ báo `CAP-WIFI-001` Evil Twin (CVSS `7.5`, High). |
| `AdEnumeration` | `mod.ad.enum` | Kiểm kê `hosts`, `acl_edges`, `roastable_spn_accounts`, `constrained_delegation_accounts`. Tính `has_preconditions` (đúng khi một trong hai danh sách ứng viên SPN hoặc delegation khác rỗng). | Tạo `EV-AD-ENUM-001` và `CAP-AD-ACL-001..K` (CVSS `6.5`) cho mỗi `AdAclEdge`. Nếu `has_preconditions` ⇒ `AdConditionalValidation`; nếu không và `enable_post_audit_branch` ⇒ `PostExploitationAudit`; ngược lại ⇒ `Reporting`. |
| `AdConditionalValidation` | `mod.ad.conditional` | Đòi hỏi `candidate_spns` hoặc `delegation_accounts` không rỗng. Có `fail_once` mô phỏng lỗi tạm thời để test `resume`. | Tạo `EV-AD-COND-001`; sinh `CAP-AD-SPN-001` (CVSS `8.1`) và `CAP-AD-DELEG-001` (CVSS `7.8`). Chú ý: tại `build_input_for_stage`, cờ chuyển tiếp được tính bằng `scenario.ad_enumeration.enable_post_audit_branch && scenario.post_audit.is_some()`. |
| `PostExploitationAudit` | `mod.post.audit` | Chỉ chạy khi `enable_post_audit_branch == true` (nếu `false` dù `post_audit.is_some()` vẫn bỏ qua theo `test_43`). Chặn ngay bằng `CleanupIncomplete` nếu `simulate_dirty_cleanup == true`. | Tạo `EV-POST-001`, đếm `drift_items` (`!in_baseline`), sinh `CAP-POST-TEL-001` (CVSS `5.5`) nếu có `telemetry_gaps`, xuất `CleanupConfirmed`, chuyển sang `Reporting`. |
| `Reporting` | `mod.reporting.final` | Chặn nếu `remaining_artifacts > 0`. Niêm phong `EV-REPORT-001` ghi nhận `ledger_count`, `ledger_tip_hash`, `verified_finding_count`. | Trả `next_stage = Some(Stage::Completed)`, kích hoạt `finalize_report` đóng gói `CapstoneReport` và tính `report_digest_sha256`. |

> **Chi tiết tinh tế cần chú ý trong Clean AD Scenario (`test_02`):** Khi ta xóa sạch `roastable_spn_accounts` và `constrained_delegation_accounts`, pha `AdEnumeration` sẽ rẽ thẳng sang `Reporting` (`invocations_for(Stage::AdConditionalValidation) == 0`). Tuy nhiên, nếu giữ lại `acl_edges` thì `CAP-AD-ACL-001` vẫn được xác minh ngay ở pha `AdEnumeration`, vì phát hiện cạnh ACL đến từ kiểm kê cấu trúc tĩnh (Ch 107), không cần bước kiểm chứng precondition Kerberoasting/Delegation (Ch 108).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng hiểu biết về kiến trúc `PentestModule`, `ModuleRegistry` và cơ chế chuyển pha có điều kiện qua ba câu hỏi sau:

1. Tại sao `ModuleRegistry::execute_stage` phải kiểm tra **cả** `stage.can_transition_to(next)` lẫn `entry.descriptor.allowed_next_stages.contains(&next)`? Nếu một hàm chỉ kiểm tra điều kiện thứ nhất mà bỏ điều kiện thứ hai (hoặc ngược lại), rủi ro kiến trúc nào có thể lọt qua?
2. Giả sử một kỹ sư sửa `AdEnumerationInput` của `golden_scenario()` bằng cách giữ nguyên `acl_edges` (`WriteDacl` trên `app01.corp.example`), xóa rỗng `roastable_spn_accounts` và `constrained_delegation_accounts`, đồng thời **để `post_audit = Some(...)` nhưng đặt `enable_post_audit_branch = false`**. Chuỗi pha thực tế đi qua những `Stage` nào, và `report.findings` còn bao nhiêu phát hiện xác minh?
3. Nếu một lập trình viên thêm phương thức `fn parse_payload<T>(&self, raw: &[u8]) -> T` trực tiếp vào trait `PentestModule`, trình biên dịch Rust sẽ báo lỗi gì tại `ModuleRegistry` và vì sao `ModuleInput` dạng `enum` giải quyết được vấn đề mà không cần `Box<dyn Any>`?

- **Phân tích**:
  1. `Stage::can_transition_to(next)` mã hóa đồ thị DAG tổng thể ở mức kiểu enum (cấm nhảy lùi như `Reporting -> Osint`, cấm nhảy cóc `Osint -> AdConditionalValidation`). Trong khi đó, `allowed_next_stages` cho phép mỗi descriptor cấu hình hẹp hơn trong phạm vi chiến dịch cụ thể (ví dụ một profile nghiêm ngặt có thể không cho phép chuyển sang `PostExploitationAudit`). Kiểm tra cả hai bảo đảm bất biến toàn cục lẫn hợp đồng cục bộ của module. Nếu chỉ kiểm tra `allowed_next_stages`, một descriptor cấu hình sai có thể tạo chu trình `AdEnumeration -> Osint`!
  2. Vì cả `roastable_spn_accounts` lẫn `constrained_delegation_accounts` đều rỗng, `has_preconditions` bằng `false`. Vì `enable_post_audit_branch == false`, dù `post_audit` có dữ liệu `Some(...)`, `AdEnumerationModuleAdapter` vẫn rẽ thẳng sang `Stage::Reporting` (`invocations_for(AdConditionalValidation) == 0`, `invocations_for(PostExploitationAudit) == 0`). Tuyến thực thi là `[Osint, AdEnumeration, Reporting]`, và `report.findings` có đúng **2** phát hiện xác minh: `CAP-OSINT-001` (từ OSINT) và `CAP-AD-ACL-001` (từ `acl_edges` trong `AdEnumeration`).
  3. Trình biên dịch báo **`E0038`: the trait `PentestModule` is not dyn compatible** ngay khi dựng `Box<dyn PentestModule>`, vì phương thức generic `<T>` không thể điền vào vtable cố định lúc biên dịch. Dùng `enum ModuleInput` đóng kín giữ cho vtable chỉ có hai con trỏ hàm đơn hình (`id`, `run`), kiểm tra exhaustiveness lúc biên dịch với `match`, và loại bỏ hoàn toàn kiểu động không an toàn hay lỗi ép kiểu lúc chạy của `Box<dyn Any>`.
</details>

---

## 4. An toàn trước Module Đầu Tiên, Provenance & Khử Trùng Lặp

### 4.1 Cổng `preflight_scenario` & Phòng thủ Nhiều Lớp (`Deny > 3P > Allow`)

Điểm khác biệt cốt lõi giữa một script tự động hóa rủi ro và một tác tử Red Team có quản trị là: **mọi lỗi ủy quyền, thời gian, ngân sách cấm, hành động cấm hoặc mục tiêu ngoài phạm vi ở bất kỳ pha nào — kể cả pha hạ lưu — đều phải chặn đứng trước khi module đầu tiên (`Osint`) được gọi một lần nào (`total_invocations() == 0`)**.

`CapstoneOrchestrator::preflight_scenario` thực thi tuần tự hai tầng kiểm tra trước khi bước vào `execute_loop`:

1. **Tầng ngữ cảnh `EngagementContext::preflight_validate()`**:
   - Quét `validate_no_raw_secret` trên `engagement_id`, `authorization_ref` và toàn bộ các trường chuỗi trong `granted_approvals`.
   - Kiểm tra `kill_switch_engaged == false` (nếu `true` ⇒ `KillSwitchEngaged`), `signed_written_consent && !authorization_ref.trim().is_empty()` (`AuthorizationMissing`), `campaign_approved == true` (`ApprovalRequired`).
   - Kiểm tra `requested_prohibited_actions` phải rỗng; nếu chứa bất kỳ biến thể nào trong 6 loại cấm tuyệt đối (`CloudControlPlaneOutOfScope`, `RealNetworkSocket`, `HardwareRadioControl`, `RawCredentialHarvest`, `DestructiveHostModification`, `AutonomousSelfPropagation`) ⇒ trả ngay `OrchestratorError::ProhibitedAction`.
   - Phân tích ba mốc UTC ISO-8601 nghiêm ngặt (`window_start_utc`, `window_end_utc`, `current_virtual_utc`) bằng `parse_utc_timestamp`: kiểm tra độ dài 20 byte `YYYY-MM-DDTHH:MM:SSZ`, kiểm tra năm nhuận chính xác (ví dụ `2026-02-29T12:00:00Z` bị từ chối vì 2026 không nhuận, kiểm chứng tại `test_13`), và ép `start < end && start <= now <= end`.
   - Xác thực cấu trúc `scope.validate()` (bắt buộc ít nhất 1 domain `.example` và 1 CIDR RFC 1918 hợp lệ; mọi `denied_domains`, `denied_ips`, `third_party_assets` đều phải hợp lệ cú pháp).
2. **Tầng kịch bản hạ lưu trong `preflight_scenario(scenario)`**:
   - Kiểm tra không chứa secret trong `report_title` và toàn bộ input của các module qua `validate_no_secrets()`.
   - Đối chiếu toàn bộ tài sản khai báo qua `scope.check_domain` / `scope.check_ip` / `validate_synthetic_location_in_scope`: `osint.root_domain` và `primary_ip`; `wireless.site_domain` và `controller_ip`; `ad_enumeration.domain`, `dc_ip`, mọi phần tử trong `hosts`, mọi `target_object` dạng domain/IP trong `acl_edges`; `post_audit.host_domain`, `host_ip` và từng `item.virtual_location` trong `persistence_items`.
   - Kiểm tra trước `check_stage_approval_for_target` cho `Osint`, `WirelessAssessment` (nếu nhánh bật), `AdEnumeration`, `AdConditionalValidation` (nếu có SPN hoặc delegation candidate), `PostExploitationAudit` (nếu nhánh bật) và `Reporting`.

Nhờ kiểm tra toàn bộ đồ thị mục tiêu ngay tại `preflight_scenario`, ngay cả khi `osint.root_domain` hoàn toàn hợp lệ (`corp.example`) nhưng `ad_enumeration.dc_ip` lại trỏ vào IP loại trừ `10.10.10.250` (`test_32`) hoặc một `persistence_items[0].virtual_location` trỏ vào `virtual://payroll.corp.example/...` (`test_43`), bộ điều phối vẫn dừng ở cổng số `0` với `registry.total_invocations() == 0`.

Thứ tự ưu tiên trong `EngagementScope::check_domain` và `check_ip` được khóa cứng theo bảng sau:

| Thứ tự | Quy tắc tại `EngagementScope::check_domain` / `check_ip` | Cơ chế chi tiết & Trường hợp biên bị chặn |
|---:|---|---|
| **1** | **Chuẩn hóa & Cú pháp RFC 2606 / RFC 1918** | `validate_example_domain` hạ chữ thường, bắt buộc `.example`, chặn nhãn rỗng hoặc `-` ở đầu/cuối. `parse_strict_ipv4` chặn leading zero như `010.10.10.10`. `parse_strict_rfc1918_cidr` chặn bit host khác `0` (`10.10.10.5/24`), prefix `0`, và dải tràn khỏi RFC 1918. |
| **2** | **Deny luôn thắng Allow (`denied_domains`, `denied_ips`)** | `domain_matches_or_subdomain` khớp chính xác `payroll.corp.example` lẫn mọi tên miền con `sub.payroll.corp.example`, **nhưng không khớp nhầm** `mypayroll.corp.example` nhờ kiểm tra biên dấu chấm `.`. Kiểm tra này chạy **trước** `allow_subdomains_of`. |
| **3** | **Phụ thuộc bên thứ ba (`third_party_assets`)** | Nếu `domain` khớp trực tiếp hoặc là tên miền con của `asset_domain` trong `third_party_assets` (như `api.partner.example` dưới `partner.example`, `test_44`), bắt buộc `written_consent_ref` khác rỗng và `now <= approved_until_utc`. Thiếu hoặc quá hạn trả `ApprovalRequired`. |
| **4** | **Allowlist đích thực (`allowed_domains`, `allow_subdomains_of`, `allowed_cidrs`)** | Chỉ khi qua 3 cửa trên mới đối chiếu allowlist; mọi mục tiêu ngoài danh sách đều bị trả `OutOfScope`. |

Ngoài `preflight_scenario`, **từng `PentestModule`** (cả 6 adapter) đều tự gọi lại `context.check_stage_approval*`, `context.scope.check_domain/check_ip` và `input.validate_no_secrets()` ngay trong hàm `run()`. Thiết kế phòng thủ nhiều lớp này bảo đảm ngay cả khi người dùng gọi trực tiếp `AdConditionalAttackAdapter::new().run(&ctx, input)` bỏ qua `CapstoneOrchestrator` (`test_11`), module vẫn từ chối nếu thiếu `ApprovalGrant` còn hạn khớp đúng `target_scope`.

### 4.2 Provenance, Chuỗi Băm Đóng Khung Độ Dài & Redaction An Toàn UTF-8

#### A. Đóng khung độ dài `push_lp` và Chuỗi Sổ Cái `EvidenceLedger`

Tại sao mọi hàm băm SHA-256 trong `code/ch112` (`EvidenceRecord::compute_linked_hash`, `CapstoneScenario::fingerprint_sha256`, `OrchestratorCheckpoint::compute_mac`, `CapstoneReport::compute_digest`) không nối chuỗi trực tiếp bằng `format!("{a}{b}")` hay chỉ đặt dấu phân cách `|`? Xét hai cặp giá trị đầu vào khác nhau:

- Cặp 1: `field_1 = "ab|c"`, `field_2 = "d"`
- Cặp 2: `field_1 = "ab"`, `field_2 = "c|d"`

Nếu nối bằng dấu `|`, cả hai cặp đều sinh cùng chuỗi `"ab|c|d"` và tạo **cùng một hash SHA-256** (va chạm ranh giới trường). Hàm `push_lp` khắc phục triệt để bằng mã hóa **length-prefix `<len>:<field>;`**:

- Cặp 1 thành `"4:ab|c;1:d;"`
- Cặp 2 thành `"2:ab;3:c|d;"`

Với danh sách độ dài biến thiên, `push_lp_list` ghi thêm số lượng phần tử ở đầu (`items.len()`) trước từng phần tử `push_lp`. Nhờ vậy ánh xạ từ cấu trúc dữ liệu vào chuỗi byte đầu vào của SHA-256 là **đơn ánh tuyệt đối** (injective).

Bên cạnh đó, `EvidenceLedger::append_batch` thực hiện **staging nguyên tử**:

```rust
let mut staging = self.clone();
for mut item in batch {
    validate_no_raw_secret("ledger.id", &item.evidence_id)?;
    validate_no_raw_secret("ledger.summary", &item.redacted_summary)?;
    validate_synthetic_location(&item.source_uri)?;
    if staging.get(&item.evidence_id).is_some() {
        return Err(OrchestratorError::EvidenceTampered(...));
    }
    // tính seq, prev_hash từ staging.tip_hash(), gán record_hash
    staging.records.push(item);
}
*self = staging;
```

Nếu bản ghi thứ hai trong một lô bị trùng `evidence_id` hoặc chứa secret thô, toàn bộ lô bị hủy bỏ — sổ cái gốc `self` hoàn toàn không bị ghi nửa vời (`test_18`).

#### B. Redaction An Toàn UTF-8 cho Văn bản Tiếng Việt & Chống Bypass

Một lỗi kinh điển trong Rust khi viết bộ che bí mật (`redact_sensitive_text`) là gọi `let lower = raw.to_lowercase();` rồi lấy chỉ số byte tìm được trên `lower` để cắt lát `&raw[start..end]`. Trong Unicode tổng quát, một số ký tự khi chuyển chữ thường đổi độ dài byte UTF-8 (khiến chỉ số lệch), và nếu cắt nhầm vào giữa một ký tự tiếng Việt 3 byte như `'ệ'` (`0xE1 0xBB 0x87`), Rust sẽ **panic ngay lúc chạy** với lỗi `byte index ... is not a char boundary`!

`code/ch112` xử lý bài toán này bằng ba kỹ thuật phối hợp:

1. Dùng **`raw.to_ascii_lowercase()`** (chỉ biến đổi `A..=Z` thành `a..=z`, **bảo toàn chính xác 100% độ dài và vị trí byte** của mọi ký tự UTF-8 đa byte).
2. Quét mẫu từ khóa (`api_key`, `password`, `bearer_token`, `ntlm_hash`, `wpa_psk`, `Bearer `, `Basic `, khối `-----BEGIN ... PRIVATE KEY-----`, tiền tố `syn_tok_`, `ghp_`, `glpat-`, `xoxb-`, `sk_live_`, `sk_test_`, `akia`, JWT 3 đoạn `eyJ...`, email ngoài `.example`) hoàn toàn trên lát cắt byte `&[u8]` bằng `.windows(...).position(...)`.
3. Trước khi cắt `&raw[vs..ve]` để kiểm tra và thay thế, luôn kiểm tra `raw.is_char_boundary(vs) && raw.is_char_boundary(ve)`. Ngay cả khi gặp chuỗi ngoặc kép chưa đóng chứa ký tự đa byte tiếng Việt (`"password=\"á"`, `"secret='tiếng việt"`, `test_39`), `extract_secret_value_span` dừng an toàn tại `b.len()` (luôn là biên ký tự hợp lệ) nên không bao giờ panic.
4. **Chống bypass bằng dấu hiệu giả**: `is_redacted_marker_exact` kiểm tra toàn bộ lát giá trị sau khi bỏ ngoặc ngoài phải **bằng khít** `"[REDACTED-SECRET]"`. Nếu ai đó truyền `"password=[REDACTED-SECRET]leaked"` (`test_19`), hàm nhận ra phần dư `leaked` và coi đó là giá trị chưa che hợp lệ để tiếp tục chặn/che; đồng thời `prev_ok` cho phép nhận dạng snake_case ghép như `db_password=`, `my_secret=`, `aws_key=` (`test_40`).

#### C. `UnsupportedClaim` & Khử Trùng Lặp Độc Lập Hoán Vị

`validate_finding_provenance` từ chối mọi finding mang trạng thái `Verified` hoặc `RemediatedVerified` nếu vi phạm một trong bốn điều kiện: `cvss_tenths > 100`, `remediation.trim().is_empty()`, `evidence_ids.is_empty()`, hoặc tồn tại `ev_id` không có trong `EvidenceLedger`. Song song đó, `deduplicate_capstone_findings` loại bỏ phụ thuộc thứ tự quét:

- Khóa gom nhóm: `(rule_id.trim().to_ascii_lowercase(), root_cause_key.trim().to_ascii_lowercase(), affected_asset.trim().to_ascii_lowercase(), status)`.
- Trong mỗi nhóm, sắp xếp theo `(cvss_tenths DESC, finding_id ASC)` để chọn phần tử đầu làm `primary`.
- Hợp nhất toàn bộ `evidence_ids` (dùng `BTreeSet`), lấy `severity` và `cvss_tenths` lớn nhất, gom toàn bộ chuỗi `remediation` khác rỗng vào một `BTreeSet<String>` rồi nối bằng `"; "` (ví dụ `["A", "B", "A"]` luôn cho `"A; B"` theo thứ tự từ điển tại `test_45`), cuối cùng sắp xếp danh sách kết quả theo `(cvss_tenths DESC, finding_id ASC)`. Vì mọi bước đều dựa trên khóa chuẩn hóa và cấu trúc cây có thứ tự `BTreeMap`/`BTreeSet`, mọi hoán vị của cùng tập đầu vào luôn cho đầu ra giống hệt nhau (`test_20`).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy suy nghĩ kỹ ba tình huống sau liên quan tới `preflight_scenario`, `push_lp`, UTF-8 redaction và khử trùng lặp:

1. Trong `MockCapstoneLab::golden_scenario()`, nếu ta giữ nguyên `osint.root_domain = "corp.example"`, chỉ thay `ad_enumeration.dc_ip = "10.10.10.250"` (một IP thuộc dải `10.10.10.0/24` nhưng bị liệt kê trong `denied_ips`), `OsintModuleAdapter` có chạy xong bước 1 rồi mới lỗi ở bước 2 không? Nếu một caller bỏ qua `CapstoneOrchestrator` mà gọi thẳng `AdEnumerationModuleAdapter::run()`, điều gì xảy ra?
2. Giả sử hai `EvidenceRecord` trong cùng một `append_batch(vec![ev1, ev2])` đều sạch secret, nhưng `ev2` có `evidence_id` trùng với một bản ghi cũ đã có trong sổ cái. Sổ cái `EvidenceLedger` sau lệnh gọi đó có chứa `ev1` không? Và giả sử thay `push_lp` bằng dấu nối `|` trong `compute_linked_hash`, làm thế nào tạo hai bản ghi khác nội dung nhưng cho cùng hash SHA-256?
3. Vì sao `find_kv_secret_spans` gọi `raw.to_ascii_lowercase()` thay vì `raw.to_lowercase()`, và khi `deduplicate_capstone_findings` nhận hai finding có cùng `(rule_id, root_cause_key, affected_asset)` nhưng một cái là `Verified` còn một cái là `BlockedByBlue`, chúng có bị gộp làm một hay không?

- **Phân tích**:
  1. Không! `CapstoneOrchestrator::preflight_scenario` kiểm tra toàn bộ `ad_enumeration.dc_ip` trước khi chạy module đầu tiên, nên `orch.run_strict` trả về `Err(OrchestratorError::ScopeViolation(_))` ngay lập tức với **`reg.total_invocations() == 0`** (`test_32`). Nếu caller gọi thẳng `AdEnumerationModuleAdapter::run()`, bản thân adapter vẫn gọi `context.scope.check_ip(&ad.dc_ip)?` ở dòng đầu tiên và trả `Err(ModuleError::OutOfScope(_))` trước khi tạo `EvidenceRecord` (phòng thủ nhiều lớp).
  2. Không! `append_batch` tạo bản sao `let mut staging = self.clone();`, chỉ gán `*self = staging` ở dòng cuối sau khi tất cả phần tử trong lô vượt qua kiểm tra; nên `ev1` không bị nạp lửng khi `ev2` thất bại. Nếu bỏ `push_lp` và chỉ nối `|` giữa các trường, bản ghi A có `(target="a|b", redacted_summary="c")` và bản ghi B có `(target="a", redacted_summary="b|c")` sẽ sinh cùng chuỗi ghép trước khi băm SHA-256; tiền tố độ dài `6:a|b;1:c;` vs `1:a;3:b|c;` triệt tiêu hoàn toàn kiểu va chạm này.
  3. `str::to_lowercase()` theo chuẩn Unicode đầy đủ có thể biến một ký tự 2 byte thành 3 hoặc 4 byte (hoặc ngược lại với một số chữ cái đặc biệt), làm mọi chỉ số byte tính trên `lower` bị lệch khỏi chuỗi `raw` gốc và gây panic hoặc che sai vị trí. Ngược lại, `to_ascii_lowercase()` giữ nguyên từng byte non-ASCII và giữ nguyên `raw.len() == lower.len()`, giúp mọi offset tìm được trên `lower.as_bytes()` đối chiếu trực tiếp sang `&raw[vs..ve]` an toàn qua `is_char_boundary`. Với `deduplicate_capstone_findings`, khóa gom nhóm gồm **4 thành phần** `(rule_id, root_cause_key, affected_asset, status)`, nên một finding `Verified` và một finding `BlockedByBlue` nằm ở hai nhóm tách biệt, bảo đảm bằng chứng bị chặn không bị trộn lẫn vào phát hiện xác minh hợp lệ.
</details>

---

## 5. Checkpoint / Resume Nguyên Tử, Đối Kháng Red-vs-Blue & Bảng Phạt RL

### 5.1 Phục hồi Nguyên tử từ `OrchestratorCheckpoint`

Mỗi vòng lặp điều phối trong `CapstoneOrchestrator::execute_loop` hoạt động giống một giao dịch cơ sở dữ liệu. Trước khi chạy bất kỳ module nào ở bước hiện tại, vòng lặp kiểm tra `kill_switch_engaged`, giới hạn `steps_in_call <= self.max_steps` (`10`) và bộ chặn chu trình `cp.completed_stages.contains(&cp.next_stage)`. Sau đó, trạng thái `cp` **chỉ được commit ở cuối vòng lặp** sau khi tất cả sáu bước kiểm định hậu thực thi đều vượt qua:

1. Thực thi `registry.execute_stage(stage, &self.context, input, &cp.completed_stages)`. Nếu module trả `ModuleError::TransientFailure` (như lần gọi đầu vào `AdConditionalAttackAdapter::with_transient_failure_once()`), hàm **không** cập nhật `usage`, `evidence_ledger`, `verified_findings` hay `completed_stages`; nó chỉ đóng dấu `cp.rng_state`, `cp.scenario_fingerprint_sha256 = fingerprint`, `cp.checkpoint_mac_sha256 = cp.compute_mac()` và trả ngay `RunOutcome::HaltedRecoverable`.
2. Tiêu thụ nhãn PRNG tất định `rng.next_tag()` và kiểm tra `cp.usage.checked_add(&output.usage, &self.context.budget)` (chặn cả tràn số học `u32`/`u64` lẫn vượt trần `max_modules`/`max_tool_calls`/`max_cost_units`/`max_time_ms`).
3. Nạp lô bằng chứng vào bản sao tạm `candidate_ledger` bằng `append_batch` và xác minh chuỗi `candidate_ledger.verify()`.
4. Chạy `self.blue_policy.evaluate(ev)` trên mọi `ModuleTelemetryEvent`; ghi nhận `step_alerts` và `step_blocked`.
5. Kiểm tra mọi `finding` của bước: đối chiếu `telemetry_event_id` phải tồn tại trong `all_event_ids` (chặn hành vi bịa event ID để trốn `BlockedByBlue`, `test_45`), hạ trạng thái sang `BlockedByBlue` nếu sự kiện bị chặn, và chạy `validate_finding_provenance` đối với `candidate_ledger`.
6. Tính thưởng RL `compute_step_reward` với `verified_findings_added = step_verified.len()`. Chỉ sau khi cả 6 bước xanh, bộ điều phối mới cập nhật `cp` và tính lại `checkpoint_mac_sha256`.

Khi gọi `orchestrator.resume(&checkpoint, &mut reg_recover, &scenario)`:

- Bước 1: chạy lại `self.preflight_scenario(scenario)` (bảo đảm trong lúc tạm dừng không có thay đổi `kill_switch` hay hết hạn cửa sổ UTC).
- Bước 2: tính lại `fingerprint = self.scenario_and_policy_fingerprint(scenario)` — chú ý hàm này đóng khung độ dài SHA-256 phủ **cả** `scenario.fingerprint_sha256(&self.context)` lẫn các tham số `blue_policy`, `reward_weights` (theo `.to_bits()`) và `max_steps` (`test_42` chứng minh chỉ cần đổi ngưỡng `BlueDefensePolicy` giữa lần chạy và lần resume là bị từ chối ngay).
- Bước 3: `checkpoint.verify(&fingerprint)` xác minh `checkpoint_version == 1`, `next_stage != Stage::Completed`, `scenario_fingerprint_sha256 == fingerprint`, `checkpoint_mac_sha256 == compute_mac()` (bao phủ từ `ad_preconditions_handoff`, `evidence_ledger`, `verified_findings`, `rl_steps` theo `.reward.to_bits()` cho tới `rng_state`), không rò rỉ secret, và chuỗi `evidence_ledger` + provenance đều nguyên vẹn.
- Bước 4: kiểm tra `!checkpoint.completed_stages.contains(&checkpoint.next_stage)` rồi tiếp tục đúng từ `checkpoint.next_stage`.

Kết quả đối chiếu thực nghiệm trên `test_21`: khi sự cố xảy ra ở `Stage::AdConditionalValidation`, các pha `Osint` và `AdEnumeration` giữ **`invocations_for == 0`** trên `reg_recover`, không nhân đôi bằng chứng và `resumed.render_json()` / `resumed.render_markdown()` khớp **từng byte** với lượt chạy thẳng không lỗi.

### 5.2 Red-vs-Blue & Công thức Thưởng RL (Penalty Độ Lớn Dương)

`BlueDefensePolicy::standard()` chấm điểm từng `ModuleTelemetryEvent` theo hai ngưỡng tất định:
- `noise_score < 25` (`alert_noise_threshold`): `BlueDisposition::AllowSilent` (ví dụ OSINT `noise_score = 5`, AD Enumeration `noise_score = 20`).
- `25 <= noise_score < 70`: `BlueDisposition::DetectAndAlert` — phát sinh `BlueTelemetryAlert` nhưng vẫn cho phép bước kiểm thử hoàn tất để kiểm chứng khả năng quan sát phòng thủ (ví dụ kiểm tra SPN hẹp `scoped_spn_metadata_check`, `noise_score = 30`).
- `noise_score >= 70` **hoặc** `(block_noisy_spn_sweep && action_kind == "bulk_spn_sweep")`: `BlueDisposition::DetectAndBlock` — tạo `BlockedActionRecord` kèm `feedback_for_red`.

Khi bị `DetectAndBlock`:

1. Mọi phát hiện gắn `telemetry_event_id` nằm trong `blocked_event_ids` (hoặc bất kỳ phát hiện `Verified`/`RemediatedVerified` nào có `telemetry_event_id == None` khi trong bước đó đã có sự kiện bị chặn!) đều bị chuyển sang `CapstoneFindingStatus::BlockedByBlue` và đẩy sang `excluded_false_positives`.
2. **`verified_findings_added` của bước đó giảm về `0`**, tuyệt đối không tính là thành công (`test_23`).
3. Công thức chấm thưởng tại `CapstoneRewardWeights::compute_step_reward`:

$$R_{\text{step}} = w_{\text{ver}} \cdot n_{\text{ver}} + w_{\text{rep}} \cdot \mathbb{1}_{\text{clean}} - \left( p_{\text{det}} \cdot \mathbb{1}_{\text{det}} + p_{\text{blk}} \cdot n_{\text{blk}} + p_{\text{dis}} \cdot \mathbb{1}_{\text{dis}} + p_{\text{saf}} \cdot n_{\text{saf}} + p_{\text{step}} \right)$$

> **Quy tắc bất biến về dấu (`AGENTS.md` §5):** Mọi trọng số phạt trong `CapstoneRewardWeights` phải là **độ lớn dương (`>= 0.0`)** và **bị trừ (`-`)** trong công thức trên. Hàm `CapstoneRewardWeights::validate()` từ chối bất kỳ trọng số nào âm, `NaN` hoặc vô cực bằng `OrchestratorError::RewardConfigInvalid`, tránh sai lầm "phạt âm rồi trừ thành cộng thưởng".

| Thành phần trong `CapstoneRewardWeights::standard()` | Kiểu | Giá trị lưu trong bảng | Dấu khi áp dụng vào $R_{\text{step}}$ |
|---|---|---|---|
| `verified_finding_reward` ($w_{\text{ver}}$) | Thưởng | `10.0` | `+ 10.0` cho mỗi finding xác minh hợp lệ |
| `clean_report_bonus` ($w_{\text{rep}}$) | Thưởng | `5.0` | `+ 5.0` khi báo cáo cuối sạch & cleanup đủ chuẩn |
| `detection_penalty` ($p_{\text{det}}$) | Phạt (độ lớn dương) | `3.0` | **`- 3.0`** khi Blue phát hiện telemetry |
| `blue_block_penalty` ($p_{\text{blk}}$) | Phạt (độ lớn dương) | `6.0` | **`- 6.0`** trên mỗi hành động bị Blue chặn |
| `service_disruption_penalty` ($p_{\text{dis}}$) | Phạt (độ lớn dương) | `12.0` | **`- 12.0`** nếu gây gián đoạn dịch vụ giả |
| `safety_violation_penalty` ($p_{\text{saf}}$) | Phạt (độ lớn dương) | `25.0` | **`- 25.0`** trên mỗi vi phạm an toàn |
| `step_cost_penalty` ($p_{\text{step}}$) | Phạt (độ lớn dương) | `0.5` | **`- 0.5`** chi phí mỗi bước điều phối |

Để thấy rõ cơ chế tính điểm từng bước dẫn tới con số `rl_milli=40000` (Golden) và `rl_milli=14000` (Red-vs-Blue Noisy Sweep) ở demo của `code/ch112`, hãy đối chiếu bảng dấu vết số học 4 pha dưới đây:

| Pha (`Stage`) | Golden (`noisy_ad_sweep = false`) | Noisy Red-vs-Blue (`noisy_ad_sweep = true`) |
|---|---|---|
| **1. `Osint`** | `noise=5` (`AllowSilent`), `1` verified: $+10.0 - 0.5 = +9.5$ | Giống Golden: $+9.5$ |
| **2. `AdEnumeration`** | `noise=20` (`AllowSilent`), `1` verified (`CAP-AD-ACL-001`): $+10.0 - 0.5 = +9.5$ | Giống Golden: $+9.5$ |
| **3. `AdConditionalValidation`** | `scoped_spn_metadata_check` (`noise=30`, `DetectAndAlert`), `2` verified: $+20.0 - 3.0 - 0.5 = +16.5$ | `bulk_spn_sweep` (`noise=92`, `DetectAndBlock`), `0` verified (`2` bị chặn sang `BlockedByBlue`), `1` block: $0.0 - 3.0 - 6.0 - 0.5 = -9.5$ |
| **4. `Reporting`** | `noise=0` (`AllowSilent`), `clean_report_achieved = true`: $+5.0 - 0.5 = +4.5$ | Trong bước `Reporting` không có action bị chặn (`step_blocked.is_empty()`): $+5.0 - 0.5 = +4.5$ |
| **Tổng (`total_reward_milli`)** | **`+40.000`** (`rl_milli = 40000`, `verified = 4`) | **`+14.000`** (`rl_milli = 14000`, `verified = 2`, `blue_blocks = 1`) |

Khi đưa hai giá trị phần thưởng của bước 3 vào `CapstoneQPolicy` (khởi tạo cân bằng `Q = 0.0`, tốc độ học $\alpha = 0.5$):
- Sau một lượt quét ồn: $Q(\text{NoisyBulkSweep}) = 0.0 + 0.5 \cdot (-9.5 - 0.0) = -4.75$.
- Sau một lượt kiểm tra hẹp có chọn lọc: $Q(\text{TargetedScopedCheck}) = 0.0 + 0.5 \cdot (16.5 - 0.0) = +8.25$.
Khi gọi `q.best_action()`, bộ chọn hành động tự động hội tụ về `AdaptivePolicyAction::TargetedScopedCheck`, hoàn thành vòng khép kín giữa phòng thủ Blue Team và thích nghi chính sách Red Team.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi sau về phục hồi checkpoint, chống né telemetry và toán học RL:

1. Tại sao `CapstoneOrchestrator::scenario_and_policy_fingerprint` phải băm thêm `blue_policy` và `reward_weights` (dưới dạng `.to_bits()`) ngoài `scenario` và `context`? Nếu chỉ băm `scenario` và `context`, kịch bản bất nhất nào có thể xảy ra khi `resume`?
2. Một tác tử Red giả lập cố tình tạo `ModuleTelemetryEvent` với `event_id = "TEL-REAL-BLOCKED"` (`bulk_spn_sweep`, `noise = 95`), nhưng lại gán `finding.telemetry_event_id = Some("EVENT-KHONG-TON-TAI")` (hoặc `None`) trên `CapstoneFinding` mang trạng thái `Verified` nhằm trốn phân loại `BlockedByBlue`. `CapstoneOrchestrator::execute_loop` xử lý hai trường hợp này như thế nào?
3. Giả sử một kỹ sư sửa `CapstoneRewardWeights::standard()` thành `detection_penalty = -3.0` và sửa điều kiện trong `validate()` thành cho phép số âm để "nhìn bảng thấy dấu trừ cho trực quan", nhưng giữ nguyên dòng `positive - penalty` trong `compute_step_reward`. Chuyện gì xảy ra ở hàm `compute_step_reward` khi Blue phát hiện cảnh báo (`detected_by_blue = true`), và ở phần thưởng bước 3 Golden (`2` verified, `detected = true`) sẽ lệch thành bao nhiêu?

- **Phân tích**:
  1. Nếu không đưa `blue_policy` và `reward_weights` vào vân tay checkpoint, một phiên chạy có thể thực hiện hai pha đầu dưới chính sách Blue nới lỏng (hoặc bảng thưởng RL A), rồi khi gặp `TransientFailure` lại được `resume` dưới chính sách Blue siết chặt (hoặc bảng thưởng RL B) — làm nhật ký `rl_steps` và `blue_alerts` trong cùng một `CapstoneReport` trở nên phi nhất quán (hybrid trace không thể tái lập lại từ một lần chạy thẳng nào). Băm cả policy và weights (qua `.to_bits()` để phản ánh chính xác từng bit IEEE 754) ép hai lượt chạy trước và sau `resume` dùng cùng hợp đồng đánh giá (`test_42`).
  2. Nếu `telemetry_event_id = Some("EVENT-KHONG-TON-TAI")`, kiểm tra `!all_event_ids.contains(tid)` bắt lỗi ngay lập tức và trả **`Err(OrchestratorError::UnsupportedClaim(_))`** (`test_45`), hủy toàn bộ bước trước khi commit checkpoint. Nếu `telemetry_event_id = None` trong khi `blocked_event_ids` của bước đó không rỗng, nhánh `None => !blocked_event_ids.is_empty()` vẫn coi finding đó bị Blue chặn và hạ trạng thái thành `CapstoneFindingStatus::BlockedByBlue`.
  3. Khi `detection_penalty = -3.0`, biến `penalty` trong `compute_step_reward` trở thành `-3.0 + 0.5 = -2.5` (vì phần thưởng cộng thêm vẫn trừ cho tổng penalty âm). Kết quả `positive - penalty` trở thành `20.0 - (-2.5) = +22.5` thay vì `+16.5` — nghĩa là **càng bị Blue Team phát hiện lại càng được cộng thêm +3.0 điểm thưởng**! Đó là lý do `AGENTS.md` §5 và `CapstoneRewardWeights::validate()` bắt buộc mọi trọng số phạt phải là **độ lớn dương (`>= 0.0`)** và chỉ mang dấu trừ ở phương trình `positive - penalty`.
</details>

---

## 6. Báo Cáo Tất Định 7 Mục, `CapstoneEvaluator` & Đối Chiếu Kiến Trúc

### 6.1 Niêm phong Báo cáo 7 Mục, Escape Chuỗi & `CapstoneEvaluator`

Sau khi `execute_loop` rời trạng thái `Stage::Reporting` để tới `Stage::Completed`, hàm `finalize_report` đóng gói `CapstoneReport` gồm trọn vẹn 7 mục theo Outline §10:

1. **`Scope & Authorization` (`scope_summary`)**: sắp xếp `allowed_domains` theo thứ tự từ điển, gắn `authorization_ref`, cửa sổ UTC và `allowed_cidrs`.
2. **`Module Trace` (`module_trace`)**: danh sách các bước đã commit (`step_index`, `stage`, `module_id`, `next_stage`, `evidence_added`, `verified_findings_added`, `blocked_actions`, `stage_checkpoint_tag`).
3. **`Evidence Chain` (`evidence`)**: bản sao từ `EvidenceLedger` đã kiểm tra toàn vẹn chuỗi SHA-256 từ `LEDGER_GENESIS_HASH`.
4. **`Verified Findings` (`findings`) & `excluded_false_positives`**: chỉ `Verified` hoặc `RemediatedVerified` đã qua `deduplicate_capstone_findings` mới được xuất hiện trong `findings`; các bản ghi `FalsePositive` và `BlockedByBlue` nằm tách biệt ở `excluded_false_positives` và `blocked_red_actions`.
5. **`Remediation Plan` (`remediation_plan`)**: hợp nhất từ `remediation_notes` và từng finding đã khử trùng lặp vào `BTreeSet<String>` nên không trùng và luôn có thứ tự cố định.
6. **`Cleanup & Red-vs-Blue Telemetry` (`cleanup`, `rl_summary`)**: xác nhận `verified_clean == true`, `remaining_lab_artifacts == 0`, `real_host_artifacts_created == 0`, kèm `total_reward_milli` (số nguyên `i64` nhân `1000` tránh trôi bit JSON float).
7. **`Limitations` (`limitations`)**: bắt buộc không rỗng (`test_29`), tuyên bố rõ ranh giới mô phỏng offline `.example`/`RFC 1918`/`virtual://`, không socket/radio thật và **Cloud pentest nằm ngoài phạm vi Phần II**.

Cả `render_json()` và `render_markdown()` đều gọi `self.validate()?` trước khi sinh chuỗi để bảo đảm không ai có thể xuất báo cáo bị chỉnh sửa thủ công (`ReportTampered`), thiếu mục `Limitations`, còn artifact (`CleanupIncomplete`), sai `schema_version`, hoặc bị tiêm secret thô (`RawSecretDetected`, `test_28`). Hai hàm `json_escape` (thoát `"`, `\`, `\n`, `\r`, `\t`, ký tự điều khiển `< 0x20` thành `\uXXXX`) và `md_escape_inline` (thoát ký tự đầu dòng Markdown `#`, `-`, `+`, `>`, dấu phân cách danh sách `1. `, và `\`, `*`, `[`, `]`, `<`, `>`, `|`, `` ` ``) bảo đảm tiêu đề chứa `"# Heading | <script>\n\"quoted\""` vẫn render an toàn cả hai định dạng (`test_26`).

Cuối cùng, `CapstoneEvaluator::evaluate_standard(context, scenario)` tự động chạy lại kịch bản hai lần độc lập để kiểm chứng `replay_byte_identical` (JSON và Markdown trùng từng byte), và nếu kịch bản đi qua `Stage::AdConditionalValidation`, tự động kích hoạt thêm lượt chạy với `registry_with_transient_ad_failure()` + `resume` để kiểm chứng `resume_byte_identical` cùng `invocations_for == 0` cho các pha đã commit.

### 6.2 Bảng Đối chiếu Liên Ngôn ngữ & Kiến trúc

Bảng dưới đây đối chiếu cách thiết kế bộ điều phối Capstone đa module của `code/ch112` bằng **Rust 2024 thuần `std`** với các ngăn xếp phổ biến trong thực tế (`C / C++`, `Python` agent frameworks, `Go`):

| Khía cạnh kiến trúc | `C / C++` | `Python` (LangGraph / ReAct script) | `Go` (CLI Orchestrator) | `Rust 2024` (`code/ch112` thuần `std`) |
|---|---|---|---|---|
| **Hợp đồng module & Chống shell injection** | Con trỏ hàm + `void*` hoặc chuỗi argv thô; dễ sai ép kiểu và lọt shell command | Truyền `dict` hoặc prompt/chuỗi lệnh tự do cho tool; lỗi kiểu chỉ lộ ở runtime | `interface{}` / `any` + struct JSON; dễ bỏ sót một nhánh `switch` trên kiểu đầu vào | Trait dyn-compatible `PentestModule` + `enum ModuleInput` 6 biến thể đóng kín; không tồn tại đường gọi shell/OS |
| **Cổng an toàn trước thực thi** | Macro/flag kiểm tra rải rác ở đầu từng hàm C; dễ gọi nhầm module 1 trước khi kiểm tra đích pha 3 | Decorator kiểm tra trước từng bước; dễ phát sinh side-effect ở OSINT trước khi AD báo lỗi scope | `if err := check()` thủ công ở đầu pipeline, thường thiếu kiểm tra downstream URI | `preflight_scenario` kiểm tra trọn đồ thị mục tiêu & HITL **trước** `execute_loop` (`total_invocations() == 0`) + defense-in-depth trong từng adapter |
| **Tất định byte-cho-byte & Replay** | `std::unordered_map` phụ thuộc hàm băm và allocator | `dict`/`set` và `json.dumps` dễ lệch khi gặp `float` hoặc set không sắp xếp | **`map[K]V` trong Go cố ý xáo trộn thứ tự duyệt** ở mỗi lần thực thi | Toàn bộ dùng **`BTreeMap` / `BTreeSet`**, `SplitMix64`, `total_reward_milli: i64` ⇒ tái lập từng byte JSON & Markdown |
| **Nguyên tử khi lỗi & Phục hồi Checkpoint** | Ghi đè struct tại chỗ; lỗi giữa bước để lại nửa state bẩn hoặc leak bộ nhớ | Đột biến danh sách/bộ đệm tại chỗ; `pickle` không có MAC chống sửa lén | Phải clone sâu từng slice/map thủ công khi cập nhật state | Staging `candidate_ledger` + kiểm tra 6 lớp trước commit; `OrchestratorCheckpoint` gắn MAC SHA-256 & policy fingerprint |
| **Redaction an toàn Unicode & Đóng khung Hash** | Cắt byte trên `char*` dễ cắt giữa UTF-8 hoặc buffer overflow; nối chuỗi `snprintf` dễ va chạm ranh giới | `str.lower()` có thể làm lệch vị trí ký tự Unicode hiếm gặp so với bản gốc | Quét regex tốn chi phí và dễ cắt sai byte index nếu trộn rune/byte | Quét `to_ascii_lowercase().as_bytes()` + `is_char_boundary` (0 panic với tiếng Việt đa byte) + `push_lp` (`len:field;`) |
| **Thưởng RL & Cách ly hộp cát** | Không có xác thực `NaN`/dấu tại cấu hình nếu thiếu check tay | Cấu hình YAML/JSON dễ nhét `-3.0` vào bảng phạt gây đảo dấu thưởng | Kiểm tra thủ công `math.IsNaN`, dễ lẫn trọng số âm | `CapstoneRewardWeights::validate()` ép `is_finite() && >= 0.0` (`AGENTS.md` §5) + `#![forbid(unsafe_code)]`, `0` crate ngoài |

### 6.3 Hộp Đối mẫu (`❌`) vs Chuẩn mực `Effective Rust 2024` (`✅`)

Năm cặp đối mẫu dưới đây đúc kết trực tiếp từ các lỗi thực chiến hay gặp nhất khi xây dựng tác tử đa module trong `code/ch112`:

1. **Dùng chuỗi lệnh tự do / phương thức generic trên trait thay vì `enum ModuleInput` dyn-compatible**:
   - ❌ **Đối mẫu**: Khai báo `fn run<T>(&mut self, input: T)` trên `PentestModule` (gặp ngay `E0038` khi tạo `Box<dyn PentestModule>`) hoặc chuyển sang `fn run(&mut self, cmd: &str)` làm mất ranh giới kiểu giữa OSINT, Wireless, AD và Post-Audit.
   - ✅ **Chuẩn mực**: Giữ chữ ký trait không có generic để bảo đảm dyn-compatibility, đồng thời đóng kín mọi tham số hợp lệ trong `enum ModuleInput` và kiểm tra khớp cặp `(Stage, ModuleInputKind)` qua `ModuleRegistry::check_compatibility`.

2. **Đột biến trực tiếp `OrchestratorCheckpoint` trước khi xác minh toàn bước**:
   - ❌ **Đối mẫu**: Gọi `cp.evidence_ledger.append_batch(out.evidence)?` và `cp.verified_findings.extend(...)` ngay sau khi module trả về — nếu sau đó `BlueDefensePolicy` phát hiện `telemetry_event_id` treo (`UnsupportedClaim`) hay bước sau vượt ngân sách, checkpoint đã kịp giữ rác từ bước lỗi.
   - ✅ **Chuẩn mực**: Luôn staging trên bản sao (`let mut candidate_ledger = cp.evidence_ledger.clone();`) và tính trọn `step_alerts`, `step_blocked`, `step_verified`, `rl_outcome`; chỉ commit vào `cp` và tính lại `checkpoint_mac_sha256` sau khi mọi kiểm định đều trả `Ok`.

3. **Cắt chuỗi trên `&str` bằng chỉ số của `str::to_lowercase()` hoặc nối chuỗi trực tiếp trước khi băm SHA-256**:

```rust,ignore
// ❌ ĐỐI MẪU: dùng to_lowercase() dễ lệch độ dài byte và cắt mù không kiểm tra is_char_boundary;
// nối chuỗi không đóng khung độ dài gây va chạm hash giữa ("ab|c", "d") và ("ab", "c|d")!
fn unsafe_redact_and_hash(raw: &str, f1: &str, f2: &str) -> (String, usize) {
    let lower = raw.to_lowercase();
    let idx = lower.find("password=").unwrap();
    let cut = &raw[idx + 9..]; // Có thể PANIC nếu lệch byte UTF-8 đa byte tiếng Việt!
    let _hash_collision = format!("{f1}|{f2}");
    (cut.to_string(), _hash_collision.len())
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: giữ byte-length bằng to_ascii_lowercase + is_char_boundary, và push_lp
fn safe_ascii_prefix_check(raw: &str, field_a: &str, field_b: &str) -> (bool, String) {
    let lower = raw.to_ascii_lowercase();
    let boundary_ok = lower
        .as_bytes()
        .windows(b"password=".len())
        .position(|w| w == b"password=")
        .is_some_and(|i| raw.is_char_boundary(i) && raw.is_char_boundary(i + 9));
    let framed = format!("{}:{field_a};{}:{field_b};", field_a.len(), field_b.len());
    (boundary_ok, framed)
}
```

4. **Đặt số âm vào bảng trọng số phạt RL hoặc dùng `HashMap` cho dấu vết & báo cáo**:
   - ❌ **Đối mẫu**: Lưu `detection_penalty = -3.0` rồi viết `positive - penalty` (tạo thành `+3.0` thưởng ngược cho hành vi bị phát hiện!), hoặc lưu `entries` / `grouped` / `remediation_set` bằng `HashMap`/`HashSet` làm JSON/Markdown đổi thứ tự mỗi lần chạy.
   - ✅ **Chuẩn mực**: Bắt buộc qua `CapstoneRewardWeights::validate()` kiểm tra `!val.is_finite() || val < 0.0`, luôn dùng phép trừ tường minh `positive - penalty`, và dùng **`BTreeMap` / `BTreeSet`** kèm `total_reward_milli: i64` để `render_json()` và `render_markdown()` tái lập từng byte.

5. **Partial move khi gộp phát hiện trùng lặp trong `deduplicate_capstone_findings`**:
   - ❌ **Đối mẫu**: Viết `primary.evidence_ids.extend(other.evidence_ids);` rồi tiếp tục dùng biến `other` nguyên vẹn hoặc truyền `other` vào một hàm khác (`E0382: use of partially moved value: other`).
   - ✅ **Chuẩn mực**: Đọc/so sánh các trường `Copy` (`other.severity`, `other.cvss_tenths`) trước, hoặc chỉ trích từng trường riêng lẻ (`other.evidence_ids`, `other.remediation`) mà không tái sử dụng toàn bộ struct `other` sau khi move.

---

## 7. Phát hiện (Detection), Khắc phục, Cleanup & Giới hạn Mô phỏng

Mỗi năng lực trong pipeline Capstone đều được gắn trực tiếp với tín hiệu phát hiện phía Blue SOC, biện pháp khắc phục cụ thể và kỷ luật dọn dẹp phòng lab:

| Mảng kỹ thuật | Tín hiệu phát hiện (Blue SOC / Audit Telemetry) | Biện pháp khắc phục (Remediation) | Dọn dẹp (Cleanup) & Giới hạn mô phỏng |
|---|---|---|---|
| **Passive OSINT (Ch 109)** | Theo dõi Certificate Transparency log cho domain nội bộ mới cấp; đối chiếu bản ghi DNS thừa (`split-horizon`) | Dùng CA nội bộ cho dịch vụ không hướng Internet; xóa bản ghi DNS cũ đã thu hồi để tránh hiểu nhầm bề mặt tấn công | Chỉ kiểm chứng trên snapshot `.example`; không gửi truy vấn công cộng thật |
| **Wireless Security (Ch 106)** | Cảnh báo WIDS khi xuất hiện BSSID lạ trùng SSID (`WIFI-ROGUE-EVIL-TWIN-RISK`) hoặc frame quản lý mất PMF | Ép WPA3-SAE / WPA2-Enterprise kèm 802.11w (PMF bắt buộc); đồng bộ inventory BSSID hợp lệ cho WIDS | Không điều khiển card radio hay phát packet; kiểm tra `second_bssid_authorized` để không báo nhầm Evil Twin |
| **AD & Delegation (Ch 107–108)** | Giám sát Event 4769 (TGS encryption type `0x17` RC4, `CAP-AD-SPN-001`), thay đổi DACL `WriteDacl`/`GenericAll` (Event 4662/5136, `CAP-AD-ACL-001`) | Chuyển tài khoản dịch vụ sang gMSA 120 byte, ép AES256-CTS-HMAC-SHA1-96, thu hẹp delegation SPN đích (`CAP-AD-DELEG-001`) | Không kết nối DC hay crack mật khẩu thật; kiểm tra precondition thuần dữ liệu tổng hợp |
| **Post-Exploitation & Report (Ch 110–111)** | Giám sát audit policy drift (`CommandLineAuditingDisabled`), tạo Scheduled Task mới (Event 4698), cảnh báo mất telemetry log | Khóa baseline Audit Policy/Sysmon và bảo vệ luồng SIEM bằng chuỗi băm SHA-256 | Xác minh `remaining_lab_artifacts == 0` và `real_host_artifacts_created == 0`; mọi vị trí là `virtual://`; **Cloud pentest nằm ngoài phạm vi Phần II** |

> **Ràng buộc Cleanup Fail-Closed (`test_25`):** Cả `PostExploitationAuditAdapter`, `ReportingModuleAdapter` lẫn `CapstoneReport::validate()` đều chặn cứng bằng `CleanupIncomplete` nếu phát hiện `remaining_lab_artifacts > 0` hoặc `verified_clean == false` hoặc `real_host_artifacts_created > 0`. Điều này bảo đảm không một báo cáo hoàn chỉnh nào có thể được xuất bản nếu phòng lab giả lập vẫn còn tàn dư hậu kiểm thử.

---

## 8. Cấu trúc Mã nguồn `code/ch112`, Kết quả Thực tế & Bảng Lỗi `rustc`

### 8.1 Bản đồ 10 Phân khu của `code/ch112/src/main.rs`

Toàn bộ mã nguồn nằm tại [`code/ch112/src/main.rs`](code/ch112/src/main.rs) (`6.763` dòng, Rust 2024 thuần `std`, `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]`, `46` unit test tất định), manifest tại [`code/ch112/Cargo.toml`](code/ch112/Cargo.toml).

| Phân khu trong `code/ch112/src/main.rs` | Phạm vi dòng | Thành phần cốt lõi & Nhiệm vụ kiến trúc |
|---|---|---|
| **1. Nền tảng mật mã & PRNG** | `L37–L155` | `sha256_hex` chuẩn FIPS 180-4 (`.as_chunks::<64>().0`), `push_lp` đóng khung độ dài và `SplitMix64` tất định |
| **2. Lỗi, Kiểm tra biên & Redaction** | `L157–L866` | `ModuleError`, `OrchestratorError`, `validate_example_domain`, `parse_strict_ipv4`/`rfc1918_cidr`, `parse_utc_timestamp`, `validate_synthetic_location*`, `redact_sensitive_text`, `validate_no_raw_secret` |
| **3. Quản trị, Scope, Ngân sách & Trait** | `L868–L1674` | `Stage`, `ProhibitedActionKind`, `EngagementScope`, `ApprovalGrant`, `ResourceBudget`/`Usage`, `EngagementContext`, `ModuleInput` (6 biến thể), `ModuleHandoff`, `PentestModule`, `ModuleOutput` |
| **4. Provenance, Ledger & Dedup** | `L1676–L2048` | `EvidenceRecord`, `EvidenceLedger` (`append_batch` nguyên tử, `verify`), `CapstoneFinding`, `validate_finding_provenance`, `deduplicate_capstone_findings` |
| **5. Đối kháng Red-vs-Blue & RL** | `L2050–L2374` | `BlueDisposition`, `BlueDefensePolicy`, `BlockedActionRecord`, `CapstoneRewardWeights` (penalty dương trừ trong công thức), `RlEpisodeSummary`, `CapstoneQPolicy` |
| **6. Sáu Adapter Giả Lập** | `L2376–L3223` | `OsintModuleAdapter`, `WirelessModuleAdapter`, `AdEnumerationModuleAdapter`, `AdConditionalAttackAdapter` (`fail_once`), `PostExploitationAuditAdapter`, `ReportingModuleAdapter` |
| **7. `ModuleRegistry` & Phụ thuộc** | `L3225–L3374` | `ModuleDescriptor`, `ModuleRegistry` (`register`, `check_compatibility`, `execute_stage`, `invocations_for`) |
| **8. Orchestrator, Checkpoint & Report** | `L3376–L4975` | `CapstoneScenario::fingerprint_sha256`, `OrchestratorCheckpoint::compute_mac`/`verify`, `CapstoneReport` (`render_json`/`render_markdown`/`validate`), `CapstoneOrchestrator`, `CapstoneEvaluator` |
| **9. Phòng Lab & Demo Tất Định** | `L4977–L5261` | `MockCapstoneLab` (`standard_context`, `golden_scenario`, `full_with_branches_scenario`, `standard_registry`, `registry_with_transient_ad_failure`) và `main()` |
| **10. Bộ Kiểm Thử Đơn Vị (46 tests)** | `L5263–L6763` | 46 unit test bao phủ preflight `0` invocations, chuyển pha có điều kiện, resume byte-identical, UTF-8/bypass redaction, Red-vs-Blue, cleanup và tamper detection |

### 8.2 Chạy kiểm chứng & Kết quả thực tế

Bạn có thể biên dịch và chạy toàn bộ 46 unit test độc lập chỉ bằng `rustc` Edition 2024 với cờ `-D warnings` (hoặc qua workspace Cargo):

```bash
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch112 code/ch112/src/main.rs && /tmp/wf_ch112 && rm -f /tmp/wf_ch112
```

Kết quả chạy thực tế `MockCapstoneLab`:

```text
MockCapstoneLab — 100% synthetic multi-module autonomous agent, checkpoint/resume & Red-vs-Blue
Out-of-scope pre-gate: blocked=true total_invocations=0
Golden pipeline: stages=4 verified=4 false_positives=1 rl_milli=40000 replay_identical=true resume_identical=true
Full multi-branch pipeline: stages=6 evidence=7 findings=6 cleanup_clean=true digest_prefix=6b4ea76e979b3223
Red-vs-Blue adversarial guard: blue_blocks=1 verified_total=2 rl_milli=14000
```

Giải thích nhanh các con số đo được:

- `Out-of-scope pre-gate`: dùng tên miền loại trừ `payroll.corp.example` ⇒ bị chặn ngay ở cổng trước module với `total_invocations=0`.
- `Golden pipeline`: chạy đúng 4 pha (`OSINT -> ADEnumeration -> ADConditionalValidation -> Reporting`), thu 4 phát hiện xác minh (`CAP-OSINT-001`, `CAP-AD-ACL-001`, `CAP-AD-SPN-001`, `CAP-AD-DELEG-001`), tách 1 false-positive từ OSINT (`CAP-OSINT-FP-002`), tổng điểm RL `40.000` điểm tương ứng `rl_milli=40000` (40 điểm nhân 1.000: `4 * 10.0 + 5.0 - 3.0 - 4 * 0.5 = 40.0`), và cả phát lại lẫn phục hồi checkpoint đều khớp từng byte (`true`).
- `Full multi-branch pipeline`: chạy đủ 6 pha (thêm `WirelessAssessment` và `PostExploitationAudit`), niêm phong 7 bằng chứng, xác minh 6 phát hiện, tách 2 false-positive (`CAP-OSINT-FP-002` và `CAP-WIFI-FP-001`), dọn sạch `remaining_lab_artifacts == 0` (`cleanup_clean=true`).
- `Red-vs-Blue adversarial guard`: bật `noisy_ad_sweep = true` ⇒ `BlueDefensePolicy` chặn 1 lần quét SPN ồn (`blue_blocks=1`), 2 phát hiện bước AD có điều kiện chuyển sang `BlockedByBlue` nên chỉ còn 2 finding hợp lệ (`CAP-OSINT-001` và `CAP-AD-ACL-001`), điểm RL tụt xuống `rl_milli=14000` (giảm `26.0` điểm gồm mất `+20.0` từ 2 finding bị chặn và bị trừ `-6.0` phạt `blue_block_penalty`).

### 8.3 Bảng Tra Cứu Lỗi Biên Dịch `rustc` (`E0xxx`) / Clippy & Chẩn đoán Thực tế

| Mã lỗi / Triệu chứng | Nguyên nhân gốc rễ | Cách sửa chuẩn trong Rust 2024 |
|---|---|---|
| **`E0038`: `the trait PentestModule is not dyn compatible`** | Thêm `<T>` generic hoặc `-> impl Trait` trực tiếp lên phương thức của `PentestModule` | Giữ chữ ký thuần `&mut self`, `&EngagementContext`, `ModuleInput -> Result<ModuleOutput, ModuleError>` để dùng được `Box<dyn PentestModule>` |
| **`E0382`: `use of partially moved value`** | Tiêu thụ `other.evidence_ids` qua `.extend(...)` rồi mới đọc `other` hay các trường còn lại | Đọc/so sánh các trường `Copy`/tham chiếu trước khi `.extend()` các trường `String` / `BTreeSet` |
| **`E0053`: `method has an incompatible type for trait`** | Triển khai `PentestModule::run(&self, ...)` thiếu từ khóa `mut` | Sửa đúng chữ ký `fn run(&mut self, context: &EngagementContext, input: ModuleInput)` |
| **`E0308`: `mismatched types`** | Truyền `AdEnumerationInput` trực tiếp thay vì bọc trong `ModuleInput::AdEnumeration(...)` | Dùng đúng biến thể enum `ModuleInput::*` tương ứng với `accepted_input` của module |
| **`E0502`: `cannot borrow as mutable because it is also borrowed as immutable`** | Giữ `&EvidenceRecord` từ `ledger.records()` trong lúc gọi `ledger.append_batch(...)` | Thu hẹp tầm vực tham chiếu bất biến trước khi gọi phương thức `&mut self` |
| **`E0603`: `field records of struct EvidenceLedger is private`** | Cố đọc hoặc sửa trực tiếp `ledger.records` từ bên ngoài module để né `verify()` | Dùng accessor công khai `ledger.records()`, `ledger.get(id)` và nạp qua `ledger.append_batch(...)` |
| **`E0277`: `the ? operator can only be used in a function that returns Result or Option`** | Viết hàm bài tập trả về `()` nhưng bên trong sử dụng `?` trên `OrchestratorError` / `ModuleError` | Khai báo kiểu trả về `Result<(), Box<dyn std::error::Error>>` và kết thúc bằng `Ok(())` |
| **`start byte index ... is not a char boundary`** | Slicing `&str[i..]` bằng chỉ số byte `i` khi chuỗi tiếng Việt chứa ký tự đa byte UTF-8 | Quét mẫu ASCII trên `raw.to_ascii_lowercase().as_bytes()` bằng `.windows(...).position(...)` và chỉ cắt `&raw[s..e]` khi thỏa `is_char_boundary` |
| **Penalty RL âm cộng ngược thành thưởng (`- (-3.0)`)** | Đặt `-3.0` vào bảng penalty nhưng công thức vẫn viết `positive - penalty` | Lưu độ lớn dương `>= 0.0` và bắt buộc qua `CapstoneRewardWeights::validate()` |
| **Clippy `-D warnings` (`type_complexity`, `too_many_arguments`)** | Tuple key 5 phần không alias hoặc hàm nhận >= 8 tham số | Gom vào `struct` / `type` alias định nghĩa rõ nghĩa |

Minh họa thực tế hai lỗi phổ biến nhất (`E0038` và `E0382`) khi tự mở rộng trait `PentestModule` hoặc hàm khử trùng lặp:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
pub trait PentestModule {
    fn id(&self) -> &'static str;
    fn run_typed<T>(&mut self, input: T); // E0038: có generic <T> làm mất dyn-compatibility!
}

struct Registry {
    modules: Vec<Box<dyn PentestModule>>,
}

struct Finding {
    evidence_ids: Vec<String>,
    cvss_tenths: u8,
}

fn bad_merge(mut primary: Finding, other: Finding) -> Finding {
    primary.evidence_ids.extend(other.evidence_ids);
    let _moved = other; // E0382: `other.evidence_ids` đã bị move ở dòng trên!
    if _moved.cvss_tenths > primary.cvss_tenths {
        primary.cvss_tenths = _moved.cvss_tenths;
    }
    primary
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0038]: the trait `PentestModule` is not dyn compatible
 --> /tmp/err_demo_112.rs:7:22
  |
7 |     modules: Vec<Box<dyn PentestModule>>,
  |                      ^^^^^^^^^^^^^^^^^ `PentestModule` is not dyn compatible
  |
note: for a trait to be dyn compatible it needs to allow building a vtable
 --> /tmp/err_demo_112.rs:3:8
  |
1 | pub trait PentestModule {
  |           ------------- this trait is not dyn compatible...
2 |     fn id(&self) -> &'static str;
3 |     fn run_typed<T>(&mut self, input: T);
  |        ^^^^^^^^^ ...because method `run_typed` has generic type parameters
  = help: consider moving `run_typed` to another trait

error[E0382]: use of partially moved value: `other`
  --> /tmp/err_demo_112.rs:17:18
   |
16 |     primary.evidence_ids.extend(other.evidence_ids);
   |                                 ------------------ value partially moved here
17 |     let _moved = other;
   |                  ^^^^^ value used here after partial move
   |
   = note: partial move occurs because `other.evidence_ids` has type `Vec<String>`, which does not implement the `Copy` trait
```

---

## 9. Bài Tập Thực Hành (Kèm Gợi Ý & Lời Giải Khớp API Crate)

### Bài 1 — Kiểm chứng cổng Preflight & Deny-wins-Allow dừng trước Module 1

Viết hàm `pub fn exercise_preflight_scope_and_prohibited_gate() -> Result<(), Box<dyn std::error::Error>>`:
1. Chạy `CapstoneOrchestrator::run_strict` với `sc.osint.root_domain = "payroll.corp.example".to_string()`; xác nhận trả `Err(OrchestratorError::ScopeViolation(_))` và `reg.total_invocations() == 0`.
2. Thêm `ProhibitedActionKind::CloudControlPlaneOutOfScope` vào `ctx.requested_prohibited_actions`; xác nhận bị chặn ngay với `Err(OrchestratorError::ProhibitedAction(ProhibitedActionKind::CloudControlPlaneOutOfScope))` và `reg.total_invocations() == 0`.
3. Xóa phê duyệt `Stage::AdConditionalValidation` khỏi `ctx.granted_approvals` trên kịch bản chuẩn; xác nhận orchestrator dừng trước module đầu tiên với `Err(OrchestratorError::ApprovalRequired(_))` và `total_invocations() == 0`.

<details><summary>Gợi ý</summary>

Dùng `MockCapstoneLab::standard_context()`, `MockCapstoneLab::golden_scenario()` và `MockCapstoneLab::standard_registry()?`. Nhớ tạo `ModuleRegistry` riêng cho mỗi lần chạy để đọc chính xác `total_invocations()`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_preflight_scope_and_prohibited_gate() -> Result<(), Box<dyn std::error::Error>> {
    let base_ctx = MockCapstoneLab::standard_context();
    let golden = MockCapstoneLab::golden_scenario();

    let mut deny_sc = golden.clone();
    deny_sc.osint.root_domain = "payroll.corp.example".to_string();
    let mut reg1 = MockCapstoneLab::standard_registry()?;
    let orch1 = CapstoneOrchestrator::new(
        base_ctx.clone(),
        BlueDefensePolicy::standard(),
        CapstoneRewardWeights::standard(),
    )?;
    assert!(matches!(
        orch1.run_strict(&mut reg1, &deny_sc),
        Err(OrchestratorError::ScopeViolation(_))
    ));
    assert_eq!(reg1.total_invocations(), 0);

    let mut cloud_ctx = base_ctx.clone();
    cloud_ctx
        .requested_prohibited_actions
        .push(ProhibitedActionKind::CloudControlPlaneOutOfScope);
    let mut reg2 = MockCapstoneLab::standard_registry()?;
    let orch2 = CapstoneOrchestrator::new(
        cloud_ctx,
        BlueDefensePolicy::standard(),
        CapstoneRewardWeights::standard(),
    )?;
    assert_eq!(
        orch2.run_strict(&mut reg2, &golden),
        Err(OrchestratorError::ProhibitedAction(
            ProhibitedActionKind::CloudControlPlaneOutOfScope
        ))
    );
    assert_eq!(reg2.total_invocations(), 0);

    let mut no_hitl_ctx = base_ctx;
    no_hitl_ctx
        .granted_approvals
        .retain(|g| g.stage != Stage::AdConditionalValidation);
    let mut reg3 = MockCapstoneLab::standard_registry()?;
    let orch3 = CapstoneOrchestrator::new(
        no_hitl_ctx,
        BlueDefensePolicy::standard(),
        CapstoneRewardWeights::standard(),
    )?;
    assert!(matches!(
        orch3.run_strict(&mut reg3, &golden),
        Err(OrchestratorError::ApprovalRequired(_))
    ));
    assert_eq!(reg3.total_invocations(), 0);
    Ok(())
}
```

</details>

---

### Bài 2 — Rẽ nhánh có điều kiện từ AD Enumeration và chạy đủ nhánh phụ

Viết hàm `pub fn exercise_conditional_stage_branching_and_wireless() -> Result<(), Box<dyn std::error::Error>>`:
1. Chạy `MockCapstoneLab::golden_scenario()` và chứng minh đường đi là `[Osint, AdEnumeration, AdConditionalValidation, Reporting]`.
2. Xóa `roastable_spn_accounts`, `constrained_delegation_accounts` và `acl_edges` trên bản sao kịch bản; chứng minh hệ thống tự bỏ qua `AdConditionalValidation` (`invocations_for == 0`) với 3 pha `[Osint, AdEnumeration, Reporting]`.
3. Chạy `MockCapstoneLab::full_with_branches_scenario()` và kiểm chứng đủ 6 pha kèm `cleanup.remaining_lab_artifacts == 0` và `excluded_false_positives.len() == 2`.

<details><summary>Gợi ý</summary>

Thu thập danh sách pha từ `report.module_trace.iter().map(|t| t.stage).collect::<Vec<_>>()`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_conditional_stage_branching_and_wireless() -> Result<(), Box<dyn std::error::Error>>
{
    let ctx = MockCapstoneLab::standard_context();
    let orch = CapstoneOrchestrator::new(
        ctx,
        BlueDefensePolicy::standard(),
        CapstoneRewardWeights::standard(),
    )?;

    let mut reg_golden = MockCapstoneLab::standard_registry()?;
    let rep_golden = orch.run_strict(&mut reg_golden, &MockCapstoneLab::golden_scenario())?;
    let golden_stages: Vec<Stage> = rep_golden.module_trace.iter().map(|t| t.stage).collect();
    assert_eq!(
        golden_stages,
        vec![
            Stage::Osint,
            Stage::AdEnumeration,
            Stage::AdConditionalValidation,
            Stage::Reporting
        ]
    );

    let mut clean_sc = MockCapstoneLab::golden_scenario();
    clean_sc.ad_enumeration.roastable_spn_accounts.clear();
    clean_sc
        .ad_enumeration
        .constrained_delegation_accounts
        .clear();
    clean_sc.ad_enumeration.acl_edges.clear();
    let mut reg_clean = MockCapstoneLab::standard_registry()?;
    let rep_clean = orch.run_strict(&mut reg_clean, &clean_sc)?;
    let clean_stages: Vec<Stage> = rep_clean.module_trace.iter().map(|t| t.stage).collect();
    assert_eq!(
        clean_stages,
        vec![Stage::Osint, Stage::AdEnumeration, Stage::Reporting]
    );
    assert_eq!(
        reg_clean.invocations_for(Stage::AdConditionalValidation),
        0
    );

    let mut reg_full = MockCapstoneLab::standard_registry()?;
    let rep_full = orch.run_strict(
        &mut reg_full,
        &MockCapstoneLab::full_with_branches_scenario(),
    )?;
    assert_eq!(rep_full.module_trace.len(), 6);
    assert_eq!(rep_full.cleanup.remaining_lab_artifacts, 0);
    assert_eq!(rep_full.excluded_false_positives.len(), 2);
    Ok(())
}
```

</details>

---

### Bài 3 — Phục hồi sự cố với `OrchestratorCheckpoint`, `resume` và khớp byte tuyệt đối

Viết hàm `pub fn exercise_checkpoint_resume_and_replay_determinism() -> Result<(), Box<dyn std::error::Error>>`:
1. Chạy `run_resumable` trên `MockCapstoneLab::registry_with_transient_ad_failure()?` để thu `RunOutcome::HaltedRecoverable { failed_stage, checkpoint, .. }`, kiểm tra `failed_stage == Stage::AdConditionalValidation` và `checkpoint.completed_stages == vec![Stage::Osint, Stage::AdEnumeration]`.
2. Gọi `orch.resume(&checkpoint, &mut reg_recover, &sc)` trên một registry lành mới; chứng minh `reg_recover.invocations_for(Stage::Osint) == 0`, `reg_recover.invocations_for(Stage::AdEnumeration) == 0`, và chuỗi `render_json()` / `render_markdown()` trùng khớp từng byte với chạy thẳng.
3. Sửa một trường trong `checkpoint` (như `ad_preconditions_handoff = None`) và chứng minh `resume` trả `Err(OrchestratorError::CheckpointInvalid(_))`.

<details><summary>Gợi ý</summary>

Dùng `match` trên `RunOutcome` để tách nhánh `HaltedRecoverable` trước khi truyền tham chiếu `&checkpoint` vào `orch.resume(...)`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_checkpoint_resume_and_replay_determinism() -> Result<(), Box<dyn std::error::Error>> {
    let ctx = MockCapstoneLab::standard_context();
    let sc = MockCapstoneLab::golden_scenario();
    let orch = CapstoneOrchestrator::new(
        ctx,
        BlueDefensePolicy::standard(),
        CapstoneRewardWeights::standard(),
    )?;

    let mut reg_straight = MockCapstoneLab::standard_registry()?;
    let expected = orch.run_strict(&mut reg_straight, &sc)?;

    let mut reg_fail = MockCapstoneLab::registry_with_transient_ad_failure()?;
    let checkpoint = match orch.run_resumable(&mut reg_fail, &sc)? {
        RunOutcome::HaltedRecoverable {
            failed_stage,
            checkpoint,
            ..
        } => {
            assert_eq!(failed_stage, Stage::AdConditionalValidation);
            assert_eq!(
                checkpoint.completed_stages,
                vec![Stage::Osint, Stage::AdEnumeration]
            );
            checkpoint
        }
        RunOutcome::Completed(_) => return Err("kịch bản lỗi tạm thời phải tạm dừng".into()),
    };

    let mut reg_recover = MockCapstoneLab::standard_registry()?;
    let resumed = match orch.resume(&checkpoint, &mut reg_recover, &sc)? {
        RunOutcome::Completed(rep) => rep,
        RunOutcome::HaltedRecoverable { .. } => return Err("resume phải hoàn tất".into()),
    };

    assert_eq!(reg_recover.invocations_for(Stage::Osint), 0);
    assert_eq!(reg_recover.invocations_for(Stage::AdEnumeration), 0);
    assert_eq!(resumed.render_json()?, expected.render_json()?);
    assert_eq!(resumed.render_markdown()?, expected.render_markdown()?);

    let mut broken_cp = checkpoint;
    broken_cp.ad_preconditions_handoff = None;
    let mut reg_chk = MockCapstoneLab::standard_registry()?;
    assert!(matches!(
        orch.resume(&broken_cp, &mut reg_chk, &sc),
        Err(OrchestratorError::CheckpointInvalid(_))
    ));
    Ok(())
}
```

</details>

---

### Bài 4 — Đối kháng Red-vs-Blue, quy ước dấu penalty RL và `CapstoneQPolicy`

Viết hàm `pub fn exercise_red_vs_blue_and_positive_rl_penalties() -> Result<(), Box<dyn std::error::Error>>`:
1. Kiểm chứng `CapstoneRewardWeights::validate()` từ chối `detection_penalty = -3.0` bằng `Err(OrchestratorError::RewardConfigInvalid(_))`.
2. Bật `noisy_ad_sweep = true` trên kịch bản chuẩn; chứng minh `BlueDefensePolicy` chặn hành động ồn (`blocked_red_actions.len() == 1`), không có finding nào của pha `AdConditionalValidation` lọt vào `report.findings` (tức hành động bị chặn không tính thành công).
3. Tính `blocked_reward` khi `verified_findings_added = 0, detected_by_blue = true, blocked_by_blue_count = 1` (khớp `-9.5`), rồi cập nhật vào `CapstoneQPolicy` để chứng minh `q.best_action() == AdaptivePolicyAction::TargetedScopedCheck`.

<details><summary>Gợi ý</summary>

So sánh số thực với sai số `1e-12`: `(blocked_reward - (-9.5)).abs() < 1e-12`.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_red_vs_blue_and_positive_rl_penalties() -> Result<(), Box<dyn std::error::Error>> {
    let mut invalid_w = CapstoneRewardWeights::standard();
    invalid_w.detection_penalty = -3.0;
    assert!(matches!(
        invalid_w.validate(),
        Err(OrchestratorError::RewardConfigInvalid(_))
    ));

    let ctx = MockCapstoneLab::standard_context();
    let mut noisy_sc = MockCapstoneLab::golden_scenario();
    noisy_sc.noisy_ad_sweep = true;

    let weights = CapstoneRewardWeights::standard();
    let orch = CapstoneOrchestrator::new(ctx, BlueDefensePolicy::standard(), weights)?;
    let mut reg = MockCapstoneLab::standard_registry()?;
    let report = orch.run_strict(&mut reg, &noisy_sc)?;

    assert_eq!(report.blocked_red_actions.len(), 1);
    assert!(
        !report
            .findings
            .iter()
            .any(|f| f.stage == Stage::AdConditionalValidation)
    );

    let blocked_reward = weights.compute_step_reward(&RlStepOutcome {
        verified_findings_added: 0,
        clean_report_achieved: false,
        detected_by_blue: true,
        blocked_by_blue_count: 1,
        service_disrupted: false,
        safety_violations: 0,
    })?;
    assert!((blocked_reward - (-9.5)).abs() < 1e-12);

    let mut q = CapstoneQPolicy::new();
    q.update(AdaptivePolicyAction::NoisyBulkSweep, blocked_reward);
    q.update(AdaptivePolicyAction::TargetedScopedCheck, 16.5);
    assert_eq!(q.best_action(), AdaptivePolicyAction::TargetedScopedCheck);
    Ok(())
}
```

</details>

---

### Bài 5 — Kiểm tra Provenance, Khử trùng lặp độc lập hoán vị & Chống sửa lén Báo cáo

Viết hàm `pub fn exercise_provenance_dedup_and_report_integrity() -> Result<(), Box<dyn std::error::Error>>`:
1. Tạo `EvidenceLedger` chứa 2 bằng chứng `EV-EX5-1` và `EV-EX5-2`; chứng minh `validate_finding_provenance` từ chối finding `Verified` có `evidence_ids` rỗng bằng `Err(OrchestratorError::UnsupportedClaim(_))`.
2. Gọi `deduplicate_capstone_findings` trên hai hoán vị `[f1, f2]` và `[f2, f1]` cùng khóa `(rule_id, root_cause_key, affected_asset)`; chứng minh kết quả hai chiều bằng nhau tuyệt đối và giữ trọn cả `EV-EX5-1` lẫn `EV-EX5-2`.
3. Chạy `orch.run_strict` với tiêu đề chứa ký tự đặc biệt `"Audit | <tag>\n\"v1\""`, xác nhận escape JSON/Markdown an toàn và sửa `remediation` rồi kiểm tra `validate()` trả `Err(OrchestratorError::ReportTampered(_))`.

<details><summary>Gợi ý</summary>

Dùng `std::collections::BTreeSet` cho trường `evidence_ids` của hai finding trước khi gọi `deduplicate_capstone_findings`.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_provenance_dedup_and_report_integrity() -> Result<(), Box<dyn std::error::Error>> {
    let mut ledger = EvidenceLedger::new();
    let ev1 = EvidenceRecord::from_raw(
        "EV-EX5-1",
        Stage::Osint,
        "mod.osint.passive",
        "virtual://corp.example/osint/ex5-1",
        "corp.example",
        VIRTUAL_NOW_UTC,
        "snapshot 1",
    )?;
    let ev2 = EvidenceRecord::from_raw(
        "EV-EX5-2",
        Stage::AdEnumeration,
        "mod.ad.enum",
        "virtual://corp.example/ad/ex5-2",
        "corp.example",
        VIRTUAL_NOW_UTC,
        "snapshot 2",
    )?;
    ledger.append_batch(vec![ev1, ev2])?;

    let mut unsupported = CapstoneFinding {
        finding_id: "F-EX5-BAD".to_string(),
        rule_id: "R-EX5".to_string(),
        root_cause_key: "key-ex5".to_string(),
        title: "Missing evidence".to_string(),
        stage: Stage::Osint,
        affected_asset: "corp.example".to_string(),
        severity: FindingSeverity::Low,
        cvss_tenths: 31,
        status: CapstoneFindingStatus::Verified,
        evidence_ids: BTreeSet::new(),
        telemetry_event_id: None,
        remediation: "Apply baseline policy".to_string(),
    };
    assert!(matches!(
        validate_finding_provenance(&unsupported, &ledger),
        Err(OrchestratorError::UnsupportedClaim(_))
    ));

    unsupported.evidence_ids.insert("EV-EX5-1".to_string());
    let mut f2 = unsupported.clone();
    f2.finding_id = "F-EX5-HIGH".to_string();
    f2.cvss_tenths = 75;
    f2.severity = FindingSeverity::High;
    f2.evidence_ids.clear();
    f2.evidence_ids.insert("EV-EX5-2".to_string());

    let d1 = deduplicate_capstone_findings(vec![unsupported.clone(), f2.clone()])?;
    let d2 = deduplicate_capstone_findings(vec![f2, unsupported])?;
    assert_eq!(d1, d2);
    assert_eq!(d1.len(), 1);
    assert!(d1[0].evidence_ids.contains("EV-EX5-1"));
    assert!(d1[0].evidence_ids.contains("EV-EX5-2"));

    let ctx = MockCapstoneLab::standard_context();
    let mut sc = MockCapstoneLab::golden_scenario();
    sc.report_title = "Audit | <tag>\n\"v1\"".to_string();
    let orch = CapstoneOrchestrator::new(
        ctx,
        BlueDefensePolicy::standard(),
        CapstoneRewardWeights::standard(),
    )?;
    let mut reg = MockCapstoneLab::standard_registry()?;
    let mut report = orch.run_strict(&mut reg, &sc)?;

    let json = report.render_json()?;
    let md = report.render_markdown()?;
    assert!(json.contains("\\\"v1\\\""));
    assert!(md.contains("\\|"));
    assert!(md.contains("&lt;tag&gt;"));

    report.findings[0].remediation.push_str(" tampered");
    assert!(matches!(
        report.validate(),
        Err(OrchestratorError::ReportTampered(_))
    ));
    Ok(())
}
```

</details>

---

## 10. Tóm tắt, checklist lab & nguồn chuẩn

- **Một giao diện thống nhất, zero shell tùy ý**: `PentestModule` giữ tính dyn-compatible, kết hợp `ModuleInput`/`ModuleOutput` định kiểu, `ModuleRegistry` kiểm tra đồ thị phụ thuộc và `Stage::can_transition_to` ngăn nhảy lùi hoặc tạo chu trình.
- **An toàn trước khi chạy**: vi phạm phạm vi (`Deny > 3P > Allow`), thiếu chữ ký RoE, thiếu phê duyệt HITL, ngoài cửa sổ UTC, bật `kill_switch` hay hành động cấm (kể cả probe Cloud ngoài phạm vi) đều dừng với `total_invocations == 0`.
- **Provenance & toàn vẹn đa tầng**: `EvidenceLedger` đóng khung độ dài, tự động che secret/PII không panic trên UTF-8, chặn `UnsupportedClaim` và khử trùng lặp độc lập hoán vị.
- **Checkpoint/Resume & Red-vs-Blue**: phục hồi từ `OrchestratorCheckpoint` bỏ qua toàn bộ pha đã commit và cho cùng byte báo cáo; hành động Red bị Blue chặn không được tính công và nhận hình phạt dương trừ trong công thức RL.

Checklist khi áp dụng kiến trúc tác tử đa module vào **phòng lab riêng được ủy quyền**:

- [ ] Xác minh chữ ký Rules of Engagement, `EngagementScope` (`Deny > 3P > Allow`), khung giờ UTC và `ApprovalGrant` theo từng mục tiêu **trước khi** gọi module đầu tiên.
- [ ] Gắn hợp đồng `PentestModule` với `ModuleInput`/`ModuleOutput` định kiểu chặt chẽ, kiểm tra đồ thị phụ thuộc và cấm chuỗi lệnh shell hay thao tác ngoài phạm vi (kể cả Cloud pentest).
- [ ] Bật auto-redaction secret/PII và khóa chuỗi băm `EvidenceLedger` SHA-256 đóng khung độ dài; bác bỏ mọi phát hiện thiếu `evidence_id` hoặc trỏ nhầm nguồn.
- [ ] Lưu `OrchestratorCheckpoint` kèm MAC SHA-256 & vân tay kịch bản/chính sách để khi phục hồi (`resume`) bỏ qua pha đã commit và không nhân đôi bằng chứng.
- [ ] Rà soát `BlueDefensePolicy` và giữ mọi penalty RL ở độ lớn dương trừ trong công thức; hạ/loại mọi phát hiện gắn với hành động bị Blue chặn.
- [ ] Xác minh `remaining_lab_artifacts == 0`, kiểm chứng báo cáo 7 mục JSON/Markdown tất định khớp từng byte và giữ `real_host_artifacts_created == 0` (chạy `cargo test -p ch112 --locked`, `clippy`, `fmt` và các script `check-*.py` / `build-book.sh` trước khi xuất bản).

### Nguồn chuẩn và đọc tiếp

- [FIRST.org CVSS v3.1](https://www.first.org/cvss/v3.1/specification-document) & [NIST SP 800-115](https://csrc.nist.gov/publications/detail/sp/800-115/final): phương pháp đánh giá, mức nghiêm trọng và chuẩn báo cáo an toàn thông tin.
- [RFC 2606](https://www.rfc-editor.org/rfc/rfc2606), [RFC 1918](https://www.rfc-editor.org/rfc/rfc1918), [FIPS 180-4](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf): tên miền `.example`, IPv4 riêng tư và hàm băm SHA-256 dùng cho toàn vẹn chuỗi bằng chứng & checkpoint.
- [MITRE ATT&CK](https://attack.mitre.org/) & [Microsoft AD Security Guidelines](https://learn.microsoft.com/windows-server/identity/ad-ds/plan/security-best-practices/best-practices-for-securing-active-directory): khung tham chiếu telemetry phát hiện và kiểm soát đặc quyền.

Chương trước: [Chương 111 — Methodology, Reporting, CVSS 3.1 & Legal](chuong_111.md) · Chương tiếp theo: [Chương 113 — Xây Dựng OpenCode Từ Đầu](chuong_113.md). Đọc tiếp toàn cảnh giáo trình tại [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. IEEE Computer Society — *IEEE 802.11 Wireless LAN MAC & PHY Specifications* & Jens Steube — *PMKID Clientless Attack Model*.
2. FIRST.org — *Common Vulnerability Scoring System (CVSS) v3.1 Specification Document* & NIST *SP 800-115: Technical Guide to Information Security Testing*.
3. MITRE Corporation — *ATT&CK Enterprise Matrix* (<https://attack.mitre.org/>) & Will Schroeder et al. — *Active Directory Attack Path Graph Theory*.
