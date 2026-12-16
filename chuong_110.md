# Chương 110: Post-Exploitation & Persistence Audit — Baseline Diff, Kiểm Kê Persistence, Lateral Graph, Telemetry & Cleanup Lũy Đẳng

> **Phạm vi hợp pháp và giới hạn bắt buộc:** chương này phục vụ kiểm toán phòng thủ và xác minh hậu khai thác trong phòng thí nghiệm được ủy quyền. Toàn bộ crate `ch110` (`MockPostExploit`) hoạt động hoàn toàn trên **snapshot chỉ đọc trong bộ nhớ**: mọi host đều là tên miền giả định `.example` (RFC 2606), mọi địa chỉ IP đều thuộc RFC 1918, mọi vị trí đều dùng scheme ảo `virtual://<host.example>/<subsystem>/<entry>` (chặn đường dẫn OS thật), và mọi thay đổi khi cleanup chỉ diễn ra trong `MockCleanupState` cô lập. Crate **không** đọc file hệ thống, **không** chạy tiến trình hay lệnh shell, **không** mở socket, **không** thu thập hoặc dump credential thật (`LsassDump`, `SamDump`, `ShadowRead`, `TokenTheft`, `RegistrySecretExtract` đều bị chặn bởi `CredentialHarvestingProhibited`) và **không** trình bày kỹ thuật né tránh hệ thống phát hiện (evasion).

## 1. Giới thiệu & Mục tiêu học tập

### 1.1 Từ kiểm toán bàn giao kho bạc tới kiểm kê hậu khai thác

Hãy tưởng tượng sau một cuộc diễn tập kiểm tra an ninh tại một tòa nhà trụ sở giả định, đội kiểm toán bước vào với một nguyên tắc sắt đá: **không tự ý đục tường, không mang theo khóa vạn năng và không mở két sắt thật**. Thay vào đó, họ mang theo hai bộ hồ sơ niêm phong độc lập và bất biến:

1. **Hồ sơ niêm phong ban đầu (`baseline_snapshots`)**: bản kê toàn bộ ổ khóa cửa, camera hành lang, tài khoản bảo vệ trực ca, tác vụ bảo trì định kỳ, cấu hình nhật ký an ninh và danh mục tệp cấu hình chuẩn trước giờ diễn tập.
2. **Hồ sơ hiện trạng (`current_snapshots`)**: ảnh chụp toàn vẹn sau giờ diễn tập ở cùng thời điểm kiểm toán (`audit_time`).

Trong nhiều giáo trình hoặc kịch bản thử nghiệm non kinh nghiệm, giai đoạn "hậu khai thác" (post-exploitation) thường bị đánh đồng với việc thu thập mật khẩu, đổ bộ công cụ lên hệ thống hoặc chạy kịch bản xóa dấu vết tùy tiện. Thực tế vận hành trong các đợt kiểm thử xâm nhập chuyên nghiệp (như OSCP hoặc Red Team/Purple Team có ủy quyền) hoàn toàn ngược lại: giá trị cốt lõi của giai đoạn hậu khai thác nằm ở **khả năng chứng minh tác động có kiểm soát**, **đo đạc chính xác tầm lan truyền thực tế**, **đối chiếu khoảng trống giám sát (telemetry gap)** và **khôi phục sạch sẽ hiện trạng về đúng baseline ban đầu** mà không làm tổn hại tài nguyên sản xuất.

Công việc của kiểm toán viên hậu khai thác gồm bốn nhiệm vụ rành mạch, tách biệt hoàn toàn giữa **đọc kiểm chứng** và **thu dọn có kiểm soát**:

- **Đối chiếu sai lệch (`Baseline Diff`)**: phát hiện mọi chìa khóa dự phòng mới gắn thêm hoặc bị sửa (`PersistenceRecord`), tệp vật chứng lạ xuất hiện hoặc tệp gốc bị thay mã băm (`Artifact`), tài khoản tự ý kích hoạt hay nâng nhóm quyền (`AccountState`), và công tắc giám sát bị ai đó gạt tắt (`SecurityPolicyRecord` suy giảm `TelemetryControl` → `TelemetryGap`).
- **Đo tầm lan truyền (`Lateral Graph`)**: khi một điểm đặt chân ban đầu bị chiếm trong kịch bản mô phỏng, chuỗi phiên và quyền truy cập hiện có (`AccessGrant`) thực sự cho phép đi xa tới đâu trước khi đụng tường phân vùng mạng (`NetworkSegmented`), thẻ hết hạn (`SessionExpired`), quyền chưa đủ (`InsufficientPrivilege`), thiếu grant (`MissingAccessGrant`), ranh giới ngoài phạm vi (`OutOfScope`), hay giới hạn độ sâu (`MaxDepthReached`)?
- **Kiểm soát luồng ra (`DataFlow` Metadata)**: rà soát nhật ký ra vào ở mức siêu dữ liệu (máy nguồn, đích đến, phân loại đích, giao thức, dung lượng byte, thời lượng truyền, độ nhạy dữ liệu và khung giờ ngoài hành chính) để phát hiện nguy cơ rò rỉ dữ liệu mà không cần đọc hay vận chuyển bất kỳ payload thật nào.
- **Thu dọn có kiểm chứng (`CleanupPlan`)**: tháo dỡ đúng các dấu vết diễn tập phát sinh trong phòng lab (`created_in_lab = true`), tuyệt đối không xóa nhầm thiết bị hoặc dịch vụ gốc của tòa nhà (`BaselineProtected`), diễn tập trước trên bản sao tạm để bảo đảm tính nguyên tử toàn kế hoạch, xử lý an toàn trường hợp vật chứng đã bị xóa từ trước (`AlreadyAbsent`), chạy lại lần hai không gây đột biến thừa (`idempotent`) và nghiệm thu khớp 100% với hồ sơ niêm phong (`verify_baseline`).

```text
  [Snapshot Baseline] + [Snapshot Hiện Trạng]  (bất biến / read-only)
           │
           ├──► Baseline Diff (Persistence · Accounts · SecurityPolicy · Artifacts · TelemetryControl)
           │           │
           │           ▼
           ├──► Persistence & Policy Audit ──► Đối chiếu TelemetryEvent ──► TelemetryGap
           │
           ├──► Lateral Graph (Stack DFS Vec::pop + AccessGrant + Scope + Segmentation + Cycle guard)
           │
           ├──► DataFlow Metadata Classifier (Destination · Protocol · Sensitivity · Volume · Public Cap)
           │
           └──► AuditReport (Fact + Evidence + Severity<=Impact + Detection + Remediation + input_hash)
                       │
                       ▼
                 CleanupPlan ──► MockCleanupState cô lập (Atomic · AlreadyAbsent · Idempotent · VerifyBaseline)
```

### Mục tiêu học tập

Sau chương này, bạn có thể:

- Phân biệt kiểm toán trạng thái hậu khai thác có ủy quyền với thao tác khai thác thật hoặc thu thập credential.
- Thiết kế hàm `diff_snapshots` chỉ đọc, bảo đảm mọi sai lệch gắn bằng chứng và giữ `Severity <= ImpactLevel`.
- Kiểm kê `PersistenceRecord` across service, scheduled task, startup entry và autorun bằng đường dẫn ảo `virtual://` đa nền tảng.
- Dựng đồ thị lateral movement bằng stack DFS chống chu trình và phân tách chính xác bảy lý do chặn chuyển tiếp.
- Ánh xạ phát hiện với `TelemetryChannel`, nhận diện điểm mù `TelemetryGap` và chuyển hóa thành quy tắc phòng thủ.
- Phân loại rủi ro rò rỉ dữ liệu qua siêu dữ liệu `DataFlow`, không đọc hoặc vận chuyển payload thật.
- Xây dựng `CleanupPlan` nguyên tử, bảo vệ tài nguyên baseline, xử lý `AlreadyAbsent` và chứng minh lũy đẳng.

Tiên quyết nên đọc trước: Chương 64–65 cho hệ điều hành và mạng nền tảng, [Chương 102](chuong_102.md) cho leo thang đặc quyền & cấu trúc stack DFS, [Chương 103](chuong_103.md) cho mô hình phiên hậu khai thác, và [Chương 108](chuong_108.md)–[Chương 109](chuong_109.md) cho đồ thị điều kiện tiên quyết và chuỗi bằng chứng. Crate `ch110` dùng Rust 2024 edition, thuần `std`, `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]`, không có dependency ngoài.

### 1.2 Ma trận 8 bất biến kiến trúc của `MockPostExploit`

Toàn bộ mô hình `code/ch110` được thiết kế xoay quanh tám bất biến cứng được khóa ở tầng kiểu dữ liệu, bộ kiểm chứng đầu vào và 56 unit test tất định:

| Mã | Bất biến bắt buộc | Cơ chế bảo đảm trong `code/ch110` | Nhóm kiểm thử tiêu biểu |
|---|---|---|---|
| **INV-01** | **Cô lập `virtual://` & Cấm Credential** | `AuditScope` khóa `.example` (RFC 2606), `normalize_virtual_location` chặn OS path/shell, `request_harvesting` luôn từ chối, `validate_no_raw_secret` chặn khóa thô | `domain_normalization_and_rfc1918_*`, `virtual_location_rejects_*`, `raw_secret_and_credential_*` |
| **INV-02** | **Baseline Diff chỉ đọc tuyệt đối** | `diff_snapshots`, `run_audit` chỉ nhận `&self` / `&SystemSnapshot`; `created_in_lab` phân tách rạch ròi tài nguyên baseline với vật chứng lab | `identical_snapshots_*`, `run_audit_does_not_mutate_*`, `snapshot_validate_and_diff_reject_*` |
| **INV-03** | **Không bằng chứng = Lỗi hệ thống** | Mọi `PersistenceRecord`, `AccountState`, `SecurityPolicyRecord`, `Artifact`, `AccessGrant`, `TelemetryEvent`, `DataFlow` phải trỏ `evidence_id` có thật trong `evidence_store` | `diff_rejects_*`, `snapshot_validate_rejects_missing_evidence_*`, `data_flow_rejects_*` |
| **INV-04** | **Trần `Severity <= ImpactLevel`** | Hàm `max_severity_for_impact` và `AuditFinding::validate_invariants` / `AuditReport::validate` chặn mọi hành vi thổi phồng severity khi impact thấp | `max_severity_for_impact_*`, `persistence_and_finding_enforce_*`, `data_flow_classification_*` |
| **INV-05** | **Stack DFS & Biên hết hạn phiên** | `analyze_lateral_paths` dùng `Vec::pop()` chống đệ quy sâu, sắp cạnh tất định, tách 7 `LateralBlockReason`, ép `expires_at > audit_time` | `lateral_dfs_finds_reachable_*`, `lateral_dfs_detects_missing_*`, `lateral_dfs_respects_expiry_*` |
| **INV-06** | **Telemetry Binding & `TelemetryGap`** | `AuditFinding` cấm thiếu đồng thời `telemetry_ids` và `detection_gap`; kiểm tra `ev.host == self.host` và khớp `subject_id`; tắt/giảm retention sinh `TelemetryGap` | `finding_validation_rejects_*`, `policy_tamper_creates_telemetry_gap_*`, `telemetry_channel_deletion_*` |
| **INV-07** | **Cleanup cô lập, nguyên tử & lũy đẳng** | `apply_cleanup` diễn tập trên `staged = self.cleanup_state.clone()`, bảo vệ baseline (`BaselineProtected`), kiểm tra SHA-256, chấp nhận `AlreadyAbsent`, pass 2 có `applied_mutations == 0` | `cleanup_is_idempotent_*`, `verify_baseline_catches_*`, `cleanup_and_verify_baseline_cover_*` |
| **INV-08** | **Tái lập từng byte & Escaping an toàn** | Dùng toàn phần `BTreeMap`/`BTreeSet` + hằng thời gian ISO 8601 UTC; `AuditReport::validate` đối chiếu toàn diện `input_hash`; `markdown_escape` thoát `\` trước `\|` | `report_render_escapes_*`, `report_validate_rejects_*`, `input_hash_tracks_content_*` |

---

## 2. Phạm vi, cô lập `virtual://` và ranh giới cấm thu thập credential

### 2.1 Bốn hàng rào trước khi thực thi bất kỳ phép kiểm kê nào

Một sai lầm phổ biến khi viết công cụ hậu khai thác mô phỏng là trộn lẫn đường dẫn hệ điều hành thật (`C:\Windows\System32\...` hay `/etc/systemd/...`) hoặc giữ lại các hàm "tạm thời" mô phỏng credential dumping. Cách làm đó gây ra ba hệ lụy nghiêm trọng: (1) vi phạm ranh giới an toàn phòng sạch, (2) khiến đường dẫn phân cách `\` và `/` hành xử khác nhau giữa Windows với macOS/Linux, và (3) tạo thói quen xử lý secret thô không kiểm soát trong log báo cáo.

`code/ch110` khóa chặt bốn rào chắn ngay ở tầng kiểu và validator trong Module 1 (`L108–L413`) và Module 2 (`L415–L858`):

| Hàng rào | Luật kiểm tra trong `ch110` | Lỗi trả về khi vi phạm |
|---|---|---|
| Phạm vi host (`AuditScope`) | `engagement_id` không rỗng, `allowed_hosts` không rỗng, mọi host phải chuẩn hóa `.example` (RFC 2606), `allow_credential_harvesting == false`, `allow_real_os_mutation == false` | `OutOfScope` / `InvalidDomain` / `CredentialHarvestingProhibited` / `InvalidLocation` |
| Cô lập vị trí (`normalize_virtual_location`) | Bắt buộc prefix `virtual://<host.example>/<subsystem>/<entry>`, cấm `\`, `..`, ký tự điều khiển, khoảng trắng, và tập ký tự shell (`;`, `&`, `\|`, ký tự dollar, backtick, `(`, `)`, `<`, `>`) | `InvalidLocation` / `InvalidDomain` |
| Cấm thu thập credential (`HarvestingAction`) | `allow_credential_harvesting` bị khóa `false`; gọi `request_harvesting(action)` cho mọi biến thể (`LsassDump`, `SamDump`, `ShadowRead`, `TokenTheft`, `RegistrySecretExtract`) luôn trả `Err` | `CredentialHarvestingProhibited` |
| Lọc secret thô (`validate_no_raw_secret`) | Quét không phân biệt hoa thường 9 mẫu tiền tố bí mật (`bearer `, `-----begin `, `ghp_`, `github_pat_`, `ak_live_`, `sk-live-`, `password=`, `passwd=`, `ntlm:`); mọi trường nhạy cảm chỉ được mang marker `SYNTHETIC-REDACTED-CREDENTIAL` | `RawSecretProhibited` |

Chú ý cơ chế **phòng vệ theo thiết kế (defense-in-depth)** trong `AuditScope::validate()`: ngay cả khi một caller bên ngoài cố tình khởi tạo struct `AuditScope` với `allow_credential_harvesting: true` hoặc `allow_real_os_mutation: true` trước khi đưa vào `MockPostExploit::new(...)`, hàm `scope.validate()` lập tức từ chối ngay tại cổng đầu vào, và bản thân phương thức `AuditScope::request_harvesting(&self, action)` thậm chí **không tồn tại nhánh `Ok(())`**. Mọi tác vụ liên quan tới đổ bộ credential thật đều bị loại trừ về mặt cấu trúc.

