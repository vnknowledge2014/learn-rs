# Chương 107: Active Directory Fundamentals & Enumeration — Domain, LDAP, Kerberos, GPO, ACL & Typed Attack-Path Graph

> **Phạm vi:** chương này phục vụ học tập trong lab có ủy quyền. `MockADMapper` chỉ đọc một directory snapshot tổng hợp trong bộ nhớ. Không có LDAP/RPC/SMB query, Kerberos network call, credential thật, collector hay lệnh hệ điều hành. Các thuật toán được xây clean-room từ tài liệu công khai; chúng mô hình hóa dữ liệu và bất biến, không phải công cụ thu thập hay tấn công AD thật.

## 1. Giới thiệu & Mục tiêu học tập

### 1.1 Từ sổ danh bạ tới bản đồ quan hệ có bằng chứng

Hãy tưởng tượng một tòa nhà nhiều công ty. **Danh bạ** cho biết ai ở phòng nào; **thẻ ra vào** cho biết họ được mở cửa nào; **tổ chức phòng ban** cho biết ai thuộc nhóm nào. Ba dữ liệu đó liên quan nhưng không thể thay thế nhau. Biết một người ngồi ở tầng ba không chứng minh họ có quyền mở két sắt tầng ba.

Active Directory cũng cần sự tách biệt ấy:

1. **Directory object** mô tả danh tính và vị trí trong cây.
2. **Authentication** kiểm chứng danh tính và cấp ticket.
3. **Authorization** quyết định principal được làm gì trên object.
4. **Trust, OU và GPO** mô tả quan hệ hoặc chính sách, không tự động là quyền admin.
5. **Graph** nối các quan hệ đã quan sát; mỗi edge phải giữ nguồn evidence.

```text
Snapshot tổng hợp
  ├─ objects: user · group · computer · service account · DC
  ├─ relationships: memberOf · owner · ACL · trust · GPO link
  ├─ protocol models: LDAP filter · Kerberos AS/TGS exchange
  └─ typed graph → DFS có depth/visited → path + provenance
```

```mermaid
flowchart LR
    Snap["DirectorySnapshot (17 objects, 5 memberships, 4 ACLs, 4 trusts, 2 GPOs)"] --> Val["validated()"]
    Val -->|"Báo lỗi nếu trùng ID/DN, thiếu ref, hoặc rỗng evidence"| Err["DirectoryError"]
    Val -->|"Hợp lệ"| Ldap["LdapFilter + SearchScope + PagedEnumeration"]
    Val -->|"Hợp lệ"| Kdc["MockKerberosKdc (AS-REQ/REP -> PA-TGS-REQ -> TGS-REP)"]
    Val -->|"Hợp lệ"| Graph["AdGraph::from_snapshot()"]
    Graph -->|"DFS stack + per-branch visited + max_depth"| Path["AttackPath + validate()"]
```

### Mục tiêu học tập

Sau chương này, bạn có thể:

- Phân biệt domain, tree, forest, DC, site và replication.
- Đọc SID, DN, GUID; phân biệt OU với group và giải thích group nesting.
- Mô tả GPO link, inheritance, enforcement và security filtering ở mức mô hình.
- Đọc chiều trust mà không suy ra quyền quản trị.
- Parse một subset DN/LDAP filter và duyệt kết quả bằng paged iterator.
- Vẽ AS-REQ/AS-REP và TGS-REQ/TGS-REP; giải thích TGT, service ticket và SPN.
- Đánh giá ACL trên snapshot, giữ trạng thái `Unknown` khi dữ liệu chưa đủ.
- Dựng typed graph và tìm path bằng DFS không treo trên chu trình.
- Kiểm chứng rằng mọi edge trong path đều tồn tại, liên tiếp và có provenance.

Nên đọc Chương 25–30 cho cấu trúc dữ liệu, Chương 65 cho giao thức mạng và Chương 101 cho Kerberos/mật mã. Crate `ch107` thuần `std`, Rust 2024, `#![forbid(unsafe_code)]`, tất định và không có dependency ngoài.

### 1.2 Bảng Mục tiêu Học tập & Kỹ năng Đạt được

| Mục tiêu học tập | Vì sao phải cài đặt clean-room từ đầu? | Chuẩn đầu ra thực chứng |
|---|---|---|
| **Mô hình hóa định danh (`ObjectId`, `DistinguishedName`)** | Ngăn nhầm lẫn giữa tên hiển thị, đường dẫn cây LDAP (`CN → OU → DC`) và Security Identifier trong tham chiếu đồ thị. | `ObjectId::new` chặn rỗng/space/control; `DistinguishedName::parse` chuẩn hóa domain lowercase và giữ `eq_ignore_ascii_case`. |
| **Xác thực tính toàn vẹn `DirectorySnapshot`** | Tránh tự tạo node "ma" hoặc edge thiếu bằng chứng làm lệch báo cáo attack path trong OSCP/AD audit. | `validated()` sắp xếp tất định và từ chối `DuplicateObject`, `DuplicateDistinguishedName`, `MissingReference`, `InvalidEvidence`. |
| **Truy vấn LDAP subset & Paging** | Hiểu cách recursive-descent parser đọc ngoặc boolean, escape hex `\xx`, `Base`/`OneLevel`/`Subtree` và phân trang. | `LdapFilter::parse` xử lý `&`, `|`, `!`, equality/presence; `paged_search` trả page chuẩn `[5, 5, 5, 1]` và chặn `page_size == 0`. |
| **Phân giải Group Nesting, GPO & Trust** | Phân biệt rành mạch container (`OU`), tập quyền (`Group`), chính sách (`Gpo`) và biên xác thực (`Trust`). | `effective_groups` dừng trên `Cycle A ↔ Cycle B`; `effective_gpos` giữ link trực tiếp/enforced; `Trust` không phát sinh edge `AdminTo`. |
| **Máy trạng thái Kerberos & SPN Inventory** | Nắm rõ luồng `AS-REQ → TGT → PA-TGS-REQ(AP-REQ) → Service Ticket` và tách biệt SPN với quyền quản trị. | `spn_inventory` tách 2 row cho `svc-web`; `MockKerberosKdc` chặn dùng Service Ticket làm TGT (`TicketKindMismatch`) và sai client. |
| **Đánh giá ACL & DFS Typed Attack-Path** | Chống suy diễn sai từ `owner` hoặc lách `Deny` qua group khác khi dựng đường đi nhiều bước có chu trình. | `access_decision` giữ `Unknown` khi thiếu ACE; `find_path` dùng stack DFS tôn trọng `Deny` và kiểm chứng mọi path qua `AttackPath::validate`. |

### 1.3 Bảng Ma trận 9 Bất biến Hệ thống Bắt buộc Phải Chứng minh

Mọi hệ thống an ninh trong `learn-rs` được neo bằng các bất biến kiểm chứng tự động. Crate `ch107` chứng minh 9 bất biến dưới đây qua **41 unit tests** tất định trong `code/ch107/src/main.rs`:

| STT | Bất biến hệ thống | Định nghĩa hình thức / điều kiện bắt buộc | Cơ chế kiểm chứng trong mã nguồn |
|---|---|---|---|
| **1** | **Identity & DN Strictness** | `ObjectId` chỉ gồm ASCII graphic dài `1..=128`; `DN` tuân thứ tự `CN → OU → DC` với tối thiểu một `DC`. | `object_id_rejects_...`, `dn_parses_...`, `dn_rejects_...`, `dn_suffix_and_parent_scopes_are_exact` |
| **2** | **No Ghost Nodes / Validated Provenance** | Mọi `owner`, `member`, `group`, `principal`, `target`, `security_filter` đều tồn tại trong `objects`; `evidence` không rỗng. | `fixture_has_unique_ids_...`, `duplicate_object_id_is_rejected`, `missing_membership_...`, `membership_target_must_be_a_group`, `invalid_evidence_is_rejected` |
| **3** | **Cyclic Membership Termination** | `effective_groups(m)` dùng stack + `visited` nên luôn dừng trên chu trình và không tự chứa `m`. | `effective_group_nesting_is_transitive`, `group_cycle_terminates_and_does_not_add_self` |
| **4** | **Deterministic LDAP Subset & Paging** | Parser từ chối substring `*` giữa chuỗi, `\0` và ngoặc lỗi; `paged_search` trả bản ghi sắp xếp, từ chối `page_size == 0`. | `present_filter_...`, `boolean_not_or_...`, `ldap_parser_rejects_...`, `base_one_level_and_subtree_...`, `unknown_search_base_...`, `paged_enumeration_...`, `zero_page_size_...` |
| **5** | **GPO Inheritance & Enforcement Boundary** | Khi OU bật `blocked_inheritance_ous`, chỉ giữ link trực tiếp tại OU đó hoặc link có `enforced = true` và `enabled = true`. | `gpo_security_filter_and_link_are_enforced`, `blocked_inheritance_preserves_direct_and_enforced_links`, `disabled_gpo_link_is_not_applied` |
| **6** | **Trust Does Not Imply Admin** | `Trust::permits_authentication` chỉ kiểm tra chiều xác thực; `AdGraph::from_snapshot` sinh đúng `0` edge từ `trusts`. | `trust_direction_is_explicit_and_does_not_imply_admin` |
| **7** | **Kerberos Flow & Etype Protocol Fidelity** | `PA-TGS-REQ` bọc `AP-REQ` (`TGT + Authenticator`); `Service` không giả làm `Tgt`; etype khớp `1, 18, 23, 24` (RFC 4757). | `spn_inventory_...`, `kerberos_etypes_...`, `as_exchange_...`, `pa_tgs_req_...`, `tgs_exchange_...`, `ap_req_authenticator_...` |
| **8** | **ACL Deny-Wins & Unknown-Preserving** | `Deny` trên bất kỳ effective principal nào thắng `Allow`; thiếu ACE trả `Unknown`; `Owns` không suy ra `GenericRead`/`GenericAll`. | `missing_acl_data_...`, `inherited_group_allow_...`, `explicit_deny_wins_...`, `graph_path_cannot_bypass_...`, `ownership_does_not_fabricate_...` |
| **9** | **Path Ordering, Depth Bound & Determinism** | Mọi `AttackPath` chỉ chứa edge thật liên tiếp từ `start` đến `goal`, độ dài `<= max_depth`, và mọi truy vấn lặp lại cho kết quả y hệt. | `dfs_returns_real_ordered_edges_...`, `dfs_handles_group_cycle_...`, `depth_zero_and_short_depth_...`, `path_validation_rejects_...`, `unknown_goal_...`, `fixture_and_demo_queries_are_deterministic` |

---

## 2. Directory: domain, tree, forest và Domain Controller

### 2.1 Bốn khái niệm không được trộn lẫn

- **Domain** là một phân vùng directory có cơ sở dữ liệu, chính sách và các security principal riêng. Domain không phải lớp vỏ bảo mật tuyệt đối nếu forest hoặc quan hệ quản trị bên ngoài bị ảnh hưởng.
- **Tree** là một hoặc nhiều domain dùng không gian tên DNS liền nhau, ví dụ `lab.example` và `child.lab.example`.
- **Forest** gồm một hoặc nhiều tree dùng chung schema, configuration và forest root. Forest thường được xem là security boundary quan trọng hơn domain.
- **Domain Controller (DC)** là server lưu và phục vụ directory, xác thực và các dịch vụ liên quan. Writable DC khác read-only DC về khả năng thay đổi dữ liệu; cả hai đều cần được bảo vệ và giám sát.

