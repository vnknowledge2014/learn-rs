# Chương 108: Active Directory Attack Paths & Detection — Roasting, Delegation, ACL, DCSync, PtH/OPtH & Precondition Graph

> **Phạm vi hợp pháp và giới hạn bắt buộc:** chương này phục vụ học OSCP/Active Directory security trong lab riêng có ủy quyền. `MockADAttacks` chỉ xử lý fixture tổng hợp trong bộ nhớ. Không có credential dump, password/hash/ticket thật, process injection, token manipulation, replication RPC, LDAP/SMB/Kerberos network call, socket hay lệnh hệ điều hành. Không có lệnh tấn công vận hành được. `SYNTHETIC-NOT-A-REAL-HASH`, `SYNTHETIC-CANDIDATE-*`, ticket label và mọi identity `.example` đều không dùng được ngoài mô hình. Đây là clean-room state machine cho precondition, evidence, detection và remediation, không phải công cụ tấn công AD.

## 1. Giới thiệu & Mục tiêu học tập

### 1.1 Từ chuỗi cửa trong tòa nhà tới precondition graph

Hãy tưởng tượng một tòa nhà có phòng lễ tân, phòng máy chủ và kho hồ sơ. Một người có thể:

1. Nhìn thấy biển tên phòng máy chủ.
2. Xin một phiếu tiếp nhận có mã giả.
3. Thử đối chiếu mã giả với danh sách mã trong cuốn sổ.
4. Được một nhân viên khác ủy quyền đi qua cửa.
5. Có quyền sửa danh sách người được vào kho hồ sơ.

Năm sự kiện này **không tương đương nhau**. Nhìn thấy biển tên không phải mở được cửa. Có phiếu không chứng minh đã biết mã chủ phòng. Đối chiếu đúng một mã trong cuốn sổ giả cũng không chứng minh đã chiếm tài khoản thật. Muốn đi từ sảnh tới kho hồ sơ, mỗi cánh cửa cần chìa khóa, giờ mở cửa, người được phép và bằng chứng riêng; cửa trước mở không làm cửa sau tự mở.

```text
Hành lang đời thực                         Mô hình AD trong chương

Biển tên phòng dịch vụ        ─────────►   SPN + service account
Phiếu tiếp nhận mã giả        ─────────►   synthetic service/AS-REP artifact
Cuốn sổ mã để đối chiếu       ─────────►   offline dictionary candidate giả
Quy tắc ủy quyền theo cửa     ─────────►   delegation rule + target allowlist
Quyền sửa sổ kiểm soát cửa    ─────────►   ACL right trên object
Nhật ký bảo vệ + biên bản     ─────────►   DetectionEvent + CleanupRecord

Path chỉ tồn tại khi:
[đúng scope] AND [evidence] AND [P edge 1] AND [P edge 2] AND ... AND [liên tiếp]
```

Active Directory cũng vậy: một attack path là chuỗi hành động có **điều kiện tiên quyết (precondition)**, không phải hình vẽ nối hai tên bằng mũi tên. Chương này dùng graph từ [Chương 107](chuong_107.md) làm bản đồ quan hệ, rồi thêm một lớp thực thi mô phỏng: mỗi edge phải được `attempt` kiểm tra lại trên trạng thái hiện tại.

### Mục tiêu học tập

Sau chương này, bạn có thể:

- Giải thích Kerberoasting và AS-REP roasting mà không trộn "có roastable material" với "đã chiếm account".
- Phân biệt unconstrained, constrained và resource-based constrained delegation; kiểm tra target allowlist và chiều của RBCD.
- Mô hình `GenericAll`, `WriteDacl`, `WriteOwner`, `ForceChangePassword` và replication rights bằng typed actions.
- Chứng minh mọi ACL mutation giả đều có snapshot trước/sau, rollback và cleanup evidence.
- Giải thích vì sao DCSync cần đồng thời `ReplicationGetChanges` và `ReplicationGetChangesAll` trên domain object.
- Phân biệt Pass-the-Hash (PtH) với Overpass-the-Hash (OPtH) ở mức identity và ticket state transition.
- Ghép attack path chỉ khi mọi edge có evidence, đúng scope và thỏa toàn bộ precondition.
- Đọc typed telemetry, thiết kế remediation và retest bằng cùng attempt sau khi control được áp dụng.
- Xử lý wrong candidate, dữ liệu malformed, unknown evidence, chu trình, path rời rạc và giới hạn depth.

Nên đọc Chương 25–30 cho graph, Chương 101 cho Kerberos/mật mã và Chương 107 cho AD object, ACL, evidence và typed graph. Crate `ch108` dùng Rust 2024, thuần `std`, `#![forbid(unsafe_code)]`, không dependency ngoài.

### 1.2 Ma trận 8 bất biến kiến trúc (41 unit tests)

| Mã | Bất biến bắt buộc | Cơ chế bảo đảm trong `MockADAttacks` | Kiểm chứng tự động |
|---|---|---|---|
| **INV-01** | **Issuance Snapshot chống tự phát hành** | Tách `issued_credentials`, `issued_tickets`, `issued_evidence` khỏi map public; chỉ `usable` được thu hồi | `caller_inserted_*`, `malformed_registered_evidence_*` |
| **INV-02** | **Scope-First Validation Gate** | Kiểm tra `engagement`, `technique`, `actor`, `target` trước mọi precondition để chống suy diễn ngoài phạm vi | `engagement_id_technique_actor_and_target_scope_are_enforced` |
| **INV-03** | **Evidence Type Allowlist & Binding** | Từ chối thiếu, giả, sai loại hoặc chứng cứ không liên quan; rule/grant gắn đúng `evidence_id` | `missing_unknown_and_unrelated_*`, `configuration_evidence_*` |
| **INV-04** | **Roasting Non-Escalation** | `RoastableMaterial` và `OfflineDictionaryMatch` đều giữ `CompromiseStatus::NotEstablished` | `roastable_material_*`, `kerberoasting_offline_*` |
| **INV-05** | **Directional Delegation & Allowlist** | Constrained ép `allowed_targets`; RBCD ép `rule.resource == target`; ticket gắn đúng `principal` | `constrained_delegation_*`, `rbcd_rule_*` |
| **INV-06** | **Transactional ACL Rollback & No-Op Guard** | Lưu `before`/`after` đầy đủ, phục hồi `acl`, chặn trạng thái trùng bằng `NoStateChange` | `generic_all_*`, `acl_noop_*`, `password_reset_rejects_*` |
| **INV-07** | **Dual-Right DCSync & Sequence Sessions** | Bắt buộc đồng thời `ReplicationGetChanges` + `ReplicationGetChangesAll` trên domain; session đánh số theo `events.len()` | `dcsync_*`, `identity_sessions_are_unique_*` |
| **INV-08** | **Cycle-Free Path & Baseline Remediation** | Chặn `PathCycle` trước khi gọi `attempt`; `remediate_and_retest` chỉ chấp nhận `MissingPrecondition` sau baseline xanh | `composed_path_*`, `remediation_retest_*`, `repeated_runs_*` |

---

## 2. Kiến trúc dữ liệu: không thể tự khai báo thành công

### 2.1 Ba lớp phải tách nhau

| Lớp | Type chính | Trả lời câu hỏi |
|---|---|---|
| Sự thật của fixture | `Account`, `AclState`, `DelegationRule` | Directory snapshot hiện chứa gì? |
| Yêu cầu mô phỏng | `AttackAttempt`, `AttackTechnique` | Ai muốn thử kỹ thuật nào trên target nào? |
| Kết quả có thể kiểm toán | `AttackFinding`, `Evidence`, `DetectionEvent`, `Remediation` | Điều gì xảy ra, dựa trên đâu, phát hiện và sửa thế nào? |

Caller không truyền credential bytes hay ticket bytes tùy ý để tự tạo success. `AttackAttempt` chỉ chứa **ID** như `cred-kerb-web` hoặc `ticket-service-bob`; engine resolve ID trong registry của `MockADAttacks::standard()`. Nếu ID không tồn tại, artifact không đúng nhãn tổng hợp, owner/use sai, evidence không khớp hoặc precondition không còn, attempt bị từ chối.

Một nhãn `SYNTHETIC-*` tự chèn **không đủ** để trở thành artifact của fixture. Engine giữ issuance snapshot riêng cho credential, ticket và evidence ngay khi tạo `standard()`; mỗi attempt đối chiếu registry public với snapshot đó. Caller không thể thêm ID mới, đổi owner/use/verifier của credential, rebind ticket hay thay nội dung evidence rồi tự tạo finding. Riêng `credential.usable` là live state được phép đổi để mô phỏng revocation. Snapshot này là bất biến của mô hình dữ liệu trong bộ nhớ, không phải chữ ký số hay cơ chế xác thực nguồn cho hệ thống thật.

### 2.2 Scope được kiểm tra trước technique

`EngagementScope` gồm bốn tập: engagement ID, technique, actor và target. Một account tồn tại trong fixture vẫn có thể nằm ngoài phạm vi; ví dụ `outside.example` tồn tại nhưng không thuộc target scope. Engine kiểm tra:

```text
attempt.engagement == scope.id
AND technique ∈ scope.techniques
AND actor       ∈ scope.actors
AND target      ∈ scope.targets
AND actor/target là known identities
AND mọi evidence ID đã đăng ký, hợp lệ và đúng loại
AND mọi precondition riêng của technique
```

Thứ tự này tránh việc probe một target ngoài scope để suy ra cấu hình của nó. Lỗi scope cũng tạo `DetectionEvent` với `TelemetryKind::ScopeEnforcement`, nhưng không tạo `AttackFinding`.

### 2.3 Evidence là điều kiện, không phải trang trí

Mỗi `Evidence` có `id`, `source`, `detail`. Source hợp lệ trong fixture bắt đầu bằng `synthetic-`; ID rỗng, source giả mạo hoặc detail rỗng bị từ chối. Ngoài kiểm tra hình thức, toàn bộ record phải bằng issuance record của fixture; thay `detail` bằng một claim khác cũng làm ID trở thành `UnknownEvidence`. Attempt phải có evidence chung của technique và evidence gắn với credential, ticket, ACL grant hoặc delegation rule được dùng.

Mỗi technique có allowlist evidence type: delegation nhận `EVIDENCE_DELEGATION` và `EVIDENCE_TICKET`; các technique khác chỉ nhận evidence loại tương ứng. Thêm evidence đúng registry nhưng không liên quan vẫn trả `UnrelatedEvidence`. Delegation rule phải gắn `EVIDENCE_DELEGATION`, ACL action gắn `EVIDENCE_ACL`, còn cả hai replication grant của DCSync phải gắn `EVIDENCE_REPLICATION`; không thể rebind một grant/rule sang evidence khác rồi thêm ID đó vào attempt để qua validator.