### 2.2 Chuẩn hóa định danh `.example`, ranh giới IPv4 RFC 1918 và kiểm tra ISO 8601 UTC

Để ngăn lỗ hổng bỏ sót quy tắc kiểm tra khi kẻ tấn công hoặc caller truyền dữ liệu không đồng nhất, `ch110` chuẩn hóa chặt bốn lớp định dạng ở ngay tầng hàm tiện ích:

1. **Tên miền dành riêng (`normalize_example_domain`)**: loại khoảng trắng hai đầu bằng `.trim()`, chặn chuỗi rỗng hoặc dài quá 253 ký tự, chuyển toàn bộ sang chữ thường ASCII (`to_ascii_lowercase()`), cắt tối đa **một** dấu chấm `.` ở cuối FQDN (`WIN-SRV01.CORP.EXAMPLE.` thành `win-srv01.corp.example`), tách theo `.` thành ít nhất hai nhãn (mỗi nhãn dài `1..=63`, chỉ chứa chữ số/chữ cái ASCII hoặc `-`, không bắt đầu/kết thúc bằng `-`), và bắt buộc nhãn cuối cùng phải bằng `"example"` theo RFC 2606. Vì vậy tên miền thực như `evil.com` hay chuỗi lỗi cú pháp `bad..corp.example` đều bị chặn ngay bằng `PostExploitError::InvalidDomain`.
2. **Địa chỉ IPv4 riêng tư (`is_rfc1918_ipv4`)**: tách đúng 4 đoạn theo `.`, từ chối đoạn rỗng, từ chối ký tự không phải chữ số thập phân và **đặc biệt chặn số `0` đứng đầu** (`part.len() > 1 && part.starts_with('0')`) để tránh nhập nhằng octal trên các trình phân tích mạng truyền thống (ví dụ `010.0.0.1` bị trả về `false`). Sau khi phân tích thành `[u8; 4]`, hàm chỉ chấp nhận đúng ba dải RFC 1918: `10.0.0.0/8`, `172.16.0.0/12` (`172.16..=172.31`) và `192.168.0.0/16`. Các địa chỉ ranh giới sát cạnh như `172.15.255.255`, `172.32.0.1` hay IP công cộng `8.8.8.8` đều bị bác bỏ.
3. **Chuẩn hóa vị trí ảo (`normalize_virtual_location`)**: bắt buộc đúng 2 phân đoạn trở lên sau `virtual://<host.example>/` (tối thiểu `<subsystem>/<entry>`), mọi phân đoạn không được rỗng, không được là `.` hay `..`, và chỉ cho phép `[A-Za-z0-9._-]`, sau đó chuyển hết sang chữ thường để bảo đảm so sánh chính xác trong `SystemSnapshot::validate`. Nếu truyền đường dẫn Windows `C:\Windows\System32\cmd.exe`, đường dẫn Unix `/etc/cron.d/backdoor`, hoặc `virtual://win-srv01.corp.example/tasks/bad;cmd`, hàm trả ngay `PostExploitError::InvalidLocation`.
4. **Kiểm tra thời gian ISO 8601 UTC (`is_valid_iso8601_utc`)**: ép độ dài đúng `20` byte theo mẫu `YYYY-MM-DDTHH:MM:SSZ` (`-` tại vị trí 4, 7; `T` tại 10; `:` tại 13, 16; `Z` tại 19), tất cả 14 vị trí còn lại bắt buộc là `is_ascii_digit()` — nhờ đó chặn được chuỗi có dấu `+` ở đầu mà `str::parse::<u16>()` của Rust vốn chấp nhận (như test `iso8601_validator_rejects_plus_sign_prefixes` kiểm chứng với `"+202-+1-+1T+0:+0:+0Z"`). Hàm đồng thời tính đúng năm nhuận Gregory `(year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)` nên `2024-02-29T23:59:59Z` hợp lệ còn `2025-02-29T00:00:00Z` bị từ chối.

### 2.3 Thí nghiệm tự chạy 1: Chuẩn hóa `virtual://`, biên RFC 1918 và kiểm tra năm nhuận thuần `std`

Đoạn chương trình độc lập dưới đây tái hiện gọn hai lớp validator cốt lõi của Module 1 trong `ch110` để bạn có thể chạy thử trực tiếp bằng `rustc`:

```rust
fn is_rfc1918_strict(raw: &str) -> bool {
    let parts: Vec<&str> = raw.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    let mut octets = [0u8; 4];
    for (slot, part) in octets.iter_mut().zip(parts) {
        if part.is_empty()
            || (part.len() > 1 && part.starts_with('0'))
            || !part.bytes().all(|b| b.is_ascii_digit())
        {
            return false;
        }
        let Ok(v) = part.parse::<u8>() else { return false };
        *slot = v;
    }
    matches!(octets, [10, ..] | [172, 16..=31, ..] | [192, 168, ..])
}

fn validate_virtual_uri(raw: &str) -> Result<String, &'static str> {
    if raw.contains('\\')
        || raw.contains("..")
        || raw.bytes().any(|b| b.is_ascii_control() || b == b' ')
        || raw.chars().any(|c| matches!(c, ';' | '&' | '|' | '$' | '`'))
    {
        return Err("chứa ký tự OS hoặc shell bị cấm");
    }
    let rest = raw.strip_prefix("virtual://").ok_or("thiếu scheme virtual://")?;
    let (host, path) = rest.split_once('/').ok_or("thiếu subsystem/entry")?;
    let host_lc = host.to_ascii_lowercase();
    if !host_lc.ends_with(".example") || host_lc.len() <= 8 {
        return Err("host ngoài TLD .example");
    }
    let segs: Vec<&str> = path.split('/').collect();
    if segs.len() < 2 || segs.iter().any(|s| s.is_empty() || *s == ".") {
        return Err("đường dẫn ảo không đủ subsystem/entry");
    }
    Ok(format!("virtual://{host_lc}/{}", path.to_ascii_lowercase()))
}

fn main() {
    assert!(is_rfc1918_strict("172.16.0.1"));
    assert!(!is_rfc1918_strict("172.15.255.255"));
    assert!(!is_rfc1918_strict("010.0.0.1"));
    assert_eq!(
        validate_virtual_uri("virtual://WIN-SRV01.CORP.EXAMPLE/Tasks/Updater").unwrap(),
        "virtual://win-srv01.corp.example/tasks/updater"
    );
    assert!(validate_virtual_uri("C:\\Windows\\System32\\cmd.exe").is_err());
    assert!(validate_virtual_uri("virtual://win-srv01.corp.example/tasks/a;id").is_err());
    println!("Virtual URI & RFC 1918 boundary demo OK");
}
```

---

## 3. Baseline Diff chỉ đọc trên `SystemSnapshot`

### 3.1 Cấu trúc `SystemSnapshot` và 5 bảng trạng thái tất định trên 6 hạng mục kiểm toán

Trước khi kết luận một hệ thống có dấu hiệu bị cài cắm hậu khai thác, kiểm toán viên cần trả lời một câu hỏi mang tính bằng chứng: *"Thành phần này có mặt trong ảnh chuẩn niêm phong (golden baseline) hay mới phát sinh, bị thay đổi hoặc bị xóa mất?"*

`SystemSnapshot` mô hình hóa toàn bộ trạng thái một máy chủ tại một thời điểm bằng năm cấu trúc `BTreeMap` tất định, bao phủ sáu hạng mục kiểm toán cốt lõi:

1. **Services (`PersistenceMechanism::Service`)**: dịch vụ nền kiểu Windows Service (`svc:baseline-monitoring`) hoặc systemd unit (`svc:telemetry-forwarder`).
2. **Scheduled Tasks (`PersistenceMechanism::ScheduledTask`)**: tác vụ định kỳ kiểu Task Scheduler (`task:updater-sync`).
3. **Startup Entries (`PersistenceMechanism::StartupEntry`)**: mục khởi chạy gắn theo phiên đăng nhập hoặc cron (`startup:cron-profile`).
4. **Autoruns (`PersistenceMechanism::Autorun`)**: khóa tự khởi động lúc boot hoặc logon (`run:agent-boot`).
5. **Tài khoản (`accounts: BTreeMap<String, AccountState>`)**: cờ bật/tắt (`enabled`), mức đặc quyền (`privilege: PrivilegeLevel`) và tập nhóm quyền (`groups: BTreeSet<String>`).
6. **Chính sách bảo mật (`security_policies: BTreeMap<String, SecurityPolicyRecord>`) & Kiểm soát log (`telemetry_controls: BTreeMap<TelemetryChannel, TelemetryControl>`)**: giá trị an toàn kỳ vọng (`secure_value`) đối chiếu với giá trị hiện hành (`current_value`), kèm trường `disables_channel: Option<TelemetryChannel>` ghi rõ chính sách đó điều khiển kênh telemetry nào.

Ngoài ra, trường `artifacts: BTreeMap<String, Artifact>` đóng vai trò sổ đăng ký tệp vật chứng mô phỏng (nhị phân thả vào staging, script cấu hình, tệp lưu trữ tạm) kèm chữ ký băm SHA-256 64 ký tự hex (`sha256_digest`), dung lượng byte, chủ sở hữu và cờ phân biệt nguồn gốc `created_in_lab: bool`.

### 3.2 Cơ chế `diff_snapshots` và 4 cổng kiểm chứng đầu vào

Hàm `diff_snapshots(baseline: &SystemSnapshot, current: &SystemSnapshot, evidence_store)` (`L933–L1011`) thực thi bốn cổng bảo vệ trước và trong khi đối chiếu hai bản đồ trạng thái:

- **Chỉ đọc tuyệt đối (Read-Only Guarantee)**: cả `baseline`, `current` và `evidence_store` đều được mượn bằng tham chiếu bất biến (`&`). Thậm chí toàn bộ `run_audit` và `diff_all_hosts` của `MockPostExploit` đều chỉ nhận `&self`. Nhờ trình kiểm tra mượn của Rust, bộ phân tích tĩnh bảo đảm 100% không có đột biến nào lọt vào `baseline_snapshots` hay `current_snapshots`.
- **Khớp ngữ cảnh máy chủ & chiều thời gian**: từ chối ngay bằng `PostExploitError::SnapshotMismatch` nếu `baseline.host != current.host` hoặc `baseline.platform != current.platform`, và trả `PostExploitError::InvalidTimestamp` nếu `current.captured_at < baseline.captured_at`.
- **Xác thực cấu trúc sâu (`SystemSnapshot::validate`)**: trên cả `baseline` và `current`, validator kiểm tra mọi khóa bản đồ khớp trường `id`, mọi `PersistenceRecord` và `Artifact` khớp `self.host`, mọi `virtual_location` đã được chuẩn hóa trùng khít với `normalize_virtual_location(...)`, mọi `artifact_id` trỏ tới đúng một `Artifact` hiện hữu trong `self.artifacts` (ngăn dangling reference), mọi `sha256_digest` có đúng 64 ký tự hex, mọi đối tượng đều mang `evidence_id` có thật trong `evidence_store`, và quét sạch secret thô khỏi descriptor, owner, tên nhóm tài khoản lẫn giá trị policy.
- **Bất biến ranh giới `created_in_lab` (`BaselineProtected`)**: mọi `Artifact` nằm trong `baseline` **bắt buộc** có `created_in_lab == false` (ngăn gán nhãn nhầm tài nguyên chuẩn thành rác phòng lab để xóa bừa), còn mọi `Artifact` mới phát sinh sau baseline trong `current` **bắt buộc** có `created_in_lab == true` (ngăn trường hợp một artifact mới tự gắn `created_in_lab = false` để trốn khỏi `CleanupPlan`).

Sau khi vượt qua bốn cổng trên, trợ thủ nội bộ `diff_maps` (`L907–L930`) duyệt qua các khóa đã sắp thứ tự tự nhiên của `BTreeMap` để tách rành mạch từng hạng mục thành ba danh sách `(added, modified, removed)`, còn `telemetry_controls` sinh `telemetry_drifts` cho mọi kênh có cấu hình lệch nhau giữa hai mốc thời gian. Nếu hai snapshot hoàn toàn đồng nhất, `diff.is_clean()` trả `true` và bộ kiểm toán không sinh ra bất kỳ finding giả nào.

### 3.3 Dấu vết trạng thái `Baseline Diff` trên 5 máy chủ của fixture chuẩn

Trong `MockPostExploit::standard()`, năm máy chủ `.corp.example` phản ánh đầy đủ cả trạng thái có drift lẫn trạng thái sạch để kiểm chứng đối chiếu đa máy:

```text
diff_all_hosts() trên MockPostExploit::standard() (5 hosts, 2026-01-10T00:00:00Z -> 02:15:00Z)
  ├─ 1. win-srv01.corp.example (Windows)
  │    ├─ added_persistence : [run:agent-boot (Autorun), task:updater-sync (ScheduledTask)]   (+2)
  │    ├─ added_artifacts   : [art:win-boot-ps1, art:win-helper-bin]                          (+2)
  │    ├─ modified_accounts : [svc_maintenance: enabled false->true, StandardUser->LocalAdmin, +RemoteManagementUsers]
  │    ├─ policy_drifts     : [pol:task-audit: "Enabled" -> "Disabled" (disables TaskScheduler)]
  │    └─ telemetry_drifts  : [(TaskScheduler, enabled=true -> enabled=false)]
  │
  ├─ 2. linux-app01.corp.example (Linux)
  │    ├─ added_persistence : [startup:cron-profile (StartupEntry), svc:telemetry-forwarder (Service)] (+2)
  │    └─ added_artifacts   : [art:lin-cron-sh, art:lin-svc-script]                                    (+2)
  │
  ├─ 3. files-int.corp.example (Linux)   ──► diff.is_clean() == true (nhưng xuất hiện trong Lateral & DataFlow)
  ├─ 4. db-tier0.corp.example (Linux)    ──► diff.is_clean() == true (đích bị chặn bởi Expired & Segmented)
  └─ 5. audit-vault.corp.example (Linux) ──► diff.is_clean() == true (đích bị chặn bởi InsufficientPrivilege)