Một forest có thể chứa nhiều domain mà DNS của chúng không tạo thành một tree. Ngược lại, cùng hậu tố DNS không chứng minh hai hệ thống cùng forest.

Fixture biểu diễn inventory tối thiểu của một forest tổng hợp: `lab.example` là forest root, `child.lab.example` là child domain cùng tree, còn `other.example` là root của một tree khác trong cùng forest. `partner.example` và `vendor.example` là các domain bên ngoài chỉ xuất hiện trong trust record. Ba domain root được kiểm tra trong unit test; crate không có forest-topology engine và không tự suy ra quan hệ forest chỉ từ chuỗi DNS.

### 2.2 SID, DN và GUID trả lời ba câu hỏi khác nhau

| Định danh | Ví dụ tổng hợp | Ý nghĩa |
|---|---|---|
| SID | `S-1-5-21-1000000001-1000000002-1000000003-1101` | Security identifier của principal trong ngữ cảnh Windows/AD |
| DN | `CN=alice,OU=Users,DC=lab,DC=example` | Đường dẫn object trong cây LDAP |
| GUID | `00000000-0000-4000-8000-000000001101` | Định danh ổn định theo object trong mô hình fixture |

SID của user thường kết thúc bằng RID; `512` là RID quen thuộc của Domain Admins trong domain. DN có thể đổi khi object được di chuyển hoặc đổi tên. GUID không phải SID và DN không phải đường dẫn filesystem. Trong code, `ObjectId` là newtype riêng để không truyền nhầm tên hiển thị vào một tham chiếu đồ thị.

Fixture dùng chuỗi SID giả trong miền `S-1-5-21-…` được chọn cho lab và ID `OU-…`/`GPO-…` riêng cho container/policy. Không dùng chúng để nhận diện object trên hệ thống thật.

### 2.3 Site và replication

**Site** mô tả cấu trúc mạng, thường liên kết subnet và vị trí vật lý, giúp client chọn DC phù hợp và giúp tối ưu replication. Site không phải OU, không phải security group và không phải trust.

**Replication** đồng bộ dữ liệu directory giữa các DC. Ở mức nền tảng:

- replication trong site và giữa site có topology/schedule khác nhau;
- một thay đổi có thể chưa xuất hiện đồng đều tại mọi DC ngay lập tức;
- độ trễ replication có thể làm hai snapshot khác nhau mà không ai đang “nói sai”;
- quyền replication trên object domain là dữ liệu ACL nhạy cảm, nhưng chương này không triển khai replication RPC.

Crate chỉ gắn nhãn `SYNTHETIC-SITE-A` cho object để minh họa inventory. Nó không mô phỏng KCC, topology, USN hay replication thật.

### 2.4 Bản đồ đối tượng trong fixture `MockADMapper::standard()`

Để mọi truy vấn LDAP, Kerberos, GPO, ACL và graph ở các phần sau có thể đối chiếu trên một bức ảnh nhất quán, bảng dưới đây tóm tắt toàn bộ **17 object** của `MockADMapper::standard()` sau khi `validated()` sắp xếp theo `ObjectId`:

| `ObjectId` | `ObjectKind` | Tên (`name`) | `DistinguishedName` | Ghi chú mô hình |
|---|---|---|---|---|
| `OU-00000001` .. `OU-00000004` | `OrganizationalUnit` | `Users`, `Groups`, `Workstations`, `Services` | `OU=...,DC=lab,DC=example` | 4 container thuộc `lab.example`, owner `...-512` |
| `S-1-5-21-1000...-512` | `Group` (`Global`) | `Domain Admins` | `CN=Domain Admins,OU=Groups,DC=lab,DC=example` | Chủ sở hữu mặc định nhiều object trong fixture |
| `S-1-5-21-1000...-1000` | `DomainController` | `DC01` | `CN=DC01,OU=Workstations,DC=lab,DC=example` | Gắn `site: SYNTHETIC-SITE-A` |
| `S-1-5-21-1000...-1101` | `User` | `alice` | `CN=alice,OU=Users,DC=lab,DC=example` | Member trực tiếp của `Helpdesk` |
| `S-1-5-21-1000...-1102` | `User` | `bob` | `CN=bob,OU=Users,DC=lab,DC=example` | Member trực tiếp của `Cycle A` |
| `S-1-5-21-1000...-2101`, `2102` | `Group` (`Global`) | `Helpdesk`, `IT Operations` | `CN=...,OU=Groups,DC=lab,DC=example` | Chuỗi `alice → Helpdesk → IT Operations` |
| `S-1-5-21-1000...-2103`, `2104` | `Group` (`Global`) | `Cycle A`, `Cycle B` | `CN=...,OU=Groups,DC=lab,DC=example` | Dữ liệu kiểm thử chu trình `Cycle A ↔ Cycle B` |
| `S-1-5-21-1000...-3101` | `Computer` | `WS01` | `CN=WS01,OU=Workstations,DC=lab,DC=example` | Target của `IT Operations` (`GenericAll` inherited) |
| `S-1-5-21-1000...-4101` | `ServiceAccount` | `svc-web` | `CN=svc-web,OU=Services,DC=lab,DC=example` | Giữ 2 SPN: `HTTP/web.lab.example` và `HTTP/web` |
| `S-1-5-21-1000...`, `2000...`, `3000...` | `Domain` | `LAB`, `CHILD`, `OTHER` | `DC=lab,...` · `DC=child,DC=lab,...` · `DC=other,...` | 3 phân vùng domain trong forest tổng hợp |

Lưu ý chi tiết quan trọng cho bước phân trang LDAP ở §6.3: có đúng **16 object** thuộc hậu tố `DC=lab,DC=example` (vì `DC=child,DC=lab,DC=example` cũng nằm dưới hậu tố này), còn `OTHER` (`DC=other,DC=example`) nằm ở một tree khác trong cùng forest.

---

## 3. Object, group và OU

### 3.1 Các loại object trong fixture

| `ObjectKind` | Vai trò | Điểm cần nhớ |
|---|---|---|
| `User` | Danh tính người dùng tổng hợp | Group membership ảnh hưởng quyền hiệu lực |
| `Group` | Tập hợp principal | Có scope và có thể nesting |
| `Computer` | Danh tính máy trạm/máy chủ | Cũng là security principal, không chỉ là thiết bị |
| `ServiceAccount` | Account gắn dịch vụ | SPN nối dịch vụ với account trong Kerberos |
| `DomainController` | DC tổng hợp | Là computer đặc biệt trong directory |
| `OrganizationalUnit` | Container cây directory | Không phải security group |
| `Domain` | Gốc phân vùng domain | Có ACL và các quan hệ mức domain |

### 3.2 Group scope và nesting

Ba scope nền tảng là **Domain Local**, **Global** và **Universal**. Nói ở mức mô hình: Global thường gom principal cùng domain, Domain Local thường được gán quyền tại tài nguyên, Universal có thể phục vụ ngữ cảnh nhiều domain trong forest. Quy tắc nesting và phạm vi sử dụng chi tiết còn phụ thuộc functional level và loại thành viên; không nén toàn bộ thành khẩu quyết “scope nào cũng như nhau”.

Nesting tạo membership gián tiếp:

```text
alice → Helpdesk → IT Operations
```

Nếu ACL cho `IT Operations` một right thì phân tích quyền của `alice` phải mở rộng cả nhóm gián tiếp. `effective_groups` dùng stack và `BTreeSet` đã visited. Một chu trình `Cycle A ↔ Cycle B` được cố ý đưa vào fixture như **dữ liệu xấu để kiểm thử thuật toán**, không phải cấu hình được khuyến nghị hay khẳng định rằng mọi AD đều chấp nhận chu trình như vậy.

### 3.3 OU khác group

- **OU** là container để tổ chức object và gắn GPO.
- **Group** là security principal để gom membership và nhận quyền.
- Đặt user trong `OU=Users` không làm user thành viên của group `Users`.
- DN suffix giúp xác định object nằm dưới container nào, nhưng không tự tạo `MemberOf` edge.

Đây là lý do `DirectorySnapshot` giữ `memberships` tách khỏi cây DN.

### 3.4 Dấu vết trạng thái: `effective_groups` trên chuỗi lồng nhau và chu trình

Trong `DirectorySnapshot::effective_groups(member)`, thuật toán khởi tạo `visited = {member}`, `stack = [member]`, `groups = {}`, rồi dùng `stack.pop()` để duyệt mở rộng từng bậc cha trước khi gọi `groups.remove(member)` ở cuối hàm:

| Trường hợp | Bước | `current` (`pop`) | Nhóm kề trong `memberships` | `visited` sau bước | `groups` tích luỹ |
|---|---|---|---|---|---|
| **`alice` (`...-1101`)** | 1 | `alice` | `[Helpdesk]` | `{alice, Helpdesk}` | `{Helpdesk}` |
| | 2 | `Helpdesk` | `[IT Operations]` | `{alice, Helpdesk, IT Operations}` | `{Helpdesk, IT Operations}` |
| | 3 | `IT Operations` | `[]` | `{alice, Helpdesk, IT Operations}` | `{Helpdesk, IT Operations}` |
| **`Cycle A` (`...-2103`)** | 1 | `Cycle A` | `[Cycle B]` | `{Cycle A, Cycle B}` | `{Cycle B}` |
| | 2 | `Cycle B` | `[Cycle A]` | `Cycle A` đã nằm trong `visited` → bỏ qua | `{Cycle B}` |

Bằng chứng ở dòng cuối giải thích ngay bài kiểm thử `group_cycle_terminates_and_does_not_add_self`: nhờ `visited` được gieo sẵn `member` ngay từ đầu và `groups.remove(member)` ở cuối, `effective_groups(&cycle_a)` chỉ trả về `{Cycle B}` — không lặp vô hạn và không tự coi `Cycle A` là nhóm cha mới của chính nó.

---

## 4. GPO: chính sách theo vị trí và điều kiện áp dụng

Một Group Policy Object có thể được link tới site, domain hoặc OU. Trong subset của crate, `GpoLink` gắn policy với DN của container và có hai cờ:

- `enabled`: link có được bật không;
- `enforced`: link có vượt qua block inheritance trong mô hình không.

Security filter được snapshot resolve thành danh sách `ObjectId` được phép áp dụng. Danh sách rỗng trong fixture nghĩa là không có giới hạn thêm trong mô hình. Hệ thống thật còn liên quan quyền **Read/Apply Group Policy**, WMI filter, thứ tự xử lý và precedence giữa nhiều policy; crate không giả vờ mô phỏng hết.

```text
Domain policy ─┐
               ├─ kế thừa xuống OU Workstations ─► WS01
OU policy ─────┘         ▲
                         └─ block inheritance chặn policy thường từ trên xuống,
                            nhưng không chặn link trực tiếp tại OU hoặc enforced link
```

`effective_gpos` trả về policy theo thứ tự `ObjectId` ổn định để test tái lập. Đây **không phải** thứ tự ưu tiên GPO của Windows. Muốn kết luận policy cuối cùng trên host thật cần Resultant Set of Policy và dữ liệu triển khai tương ứng.