Các hằng số công khai gồm `EVIDENCE_KERBEROS`, `EVIDENCE_ASREP`, `EVIDENCE_DELEGATION`, `EVIDENCE_TICKET`, `EVIDENCE_ACL`, `EVIDENCE_REPLICATION` và `EVIDENCE_IDENTITY`. Chúng chỉ trỏ tới dữ liệu tổng hợp; không phải cơ chế xác thực nguồn log ngoài đời.

### 2.4 Bốn trạng thái cần nói khác nhau

| Phát biểu | `FindingOutcome`/kết quả | Có chứng minh account compromise? |
|---|---|---|
| Có SPN và synthetic service/AS-REP material | `RoastableMaterial` | **Không**, `NotEstablished` |
| Một candidate khớp verifier tổng hợp | `OfflineDictionaryMatch` | **Không**, vẫn `NotEstablished` |
| Không candidate nào khớp | `WrongSyntheticCandidate` | Không; đây là error, không phải finding |
| Một ACL/delegation/PtH/OPtH action được mô phỏng | Outcome tương ứng | Chỉ `SyntheticStateOnly`, không phải hệ thống thật |

`offline_verifier` chỉ là chuỗi để test so khớp exact. Không có password, salt, hash computation, encryption, key derivation hay mật mã thật trong crate. Một match giả không cung cấp credential mới cho edge kế tiếp.

Tổng quát, hàm xác thực `validate_attempt(a)` chỉ trả về `Ok(())` khi đồng thời thỏa mãn năm mệnh đề liên hợp theo đúng thứ tự ưu tiên:

$$
V(a) \iff \mathrm{InScope}(a) \land \mathrm{KnownIds}(a) \land \mathrm{AllowedEv}(a) \land \mathrm{IssuedMatch}(a) \land P_{\mathrm{tech}}(a)
$$

Dấu vết (state trace) qua các cổng kiểm tra khi chạy `attempt(&a)`:

```text
Gate 1: scope (engagement, technique, actor, target)  ──fail──► OutOfScope + TelemetryKind::ScopeEnforcement
Gate 2: accounts.contains_key(actor & target)         ──fail──► UnknownIdentity
Gate 3: evidence_ids != ∅ & in issued_evidence        ──fail──► MissingEvidence / UnknownEvidence
Gate 4: id ∈ technique.allowed_evidence() & required  ──fail──► UnrelatedEvidence / WrongEvidence
Gate 5: issued_credentials / issued_tickets snapshot  ──fail──► UnknownCredential / UnknownTicket
Gate 6: technique preconditions P_tech(a)             ──fail──► MissingPrecondition
```

Vì Gate 1 chạy trước Gate 2–6, việc thử nhắm vào `outside.example` hay một tên miền không thuộc `EngagementScope` sẽ bị chặn trước khi đọc bất kỳ SPN, cờ pre-auth hay ACL grant nào của mục tiêu.

---

## 3. Kerberoasting: service ticket và offline hypothesis

### 3.1 Cơ chế cần hiểu

Trong Kerberos, service principal name (SPN) liên kết một service instance với service account. Client có TGT có thể yêu cầu service ticket cho SPN. Ở mức khái niệm, một phần service ticket được bảo vệ bằng key liên quan tới service account; nếu secret gốc yếu, dữ liệu ticket có thể trở thành vật liệu cho thử nghiệm offline. Hoạt động này thường được gọi là **Kerberoasting**.

Điều đó không có nghĩa mọi SPN đều dễ bị chiếm. Secret dài ngẫu nhiên, managed service account, cấu hình mật mã hiện đại, đặc quyền tối thiểu và monitoring làm thay đổi hoàn toàn rủi ro. Chương không triển khai thuật toán bẻ khóa hay cấu trúc ticket thật.

Trong mô hình:

- target phải là `ServiceAccount`, có SPN dạng `service/instance` không rỗng, không whitespace hay `/` thừa, và `service_ticket_available=true`;
- `SyntheticCredential.intended_use` phải là `ServiceTicketVerifier`;
- credential phải thuộc đúng target, chưa revoke và có `artifact == SYNTHETIC-NOT-A-REAL-HASH`;
- attempt phải có `EVIDENCE_KERBEROS`;
- dictionary rỗng chỉ trả `RoastableMaterial`;
- dictionary có `SYNTHETIC-CANDIDATE-WEB` trả `OfflineDictionaryMatch` cho fixture `svc-web@lab.example`;
- dictionary chỉ chứa candidate sai trả `WrongSyntheticCandidate`.

Service ticket không phải TGT, và Kerberoasting không phải AS-REP roasting. PA-TGS-REQ trong trao đổi TGS chứa AP-REQ với TGT và authenticator; không được gọi phần đó là AS-REP.

### 3.2 Detection, remediation và retest

- **Detection:** trên lab có audit Kerberos, gom event 4769 theo account/client/SPN/encryption type và tìm chuỗi request bất thường so với baseline. Một 4769 là hoạt động bình thường; không đủ kết luận roasting hay account compromise. Event 4769 trong crate chỉ là `synthetic_event_id` minh họa.
- **Remediation:** chuyển sang gMSA/secret dài theo chính sách, ưu tiên AES, bỏ SPN/account stale, giảm quyền service account. Trong mock, `apply_remediation(Kerberoasting)` tắt `service_ticket_available` và revoke verifier tương ứng.
- **Retest:** chạy lại **cùng** `AttackAttempt`; phải nhận `MissingPrecondition` trước offline dictionary check, không phải đổi candidate cho tới khi test xanh.

---

## 4. AS-REP roasting: pre-authentication là ranh giới

Kerberos pre-authentication yêu cầu client chứng minh biết credential trước khi nhận phản hồi cấp TGT. Nếu account được cấu hình không bắt buộc pre-authentication, phản hồi có thể chứa vật liệu cho thử nghiệm offline; đây là ý tưởng của **AS-REP roasting**.

Precondition trong mock rất cố ý:

1. target là `User`;
2. `preauthentication_required=false`;
3. credential giả có `CredentialUse::AsRepVerifier`, đúng owner và evidence AS-REP;
4. chỉ sau đó mới đến bước dictionary.

Fixture dùng `legacy@lab.example`. Bật pre-authentication cho account này làm attempt thất bại ngay cả khi dictionary có candidate đúng. Ngược lại, tắt pre-authentication không bảo đảm dictionary match: candidate sai vẫn trả `WrongSyntheticCandidate`.

- **Detection:** theo dõi thay đổi account policy và chuỗi AS-REQ/AS-REP bất thường trên lab; event 4768 có thể hỗ trợ phân tích TGT request nhưng cần ngữ cảnh. Không có telemetry nào được crate gửi tới Windows.
- **Remediation:** bật lại pre-authentication, xóa ngoại lệ legacy không còn lý do, review account tương tự. Mock đặt `preauthentication_required=true` và revoke AS-REP verifier.
- **Retest:** attempt cũ phải fail vì precondition, không phải chỉ vì wrong candidate.

### 4.1 Dấu vết trạng thái (State Trace): Kerberoasting và AS-REP Roasting

Bảng dưới đây đối chiếu trực tiếp ba kết quả của nhánh roasting trên `svc-web@lab.example` khi `service_ticket_available = true` và `cred-kerb-web` khớp `issued_credentials`:

```text
Trường hợp A: dictionary = []
  validate_attempt ──► Ok
  record(ServiceTicket, Observed)
  └──► Ok(AttackFinding { outcome: RoastableMaterial, compromise: NotEstablished, detection: [1 event] })

Trường hợp B: dictionary = ["SYNTHETIC-CANDIDATE-WRONG"]
  validate_attempt ──► Ok
  record(ServiceTicket, Observed)
  check offline_verifier != "SYNTHETIC-CANDIDATE-WRONG"
  record(OfflineDictionary, Rejected)
  └──► Err(AttackError::WrongSyntheticCandidate)   // không có AttackFinding

Trường hợp C: dictionary = ["SYNTHETIC-CANDIDATE-WEB"]
  validate_attempt ──► Ok
  record(ServiceTicket, Observed)
  record(OfflineDictionary, Matched)
  └──► Ok(AttackFinding { outcome: OfflineDictionaryMatch, compromise: NotEstablished, detection: [2 events] })
```

Điểm mấu chốt trong quy trình OSCP là **cổng tắt trước bước từ điển**: ngay khi `apply_remediation(AsRepRoasting)` đặt `preauthentication_required = true` cho `legacy@lab.example`, dù caller truyền `dictionary = ["SYNTHETIC-CANDIDATE-LEGACY"]`, engine dừng ngay tại Gate 6 với `Err(AttackError::MissingPrecondition)` và không bao giờ chạy tới phép so sánh từ điển.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng kiến thức về ranh giới Scope, Issuance Snapshot và Roasting qua ba tình huống sau:

1. Một học viên chạy `Kerberoasting` trên `svc-web@lab.example` với `dictionary = ["SYNTHETIC-CANDIDATE-WEB"]` và nhận về `FindingOutcome::OfflineDictionaryMatch`. Học viên kết luận *"đã chiếm được `svc-web@lab.example`, có thể tự suy ra hash để chạy Pass-the-Hash bước kế tiếp"*. Kết luận này sai ở đâu theo mô hình `MockADAttacks` và giao thức Kerberos?
2. Giả sử caller chèn trực tiếp một `SyntheticCredential` mới tên `"cred-caller"` (có `artifact = SYNTHETIC_HASH`, `evidence_id = EVIDENCE_KERBEROS`) vào `lab.credentials` rồi gọi `attempt`. Tại sao validator vẫn từ chối bằng `UnknownCredential("cred-caller")`? Và nếu caller đổi `offline_verifier` của `"cred-kerb-web"` thay vì chèn mới thì chuyện gì xảy ra?
3. Trong trao đổi TGS của Kerberos, thành phần `PA-TGS-REQ` chứa cấu trúc gì? Tại sao khi phân tích luồng Kerberoasting và AS-REP roasting ta không được gọi phần dữ liệu trong `PA-TGS-REQ` là `AS-REP`, và thứ tự kiểm tra `scope` trước `technique` bảo vệ điều gì?