```

Lưu ý một chi tiết thiết kế tinh tế trong `collect_audit_components` (`L2919–L3026`): khi duyệt `added_persistence` và `modified_persistence`, engine gom mọi `artifact_id` gắn kèm vào tập `linked_artifacts`. Sau đó khi quét `diff.added_artifacts`, những tệp đã được liên kết sẵn với một `PersistenceRecord` (như `art:win-helper-bin` gắn với `task:updater-sync`) sẽ được gộp bằng chứng (`evidence_ids`) và tham chiếu thu dọn (`cleanup_refs`) trực tiếp vào finding persistence tương ứng để tránh bùng nổ cảnh báo trùng lặp; ngược lại, bất kỳ tệp nào nằm trơ trọi không gắn với mục persistence nào (gọi là *orphan artifact*, như `art:orphan-archive` trong test `run_audit_detects_standalone_orphan_artifact_without_persistence`) sẽ được báo thành finding riêng mang mã `find:<host>:art:<art_id>`.

---

## 4. Kiểm kê Persistence và bất biến giới hạn Severity theo Impact

### 4.1 Năm thuộc tính phân tích của `PersistenceRecord` và liên kết `Artifact`

Mỗi `PersistenceRecord` không chỉ lưu tên mục khởi động mà ghi đủ các trường cần thiết cho cả đánh giá rủi ro lẫn khắc phục hậu kiểm:

- `mechanism: PersistenceMechanism`: phân loại thành `Service`, `ScheduledTask`, `StartupEntry`, hoặc `Autorun`.
- `virtual_location`: định danh đường dẫn ảo đã chuẩn hóa, ví dụ `virtual://win-srv01.corp.example/tasks/updater-sync` hoặc `virtual://linux-app01.corp.example/systemd/telemetry-forwarder.service`.
- `owner` và `privilege: PrivilegeLevel`: phân cấp tuyến tính `StandardUser < ServiceAccount < LocalAdmin < SystemOrRoot`.
- `autostart` và `signature_trusted`: phân biệt mục chỉ chạy theo ngữ cảnh người dùng với mục tự động kích hoạt, và mục mang chữ ký tin cậy với tệp nhị phân/script không tin cậy.
- `artifact_id: Option<String>` và `evidence_id`: móc nối trực tiếp tới đối tượng `Artifact` (kèm hash SHA-256 FIPS 180-4) và bản ghi gốc trong `evidence_store`.

### 4.2 Bất biến `Severity <= max_severity_for_impact(ImpactLevel)` và xếp hạng tất định

Một lỗi kinh điển trong báo cáo bảo mật là gán mức độ nghiêm trọng (`Severity`) tùy tiện — ví dụ nâng một mục cấu hình không có tác động thật hoặc một lần tải tài liệu công khai lên mức `High` hay `Critical` để làm đẹp chỉ số rủi ro. `ch110` khóa quy tắc bất biến cứng ngay tại hàm `const fn max_severity_for_impact` (`L1212–L1219`):

$$\text{Severity}(f) \le \text{max\_severity\_for\_impact}\bigl(\text{Impact}(f)\bigr)$$

| Mức tác động (`ImpactLevel`) | Mức `Severity` tối đa được phép |
|---|---|
| `ImpactLevel::None` | `Severity::Low` |
| `ImpactLevel::Low` | `Severity::Low` |
| `ImpactLevel::Medium` | `Severity::Medium` |
| `ImpactLevel::High` | `Severity::High` |
| `ImpactLevel::Critical` | `Severity::Critical` |

Trong `push_persistence_finding` (`L2838–L2846`), engine phân hạng theo logic rành mạch:

- Nếu `rec.privilege == PrivilegeLevel::SystemOrRoot` **hoặc** (`rec.privilege == PrivilegeLevel::LocalAdmin && !rec.signature_trusted`) → `(ImpactLevel::High, Severity::High)`. Trên fixture chuẩn, ba mục `task:updater-sync`, `run:agent-boot` (`LocalAdmin`, chưa ký) và `svc:telemetry-forwarder` (`SystemOrRoot`, chưa ký) đều đạt hạng `High / High`.
- Ngược lại, nếu `rec.autostart` là `true` (ví dụ `startup:cron-profile` chạy với quyền `StandardUser` nhưng tự động chạy mỗi giờ) → `(ImpactLevel::Medium, Severity::Medium)`.
- Các mục còn lại không tự khởi động và đặc quyền thấp → `(ImpactLevel::Low, Severity::Low)`.

Cả `AuditFinding::validate_invariants` lẫn `AuditReport::validate` đều thực thi kiểm tra `self.severity > max_severity_for_impact(self.impact)` cho từng finding và từng `ExfilAssessment`. Nếu bất kỳ thành phần nào cố tình thổi phồng severity vượt trần impact, hệ thống trả về `Err(PostExploitError::SeverityExceedsImpact { severity, impact })`. Sau đó, hàm `rank_persistence_findings` (`L1531–L1544`) lọc riêng nhóm `FindingCategory::Persistence` và sắp xếp hoàn toàn tất định theo khóa ba tầng: `b.severity.cmp(&a.severity)` → `b.impact.cmp(&a.impact)` → `a.finding_id.cmp(&b.finding_id)`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba tình huống thiết kế trên Module 1–3 của `ch110`:
1. Một người dùng truyền vị trí `"virtual://WIN-SRV01.CORP.EXAMPLE/Tasks/Updater"` vào `normalize_virtual_location`, còn một bản ghi khác đưa trực tiếp chuỗi đó (chưa viết thường) vào trường `virtual_location` của `PersistenceRecord` rồi gọi `SystemSnapshot::validate`. Hai lời gọi cho kết quả khác nhau thế nào?
2. Một kiểm toán viên thêm một tệp `Artifact` mới vào `current` (vốn không có trong `baseline`), nhưng lại đặt `created_in_lab = false` vì muốn mô phỏng tệp "cũ" nằm sẵn trên đĩa. Khi chạy `diff_snapshots`, điều gì xảy ra?
3. Nếu một `AuditFinding` có `impact = ImpactLevel::None` nhưng gán `severity = Severity::Medium`, hàm `validate_invariants` xử lý ra sao? Mức `Severity` tối đa hợp lệ cho `ImpactLevel::None` là gì?

- **Phân tích**:
  1. Hàm `normalize_virtual_location("virtual://WIN-SRV01.CORP.EXAMPLE/Tasks/Updater")` chấp nhận và trả về chuỗi đã chuẩn hóa `Ok("virtual://win-srv01.corp.example/tasks/updater")`. Tuy nhiên, trong `SystemSnapshot::validate`, code kiểm tra `if norm_loc != rec.virtual_location` — tức bắt buộc dữ liệu lưu trong snapshot **phải ở dạng chuẩn hóa sẵn**. Vì `"Tasks/Updater"` viết hoa lệch với `norm_loc`, `validate` trả `Err(PostExploitError::InvalidLocation(...))` để tránh trùng lặp định danh khác hoa/thường trong báo cáo.
  2. Trong `diff_snapshots` (và `MockPostExploit::new`), engine kiểm tra `if !baseline.artifacts.contains_key(id) && !art.created_in_lab`. Tệp mới phát sinh sau baseline mà gắn `created_in_lab = false` vi phạm ranh giới bảo vệ baseline nên bị từ chối ngay bằng `Err(PostExploitError::BaselineProtected(...))`. Tương tự, một artifact có trong `baseline` mà gắn `created_in_lab = true` cũng bị chặn bởi cùng lỗi.
  3. Theo bảng `max_severity_for_impact`, `ImpactLevel::None` có trần tối đa là `Severity::Low` (tương đương với `ImpactLevel::Low`). Vì `Severity::Medium > Severity::Low`, `validate_invariants` trả ngay `Err(PostExploitError::SeverityExceedsImpact { severity: Severity::Medium, impact: ImpactLevel::None })`.
</details>

---

## 5. Access Inventory và Đồ thị Lateral Movement

### 5.1 Mô hình hóa `AccessGrant` và ngưỡng hết hạn nghiêm ngặt

Sau khi xác định các chỉ báo persistence trên từng máy chủ riêng lẻ, kiểm toán viên cần ghép nối các quyền truy cập hiện hữu để trả lời câu hỏi quan trọng nhất với ban điều hành: *"Từ điểm đặt chân ban đầu `start_host`, các phiên và grant đang tồn tại thực sự cho phép di chuyển ngang tới những hệ thống nào?"*

Mỗi quyền hoặc phiên mô phỏng được biểu diễn bằng `AccessGrant`:
- `grant_id`, `source_host`, `target_host`, `principal`: định danh người dùng/dịch vụ (`svc_deploy`, `appuser`, `svc_maintenance`).
- `access_kind: AccessKind`: phân tách rạch ròi 5 cơ chế `InteractiveSession`, `RemoteServiceAdmin`, `SshRoleKey`, `FileShareRead`, `WinRmManagement`.
- `privilege: PrivilegeLevel`: cấp quyền gắn với grant đó.
- `expires_at: String` (ISO 8601 UTC): mốc hết hạn phiên.
- `created_in_lab: bool`: đánh dấu phiên phát sinh trong diễn tập để `CleanupPlan` biết chính xác grant nào được phép thu hồi (`RevokeAccessGrant`) và grant nào thuộc hạ tầng chuẩn (`grant:files-vault-low` có `created_in_lab = false`).

Một chi tiết ranh giới cực kỳ quan trọng nằm ở `AccessGrant::is_active_at(&self, now_iso: &str)` (`L1061–L1063`):

$$t_{\text{expires}} > t_{\text{audit}} \implies \text{Active}, \qquad t_{\text{expires}} \le t_{\text{audit}} \implies \text{SessionExpired}$$

Mốc bằng nhau (`expires_at == audit_time`) bị tính là **đã hết hạn** (`>` thay vì `>=`), tránh lỗi off-by-one coi một phiên vừa đóng đúng thời điểm kiểm toán là vẫn còn sử dụng được (được test `lateral_dfs_respects_expiry_boundary_equality` kiểm chứng trực tiếp).

### 5.2 Stack DFS chống đệ quy sâu và thứ tự 7 trạng thái chặn chuyển tiếp

Giống với nguyên lý cốt lõi đã xác lập tại [Chương 102](chuong_102.md), `MockPostExploit::analyze_lateral_paths(start_host, max_depth)` (`L2662–L2762`) cài đặt duyệt theo chiều sâu (DFS) **bằng stack tường minh (`Vec::pop()`)**, tuyệt đối không dùng đệ quy hàm để loại trừ nguy cơ tràn call stack khi đồ thị lớn. Trước khi lặp, danh sách `lateral_edges` được sao chép và sắp xếp (`sorted_edges.sort()`), rồi khi đẩy các cạnh đi ra từ một nút vào stack, vòng lặp duyệt theo `outgoing.into_iter().rev()` để nút có thứ tự từ điển nhỏ nhất nằm ở đỉnh stack và được `stack.pop()` xử lý đầu tiên.

Trên mỗi bước mở rộng cạnh `(from_host -> to_host, required_access, min_privilege)`, thuật toán kiểm tra theo một thứ tự ưu tiên chặt chẽ — đầu tiên ngay trong `analyze_lateral_paths`, sau đó trong `evaluate_lateral_edge` (`L2583–L2659`):

```text
Cạnh (from_host -> to_host, required_access, min_privilege)
  ├─► hops.contains(&to_host)                         ──► BlockedTransition(CycleDetected)
  ├─► edge_ids.len() >= max_depth                     ──► BlockedTransition(MaxDepthReached)
  ├─► from/to_host không thuộc AuditScope.allowed_hosts──► BlockedTransition(OutOfScope)
  ├─► !edge.network_reachable                         ──► BlockedTransition(NetworkSegmented)
  ├─► Không có AccessGrant khớp (source, target, kind)──► BlockedTransition(MissingAccessGrant)
  ├─► Mọi grant khớp có expires_at <= audit_time      ──► BlockedTransition(SessionExpired)
  ├─► Grant còn hạn nhưng privilege < min_privilege   ──► BlockedTransition(InsufficientPrivilege)
  └─► Chọn grant đạt chuẩn có privilege cao nhất (`max_by_key`)
       └─► Cập nhật min_effective_privilege = min(path_priv, grant.privilege) & đẩy stack
```

Chú ý hai điểm kiến trúc tinh tế ở đây:
1. Khi nhiều `AccessGrant` cùng khớp `(from, to, required_access)` và đều còn hạn, `evaluate_lateral_edge` lọc các grant đạt `privilege >= edge.min_privilege` rồi lấy `max_by_key(|g| g.privilege)`.
2. Khi nối nhiều hop thành một `LateralPath`, đặc quyền hiệu dụng tối thiểu của toàn tuyến đường (`min_effective_privilege`) bị nghẽn cổ chai theo giá trị nhỏ nhất dọc đường đi: $\min_{e \in \text{path}} \text{priv}(e)$. Vì thế dù hop 1 (`win -> lin`) mang quyền `LocalAdmin`, khi đi tiếp qua hop 2 (`lin -> files`) chỉ có grant `StandardUser`, toàn bộ đường 2 hop này mang `min_effective_privilege = StandardUser`.

### 5.3 Dấu vết đồ thị Lateral Movement từ `win-srv01.corp.example` (`max_depth = 4`)

Lần theo từng lượt `stack.pop()` trên dữ liệu của `MockPostExploit::standard()` tại `audit_time = "2026-01-10T02:15:00Z"`:

```text
Khởi tạo stack: [("win-srv01.corp.example", hops=["win-srv01"], edges=[], min_priv=None)]

[Pop 1] node = "win-srv01.corp.example" (edges rỗng -> chưa ghi reachable_paths)
  Các cạnh đi ra (đã sort): edge:win-to-db-expired, edge:win-to-lin, edge:win-to-payroll-ooscope
  Đẩy ngược (.rev()):
   ├─ edge:win-to-payroll-ooscope -> "payroll-prod.corp.example" ngoài allowed_hosts
   │    ==> blocked_set += BlockedTransition(OutOfScope)
   ├─ edge:win-to-lin -> khớp grant:win-lin-ssh (LocalAdmin >= ServiceAccount, exp 06:00 > 02:15)
   │    ==> stack.push("linux-app01", hops=["win-srv01", "linux-app01"], min_priv=LocalAdmin)
   └─ edge:win-to-db-expired -> khớp grant:win-db-expired nhưng exp 01:30 <= 02:15
        ==> blocked_set += BlockedTransition(SessionExpired)

[Pop 2] node = "linux-app01.corp.example"
  ==> Ghi nhận Path #1: win-srv01 -> linux-app01 (min_effective_privilege = LocalAdmin)
  Các cạnh đi ra (đã sort): edge:lin-to-files, edge:lin-to-win-cycle
  Đẩy ngược (.rev()):
   ├─ edge:lin-to-win-cycle -> "win-srv01" đã nằm trong hops!
   │    ==> blocked_set += BlockedTransition(CycleDetected)
   └─ edge:lin-to-files -> khớp grant:lin-files-read (StandardUser >= StandardUser, exp 06:00 > 02:15)
        ==> stack.push("files-int", hops=["win-srv01", "linux-app01", "files-int"], min_priv=StandardUser)

[Pop 3] node = "files-int.corp.example"
  ==> Ghi nhận Path #2: win-srv01 -> linux-app01 -> files-int (min_effective_privilege = StandardUser)
  Các cạnh đi ra (đã sort): edge:files-to-db-segmented, edge:files-to-vault-lowpriv
  Đẩy ngược (.rev()):
   ├─ edge:files-to-vault-lowpriv -> grant:files-vault-low chỉ có StandardUser < LocalAdmin
   │    ==> blocked_set += BlockedTransition(InsufficientPrivilege)
   └─ edge:files-to-db-segmented -> edge.network_reachable == false
        ==> blocked_set += BlockedTransition(NetworkSegmented)

Kết thúc (stack rỗng): 2 reachable_paths, 5 blocked_transitions (tất định hoàn toàn).
```