### 4.1 Dấu vết đánh giá `effective_gpos` khi bật Block Inheritance

Trong `DirectorySnapshot::effective_gpos(&WS01)`, `object.dn.parent()` trả về `location = OU=Workstations,DC=lab,DC=example` có độ dài `3` thành phần RDN. Khi `blocked_inheritance_ous` chứa `OU=Workstations,DC=lab,DC=example`, điều kiện chặn một `link` trong code là:

`let blocked = self.blocked_inheritance_ous.iter().any(|ou| location.within(ou) && ou.components.len() > link.ou.components.len());`

Theo sau là kiểm tra `!blocked || link.enforced`. Bảng dấu vết sau giải thích từng policy áp lên `WS01` (`...-3101`) trong test `blocked_inheritance_preserves_direct_and_enforced_links`:

| GPO | Vị trí link (`link.ou`) | Số RDN của `link.ou` | `enabled` / `enforced` | `security_filter` | `blocked` (`3 > len`) | Kết quả cuối |
|---|---|---|---|---|---|---|
| `GPO-00000001` (`Synthetic Workstation Baseline`) | `OU=Workstations,DC=lab,DC=example` | `3` | `true` / `false` | `[WS01]` (khớp) | `false` (`3 > 3` sai) | **Áp dụng** (link trực tiếp tại OU bị chặn) |
| `GPO-00000002` (`Synthetic Enforced Audit Policy`) | `DC=lab,DC=example` | `2` | `true` / `true` | `[]` (mở) | `true` (`3 > 2` đúng) | **Áp dụng** (vượt qua nhờ `enforced = true`) |
| `GPO-00000003` (`Synthetic Normal Domain Policy`) | `DC=lab,DC=example` | `2` | `true` / `false` | `[]` (mở) | `true` (`3 > 2` đúng) | **Bị chặn** (kế thừa từ trên xuống và không enforced) |

Ngược lại, chỉ cần tắt cờ `enabled = false` trên `GPO-00000001` (`disabled_gpo_link_is_not_applied`), số GPO hiệu lực trên `WS01` giảm từ `2` xuống `1` dù `security_filter` vẫn liệt kê `WS01`.

---

## 5. Trust: xác thực qua ranh giới không đồng nghĩa quyền quản trị

Một trust có hai domain, chiều và tính transitive. Cách dễ nhầm nhất là đọc ngược chiều:

- **Outbound trust từ `lab.example` tới `partner.example`**: `lab.example` tin `partner.example`; identity phía partner có thể xác thực vào tài nguyên phía lab, tùy cấu hình và authorization tiếp theo.
- **Inbound trust** mô tả chiều ngược lại theo góc nhìn của domain đang xét.
- **Bidirectional** gồm cả hai chiều.
- **Transitive** cho phép xét khả năng đi qua nhiều chặng trust theo loại trust; không phải phép cộng quyền.

Fixture chứa bốn record: outbound non-transitive tới `partner.example`, inbound non-transitive từ góc nhìn `lab.example` với `vendor.example`, và hai trust bidirectional/transitive cho child domain `child.lab.example` cùng tree root `other.example`. Các test kiểm tra cả hai chiều xác thực; chúng không tạo edge quyền quản trị.

`Trust::permits_authentication(identity_domain, resource_domain)` chỉ trả lời một câu hỏi về chiều xác thực trên record tổng hợp. Nó không trả lời:

- identity có được log on vào máy cụ thể không;
- identity có thuộc group có quyền trên resource không;
- SID filtering hoặc các điều kiện triển khai khác ra sao;
- có path admin hay không.

Vì vậy `AdGraph::from_snapshot` không phát sinh edge `AdminTo` từ trust. Muốn có path bảo mật, phải có group/ACL/ownership evidence riêng và phải kiểm tra precondition ở từng bước.

### 5.1 Bảng chân trị kiểm chứng 4 bản ghi Trust trong fixture

| Record (`source` → `target`) | `direction` | `transitive` | `permits_authentication(id, res)` trả `true` khi nào? | Edge quản trị sinh ra trong `AdGraph`? |
|---|---|---|---|---|
| `lab.example` ↔ `partner.example` | `Outbound` | `false` | `id = partner.example`, `res = lab.example` (`lab` tin `partner`) | **0 edge** |
| `lab.example` ↔ `vendor.example` | `Inbound` | `false` | `id = lab.example`, `res = vendor.example` (`vendor` tin `lab`) | **0 edge** |
| `lab.example` ↔ `child.lab.example` | `Bidirectional` | `true` | Cả hai chiều giữa `lab.example` và `child.lab.example` | **0 edge** |
| `lab.example` ↔ `other.example` | `Bidirectional` | `true` | Cả hai chiều giữa `lab.example` và `other.example` | **0 edge** |

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng phần mô hình directory, GPO và trust qua ba tình huống dưới đây trước khi bước sang tầng LDAP và Kerberos:

1. Một user `charlie` nằm trong `CN=charlie,OU=Workstations,DC=lab,DC=example` (cùng OU với máy trạm `WS01`). Điều đó có làm `charlie` nhận quyền `GenericAll` từ `IT Operations` lên `WS01`, hay tự trở thành thành viên nhóm `Workstations` không?
2. Nếu `OU=Workstations,DC=lab,DC=example` bật `Block Inheritance`, vì sao `GPO-00000001` (gắn trực tiếp tại `OU=Workstations`, `enforced = false`) vẫn được giữ lại, trong khi `GPO-00000003` (gắn tại `DC=lab,DC=example`, `enforced = false`) bị chặn?
3. Giả sử `lab.example` có một `Outbound` trust tới `partner.example` (`transitive = false`). Một account thuộc `lab.example` có dùng trust đó để xác thực sang tài nguyên của `partner.example` được không, và `AdGraph::from_snapshot` có thêm cạnh nối sang `Domain Admins` không?

- **Phân tích**:
  1. Không. `OU` chỉ là container tổ chức cây LDAP để gắn GPO; `DirectorySnapshot` tách rời hoàn toàn `dn` khỏi `memberships` và `acls`. Muốn có quyền gián tiếp qua nhóm phải có bản ghi `GroupMembership` tường minh trong `memberships`.
  2. Trong `effective_gpos`, điều kiện chặn kiểm tra `ou.components.len() > link.ou.components.len()`. Với `OU=Workstations,DC=lab,DC=example` (`len = 3`), một link gắn trực tiếp ở chính OU đó (`len = 3`) cho `3 > 3` là `false` nên không bị chặn. Link gắn ở domain root (`len = 2`) cho `3 > 2` là `true`, nên chỉ vượt qua được khi `link.enforced == true` (như `GPO-00000002`).
  3. Không được ở cả hai vế. Trong `Trust::permits_authentication`, `Outbound` từ `lab.example` tới `partner.example` có nghĩa là `lab.example` tin `partner.example`, nên chỉ `identity_domain = partner.example` mới được xác thực vào `resource_domain = lab.example`, chứ không đi chiều ngược lại. Đồng thời `AdGraph::from_snapshot` không đọc `snapshot.trusts` để phát sinh bất kỳ edge `AdminTo` hay `GenericAll` nào.
</details>

---

## 6. LDAP subset: DN, attribute, scope, filter và paging

### 6.1 DN parser phải từ chối dữ liệu sai

DN của fixture dùng các RDN `CN`, `OU`, `DC`, ví dụ:

```text
CN=svc-web,OU=Services,DC=lab,DC=example
```

`DistinguishedName::parse` nhận thứ tự `CN → OU → DC`, bắt buộc ít nhất một `DC`, giữ nguyên chữ hoa/thường khi hiển thị nhưng chuẩn hóa domain về lowercase. Nó từ chối giá trị rỗng, key lạ, trailing comma và escape chưa được hỗ trợ.

Đây là **subset có chủ đích**, không phải parser RFC 4514 hoàn chỉnh: không multi-valued RDN, quoted value, UTF-8 escape đầy đủ hay mọi attribute type. Từ chối dữ liệu ngoài subset an toàn hơn parse đại thành một DN khác.

### 6.2 Attribute là đa giá trị

`AdObject::attributes` tạo map deterministic từ snapshot. Ví dụ `servicePrincipalName` có thể có nhiều giá trị và `memberOf` chứa DN của các group trực tiếp. Matching trong mock so sánh ASCII case-insensitive để bài tập dễ đọc; LDAP thật dùng matching rule theo schema, không phải mọi attribute đều cùng quy tắc.

Một filter tìm user có SPN:

```text
(&(objectClass=user)(servicePrincipalName=*))
```

AST được biểu diễn bằng enum:

```rust
#[derive(Debug, PartialEq, Eq)]
enum Filter {
    Present(String),
    Equality(String, String),
    And(Vec<Filter>),
    Or(Vec<Filter>),
    Not(Box<Filter>),
}

fn main() {
    let service_users = Filter::And(vec![
        Filter::Equality("objectClass".into(), "user".into()),
        Filter::Present("servicePrincipalName".into()),
    ]);
    let Filter::And(children) = &service_users else {
        unreachable!();
    };
    assert_eq!(children.len(), 2);
}
```

Parser recursive descent hỗ trợ `&`, `|`, `!`, equality và presence. Dấu `*` chỉ được chấp nhận khi đứng một mình cho presence; substring filter nằm ngoài subset. `\xx` được decode theo byte cho filter value, còn escape DN là cú pháp riêng không được đem sang áp dụng máy móc.

### 6.3 Scope và paged iterator

| Scope | Điều kiện trong snapshot |
|---|---|
| `Base` | Chỉ object có DN bằng base |
| `OneLevel` | Object có parent DN bằng base |
| `Subtree` | Base và mọi object có suffix DN dưới base |

Base lookup, `Base`, `OneLevel` và `Subtree` dùng cùng phép so sánh RDN theo ASCII case-insensitive. Vì vậy `ou=users,dc=LAB,dc=Example` vẫn chọn đúng `OU=Users,DC=lab,DC=example`; test kiểm tra cả ba scope với base đổi hoa/thường. Đây là quy ước của subset, không phải tuyên bố mọi attribute LDAP đều có cùng matching rule.

`paged_search` trả `PagedEnumeration`, mỗi lần `next()` cho một `Vec<&AdObject>`. Page size bằng 0 là lỗi; page cuối được trả đúng phần còn lại và iterator sau đó kết thúc. Vì snapshot không đổi trong lúc duyệt, mock không cần cookie. Paging LDAP thật cần cookie và phải xử lý dữ liệu thay đổi giữa các trang.

### 6.4 Dấu vết cơ học: Parser DN, FilterParser escape và PagedEnumeration

Để thấy rõ cách parser và bộ lọc vận hành trên dữ liệu biên, hãy lần theo ba bước thực thi trực tiếp trong `code/ch107/src/main.rs`:

1. **Khóa thứ tự RDN trong `DistinguishedName::parse`**: biến `previous_rank` bắt đầu ở `0` và tăng đơn điệu theo thứ tự `CN (0) → OU (1) → DC (2)` (trong đó `CN` chỉ được xuất hiện tại `index == 0`). Do đó `CN=Alice,OU=Users,DC=LAB,DC=Example` hợp lệ, còn `DC=lab,OU=Users` (giảm từ `2` xuống `1`), `CN=Alice,CN=Bob,DC=lab` (lặp `CN` ở `index = 1`) hay `CN=A\,B,DC=lab` (chứa ký tự `\` bị chặn ở subset) đều trả `DirectoryError::InvalidDistinguishedName`.
2. **Giải mã hex `\xx` và cây boolean trong `FilterParser`**: xét filter từ bài test `boolean_not_or_and_hex_escape_work`:

```text
(&(|(sAMAccountName=alice)(sAMAccountName=bob))(!(sAMAccountName=\62ob)))
```

| Con trỏ (`cursor`) | Token parser đọc được | Hành động với AST / giá trị giải mã |
|---|---|---|
| `0..2` | `(&` | Mở nút `LdapFilter::And`, lặp đọc các con bắt đầu bằng `(` |
| `2..46` | `(|(sAMAccountName=alice)(sAMAccountName=bob))` | Tạo `Or([Equality("samaccountname","alice"), Equality("samaccountname","bob")])` |
| `46..72` | `(!(sAMAccountName=\62ob))` | Tạo `Not(...)`; `decode_ldap_value` giải mã `\62` thành byte `0x62` (`'b'`) → `"bob"` |
| `72` | `)` | Đóng `And`; kiểm tra `cursor == bytes.len()` để chặn ký tự thừa |

Khi áp filter này với `base = OU=Users,DC=lab,DC=example` và `SearchScope::OneLevel`, chỉ có `alice` khớp vì `bob` bị nhánh `Not` loại bỏ (còn bản thân container `OU=Users` bị `OneLevel` loại vì `parent()` của nó là `DC=lab,DC=example`).
3. **Phân trang `paged_search(..., page_size = 5)` trên `DC=lab,DC=example`**: trong 17 object của fixture, `OTHER` (`DC=other,DC=example`) không thỏa `within("DC=lab,DC=example")`. 16 object còn lại (đã được `validated()` sort theo `ObjectId`) được cắt đều thành 4 trang: `[5, 5, 5, 1]`, rồi lần gọi `next()` thứ năm trả `None` — kết thúc vòng đời iterator không dư trang rỗng.

---

## 7. Kerberos: ticket là dữ kiện của flow, không phải “chìa khóa admin”

### 7.1 Hai exchange nền tảng

1. **AS-REQ → AS-REP:** client yêu cầu Authentication Service; pre-authentication được kiểm tra theo policy; response chứa TGT và phần dành cho client.
2. **TGS-REQ → TGS-REP:** client trình TGT để yêu cầu service ticket cho một SPN; response chứa ticket dành cho service và phần phiên dành cho client.
3. Client sau đó xác thực tới service bằng AP exchange phù hợp. Chương này dừng ở mô hình cấp service ticket.

Trong TGS-REQ, **PA-TGS-REQ chứa AP-REQ**, và AP-REQ gồm TGT cùng authenticator. Nó không chứa AS-REP. Crate thể hiện trực tiếp bằng `PaTgsReq { ap_req: ApReq }` để cấu trúc kiểu giúp tránh nhầm message.

```text
AS-REQ(client, realm, pre-auth giả)
       │ MockKerberosKdc kiểm tra client + proof tổng hợp
       ▼
AS-REP(TGT tổng hợp)
       │
       ▼
TGS-REQ(PA-TGS-REQ(AP-REQ(TGT, authenticator)), SPN)
       │ kiểm tra realm, client, TicketKind::Tgt và SPN tồn tại
       ▼
TGS-REP(service ticket tổng hợp)
```

### 7.2 SPN và service ticket

**Service Principal Name (SPN)** như `HTTP/web.lab.example` giúp chọn service account tương ứng. Một account có thể có nhiều SPN; inventory phải giữ một row cho mỗi SPN thay vì gộp thành chuỗi khó kiểm tra. Duplicate SPN trên deployment thật là dữ liệu cần điều tra; fixture dùng map deterministic và không triển khai duplicate detection cho directory thật.

Service ticket không chứng minh client là Domain Admin. Nó là kết quả của một exchange cho service cụ thể. Ngược lại, có SPN cũng không tự động nghĩa account có password yếu, quyền cao hay đang chạy dịch vụ đáng tin.

`EncryptionType::protocol_id` giữ các giá trị protocol cần phân biệt: DES-CBC-CRC = **1**, AES256-CTS-HMAC-SHA1-96 = **18**, RC4-HMAC = **23**, RC4-HMAC-EXP = **24**. RC4-HMAC thuộc RFC **4757**. Các số này là metadata, không phải lựa chọn khuyến nghị triển khai mới.

### 7.3 Mock không phải Kerberos implementation

`SyntheticTicket` chỉ có kind, realm, client, service, SPN, etype, nhãn phiên bắt đầu `SYNTHETIC-` và evidence. Không có ASN.1 encoding, key derivation, encryption, password, hash, nonce crypto hoặc ticket bytes. `SYNTHETIC-PREAUTH-OK` là marker kiểm thử, không phải credential. Chương 101 mới là nơi đối chiếu cơ chế mật mã; lab này tập trung vào quan hệ và validation.

### 7.4 Sơ đồ tuần tự và dấu vết trạng thái trong `MockKerberosKdc`

```mermaid
sequenceDiagram
    participant C as Client (alice / ...-1101)
    participant KDC as MockKerberosKdc (LAB.EXAMPLE)
    participant Svc as Target SPN (svc-web / ...-4101)

    C->>KDC: AsReq { client: alice, realm: "LAB.EXAMPLE", pre_auth: "SYNTHETIC-PREAUTH-OK" }
    KDC->>KDC: Kiểm tra realm + clients.contains(alice) + proof hợp lệ
    KDC-->>C: AsRep { tgt: SyntheticTicket(Tgt, "krbtgt/LAB.EXAMPLE", etype=18) }
    C->>KDC: TgsReq { PaTgsReq(ApReq(tgt, Authenticator)), requested_spn: "http/WEB.lab.example" }
    KDC->>KDC: Kiểm tra TicketKind::Tgt + realm + tgt.client == auth.client + services["http/web.lab.example"]
    KDC-->>C: TgsRep { service_ticket: SyntheticTicket(Service, svc-web, etype=18) }
    Note over C,Svc: ServiceTicket chỉ chứng minh đã giải quyết xong exchange cho SPN, không phải quyền admin.
```

Bảng dưới đây ghi lại các nhánh thành công và từ chối được kiểm chứng trực tiếp bởi 6 unit test Kerberos trong `code/ch107/src/main.rs`:

| Thao tác đầu vào | Kiểm tra tại KDC (`as_exchange` / `tgs_exchange`) | Kết quả / Biến thể `KerberosError` |
|---|---|---|
| `AsReq` có `pre_authentication: None` | Thiếu dữ liệu pre-authentication | `Err(KerberosError::PreAuthenticationRequired)` |
| `TgsReq` với `requested_spn: "http/WEB.lab.example"` | Chuẩn hóa SPN lowercase khớp `"HTTP/web.lab.example"` của `svc-web` | `Ok(TgsRep)` với `TicketKind::Service`, `service = "...-4101"` |
| `TgsReq` với `requested_spn: "HTTP/missing.lab.example"` | Tra `self.services` không có SPN | `Err(KerberosError::UnknownServicePrincipal(...))` |
| Nhét `Service` ticket vào `ApReq.ticket` rồi gọi `tgs_exchange` | `tgt.kind != TicketKind::Tgt` | `Err(KerberosError::TicketKindMismatch { expected: Tgt, actual: Service })` |
| `TGT.client = alice` nhưng `Authenticator.client = bob` | `tgt.client != ap_req.authenticator.client` | `Err(KerberosError::ClientMismatch)` |

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng luồng LDAP subset và máy trạng thái Kerberos qua ba câu hỏi sau:

1. Vì sao `LdapFilter::parse("(name=alice*)")` và `LdapFilter::parse("(name=\\00)")` đều bị từ chối trong khi `(&(objectClass=user)(servicePrincipalName=*))` lại hợp lệ?
2. Khi chạy `paged_search` với `base = DC=lab,DC=example`, `scope = Subtree` và `page_size = 5`, tại sao số bản ghi trả về lại là `16` chứ không phải `17` object có trong `MockADMapper::standard()`?
3. Trong `TgsReq`, thành phần `PA-TGS-REQ` bọc cấu trúc gì, và nếu một caller vô tình truyền một `SyntheticTicket` có `kind == TicketKind::Service` thay cho TGT vào `TgsReq`, `MockKerberosKdc::tgs_exchange` phản ứng như thế nào?

- **Phân tích**:
  1. Subset của `FilterParser` chỉ cho phép ký tự `*` đứng **một mình** (`encoded == b"*"`) để biểu diễn `LdapFilter::Present`; dấu `*` xuất hiện kèm ký tự khác bị coi là substring filter ngoài phạm vi và trả `LdapError::UnsupportedSubstring`. Còn `decode_ldap_value` từ chối byte giải mã `0x00` bằng `LdapError::InvalidEscape` để ngăn chuỗi chứa NUL.
  2. Fixture có 17 object thuộc 3 domain: `LAB` (`DC=lab,DC=example`), `CHILD` (`DC=child,DC=lab,DC=example`) và `OTHER` (`DC=other,DC=example`). Phép kiểm tra `within` đối chiếu hậu tố RDN, nên `CHILD` nằm dưới `DC=lab,DC=example` (tổng 16 object, chia thành 4 trang `[5, 5, 5, 1]`), còn `OTHER` thuộc một tree khác nên bị loại khỏi tập kết quả.
  3. Theo RFC 4120 (và `AGENTS.md` §5), `PA-TGS-REQ` chứa **`AP-REQ`** gồm TGT và `Authenticator` (tuyệt đối không chứa `AS-REP`), được mô hình hóa tường minh qua `PaTgsReq { ap_req: ApReq }`. Nếu truyền nhầm vé `TicketKind::Service`, `tgs_exchange` bắt ngay `tgt.kind != TicketKind::Tgt` và trả về `Err(KerberosError::TicketKindMismatch { expected: TicketKind::Tgt, actual: TicketKind::Service })`.
</details>

---

## 8. ACL, object owner và trạng thái Unknown

### 8.1 ACE trong mô hình

Mỗi `AclEntry` gồm principal, target, `AccessRight`, `Allow`/`Deny`, cờ inherited và evidence. Các right gồm:

- `GenericRead`, `GenericAll`;
- `WriteDacl`, `WriteOwner`;
- `ForceChangePassword`;
- `ReplicationGetChanges`, `ReplicationGetChangesAll`.

Tên right mô tả dữ liệu đầu vào. Chương này không thực hiện thao tác đổi password, sửa DACL, chiếm ownership hay replication.

### 8.2 Evaluation có giới hạn rõ ràng

`access_decision` mở rộng principal bằng effective groups rồi tìm ACE khớp cả target và right:

1. Có `Deny` phù hợp → `Denied`.
2. Không có deny nhưng có `Allow` phù hợp → `Allowed`.
3. Không có ACE phù hợp → `Unknown`, kèm evidence rỗng.

Quy tắc deny-ưu-tiên là quy tắc của subset. Windows security descriptor thật còn có thứ tự ACE, inheritance/protection, object-specific rights, mandatory integrity và nhiều điều kiện khác. Snapshot của crate giả định ACL đã được resolve; cờ `inherited` là provenance, không phải engine tự tính inheritance từ container.

Fixture có cả ACE inherited `IT Operations → WS01` cho `GenericAll`, explicit deny của `Helpdesk` trên service account và `ReplicationGetChangesAll` của `Domain Admins` trên domain root. Test kiểm tra inherited evidence và các loại ACE; replication right được giữ trong inventory nhưng không tự biến thành graph action hay thao tác replication.

**Object owner không đồng nghĩa GenericAll.** Ownership có ý nghĩa bảo mật riêng và cần phân tích đúng cơ chế Windows, nhưng mock không suy từ `owner` sang mọi `AccessRight`. Nó chỉ tạo `Owns` edge có nguồn.

`Unknown` cũng không đồng nghĩa `Denied`: nó nói rằng snapshot thiếu dữ liệu để kết luận. Báo cáo phải ghi cần bổ sung ACL/effective token/group membership nào thay vì tô màu một giả định thành fact.

### 8.3 Dấu vết trạng thái đánh giá `access_decision`

| Truy vấn `(principal, target, right)` | Tập `principals` mở rộng | ACE khớp trong `snapshot.acls` | Kết quả `AccessDecision` |
|---|---|---|---|
| `(alice, WS01, GenericAll)` | `{alice, Helpdesk, IT Operations}` | `IT Operations → WS01` (`Allow`, `inherited: true`) | `Allowed` kèm provenance `"synthetic ACE inherited from Workstations OU"` |
| `(alice, Domain Admins, WriteDacl)` | `{alice, Helpdesk, IT Operations}` | Không có ACE nào khớp target/right | `Unknown` với `evidence = []` (không tự coi là `Denied` hay `Allowed`) |
| `(Domain Admins, svc-web, GenericRead)` | `{Domain Admins}` | Chỉ có quan hệ `owner = Domain Admins`, không có ACE `GenericRead` | `Unknown` (ownership tạo `EdgeKind::Owns`, không tự tạo right ACL) |
| `(alice, svc-web, ForceChangePassword)` *(khi test thêm `Allow` cho `IT Operations`)* | `{alice, Helpdesk, IT Operations}` | Có cả `Helpdesk → svc-web (Deny)` lẫn `IT Operations → svc-web (Allow)` | `Denied` (nhánh `denies` được kiểm tra trước `allows`) |

---

## 9. BloodHound-style typed graph và DFS có phanh

### 9.1 Graph là bản trình bày của evidence

`AdGraph` có `BTreeMap<ObjectId, AdNode>` và `Vec<AdEdge>`. Node giữ loại object; edge có `from`, `to`, `EdgeKind` và `Evidence`. Các edge trong fixture:

| Edge | Nguồn quan hệ |
|---|---|
| `MemberOf` | `GroupMembership` trực tiếp |
| `Owns` | owner attribute |
| `GenericAll` | effective allow ACL tương ứng |
| `WriteDacl`, `WriteOwner`, `ForceChangePassword` | effective allow ACL tương ứng |

`GenericRead` và replication right được giữ trong ACL/inventory nhưng không tự biến thành graph action ở chương nền tảng này. Snapshot được validate trước: ID phải duy nhất, DN không trùng, reference thiếu phải báo lỗi và evidence không được rỗng. Parser không tự tạo object “ma” để làm path đẹp hơn.

Graph cũng giữ các deny ACE gốc. Khi bắt đầu từ một user, DFS mở rộng effective principals của user đó và không cho phép một group `Allow` khác vô hiệu hóa `Deny` phù hợp. Nếu không, chuỗi `user → group có Allow → target` sẽ tạo ra một con đường vòng sai chỉ để lách deny. `AttackPath::validate` áp dụng cùng kiểm tra này thay vì chỉ so khớp hình dạng edge.

Đây là mô hình lấy cảm hứng từ graph enumeration, không phải BloodHound collector, schema tương thích hay công cụ truy vấn AD.

### 9.2 DFS dùng stack tường minh

`find_path(start, goal, max_depth)` dùng `Vec` làm stack với `pop()`. Mỗi candidate mang:

- node hiện tại;
- path các edge đã đi;
- visited set của **nhánh đó**.

Visited theo nhánh ngăn chu trình mà không để một nhánh thất bại che mất node ở nhánh khác. `max_depth` giới hạn số edge; identity path `start == goal` có 0 edge. DFS không hứa trả path ngắn nhất; nếu cần shortest path, hãy dùng BFS với queue và quy tắc riêng.

```text
alice
  │ MemberOf [synthetic-directory-export]
  ▼
Helpdesk
  │ MemberOf [synthetic-directory-export]
  ▼
IT Operations
  │ GenericAll [synthetic ACE inherited from Workstations OU]
  ▼
WS01
```

`AdGraph::from_snapshot` gọi lại validation trước khi dựng graph, kể cả khi caller chưa tự gọi `validated()`. DFS chỉ đi qua edge có cả hai endpoint là node thật. `AttackPath::validate` đi từ `start`, kiểm tra mọi endpoint trung gian, đối chiếu từng edge với graph và nối `edge.to` thành node kế tiếp. Nó từ chối node “ma”, evidence rỗng, edge bị xóa, edge không liên tiếp và goal sai. `explain()` in quan hệ cùng nguồn; `explain_no_path()` nói rõ có thể do thiếu edge, depth quá nhỏ hoặc dữ liệu chưa biết.

Một path hợp lệ về cấu trúc vẫn chưa phải hành động đã được thực thi. Nó là giả thuyết có evidence để review precondition, detection và remediation.

### 9.3 Dấu vết Stack DFS trên chu trình và cơ chế chặn lách `Deny`

Để thấy chính xác vì sao `AdGraph::find_path` vừa không treo trên chu trình `Cycle A ↔ Cycle B` lại vừa không mở đường vòng lách `Deny`, ta theo dõi hai dấu vết trạng thái trực tiếp từ code:

#### Dấu vết 1: `find_path(&bob, &Domain Admins, 5)` trên chu trình

| Bước | Hành động `stack.pop()` / kiểm tra | `path` (số cạnh) | `visited` của nhánh | Quyết định cho các cạnh đi ra từ `current` |
|---|---|---|---|---|
| **0** | Khởi tạo stack | `0` | `{bob}` | Đẩy `(bob, [], {bob})` vào stack |
| **1** | Pop `bob` (`...-1102`) | `0` | `{bob}` | Có 1 cạnh `bob --MemberOf--> Cycle A`; đẩy `(Cycle A, [e1], {bob, Cycle A})` |
| **2** | Pop `Cycle A` (`...-2103`) | `1` | `{bob, Cycle A}` | Có 1 cạnh `Cycle A --MemberOf--> Cycle B`; đẩy `(Cycle B, [e1, e2], {bob, Cycle A, Cycle B})` |
| **3** | Pop `Cycle B` (`...-2104`) | `2` | `{bob, Cycle A, Cycle B}` | Cạnh `Cycle B --MemberOf--> Cycle A`: `Cycle A ∈ visited` → **chặn vòng lặp**. Cạnh `Cycle B --GenericAll--> Domain Admins`: khớp `goal` → trả về `AttackPath` 3 cạnh |

#### Dấu vết 2: Chặn đường vòng `alice → Helpdesk → IT Operations → svc-web`

Trong test `graph_path_cannot_bypass_explicit_deny_through_another_group`, fixture vốn có `Helpdesk --Deny(ForceChangePassword)--> svc-web`. Nếu ta cấp thêm `IT Operations --Allow(ForceChangePassword)--> svc-web`, bản thân `AdGraph.edges` **vẫn chứa** cạnh `IT Operations --ForceChangePassword--> svc-web` (nên `find_path(&IT Operations, &svc-web, 1)` vẫn tìm thấy đường 1 cạnh cho thành viên khác không dính `Deny`). Tuy nhiên khi xuất phát từ `alice`:

1. `AdGraph::find_path` và `AttackPath::validate` tính `principals = graph.effective_principals(&alice) = {alice, Helpdesk, IT Operations}`.
2. Khi xét cạnh `IT Operations --ForceChangePassword--> svc-web`, hàm `acl_edge_permitted(&principals, edge)` tra lại `self.acl_entries` và thấy bản ghi `Deny` gắn với `Helpdesk ∈ principals` trên cùng `(svc-web, ForceChangePassword)`.
3. Cạnh bị chặn ngay lập tức ở cả lúc tìm kiếm lẫn lúc hậu kiểm (`AttackPath::validate`), nên `find_path(&alice, &svc-web, 5)` trả về `None`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng các bất biến về ACL, ownership và đồ thị tấn công qua ba câu hỏi sau:

1. Vì sao `AdGraph::find_path` lưu một bản sao `BTreeSet<ObjectId>` (`visited`) riêng cho mỗi candidate trên stack thay vì dùng chung một tập `visited` toàn cục cho toàn bộ hàm?
2. Khi test thêm một ACE `Allow(ForceChangePassword)` từ `IT Operations` lên `svc-web`, tại sao `find_path(&IT Operations, &svc-web, 1)` trả về `Some(...)` nhưng `find_path(&alice, &svc-web, 5)` vẫn trả về `None`?
3. Nếu một caller tự đẩy hai `AdEdge` nối qua một `ObjectId` giả (`...-9999`) trực tiếp vào trường `pub edges` của một `AdGraph` đã tạo, `AttackPath::validate` và `find_path` xử lý thế nào?

- **Phân tích**:
  1. Nếu dùng chung một `visited` toàn cục trong DFS có giới hạn `max_depth`, một nhánh đi vòng dài đi qua node `X` ở độ sâu `max_depth` rồi cụt đường sẽ đánh dấu `X` là "đã thăm", làm nhánh ngắn hơn đi qua `X` không bao giờ chạm được tới `goal` trong giới hạn độ sâu. Giữ `visited` theo từng nhánh vừa chặn chu trình trên nhánh đó vừa bảo toàn tính đầy đủ trong `max_depth`.
  2. Vì `alice` là thành viên gián tiếp của cả `Helpdesk` lẫn `IT Operations`. Tập `effective_principals(&alice)` chứa `Helpdesk`, vốn đang mang ACE `Deny(ForceChangePassword)` trên `svc-web`. Hàm `acl_edge_permitted` chặn bất kỳ edge ACL nào bị `Deny` bởi một trong các `effective_principals` của điểm xuất phát (`alice`), nên `alice` không thể mượn đường qua `IT Operations` để lách `Deny` của `Helpdesk`.
  3. Cả `find_path` lẫn `AttackPath::validate` đều kiểm tra `!graph.nodes.contains_key(&edge.from) || !graph.nodes.contains_key(&edge.to)` cho mọi edge (và `AdGraph::from_snapshot` luôn gọi `validated()` trước). Do node `...-9999` không có trong `graph.nodes`, cả hai đều từ chối path qua node "ma" này.
</details>

### 9.4 Đối chiếu Liên Ngôn ngữ, Kiến trúc & Chuẩn mực `Effective Rust 2024`

Khi thiết kế bộ phân tích danh bạ Active Directory và đồ thị đường tấn công, lựa chọn ngôn ngữ quyết định trực tiếp mức độ an toàn trước lỗi định danh, lỗi đệ quy trên chu trình và tính tất định của kết quả kiểm toán:

| Chiều kiến trúc | `Python` (`ldap3` / `BloodHound.py`) | `C# / PowerShell` (`.NET` / `SharpHound`) | `C / C++` (`OpenLDAP` / `Win32 ADSI`) | `Rust 2024` (`ch107` thuần `std`) |
|---|---|---|---|---|
| **Định danh (`SID`, `DN`, `ObjectId`)** | Thường dùng `str` trần cho cả SID, DN và `sAMAccountName`; dễ truyền nhầm tên hiển thị vào hàm tra cứu đồ thị. | `SecurityIdentifier` và `DirectoryEntry` gắn chặt runtime Windows/CLR, khó cô lập thuần bộ nhớ. | Con trỏ `char*` hoặc chuỗi UTF-16 `LPWSTR` dễ lỗi giải phóng bộ nhớ hoặc lệch bảng mã khi tách RDN. | `ObjectId` (newtype) và `DistinguishedName` là kiểu riêng biệt; nhầm `String` bị chặn ngay bởi `E0308`. |
| **Phân tích LDAP Filter & Escape** | Tự nối chuỗi filter dễ mở lỗi LDAP injection nếu quên escape ký tự `\*`, `(`, `)`, `\00`. | Lớp `DirectorySearcher` nhận chuỗi thô, khó giới hạn ngữ pháp subset để dạy và kiểm tra biên. | Parser C thủ công dễ tràn đệm hoặc rò rỉ cây AST khi gặp ngoặc lồng sâu không cân xứng. | `FilterParser` recursive descent tạo enum `LdapFilter`, từ chối substring/NUL bằng `Result<_, LdapError>`. |
| **Thứ tự tất định & Group Nesting** | `set` và thứ tự duyệt `dict` dễ khác nhau giữa các cấu hình hoặc khi serialize lại JSON. | `Dictionary`/`HashSet` phụ thuộc hash seed runtime nếu không chủ động sắp xếp trước khi xuất. | Quản lý mảng kề và tập đã thăm thủ công dễ rò rỉ hoặc kẹt vòng lặp vô hạn nếu thiếu kiểm tra chu trình. | `BTreeMap` / `BTreeSet` kết hợp `validated()` sắp xếp mọi vector và stack DFS giới hạn `max_depth`. |
| **Đánh giá ACL & Thiếu Dữ liệu** | Thiếu ACE hay bị gộp thành `False`/`Denied` trong kịch bản đơn giản, làm che mất khoảng trống thu thập dữ liệu. | Truy vấn Security Descriptor phụ thuộc ngữ cảnh token DC thật; khó phân biệt dữ liệu chưa thu được. | API `Authz` / `AccessCheck` trả mã lỗi hệ điều hành thay vì phân tách trạng thái `Unknown` có cấu trúc. | `AccessStatus::{Allowed, Denied, Unknown}` giữ tường minh `Unknown` kèm `Evidence`; `Owns` tách biệt với quyền ACL. |
| **An toàn phòng lab & Kiểm thử** | Cần giả lập server LDAP hoặc mock network; dễ vô tình gọi socket thật nếu cấu hình trỏ nhầm host. | Cần lab Domain Controller Windows/AD thật hoặc mock interface cồng kềnh. | Cần liên kết thư viện hệ thống (`libldap`, `Kerberos`), khó chạy đồng nhất trên macOS/Linux/Windows. | 100% trong RAM, `0` `unsafe`, `0` network/OS call, `41` unit tests chạy tức thời trên mọi hệ điều hành. |

#### Hộp Đối mẫu (`❌`) vs Chuẩn mực `Effective Rust 2024` (`✅`)

1. **Truyền `String` hoặc tên hiển thị trực tiếp vào hàm đồ thị (`E0308`)**:
   - ❌ **Đối mẫu**: Dùng `&str` chung cho cả `sAMAccountName` (`"alice"`), `DN` và `SID`, rồi gọi `find_path("alice", "WS01", 4)` khiến node không khớp lặng lẽ trả `None`.
   - ✅ **Chuẩn mực**: Bọc bằng newtype `ObjectId::new(...)` và `DistinguishedName::parse(...)` để trình biên dịch bắt mọi nhầm lẫn ở bước kiểm tra kiểu, và bắt lỗi rỗng/ký tự điều khiển ngay tại biên khởi tạo.
2. **Duyệt đệ quy hoặc quên `visited` theo nhánh trên đồ thị có chu trình**:
   - ❌ **Đối mẫu**: Viết đệ quy `dfs(node, goal)` không kiểm tra `visited` (gây `stack overflow` trên `Cycle A ↔ Cycle B`), hoặc dùng chung một `visited` toàn cục làm mất path ngắn hơn trong `max_depth`.
   - ✅ **Chuẩn mực**: Dùng vòng lặp tường minh với `Vec` làm stack (`stack.pop()`), giới hạn `max_depth` và lưu `visited: BTreeSet<ObjectId>` riêng cho từng candidate giống `AdGraph::find_path`.
3. **Đặt `HashMap` / `HashSet` làm cấu trúc lưu trữ chính của snapshot và đồ thị**:
   - ❌ **Đối mẫu**: Lưu `nodes` trong `HashMap<ObjectId, AdNode>` và duyệt trực tiếp — `RandomState` làm thứ tự `spn_inventory()`, `paged_search()` và `find_path()` dao động giữa các lần chạy.
   - ✅ **Chuẩn mực**: Sắp xếp các `Vec` ngay trong `DirectorySnapshot::validated()`, dùng `BTreeMap`/`BTreeSet` cho toàn bộ đồ thị và `effective_groups()`, và khóa tie-breaker tường minh khi đẩy cạnh lên stack DFS.
4. **Biến `Object` thiếu ACE thành `Denied`, hoặc suy `Owns` / `Trust` thành `GenericAll`**:
   - ❌ **Đối mẫu**: Dùng `bool` cho `has_access(...)`, mặc định trả `false` khi không thấy ACE, hoặc tự động sinh cạnh `AdminTo` từ `Trust` và `Owns`.
   - ✅ **Chuẩn mực**: Tách `AccessStatus::Unknown` khỏi `Denied`; chỉ tạo `EdgeKind::Owns` từ `owner`, tuyệt đối không sinh edge quản trị từ `trusts`, và kiểm tra `acl_edge_permitted` chống lách `Deny` ở cả `find_path` lẫn `AttackPath::validate`.
5. **Giữ tham chiếu `&AdObject` xuyên qua lời gọi `&mut DirectorySnapshot` (`E0502`)**:
   - ❌ **Đối mẫu**: Giữ `if let Some(obj) = snapshot.object(&id)` rồi gọi ngay hàm đột biến `snapshot` hoặc lặp sửa `snapshot.objects` trong khi iterator vẫn đang mượn `&snapshot`.
   - ✅ **Chuẩn mực**: Rút `ObjectId` hoặc `Vec<ObjectId>` sở hữu (owned) ra trước để kết thúc borrow bất biến, rồi mới thực hiện đột biến và gọi lại `.validated()` để giữ nguyên toàn bộ bất biến.

---

## 10. Chạy lab và đọc mã nguồn

```bash
cd code
cargo run -p ch107
cargo test -p ch107
cargo clippy -p ch107 --all-targets --locked -- -D warnings
```

Chương trình in số object, effective groups của `alice`, inventory SPN và path `alice → WS01`. Mọi kết quả được sắp xếp bằng `BTreeMap`/`BTreeSet` hoặc key tường minh; không dùng thứ tự `HashMap`, đồng hồ thật, RNG hay dữ liệu môi trường. Tệp [`code/ch107/src/main.rs`](./code/ch107/src/main.rs) (`2.450` dòng Rust 2024 thuần `std`, `#![forbid(unsafe_code)]`, `0` `#![allow(dead_code)]`, `41` unit tests) biên dịch sạch với `-D warnings`.

### 10.1 Bản đồ 9 Phân hệ trong `code/ch107/src/main.rs` (`Section Walkthrough Signposts`)

Thay vì dán nguyên khối tệp nguồn `2.450` dòng vào chương, các mục lý thuyết §2–§9 ánh xạ trực tiếp tới 7 vùng mã nguồn `// ====` cộng với hàm trình diễn `main()` và module kiểm thử `mod tests`:

| Phân hệ trong `main.rs` | Dòng tham chiếu | Kiểu & hàm trọng tâm | Vai trò kiến trúc |
|---|---|---|---|
| **1. Định danh, DN và Object** | `L10–L263` | `ObjectId`, `DnKey`, `DistinguishedName`, `ObjectKind`, `GroupScope`, `Evidence`, `AdObject` | Chuẩn hóa ID/DN subset `CN → OU → DC`, so sánh `within`/`eq_ignore_ascii_case`, sinh thuộc tính đa giá trị (§2, §3, §6.1). |
| **2. Group, Trust, GPO & ACL** | `L264–L367` | `GroupMembership`, `TrustDirection`, `Trust`, `GpoLink`, `Gpo`, `AccessRight`, `AceEffect`, `AclEntry`, `AccessStatus`, `AccessDecision` | Tách biệt container/group/policy/trust và mô hình hóa quyền ba trạng thái `Allowed`/`Denied`/`Unknown` (§3, §4, §5, §8). |
| **3. LDAP Filter & Paging** | `L368–L596` | `LdapFilter`, `LdapError`, `FilterParser`, `decode_ldap_value`, `SearchScope`, `PagedEnumeration` | Parser recursive descent cho `&`, `|`, `!`, equality, presence, escape `\xx` và iterator phân trang (§6.2, §6.3). |
| **4. Snapshot & Validation** | `L597–L899` | `DirectoryError`, `DirectorySnapshot` (`validated`, `object`, `search`, `paged_search`, `effective_groups`, `access_decision`, `spn_inventory`, `effective_gpos`), `SpnRecord` | Chặn node "ma"/trùng ID/DN/thiếu evidence, mở rộng group chịu chu trình và áp rule GPO/ACL (§3.4, §4.1, §8.3). |
| **5. Typed Graph & DFS** | `L900–L1167` | `AdNode`, `EdgeKind`, `AdEdge`, `AdGraph` (`from_snapshot`, `find_path`, `explain_no_path`), `AttackPath` (`validate`, `explain`) | Dựng đồ thị có provenance, thực thi stack DFS giữ visited theo nhánh và kiểm chứng chặn lách `Deny` (§9.1–§9.3). |
| **6. Kerberos Offline** | `L1168–L1410` | `EncryptionType`, `TicketKind`, `SyntheticTicket`, `PreAuthenticationData`, `AsReq`/`AsRep`, `PaTgsReq`, `TgsReq`/`TgsRep`, `KerberosError`, `MockKerberosKdc` | Mô hình hóa trao đổi AS/TGS không crypto, bảo đảm `PA-TGS-REQ` bọc `AP-REQ` và khớp mã etype RFC 4757 (§7). |
| **7. Fixture Tổng hợp** | `L1411–L1680` | `MockADMapper::standard()`, `find_path`, `explain_no_path` | Tạo 17 object thuộc 3 domain, 5 membership (gồm `Cycle A ↔ Cycle B`), 4 ACL, 4 trust và 2 GPO tất định (§2.4). |
| **8. Chương trình Trình diễn** | `L1681–L1715` | `fn main()` | Chạy truy vấn LDAP SPN, đếm `effective_groups`, giải thích path `alice → WS01` và kiểm chứng rule trust. |
| **9. Bộ Kiểm thử Tất định** | `L1717–L2450` | `mod tests` (`41` unit tests) | Kiểm chứng toàn bộ 9 bất biến từ boundary ID/DN, chu trình group, GPO/Trust, LDAP/Kerberos đến path validation (§1.3). |

### 10.2 Bảng lỗi thường gặp

| Triệu chứng | Nguyên nhân | Cách sửa |
|---|---|---|
| `E0308`: expected `&ObjectId`, found `String` | Truyền tên hiển thị vào API định danh | Tạo/kiểm tra `ObjectId::new(...)` và truyền tham chiếu `&ObjectId` |
| `E0599`: method không có trên `MockADMapper` | Gọi nhầm method của `DirectorySnapshot`/`AdGraph` lên `MockADMapper` | Dùng `lab.snapshot` hoặc `lab.graph`, hoặc forwarding method trên `MockADMapper` |
| `E0277`: `std::error::Error` is not satisfied | Tạo error enum/struct mới nhưng quên `impl Display` và `impl Error` | Cài `fmt::Display` cùng `impl Error for ... {}` như `LdapError` và `DirectoryError` |
| `binary_search` trả sai dù object tồn tại | Vec chưa được sort theo đúng `ObjectId` | Gọi `snapshot.validated()` để sắp xếp trước khi tra cứu |
| `E0502`: mutable và immutable borrow chồng nhau | Sửa snapshot trong lúc iterator/tham chiếu `&AdObject` đang mượn | Thu thập `ObjectId` cần đổi, kết thúc borrow rồi mới mutate và validate lại |
| DFS chạy mãi trên chu trình | Không có `visited` hoặc đệ quy không giới hạn | Dùng stack (`Vec::pop()`), `visited` theo nhánh và `max_depth` |
| Path in ra đẹp nhưng validate fail | Tự chế edge hoặc mất thứ tự `from → to` | Chỉ dựng path từ `graph.edges` và giữ evidence |
| Filter hợp lệ ngoài subset bị từ chối | Parser không hỗ trợ substring/extensible/RDN đầy đủ | Mở rộng grammar và tests, không bỏ qua lỗi parse |
| Quyền trả `Unknown` | Snapshot không có ACE phù hợp | Bổ sung evidence; không đổi thành `Allowed` để demo thành công |

### 10.3 Phòng thí nghiệm Chẩn đoán `rustc --edition 2024` (`E0308`, `E0599`, `E0277`, `E0502`)

Hai đoạn mã thu gọn dưới đây tái hiện chính xác bốn lỗi biên dịch hay gặp nhất khi gọi nhầm API hoặc giữ borrow sai vòng đời trong `ch107` (đều đánh dấu `rust,ignore` để minh họa lỗi có chủ đích):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa E0308, E0599, E0277 trong ch107):
struct ObjectId(String);

struct MockADMapper;

impl MockADMapper {
    fn find_path(&self, _start: &ObjectId, _goal: &ObjectId) -> Option<Vec<ObjectId>> {
        None
    }
}

#[derive(Debug)]
struct LdapErrorStub; // cố ý thiếu impl std::fmt::Display và Error

fn render_err<E: std::error::Error>(err: &E) -> String {
    err.to_string()
}

fn main() {
    let mapper = MockADMapper;
    let alice_name = String::from("alice");
    let _ = mapper.find_path(alice_name, &ObjectId("WS01".into()));
    let _ = mapper.effective_groups(&ObjectId("1101".into()));
    let _ = render_err(&LdapErrorStub);
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0308]: mismatched types
  --> ch107_diag1.rs:21:30
   |
21 |     let _ = mapper.find_path(alice_name, &ObjectId("WS01".into()));
   |                    --------- ^^^^^^^^^^ expected `&ObjectId`, found `String`
   |                    |
   |                    arguments to this method are incorrect

error[E0599]: no method named `effective_groups` found for struct `MockADMapper` in the current scope
  --> ch107_diag1.rs:22:20
   |
22 |     let _ = mapper.effective_groups(&ObjectId("1101".into()));
   |                    ^^^^^^^^^^^^^^^^ method not found in `MockADMapper`

error[E0277]: the trait bound `LdapErrorStub: std::error::Error` is not satisfied
  --> ch107_diag1.rs:23:24
   |
23 |     let _ = render_err(&LdapErrorStub);
   |             ---------- ^^^^^^^^^^^^^^ unsatisfied trait bound
```

Tình huống thứ hai minh họa lỗi vay mượn chồng lấn `E0502` khi vừa giữ `&AdObject` từ `snapshot.object(&svc)` vừa sửa `snapshot`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa E0502 khi vừa đọc vừa sửa DirectorySnapshot):
#[derive(Clone, PartialEq, Eq)]
struct ObjectId(String);

struct AdObject {
    id: ObjectId,
    spns: Vec<String>,
}

struct SnapshotStub {
    objects: Vec<AdObject>,
}

impl SnapshotStub {
    fn object(&self, id: &ObjectId) -> Option<&AdObject> {
        self.objects.iter().find(|obj| &obj.id == id)
    }
    fn add_spn(&mut self, id: &ObjectId, spn: String) {
        if let Some(obj) = self.objects.iter_mut().find(|obj| &obj.id == id) {
            obj.spns.push(spn);
        }
    }
}

fn main() {
    let mut snap = SnapshotStub {
        objects: vec![AdObject {
            id: ObjectId("4101".into()),
            spns: vec!["HTTP/web".into()],
        }],
    };
    let svc = ObjectId("4101".into());
    if let Some(obj) = snap.object(&svc) {
        snap.add_spn(&obj.id, "HTTP/web.lab.example".into());
    }
}
```

```text
error[E0502]: cannot borrow `snap` as mutable because it is also borrowed as immutable
  --> ch107_diag2.rs:33:9
   |
32 |     if let Some(obj) = snap.object(&svc) {
   |                        ---- immutable borrow occurs here
33 |         snap.add_spn(&obj.id, "HTTP/web.lab.example".into());
   |         ^^^^^-------^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |         |    |
   |         |    immutable borrow later used by call
   |         mutable borrow occurs here
```

Cách sửa chuẩn: sao chép `let target_id = obj.id.clone();` (hoặc dùng ngay `&svc` đã sở hữu ở ngoài nhánh `if let`), kết thúc borrow bất biến của `snap.object(...)`, rồi mới gọi `snap.add_spn(&target_id, ...)` và `.validated()`.

---

## 11. Bài tập

### Bài 1 — Parse DN và filter có điều kiện

Parse `CN=svc-web,OU=Services,DC=lab,DC=example`, kiểm tra domain là `lab.example`. Sau đó tìm subtree bằng `(&(objectClass=user)(servicePrincipalName=*))` và chứng minh chỉ có `svc-web`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `DistinguishedName::parse`, `LdapFilter::parse` và `DirectorySnapshot::search`. Mọi lỗi của lab đều implement `std::error::Error`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_parse_dn_and_filter() -> Result<(), Box<dyn std::error::Error>> {
    let service_dn = DistinguishedName::parse(
        "CN=svc-web,OU=Services,DC=lab,DC=example",
    )?;
    assert_eq!(service_dn.domain(), "lab.example");
    let lab = MockADMapper::standard();
    let filter = LdapFilter::parse(
        "(&(objectClass=user)(servicePrincipalName=*))",
    )?;
    let found = lab.snapshot.search(
        &DistinguishedName::parse("DC=lab,DC=example")?,
        SearchScope::Subtree,
        &filter,
    )?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].dn, service_dn);
    Ok(())
}
```

</details>

### Bài 2 — Effective group nesting và chu trình

Chứng minh `alice` là member gián tiếp của `IT Operations` nhưng không thuộc `Domain Admins`. Với chu trình, kiểm tra `Cycle A` có thể đi tới `Cycle B` mà kết quả không tự thêm `Cycle A` như một group cha mới.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `is_member_of` cho quan hệ gián tiếp và `effective_groups` để quan sát tập kết quả. `ObjectId::new` trả `Result`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_group_nesting() -> Result<(), Box<dyn std::error::Error>> {
    let object_id = |value: &str| ObjectId::new(value);
    let lab = MockADMapper::standard();
    let alice = object_id("S-1-5-21-1000000001-1000000002-1000000003-1101")?;
    let operations = object_id("S-1-5-21-1000000001-1000000002-1000000003-2102")?;
    let admins = object_id("S-1-5-21-1000000001-1000000002-1000000003-512")?;
    assert!(lab.snapshot.is_member_of(&alice, &operations));
    assert!(!lab.snapshot.is_member_of(&alice, &admins));

    let cycle_a = object_id("S-1-5-21-1000000001-1000000002-1000000003-2103")?;
    let cycle_b = object_id("S-1-5-21-1000000001-1000000002-1000000003-2104")?;
    let groups = lab.snapshot.effective_groups(&cycle_a);
    assert!(groups.contains(&cycle_b));
    assert!(!groups.contains(&cycle_a));
    Ok(())
}
```