- **Phân tích**:
  1. `OfflineDictionaryMatch` chỉ chứng minh một chuỗi giả khớp `offline_verifier` trong fixture; `finding.compromise` vẫn là `CompromiseStatus::NotEstablished` và `synthetic_secret` là `None`. Trên hệ thống thật lẫn trong `ch108`, từ điển khớp offline chưa chứng minh tài khoản chưa bị vô hiệu hoá, bị giới hạn logon, đòi MFA hay dùng khóa tách biệt; trong `compose_path`, bước PtH tiếp theo bắt buộc phải có `cred-pth-web` độc lập.
  2. Engine giữ bản chụp phát hành riêng tư (`issued_credentials`) ngay trong `MockADAttacks::standard()`. Hàm `registered_credential` đối chiếu mọi trường bất biến (`id`, `account`, `intended_use`, `artifact`, `offline_verifier`, `evidence_id`) của bản ghi trong `self.credentials` với `self.issued_credentials` — chỉ riêng cờ `usable` được phép chuyển sang `false` khi remediation thu hồi. Chèn khóa mới không có trong `issued_credentials` hay sửa `offline_verifier` của khóa có sẵn đều trả `Err(AttackError::UnknownCredential(..))`.
  3. Theo RFC 4120, `PA-TGS-REQ` trong `TGS-REQ` chứa **`AP-REQ`** (bao gồm TGT và authenticator), tuyệt đối không phải `AS-REP`. Kiểm tra `EngagementScope` ở Gate 1 trước mọi precondition đảm bảo caller không thể thăm dò SPN, trạng thái `preauthentication_required` hay grant ACL của đối tượng nằm ngoài phạm vi (như `outside.example`) thông qua thông báo lỗi kỹ thuật.
</details>

---

## 5. Delegation: ủy quyền không phải “đi đâu cũng được”

### 5.1 Ba loại delegation

| Loại | Ý nghĩa khái niệm | Điều mock kiểm tra |
|---|---|---|
| **Unconstrained delegation** | Hệ thống được cấu hình ở mức rộng có thể giữ material phục vụ ủy quyền của identity kết nối tới nó | Rule thuộc principal, TGT tổng hợp của client khác, realm và service `krbtgt/lab.example` |
| **Constrained delegation** | Principal chỉ được ủy quyền tới tập service/resource được liệt kê; các cơ chế S4U liên quan cần hiểu theo cấu hình thật | Rule + service ticket gắn principal + `allowed_targets` chứa target |
| **Resource-based constrained delegation (RBCD)** | Rule nằm trên **resource/target** cho phép principal được ủy quyền tới resource đó | `rule.resource == attempt.target`, principal khớp và service ticket đúng binding |

Với RBCD, chiều rất quan trọng: không phải principal tự khai báo “tôi được đi tới mọi resource”; resource chứa rule cho phép principal. Một rule giống hệt nhau đặt trên `ws01.lab.example` không cấp quyền tới `server01.lab.example`.

`SyntheticTicket` có `id`, `kind`, `realm`, `client`, `service`, `label` và `evidence_id`. Không có bytes ticket, session key hay mã hóa. Ngoài binding với issuance snapshot, validator từ chối label không bắt đầu `SYNTHETIC-TICKET-`, client trùng actor, realm khác `LAB.EXAMPLE`, TGT/service kind sai và service binding sai.

Fixture `svc-front@lab.example` có ba rule riêng để test độc lập. Constrained allowlist chỉ chứa `server01.lab.example`, nên attempt tới `ws01.lab.example` bị từ chối dù có cùng ticket và evidence.

Dấu vết kiểm tra chiều và binding trong `validate_delegation`:

```text
Unconstrained (svc-front -> server01):
  rule.kind == Unconstrained && rule.resource == None && allowed_targets.is_empty()
  ticket-tgt-bob: kind == Tgt && service == "krbtgt/lab.example" && client ("bob") != actor
  ──► Ok(DelegationApproved)

Constrained (svc-front -> ws01):
  rule.kind == Constrained && rule.allowed_targets == {"server01.lab.example"}
  allowed_targets.contains("ws01.lab.example") == false
  ──► Err(MissingPrecondition: "target không nằm trong constrained allowlist")

RBCD (svc-front -> server01):
  rule.kind == ResourceBasedConstrained && rule.resource == Some("server01.lab.example")
  ticket-service-bob: kind == Service && service == "svc-front@lab.example"
  ──► Ok(DelegationApproved)
```

### 5.2 Giới hạn mô hình

Crate không triển khai S4U2Self/S4U2Proxy, KDC, ticket forwarding, protected user policy hay cách Windows lưu ticket. Nó không mô phỏng mọi điều kiện cấu hình delegation của hệ thống thật. Thành công chỉ nói rằng **rule giả và ticket giả thỏa validator**.

### 5.3 Detection, remediation và retest

- **Unconstrained:** review Kerberos ticket/logon và delegation configuration; loại bỏ rule rộng, áp dụng tiering và policy chống delegation phù hợp trong lab. Retest cùng TGT giả phải fail khi rule bị xóa.
- **Constrained:** correlate 4769 với principal/resource và review allowlist. Thu nhỏ/xóa allowed target và protocol transition không cần thiết. Retest target cũ phải fail nếu không còn rule/allowlist.
- **RBCD:** theo dõi thay đổi security descriptor trên resource cùng Kerberos telemetry; event thay đổi directory như 5136 chỉ xuất hiện khi audit phù hợp. Gỡ principal khỏi rule trên resource, review ai có quyền sửa resource ACL. Retest phải chứng minh target không còn chấp nhận principal.

`remediate_and_retest` trước tiên chạy baseline `attempt` và chỉ áp dụng control nếu baseline thành công. Sau đó nó chỉ coi `MissingPrecondition` là retest thành công. Nếu baseline fail vì sai scope, thiếu evidence/credential hay precondition vốn đã không tồn tại, hàm trả lỗi ngay và không thay đổi control; không được biến lỗi đầu vào thành bằng chứng remediation hiệu quả.

---

## 6. ACL abuse actions và giao dịch rollback

### 6.1 Bốn action, bốn hiệu ứng khác nhau

| Right/action | Ý nghĩa cần nhận diện | Mutation giả trong `AclState` |
|---|---|---|
| `GenericAll` | Quyền kiểm soát rộng trên object; phải xem effective ACL và ngữ cảnh object | Thêm target vào `controlled_objects` |
| `WriteDacl` | Có thể thay đổi DACL; không tự động đồng nghĩa mọi quyền trước khi có mutation | Thêm grant `GenericAll` giả cho actor |
| `WriteOwner` | Có thể thay owner; ownership có thể dẫn tới thay đổi kiểm soát nhưng không phải kết quả tức thời ngoài mô hình | Đổi `owners[target]` thành actor |
| `ForceChangePassword` | Quyền reset secret của account trong phạm vi object; không chứng minh biết secret cũ | Thêm synthetic reset marker |

Ngoài bốn action trên, `AclRight` còn có hai replication rights cho DCSync. Engine yêu cầu exact tuple `(actor, target, right)` trong `grants`; có `WriteOwner` không suy ra `WriteDacl`, có grant trên object A không suy ra grant trên object B. `ForceChangePassword` chỉ nhận target `User`, `ServiceAccount` hoặc `Computer`; domain root không phải account có password để reset dù caller tự thêm exact grant. Effective group, deny ACE và inheritance của Windows thật nằm ngoài subset này; chương 107 đã giải thích `Unknown` khi dữ liệu chưa đủ.

### 6.2 Mutation phải có before/after và cleanup

Mỗi ACL success đi qua giao dịch trong bộ nhớ:

```text
validate scope/evidence/exact grant
        │
        ▼
clone before ──► mutate state ──► clone after
        │                              │
        └────── restore before ◄───────┘
                       │
                       ▼
       AclMutation.rolled_back = true
       CleanupRecord.restored = true
       AttackFinding(AclActionRolledBack)
```

`AclMutation` giữ toàn bộ `before` và `after`; vì vậy test không chỉ tin một cờ tự khai báo. Test kiểm tra `before != after`, mutation đúng loại, `rolled_back`, `CleanupRecord`, rồi so `lab.acl == before` về grants, owners, controlled objects và reset markers. Nếu thiếu exact grant, không có mutation hay cleanup record giả được tạo.

Nếu target đã ở đúng trạng thái đích — ví dụ đã có controlled marker, owner đã là actor hoặc grant kết quả đã tồn tại — thì `before == after`. Engine trả `AttackError::NoStateChange`, ghi rejection telemetry và **không** tạo `AclMutation`, `CleanupRecord` hay finding `AclActionRolledBack`. Một no-op không được phép giả vờ là thay đổi đã được rollback.

So sánh hai dấu vết giao dịch trên `bob@lab.example`:

```text
Kịch bản 1 — WriteDacl hợp lệ (helpdesk -> bob, chưa có GenericAll của helpdesk):
  before.grants.len() = 6
  mutate: chèn AclGrant(helpdesk, bob, GenericAll) ──► after.grants.len() = 7 (before != after)
  record(DirectoryMutation, Observed)
  push AclMutation { id: "SYNTHETIC-ACL-001", rolled_back: false }
  self.acl = before                                  ──► lab.acl.grants.len() = 6
  mutation.rolled_back = true; push CleanupRecord { restored: true }
  record(DirectoryMutation, RolledBack)
  ──► Ok(AclActionRolledBack)

Kịch bản 2 — No-op (helpdesk đã sở hữu sẵn grant kết quả hoặc đã là owner):
  before == after
  record(DirectoryMutation, Rejected)
  ──► Err(AttackError::NoStateChange)                ──► mutations = [], cleanup = []
```

Rollback tự động là quy ước của lab để mỗi bài test độc lập. Nó không phải lời hứa rằng một thay đổi directory thật có thể hoàn nguyên an toàn mà không điều tra phiên, replication và hệ quả phụ.

### 6.3 Detection, remediation và retest

- **Detection:** trên object lab được chọn, cấu hình SACL rồi correlate thay đổi owner/DACL/reset với principal, nguồn và change ticket. Event 5136/4670/4724 có thể liên quan tùy action và cấu hình; không phải event nào cũng tự xuất hiện. Crate dùng 5136 cho ba action control/DACL/owner và 4724 cho reset như metadata giả.
- **Remediation:** gỡ exact ACE không cần thiết, khôi phục DACL/owner theo change record, giới hạn delegated administration. Với reset, xử lý secret/phiên trong lab theo quy trình thay vì chỉ xóa log.
- **Retest:** chạy cùng actor/target/right; phải nhận missing precondition. So snapshot trước/sau cleanup và xác nhận không còn marker hay grant phát sinh. Không xóa edge khỏi graph để giả vờ directory đã được sửa.

---

## 7. DCSync: hai replication rights, không có replication RPC

DCSync là tên gọi cho cách lợi dụng quyền replication trên domain object để yêu cầu dữ liệu directory nhạy cảm thông qua cơ chế replication. Về mô hình quyền trong chương này, actor cần **đồng thời**:

- `ReplicationGetChanges`;
- `ReplicationGetChangesAll`;
- cả hai trên cùng target là domain root `lab.example`, có evidence replication.