### 5.4 Thí nghiệm tự chạy 2: Stack DFS tất định và chặn chu trình / ranh giới phiên

Chương trình thuần `std` dưới đây mô phỏng gọn lại lõi duyệt đồ thị bằng stack `Vec::pop()`, phát hiện chu trình, lọc ranh giới phiên `>` và tính nghẽn cổ chai đặc quyền của `ch110`:

```rust
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Priv { StandardUser, ServiceAccount, LocalAdmin }

#[derive(Debug, Clone)]
struct Edge { id: &'static str, from: &'static str, to: &'static str, min_priv: Priv, reachable: bool }

#[derive(Debug, Clone)]
struct Grant { from: &'static str, to: &'static str, priv_level: Priv, expires_at: &'static str }

fn dfs_paths(
    start: &str,
    audit_time: &str,
    scope: &BTreeSet<&str>,
    edges: &[Edge],
    grants: &[Grant],
) -> (Vec<(Vec<String>, Priv)>, BTreeMap<&'static str, &'static str>) {
    let mut reachable = Vec::new();
    let mut blocked = BTreeMap::new();
    let mut stack = vec![(start, vec![start.to_string()], None::<Priv>)];

    while let Some((node, hops, min_priv)) = stack.pop() {
        if let Some(p) = min_priv {
            reachable.push((hops.clone(), p));
        }
        let mut out: Vec<&Edge> = edges.iter().filter(|e| e.from == node).collect();
        out.sort_by_key(|e| e.id);
        for edge in out.into_iter().rev() {
            if hops.iter().any(|h| h == edge.to) {
                blocked.insert(edge.id, "CycleDetected");
                continue;
            }
            if !scope.contains(edge.to) {
                blocked.insert(edge.id, "OutOfScope");
                continue;
            }
            if !edge.reachable {
                blocked.insert(edge.id, "NetworkSegmented");
                continue;
            }
            let matching: Vec<&Grant> = grants.iter().filter(|g| g.from == edge.from && g.to == edge.to).collect();
            let active: Vec<&&Grant> = matching.iter().filter(|g| g.expires_at > audit_time).collect();
            if active.is_empty() {
                blocked.insert(edge.id, "SessionExpired");
                continue;
            }
            let Some(best) = active.into_iter().copied().filter(|g| g.priv_level >= edge.min_priv).max_by_key(|g| g.priv_level) else {
                blocked.insert(edge.id, "InsufficientPrivilege");
                continue;
            };
            let mut next_hops = hops.clone();
            next_hops.push(edge.to.to_string());
            let next_priv = Some(min_priv.map_or(best.priv_level, |p| p.min(best.priv_level)));
            stack.push((edge.to, next_hops, next_priv));
        }
    }
    (reachable, blocked)
}

fn main() {
    let scope = BTreeSet::from(["win.example", "lin.example", "files.example"]);
    let edges = vec![
        Edge { id: "e1", from: "win.example", to: "lin.example", min_priv: Priv::ServiceAccount, reachable: true },
        Edge { id: "e2", from: "lin.example", to: "files.example", min_priv: Priv::StandardUser, reachable: true },
        Edge { id: "e3", from: "lin.example", to: "win.example", min_priv: Priv::LocalAdmin, reachable: true },
        Edge { id: "e4", from: "win.example", to: "out.example", min_priv: Priv::LocalAdmin, reachable: true },
    ];
    let grants = vec![
        Grant { from: "win.example", to: "lin.example", priv_level: Priv::LocalAdmin, expires_at: "2026-01-10T06:00:00Z" },
        Grant { from: "lin.example", to: "files.example", priv_level: Priv::StandardUser, expires_at: "2026-01-10T06:00:00Z" },
        Grant { from: "lin.example", to: "win.example", priv_level: Priv::LocalAdmin, expires_at: "2026-01-10T06:00:00Z" },
    ];
    let (paths, blocked) = dfs_paths("win.example", "2026-01-10T02:15:00Z", &scope, &edges, &grants);
    assert_eq!(paths.len(), 2);
    assert_eq!(paths[1].1, Priv::StandardUser);
    assert_eq!(blocked["e3"], "CycleDetected");
    assert_eq!(blocked["e4"], "OutOfScope");
    println!("Stack DFS lateral boundary demo OK: {} paths, {} blocked", paths.len(), blocked.len());
}
```

---

## 6. Telemetry Coverage, `TelemetryGap` và Kỹ nghệ Phát hiện

### 6.1 Ánh xạ nền tảng tới `TelemetryChannel` và xác thực Subject Binding

Thay vì liệt kê mẹo tắt hoặc né tránh log (điều bị nghiêm cấm hoàn toàn trong khung đào tạo phòng thủ của giáo trình), Module 5 của `MockPostExploit` tập trung toàn diện vào **tính toàn vẹn của tầm nhìn giám sát (telemetry coverage audit)**.

Hàm `expected_telemetry_channel(platform, mechanism)` (`L2764–L2784`) ánh xạ từng cặp hệ điều hành và cơ chế persistence sang đúng kênh log phải thu được sự kiện:

| Hệ điều hành (`HostPlatform`) | Cơ chế (`PersistenceMechanism`) | Kênh kỳ vọng (`TelemetryChannel`) |
|---|---|---|
| `Windows` | `Service` | `ServiceControlManager` |
| `Windows` | `ScheduledTask` | `TaskScheduler` |
| `Windows` | `StartupEntry` / `Autorun` | `ProcessAudit` |
| `Linux` | `Service` | `SystemdJournal` |
| `Linux` | `StartupEntry` | `CronAudit` |
| `Linux` | `ScheduledTask` / `Autorun` | `ProcessAudit` |
| (Toàn hệ thống) | Thay đổi policy / Tài khoản / Flow | `PolicyChangeAudit` / `AuthAudit` / `FirewallFlow` |

Điểm bảo mật sắc bén nằm ở hàm `AuditFinding::validate_invariants` (`L1455–L1493`): một caller không thể tùy tiện nhét một `telemetry_id` bất kỳ cho có mặt nhằm làm đẹp báo cáo. Bộ kiểm chứng bắt buộc đồng thời ba điều kiện:
1. `tel_id` phải tồn tại trong `telemetry_events` và `ev.host == self.host`.
2. `ev.subject_id` (đã trim không rỗng) phải khớp trực tiếp ngữ cảnh của finding: đuôi `finding_id` kết thúc bằng `:{subject}`, hoặc với `LateralExposure` thì `subject` là một cạnh trong `find:lateral:<e1>+<e2>`, hoặc với `TelemetryGap` thì `cleanup_refs` chứa `policy:{subject}` / `telemetry:{subject}`.
3. **Bất biến phủ kín giám sát**: `if self.telemetry_ids.is_empty() && self.detection_gap.is_none()` → từ chối ngay lập tức! Một finding không có log **bắt buộc** phải giải trình lý do vì sao bị mù log trong `detection_gap`.

### 6.2 Giải phẫu chuỗi `TelemetryGap` khi `SecurityPolicy` bị tắt hoặc giảm retention

Trong `collect_audit_components` (`L3342–L3423`), engine duyệt toàn bộ kênh đang bật trong `baseline_snap.telemetry_controls` và phát hiện đủ ba kiểu suy giảm tầm nhìn:
1. Kênh bị xóa hoàn toàn khỏi `current_snap.telemetry_controls` (`None`).
2. Kênh bị chuyển cờ `enabled = false` (`Some(ctrl) if !ctrl.enabled`).
3. Thời gian lưu giữ nhật ký (`retention_days`) bị cắt giảm thấp hơn baseline (`ctrl.retention_days < base_ctrl.retention_days`).

Khi phát hiện một trong ba trạng thái trên, engine tìm kiếm bản ghi `SecurityPolicyRecord` có `disables_channel == Some(*chan)` trong các policy bị sửa/thêm/xóa. Nếu không tìm thấy bằng chứng policy tương ứng, engine báo lỗi `PostExploitError::MissingEvidence` (chặn trường hợp tắt kênh log âm thầm mà không đối chiếu được nguyên nhân chính sách). Trên fixture chuẩn `win-srv01.corp.example`, chuỗi nhân quả diễn ra khớp từng bước:

1. Chính sách `pol:task-audit` đổi từ `"Enabled"` sang `"Disabled"` (`disables_channel = Some(TelemetryChannel::TaskScheduler)`), đồng thời `telemetry_controls[TaskScheduler].enabled` chuyển thành `false`.
2. Engine sinh finding `SecurityPolicyTamper` (`find:win-srv01.corp.example:pol:task-audit`) gắn event `tel:win-policy` (`MOCK-POL-4719` trên kênh `PolicyChangeAudit`).
3. Engine sinh thêm finding `TelemetryGap` (`find:win-srv01.corp.example:telgap:TaskScheduler`) mô tả chi tiết mất tầm nhìn kênh `TaskScheduler`.
4. Ở mục `task:updater-sync`, vì `chan_enabled == false`, trường `detection_gap` tự động gắn thông điệp *"Kênh TaskScheduler bị tắt trên win-srv01.corp.example nên không thu được event cho task:updater-sync"*.

### 6.3 Ma trận Detection Engineering & Blue Team Remediation

Mọi finding do `MockPostExploit` sinh ra đều bắt buộc đi kèm bộ ba phòng thủ không được phép rỗng (`detection_rule`, `response_action`, `remediation`). Bảng dưới đây tổng hợp chiến lược chuyển hóa từ chỉ báo trong `ch110` sang vận hành SOC/Blue Team:

| Phát hiện trên fixture `ch110` | Kênh & Mã mô phỏng | Quy tắc phát hiện (`detection_rule`) | Hành động phản ứng & Khắc phục |
|---|---|---|---|
| `task:updater-sync` (`ScheduledTask` khi `TaskScheduler` bị tắt) | `PolicyChangeAudit` (`MOCK-POL-4719`) + `TelemetryGap` | Bắt sự kiện tắt chính sách audit `4719` làm chỉ báo ưu tiên cao, đối chiếu snapshot định kỳ | Cô lập giám sát `win-srv01`, bật lại `TaskScheduler` qua `RestorePolicy`, xóa tác vụ và áp dụng least-privilege |
| `run:agent-boot` (`Autorun`, chưa ký, `LocalAdmin`) | `ProcessAudit` (`MOCK-PROC-4688`) | Giám sát ghi khóa Run/Startup cùng đường dẫn staging bất thường và xác minh chữ ký nguồn | Vô hiệu hóa khóa autorun, quét hash `art:win-boot-ps1`, siết chính sách ký mã thực thi |
| `svc:telemetry-forwarder` (`Service`, `SystemOrRoot`, chưa ký) | `SystemdJournal` (`MOCK-SYSD-101`) | Theo dõi unit systemd mới nạp/bật ngoài gói quản lý chuẩn (FIM trên thư mục unit) | Dừng/gỡ unit ngoài baseline, xóa `art:lin-svc-script`, kiểm tra quyền `root` |
| `startup:cron-profile` (`StartupEntry`, `StandardUser`) | `CronAudit` (`MOCK-CRON-202`) | Cảnh báo chỉnh sửa crontab hoặc thêm script định kỳ bởi tài khoản ứng dụng | Gỡ cron job lab, xóa `art:lin-cron-sh`, giới hạn tệp cấu hình cron theo allowlist |
| `svc_maintenance` (`AccountDrift` lên `LocalAdmin`) | `AuthAudit` (`MOCK-AUTH-4732`) | Cảnh báo kích hoạt tài khoản dịch vụ ngủ đông và thêm thành viên vào `RemoteManagementUsers` | Khóa lại `svc_maintenance`, rà soát phiên `WinRmManagement` liên quan, khôi phục trạng thái vô hiệu hóa |
| `edge:win-to-lin -> edge:lin-to-files` (`LateralExposure`) | `AuthAudit` (`MOCK-SSH-501`) | Theo dõi phiên quản trị liên máy chủ và cảnh báo `AccessGrant` vượt TTL hoặc xuyên tier | Thu hồi grant diễn tập (`grant:win-lin-ssh`, `grant:lin-files-read`), áp dụng Just-in-Time access và phân vùng mạng |
| `flow:dns-beacon`, `flow:exfil-staging` (`ExfilRisk`) | `FirewallFlow` (`MOCK-NET-305`, `MOCK-NET-901`) | Giới hạn egress qua proxy allowlist, phát hiện kênh `DnsTxtMeta` và đột biến dung lượng ngoài giờ | Chặn đích ngoài scope chưa phê duyệt, áp dụng chính sách DLP theo mức phân loại dữ liệu |

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba tình huống liên quan tới Lateral DFS và Telemetry Correlation trong `ch110`:
1. Trên `MockPostExploit::standard()`, giả sử ta đổi `EXPIRY_PAST_TIMESTAMP` của `grant:win-db-expired` thành `"2026-01-10T02:15:00Z"` — tức **bằng khít** `AUDIT_TIMESTAMP`. Kết quả `analyze_lateral_paths("win-srv01.corp.example", 4)` đối với cạnh `edge:win-to-db-expired` thay đổi hay giữ nguyên? Vì sao?
2. Giả sử tại `files-int.corp.example`, ta thêm một `AccessGrant` mới với `privilege = PrivilegeLevel::SystemOrRoot` đi tới `db-tier0.corp.example` qua `edge:files-to-db-segmented` (`network_reachable = false`). Lý do chặn trả về là `NetworkSegmented` hay hợp lệ?
3. Nếu một caller tạo `AuditFinding` cho `task:updater-sync` (thuộc `win-srv01.corp.example`), nhưng gắn nhầm `tel:lin-svc` (của `linux-app01`) hoặc gắn `tel:win-autorun` (cùng `win-srv01` nhưng `subject_id = "run:agent-boot"`), `validate_invariants` xử lý hai trường hợp đó thế nào?

- **Phân tích**:
  1. Kết quả **giữ nguyên** là `BlockedTransition(SessionExpired)`. Hàm `AccessGrant::is_active_at(&self.audit_time)` kiểm tra nghiêm ngặt `self.expires_at.as_str() > now_iso` (không dùng `>=`). Thời điểm `2026-01-10T02:15:00Z` bằng đúng `AUDIT_TIMESTAMP` nên phiên được coi là vừa hết hạn đúng lúc kiểm toán.
  2. Lý do chặn vẫn là `BlockedTransition(NetworkSegmented)`. Trong `evaluate_lateral_edge`, engine kiểm tra phạm vi (`OutOfScope`) và kết nối mạng (`!edge.network_reachable`) **trước** khi tra cứu bất kỳ `AccessGrant` nào. Khi tường lửa phân vùng mạng đã chặn lớp truyền tải, việc sở hữu grant đặc quyền cao cũng không tạo thành đường di chuyển ngang khả dụng.
  3. Cả hai đều bị `AuditFinding::validate_invariants` từ chối với `Err(PostExploitError::ValidationFailed(...))`: `tel:lin-svc` vi phạm kiểm tra `ev.host != self.host`, còn `tel:win-autorun` dù khớp host nhưng có `subject_id = "run:agent-boot"` không khớp đuôi `:task:updater-sync` của `finding_id`, giúp ngăn tuyệt đối việc gắn nhầm hoặc ngụy tạo liên kết telemetry giữa các phát hiện khác nhau.