</details>

### Bài 3 — Dựng SPN inventory và cấp ticket tổng hợp

Kiểm tra inventory có hai row cho cùng `svc-web`. Dùng mock KDC xin service ticket cho `HTTP/web.lab.example`; ticket phải có `TicketKind::Service`, đúng client và evidence. SPN không tồn tại phải bị từ chối.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Tạo `MockKerberosKdc::from_snapshot(&lab.snapshot)`, rồi gọi `request_service_ticket`. Không cần và không được thêm password vào fixture.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_spn_and_kerberos() -> Result<(), Box<dyn std::error::Error>> {
    let lab = MockADMapper::standard();
    let inventory = lab.snapshot.spn_inventory();
    assert_eq!(inventory.len(), 2);
    assert!(inventory.iter().all(|row| row.account == "svc-web"));

    let alice = ObjectId::new(
        "S-1-5-21-1000000001-1000000002-1000000003-1101",
    )?;
    let kdc = MockKerberosKdc::from_snapshot(&lab.snapshot);
    let reply = kdc.request_service_ticket(&alice, "HTTP/web.lab.example")?;
    assert_eq!(reply.service_ticket.kind, TicketKind::Service);
    assert_eq!(reply.service_ticket.client, alice);
    assert!(!reply.service_ticket.evidence.source.is_empty());
    assert!(kdc.request_service_ticket(&alice, "HTTP/missing").is_err());
    Ok(())
}
```

</details>

### Bài 4 — Tìm path qua dữ liệu có chu trình

Tìm path từ `bob` tới `Domain Admins` trong depth 5. Path phải validate, có `MemberOf` và `GenericAll`, mọi edge phải liên tiếp. Xóa một edge giữa path và chứng minh validation thất bại.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

`bob` đi qua `Cycle A` và `Cycle B`; chu trình không được làm DFS treo. `AttackPath::validate(&lab.graph)` kiểm tra cả sự tồn tại của edge và provenance.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_cyclic_path() -> Result<(), Box<dyn std::error::Error>> {
    let lab = MockADMapper::standard();
    let bob = ObjectId::new("S-1-5-21-1000000001-1000000002-1000000003-1102")?;
    let admins = ObjectId::new("S-1-5-21-1000000001-1000000002-1000000003-512")?;
    let path = lab.find_path(&bob, &admins, 5).expect("path tổng hợp");
    assert!(path.validate(&lab.graph));
    assert_eq!(path.edges.first().map(|edge| edge.kind), Some(EdgeKind::MemberOf));
    assert_eq!(path.edges.last().map(|edge| edge.kind), Some(EdgeKind::GenericAll));
    assert!(path.edges.iter().all(|edge| !edge.evidence.detail.is_empty()));

    let mut broken = path;
    broken.edges.remove(1);
    assert!(!broken.validate(&lab.graph));
    Ok(())
}
```