Chỉ có một quyền, có quyền trên user thay vì domain, hoặc có hai grant cho hai actor khác nhau đều không đủ. Engine không suy ra quyền từ tên “admin”, group name hay adjacency.

Success trả `AttackFinding.synthetic_secret = Some("SYNTHETIC-NOT-A-REAL-HASH")`. Đây là một string literal rõ ràng vô dụng, không phải NT hash, Kerberos key hay credential của bất kỳ account nào. Crate không có DRSUAPI, RPC, serialization replication, SMB hay network I/O.

- **Detection:** audit replication access trên domain/DC trong lab, theo principal và nguồn được phê duyệt. 4662 có thể hữu ích khi SACL và object access audit được cấu hình đúng; cần theo dõi replication rights/GUID chứ không chỉ đếm event. Một event tổng hợp trong `DetectionEvent` không chứng minh telemetry thật đã bật.
- **Remediation:** gỡ một hoặc cả hai replication right không cần thiết trên domain root, review group/trust/delegation làm quyền hiệu lực thay đổi. Trong mock, remediation gỡ cả hai quyền khỏi fixture.
- **Retest:** hai test độc lập lần lượt bỏ từng right đều phải fail và không có secret output. Sau remediation, cùng attempt phải nhận `MissingPrecondition`.

---

## 8. PtH và OPtH: state transition, không phải credential tooling

### 8.1 Khái niệm

**Pass-the-Hash (PtH)** là khái niệm dùng dữ liệu hash trong xác thực thay vì password plaintext ở những giao thức/cấu hình chấp nhận cơ chế tương ứng. **Overpass-the-Hash (OPtH)** mô tả dùng material đó để có trạng thái Kerberos/TGT thay vì chỉ xác thực NTLM. Tên gọi không được làm ta quên rằng hệ thống thật còn phụ thuộc giao thức, policy, hardening và credential protection.

Trong crate:

- cả hai yêu cầu `SyntheticCredential` có `CredentialUse::NtHashLabel`, đúng actor, chưa revoke, artifact tổng hợp và `EVIDENCE_IDENTITY`;
- target phải là `Computer` hoặc `ServiceAccount`;
- PtH tạo `IdentityStateTransition` từ `SYNTHETIC-UNAUTHENTICATED` tới actor trên resource, `ticket=None`;
- OPtH tạo transition tương tự nhưng kèm `SyntheticTicketKind::Tgt` có label `SYNTHETIC-TICKET-OPTH`;
- cả hai đều có `CompromiseStatus::SyntheticStateOnly`.

Mỗi success tạo session key từ logical sequence của detection event vừa ghi, không chỉ từ actor. Vì vậy PtH/OPtH lặp cùng actor hoặc chuyển giữa nhiều resource không ghi đè transition cũ; `sessions()` giữ đủ audit state theo thứ tự tất định.

Không có LSASS access, credential dumping, process injection, token manipulation, logon API hay Kerberos request thật. OPtH không tạo ticket dùng được và cũng không chứng minh đã chiếm resource thật.

### 8.2 Detection, remediation và retest

- **PtH detection:** trên lab, correlate logon event như 4624 với logon type, account, source, process và baseline; xem NTLM telemetry nơi có sẵn. Không có một event ID đơn lẻ nào tự chứng minh PtH.
- **OPtH detection:** correlate TGT/TGS events như 4768/4769 với logon và cùng identity/source. Sự thay đổi từ NTLM sang Kerberos là manh mối cần ngữ cảnh, không phải verdict độc lập.
- **Remediation:** revoke material trong fixture, áp dụng credential hygiene, tiering, least privilege, giảm reuse và bảo vệ service account theo chính sách lab. Ngoài mock, credential protection và rotate sau khi có bằng chứng lộ phải theo quy trình ủy quyền.
- **Retest:** credential trở thành `usable=false`; cùng attempt fail và `sessions` không có transition mới. PtH và OPtH dùng cùng loại credential giả nên control revoke ảnh hưởng cả hai, nhưng mỗi retest vẫn chạy riêng.

### 8.3 Dấu vết trạng thái phiên theo thứ tự logic

Khi chạy nối tiếp `PassTheHash` (tới `server01`), `OverPassTheHash` (tới `server01`) và `OverPassTheHash` (tới `ws01`) cùng actor `svc-web@lab.example`, bảng `sessions()` bảo toàn đủ ba chuyển đổi nhờ khóa đánh số bằng `self.events.len()`:

```text
events.len() sau record(1) = 1 ──► key "SYNTHETIC-SESSION-001" -> server01 (ticket: None)
events.len() sau record(2) = 2 ──► key "SYNTHETIC-SESSION-002" -> server01 (ticket: Some(Tgt "SYNTHETIC-TICKET-OPTH"))
events.len() sau record(3) = 3 ──► key "SYNTHETIC-SESSION-003" -> ws01     (ticket: Some(Tgt "SYNTHETIC-TICKET-OPTH"))
```

Nhờ tách khóa phiên khỏi chuỗi `actor`, hệ thống không bao giờ ghi đè dấu vết kiểm toán của bước trước bằng bước sau và giữ nguyên thứ tự tất định trên `BTreeMap`.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Kiểm tra khả năng phân tích Delegation, ACL Transaction, DCSync và PtH/OPtH qua ba câu hỏi sau:

1. Một rule `ResourceBasedConstrained` có `principal = "svc-front@lab.example"`, `resource = Some("ws01.lab.example")`, `evidence_id = EVIDENCE_ACL`. Nếu caller gửi attempt `ResourceBasedConstrainedDelegation` từ `svc-front@lab.example` tới `server01.lab.example`, kèm `EVIDENCE_DELEGATION`, `EVIDENCE_TICKET` và `EVIDENCE_ACL`, engine trả về lỗi nào đầu tiên, và vì sao ngay cả khi sửa `evidence_id` về `EVIDENCE_DELEGATION` attempt vẫn thất bại?
2. Trước khi chạy `WriteOwner` từ `helpdesk@lab.example` lên `bob@lab.example`, `lab.acl.owners["bob@lab.example"]` đã là `"helpdesk@lab.example"`. Giao dịch sẽ sinh ra bao nhiêu `AclMutation` và `CleanupRecord`? Ngoài ra, nếu thêm grant `ForceChangePassword` cho `helpdesk@lab.example` trên domain root `lab.example`, tại sao engine vẫn từ chối?
3. Trong một bài kiểm tra DCSync, tài khoản `svc-backup@lab.example` thuộc nhóm tên `"Backup-Admins"` và đã được cấp `ReplicationGetChanges` trên `lab.example`, cộng thêm `ReplicationGetChangesAll` trên `bob@lab.example`. Vì sao `MockADAttacks` vẫn báo `MissingPrecondition`, và sau khi `apply_remediation(DcSync)` chạy xong, điều gì thay đổi trong `lab.acl.grants`?

- **Phân tích**:
  1. Engine bắt lỗi `AttackError::UnrelatedEvidence("ev-acl")` ngay ở Gate 4 (`allowed_evidence()` của delegation chỉ nhận `ev-delegation` và `ev-ticket`). Nếu bỏ `ev-acl` đi thì `validate_delegation` phát hiện `rule.evidence_id != EVIDENCE_DELEGATION` nên trả `WrongEvidence { expected: "ev-delegation" }`. Và ngay cả khi khôi phục `rule.evidence_id = EVIDENCE_DELEGATION`, rule đặt trên `ws01.lab.example` không cấp quyền RBCD cho `server01.lab.example` (`rule.resource != Some(attempt.target)`), nên tiếp tục fail ở kiểm tra chiều RBCD.
  2. Vì `owners["bob@lab.example"]` đã mang giá trị `"helpdesk@lab.example"`, phép chèn vào `BTreeMap` tạo `after == before`. Engine đi vào nhánh no-op, ghi telemetry `Rejected`, trả `Err(AttackError::NoStateChange)` và **tạo 0 `AclMutation`, 0 `CleanupRecord`**. Với `ForceChangePassword` trên `lab.example`, `validate_acl` ép target phải thuộc `User | ServiceAccount | Computer`; một `AccountKind::Domain` không phải đối tượng có mật khẩu người dùng/máy để reset.
  3. Tên nhóm không bao giờ suy ra quyền trong `MockADAttacks`; DCSync bắt buộc **đồng thời** cả `ReplicationGetChanges` và `ReplicationGetChangesAll` gắn trên **cùng một target là domain root** (`AccountKind::Domain`, tức `lab.example`) và đều mang `EVIDENCE_REPLICATION`. Có quyền `ReplicationGetChangesAll` trên user `bob@lab.example` là vô nghĩa. Khi `apply_remediation(DcSync)` chạy, nó giữ lại toàn bộ grant khác và xóa cả hai replication rights khỏi `lab.acl.grants`.
</details>

---

## 9. Attack-path composition: nối điều kiện, không nối mũi tên

### 9.1 Precondition của một edge và của cả path

Với edge `e`, gọi `P(e)` là toàn bộ scope, evidence và technique preconditions. Một path hợp lệ cần:

1. attempt không rỗng và không quá 8 edge;
2. actor của edge đầu là `start`;
3. target edge trước bằng actor edge sau;
4. không lặp identity, nên cycle bị từ chối;
5. mỗi edge có evidence đã đăng ký;
6. `P(e)` đúng khi engine gọi `attempt` cho edge đó;
7. target cuối bằng goal.

```text
analyst@lab.example
  │  Kerberoasting + dictionary match giả
  │  evidence: ev-kerberos
  ▼
svc-web@lab.example
  │  PtH với cred-pth-web đã đăng ký riêng
  │  evidence: ev-identity
  ▼
server01.lab.example
```

Hai edge trên nối được trong fixture vì cả hai attempt độc lập đều hợp lệ. **Không** có suy diễn “roasting match nên tự có `cred-pth-web`”. Nếu xóa credential này, `compose_path` dừng ở step 2 với `PathFailed`, dù hai node vẫn kề nhau trên hình.

Một path không được dùng output roast làm input credential thật. Đây là điểm khác với nhiều graph chỉ vẽ quan hệ tiềm năng: `ComposedPath` chứa các `AttackFinding` đã qua engine, không chứa chuỗi tên node tự tuyên bố thành công.

Về mặt hình thức, điều kiện tồn tại đường đi từ $s$ tới $g$ qua dãy cạnh $[e_1, \dots, e_k]$ được viết như sau:

$$
\mathrm{ValidPath}(s, g, [e_1,\dots,e_k]) \iff 1 \le k \le 8 \;\land\; \mathrm{actor}(e_1)=s \;\land\; \mathrm{target}(e_k)=g \;\land\; \forall i,\; \big(\mathrm{target}(e_i)=\mathrm{actor}(e_{i+1}) \land \text{phi chu trình} \land V(e_i)\big)
$$