</details>

---

## 7. Phân loại rủi ro rò rỉ dữ liệu qua `DataFlow` metadata

### 7.1 Kiến trúc chỉ siêu dữ liệu và kiểm chứng đích đến

Để mô hình hóa bài toán đánh giá nguy cơ tuồn dữ liệu (exfiltration risk) mà không bao giờ tạo, lưu trữ hay truyền bất kỳ gói tin hoặc dữ liệu mật thật nào, cấu trúc `DataFlow` (`L1153–L1164`) chỉ ghi nhận thuần túy mười trường siêu dữ liệu:
- `flow_id`, `source_host`, `destination`: máy nguồn bắt buộc nằm trong `scope.allowed_hosts`; đích đến phải là địa chỉ IPv4 RFC 1918 hợp lệ **hoặc** tên miền `.example` chuẩn RFC 2606 (do đó mọi IP công cộng như `8.8.8.8` hay domain ngoài `.example` như `drop.evil.com` đều bị chặn ngay từ cổng chuẩn hóa bằng `InvalidDomain`).
- `destination_category: DestinationCategory`: phân loại `InternalCollector`, `AuthorizedBackup`, `UnapprovedExternal`, hoặc `UnknownExternal`.
- `protocol: FlowProtocol`: `HttpsMeta`, `DnsTxtMeta`, `SmbInternalMeta`, `SftpMeta`.
- `bytes_sent: u64`, `duration_secs: u32` (bắt buộc `> 0`, chặn dữ liệu giả có thời lượng `0`), `sensitivity: DataSensitivity` (`Public < Internal < Confidential < RestrictedRegulated`), `off_hours: bool` và `evidence_id`.

Đặc biệt, `classify_data_flow` (`L1254–L1390`) không tin mù quáng vào nhãn `destination_category` do người gọi gán:
- Nếu nhãn ghi `AuthorizedBackup` nhưng `canon_dest` không nằm trong `scope.authorized_backup_destinations`, nhánh đánh giá lập tức phân loại `High / High` với lý do *"đích backup không nằm trong danh sách được ủy quyền"*.
- Nếu nhãn ghi `InternalCollector` nhưng `canon_dest` không nằm trong `scope.allowed_hosts` lẫn `is_rfc1918_ipv4`, hàm chuyển thẳng sang nhánh `classify_external(...)` để đánh giá như một luồng ra ngoài hệ thống bị gắn nhãn giả!

### 7.2 Bảng quyết định `classify_data_flow` và bất biến `Public Cap`

| Kịch bản luồng dữ liệu | Điều kiện cụ thể trong `classify_data_flow` | Kết quả `(ExfilRiskLevel, ImpactLevel)` | Ý nghĩa phòng thủ |
|---|---|---|---|
| Backup hợp lệ | `AuthorizedBackup` thuộc allowlist, không `DnsTxtMeta`, `bytes_sent <= 50_000_000` | `(Benign, None)` | Tránh báo động giả cho sao lưu định kỳ |
| Nội bộ hợp lệ | `InternalCollector` trong nội bộ, không `DnsTxtMeta`, `bytes_sent <= 50_000_000` | `(Benign, None)` | Cho phép thu thập log/telemetry nội bộ chuẩn |
| Vượt ngưỡng nội bộ / backup | Thuộc allowlist/nội bộ nhưng `bytes_sent > 50_000_000` | `(Medium, Medium)` | Cảnh báo đột biến dung lượng cần kiểm tra |
| Kênh `DnsTxtMeta` nội bộ / backup | Gửi qua DNS TXT dù tới đích nội bộ hay backup | `(Medium, Medium)` hoặc `(High, High)` nếu `>= Confidential` | DNS TXT không phải kênh truyền dữ liệu chuẩn |
| Ngoài hệ thống mang `Public` | `UnapprovedExternal`/`UnknownExternal`, `sensitivity == Public` | `(Low, Low)` (khóa trần cuối hàm) | Giữ đúng bất biến không thổi phồng severity |
| Ngoài hệ thống mang `Internal` | `DnsTxtMeta` hoặc `bytes_sent >= 1_000_000` → `High`; ngược lại → `Medium` | `(High, High)` hoặc `(Medium, Medium)` | Phát hiện sớm rò rỉ tài liệu nội bộ |
| Ngoài hệ thống mang `Confidential` | `bytes_sent >= 10_000_000` hoặc `(off_hours && bytes_sent >= 1_000_000)` → `Critical`; ngược lại → `High` | `(Critical, Critical)` hoặc `(High, High)` | Xử lý khẩn cấp khi tuồn dữ liệu mật ngoài giờ |
| Ngoài hệ thống mang `RestrictedRegulated` | Mọi luồng ra `UnapprovedExternal`/`UnknownExternal` mang dữ liệu quy định nghiêm ngặt | `(Critical, Critical)` | Mức cao nhất (như `flow:exfil-staging` 25 MB ngoài giờ) |

Nhìn vào dòng cuối của `classify_data_flow` (`L1375–L1379`): cơ chế **Public Cap** kiểm tra `if flow.sensitivity == DataSensitivity::Public && risk > ExfilRiskLevel::Low` để ép khóa trần về `(ExfilRiskLevel::Low, ImpactLevel::Low)`. Kết hợp với `AuditReport::validate`, mọi `ExfilAssessment` đều thỏa `sev <= max_severity_for_impact(exfil.impact)`.

---

## 8. `CleanupPlan` nguyên tử và Kiểm chứng Baseline Lũy Đẳng

### 8.1 Mô hình `MockCleanupState` cô lập và 8 biến thể `CleanupStep`

Đây là điểm phân biệt cốt lõi giữa một kỹ sư hậu khai thác có kỷ luật với một đoạn kịch bản chạy bừa: mọi thay đổi thu dọn chỉ diễn ra trong trường riêng tư `cleanup_state: MockCleanupState` (khởi tạo bằng bản sao tách rời `MockCleanupState::from_current(&current_snapshots, &access_grants)`), **tuyệt đối không chạm `baseline_snapshots` hay `current_snapshots` gốc** và không thực hiện bất kỳ thao tác ghi hệ thống nào.

Hàm `build_cleanup_plan(&self, plan_id)` (`L3541–L3644`) so sánh `cleanup_state` với `baseline_snapshots` trên từng host và tự động sinh ra danh sách các bước `CleanupStep` đã sắp xếp tất định (`steps.sort()`), phủ kín tám loại hành động:

1. `RemovePersistence { host, record_id }`: gỡ bỏ persistence mới phát sinh ngoài baseline.
2. `RestorePersistence { host, record_id }`: khôi phục persistence thuộc baseline bị sửa đổi hoặc xóa mất.
3. `RemoveArtifact { host, artifact_id, expected_sha256 }`: xóa tệp lab (`created_in_lab == true`) kèm khóa hash SHA-256 kiểm chứng toàn vẹn.
4. `RestoreArtifact { host, artifact_id }`: khôi phục tệp baseline bị sửa hash/vị trí hoặc bị xóa nhầm.
5. `RestoreAccount { host, account_id }`: khôi phục tài khoản baseline về đúng trạng thái ban đầu, hoặc xóa hẳn tài khoản phát sinh thêm trong lab.
6. `RestorePolicy { host, policy_id }`: khôi phục chính sách an toàn về baseline (hoặc xóa policy lạ mới chèn), đồng thời tự động khôi phục các `telemetry_controls` trỏ bởi `base_pol.disables_channel`.
7. `RestoreTelemetryControl { host, channel }`: khôi phục trực tiếp kênh telemetry bị thay đổi hoặc xóa bỏ ngoài phạm vi policy (`!covered_channels.contains(&chan)`).
8. `RevokeAccessGrant { grant_id }`: thu hồi các `AccessGrant` có `created_in_lab == true`.

### 8.2 Năm bảo đảm an toàn của `apply_cleanup` và tính lũy đẳng đại số

Hàm `apply_cleanup(&mut self, plan: &CleanupPlan)` (`L3647–L3930`) bảo đảm đồng thời năm tính chất trước khi trả về `CleanupExecutionReport`:

1. **Khóa phạm vi và bảo vệ baseline (`BaselineProtected`)**: kiểm tra `plan_id` không rỗng, `plan.engagement_id == self.scope.engagement_id`, và mọi bước cố xóa persistence, artifact hoặc `AccessGrant` thuộc baseline (`created_in_lab == false` hoặc có khóa trong `baseline_snapshots`) đều bị từ chối ngay.
2. **Kiểm chứng chữ ký băm (`ArtifactDigestMismatch`)**: với `RemoveArtifact`, nếu `expected_sha256: Some(expected)` được cung cấp và `existing.sha256_digest != *expected`, hàm dừng ngay với `ArtifactDigestMismatch`, ngăn xóa nhầm một tệp khác trùng tên tại vị trí ảo.
3. **Tính nguyên tử toàn kế hoạch (All-or-Nothing Staging)**: ngay đầu hàm, engine tạo bản sao `let mut staged = self.cleanup_state.clone();` và thực hiện toàn bộ thao tác trên `staged`. Chỉ ở dòng `L3922`, sau khi **tất cả** các bước trong `plan.steps` hợp lệ, trạng thái mới được hoán đổi bằng `self.cleanup_state = staged;`. Nếu bước thứ 2 gặp `BaselineProtected` hoặc `ArtifactDigestMismatch`, bước thứ 1 cũng không để lại bất kỳ tác dụng phụ nào.
4. **Chấp nhận an toàn khi đã vắng mặt (`AlreadyAbsent`)**: nếu một artifact hoặc grant lab không còn tồn tại trong `cleanup_state` (ví dụ bị dọn trước hoặc đã được dọn ở lần chạy đầu), bước đó ghi nhận `CleanupStepStatus::AlreadyAbsent` và tăng `already_absent_steps` mà không làm đổ vỡ kế hoạch.
5. **Tính lũy đẳng đại số và nghiệm thu (`verify_baseline`)**: gọi hàm thực thi $f(S, P) = \text{apply\_cleanup}(S, P)$, tính chất lũy đẳng được bảo đảm tuyệt đối:

$$f\bigl(f(S_0, P),\, P\bigr) = f(S_0, P), \qquad \text{applied\_mutations}\bigl(\text{pass}_2\bigr) = 0$$

Ngay sau khi commit `staged`, `apply_cleanup` tự động gọi `self.verify_baseline()` (`L3933–L4025`) để đối chiếu lại 100% các bảng `persistence_records`, `artifacts`, `accounts`, `security_policies`, `telemetry_controls` của từng host cùng `access_grants` để liệt kê mọi `residual_drifts` nếu còn sót dù chỉ một mục tiêu nhỏ nhất.

### 8.3 Dấu vết Cleanup Pass 1 và Pass 2 trên fixture chuẩn

Thực thi `build_cleanup_plan("plan-standard-01")` và hai lượt `apply_cleanup(&plan)` liên tiếp trên `MockPostExploit::standard()` diễn ra chính xác như sau:

```text
[Trước Cleanup] verify_baseline(): clean = false (còn drift trên win-srv01, linux-app01, access_grants)

[Build Plan] 13 bước được tạo tự động theo thứ tự tất định:
  • win-srv01.corp.example:
      - RemovePersistence: run:agent-boot, task:updater-sync                    (2)
      - RemoveArtifact   : art:win-boot-ps1, art:win-helper-bin (kèm SHA-256)  (2)
      - RestoreAccount   : svc_maintenance (disabled, StandardUser)            (1)
      - RestorePolicy    : pol:task-audit (Enabled + phục hồi TaskScheduler)   (1)
  • linux-app01.corp.example:
      - RemovePersistence: startup:cron-profile, svc:telemetry-forwarder       (2)
      - RemoveArtifact   : art:lin-cron-sh, art:lin-svc-script (kèm SHA-256)   (2)
  • access_grants:
      - RevokeAccessGrant: grant:lin-files-read, grant:win-db-expired, grant:win-lin-ssh (3)
      (Lưu ý: grant:files-vault-low có created_in_lab=false nên KHÔNG bị thu hồi!)

[Cleanup Pass 1] apply_cleanup(&plan)
  ├─ applied_mutations    = 13 (Removed/Restored/Revoked trên bản sao staged -> commit)
  ├─ already_absent_steps = 0
  └─ verification.clean   = true (residual_drifts = [])

[Cleanup Pass 2] apply_cleanup(&plan) — chạy lặp cùng CleanupPlan
  ├─ applied_mutations    = 0
  ├─ already_absent_steps = 13 (mọi bước đều vào nhánh AlreadyAbsent)
  ├─ cleanup_state(pass2) == cleanup_state(pass1)
  └─ verification.clean   = true (baseline_snapshots & current_snapshots giữ nguyên 100%)
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba tình huống nâng cao trên Module 4–6 của `ch110`:
1. Một `DataFlow` đặt `destination_category = DestinationCategory::InternalCollector`, `destination = "collector.external.example"` (tên miền `.example` nhưng không nằm trong `scope.allowed_hosts` và không phải IP RFC 1918), mang dữ liệu `DataSensitivity::Public`, dung lượng `50_000_000` byte, gửi qua `DnsTxtMeta` lúc `off_hours = true`. Hàm `classify_data_flow` phân loại là `Benign`, `High`, `Critical`, hay `Low`?
2. Một `CleanupPlan` hợp lệ ở bước 0 xóa `task:updater-sync`, nhưng ở bước 1 cố chạy `CleanupStep::RevokeAccessGrant { grant_id: "grant:files-vault-low" }` (vốn có `created_in_lab == false`). Sau khi `apply_cleanup` kết thúc, trạng thái của `task:updater-sync` trong `cleanup_state` ra sao?
3. Nếu một caller sửa chuỗi `render_markdown()` bằng tay hoặc giữ một bản `AuditReport` cũ nhưng thay đổi một phần tử trong `report.lateral.blocked_transitions` rồi gọi `report.validate(&engine)`, điều gì xảy ra? Và tại sao hàm `markdown_escape` phải thoát `\` thành `\\`?

- **Phân tích**:
  1. Trước hết, vì `"collector.external.example"` không thuộc `allowed_hosts` và không phải IPv4 RFC 1918, `classify_data_flow` từ chối nhãn giả `InternalCollector` và đẩy vào `classify_external`. Tuy nhiên, do `flow.sensitivity == DataSensitivity::Public`, cả nhánh `DataSensitivity::Public` trong `classify_external` lẫn bước chốt cuối `Public Cap` đều khóa chặt kết quả ở `(ExfilRiskLevel::Low, ImpactLevel::Low)` kèm lý do giải thích rõ ràng — giữ đúng bất biến không tự phóng đại severity khi impact chỉ ở mức `Low`.
  2. Vì `grant:files-vault-low` mang `created_in_lab == false`, bước 1 bị từ chối ngay với `Err(PostExploitError::BaselineProtected(...))`. Do toàn bộ phép biến đổi chạy trên bản sao tạm `staged` và chỉ gán `self.cleanup_state = staged` sau khi cả kế hoạch thành công, bước 0 **không được commit** — `task:updater-sync` vẫn nguyên vẹn trong `cleanup_state`.
  3. `AuditReport::validate(&engine)` tự tính lại toàn bộ `expected = engine.collect_audit_components(...)` rồi đối chiếu trực tiếp `input_hash`, `diffs`, `lateral`, `exfil_assessments` và `findings`. Bất kỳ sự bỏ sót hay sửa đổi nào trong `blocked_transitions` đều bị chặn ngay bằng `Err(PostExploitError::ReportSchemaInvalid(...))`. Trong `markdown_escape`, việc thoát từng ký tự từ trái sang phải (`\` → `\\`, `|` → `\|`, `&` → `&amp;`, `<` → `&lt;`, `>` → `&gt;`, `` ` `` → `` \` ``) đảm bảo chuỗi đầu vào như `r"a\|b"` cho ra `r"a\\\|b"`, không bị trình phân tích bảng Markdown hiểu nhầm dấu `|` là ranh giới cột.
</details>

---

## 9. Đối chiếu Kiến trúc, Rust 2024 & Kỹ nghệ Chống Lệch Báo Cáo

### 9.1 Bảng đối chiếu Liên Ngôn ngữ & Kiến trúc

Khi thiết kế một bộ kiểm toán hậu khai thác và phục hồi hiện trạng có trách nhiệm, kiến trúc **Rust 2024 thuần `std`** của `ch110` khắc phục các điểm mù thường gặp trong các kịch bản Bash/PowerShell, bộ khung Python hay công cụ Go:

| Khía cạnh kiến trúc | Kịch bản `Bash / PowerShell` | `Python` (wrapper hậu khai thác) | `Go` (CLI agent / graph) | `Rust 2024` (`ch110 MockPostExploit` thuần `std`) |
|---|---|---|---|---|
| **Ranh giới OS & Credential** | Gọi trực tiếp `schtasks`, `reg`, `ls`, đọc disk thật; một lỗi biến môi trường có thể xóa nhầm tệp hệ thống | Thường trộn cả module dump hash/LSASS lẫn script dọn dẹp; chặn thiếu nhất quán ở runtime | Dễ lọt `os/exec` hoặc `filepath.Clean` phụ thuộc OS (`\` vs `/`) khi chạy chéo nền tảng | Khóa `virtual://` + `AuditScope::validate()` + `request_harvesting()` luôn `Err`, `#![forbid(unsafe_code)]`, 0 `std::fs`/`std::process`/`std::net` |
| **Tính bất biến Baseline** | Ghi đè file JSON trạng thái trên đĩa nếu thiếu cờ `--dry-run` | `dict` truyền qua tham chiếu cho phép hàm đọc vô tình `.pop()` hoặc sửa lồng bên trong | Phải tự sao chép sâu thủ công các map và slice lồng nhau | Tham chiếu `&SystemSnapshot` khóa chặt read-only ở compile-time; `cleanup_state` tách biệt hoàn toàn với `baseline` và `current` |
| **Đồ thị Lateral & Chống lặp** | Không có bộ phân tích đồ thị; thường kiểm tra nối chuỗi tuyến tính bằng vòng `for` | Đệ quy DFS dễ chạm `RecursionError`; `set` hoặc `dict` dễ xáo trộn nếu có tập bất đồng bộ | Duyệt `map[string]T` **cố ý ngẫu nhiên hóa thứ tự** ở mỗi lần chạy | Stack DFS (`Vec::pop()`) chống tràn stack, `sorted_edges.sort()` + `rev()` + `BTreeSet` bảo đảm thứ tự tất định 100% |
| **Nguyên tử khi Cleanup** | Nếu bước thứ 3 lỗi quyền, bước 1 và bước 2 đã xóa xong trên máy thật — không thể rollback tự động | Thiếu transaction cho biến trạng thái; ngoại lệ giữa vòng lặp để lại state nửa vời | Cần tự quản lý snapshot thủ công và phục hồi trong `defer` | Diễn tập toàn phần trên `let mut staged = self.cleanup_state.clone()`, chỉ commit `*self = staged` khi mọi bước đều xanh |
| **Toàn vẹn Báo cáo & Replay** | Ghép chuỗi text/CSV bằng `echo`/`printf`, dễ vỡ cột bởi ký tự `\|` hoặc xuống dòng | Dùng `hashlib` + `json.dumps` nhưng dễ quên kiểm chứng khớp `Severity <= Impact` và chéo `TelemetryEvent` | `encoding/json` với `map` cần sort thủ công nếu muốn ổn định hash | `sha256_hex` FIPS 180-4, `input_hash`, `AuditReport::validate` đối chiếu 1-1 toàn phần, `markdown_escape`/`json_escape`, tái lập từng byte |

### 9.2 Hộp Đối mẫu (`❌`) vs Chuẩn mực `Effective Rust 2024` (`✅`)

Năm cặp đối mẫu dưới đây rút trực tiếp từ các lỗi thực tế mà người viết thường mắc phải khi xây dựng bộ kiểm toán `ch110`:

1. **Đột biến trực tiếp `cleanup_state` trong vòng lặp `apply_cleanup` và dùng `HashMap` / thời gian thực**:

```rust,ignore
// ❌ ĐỐI MẪU: Sửa thẳng state gốc giữa vòng lặp + dùng HashMap làm mất thứ tự tất định
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

struct BadEngine {
    artifacts: HashMap<String, bool>, // key -> created_in_lab
}
fn apply_bad(engine: &mut BadEngine, ids: &[&str]) -> Result<u128, &'static str> {
    for id in ids {
        if let Some(&in_lab) = engine.artifacts.get(*id) {
            if !in_lab {
                return Err("BaselineProtected"); // LỖI: các bước trước đã xóa rồi!
            }
            engine.artifacts.remove(*id);
        }
    }
    Ok(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis())
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Staging nguyên tử trên bản sao + BTreeMap tất định
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Eq)]
struct CleanupState {
    artifacts: BTreeMap<String, bool>, // key -> created_in_lab
}

fn apply_atomic(state: &mut CleanupState, ids: &[&str]) -> Result<usize, &'static str> {
    let mut staged = state.clone();
    let mut mutations = 0usize;
    for id in ids {
        if let Some(&created_in_lab) = staged.artifacts.get(*id) {
            if !created_in_lab {
                return Err("BaselineProtected");
            }
            staged.artifacts.remove(*id);
            mutations += 1;
        }
    }
    *state = staged;
    Ok(mutations)
}

fn main() {
    let mut st = CleanupState {
        artifacts: BTreeMap::from([
            ("art:baseline".to_string(), false),
            ("art:lab-temp".to_string(), true),
        ]),
    };
    assert_eq!(apply_atomic(&mut st, &["art:lab-temp", "art:baseline"]), Err("BaselineProtected"));
    assert!(st.artifacts.contains_key("art:lab-temp")); // chưa bị xóa nửa vời
    assert_eq!(apply_atomic(&mut st, &["art:lab-temp"]), Ok(1));
    assert_eq!(apply_atomic(&mut st, &["art:lab-temp"]), Ok(0)); // lũy đẳng
    println!("Atomic idempotent cleanup demo OK");
}
```

2. **Dùng đệ quy thay vì Stack DFS và dùng `>=` ở ranh giới hết hạn phiên**:
   - ❌ **Đối mẫu**: Viết hàm đệ quy `fn dfs(&self, node: &str, ...)` trên đồ thị cạnh thô (dễ tràn stack và thứ tự phụ thuộc thứ tự chèn), và viết `self.expires_at >= now_iso` khiến phiên vừa đóng đúng thời điểm kiểm toán vẫn cho phép đi tiếp.
   - ✅ **Chuẩn mực**: Dùng vòng lặp `while let Some(...) = stack.pop()` trên `sorted_edges` duyệt `.rev()` (đồng bộ chuẩn `ch102`), và kiểm tra nghiêm ngặt `self.expires_at.as_str() > now_iso` trong `AccessGrant::is_active_at`.

3. **Chấp nhận số `0` đứng đầu khi phân tích IPv4 RFC 1918 và dấu `+` trong ISO 8601**:
   - ❌ **Đối mẫu**: Gọi thẳng `part.parse::<u8>()` cho từng octet IPv4 (`"010.0.0.1"` lọt qua thành `10.0.0.1` dù một số parser C coi là octal `8.0.0.1`) và gọi `raw[0..4].parse::<u16>()` mà không kiểm tra `is_ascii_digit()` (`"+202"` vẫn parse thành `202`!).
   - ✅ **Chuẩn mực**: Chặn `part.len() > 1 && part.starts_with('0')` trong `is_rfc1918_ipv4`, và kiểm tra đủ `14` chỉ số chữ số bằng `b[idx].is_ascii_digit()` trong `is_valid_iso8601_utc`.

4. **Thoát chuỗi Markdown sai thứ tự hoặc bỏ qua kiểm tra `telemetry_ids` / `detection_gap`**:
   - ❌ **Đối mẫu**: Dùng `.replace("|", "\\|")` trước `.replace("\\", "\\\\")` làm nhân đôi dấu gạch ngược thành `\\|` và phá cột bảng Markdown; hoặc cho phép `AuditFinding` có cả `telemetry_ids` rỗng lẫn `detection_gap: None`.
   - ✅ **Chuẩn mực**: Duyệt một lượt từng ký tự trong `markdown_escape` (`&` → `&amp;`, `\` → `\\`, `|` → `\|`, `<` → `&lt;`, `>` → `&gt;`, `` ` `` → `` \` ``), và khóa bất biến trong `AuditFinding::validate_invariants` bắt buộc mọi finding hoặc có telemetry hợp lệ khớp `subject_id` trên cùng host, hoặc có `detection_gap` giải trình rõ.

5. **Truyền `CleanupPlan` theo giá trị (move) hoặc giữ `&SystemSnapshot` qua điểm gọi `&mut engine`**:
   - ❌ **Đối mẫu**: Khai báo `apply_cleanup(&mut self, plan: CleanupPlan)` khiến caller mất quyền sở hữu sau lần chạy 1 nên không thể gọi lại lần 2 để kiểm chứng lũy đẳng; hoặc giữ `let base = engine.baseline_snapshots().get(...);` trước khi gọi `engine.apply_cleanup(&plan)` gây lỗi `E0502`.
   - ✅ **Chuẩn mực**: Nhận `&CleanupPlan` qua tham chiếu bất biến để chạy lặp vô số lần trên cùng kế hoạch, và thu hẹp vòng đời các lệnh mượn `&SystemSnapshot` trước khi gọi phương thức `&mut self`.

### 9.3 Toàn vẹn báo cáo `AuditReport::validate`, `input_hash` và thứ tự thoát ký tự

Một báo cáo hậu khai thác đáng tin cậy phải tự phát hiện được mọi sai lệch do sửa tay hoặc bỏ sót sau khi sinh. `AuditReport::validate(&self, engine)` (`L4126–L4213`) thực thi năm lớp kiểm tra liên hoàn:

1. **Khớp phiên bản & mốc thời gian**: `schema_version == REPORT_SCHEMA_VERSION` (`"1.0.0"`), `engagement_id == engine.scope.engagement_id`, `generated_at == engine.audit_time`, và `input_hash` khác rỗng.
2. **Chống trùng lặp & giữ bất biến finding**: kiểm tra mọi `finding_id` duy nhất qua `BTreeSet`, chạy lại `f.validate_invariants(engine.evidence_store(), engine.telemetry_events())` cho từng finding.
3. **Kiểm tra chéo `ExfilAssessment` & `BlockedTransition`**: xác minh bằng chứng tồn tại, không chứa secret thô trong `reasons`/`detail`, và xác nhận `sev <= max_severity_for_impact(exfil.impact)`.
4. **Cam kết đầu vào `input_hash` SHA-256**: `compute_input_hash` băm toàn bộ cấu hình `AuditScope`, `evidence_store`, `baseline_snapshots`, `current_snapshots`, `access_grants`, `lateral_edges` (đã sort), `telemetry_events` và `data_flows` (đã sort). Bất kỳ thay đổi dù chỉ `+ 1` byte trên `bytes_sent` của một `DataFlow` đều làm thay đổi hoàn toàn `input_hash`.
5. **Đối chiếu toàn phần 1-1 với kết quả tính toán lại**: `validate` gọi `engine.collect_audit_components(&self.lateral.start_host, self.lateral.max_depth)` và kiểm tra khớp chính xác cả `input_hash`, `diffs`, `lateral`, `exfil_assessments` và `findings`. Mọi thao tác xóa một finding, xóa một `blocked_transition` hay đổi thứ tự đều bị chặn tức thì bằng `PostExploitError::ReportSchemaInvalid`.

---

## 10. Thực hành với crate `code/ch110`

### 10.1 Bản đồ mã nguồn và Public API

Mã nguồn đầy đủ nằm tại [`code/ch110/src/main.rs`](code/ch110/src/main.rs) (`6.353` dòng, `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]`, `56` unit test tất định, `0` dependency ngoài), manifest tại [`code/ch110/Cargo.toml`](code/ch110/Cargo.toml). Các phân hệ trong tệp nguồn được tổ chức tuần tự như sau:

| Phân hệ trong `code/ch110/src/main.rs` | Phạm vi dòng | Thành phần cốt lõi |
|---|---|---|
| **Hằng số & SHA-256 FIPS 180-4** | `L1–L106` | `#![forbid(unsafe_code)]`, các mốc thời gian chuẩn (`BASELINE_TIMESTAMP`, `AUDIT_TIMESTAMP`), `REDACTED_CREDENTIAL_MARKER`, `sha256_hex` |
| **1. Lỗi, Chuẩn hóa & Chống Credential** | `L108–L413` | `PostExploitError` (`15` biến thể), `normalize_example_domain`, `is_rfc1918_ipv4`, `is_valid_iso8601_utc`, `normalize_virtual_location`, `validate_no_raw_secret`, `HarvestingAction` |
| **2. Scope, Snapshot, Persistence & Artifact** | `L415–L858` | `HostPlatform`, `PrivilegeLevel`, `PersistenceMechanism`, `TelemetryChannel`, `PersistenceRecord`, `AccountState`, `SecurityPolicyRecord`, `Artifact`, `TelemetryControl`, `SystemSnapshot`, `AuditScope` |
| **3. Diff Read-Only, Access & Lateral Graph** | `L860–L1122` | `SnapshotDiff`, `diff_maps`, `diff_snapshots`, `AccessKind`, `AccessGrant`, `LateralEdge`, `LateralBlockReason`, `LateralPath`, `BlockedTransition`, `LateralGraphReport`, `TelemetryEvent` |
| **4. Phân loại Exfil-Risk `DataFlow`** | `L1124–L1390` | `DestinationCategory`, `FlowProtocol`, `DataSensitivity`, `DataFlow`, `Severity`, `ImpactLevel`, `max_severity_for_impact`, `ExfilRiskLevel`, `ExfilAssessment`, `classify_data_flow` |
| **5. Finding, `CleanupPlan` & `MockPostExploit`** | `L1392–L4071` | `FindingCategory`, `AuditFinding`, `rank_persistence_findings`, `CleanupStep`, `CleanupPlan`, `MockCleanupState` (riêng tư), `MockPostExploit` (`run_audit`, `analyze_lateral_paths`, `build_cleanup_plan`, `apply_cleanup`, `verify_baseline`) |
| **6. Báo cáo Tái Lập & Validation** | `L4073–L4323` | `AuditReport` (`validate`, `render_json`, `render_markdown`), `json_escape`, `markdown_escape` |
| **Demo & Bộ kiểm thử 56 unit tests** | `L4325–L6353` | Hàm `main()` chạy kịch bản mẫu (`L4325–L4395`) và `mod tests` (`L4397–L6353`) |