</details>

### Bài 5 — Giải thích vì sao path không hợp lệ hoặc chưa tìm thấy

Chứng minh không có path từ `WS01` tới `alice` trong snapshot, rồi chứng minh path ba edge `alice → WS01` không thể xuất hiện với `max_depth = 2`. Hai lời giải thích phải phân biệt thiếu dữ liệu/quan hệ với giới hạn tìm kiếm; không được kết luận từ trust hoặc OU.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Dùng `find_path` và `explain_no_path`. Với trường hợp thiếu quyền, `access_decision` phải giữ `Unknown` khi không có ACE phù hợp.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_invalid_path_explanation() -> Result<(), Box<dyn std::error::Error>> {
    let lab = MockADMapper::standard();
    let alice = ObjectId::new("S-1-5-21-1000000001-1000000002-1000000003-1101")?;
    let ws01 = ObjectId::new("S-1-5-21-1000000001-1000000002-1000000003-3101")?;
    let admins = ObjectId::new("S-1-5-21-1000000001-1000000002-1000000003-512")?;

    assert!(lab.find_path(&ws01, &alice, 10).is_none());
    assert!(lab.explain_no_path(&ws01, &alice, 10).contains("Không có typed path"));
    assert!(lab.find_path(&alice, &ws01, 2).is_none());
    assert!(lab.explain_no_path(&alice, &ws01, 2).contains("depth 2"));
    assert!(lab.find_path(&alice, &ws01, 3).is_some());

    let decision = lab.snapshot.access_decision(&alice, &admins, AccessRight::WriteDacl);
    assert_eq!(decision.status, AccessStatus::Unknown);
    Ok(())
}
```

</details>

---

## 12. Detection, defensive controls và remediation

Một query hay một edge không tự chứng minh hành vi xấu. Detection phải gắn account, nguồn, thời điểm, phạm vi, baseline và change ticket; remediation phải sửa nguồn tạo quan hệ rồi đo lại, không chỉ xóa một dòng khỏi graph.

### 12.1 LDAP enumeration

- **Detection:** trên lab có audit phù hợp, theo dõi DN base, scope, filter, số trang, account và máy nguồn. Event 1644 có thể giúp nhận diện query LDAP đắt đỡ khi logging được cấu hình; không phải mọi query đều sinh event này. Đánh giá query phủ nhiều OU/SPN hoặc paging bất thường so với baseline thay vì coi mọi lần đọc directory là tấn công.
- **Controls/remediation:** giới hạn quyền đọc attribute nhạy cảm, bảo vệ tài khoản và máy trạm có quyền export, loại bỏ quyền truy cập không còn nghiệp vụ. LDAP signing/channel binding bảo vệ chất lượng xác thực và kênh, không phải biện pháp chặn mọi enumeration đã được authorize.
- **Retest:** chạy lại cùng filter trên snapshot mới, đối chiếu số object và attribute trước/sau; giữ truy vấn ngoài phạm vi ở trạng thái bị RoE từ chối.

### 12.2 Kerberos và SPN inventory

- **Detection:** xem event 4768/4769 cùng account, client, SPN và etype; alert theo chuỗi request bất thường hoặc downgrade yếu phải có baseline. Một 4769 đơn lẻ là hoạt động Kerberos bình thường, không đủ để kết luận Kerberoasting hay account đã bị chiếm.
- **Controls/remediation:** ưu tiên AES, dùng service account được quản lý và secret dài theo chính sách, bỏ SPN/account dịch vụ không còn dùng, giới hạn đặc quyền của service account. Nếu có bằng chứng lộ credential trong lab, rotate theo quy trình và điều tra phiên liên quan.
- **Retest:** dựng lại `spn_inventory`, xác nhận SPN mồi/stale đã biến mất và service ticket chỉ được cấp cho SPN còn tồn tại. Phần II tiếp theo sẽ phân tích điều kiện roasting trên dữ liệu giả.

### 12.3 ACL và ownership

- **Detection:** bật SACL có chọn lọc trên object nhạy cảm; đối chiếu event truy cập/thay đổi object như 4662, 5136 hoặc 4670 khi hệ thống thực sự tạo chúng. Ưu tiên thay đổi `GenericAll`, `WriteDacl`, `WriteOwner`, owner và replication right; ghi cả principal lẫn group gốc.
- **Controls/remediation:** áp dụng least privilege, delegated administration và change control cho DACL/owner. Gỡ ACE hoặc membership trái phép ở object thật, xem xét cả explicit deny/inheritance và kiểm tra không phá vỡ access hợp lệ.
- **Retest:** tính lại effective groups và `access_decision`. Quyền vừa gỡ phải trở thành `Denied` hoặc `Unknown` tùy dữ liệu còn lại; không cố biến `Unknown` thành `Allowed` để làm test xanh.

### 12.4 GPO link và inheritance

- **Detection:** giữ baseline GPO ID, version, link, trạng thái enabled/enforced và security filter; cảnh báo thay đổi ngoài change ticket và đối chiếu metadata directory với nội dung SYSVOL trên lab.
- **Controls/remediation:** giới hạn delegation tạo/sửa/link GPO và quản trị OU; phê duyệt thay đổi qua change control. Hoàn nguyên link/filter hoặc policy trái phép, xử lý cả cache và thời điểm áp dụng trên client.
- **Retest:** dùng RSoP trên hệ thống lab và chạy lại `effective_gpos` trên export mới. Kiểm tra block inheritance vẫn giữ link trực tiếp/enforced đúng như thiết kế, không chỉ nhìn tên policy.

### 12.5 Typed graph và trust

Graph là lớp phân tích, không phải log nguồn. Detection phải quay về telemetry của membership, ACL, owner, GPO và trust đã tạo edge; riêng việc chạy graph có thể chỉ sinh dấu vết ở quyền đọc/export. Giữ provenance và thời điểm snapshot để phân biệt thay đổi thật với replication latency.

Review trust theo chiều, transitivity, SID filtering/selective authentication và mục đích nghiệp vụ; trust không tự tạo admin. Khi remediation một path, sửa membership/ACE/trust gây ra quan hệ trên hệ thống lab, thu snapshot mới rồi chạy lại DFS. Path mục tiêu phải biến mất vì nguồn đã thay đổi, không phải vì xóa tay edge trong `AdGraph`. Nếu vẫn thiếu evidence, báo `Unknown` và nêu dữ liệu cần thu thập thay vì kết luận an toàn.

---

## 13. Tóm tắt và checklist lab

- Domain, tree, forest, DC, site và replication trả lời những câu hỏi khác nhau.
- SID, DN và GUID không thay thế nhau; `ObjectId` giúp compiler chặn tham chiếu nhầm.
- OU là container; group là security principal. Nesting cần thuật toán chịu được chu trình/dữ liệu xấu.
- GPO hiệu lực cần link, inheritance, enforcement và filtering; mock không phải RSoP engine.
- Trust có chiều và transitivity, nhưng không tự tạo quyền admin.
- LDAP subset phải từ chối cú pháp ngoài phạm vi; paging phải kết thúc đúng và từ chối page size 0.
- AS-REQ/AS-REP cấp TGT; TGS dùng PA-TGS-REQ chứa AP-REQ và cấp service ticket theo SPN.
- Thiếu dữ liệu ACL là `Unknown`; owner không đồng nghĩa mọi quyền.
- DFS dùng stack, visited theo nhánh và max depth; path phải chứa edge thật đúng thứ tự.
- Mọi quan hệ bảo mật đều cần provenance và sự phân biệt giữa fact, inference và unknown.

Checklist khi chuyển kiến thức vào **lab riêng được ủy quyền**:

- [ ] Có phạm vi domain/forest, account, thời gian, điều kiện dừng và quyền được phép đọc.
- [ ] Chỉ dùng snapshot/credential của lab; không đưa secret thật vào source hoặc fixture.
- [ ] Ghi nguồn, DC, thời điểm và phiên bản cho từng export; lưu ý replication latency.
- [ ] Không suy ra quyền từ tên OU, trust, SPN hoặc group name.
- [ ] Tách dữ liệu trực tiếp, quan hệ hiệu lực và điều chưa biết.
- [ ] Review từng precondition của path trước khi ghi finding.
- [ ] Gắn detection/remediation và thực hiện cleanup/retest theo Rules of Engagement.

### Nguồn chuẩn và đọc tiếp

- [RFC 4120 — Kerberos Network Authentication Service (V5)](https://www.rfc-editor.org/rfc/rfc4120): AS/TGS exchange và message framework.
- [RFC 4757 — RC4-HMAC Kerberos Encryption Types](https://www.rfc-editor.org/rfc/rfc4757): đặc tả etype RC4-HMAC lịch sử.
- [RFC 4514 — LDAP Distinguished Names](https://www.rfc-editor.org/rfc/rfc4514) và [RFC 4515 — LDAP Search Filters](https://www.rfc-editor.org/rfc/rfc4515): cú pháp đầy đủ mà subset của chương không thay thế.
- [RFC 2696 — LDAP Simple Paged Results](https://www.rfc-editor.org/rfc/rfc2696): cơ chế paging có cookie trên LDAP thật.
- [Microsoft Learn — Active Directory Domain Services](https://learn.microsoft.com/windows-server/identity/ad-ds/active-directory-domain-services): domain, forest, DC, replication và administration.
- [Microsoft Learn — Group Policy](https://learn.microsoft.com/windows-server/identity/ad-ds/manage/group-policy/group-policy-overview): link, processing và policy management.
- [Microsoft Learn — Kerberos SPN](https://learn.microsoft.com/windows/win32/ad/service-principal-names): SPN trong AD.

Chương trước: [Chương 106 — Wireless Security & OSWP Lab](chuong_106.md). Tiếp tục theo [ROADMAP](ROADMAP.md) và outline Phần II; không có liên kết tới chương chưa được publish.

---

## Tài liệu gốc & Đọc thêm

1. IEEE Computer Society — *IEEE 802.11 Wireless LAN MAC & PHY Specifications* & Jens Steube — *PMKID Clientless Attack Model*.
2. FIRST.org — *Common Vulnerability Scoring System (CVSS) v3.1 Specification Document* & NIST *SP 800-115: Technical Guide to Information Security Testing*.
3. MITRE Corporation — *ATT&CK Enterprise Matrix* (<https://attack.mitre.org/>) & Will Schroeder et al. — *Active Directory Attack Path Graph Theory*.