Dấu vết thực thi của `compose_path` trên ba tình huống kiểm thử chuẩn:

```text
1. Hợp lệ (analyst -> svc-web -> server01):
   step 1: Kerberoasting + SYN-CANDIDATE-WEB ──► OfflineDictionaryMatch (compromise=NotEstablished)
   step 2: PassTheHash   + cred-pth-web      ──► IdentityStateChanged   (SYNTHETIC-SESSION-001)
   └──► Ok(ComposedPath { start: analyst, goal: server01, findings: 2 })

2. Thiếu precondition ở bước 2 (xóa "cred-pth-web" khỏi lab.credentials):
   step 1 chạy Ok, step 2 gọi attempt ──► Err(UnknownCredential("cred-pth-web"))
   └──► Err(AttackError::PathFailed { step: 2, error: UnknownCredential(..) })

3. Chu trình (analyst -> svc-web -> analyst):
   step 1 chạy Ok, visited = {analyst, svc-web}
   step 2 kiểm tra !visited.insert("analyst") TRƯỚC khi gọi attempt
   └──► Err(AttackError::PathCycle { step: 2, identity: "analyst@lab.example" })  // sessions() vẫn rỗng
```

### 9.2 Lỗi không được gộp thành “không có path”

| Lỗi | Ý nghĩa |
|---|---|
| `EmptyPath` | Không có attempt để kiểm tra |
| `PathTooLong` | Vượt boundary 8 step |
| `PathDisconnected` | Actor/target không liên tiếp |
| `PathCycle` | Edge quay lại identity đã thăm; bị chặn trước khi execute edge đó |
| `PathFailed { step, error }` | Đúng hình nhưng scope/evidence/precondition của một edge không đạt |
| `GoalMismatch` | Chuỗi thực thi xong nhưng không tới goal yêu cầu |

`ComposedPath::validate()` kiểm tra lại tính liên tiếp, evidence, chu trình và độ dài của kết quả công khai. Nó không thay thế `MockADAttacks::compose_path`, vì chỉ engine mới có state để retest preconditions.

### 9.3 Detection/remediation cho cả path

Không chỉ chặn edge cuối. Liệt kê telemetry và control theo từng step, chọn remediation phá precondition thực tế với ít tác động nghiệp vụ nhất, rồi chạy lại toàn path. Nếu một edge chuyển thành `Unknown` do thiếu dữ liệu thì không được gọi là an toàn; phải bổ sung evidence. `DetectionEvent` của mỗi finding giữ logical `sequence` tất định để tái lập thứ tự mà không phụ thuộc wall clock.

---

## 10. Typed telemetry và ma trận phòng thủ

### 10.1 Telemetry là dữ liệu có cấu trúc

Mỗi `DetectionEvent` có:

- `sequence: u64` tăng từ 1, không đọc đồng hồ;
- `kind: TelemetryKind` như `ServiceTicket`, `Delegation`, `DirectoryMutation`, `Replication`, `IdentityLogon`;
- `technique`, `actor`, `target`, `outcome`, `detail`;
- `evidence: Vec<Evidence>`;
- `synthetic_event_id` để liên hệ với bài học Windows auditing.

Wrong candidate có một event quan sát material và một event `OfflineDictionary/Rejected`. ACL success có event quan sát và event `RolledBack`. Mọi success đều kèm ít nhất một detection event và một `Remediation` không rỗng. Engine ghi cả rejection để test không biến im lặng thành success.

### 10.2 Ma trận từng kỹ thuật

Các event dưới đây là **gợi ý detection cho lab được cấu hình phù hợp**, không phải lời bảo đảm hệ thống mặc định luôn log. Cột retest mô tả điều kiện đo lại, không phải lệnh vận hành.

| Kỹ thuật | Detection cần correlate | Remediation cụ thể | Retest bắt buộc |
|---|---|---|---|
| Kerberoasting | 4769 theo account/source/SPN/etype và chuỗi bất thường | gMSA/secret dài, AES, gỡ SPN stale, giảm privilege | `service_ticket_available=false`; cùng attempt fail trước offline check |
| AS-REP roasting | thay đổi pre-auth policy + 4768/AS exchange theo ngữ cảnh | bật pre-authentication, xóa ngoại lệ legacy | account bắt pre-auth; attempt cũ là `MissingPrecondition` |
| Unconstrained delegation | ticket/logon theo principal + delegation configuration | gỡ rule rộng, tiering và chính sách chống delegation phù hợp | rule biến mất; TGT giả không tạo finding |
| Constrained delegation | 4769 principal/resource + thay đổi allowlist | thu nhỏ/xóa `allowed_targets`, review protocol transition | target cũ ngoài allowlist/rule và bị từ chối |
| RBCD | thay đổi security descriptor resource + Kerberos telemetry | gỡ principal trên resource, review quyền sửa resource ACL | `rule.resource` không còn cho phép actor/target |
| GenericAll | directory/owner/access events theo SACL và change ticket | gỡ ACE GenericAll, khôi phục quyền hợp lệ | exact grant biến mất; không controlled marker sau rollback |
| WriteDacl | 5136/ACL change có audit + principal/change ticket | gỡ WriteDacl và ACE phát sinh, review DACL | grant cũ fail; grant set sau cleanup bằng before |
| WriteOwner | owner/ACL change như 5136/4670 khi được log | gỡ WriteOwner, khôi phục owner theo change record | owner bằng baseline và attempt cũ fail |
| ForceChangePassword | reset events như 4724 + account/session context | gỡ reset right, xử lý secret/phiên lab theo quy trình | grant biến mất; reset marker không tồn tại sau cleanup |
| DCSync | 4662/replication access với SACL, principal và DC baseline | gỡ replication right không cần thiết trên domain root | bỏ từng right đều fail; không secret output |
| PtH | 4624/logon type/NTLM/account/source theo baseline | revoke material, tiering, least privilege, credential protection | credential unusable; không session transition mới |
| OPtH | 4768/4769 + logon cùng identity/source | revoke material, credential hygiene và protect service account | credential unusable; không TGT label/session mới |

### 10.3 Không tối ưu alert bằng cách bỏ ngữ cảnh

Detection tốt không phải “có 4769 là tấn công”. Cần baseline dịch vụ, giờ/nguồn được phép, change ticket, account sensitivity và chuỗi hành vi. Ngược lại, không có event cũng không chứng minh không có hành vi nếu audit chưa bật. `TelemetryKind` giúp rule không phải parse chuỗi tự do, nhưng không thay thế dữ liệu thu thập đầy đủ.

`Remediation` trong crate là mô tả actions/retest và thay đổi fixture tương ứng. Nó không phát PowerShell, không sửa AD, không rotate password thật và không tự xác nhận hệ quả ngoài mock.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy tự đánh giá hiểu biết về Attack-Path Composition, Typed Telemetry và Detection Engineering qua ba câu hỏi:

1. Trong `MockADAttacks::compose_path`, tại sao kiểm tra `PathDisconnected` và `visited.insert(attempt.target)` **phải nằm trước** lời gọi `self.attempt(attempt)`? Điều gì xảy ra với `lab.sessions()` hoặc `lab.events()` nếu ta đẩy hai kiểm tra đó xuống sau `self.attempt(attempt)` trong kịch bản chu trình `analyst -> svc-web -> analyst`?
2. Một kỹ sư chỉ giữ `ComposedPath` do bên ngoài dựng sẵn và gọi `path.validate() == true`, sau đó báo cáo rằng đường tấn công từ `analyst` tới `server01` chắc chắn tồn tại trên hạ tầng hiện tại. Vì sao `ComposedPath::validate()` **không thể thay thế** `MockADAttacks::compose_path`?
3. Trên hệ thống SIEM, một rule cảnh báo được viết đơn giản là *"bất kỳ Event ID 4769 hoặc 4662 nào xuất hiện là báo động Kerberoasting/DCSync mức Critical"*. Theo mục 10.2–10.3, rule này mắc hai lỗ hổng vận hành nào (cả ở chiều dương tính giả lẫn âm tính giả)?

- **Phân tích**:
  1. Nếu đặt kiểm tra chu trình sau `self.attempt(attempt)`, cạnh quay lại `analyst@lab.example` ở step 2 vẫn kịp thực thi side-effect (như ghi `DetectionEvent` hoặc chèn một `IdentityStateTransition` vào `self.sessions`) rồi mới bị hủy ở cuối vòng lặp — để lại trạng thái ô nhiễm. Đặt `!visited.insert(...)` trước `self.attempt` bảo đảm toàn bộ `sessions()` giữ nguyên trạng thái sạch trước bước vi phạm.
  2. `ComposedPath::validate()` là hàm thuần trên dữ liệu công khai: nó chỉ kiểm tra `findings` không rỗng, độ dài không vượt quá 8, đầu–cuối nối tiếp nhau, không lặp đỉnh và mỗi finding có mảng `evidence` khác rỗng. Nó **không có quyền truy cập vào trạng thái sống** (`accounts`, `credentials`, `acl`, `delegations`, `issued_*`) để kiểm chứng từng precondition hay phát hiện bằng chứng đã bị chỉnh sửa sau thời điểm ghi nhận.
  3. Ở chiều dương tính giả, `4769` xảy ra liên tục khi người dùng yêu cầu service ticket hợp lệ còn `4662` có thể phát sinh từ các dịch vụ đồng bộ hợp pháp; thiếu baseline theo service account, encryption type (ví dụ RC4 lịch sử so với AES), nguồn IP và cửa sổ thời gian sẽ gây bão cảnh báo. Ở chiều âm tính giả, nếu SACL trên object chưa cấu hình hoặc audit policy AD DS chưa bật, hành vi truy vấn thực tế sẽ sinh **0 event** — sự im lặng của log không chứng minh hệ thống an toàn.
</details>

---

## 11. Đối chiếu Kiến trúc, Rust 2024 & Crate thực hành

### 11.1 Đối chiếu Liên Ngôn ngữ & Kiến trúc

Khi mô hình hóa đồ thị tấn công Active Directory kèm kiểm chứng điều kiện tiên quyết và biên bản phòng thủ, kiến trúc **Rust 2024 thuần `std`** của `ch108` khác biệt rõ rệt so với các công cụ phổ biến trong hệ sinh thái AD/Red Team:

| Khía cạnh kiến trúc | `BloodHound / SharpHound` (C# / Cypher) | `Impacket / NetExec` (Python) | Công cụ AD bằng `Go` (`net` / `ldap`) | `Rust 2024` (`ch108` `MockADAttacks` thuần `std`) |
|---|---|---|---|---|
| **Kiểm chứng cạnh đồ thị (Edge Precondition)** | Truy vấn Neo4j tìm `shortestPath` trên cạnh tĩnh; dễ suy diễn path dù credential hay điều kiện chạy đã hết hạn | Thực thi trực tiếp từng lệnh từ điển/module riêng lẻ; thiếu động cơ ghép chuỗi và kiểm tra bất biến toàn cục | Tách các package rời; dễ thiếu đồng bộ giữa kiểm tra quyền và trạng thái ticket thực thi | `compose_path` ép mọi cạnh chạy lại toàn bộ 6 cổng của `attempt` trên live state trước khi công nhận `ComposedPath` |
| **Chống giả mạo dữ liệu đầu vào** | Tin hoàn toàn vào file JSON collector nạp vào cơ sở dữ liệu đồ thị | `dict` và object động cho phép caller chèn trực tiếp hash/ticket giả vào flow | Struct có field public cho phép ghi đè không kiểm soát nếu thiếu lớp bao bọc | Tách snapshot riêng tư (`issued_credentials`, `issued_tickets`, `issued_evidence`); từ chối mọi artifact do caller tự chèn hoặc rebind |
| **An toàn biến đổi ACL & Rollback** | Chỉ đọc snapshot (collector); các script tấn công ACL rời bên ngoài có thể để lại ACE rác trên AD thật | Thay đổi trực tiếp DACL/Owner qua RPC/LDAP; phụ thuộc kỷ luật người vận hành để hoàn nguyên | Dễ quên khôi phục khi hàm trả lỗi giữa chừng nếu không dùng `defer` cẩn thận cho từng trạng thái | Giao dịch trong bộ nhớ `before -> mutate -> after != before -> restore`, chặn no-op bằng `NoStateChange`, bắt buộc có `CleanupRecord` |
| **Tính tất định của Audit & Telemetry** | Thứ tự bản ghi Cypher hoặc timestamp thời gian thực thay đổi giữa các lần quét | `set` và seed ngẫu nhiên toàn cục hoặc timestamp wall-clock làm nhật ký khó tái lập bit-for-bit | Duyệt `map` trong Go **cố ý ngẫu nhiên hóa thứ tự** mỗi lần chạy | Dùng `BTreeMap`/`BTreeSet` và bộ đếm logic `sequence = events.len() + 1` — 0 RNG, 0 wall-clock, tái lập 100% |
| **Biên giới an toàn & tính di động** | Cần .NET runtime + Neo4j; phụ thuộc API Windows/LDAP khi thu thập | Cần Python `venv` + OpenSSL/C extensions; luôn kèm mã mạng/RPC thật | Một tệp nhị phân nhưng thiếu `enum` kín kiểm tra exhaustiveness ở tầng kiểu | 0 dependencies, `#![forbid(unsafe_code)]`, 0 socket/OS/RPC, chạy sạch trên Linux/macOS/Windows |

### 11.2 Hộp Đối mẫu (`❌`) vs Chuẩn mực `Effective Rust 2024` (`✅`)

Năm cặp đối mẫu dưới đây rút trực tiếp từ các bất biến cốt lõi của `code/ch108/src/main.rs`:

1. **Đọc trực tiếp map public mà không đối chiếu Issuance Snapshot**:
   - ❌ **Đối mẫu**: Để `attempt` tin mọi phần tử trong `self.credentials` hoặc `self.evidence` mà không có `issued_*` snapshot — caller tự `insert` một `SyntheticCredential` hoặc đổi `offline_verifier` là qua mặt validator.
   - ✅ **Chuẩn mực**: Khai báo `issued_credentials`, `issued_tickets`, `issued_evidence` là trường **riêng tư** của `MockADAttacks`; trong `registered_credential`, đối chiếu mọi trường bất biến và chỉ cho phép cờ `usable` thay đổi phục vụ revocation.

2. **Dùng `HashMap` / `HashSet` hoặc `SystemTime::now()` trong Audit Trail**:

```rust,ignore
// ❌ ĐỐI MẪU: HashMap ngẫu nhiên hóa thứ tự duyệt và timestamp phá vỡ kiểm thử tất định
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

struct BadAudit {
    sessions: HashMap<String, String>,
}
fn record_bad(audit: &mut BadAudit, actor: &str, target: &str) -> u128 {
    audit.sessions.insert(actor.to_string(), target.to_string()); // ghi đè nếu cùng actor!
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: BTreeMap sắp thứ tự ổn định + khóa từ logical event sequence
use std::collections::BTreeMap;

fn record_deterministic_session(
    sessions: &mut BTreeMap<String, String>,
    event_count: usize,
    actor: &str,
    resource: &str,
) -> String {
    let key = format!("SYNTHETIC-SESSION-{:03}", event_count);
    sessions.insert(key.clone(), format!("{actor}@{resource}"));
    key
}
```

3. **Ghi `AclMutation` và `CleanupRecord` cho thao tác No-Op**:
   - ❌ **Đối mẫu**: Thấy actor có exact grant `WriteOwner` liền đẩy `AclMutation { rolled_back: true }` vào lịch sử dù `owners[target]` vốn đã mang tên `actor`.
   - ✅ **Chuẩn mực**: Clone `before = self.acl.clone()`, thực hiện thay đổi thử, kiểm tra `if before == after { return self.reject(attempt, AttackError::NoStateChange { .. }); }` rồi mới ghi `AclMutation` và `CleanupRecord`.

4. **Kiểm tra chu trình sau khi thực thi cạnh trong `compose_path`**:
   - ❌ **Đối mẫu**: Gọi `self.attempt(attempt)?` trước rồi mới kiểm tra `visited.insert(target)` — cạnh quay vòng vẫn kịp ghi `IdentityStateTransition` vào `sessions()` trước khi báo lỗi.
   - ✅ **Chuẩn mực**: Kiểm tra `PathDisconnected` và `!visited.insert(attempt.target.clone())` **trước** `self.attempt(attempt)`, giữ chuỗi nguyên nhân lỗi qua `Error::source()`.

5. **Kết luận `remediate_and_retest` thành công khi baseline vốn lỗi**:
   - ❌ **Đối mẫu**: Bỏ qua bước chạy baseline, gọi thẳng `apply_remediation` rồi thấy `attempt` trả `Err` (kể cả `OutOfScope` hay `UnknownCredential`) vẫn trả `Ok(Remediation)`.
   - ✅ **Chuẩn mực**: Bắt buộc `self.attempt(attempt)?;` xanh trước, sau khi áp dụng control chỉ chấp nhận `Err(AttackError::MissingPrecondition { .. })` là retest đạt yêu cầu, mọi nhánh khác trả lỗi rõ ràng.

### 11.3 Bản đồ mã nguồn & Public API của `code/ch108/src/main.rs`

Mã đầy đủ nằm tại [`code/ch108/src/main.rs`](code/ch108/src/main.rs) (`2.825` dòng, `0` thuộc tính `#[allow(dead_code)]`, `41` unit tests tất định, `0` crate ngoài), manifest tại [`code/ch108/Cargo.toml`](code/ch108/Cargo.toml). Bảy phân khu logic trong tệp nguồn được tổ chức tuần tự:

| Phân khu (`code/ch108/src/main.rs`) | Khoảng dòng | Thành phần cốt lõi | Nhiệm vụ kiến trúc |
|---|---|---|---|
| **1. Evidence, Scope & Kỹ thuật** | `L22–L143` | `Evidence`, `AttackTechnique`, `EngagementScope` | Định nghĩa 12 kỹ thuật, mapping allowlist chứng cứ, `TelemetryKind` và event ID tham chiếu |
| **2. Object, Artifact & Delegation** | `L145–L256` | `Account`, `SyntheticCredential`, `SyntheticTicket`, `DelegationRule` | Kiểu hóa đối tượng AD, nhãn verifier tổng hợp và 3 loại delegation (kèm `allowed_targets` / `resource`) |
| **3. Attempt, Finding & Telemetry** | `L258–L395` | `AttackAttempt`, `FindingOutcome`, `CompromiseStatus`, `DetectionEvent`, `Remediation` | Builder yêu cầu mô phỏng và cấu trúc kết quả luôn kèm bằng chứng, telemetry và remediation |
| **4. ACL Transaction & Composed Path** | `L397–L563` | `AclRight`, `AclState`, `AclMutation`, `CleanupRecord`, `ComposedPath`, `AttackError` | Giao dịch rollback ACL, validator cấu trúc đường đi và hệ thống 17 biến thể lỗi tường minh |
| **5. Mock Engine & Validators** | `L565–L1808` | `MockADAttacks::standard`, `validate_attempt`, `attempt`, `compose_path`, `remediate_and_retest` | Snapshot phát hành chống giả mạo, 6 cổng xác thực, giao dịch rollback và mô phỏng điều khiển phòng thủ |
| **6. Demo tái lập** | `L1810–L1899` | `main()` | Chạy trình tự 8 kịch bản tiêu biểu từ Kerberoasting tới `compose_path` với output cố định |
| **7. Bộ kiểm thử 41 unit tests** | `L1901–L2825` | `mod tests` | Phủ đường thành công, từ chối, malformed, rebind, boundary, rollback, no-op và determinism |

Các type trung tâm trong Public API:

| API | Vai trò |
|---|---|
| `MockADAttacks` | Registry + scope + validator + transaction + telemetry |
| `SyntheticTicket`, `SyntheticCredential` | Artifact labels do fixture sở hữu, không credential material |
| `DelegationRule` | Ba loại delegation, allowlist hoặc resource rõ ràng |
| `AttackTechnique`, `AttackAttempt` | Yêu cầu typed và các evidence/credential/ticket IDs |
| `AttackFinding` | Outcome, compromise status, evidence, detection, remediation, state |
| `Evidence`, `DetectionEvent` | Provenance và telemetry deterministic |
| `Remediation` | Actions cùng tiêu chí retest cho từng technique |

BTreeMap/BTreeSet giữ iteration ổn định. Không có HashMap iteration, RNG, environment hay system time. Hai lần chạy cùng chuỗi attempt trên hai fixture mới phải tạo findings, errors, events, ACL mutations và cleanup records bằng nhau từng phần.

`attempt_template` chỉ là cách lấy attempt hợp lệ của fixture để demo/test ngắn gọn. Nó không bypass validator; caller có thể sửa public fields để mô phỏng malformed data, nhưng `attempt` vẫn kiểm tra lại toàn bộ. Các map public giúp test thay đổi trạng thái phòng thủ, không phải API để đăng ký artifact mới: issuance snapshot vẫn giữ riêng và không thể ghi đè từ caller.

### 11.4 Chạy demo và kiểm thử

```bash
cd code
cargo run -p ch108 --locked
cargo test -p ch108 --locked
cargo clippy -p ch108 --all-targets --locked -- -D warnings
```

Demo tất định in các mốc sau:

```text
MockADAttacks — 100% synthetic, std-only, không network/OS/RPC
Kerberoasting material: RoastableMaterial; compromise=NotEstablished
Offline dictionary: OfflineDictionaryMatch; compromise=NotEstablished
AS-REP wrong candidate: không candidate tổng hợp nào khớp; không có offline match
Constrained allowlist: svc-front@lab.example -> server01.lab.example (DelegationApproved)
Constrained invalid target: ConstrainedDelegation: thiếu precondition: target không nằm trong constrained allowlist
WriteDacl: AclActionRolledBack; mutation_changed=true; restored=true
DCSync: SyntheticSecretDisclosed; output=SYNTHETIC-NOT-A-REAL-HASH
OPtH state: SYNTHETIC-UNAUTHENTICATED -> svc-web@lab.example; ticket_kind=Some(Tgt)
Composed path: analyst@lab.example -> server01.lab.example; validated_steps=2
Telemetry events: 11; ACL cleanup records: 1
```

Crate hiện có 41 unit test: positive/negative cho mọi technique, wrong candidate, missing/unknown/malformed/replaced/unrelated evidence, rebind rule/grant evidence, caller-inserted/rebound credential và ticket, malformed SPN, target allowlist, từng replication right, domain-root reset rejection, bốn rollback và bốn no-op ACL, unique identity sessions, path liên tiếp/cycle/disconnected/depth/unknown evidence, detection, invalid remediation baseline và determinism. Test không chỉ kiểm tra `success=true`: chúng so state snapshots, exact error, event outcome, owner/use binding và từng finding.

### 11.5 Bảng tra cứu compiler error & Phòng thí nghiệm chẩn đoán `rustc --edition 2024`

| Lỗi | Ví dụ nguyên nhân trong bài tập | Cách sửa |
|---|---|---|
| `E0382` — use of moved value | Dùng lại `finding.state_transition` sau khi `and_then` đã move field | Dùng `.as_ref()` / `.clone()` hoặc destructure một lần rồi dùng lại giá trị đó |
| `E0502` — conflicting borrows | Giữ immutable/mutable borrow tới `lab.credentials` rồi gọi `lab.attempt` cần `&mut lab` | Kết thúc borrow trong block riêng trước khi gọi `attempt` |
| `E0308` — mismatched types | Truyền `&[&str; 1]` nơi hàm nhận `BTreeSet<String>`, hoặc quên `Some` cho `Option` | Chuyển qua `BTreeSet::from([...])` / `as_str()`; gói giá trị đúng `Option` |
| `E0599` — no variant/method | Gọi `AttackTechnique::ServiceTicketVerifier` nhưng nhầm với `CredentialUse` | Đọc signature; `AttackTechnique` và `CredentialUse` là hai enum khác nhau |
| `E0277` — `?` không convert được | Hàm bài tập trả `Result<(), AttackError>` nhưng dùng nhiều loại lỗi | Trả `Result<(), Box<dyn std::error::Error>>` hoặc map lỗi tường minh |
| `E0616`/`E0624` — private access | Đọc trực tiếp field `lab.events` (`E0616`) hoặc gọi `lab.validate_attempt(...)` (`E0624`) từ ngoài module | Dùng API công khai `events()`, `acl_mutations()`, `cleanup_records()`, `sessions()` |
| `E0061` — wrong argument count | Gọi `DelegationRule::constrained` thiếu allowlist/evidence | Truyền principal, `BTreeSet<String>` targets và evidence ID |
| `E0716` — temporary dropped | Giữ reference tới `attempt_template(...)` hoặc `with_dictionary(...)` trong statement tạm | Tạo binding `let attempt = ...;` rồi truyền `&attempt` |
| Borrow của `Vec` sau `clone` | Tưởng `attempt.with_dictionary(...)` mutate tại chỗ | Builder nhận `self` và trả `Self`; gán `let attempt = attempt.with_dictionary(...)` |

#### Phòng thí nghiệm chẩn đoán `rustc --edition 2024`

Hai đoạn mã tối giản dưới đây (đánh dấu `rust,ignore` để minh họa lỗi kiểm tra kiểu và kiểm tra mượn) tái hiện trực tiếp năm lỗi thường gặp nhất khi viết bài tập mở rộng trên `MockADAttacks`:

```rust,ignore
// ❌ ĐOẠN MÃ A — Lỗi kiểm tra kiểu & đóng gói (E0599, E0308, E0616):
use std::collections::BTreeSet;

enum AttackTechnique { Kerberoasting }
mod inner {
    pub struct LabAudit { events: Vec<String> }
    impl LabAudit {
        pub fn new() -> Self { Self { events: vec!["4769".into()] } }
        pub fn events(&self) -> &[String] { &self.events }
    }
}
fn check_allowed(_targets: BTreeSet<String>) {}

fn main() {
    let _tech = AttackTechnique::ServiceTicketVerifier; // E0599
    check_allowed(&["server01.lab.example"]);          // E0308
    let audit = inner::LabAudit::new();
    let _n = audit.events.len();                        // E0616
}
```

Đầu ra chẩn đoán từ `rustc --edition 2024`:

```text
error[E0599]: no variant, associated function, or constant named `ServiceTicketVerifier` found for enum `AttackTechnique` in the current scope
  --> /tmp/wf_ch108_err.rs:60:34
   |
60 |     let _tech = AttackTechnique::ServiceTicketVerifier;
   |                                  ^^^^^^^^^^^^^^^^^^^^^ variant, associated function, or constant not found in `AttackTechnique`

error[E0308]: mismatched types
  --> /tmp/wf_ch108_err.rs:63:19
   |
63 |     check_allowed(&["server01.lab.example"]);
   |     ------------- ^^^^^^^^^^^^^^^^^^^^^^^^^ expected `BTreeSet<String>`, found `&[&str; 1]`

error[E0616]: field `events` of struct `LabAudit` is private
  --> /tmp/wf_ch108_err.rs:67:20
   |
67 |     let _n = audit.events.len();
   |                    ^^^^^^ private field
   |
help: a method `events` also exists, call it with parentheses
   |
67 |     let _n = audit.events().len();
```

Khi đã vượt qua pha kiểm tra kiểu, bộ kiểm tra mượn (*Borrow Checker*) tiếp tục bắt hai lỗi sở hữu/mượn phổ biến (`E0502`, `E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ B — Lỗi mượn & di chuyển giá trị (E0502, E0382):
let cred = lab.credentials.get("cred-kerb-web");
let finding = lab.attempt("kerb"); // E0502: giữ `cred` qua điểm gọi `&mut lab`
let _ = cred;

let _t = finding.state_transition.and_then(|s| s.ticket);
let _again = finding.state_transition.is_some(); // E0382: `state_transition` đã move
```

Đầu ra chẩn đoán từ `rustc --edition 2024`:

```text
error[E0502]: cannot borrow `lab` as mutable because it is also borrowed as immutable
  --> /tmp/wf_ch108_err2.rs:32:19
   |
31 |     let cred = lab.credentials.get("cred-kerb-web");
   |                --------------- immutable borrow occurs here
32 |     let finding = lab.attempt("kerb");
   |                   ^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
33 |     let _ = cred;
   |             ---- immutable borrow later used here

error[E0382]: borrow of moved value: `finding.state_transition`
  --> /tmp/wf_ch108_err2.rs:36:18
   |
35 |     let _t = finding.state_transition.and_then(|s| s.ticket);
   |                                       ---------------------- `finding.state_transition` moved due to this method call
36 |     let _again = finding.state_transition.is_some();
   |                  ^^^^^^^^^^^^^^^^^^^^^^^^ value borrowed here after move
   |
help: consider calling `.as_ref()` to borrow the value's contents
```

---

## 12. Bài tập rèn luyện

### Bài 1 — Phân loại roastable account và offline match

Chứng minh `svc-web@lab.example` có Kerberoastable material, `legacy@lab.example` có AS-REP material. Với Kerberoasting, chứng minh candidate đúng tạo offline match nhưng vẫn chưa chứng minh account compromise, còn candidate sai phải fail.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `attempt_template` cho hai technique. Dictionary rỗng và dictionary khác rỗng là hai trạng thái khác nhau; đọc cả `outcome` lẫn `compromise`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_roastable_material() -> Result<(), Box<dyn std::error::Error>> {
    let mut lab = MockADAttacks::standard();
    let kerb = lab.attempt_template(AttackTechnique::Kerberoasting);
    let material = lab.attempt(&kerb)?;
    assert_eq!(material.outcome, FindingOutcome::RoastableMaterial);
    assert_eq!(material.compromise, CompromiseStatus::NotEstablished);

    let matched = lab.attempt(
        &kerb.clone().with_dictionary(&["SYNTHETIC-CANDIDATE-WEB"]),
    )?;
    assert_eq!(matched.outcome, FindingOutcome::OfflineDictionaryMatch);
    assert_eq!(matched.compromise, CompromiseStatus::NotEstablished);
    assert_eq!(
        lab.attempt(&kerb.with_dictionary(&["SYNTHETIC-CANDIDATE-WRONG"])),
        Err(AttackError::WrongSyntheticCandidate)
    );

    let asrep = lab.attempt(&lab.attempt_template(AttackTechnique::AsRepRoasting))?;
    assert_eq!(asrep.outcome, FindingOutcome::RoastableMaterial);
    assert_eq!(asrep.compromise, CompromiseStatus::NotEstablished);
    Ok(())
}
```

</details>

### Bài 2 — Chặn constrained delegation tới target không được phép

Chứng minh `svc-front@lab.example` được phép tới `server01.lab.example` nhưng không được phép tới `ws01.lab.example` bằng constrained delegation. Sau đó áp dụng remediation và retest target hợp lệ ban đầu.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Target ngoài allowlist cần cùng ticket và evidence để bạn biết lỗi thật sự đến từ allowlist. Dùng `remediate_and_retest` cho target hợp lệ.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_constrained_target() -> Result<(), Box<dyn std::error::Error>> {
    let mut lab = MockADAttacks::standard();
    let allowed = lab.attempt_template(AttackTechnique::ConstrainedDelegation);
    assert_eq!(
        lab.attempt(&allowed)?.outcome,
        FindingOutcome::DelegationApproved
    );

    let denied = AttackAttempt::new(
        AttackTechnique::ConstrainedDelegation,
        "svc-front@lab.example",
        "ws01.lab.example",
    )
    .with_ticket("ticket-service-bob")
    .with_evidence(EVIDENCE_DELEGATION)
    .with_evidence(EVIDENCE_TICKET);
    assert!(matches!(
        lab.attempt(&denied),
        Err(AttackError::MissingPrecondition { .. })
    ));

    lab.remediate_and_retest(&allowed)?;
    assert!(matches!(
        lab.attempt(&allowed),
        Err(AttackError::MissingPrecondition { .. })
    ));
    Ok(())
}
```

</details>

### Bài 3 — Chứng minh bốn ACL mutation đều rollback

Với `GenericAll`, `WriteDacl`, `WriteOwner` và `ForceChangePassword`, chứng minh snapshot `after` khác `before`, live state được khôi phục và có đúng một cleanup record. Rồi xóa exact grant của `WriteDacl` và chứng minh attempt thất bại mà không tạo mutation.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Chạy mỗi action trên fixture mới để không lẫn cleanup. So toàn bộ `AclState`, không chỉ đọc cờ `restored`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_acl_rollback() -> Result<(), Box<dyn std::error::Error>> {
    for technique in [
        AttackTechnique::GenericAll,
        AttackTechnique::WriteDacl,
        AttackTechnique::WriteOwner,
        AttackTechnique::ForceChangePassword,
    ] {
        let mut lab = MockADAttacks::standard();
        let before = lab.acl.clone();
        let finding = lab.attempt(&lab.attempt_template(technique))?;
        assert_eq!(finding.outcome, FindingOutcome::AclActionRolledBack);
        let mutation = lab.acl_mutations().last().expect("mutation");
        assert_ne!(mutation.before, mutation.after);
        assert!(mutation.rolled_back);
        assert_eq!(lab.acl, before);
        assert_eq!(lab.cleanup_records().len(), 1);
        assert!(lab.cleanup_records()[0].restored);
    }

    let mut denied_lab = MockADAttacks::standard();
    denied_lab.acl.grants.retain(|grant| grant.right != AclRight::WriteDacl);
    let before = denied_lab.acl.clone();
    assert!(denied_lab
        .attempt(&denied_lab.attempt_template(AttackTechnique::WriteDacl))
        .is_err());
    assert_eq!(denied_lab.acl, before);
    assert!(denied_lab.acl_mutations().is_empty());
    Ok(())
}
```

</details>

### Bài 4 — DCSync boundary và PtH/OPtH state

Chứng minh DCSync thành công với hai replication rights nhưng fail khi thiếu từng right. Sau đó kiểm tra PtH không tạo ticket còn OPtH chỉ tạo TGT label tổng hợp.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Dùng fixture mới cho mỗi right bị xóa. Secret DCSync phải bằng `SYNTHETIC_HASH`, và state transition không được gọi là compromise thật.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_dcsync_and_identity_states() -> Result<(), Box<dyn std::error::Error>> {
    let mut lab = MockADAttacks::standard();
    let finding = lab.attempt(&lab.attempt_template(AttackTechnique::DcSync))?;
    assert_eq!(finding.synthetic_secret.as_deref(), Some(SYNTHETIC_HASH));

    for right in [
        AclRight::ReplicationGetChanges,
        AclRight::ReplicationGetChangesAll,
    ] {
        let mut partial = MockADAttacks::standard();
        partial.acl.grants.retain(|grant| grant.right != right);
        assert!(partial
            .attempt(&partial.attempt_template(AttackTechnique::DcSync))
            .is_err());
    }

    let pth = lab.attempt(&lab.attempt_template(AttackTechnique::PassTheHash))?;
    let pth_state = pth.state_transition.expect("PtH state");
    assert_eq!(pth_state.ticket, None);
    assert_eq!(pth.compromise, CompromiseStatus::SyntheticStateOnly);

    let opth = lab.attempt(&lab.attempt_template(AttackTechnique::OverPassTheHash))?;
    let ticket = opth
        .state_transition
        .and_then(|state| state.ticket)
        .expect("synthetic TGT");
    assert_eq!(ticket.kind, SyntheticTicketKind::Tgt);
    assert!(ticket.label.starts_with("SYNTHETIC-TICKET-"));
    Ok(())
}
```

</details>

### Bài 5 — Compose path và viết detection rule typed

Ghép path hai edge từ analyst qua service account tới server. Chứng minh xóa PtH credential làm path fail ở step 2 dù topology không đổi. Trên fixture thành công, viết kiểm tra typed telemetry cho Kerberoasting/PtH và xác nhận mọi event đều có evidence.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Roasting edge cần dictionary candidate đúng để tạo offline match, nhưng match không cấp PtH credential. `compose_path` trả `PathFailed { step: 2, .. }` khi registry mất credential.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_precondition_path_and_detection() -> Result<(), Box<dyn std::error::Error>> {
    let mut lab = MockADAttacks::standard();
    let roast = lab
        .attempt_template(AttackTechnique::Kerberoasting)
        .with_dictionary(&["SYNTHETIC-CANDIDATE-WEB"]);
    let pth = lab.attempt_template(AttackTechnique::PassTheHash);
    let path = lab.compose_path("server01.lab.example", &[roast.clone(), pth.clone()])?;
    assert!(path.validate());
    assert_eq!(path.findings.len(), 2);

    assert!(path.findings[0]
        .detection
        .iter()
        .any(|event| event.kind == TelemetryKind::OfflineDictionary
            && event.outcome == EventOutcome::Matched));
    assert!(path.findings[1]
        .detection
        .iter()
        .any(|event| event.kind == TelemetryKind::IdentityLogon));
    assert!(path
        .findings
        .iter()
        .flat_map(|finding| &finding.detection)
        .all(|event| !event.evidence.is_empty()));

    let mut broken_lab = MockADAttacks::standard();
    broken_lab.credentials.remove("cred-pth-web");
    assert!(matches!(
        broken_lab.compose_path("server01.lab.example", &[roast, pth]),
        Err(AttackError::PathFailed { step: 2, .. })
    ));
    Ok(())
}
```

</details>

---

## 13. Tóm tắt và checklist lab

- Roastable material, offline dictionary match và account compromise là ba phát biểu khác nhau; mock không bao giờ chứng minh compromise thật.
- Kerberoasting gắn với service account/SPN và service-ticket verifier; AS-REP roasting bắt buộc pre-authentication bị tắt.
- Constrained delegation phải có target allowlist; RBCD thuộc về resource/target và chỉ cho principal được cấu hình.
- ACL action cần exact grant; no-op trả `NoStateChange`, còn mọi mutation giả phải thay đổi state trong transaction rồi khôi phục, lưu before/after và cleanup evidence.
- DCSync cần đồng thời hai replication rights trên domain root và chỉ trả `SYNTHETIC-NOT-A-REAL-HASH`.
- PtH/OPtH là typed identity/ticket transitions, không phải credential dumping, process injection hay token manipulation.
- Path hợp lệ phải liên tiếp, không cycle, trong giới hạn depth, có evidence và vượt toàn bộ precondition ở từng step.
- Typed event là dữ liệu tổng hợp; detection thật phụ thuộc audit configuration và correlation.
- Remediation chỉ chạy trên baseline attempt thành công, sửa precondition ở nguồn rồi chạy lại cùng attempt; không xóa graph edge hoặc thay input để test xanh.

Checklist khi chuyển kiến thức vào **lab riêng được ủy quyền**:

- [ ] Ghi engagement, actor, target, technique, thời gian, điều kiện dừng và quyền thay đổi/rollback trong Rules of Engagement.
- [ ] Không đưa credential, hash, ticket, hostname hoặc log thật vào source/fixture của giáo trình.
- [ ] Phân biệt material, offline match, synthetic state và account compromise trong từng finding.
- [ ] Giữ evidence ID/source/detail cho từng artifact, ACL grant, delegation rule và edge.
- [ ] Review SPN, pre-authentication, delegation rule, DACL/owner và replication rights theo snapshot mới.
- [ ] Bật audit/SACL có chọn lọc trên lab và xác nhận telemetry thật sự tồn tại trước khi viết detection.
- [ ] Với mọi mutation lab, có change record, owner, cleanup, restoration proof và xử lý hệ quả phiên/secret.
- [ ] Chạy retest với cùng attempt; phân biệt `MissingPrecondition`, `UnknownEvidence`, ngoài scope và wrong candidate.
- [ ] Retest toàn path sau remediation; không suy ra path an toàn khi dữ liệu chỉ đang `Unknown`.
- [ ] Chạy `cargo test -p ch108 --locked`, Clippy và các documentation checks trước khi sửa giáo trình.

### Nguồn chuẩn và đọc tiếp

- [RFC 4120 — Kerberos Network Authentication Service (V5)](https://www.rfc-editor.org/rfc/rfc4120): AS/TGS exchange, pre-authentication và ticket framework.
- [RFC 4757 — RC4-HMAC Kerberos Encryption Types](https://www.rfc-editor.org/rfc/rfc4757): etype RC4-HMAC lịch sử; chương này không triển khai cracking.
- [Microsoft Learn — Kerberos Constrained Delegation](https://learn.microsoft.com/windows-server/identity/ad-ds/manage/kerberos-constrained-delegation-overview): khái niệm constrained delegation và S4U.
- [Microsoft Learn — Resource-based Constrained Delegation](https://learn.microsoft.com/windows-server/identity/ad-ds/manage/kerberos-constrained-delegation-overview): delegation theo resource và giới hạn ủy quyền.
- [Microsoft Learn — Active Directory Domain Services](https://learn.microsoft.com/windows-server/identity/ad-ds/active-directory-domain-services): directory, replication và administration.
- [Microsoft Learn — Audit Directory Service Changes](https://learn.microsoft.com/windows/security/threat-protection/auditing/audit-directory-service-changes): điều kiện và ý nghĩa auditing thay đổi directory.
- [Microsoft Learn — Audit Directory Service Access](https://learn.microsoft.com/windows/security/threat-protection/auditing/audit-directory-service-access): directory access auditing và event 4662 trong hệ thống được cấu hình.

Chương trước: [Chương 107 — Active Directory Fundamentals & Enumeration](chuong_107.md). Tiếp tục theo [ROADMAP](ROADMAP.md) và outline Phần II; không có liên kết tới chương chưa được publish.

---

## Tài liệu gốc & Đọc thêm

1. IEEE Computer Society — *IEEE 802.11 Wireless LAN MAC & PHY Specifications* & Jens Steube — *PMKID Clientless Attack Model*.
2. FIRST.org — *Common Vulnerability Scoring System (CVSS) v3.1 Specification Document* & NIST *SP 800-115: Technical Guide to Information Security Testing*.
3. MITRE Corporation — *ATT&CK Enterprise Matrix* (<https://attack.mitre.org/>) & Will Schroeder et al. — *Active Directory Attack Path Graph Theory*.