Tóm tắt các API công khai trọng tâm:

- **Kiểu dữ liệu cốt lõi**: `SystemSnapshot`, `PersistenceRecord`, `Artifact`, `AccessGrant`, `TelemetryEvent`, `DataFlow`, `AuditFinding`, `CleanupPlan`, `MockPostExploit`.
- **Bộ hàm phân tích & kiểm chứng**: `diff_snapshots`, `classify_data_flow`, `rank_persistence_findings`, `max_severity_for_impact`, `normalize_example_domain`, `normalize_virtual_location`, `is_rfc1918_ipv4`, `is_valid_iso8601_utc`, `sha256_hex`.
- **Động cơ kiểm toán & báo cáo**: `MockPostExploit::standard()`, `run_audit`, `diff_all_hosts`, `analyze_lateral_paths`, `build_cleanup_plan`, `apply_cleanup`, `verify_baseline` và `AuditReport` (`validate`, `render_json`, `render_markdown`).

### 10.2 Chạy thử demo và bộ kiểm thử

```bash
cd code
cargo run -p ch110 --locked
cargo test -p ch110 --locked
cargo clippy -p ch110 --all-targets --locked -- -D warnings
```

Hoặc biên dịch và chạy trực tiếp bằng `rustc` độc lập (Edition 2024, mọi cảnh báo đều coi là lỗi):

```bash
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch110 code/ch110/src/main.rs && /tmp/wf_ch110 && rm -f /tmp/wf_ch110
```

Output thực tế của demo:

```text
MockPostExploit — 100% synthetic, read-only snapshot audit, std-only, không chạm host/OS
Credential guard: blocked(CredentialHarvestingProhibited(từ chối tuyệt đối thao tác LsassDump: ngoài ranh giới audit hậu khai thác an toàn))
Hosts audited: 5; Findings: 12 (Persistence=4, PolicyTamper=1, TelemetryGap=1, ExfilRisk=3)
Lateral paths: reachable=2; blocked=5
Cleanup pass 1: mutations=13; pass 2: mutations=0, already_absent=13, verify_clean=true
Deterministic replay byte-identical: true
```

Crate hiện có **56 unit test** bao phủ: hai test vector SHA-256 NIST (`""` và `"abc"`), chuẩn hóa miền `.example` và ranh giới IPv4 RFC 1918, lọc nghiêm ngặt `virtual://` chống OS path/`..`/ký tự shell, validator ISO 8601 UTC năm nhuận và chặn dấu `+`, chặn secret thô (cả trong descriptor/group/precondition/detection gap) và toàn bộ hành vi `HarvestingAction`, diff sạch không sinh finding, lỗi lệch host/timestamp/thiếu evidence/dangling `artifact_id`, đủ 6 hạng mục snapshot + modified/removed persistence + modified/removed artifact + added/removed account & policy + xóa hoặc giảm `retention_days` của telemetry control, xếp hạng `rank_persistence_findings` và trần `Severity <= max_severity_for_impact(ImpactLevel)`, xác thực telemetry khớp host & subject/detection gap/precondition/remediation trên `AuditFinding`, DFS lateral chuẩn hóa `start_host` và chặn chu trình/out-of-scope/network segmentation/missing grant/ranh giới hết hạn phiên/insufficient privilege/`max_depth`, phân loại `DataFlow` cho backup chuẩn/RFC1918 không allowlist/InternalCollector giả đích/oversized/DNS TXT/Public cap/RestrictedRegulated, từ chối artifact baseline đánh dấu `created_in_lab` và artifact post-baseline gắn `created_in_lab=false`, thực thi `CleanupPlan` nguyên tử (rollback khi lỗi giữa chừng, từ chối sai SHA-256, giữ nguyên baseline & grant baseline, khôi phục modified persistence/artifact/policy/telemetry control trực tiếp, chấp nhận `AlreadyAbsent`, lũy đẳng pass 2, phát hiện tàn dư ở `verify_baseline`), kiểm chứng `AuditReport::validate` toàn vẹn (title, thứ tự, `input_hash`, `generated_at`, diffs, lateral, exfil), escape `&`/`\`/`|`/`<`/`>`/backtick an toàn trong Markdown/JSON và replay khớp từng byte.

### 10.3 Bảng tra cứu compiler error & Phòng thí nghiệm chẩn đoán `rustc`

| Lỗi | Nguyên nhân hay gặp trong bài tập | Cách sửa |
|---|---|---|
| `E0308` — mismatched types | Truyền `&str` thay vì `Option<&str>` vào `PersistenceRecord::new(..., artifact_id, ...)` | Bọc tên artifact bằng `Some("art:id")` hoặc truyền `None` |
| `E0596` / `E0502` — cannot borrow as mutable | Đang giữ tham chiếu `&SystemSnapshot` từ `engine.baseline_snapshots()` rồi gọi `engine.apply_cleanup(&plan)` cần `&mut engine` | Kết thúc vòng đời đọc trước khi gọi `apply_cleanup`, hoặc `.clone()` snapshot sang biến riêng |
| `E0382` — use of moved value | Truyền `plan` theo giá trị vào hàm khác trước khi gọi `engine.apply_cleanup(&plan)` lần hai | `apply_cleanup` nhận `&CleanupPlan`; luôn truyền tham chiếu `&plan` |
| `E0599` — no method named `collect` hoặc `push` | Gọi `.collect()` trực tiếp khi quên `.iter()`, hoặc gọi `push` trên `BTreeSet<String>` (như `evidence_ids`) | Dùng `.iter()...collect()` hoặc `.insert(...)` trên `BTreeSet` |
| `E0616` / `E0603` — private field access | Cố truy cập trực tiếp trường riêng tư `engine.baseline_snapshots` hay `engine.cleanup_state` từ bên ngoài | Gọi accessor công khai `engine.baseline_snapshots()`, `engine.current_snapshots()`, `engine.cleanup_snapshot(host)` |
| `E0061` — wrong number of arguments | Thiếu tham số `artifact_id` hoặc `duration_secs` trong `PersistenceRecord::new` / `DataFlow::new` | Đối chiếu đúng danh sách tham số trong mục 10.1 hoặc lời giải mẫu |
| `E0277` — `?` conversion error | Trả `Result<(), PostExploitError>` khi có nhiều kiểu lỗi khác nhau từ `.ok_or("...")` | Hàm bài tập trả `Result<(), Box<dyn std::error::Error>>` sẽ tự động chuyển qua `?` |
| `E0716` — temporary value dropped | Lấy `&SystemSnapshot` từ một giá trị `MockPostExploit::standard()` tạm thời không gán biến | Gán `let engine = MockPostExploit::standard();` trước khi mượn snapshot |

#### Chẩn đoán thực tế `E0308`, `E0599`, `E0616`, `E0502` và `E0382`

Hai đoạn mã tối giản dưới đây (đánh dấu `rust,ignore` để minh họa lỗi biên dịch) tái hiện năm lỗi hay gặp nhất khi mở rộng các phép kiểm chứng của `ch110`:

```rust,ignore
// ❌ ĐOẠN MÃ A — Lỗi kiểu, phương thức BTreeSet và truy cập trường riêng tư (E0308, E0599, E0616):
use std::collections::BTreeSet;

mod engine_mock {
    use std::collections::BTreeMap;
    pub struct MockPostExploit {
        baseline_snapshots: BTreeMap<String, String>,
    }
    impl MockPostExploit {
        pub fn standard() -> Self {
            Self { baseline_snapshots: BTreeMap::new() }
        }
        pub fn baseline_snapshots(&self) -> &BTreeMap<String, String> {
            &self.baseline_snapshots
        }
    }
    pub fn make_persistence(_id: &str, _artifact_id: Option<&str>) {}
}

fn main() {
    let engine = engine_mock::MockPostExploit::standard();
    engine_mock::make_persistence("task:updater-sync", "art:win-helper-bin"); // E0308
    let mut evidence_ids: BTreeSet<String> = BTreeSet::new();
    evidence_ids.push("ev:win-task".to_string());                             // E0599
    let _base = &engine.baseline_snapshots;                                   // E0616
}
```

Đầu ra chẩn đoán từ `rustc --edition 2024`:

```text
error[E0308]: mismatched types
  --> /tmp/err_a.rs:21:56
   |
21 |     engine_mock::make_persistence("task:updater-sync", "art:win-helper-bin");
   |     -----------------------------                      ^^^^^^^^^^^^^^^^^^^^ expected `Option<&str>`, found `&str`
   |     |
   |     arguments to this function are incorrect
   |
help: try wrapping the expression in `Some`
   |
21 |     engine_mock::make_persistence("task:updater-sync", Some("art:win-helper-bin"));
   |                                                        +++++                    +

error[E0599]: no method named `push` found for struct `BTreeSet<T, A>` in the current scope
  --> /tmp/err_a.rs:23:18
   |
23 |     evidence_ids.push("ev:win-task".to_string());
   |                  ^^^^
   |
help: you might have meant to use `insert`
   |
23 -     evidence_ids.push("ev:win-task".to_string());
23 +     evidence_ids.insert("ev:win-task".to_string());

error[E0616]: field `baseline_snapshots` of struct `MockPostExploit` is private
  --> /tmp/err_a.rs:24:25
   |
24 |     let _base = &engine.baseline_snapshots;
   |                         ^^^^^^^^^^^^^^^^^^ private field
   |
help: a method `baseline_snapshots` also exists, call it with parentheses
   |
24 |     let _base = &engine.baseline_snapshots();
```

Khi đã vượt qua pha kiểm tra kiểu, bộ kiểm tra mượn (*Borrow Checker*) tiếp tục bắt hai lỗi sở hữu khi gọi `apply_cleanup` nhiều lần (`E0502`, `E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ B — Lỗi chồng lấn mượn & di chuyển CleanupPlan (E0502, E0382):
struct CleanupPlan { plan_id: String }
struct Engine { snap: String }
impl Engine {
    fn baseline(&self) -> &str { &self.snap }
    fn apply_cleanup(&mut self, _plan: &CleanupPlan) {}
}
fn consume_plan(_p: CleanupPlan) {}

fn main() {
    let mut engine = Engine { snap: "base".into() };
    let base_ref = engine.baseline();
    let plan = CleanupPlan { plan_id: "p1".into() };
    engine.apply_cleanup(&plan); // E0502: giữ `base_ref` qua điểm gọi `&mut engine`
    let _len = base_ref.len();

    consume_plan(plan);          // move `plan` theo giá trị
    engine.apply_cleanup(&plan); // E0382: dùng lại `plan` sau khi đã bị move
}
```

Đầu ra chẩn đoán từ `rustc --edition 2024`:

```text
error[E0502]: cannot borrow `engine` as mutable because it is also borrowed as immutable
  --> /tmp/err_b.rs:13:5
   |
11 |     let base_ref = engine.baseline();
   |                    ------ immutable borrow occurs here
12 |     let plan = CleanupPlan { plan_id: "p1".into() };
13 |     engine.apply_cleanup(&plan);
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
14 |     let _len = base_ref.len();
   |                -------- immutable borrow later used here

error[E0382]: borrow of moved value: `plan`
  --> /tmp/err_b.rs:17:26
   |
12 |     let plan = CleanupPlan { plan_id: "p1".into() };
   |         ---- move occurs because `plan` has type `CleanupPlan`, which does not implement the `Copy` trait
...
16 |     consume_plan(plan);
   |                  ---- value moved here
17 |     engine.apply_cleanup(&plan);
   |                          ^^^^^ value borrowed here after move
```

Cách sửa triệt để: gói `Some(...)` cho `Option<&str>`, dùng `.insert(...)` trên `BTreeSet`, gọi accessor công khai `.baseline_snapshots()`, kết thúc việc đọc `base_ref` trước khi gọi `apply_cleanup(&plan)`, và truyền `&CleanupPlan` qua tham chiếu để chạy lại nhiều lần không mất quyền sở hữu.

---

## 11. Bài tập rèn luyện

### Bài 1 — Đối chiếu snapshot sạch, diff có drift và phát hiện thiếu bằng chứng

Viết hàm `pub fn exercise_snapshot_diff_and_evidence_guard() -> Result<(), Box<dyn std::error::Error>>`:
1. Khởi tạo `MockPostExploit::standard()` và gọi `diff_snapshots` giữa `baseline` và `baseline` của `win-srv01.corp.example`, kiểm tra `is_clean()`.
2. Gọi `diff_snapshots` giữa `baseline` và `current` của `win-srv01.corp.example`, kiểm tra có đúng `2` persistence mới, `1` tài khoản đổi quyền và `1` policy drift.
3. Clone `current`, thay `evidence_id` của `task:updater-sync` thành `"ev:forged"` và chứng minh `diff_snapshots` trả về `Err(PostExploitError::MissingEvidence(_))`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `engine.baseline_snapshots().get("win-srv01.corp.example")` và `engine.current_snapshots().get("win-srv01.corp.example")`. Hàm `diff_snapshots` nhận `(&base, &cur, engine.evidence_store())`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_snapshot_diff_and_evidence_guard() -> Result<(), Box<dyn std::error::Error>> {
    let engine = MockPostExploit::standard();
    let base_win = engine
        .baseline_snapshots()
        .get("win-srv01.corp.example")
        .ok_or("thiếu baseline win-srv01")?;
    let cur_win = engine
        .current_snapshots()
        .get("win-srv01.corp.example")
        .ok_or("thiếu current win-srv01")?;

    let clean_diff = diff_snapshots(base_win, base_win, engine.evidence_store())?;
    assert!(clean_diff.is_clean());

    let actual_diff = diff_snapshots(base_win, cur_win, engine.evidence_store())?;
    assert_eq!(actual_diff.added_persistence.len(), 2);
    assert_eq!(actual_diff.modified_accounts.len(), 1);
    assert_eq!(actual_diff.policy_drifts.len(), 1);

    let mut forged = cur_win.clone();
    if let Some(task) = forged.persistence_records.get_mut("task:updater-sync") {
        task.evidence_id = "ev:forged".to_string();
    }
    assert!(matches!(
        diff_snapshots(base_win, &forged, engine.evidence_store()),
        Err(PostExploitError::MissingEvidence(_))
    ));
    Ok(())
}
```

</details>

---

### Bài 2 — Kiểm chứng trần `Severity <= ImpactLevel` và xếp hạng persistence findings

Viết hàm `pub fn exercise_rank_persistence_and_impact_cap() -> Result<(), Box<dyn std::error::Error>>`:
1. Chạy `engine.run_audit("win-srv01.corp.example", 4)?` và dùng `rank_persistence_findings(&report.findings)` để xếp hạng 4 phát hiện persistence.
2. Kiểm tra thứ tự trả về bảo đảm phần tử trước có `severity >=` phần tử sau và mục có `autostart` nhưng thuộc `StandardUser` nằm sau các mục `LocalAdmin`/`SystemOrRoot`.
3. Clone một `AuditFinding`, hạ `impact = ImpactLevel::Low` nhưng ép `severity = Severity::Critical`, rồi kiểm chứng `validate_invariants` trả về `Err(PostExploitError::SeverityExceedsImpact { .. })`.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Kiểm tra các cặp liên tiếp bằng `ranked.windows(2)` và dùng `matches!(..., Err(PostExploitError::SeverityExceedsImpact { .. }))`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_rank_persistence_and_impact_cap() -> Result<(), Box<dyn std::error::Error>> {
    let engine = MockPostExploit::standard();
    let report = engine.run_audit("win-srv01.corp.example", 4)?;

    let ranked = rank_persistence_findings(&report.findings);
    assert_eq!(ranked.len(), 4);
    for pair in ranked.windows(2) {
        assert!(pair[0].severity >= pair[1].severity);
    }
    assert_eq!(ranked[0].severity, Severity::High);
    assert_eq!(ranked.last().unwrap().severity, Severity::Medium);

    let mut invalid = ranked[0].clone();
    invalid.impact = ImpactLevel::Low;
    invalid.severity = Severity::Critical;
    assert!(matches!(
        invalid.validate_invariants(engine.evidence_store(), engine.telemetry_events()),
        Err(PostExploitError::SeverityExceedsImpact { .. })
    ));
    Ok(())
}
```

</details>

---

### Bài 3 — Phân tích đồ thị Lateral Movement và các lý do bị chặn

Viết hàm `pub fn exercise_lateral_graph_boundaries() -> Result<(), Box<dyn std::error::Error>>`:
1. Gọi `engine.analyze_lateral_paths("win-srv01.corp.example", 4)?` để tìm các đường di chuyển ngang khả dụng (bao gồm đường 2 hop tới `files-int.corp.example`).
2. Thu thập các `LateralBlockReason` trong `blocked_transitions` và xác nhận có đủ `OutOfScope`, `NetworkSegmented`, `SessionExpired`, `InsufficientPrivilege` và `CycleDetected`.
3. Chứng minh gọi `analyze_lateral_paths("payroll-prod.corp.example", 3)` từ host ngoài scope bị chặn ngay bằng `Err(PostExploitError::OutOfScope(_))`.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Thu thập `blocked_transitions.iter().map(|b| b.reason)` vào `BTreeSet<LateralBlockReason>`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_lateral_graph_boundaries() -> Result<(), Box<dyn std::error::Error>> {
    use std::collections::BTreeSet;

    let engine = MockPostExploit::standard();
    let lat = engine.analyze_lateral_paths("win-srv01.corp.example", 4)?;
    assert_eq!(lat.reachable_paths.len(), 2);
    assert!(lat.reachable_paths.iter().any(|p| {
        p.hops
            == [
                "win-srv01.corp.example",
                "linux-app01.corp.example",
                "files-int.corp.example",
            ]
    }));

    let reasons: BTreeSet<LateralBlockReason> =
        lat.blocked_transitions.iter().map(|b| b.reason).collect();
    assert!(reasons.contains(&LateralBlockReason::OutOfScope));
    assert!(reasons.contains(&LateralBlockReason::NetworkSegmented));
    assert!(reasons.contains(&LateralBlockReason::SessionExpired));
    assert!(reasons.contains(&LateralBlockReason::InsufficientPrivilege));
    assert!(reasons.contains(&LateralBlockReason::CycleDetected));

    assert!(matches!(
        engine.analyze_lateral_paths("payroll-prod.corp.example", 3),
        Err(PostExploitError::OutOfScope(_))
    ));
    Ok(())
}
```

</details>

---

### Bài 4 — Đánh giá rủi ro `DataFlow` metadata thuần túy

Viết hàm `pub fn exercise_data_flow_classification() -> Result<(), Box<dyn std::error::Error>>`:
Dùng `classify_data_flow` trên `MockPostExploit::standard()` để kiểm tra ba luồng dữ liệu tự tạo:
1. Backup hợp lệ về `backup01.corp.example` qua `SftpMeta` (dưới 50 MB) → `ExfilRiskLevel::Benign`, `ImpactLevel::None`.
2. Luồng ra `UnknownExternal` (`mirror.external.example`) nhưng chỉ chứa dữ liệu `DataSensitivity::Public` → `ExfilRiskLevel::Low`, `ImpactLevel::Low` (không tự nâng khống severity).
3. Luồng ngoài giờ qua `DnsTxtMeta` tới `tunnel.unapproved.example` mang dữ liệu `DataSensitivity::RestrictedRegulated` → `ExfilRiskLevel::Critical`, `ImpactLevel::Critical`.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Có thể tái sử dụng `evidence_id` có sẵn như `"ev:flow-backup"`, `"ev:flow-public"`, `"ev:flow-dns"` từ `MockPostExploit::standard()`.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_data_flow_classification() -> Result<(), Box<dyn std::error::Error>> {
    let engine = MockPostExploit::standard();

    let ok_backup = DataFlow::new(
        "flow:ex-backup",
        "linux-app01.corp.example",
        "backup01.corp.example",
        DestinationCategory::AuthorizedBackup,
        FlowProtocol::SftpMeta,
        8_000_000,
        90,
        DataSensitivity::Internal,
        false,
        "ev:flow-backup",
    );
    let a1 = classify_data_flow(&engine.scope, &ok_backup, engine.evidence_store())?;
    assert_eq!(a1.risk, ExfilRiskLevel::Benign);
    assert_eq!(a1.impact, ImpactLevel::None);

    let public_fetch = DataFlow::new(
        "flow:ex-public",
        "win-srv01.corp.example",
        "mirror.external.example",
        DestinationCategory::UnknownExternal,
        FlowProtocol::HttpsMeta,
        16_384,
        10,
        DataSensitivity::Public,
        false,
        "ev:flow-public",
    );
    let a2 = classify_data_flow(&engine.scope, &public_fetch, engine.evidence_store())?;
    assert_eq!(a2.risk, ExfilRiskLevel::Low);
    assert_eq!(a2.impact, ImpactLevel::Low);

    let dns_reg = DataFlow::new(
        "flow:ex-dns-reg",
        "win-srv01.corp.example",
        "tunnel.unapproved.example",
        DestinationCategory::UnapprovedExternal,
        FlowProtocol::DnsTxtMeta,
        250_000,
        120,
        DataSensitivity::RestrictedRegulated,
        true,
        "ev:flow-dns",
    );
    let a3 = classify_data_flow(&engine.scope, &dns_reg, engine.evidence_store())?;
    assert_eq!(a3.risk, ExfilRiskLevel::Critical);
    assert_eq!(a3.impact, ImpactLevel::Critical);
    Ok(())
}
```

</details>

---

### Bài 5 — Thực thi `CleanupPlan` nguyên tử, xử lý artifact đã mất và kiểm chứng lũy đẳng

Viết hàm `pub fn exercise_atomic_idempotent_cleanup() -> Result<(), Box<dyn std::error::Error>>`:
1. Tạo một `CleanupPlan` xấu chứa một bước hợp lệ (`task:updater-sync`) rồi tới bước xóa `svc:baseline-monitoring` (thuộc baseline), chứng minh `apply_cleanup` trả `Err(PostExploitError::BaselineProtected(_))` và **không** xóa nhầm bước đầu tiên (tính nguyên tử).
2. Gọi `engine.build_cleanup_plan("ex5-full")?`, chèn thêm một bước `RemoveArtifact` trỏ tới `"art:already-gone"` không tồn tại để kiểm chứng xử lý `AlreadyAbsent`.
3. Chạy `apply_cleanup(&plan)` lần 1 → `verification.clean == true`, `already_absent_steps == 1`; chạy `apply_cleanup(&plan)` lần 2 → `applied_mutations == 0`, `verification.clean == true`, đồng thời `baseline_snapshots()` và `current_snapshots()` ban đầu không hề thay đổi.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Dùng `engine.cleanup_snapshot("win-srv01.corp.example")` để kiểm tra `task:updater-sync` vẫn còn sau lỗi nguyên tử của `bad_plan`.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_atomic_idempotent_cleanup() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = MockPostExploit::standard();
    let baseline_before = engine.baseline_snapshots().clone();
    let current_before = engine.current_snapshots().clone();

    let bad_plan = CleanupPlan {
        plan_id: "ex5-bad".to_string(),
        engagement_id: ENGAGEMENT_ID.to_string(),
        steps: vec![
            CleanupStep::RemovePersistence {
                host: "win-srv01.corp.example".to_string(),
                record_id: "task:updater-sync".to_string(),
            },
            CleanupStep::RemovePersistence {
                host: "win-srv01.corp.example".to_string(),
                record_id: "svc:baseline-monitoring".to_string(),
            },
        ],
    };
    assert!(matches!(
        engine.apply_cleanup(&bad_plan),
        Err(PostExploitError::BaselineProtected(_))
    ));
    assert!(
        engine
            .cleanup_snapshot("win-srv01.corp.example")
            .unwrap()
            .persistence_records
            .contains_key("task:updater-sync")
    );

    let mut plan = engine.build_cleanup_plan("ex5-full")?;
    plan.steps.push(CleanupStep::RemoveArtifact {
        host: "linux-app01.corp.example".to_string(),
        artifact_id: "art:already-gone".to_string(),
        expected_sha256: None,
    });

    let pass1 = engine.apply_cleanup(&plan)?;
    assert!(pass1.verification.clean);
    assert_eq!(pass1.already_absent_steps, 1);

    let pass2 = engine.apply_cleanup(&plan)?;
    assert_eq!(pass2.applied_mutations, 0);
    assert!(pass2.verification.clean);
    assert_eq!(engine.baseline_snapshots(), &baseline_before);
    assert_eq!(engine.current_snapshots(), &current_before);
    Ok(())
}
```

</details>

---

## 12. Tóm tắt, checklist lab và nguồn chuẩn

- Kiểm kê hậu khai thác an toàn bắt đầu bằng **baseline diff chỉ đọc**: tách bạch ảnh chuẩn và ảnh hiện trạng, mọi drift đều phải gắn `evidence_id` và `Severity` bị chặn bởi `ImpactLevel`.
- Các chỉ báo persistence (Service, ScheduledTask, StartupEntry, Autorun), thay đổi tài khoản và chỉnh sửa chính sách phải dùng định danh/vị trí ảo `virtual://`, tuyệt đối không chạm OS thật và không thu thập credential (`LsassDump`, `SamDump`, `ShadowRead`, `TokenTheft`, `RegistrySecretExtract`).
- Đồ thị lateral movement dùng stack DFS (`Vec::pop`) chống đệ quy sâu và phải xử lý đủ bảy rào phạm vi/ngăn chặn (`OutOfScope`, `CycleDetected`, `MaxDepthReached`, `NetworkSegmented`, `MissingAccessGrant`, `SessionExpired` theo ranh giới `expires_at > audit_time`, và `InsufficientPrivilege`).
- Thay đổi cấu hình tắt log hoặc giảm `retention_days` phải hiện rõ thành `SecurityPolicyTamper` + `TelemetryGap` và gắn kèm `detection_rule`, `response_action`, `remediation` cụ thể thay vì hướng dẫn né tránh.
- `CleanupPlan` phải bảo vệ tài nguyên baseline (`BaselineProtected`), kiểm chứng SHA-256 trước khi xóa, nguyên tử khi gặp lỗi giữa chừng, chấp nhận an toàn khi artifact đã mất (`AlreadyAbsent`), lũy đẳng khi chạy lặp và kết thúc bằng bước `verify_baseline`.
- Toàn bộ báo cáo dùng `BTreeMap`/`BTreeSet` tái lập từng byte, khóa tính toàn vẹn qua `AuditReport::validate` và `input_hash`, và thoát ký tự Markdown/JSON đúng thứ tự an toàn.

Checklist khi thực hiện audit hậu khai thác trong **lab được ủy quyền**:

- [ ] Lưu niêm phong golden baseline (hashes, services, scheduled tasks, autoruns, accounts, audit policy, telemetry controls) trước khi chạy kịch bản kiểm thử.
- [ ] Khóa `AuditScope` rõ `allowed_hosts`, `authorized_backup_destinations` và cấm credential dumping hoặc thay đổi cấu hình hệ thống thật ngoài phạm vi lab.
- [ ] Gắn bằng chứng cụ thể và kiểm tra `Severity <= max_severity_for_impact(ImpactLevel)` cho từng finding lẫn từng kết quả đánh giá luồng dữ liệu.
- [ ] Đối chiếu từng kỹ thuật với kênh telemetry tương ứng; mọi lỗ hổng log do policy bị sửa đều phải mở mục `TelemetryGap`.
- [ ] Kiểm thử `CleanupPlan` trên snapshot giả/lab với hai lần chạy liên tiếp và chứng minh `verify_baseline` báo sạch hoàn toàn trước khi đóng phiên.
- [ ] Chạy `cargo test -p ch110 --locked`, Clippy `-D warnings` và các công cụ kiểm tra tài liệu (`check-docs.py`, `check-book-code.py`, `check-katex.py`) trước khi tích hợp thay đổi.

### Nguồn chuẩn và đọc tiếp

- [NIST SP 800-61r2 — Computer Security Incident Handling Guide](https://csrc.nist.gov/publications/detail/sp/800-61/rev-2/final): quy trình điều tra bằng chứng, containment, eradication và recovery.
- [NIST SP 800-92 — Guide to Computer Security Log Management](https://csrc.nist.gov/publications/detail/sp/800-92/final): bảo toàn nhật ký kiểm toán và phát hiện khoảng trống telemetry.
- [RFC 2606 — Reserved Top Level DNS Names](https://www.rfc-editor.org/rfc/rfc2606) và [RFC 1918 — Address Allocation for Private Internets](https://www.rfc-editor.org/rfc/rfc1918): TLD `.example` và dải địa chỉ riêng tư trong fixture tổng hợp.
- [FIPS 180-4 — Secure Hash Standard](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf): SHA-256 dùng kiểm chứng tính toàn vẹn của `Artifact` và `input_hash`.

Chương trước: [Chương 109 — Agentic OSINT & Evidence Graph](chuong_109.md). Tiếp tục theo [ROADMAP](ROADMAP.md) và outline Phần II; không có liên kết tới chương chưa được publish.

---

## Tài liệu gốc & Đọc thêm

1. IEEE Computer Society — *IEEE 802.11 Wireless LAN MAC & PHY Specifications* & Jens Steube — *PMKID Clientless Attack Model*.
2. FIRST.org — *Common Vulnerability Scoring System (CVSS) v3.1 Specification Document* & NIST *SP 800-115: Technical Guide to Information Security Testing*.
3. MITRE Corporation — *ATT&CK Enterprise Matrix* (<https://attack.mitre.org/>) & Will Schroeder et al. — *Active Directory Attack Path Graph Theory*.
