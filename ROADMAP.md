# Lộ trình học tập (Learning Roadmap)

Tài liệu này trả lời ba câu hỏi mà [`SUMMARY.md`](./SUMMARY.md) không trả lời được: **học theo thứ tự nào**, **bỏ qua được gì**, và **cái gì cố tình không có trong giáo trình**.

- 134 chương · 33 chủ đề · 142 crate · 4.439 bài kiểm thử · toàn bộ mã nguồn biên dịch và kiểm thử được
- `cargo test --workspace` phải xanh trước khi bạn tin bất cứ điều gì trong sách

---

## 1. Ba chặng

| Chặng | Chương | Sau chặng này bạn làm được gì |
|---|---|---|
| **I — Nền tảng** | 01–30 | Viết Rust thành thạo: sở hữu, lập trình hàm, macro, cấu trúc dữ liệu |
| **II — Hệ thống** | 31–69 | Dựng sản phẩm thật: CSDL, bảo mật, phân tán, web, nhúng, HĐH, game |
| **III — Chuyên sâu** | 70–134 | Mười hai lĩnh vực Rust, Khoa học Máy tính & Giao thức Agent GAP v1.5.1 |

Chặng I là **bắt buộc và tuần tự**. Chặng II và III chia thành các nhánh đọc song song được.

---

## 2. Đồ thị phụ thuộc

```
                    ┌─────────────────────────────┐
                    │  CHẶNG I — NỀN TẢNG 01–30   │
                    │  tuần tự, không nhảy cóc    │
                    └──────────────┬──────────────┘
                                   │
      ┌──────────┬─────────────┬───┴────────┬─────────────┬──────────────┐
      ▼          ▼             ▼            ▼             ▼              ▼
  ┌────────┐ ┌────────┐  ┌──────────┐ ┌─────────┐  ┌──────────┐  ┌────────────┐
  │ CSDL   │ │ Bảo    │  │ Phân tán │ │ Web &   │  │ Nhúng &  │  │ Game       │
  │ 31–36  │ │ mật    │  │ 48–54    │ │ Desktop │  │ Phần cứng│  │ 68         │
  │        │ │ 37–42  │  │ 55,59    │ │ 61–63   │  │ 66–67    │  │            │
  └────┬───┘ └───┬────┘  └────┬─────┘ └─────────┘  └────┬─────┘  └────────────┘
       │         │            │                          │
       │         │            │  ┌───────────────────────┘
       │         ▼            │  │
       │   ┌──────────────────┐  │
       │   │ Blockchain       │  │
       │   │ 70–73            │◄─┘
       │   └────┬─────────────┘
       │        │                │
       ▼        ▼                ▼
  ┌─────────────────────────────────────────────┐
  │  HFT 74–78  ──►  Phần cứng 79–81            │
  │      │                  │                   │
  │      └────────┬─────────┘                   │
  │               ▼                             │
  │      Định lượng 82–84                       │
  │               ▼                             │
  │      ★ 85: HỆ SINH THÁI TÍCH HỢP ★          │
  │      (yêu cầu ĐỦ 74–78; nên đọc sau 70–73)  │
  └─────────────────────────────────────────────┘
                                   │
      ┌────────────────────────────┴───────────────────────────┐
      │                                                        │
      ▼                                                        ▼
┌──────────────────────────────────────────┐    ┌──────────────────────────────────────────┐
│ Kỹ nghệ Tác tử 86–90 (yêu cầu 01–30, 56) │    │ Kiến trúc LLM 92–96 (yêu cầu 01–30, 26)  │
│                │                         │    │                │                         │
│                ▼                         │    │                ▼                         │
│ ★ 91: ĐẠI DỰ ÁN TÁC TỬ TỰ HÀNH ★         │    │ ★ 97: ĐẠI DỰ ÁN MICRO-LLM & RLVR ★       │
│ (yêu cầu ĐỦ 86–90)                       │    │ (yêu cầu ĐỦ 92–96; nối công cụ với 86–87)│
└──────────────────────────────────────────┘    └──────────────────────────────────────────┘
                                    │
                                    ▼
 ┌──────────────────────────────────────────────────────────────────────────────────────────┐
 │ Bảo mật Tấn công 98–103 (yêu cầu 01–30, 37–42, 57, 65, 70)                               │
 │   Binary exploit · Mạng · Web & LLM · Kerberos · Leo thang đặc quyền · Xoay chiều & C2   │
 │                                   │                                                      │
 │                                   ▼                                                      │
 │  ★ 104: BỘ CÔNG CỤ RED TEAM (Proof-by-Exploitation) ★                                    │
 │             + ★ 105: TÁC TỬ PENTEST TỰ HÀNH (đa tác tử, RL, Red-vs-Blue) ★               │
 │  (105 nối công cụ với bộ khung tác tử 86–90: StateGraph, HITL, Hiến pháp)                │
 └──────────────────────────────────────────────┬───────────────────────────────────────────┘
                                                │
                                                ▼
                          ┌───────────────────────────────────────┐
                          │ 106: WIRELESS SECURITY & OSWP LAB     │
                          │ RF/802.11 · WPA2/WPA3 · capture giả   │
                          │ MockWiFiLab, không radio/socket thật  │
                          └───────────────────┬───────────────────┘
                                              │
                                              ▼
                          ┌───────────────────────────────────────┐
                          │ 107: AD FUNDAMENTALS & ENUMERATION    │
                          │ LDAP · Kerberos · GPO · ACL · DFS     │
                          │ MockADMapper, không network call thật │
                          └───────────────────┬───────────────────┘
                                              │
                                              ▼
                          ┌───────────────────────────────────────┐
                          │ 108: AD ATTACK PATHS & DETECTION      │
                          │ Roasting · Delegation · DCSync · PtH  │
                          │ MockADAttacks, evidence + remediation │
                          └───────────────────┬───────────────────┘
                                              │
                                              ▼
                          ┌───────────────────────────────────────┐
                          │ 109: AGENTIC OSINT & EVIDENCE GRAPH   │
                          │ ReAct · 6 nguồn passive · checkpoint  │
                          │ MockOSINTAgent, không query/PII thật  │
                          └───────────────────┬───────────────────┘
                                              │
                                              ▼
                          ┌─────────────────────────────────────────┐
                          │ 110: POST-EXPLOITATION & PERSISTENCE    │
                          │ Snapshot Diff · Lateral DFS · Telemetry │
                          │ MockPostExploit, cleanup lũy đẳng       │
                          └───────────────────┬─────────────────────┘
                                              │
                                              ▼
                          ┌───────────────────────────────────────┐
                          │ 111: METHODOLOGY, REPORTING & CVSS    │
                          │ RoE · Scope · EvidenceChain · CVSS 3.1│
                          │ MockReportingLab, deterministic report│
                          └───────────────────┬───────────────────┘
                                              │
                                              ▼
                          ┌───────────────────────────────────────┐
                          │ ★ 112: RED TEAM CAPSTONE II ★         │
                          │ PentestModule · Checkpoint · Blue SOC │
                          │ MockCapstoneLab, 6 adapters & RL(+)   │
                          └───────────────────────────────────────┘

ch13–20 (FP & Laws) + ch86–91 (Agent Harness)
                          │
                          ▼
                          ┌───────────────────────────────────────┐
                          │ 113: OPENCODE (LÕI THUẦN HÀM)         │
                          │ EventLog · Policy Lattice · Merkle    │
                          │ MockRuntime, CQRS & 5-level Compaction│
                          └─────────┬───────────────────┬─────────┘
                                    │                   │
                                    ▼                   ▼
              ┌─────────────────────────────┐  ┌─────────────────────────────┐
              │ 114: OH-MY-OPENCODE         │  │ 115: OPENCODE RUNE          │
              │ Category Router · Hooks     │  │ Kernel Kahn 4 Pha · Slots   │
              │ AsyncGate · Boulder · WAL   │  │ Attempt Machines · UI DSL   │
              └─────────────────────────────┘  └─────────────────────────────┘

ch13–20 (FP & Laws) + ch62–63 + ch86, 89
                          │
                          ▼
                          ┌───────────────────────────────────────┐
                          │ 116: PI (LÕI TỐI GIẢN 4 CÔNG CỤ)      │
                          │ Handoff · Steering/FollowUp · LCA Tree│
                          │ Differential TUI (`diff_screen` law)  │
                          └───────────────────┬───────────────────┘
                                              │
                                              ▼
                          ┌───────────────────────────────────────┐
                          │ 117: OH-MY-PI (HASHLINE v2 & TTSR)    │
                          │ [path#4HEX] · Rollback · Internal URL │
                          │ CoW Overlay · Advisor · StablePrefix  │
                          └───────────────────────────────────────┘

ch13–20 (FP & Laws) + ch30 + ch88
                          │
                          ▼
                          ┌────────────────────────────────────────┐
                          │ 118: OPENSEO (0-DOM AUDIT & GEO)       │
                          │ SafePublicUrl · Streaming Fold · Graph │
                          │ AuditReport Monoid · NullableSum SoV   │
                          └────────────────────────────────────────┘

ch13–20 (FP & Laws) + ch62–63, 68
                          │
                          ▼
                          ┌───────────────────────────────────────┐
                          │ 119: OPENDESIGN (TOKENS & SCENE GRAPH)│
                          │ 4-Layer Tokens · AutoLayout · Zipper  │
                          │ Critique Jury · Data-Driven Adapters  │
                          └───────────────────┬───────────────────┘
                                              │  (hợp nhất ch113–119)
                                              ▼
                          ┌───────────────────────────────────────┐
                          │ ★ 120: FUNCTIONAL AGENTIC STUDIO ★    │
                          │ Unified Core (State,Event)->(S,Eff[]) │
                          │ End-to-End Launch on MockStudioShell  │
                          └───────────────────┬───────────────────┘
                                              │
                                              ▼
                          ┌─────────────────────────────────────────┐
                          │ CHỦ ĐỀ 31: AGENT HARNESS COURSE 121–123 │
                          │ M00–11: Loop/Tools · Context · Memory   │
                          │ Typestate Plan · Semaphore · HITL/MCP   │
                          └───────────────────┬─────────────────────┘
                                              │
                                              ▼
                          ┌───────────────────────────────────────┐
                          │ ★ 124: PRODUCTION AGENT HARNESS ★     │
                          │ PromptReg · MicroUsd · FNV-1a Cache   │
                          │ Pure-std MCP JSON-RPC · 7-Point Audit │
                          └───────────────────────────────────────┘

ch01–36 + ch48–54 + ch74–80 (tự chủ độc lập từng chương sau Ch 30)
                          │
                          ▼
                          ┌─────────────────────────────────────────┐
                          │ CHỦ ĐỀ 32: CS & SYSTEMS CORE (125–129)  │
                          │ 125 Atomics/LockFree · 126 Adv DSA      │
                          │ 127 Compiler/VM/GC · 128 SQL/CBO/ARIES  │
                          │ 129 Modern Crypto & TLS 1.3 (RFC exact) │
                          └───────────────────┬─────────────────────┘
                                              │
                                              ▼
                          ┌─────────────────────────────────────────┐
                          │ CHỦ ĐỀ 33: GAP v1.5.1 / M17–M20 (130–134)│
                          │ 130 Progressive/System-1/M18 NOUL       │
                          │ 131 Zero-Trust Cedar/SSRF/TOFU/Receipts │
                          │ 132 Safe-Rust LMAX Disruptor & Diamond  │
                          │ ★ 133: CAPSTONE V GAPB 10B & CUA-014/15 │
                          │ 134 Semantic Computer Use (CUA-001..016)│
                          └─────────────────────────────────────────┘
```

**Điều kiện tiên quyết thực sự**, không phải gợi ý:

| Chương | Bắt buộc đọc trước | Vì sao |
|---|---|---|
| 70–73 | 01–30 | Cần `BTreeMap`, trait, xử lý lỗi, kiểm thử |
| 71 | 65 (mạng) | Dùng lại khái niệm đóng gói theo tầng |
| 74–78 | 01–30, và 26 (bảng băm/cây) | Sổ lệnh là cấu trúc dữ liệu trước khi là tài chính |
| 79 | 67 (phần cứng số) | Chương 67 dạy cổng logic; chương 79 dùng nó |
| 80–81 | 74 (bố cục bộ nhớ) | Chương 74 giới thiệu dòng cache, AoS/SoA |
| 82–84 | không có | Đọc độc lập được, chỉ cần chặng I |
| **85** | **74, 75, 76, 77, 78** | Nó **nối** đúng năm chương đó lại |
| 86–90 | 01–30, 56 | Cần cấu trúc dữ liệu, typestate và kiến trúc tác tử cơ bản ở ch56 |
| **91** | **86, 87, 88, 89, 90** | Nó **nối** trọn vẹn bộ khung tác tử tự hành cấp sản xuất |
| 92–96 | 01–30, và 26 | Cần thao tác mảng/lát cắt bộ nhớ, con trỏ thông minh và tensor |
| **97** | **92, 93, 94, 95, 96** | Nó **nối** toàn bộ đường ống Micro-LLM và RLVR từ số không |
| 98 | 01–30, và 37–42 | Cần nền bộ nhớ ảo, buffer overflow, `unsafe` và tư duy OSCP ở ch37–42 |
| 99 | 01–30, 48–50, 65 | Cần socket, luồng hai chiều và mô hình máy trạng thái TCP/DNS ở ch48–50, 65 |
| 100 | 01–30, 57, và 64–65 | Chương 57 dạy SQLi/XSS/SSRF/path traversal; ch64–65 dạng HTTP và bảo mật web |
| 101 | 01–30, và 70 | Cần băm (SHA-256) và xử lý byte ở ch70; MD4/MD5/RC4/AES tự cài lại từ đầu |
| 102 | 01–30, và 37–42 | Cần phân quyền, quyền POSIX và tư duy kiểm thử từ ch37–42 |
| 103 | 01–30, 48–50, 65 | Cần mạng, luồng và mã hoá kênh; chương 103 tự cài ChaCha20/X25519 |
| **104** | **98, 99, 100, 101, 102, 103** | Nó **nối** trọn vẹn sáu chương công cụ khai thác lại |
| **105** | **104**, và 86–91 | Nó nối bộ công cụ với StateGraph/HITL/Hiến pháp ở ch86–91 |
| 106 | 65, 70, 101 | Cần mạng, xử lý byte/băm và PBKDF2; mọi capture/radio đều là dữ liệu giả |
| 107 | 01–30, 65, 101 | Cần cấu trúc dữ liệu/graph, mạng và Kerberos; mọi LDAP/Kerberos exchange đều trên snapshot tổng hợp |
| 108 | **101, 107** | Cần Kerberos, ACL, evidence và typed graph; mọi attack/delegation/replication chỉ là precondition state machine trên `MockADAttacks` |
| 109 | **86–91**, 25–30, 65 | Cần bộ khung tác tử ReAct/checkpoint, đồ thị và DNS; sáu nguồn passive đều trên dữ liệu `.example`/RFC1918 tổng hợp |
| 110 | **102, 103**, 64–65 | Cần mô hình leo thang/DFS, phiên hậu khai thác và HĐH/mạng; diff/cleanup chỉ chạy trên snapshot ảo `virtual://` cô lập |
| 111 | **86–90, 104–105, 109–110** | Cần HITL/phê duyệt, xác minh PoC, đồ thị bằng chứng và quy trình dọn dẹp hậu khai thác để lập RoE/Scope, CVSS 3.1, deduplication và báo cáo tất định trên `MockReportingLab` |
| **112** | **105, 106, 107, 108, 109, 110, 111** | Nó **nối trọn vẹn** cả 7 mảnh Phần II + cơ chế hiến pháp/RL ở Ch 105 thành bộ điều phối đa module tất định trên `MockCapstoneLab` |
| 113 | **13–20, 86–89** | Mở đầu Chủ đề 30: ghép đại số Monoid/Kleisli/Typestate ở Ch 13–20 với CQRS `EventLog`, phân quyền `Policy` & `MockRuntime` cho OpenCode |
| 114 | **113, 90** | Xây tầng điều phối đa tác tử trên nền OpenCode: `ConfigLayer` Monoid, định tuyến 9 danh mục, hook Kleisli 5 tầng, Hashline v1 & Boulder/WAL DAG |
| 115 | **113, 114** | Dựng tầng vỏ giao diện & runtime Rust 2024: `Slot<T>`/`Tracked<T>`, bộ lập lịch Kahn 4 pha, `OverlayStack`, máy `Attempt` (`Queue`/`WriteBehind`) & DSL `rune-parts` |
| 116 | **13–20, 62–63, 86, 89** | Dựng lõi tác tử tối giản 4 công cụ Pi: `transform_messages` xuyên nhà cung cấp, 2 hàng đợi `Steering`/`FollowUp`, cây JSONL v3 + LCA & TUI vi sai |
| 117 | **116, 87** | Mở rộng Pi với tầng native Rust: Hashline v2 `[path#4HEX]` + `relocate_lines`, TTSR hoàn tác giữa luồng, `InternalUrlRouter`, CoW `WorkspaceOverlay` & `Advisor` |
| 118 | **13–20, 30, 88** | Xây động cơ kiểm toán SEO/GEO thuần hàm: `SafePublicUrl` SSRF, tách HTML 0-DOM `Iterator::fold`, `AuditReport` Monoid, `SiteGraph` & `NullableSum` SoV |
| 119 | **13–20, 62–63, 68** | Xây không gian thiết kế AI: token 4 tầng + HSV, Figma IR + Auto-Layout 2 lượt, Huet `NodeZipper` + Undo/Redo, Critique Jury & `RuntimeAgentSpec` |
| **120** | **113, 114, 115, 116, 117, 118, 119** | **Capstone III**: hợp nhất tất cả 7 kiến trúc vào một Lõi Thuần Hàm `(StudioState, StudioEvent) -> (StudioState, Vec<StudioEffect>)` trên `MockStudioShell` |
| 121 | **01–30, 56, 86** | Chuyển thể M00–M03 `agent-harness-course` (MIT) sang Rust thuần `std`: JSON RFC-8259 tất định (`BTreeMap`), trait `LlmProvider` (`MockLlmProvider` + `OllamaTcpProvider`), `eval_math_expr` đệ quy xuống & `ToolRegistry` |
| 122 | **121, 20, 87** | Chuyển thể M04–M07: `ContextManager` ghim `System + Goal`, `InMemoryStore`/`JsonFileStore` ghi nguyên tử, Typestate `PlanSession<Draft \| Executing \| Done>` kèm Kahn DAG & `ReflectionRunner` |
| 123 | **122, 48–50, 88–90** | Chuyển thể M08–M11: `Semaphore` từ `Mutex + Condvar` + `PermitGuard` RAII, `GuardrailEngine` + HITL `ApprovalGate`, `Tracer` JSONL + ASCII timeline & `SubAgentOrchestrator` cô lập ngữ cảnh |
| **124** | **121, 122, 123** | **Capstone IV (M12–M14)**: hợp nhất `PromptRegistry` versioning/rollback, `CostTracker` số nguyên `MicroUsd(u64)`, `RequestCache` FNV-1a, giao thức **MCP JSON-RPC 2.0 thuần `std`** (`inspect_tools` 0 token LLM) & kiểm toán 7 tiêu chí `ProductionReadinessReport` |
| 125 | **01–30, 49–50, 74, 80** | Đồng thời tầng thấp: `SpinLock` TTAS, `OneShotSlot` `Drop`, `MiniArc` `Release`/`Acquire`, `TaggedTreiberStack`, `SeqSnapshot`, `SelfRefBuffer` (`Pin` + `!Unpin`) |
| 126 | **01–30 (25–30)** | DSA nâng cao: AVL, LLRB Red-Black, Lazy Segment Tree, Aho-Corasick, Bellman-Ford, Tarjan SCC, A\*, Dinic Max-Flow & Min-Cut |
| 127 | **01–30** | Trình biên dịch & Máy ảo bytecode: zero-copy `Lexer`, Pratt Parser, `TypeChecker`, `Compiler` backpatching, Stack `Vm` & Mark-Sweep `GcHeap` |
| 128 | **01–30, 31–36** | Động cơ SQL & Phục hồi sự cố: `parse_sql`, CBO (Pushdown, Pruning, Join-Order), Volcano vs Vectorized 64-Row `ColumnBatch`, ARIES 3 pha kèm `CLR` |
| 129 | **01–30, 70, 101** | Mật mã học ứng dụng chuẩn RFC: `ct_eq`/`ct_cswap`, SHA-256, HMAC, HKDF, ChaCha20-Poly1305 AEAD, X25519 & TLS 1.3 Key Schedule |
| 130 | **01–30, 86, 121** | Unified GAP Gateway (`GAP v1.5.1`), `SnapshotRegistry`, Progressive Discovery `651` token + `ADR-017` crossover, `DataLoaderBatcher`, `confluent_tree_fold`, System-1 (`output_tokens == 0`), M18 `NOUL`/Conformal/`CalibrationTable` & M20 `safe_fetch_limit`/NaN fail-closed |
| 131 | **130, 57, 70, 129** | Zero-Trust GAP Governance: Cedar `Forbid > Permit > DefaultDeny`, cô lập tenant (`INV-04/09`), `<gap:untrusted source="...">`, Multi-URI `Redactor`, SSRF/IMDS CIDR, fragment bomb/`T2 extend type`, PQC LAN TOFU & `ReceiptLedger` |
| 132 | **130, 74, 125** | Safe-Rust LMAX Disruptor (`RUN-100..105`, `ADR-051`): `CachePadded<64B>`, `ParkSignal` `SeqCst` fence, `PublishGuard`, Diamond 3-Lane WAL, Cancel-on-Drop (`INV-12`) & `MicroBatchCoalescer` |
| **133** | **130, 131, 132** | **Capstone V (`GAP v1.5.1`)**: Khung nhị phân `GAPB v1` (`GAPB_KNOWN_FLAGS_MASK = 0x07`, `checked_add`), Two-Tier Fast-Path Cache (`35.15x`), `GatewayAdmission`, `RUN-060`, `ExecutionTier` (`CUA-015`) & live UI bypass (`CUA-014`) |
| 134 | **130, 131, 133** | Semantic-First Computer Use (`GAP v1.5.1` / M19–M20, `CUA-001..016`): Pure-`std` RFC 6455 URL Guard (blocks CRLF/`\`), `AxSnapshot` + `spotlight_with_source` + `diff_ax_snapshots`, W3C WebMCP, `SecretVault`, `canonicalize_hotkey`, `ApprovalProofV2` (`gap-approval-v2`), `CuaIsolationMode` (`prod` fail-closed), `FixedArgvInvocation`, `KillSwitch`/RAII & panic-free UI graph |

---

## 3. Tám nhánh theo mục tiêu

Chọn một nhánh, đọc hết, rồi quay lại chọn nhánh khác. Đừng đọc song song tám nhánh.

### Nhánh A — Kỹ sư hệ thống / backend
`01–30` → `31–36` (CSDL) → `48–54` (phân tán) → `55` (kiểm thử) → `59` (mở rộng) → `61–63` (web/desktop) → `64–65` (HĐH/mạng) → **`125–134`** (đồng thời tầng thấp, DSA nâng cao, trình biên dịch/VM, SQL CBO/ARIES, mật mã học hiện đại & Giao thức Agent Hiệu năng cao GAP v1.5.1)

### Nhánh B — Giao dịch định lượng & HFT
`01–30` → `26` → `69` (sổ lệnh nhập môn) → `74–78` → **`85`** → `82–84` (định lượng) → `79–81` (khi cần chạm trần hiệu năng)

> Đây là nhánh dài nhất và cũng là nhánh có mật độ "lỗi thật" cao nhất trong sách. Đọc chương 85 **sau cùng** trong nhóm 74–78: nó tồn tại để cho thấy năm mảnh đúng riêng lẻ vẫn ghép thành một hệ sai.

### Nhánh C — Blockchain & Web3
`01–30` → `65` (mạng) → `70` (blockchain từ số không) → `71` (P2P) → `72` (CosmWasm/Solana) → `73` (Ethereum) → `78` (thị trường DeFi) → `85` (nếu muốn nối với thị trường truyền thống)

### Nhánh D — Hiệu năng & phần cứng
`01–30` → `74` (bố cục bộ nhớ) → `80` (CPU sâu) → `81` (GPU) → `66–67` (nhúng, phần cứng số) → `79` (FPGA cho giao dịch) → `132` (Safe-Rust LMAX Disruptor & Cache Padding 64B)

### Nhánh E — Kỹ sư Tác tử AI, Bộ khung & Hệ tự hành
`01–30` → `34–35` (CSDL/WAL/MVCC) → `48–50, 54` (hệ phân tán/Actor/lũy đẳng) → `55–57, 59` (kiểm thử/bảo mật web/mở rộng) → `70, 76–77` (mã hóa/đồng hồ ảo/quản trị rủi ro) → `86–90` → **`91` ★** → `121–123` (chuyển thể M00–M11 Agent Harness thuần `std`: JSON/Tools, Context Pinning, Typestate DAG, Semaphore, HITL, JSONL Tracer, SubAgents) → **`124` ★** (Capstone IV M12–M14: `PromptRegistry`, `MicroUsd`, Cache FNV-1a, MCP JSON-RPC 2.0 thuần `std` & Kiểm toán Sản xuất 7 điểm) → `130–132` (GAP v1.5.1 Progressive Discovery, M18 NOUL/Conformal, Zero-Trust Cedar/SSRF/IMDS, LMAX Disruptor + M20 Hardening) → **`133` ★** (Capstone V: `GAPB v1` 10-byte Binary Wire, Two-Tier Fast-Path, Hot-Toggle Transports & `CUA-014/015`) → `134` (Semantic-First Computer Use `CUA-001..016`, W3C WebMCP & Panic-Free UI Graph)

> Nhánh chuyên sâu về kỹ nghệ harness, quản lý ngân sách KV-cache, chuẩn hóa SKILL.md, đồ thị kép, độ bền WAL/Saga, điều phối đa tác tử cấp sản xuất và lộ trình thực chiến M00–M14 từ số không (`jiminelee/agent-harness-course`, MIT) bằng Rust 2024 thuần `std`. Chương 91 và Chương 124 lần lượt khép lại hai giai đoạn xây dựng bộ khung tác tử lập trình tự hành và đóng gói khai thác sản xuất.

### Nhánh F — Kỹ sư Kiến trúc LLM, Động cơ Suy luận & Hậu huấn luyện RLVR
`01–30` → `55, 64` (kiểm thử/lập lịch HĐH) → `80–81` (CPU sâu/SIMD, GPU/SIMT) → `83–84` (toán số học/xác suất) → `92–96` → **`97` ★** *(đọc nối với `86, 94` để nắm trọn hai phía máy khách–máy chủ của KV-cache)*

> Nhánh xây dựng toàn bộ mô hình ngôn ngữ lớn từ con số 0 bằng thuần Rust std: từ Byte-BPE, autograd ngược, Transformer hiện đại (RMSNorm, RoPE/YaRN, SwiGLU, GQA, MLA, MoE) tới động cơ phục vụ (Muon, Paged/RadixAttention, speculative decoding), căn chỉnh SFT/LoRA/DPO và học tăng cường RLVR (GRPO).

### Nhánh G — Kỹ sư Bảo mật Tấn công & Tác tử Pentest Tự hành
`01–30` → `37–42` (bộ nhớ ảo, buffer overflow, `unsafe`, tư duy OSCP) → `57` (SQLi/XSS/SSRF/path traversal) → `65` (TCP/IP, DNS) → `70` (SHA-256, xử lý byte) → `98` (khai thác nhị phân) → `99` (bộ công cụ mạng) → `100` (khai thác web & bảo mật LLM) → `101` (Kerberos & bẻ khoá băm) → `102` (leo thang đặc quyền) → `103` (xoay chiều & C2) → **`104`** ★ → **`105`** ★ *(đọc nối với `86–90` để có StateGraph, HITL và Hiến pháp)* → `106` (wireless/OSWP trên capture tổng hợp) → `107` (AD/LDAP/Kerberos/GPO/ACL trên snapshot tổng hợp) → `108` (AD attack preconditions/detection trên `MockADAttacks`) → `109` (Agentic OSINT & evidence graph trên `MockOSINTAgent`) → `110` (Post-exploitation audit, persistence, lateral DFS, telemetry gap & cleanup lũy đẳng trên `MockPostExploit`) → `111` (Methodology, Rules of Engagement, Scope/3P/stop-condition gates, EvidenceChain tự che secret/PII, CVSS 3.1 chuẩn FIRST.org, BusinessPriority, khử trùng lặp độc lập hoán vị, Retest & báo cáo JSON/Markdown tất định trên `MockReportingLab`) → **`112`** ★ (Red Team Capstone II: trait `PentestModule` cho 6 adapter, `ModuleRegistry`, preflight chặn trước module 1, `OrchestratorCheckpoint`/`resume`, đối kháng Red-vs-Blue, RL penalty dương trừ trong công thức & `CapstoneEvaluator` trên `MockCapstoneLab`) → `129, 131` (Mật mã RFC & Zero-Trust Agent Governance: Cedar RBAC, Rule-of-Two, SSRF IPv4/IPv6 CIDR & `ReceiptLedger`)

> Nhánh dựng bộ công cụ tấn công **thật** bằng Rust thuần `std` — không phụ thuộc ngoài: proxy SOCKS5, chuyển tiếp cổng, nhận dạng dịch vụ, giả mạo ARP/DNS, SQLi mù với máy phân tích SQL thật, bẻ khoá MD4/MD5/NTLM/Kerberos, leo thang đặc quyền có **kiểm chứng sự thật nền**, đường hầm SSH, C2 mã hoá ChaCha20 + X25519. Hai chương 104–105 khép vòng nhóm OSCP đầu tiên: Ch 104 bắt buộc mọi phát hiện phải có **PoC khai thác chạy được** (tỷ lệ báo động giả = 0), Ch 105 ghép tất cả vào một tác tử pentest tự hành đa tác tử có phần thưởng RL, đối kháng red-vs-blue và hiến pháp 10 điều. Ch 106 mở Phần II với RF/802.11, WPA2/WPA3, handshake/PMKID và đánh giá evil twin trên `MockWiFiLab`. Ch 107 dựng nền Active Directory với DN/LDAP filter, Kerberos AS/TGS, group/GPO/trust/ACL và typed graph có provenance trên `MockADMapper`; không có collector hay network call thật. Ch 108 kiểm tra precondition cho roasting, delegation, ACL, DCSync và PtH/OPtH trên `MockADAttacks`, gắn từng finding với typed telemetry, remediation và retest; ACL mutation luôn rollback, không credential hay replication RPC thật. Ch 109 triển khai tác tử OSINT thụ động qua ReAct harness, 6 nguồn mock, hợp nhất `SameAs`, bảo toàn mâu thuẫn `Contradicts`, phục hồi bằng `Checkpoint` và báo cáo tách bạch `Fact`/`Inference`/`Conflict`/`Unknown` trên `MockOSINTAgent`; chỉ dùng `.example`, RFC1918 và role contact tổ chức, không query hay PII thật. Ch 110 kiểm kê trạng thái hậu khai thác chỉ đọc trên snapshot ảo `virtual://`, so sánh baseline 6 hạng mục, phân tích lateral DFS chống chu trình, phát hiện `TelemetryGap` do sửa chính sách, phân loại `DataFlow` exfil-risk metadata và chạy `CleanupPlan` lũy đẳng cô lập trên `MockPostExploit`; tuyệt đối không thu thập credential hay chạm hệ điều hành thật. Ch 111 hoàn chỉnh khung pháp lý và xuất báo cáo chuyên nghiệp trên `MockReportingLab`: thực thi cổng `RulesOfEngagement`/`Scope` (Deny > 3P > Allow), phê duyệt HITL và `StopConditionTrigger` trước khi chạy module, `EvidenceChain` SHA-256 tự che secret/PII, cấm nâng khống `Draft`/`FalsePositive` thành đã khai thác, khử trùng lặp độc lập hoán vị giữ nguyên mọi `EvidenceRef`, tính CVSS 3.1 kèm `Roundup` Appendix A tách khỏi `BusinessPriority`, và xuất JSON/Markdown tất định có kiểm tra toàn vẹn. **Ch 112 khép toàn bộ Phần II** trên `MockCapstoneLab`: thống nhất 6 adapter qua trait `PentestModule` và `ModuleInput`/`ModuleOutput` định kiểu, chặn out-of-scope/thiếu phê duyệt/prohibited (kể cả Cloud ngoài phạm vi) trước khi gọi module đầu tiên, phục hồi từ `OrchestratorCheckpoint` không chạy lại pha đã commit và không nhân đôi bằng chứng, chặn hành động Red vi phạm chính sách Blue Team kèm bảng penalty RL độ lớn dương trừ trong công thức, và xác nhận replay/resume khớp từng byte qua `CapstoneEvaluator`.

> **Lưu ý đạo đức**: toàn bộ exploit trong nhánh này chạy trên dữ liệu tổng hợp tất định (`MockFilesystem`, `MockNetwork`, `MockShell`) hoặc trên binary do chính giáo trình tạo ra bằng `unsafe`; không mã nào kết nối tới hệ thống thật ngoài loopback.

### Nhánh H — Kiến trúc sư Công cụ AI & Hệ thống Lập trình Hàm (Chủ đề 30)
`01–30` (đặc biệt `13–20` & `Phụ lục A`) → `86–91` (khung tác tử sản xuất) → `113` (OpenCode thuần hàm: CQRS `EventLog`, đại số `Policy` + diễn giải trừu tượng, `Endo<S>` plugins, Shadow Merkle `TreeStore`, nén 5 mức & `MockRuntime`) → `114` (Oh-My-OpenCode: `ConfigLayer` Monoid + `UserOnlyKeys`, định tuyến 9 danh mục, Hashline v1 `LINE#ID`, hook Kleisli 5 tầng, `ConcurrencyPool` FIFO + `PromptAsyncGate`, vòng lặp Boulder/Goal & WAL DAG + AST-Grep/LSP) → `115` (OpenCode Rune: `Slot<T>`/`Tracked<T>`, `KernelBuilder` Kahn 4 pha, `OverlayStack`, `Attempt`-guarded `PromptQueue` & `WriteBehind`, `mini-rune-parts` catamorphism, `ContractSpec` + `CommandRegistry` & headless `Drive`) → `116` (Pi: 4 công cụ, `EventStream` & `transform_messages` đa nhà cung cấp, Dual-Queue `Steering`/`FollowUp`, cây JSONL v3 + LCA, hook `ControlFlow` & TUI vi sai `diff_screen`) → `117` (Oh-My-Pi: Hashline v2 `[path#4HEX]` + `PUT`/`CUT` + `relocate_lines`, TTSR 3 tầng & `discard` rollback, `InternalUrlRouter`, Staged `Preview`/`Resolve`, CoW `WorkspaceOverlay`, `AdvisorWatcher` & `StablePrefix`/`LiveSteering`) → `118` (OpenSEO: `SafePublicUrl` SSRF từng hop, tách HTML 0-DOM, `AuditReport` Monoid + `RenderDiff`, `SiteGraph` chu trình/mồ côi, Priority Frontier + 429 backoff, GEO `NullableSum` SoV & MCP JSON-RPC) → `119` (OpenDesign: `TOKEN_SCHEMA` 4 tầng + HSV 10 bậc, Figma Capture IR `Rc<DesignNode>` + Auto-Layout 2 lượt, Huet `NodeZipper` + `EditPatch` Undo/Redo, Codegen + `DeliverableSyntax`, `PromptComposer` 8 tầng, Critique Theater Jury & `RuntimeAgentSpec`/`od mcp`) → **`120` ★** (Capstone III: `Functional Agentic Studio` hợp nhất cả 7 kiến trúc trong một Lõi Thuần Hàm tất định từng bit trên `MockStudioShell`)

> Nhánh nâng Lập trình hàm từ mô hình nghiệp vụ nhỏ sang kiến trúc lõi của các công cụ AI mã nguồn mở hiện đại bằng Rust 2024 thuần `std`, luôn tách bạch **Lõi Thuần Hàm (`step(state, event) -> (state, Vec<Effect>)`)** khỏi **Vỏ Mệnh Lệnh (`MockRuntime`)**.

---

## 3.1 Bản đồ phủ 7 Kho Công Cụ AI Hiện Đại (Chủ đề 30 — Clean-Room)

| Kho nguồn đã kiểm tra | Giấy phép | Commit SHA | Chương | Nội dung chắt lọc sang Rust 2024 thuần `std` + FP |
|---|---|---|---|---|
| `anomalyco/opencode` (`v2.4.5`, *redirect từ `sst/opencode`*) | `MIT` | `5bfde9dd9d87` | **Ch 113** | CQRS `EventLog` Free Monoid, `Policy` ADT (`Rules`/`Override`/`Fallback`) + lưới `Allow < Ask < Deny` + `ReachableSet`, `Endo<S>` plugin registry + Kleisli hooks, Shadow Merkle `TreeStore` + Revert 2 pha, `edit` 3 tầng + LCS, nén lũy tiến 5 mức, `RunCoordinator` cửa chuông + 5 phanh vòng lặp, `EventFeed` SSE |
| `code-yeongyu/oh-my-openagent` (`v5.1.101`, *redirect từ `oh-my-opencode`*) | — | `f6fa4db30c3f` | **Ch 114** | `ConfigLayer` Monoid + `UserOnlyKeys`, `SkillScope`, 11 tác tử & 9 danh mục `resolve_model` + `ModelGate`, Hashline v1 `LINE#ID`, hook Kleisli 5 tầng, `ConcurrencyPool` FIFO + `PromptAsyncGate`, `BackgroundManager` breaker 20 lần, Typestate `PlanWork` + Boulder/Ralph→Goal + WAL DAG + AST-Grep/LSP |
| `anomalyco/opencode-rune` *(trên `anomalyco/rune` `cd14bcba`)* | — | `7939c5a66431` | **Ch 115** | Zero-`unsafe` `Slot<T>`/`Tracked<T>`/`Memo`, Typestate `KernelBuilder` Kahn 4 pha + `Arc<Schedule<S>>`, `OverlayStack` & Kahn `OverlayDispatcher`, `Attempt`-guarded `PromptQueue` & `WriteBehind` (`64x` backoff + `Drop` scrub), `mini-rune-parts` 18-part DSL + `BudgetProfile` + catamorphism, `ContractSpec` + `CommandRegistry` & headless `Drive` |
| `earendil-works/pi` (`v1.8.0`, *301 từ `badlogic/pi-mono`*) | — | `38884a82562f` | **Ch 116** | 4 công cụ tối giản + `*Operations`, `FifoQueue`/`EventStream` + `transform_messages` 2 lượt xuyên nhà cung cấp + `SystemMessage`/`ToolDelta` monoid, Dual-Queue `Steering`/`FollowUp` + kết quả song song theo thứ tự nguồn, `SessionTree` JSONL v3 + con trỏ `leaf` + `find_cut_point` + LCA, hook `ControlFlow` + TUI vi sai `diff_screen` (`CSI ?2026h/l`) |
| `can1357/oh-my-pi` (`v19.4.6`) | — | `fd4503d9cf04` | **Ch 117** | Hashline v2 (`[path#4HEX]`, `PUT`/`CUT`/`N*`/`@register`, `seen_lines`, `relocate_lines`), TTSR 3 tầng (`ConditionTraits`, stream matcher, `rollback_and_inject`), `InternalUrlRouter`, Staged `Preview`/`Resolve`, CoW `WorkspaceOverlay` + `Workpool`/`YieldSchema`, `AdvisorWatcher`, `StablePrefix`/`LiveSteering` |
| `every-app/open-seo` (`v0.1.34`) + `TahaHachana/OpenSEO` | `MIT` / `Apache-2.0` | `67c22388ece0` / `dc68a977c781` | **Ch 118** | `SafePublicUrl` hop-by-hop SSRF + `robots.txt`/sitemap đệ quy, tách HTML 0-DOM `Iterator::fold` + `SourceMap`, `AuditIssueType` (33+4) & `AuditReport` Monoid + `RenderDiff`, `SiteGraph` (dupes, headed chains + headless cycles, broken links, orphans), Priority Frontier + 429 backoff, GEO offset-preserving match + `NullableSum` SoV, MCP JSON-RPC |
| `nexu-io/open-design` | `Apache-2.0` | `de4359c6ee6b` | **Ch 119** | `TOKEN_SCHEMA` 4 tầng + bảng màu HSV 10 bậc, Figma IR `Rc<DesignNode>` + Auto-Layout 2 lượt + WCAG/anti-AI-slop, Huet `NodeZipper` + `EditPatch` 9 biến thể + Undo/Redo, Codegen + `DeliverableSyntax`, `PromptComposer` 8 tầng, Critique Theater Jury (0.4/0.2/0.2/0.2) + ratchet, `RuntimeAgentSpec` (OpenCode/Pi/Claude/ACP) & `od mcp` |
| Hợp nhất cả 7 kiến trúc (`ch113`–`ch119`) | `Pure std` | — | **Ch 120 ★** | Capstone III `Functional Agentic Studio`: một lõi thuần hàm `(StudioState, StudioEvent) -> (StudioState, Vec<StudioEffect>)` nối Rune Kahn kernel + Pi `SessionTree`/TUI + OpenCode `Policy`/Merkle + OMO Router/Gate/Boulder + OMP Hashline v2/TTSR/CoW + OpenDesign Tokens/Zipper/Jury + OpenSEO 0-DOM/GEO trên `MockStudioShell` |

---

## 3.2 Bản đồ phủ `jiminelee/agent-harness-course` (Chủ đề 31 — Clean-Room Rust `std`)

| Mô-đun gốc (`jiminelee/agent-harness-course`, MIT `46847ae`) | Chương | Thành phần Rust 2024 thuần `std` tương ứng |
|---|---|---|
| **Modules 00–03** (`baseline`, `agent_loop`, `first_tool`, `tool_registry`) | **Ch 121** | `json` RFC-8259 (`BTreeMap`), `LlmProvider` (`MockLlmProvider` + `OllamaTcpProvider` HTTP/1.1 `TcpStream`), `eval_math_expr` đệ quy xuống, `ToolRegistry::dispatch`, `run_baseline` & `AgentLoop` |
| **Modules 04–07** (`context`, `memory`, `planning`, `error_recovery`) | **Ch 122** | `ContextManager` ghim `System + Goal`, `InMemoryStore` / `JsonFileStore` ghi nguyên tử, Typestate `PlanSession<Draft \| Executing \| Done>` + Kahn DAG & `ReflectionRunner` (`ErrorClass`) |
| **Modules 08–11** (`parallel`, `guardrails`, `observability`, `multi_agent`) | **Ch 123** | `Semaphore` (`Mutex + Condvar`) + RAII `PermitGuard`, `execute_parallel_bounded` / `simulate_bounded_makespan`, `GuardrailEngine` + HITL `ApprovalGate` + `AuditLog`, `Tracer` JSONL/ASCII & `SubAgentOrchestrator` |
| **Modules 12–14** (`agent_harness/`, `mcp_tools`, `production_roadmap`) | **Ch 124 ★** | **Capstone IV**: `PromptRegistry` versioning/rollback, `CostTracker` số nguyên `MicroUsd(u64)`, `RequestCache` FNV-1a, **MCP JSON-RPC 2.0 thuần `std`** (`inspect_tools` 0 token LLM), `AgentHarness` & `ProductionReadinessReport` (7 tiêu chí) |

---

## 3.3 Ma trận Chọn Lộ Trình Agentic AI (Không đọc trùng lặp)

Giáo trình có 6 cụm chương về AI / Tác tử phục vụ 6 mục tiêu hoàn toàn khác nhau — chọn đúng lộ trình để không phải đọc lặp lại khái niệm nền:

| Cụm chương | Trọng tâm kỹ thuật & Sản phẩm đầu ra | Đọc khi nào |
|---|---|---|
| **Ch 43–47** *(Vibe Coding)* | Quy trình làm việc với AI IDE (`AGENTS.md`, Spec-Driven Development, TDD, `rustc` làm trọng tài, CLI `clap` + `thiserror`) | Mới bắt đầu hợp tác với trợ lý AI viết mã Rust hàng ngày |
| **Ch 56** *(Kỹ nghệ Tác tử)* | Toàn cảnh nhập môn: context budget, công cụ định kiểu, vòng lặp có phanh, đồ thị tri thức nhập môn | Muốn nắm bức tranh tổng thể 4 trụ cột chỉ trong 1 chương |
| **Ch 86–91** *(Agent SOTA Sản xuất)* | Mẫu sản xuất chuyên sâu: SSE streaming, kinh tế KV-cache, nén 2 tầng, InfoGraph/PlanDag + HITL StateGraph, WAL/Saga, LoopDrill & Coding-Agent ★ | Cần xây dựng nền tảng điều phối tác tử quy mô sản xuất với độ tin cậy cao |
| **Ch 113–120** *(Tái cấu trúc CLI AI Thuần hàm)* | Giải phẫu 7 công cụ thật (`opencode`, `oh-my-openagent`, `rune`, `pi`, `oh-my-pi`, `open-seo`, `open-design`) theo **Lõi Thuần Hàm / Vỏ Mệnh Lệnh** & Capstone III ★ | Cần thiết kế IDE/CLI AI thuần hàm tái lập từng bit, CQRS, Policy đại số, CoW/Zipper |
| **Ch 121–124** *(Agent Harness Thuần `std`)* | Chuyển thể trực tiếp 15 mô-đun `agent-harness-course` từ single LLM call (`--ollama` tùy chọn) → Typestate Plan → Semaphore + HITL → JSON-RPC MCP & Capstone IV ★ | Cần lộ trình thực hành gọn nhẹ từ số 0 tới Harness & MCP hoàn chỉnh chỉ bằng Rust `std` |
| **Ch 130–134** *(GAP v1.5.1 Agent Protocol & Computer Use)* | Chuyển thể clean-room `vnknowledge2014/GraphProtocol` (`GAP v1.5.1`/M17–M20): Progressive Discovery `651` token + `ADR-017`, System-1 + M18 `NOUL`/Conformal + M20 `safe_fetch_limit`/NaN fail-closed, Cedar RBAC/SSRF/IMDS/Multi-URI `Redactor`, Safe-Rust LMAX Disruptor + `PublishGuard`/`ParkSignal`, Capstone V `GAPB v1` + `GatewayAdmission`/`RUN-060` ★ & Computer Use `CUA-001..016` + `gap-approval-v2` | Cần thiết kế Gateway đa công cụ hiệu năng cực cao, Zero-Trust đa tenant, giao thức nhị phân tốc độ micro-giây và điều khiển UI ngữ nghĩa an toàn |

---

## 3.4 Bản đồ phủ `vnknowledge2014/GraphProtocol` (`GAP v1.5.1` / Milestones M17–M20, Apache-2.0)

| Thành phần `GraphProtocol` | Chương | Thành phần Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`) |
|---|---|---|
| Unified Gateway, `ADR-017` Discovery, `DataLoader` (`INV-18`), Tree-Fold (`FLOW-013`), `Query.gap.decide` (`INV-17`), M18 `NOUL`/Conformal (`ADR-054`, `RTE-067`) | **Ch 130** | `SchemaCatalog`, `SnapshotRegistry`, `ProgressiveDirectory` (`651` tokens + `measure_crossover`), `DataLoaderBatcher`, `confluent_tree_fold`, `System1Router`, `RouterProviderFamily`, `NoulCriteria`, `AnswerCalibratedMeta`, `CalibrationTable` |
| Cedar RBAC (`INV-04/09`), `<gap:untrusted>` Spotlighting, `Redactor`, `EgressGuard`, `AntiHarvest`, TOFU (`ADR-049`), `ReceiptLedger` (`REC-005`) | **Ch 131** | `PolicyEngine` (`Forbid > Permit > DefaultDeny`), `spotlight_untrusted`, `enforce_rule_of_two`, `EgressGuard` IPv4/IPv6 CIDR + `::ffff:...`, `AntiHarvestGuard`, `TofuPairingStore`, `ReceiptLedger` |
| Safe-Rust LMAX Disruptor (`RUN-100..105`, `ADR-051`) & `MicroBatchCoalescer` | **Ch 132** | `CachePadded<64B>`, `WaitStrategy`, `SequenceBarrier`, `SpscRing`, `MpscRing`, `SpmcBroadcastRing`, `NonBlockingAuditSequencer`, `DisruptorSubscriptionHub` (`INV-12`), `MicroBatchCoalescer` |
| `GAPB v1` Binary Wire (`crates/gap-proto/src/wire.rs`), Two-Tier Cache (`RUN-106..108`), `0–3` Transports, `GapGatewayV14`, `CUA-014/015` | **Ch 133 ★** | **Capstone V**: `GAPB_MAGIC`/`GAPB_HEADER_LEN = 10`, `auto_negotiate_framing`, `PipelinedStreamTracker`, `TwoTierFastPathCache` (`ResponseCache` + `OperationCache`), `TransportModes`, `RuntimeProfile::{WorkStealing, ThreadPerCore}`, `ExecutionTier`, `mark_live_ui_op` (`live-ui-bypass`) |
| Semantic-First Computer Use (`spec/19-computer-use.md`, `CUA-001..016`, `ADR-055`, `ADR-056`) | **Ch 134** | Pure-`std` RFC 3174 SHA-1/Base64/RFC 6455 URL guard, `AxSnapshot` + `<gap:untrusted>` + `diff_ax_snapshots`, W3C WebMCP + `Permissions-Policy`, `SecretVault`, `evaluate_action_gate`, `ScreenshotPolicy`, `CuaIsolationMode` (`prod` fail-closed), `FixedArgvInvocation`, `KillSwitch`/RAII, `compile_macro`, `check_cua_branches` |

**Hai đường đọc gợi ý (không chồng chéo):**
- **Fast-Track Thực chiến (9 chương):** `Ch 43–47` *(hoặc bỏ qua nếu đã thạo quy trình AI IDE)* → `Ch 56` → **`Ch 121–124`** (tự dựng toàn bộ Harness + MCP + kiểm toán 7 tiêu chí từ đầu).
- **Deep-Track Kiến trúc sư (18 chương):** `Ch 56` → **`Ch 86–91`** *(kiến trúc sản xuất & độ bền)* → **`Ch 113–120`** *(tái cấu trúc sạch công cụ AI mã nguồn mở theo FP Core / Shell)*.

---

## 4. Bản đồ phủ OpenAlgo (13 khoá · 407 chương)

Nguồn: <https://www.openalgo.in/learn> (kiểm kê ngày 05/09/2026). Yêu cầu ban đầu là "tất cả các bài học trong phần learn nên được dạy bằng Rust". Dưới đây là trạng thái thật của từng khoá, kể cả những khoá **không** được chuyển và lý do.

| Khoá | Ch. | Mức | Trạng thái trong giáo trình này |
|---|---:|---|---|
| Technical Analysis | 28 | Cơ bản | ✅ **Chương 82** — nến, mẫu hình, SMA/EMA/RSI/MACD/Bollinger/ATR, kèm bất biến chống nhìn trộm tương lai |
| Options Basics | 26 | Cơ bản | ✅ **Chương 83** — quyền mua/bán, moneyness, Greeks, biến động ngụ ý |
| Options Strategies | 27 | Trung cấp | ✅ **Chương 83** — payoff spread/straddle/condor, điểm hoà vốn |
| Statistical Arbitrage | 17 | Chuyên sâu | ✅ **Chương 84** — tính dừng, đồng liên kết, Kalman, trung tính thị trường |
| Quantitative Trading | 78 | Chuyên sâu | ◐ **Chương 84 + 74–78 + 85** — vi cấu trúc, công nghệ HFT và thực thi nằm ở nhóm HFT; thời gian chuỗi, phái sinh, nghiên cứu alpha, kiểm định trung thực ở ch84 |
| Algo Trading with Python | 32 | Trung cấp | ◐ **Chương 69 + 77 + 85** — chỉ báo, tín hiệu, lệnh, quản trị rủi ro được cài lại bằng Rust; phần SDK riêng của OpenAlgo không chuyển |
| Futures Trading | 27 | Cơ bản | ◐ **Một phần** — định cỡ vị thế và hạn mức nằm trong ch77; ký quỹ, đòn bẩy và phần đặc thù thị trường Ấn Độ không chuyển |
| Risk Management | 33 | Cơ bản | ◐ **Chương 77 + 84** — định cỡ, dừng lỗ, hạn mức, VaR/ES, sụt giảm |
| Python for Traders | 40 | Cơ bản | ✗ **Không chuyển** — đây là khoá dạy chính ngôn ngữ Python. Bản tương ứng cho Rust là chặng I (chương 01–30) |
| Stock Market Basics | 18 | Cơ bản | ✗ **Không chuyển** — kiến thức thị trường, không có phần lập trình được |
| AmiBroker AFL | 36 | Cơ bản | ✗ **Không chuyển** — dạy một ngôn ngữ độc quyền khác |
| Taxation for Traders | 19 | Cơ bản | ✗ **Không chuyển** — luật thuế Ấn Độ, thay đổi theo năm và theo quốc gia |
| Trading Psychology | 26 | Cơ bản | ✗ **Không chuyển** — không có phần lập trình được |

**Tổng kết trung thực.** 98 chương thuộc bốn khoá lập trình được cốt lõi được chuyển đầy đủ sang Rust (Technical Analysis, Options Basics, Options Strategies, Statistical Arbitrage). Thêm khoảng 170 chương của bốn khoá còn lại được phủ một phần qua nhóm HFT và quản trị rủi ro. **139 chương thuộc năm khoá cuối bảng không được chuyển**, vì chúng dạy một ngôn ngữ khác, luật pháp một quốc gia, hoặc tâm lý con người — không phải thứ chuyển sang Rust được. Sao chép chúng sang tiếng Việt sẽ là dịch thuật, không phải giảng dạy lập trình.

---

## 5. Bản đồ phủ LeetCPU & LeetGPU

| Nguồn | Quy mô | Trạng thái |
|---|---|---|
| [leetcpu.com](https://www.leetcpu.com/) | 22 bài, 5 nhóm (4 nhóm kỹ thuật + 1 bài chẩn đoán), chạy trên ChampSim | ✅ **Chương 80** — cả 22 bài được ánh xạ sang kỹ thuật tương ứng, xem bảng trong chương |
| [leetgpu.com](https://leetgpu.com/) | 99 thử thách (19 Dễ / 65 Vừa / 15 Khó) | ✅ **Chương 81** — phân loại 11 nhóm chủ đề, quy về 4 kỹ thuật gốc |

Cả hai trang đều là ứng dụng một trang; dữ liệu được thu thập bằng cách kết xuất trong trình duyệt thật rồi đọc DOM. Nội dung chi tiết từng bài của LeetCPU nằm sau đăng nhập và **không** được truy cập — chúng ta dùng danh sách bài công khai làm phân loại, rồi tự cài kỹ thuật bằng Rust.

---

## 6. Bản đồ phủ Harness Patterns & 14 Kho AI / Agent / LLM Quốc Tế (15 Nguồn)

Nguồn: Phân tích kiểm toán đối chiếu toàn bộ mẫu kiến trúc tác tử (`R0`) và 14 kho mã nguồn AI / Agent / LLM quốc tế (`#1`–`#14`) với `learn-rs`.

### Bảng 6.1 — Bản đồ phủ mẫu kiến trúc tác tử (`ashishpatel26/agent-harness-engineering-pattern` — 13 chương · 192 mẫu)

| Nhóm | Số mẫu | Trạng thái trong giáo trình | Mô tả kỹ thuật |
|---|---:|---|---|
| **Đã có trong Ch 01–85** | 50 | ✅ **Chương 56 & các chương khác** | `pack_context`, `lost_in_middle_order`, `run_agent_loop`, `KnowledgeGraph`, `MiniLsmEngine`/WAL, `CircuitBreaker`, Actor `mpsc`, Raft, `safe_path`, `TokenBucket`, `sha256`, cache/SIMD/SIMT |
| **Loại bỏ / Thay bằng rustc** | 68 | ✗ **Không cần thiết trong Rust** | Các mẫu kiểm tra kiểu động Python, runtime monkey-patching, retry vô điều kiện được thay thế hoàn toàn bằng hệ thống kiểu tĩnh, Borrow Checker, Ownership, Enum Result/Option của Rust |
| **Cài đặt mới trong Chủ đề 26** | 74 | ✅ **Chương 86–90** | Vòng lặp SSE, chặn max_tokens, KV-cache prefix freeze, sổ cái PicoDollars, PreToolHook, SecretString, LlmGateway 3 tầng, TurnWal, SessionTree, Saga, Mediator, WorktreeSandbox, LoopDrill |
| **Đại dự án tích hợp Coding-Agent** | 5 | ✅ **Chương 91** | Nối trọn vẹn 5 cơ chế cốt lõi: vòng lặp streaming, công cụ định kiểu, đồ thị kiểm soát, phục hồi sự cố và điều phối tự hành |

> **Kỷ luật phòng sạch cho R0**: Do kho gốc `ashishpatel26` không có giấy phép (`license: null` — All Rights Reserved), toàn bộ 192 mẫu chỉ được tiếp thu dưới dạng phân loại kiến trúc; tuyệt đối không dịch văn xuôi, không chép sơ đồ hay chuyển ngữ mã nguồn Python sang `learn-rs`.

### Bảng 6.2 — Bản đồ phủ 14 Kho GitHub AI / Agent / Context / Loop / Graph / LLM Quốc Tế (`#1`–`#14`)

| # | Kho nguồn | Giấy phép | Quy mô | Trạng thái | Nội dung chắt lọc sang Rust 2024 thuần `std` |
|---|---|---|---:|---|---|
| **#1** | `rohitg00/ai-engineering-from-scratch` | `MIT` | 542 bài, 11k tệp | ◐ **Ch 87–90, 92–97** | Byte-BPE, autograd ngược, MLA, MoE, Paged/RadixAttention, LoRA, GRPO, BM25+RRF, SKILL.md; bỏ thị giác/âm thanh |
| **#2** | `alchaincyf/loop-engineering-orange-book` | `MIT` ("Work") | 9 chương, PDF | ◐ **Ch 88, 90** | Stripe Minions Blueprints, đan xen nút kiểm tra tất định, tách Giám khảo Tầng 1 (Transcript) vs Tầng 2 (Environment) |
| **#3** | `cobusgreyling/loop-engineering` | `MIT` | 723 tệp, 496 tests | ◐ **Ch 89, 90** | Các công cụ `loop-*` (worktree cô lập, context, sync, drill); cài lại bằng Rust 2024 thuần `std` |
| **#4** | `walkinglabs/learn-harness-engineering` | `MIT` | 15 dự án, 2.7k tệp | ◐ **Ch 86, 87, 89** | Pi SessionTree rẽ nhánh không mất dữ liệu, bất biến "Model-visible means logged", kiểm tra kiến trúc; không đụng vào `docs/vi/` |
| **#5** | `jasontang-ai/Context-Engineering` | `MIT` | 298 tệp | ◐ **Ch 86** | Công thức nén ngữ cảnh, bảo toàn tiền tố KV-cache; tự viết mới bằng Rust loại bỏ hoàn toàn lỗi cú pháp Python |
| **#6** | `muratcankoylan/Agent-Skills-for-Context-Engineering` | `MIT` | 511 tệp, 198 tests | ◐ **Ch 87, 90** | Chuẩn SKILL.md 3 tầng, phân cấp AGENTS.md, hiến pháp an toàn SoD RBAC, bánh cóc tự tiến hóa hai tập tách RSI Ratchet |
| **#7** | `dair-ai/Prompt-Engineering-Guide` | `MIT` | 1.5k tệp | ◐ **Ch 88** | Khung suy luận ToT (Tree of Thoughts), Plan-and-Solve, Reflexion, đóng vai trò nền tảng cho đồ thị nhận thức |
| **#8** | `codejunkie99/graph-engineering` | `MIT` | 10 tệp | ◐ **Ch 88** | Đặc tả đồ thị kép InfoGraph (ngữ cảnh 1-hop) + PlanDag (thực thi phi chu trình song song theo sóng Kahn, AoT) |
| **#9** | `datawhalechina/hello-agents` | `CC BY-NC-SA 4.0` | 2.6k tệp | ◐ **Ch 86, 88, 89** | **Tường lửa nghiêm ngặt**: CẤM dịch văn bản/chép hình/chuyển mã; chỉ tiếp thu công thức toán RRF và chuẩn giao thức mở MCP/A2A/ANP |
| **#10** | `langchain-ai/agents-from-scratch` | `MIT` | 85 tệp | ◐ **Ch 88** | Máy trạng thái nút `StateGraph<S>` có điểm ngắt duyệt HITL (Accept/Edit/Respond/Ignore) chuyển hóa thành trí nhớ thủ tục |
| **#11** | `pguso/agents-from-scratch` | `MIT` | 44 tệp | ◐ **Ch 88** | Cơ chế Atom of Thought (AoT) kết hợp biểu diễn đồ thị nhận thức và đánh giá cục bộ |
| **#12** | `decodingai-magazine/building-a-coding-agent-from-scratch-course` | `Apache-2.0` | 700 tệp, 2.6k tests | ◐ **Ch 86, 87, 90, 91** | Vá tệp nguyên tử bằng băm nội dung CAS, trần ngữ cảnh đệ quy, khai thác vết lỗi để đánh giá |
| **#13** | `rasbt/LLMs-from-scratch` | Modified `Apache-2.0` | 365 tệp, 96 tests | ◐ **Ch 92–95** | **Tường lửa sách Manning**: loại trừ sách in và hình ảnh; 100% văn xuôi, sơ đồ và code viết mới bằng Rust 2024 thuần `std` |
| **#14** | `FareedKhan-dev/train-llm-from-scratch` | `MIT` | 288 tệp, 118 tests | ◐ **Ch 93–97** | Cài đặt lại toàn diện kiến trúc Transformer hiện đại, bộ tối ưu Muon/AdamW, căn chỉnh DPO và học tăng cường GRPO |

**Tổng kết trung thực.** Toàn bộ 15 nguồn quốc tế đã được chắt lọc nghiêm ngặt theo nguyên tắc phòng sạch: không sao chép nguyên văn, không phụ thuộc framework cồng kềnh, chuyển hóa toàn bộ các cơ chế tinh hoa thành 12 chương và 12 crate Rust 2024 thuần `std` có kiểm thử độc lập.

---

## 8. Bản đồ phủ 33 Kho Red/Blue Team & Tác tử Pentest Quốc Tế (Chủ đề 28)

Chủ đề 28 (Ch 98–105) không bịa ra nguyên lý: mọi kiến trúc trong đó đều được rút ra từ nghiên cứu sâu 33 kho mã nguồn Red/Blue team hàng đầu. Toàn bộ là **clean-room re-implementation bằng Rust 2024 thuần `std`** — không sao chép một dòng mã nào.

### Bảng 8.1 — Nguyên lý kiến trúc được tiếp thu

| Nguyên lý | Kho nguồn tiêu biểu | Thể hiện trong giáo trình |
|---|---|---|
| **Kiểm chứng sự thật nền** — không tin lời tự báo cáo của tác tử, mà kiểm `whoami` thật | `hackingBuddyGPT` (TU Wien) | Ch 102 `GroundTruthVerifier`, Ch 105 bất biến *Ground-truth Verification* |
| **Chứng minh bằng khai thác** — chỉ báo cáo lỗ hổng kèm PoC chạy được, tỷ lệ báo động giả = 0 | `Strix` | Ch 104 `ProofByExploitation`, Ch 105 `ValidationAgent` |
| **Phân tách đa tác tử** — trinh sát / khai thác / xác thực tách riêng | `PentAGI`, `Strix` | Ch 105 `ReconAgent` · `ExploitAgent` · `ValidationAgent` · `OrchestratorAgent` |
| **Bền vững phiên pentest** — dừng rồi nối lại không mất ngữ cảnh | `PentestGPT` | Ch 105 `SessionManager` |
| **Hàm phần thưởng RL** — thưởng khi chiếm host, phạt khi bị phát hiện hoặc làm sập dịch vụ | `CyberBattleSim` (Microsoft) | Ch 105 `AttackRewardFunction`, `AttackPathOptimizer` (tabular Q-learning) |
| **Vòng lặp tác tử tối giản** — đơn giản nhưng hiệu quả | `hackingBuddyGPT` | Ch 105 `AutonomousPentestAgent::run` |
| **Kiểm thử bảo mật LLM** — prompt injection, jailbreak, rò rỉ dữ liệu huấn luyện | `PyRIT` (Microsoft), `garak`, `promptfoo` | Ch 100 `LlmSecurityProber` |
| **Đối kháng Red-vs-Blue** — đội đỏ tấn công, đội xanh phòng thủ, cả hai cùng tiến bộ | `CyberBattleSim`, `autonomous-red-team` | Ch 105 `BlueTeamDefender`, `RedVsBlueSim` |
| **Phát hiện 0day không cần mô hình** — phân tích tĩnh + heuristic | `vulnhuntr` | Ch 104 `StaticVulnScanner` (14 luật), `VulnDatabase` (64 mục CWE) |

> **Kỷ luật phòng sạch**: Metasploit (BSD), Impacket (Apache-2.0 nhưng Python) và mọi framework khai thác hiện có đều **không** được sao chép. Tài liệu tham khảo chỉ gồm các **đặc tả công khai**: RFC 1321 (MD5), RFC 1320 (MD4), RFC 4120 (Kerberos 5), RFC 3962 (AES-CTS Kerberos), RFC 8439 (ChaCha20), RFC 7748 (X25519), RFC 1928/1929 (SOCKS5), RFC 826 (ARP), RFC 1035 (DNS), RFC 791 (IPv4), MS-NLMP (NTLM), FIPS-197 (AES), FIPS-180-4 (SHA-256).

---

## 9. Cái gì cố tình KHÔNG có trong giáo trình

Ghi rõ để bạn không đi tìm:

- **Mã dùng framework thật trong workspace.** Các chương 61, 62, 63, 66, 68, 72, 79 chỉ giữ **lõi thuần tuý** trong crate, để `cargo test --workspace` chạy được offline, không cần SDK, không cần mạng, không cần bo mạch. Mã dùng Axum, Leptos, Tauri, `cosmwasm-std`, `solana-program`, RHDL nằm trong phần lý thuyết của chương.
- **Lời khuyên đầu tư.** Sách này dạy cách xây hệ thống, không dạy nên mua gì.
- **Số liệu lãi lỗ đáng tin.** Mọi phiên giao dịch trong sách đều là **tổng hợp**. Chương 85 giải thích rõ vì sao con số lãi lỗ của nó là một sản phẩm phụ của mô hình, và vì sao thứ đáng tin là các **bất biến**.
- **Định danh tiếng Việt trong các crate của workspace.** Từ bản 85 chương, mọi tên struct, enum, trường, hàm, biến **và cả tên hàm kiểm thử** trong `code/` đều bằng **tiếng Anh**; (các đoạn mã minh hoạ chỉ nằm trong markdown — không thuộc crate nào — vẫn còn khoảng 420 định danh tiếng Việt, đang chờ chuyển) phần giảng nghĩa nằm ở **comment tiếng Việt** ngay trên định danh. Học viên đọc `OrderBook` sẽ nhận ra ngay khi mở tài liệu một crate thật, còn `SoLenh` thì không. Bảng đối chiếu tên cũ ↔ tên mới nằm ở mục 22 của [`GLOSSARY.md`](./GLOSSARY.md).
- **Trọng số tỷ tham số, FFI CUDA/BLAS hoặc sinh văn bản tự nhiên mở trong crate LLM.** Các crate Chủ đề 27 (`ch92`–`ch97`) cài đặt chính xác 100% toán học BPE, Autograd, RoPE/GQA/MLA/MoE, Muon, PagedAttention/Speculative/Int8, LoRA/DPO/PPO/GRPO trên kích thước vi mô tất định (`d_model = 16..32`) để chạy kiểm thử offline dưới 150ms không thư viện ngoài; phần liên kết thư viện lớn (`candle`, `burn`, `safetensors`) và triển khai cụm GPU phân tán nằm trong phần lý thuyết mở rộng.
- **Mã khai thác chạy trên hệ thống thật.** Toàn bộ Chủ đề 28 (Ch 98–105) và Chủ đề 29 (Ch 106–112) là **giáo dục thuần túy**: mọi mô phỏng chạy trên dữ liệu tổng hợp tất định (`MockFilesystem`, `MockNetwork`, `MockShell`, `MockWiFiLab`, `MockADMapper`, `MockADAttacks`, `MockOSINTAgent`, `MockPostExploit`, `MockReportingLab`, `MockCapstoneLab`) hoặc trên binary do chính giáo trình tạo ra bằng `unsafe`. Không mã nào kết nối tới hệ thống thật ngoài loopback; các socket đều bind `127.0.0.1:0`. Crate wireless không nhận interface, không điều khiển radio và không phát/deauthenticate frame. Crate AD không có LDAP/RPC/SMB query, Kerberos network call, credential thật hoặc collector; `ch108` cũng không có credential dumping, process injection, token manipulation hay replication RPC. Crate `ch109` là passive-only trên `.example` và RFC1918, không query OSINT, API key, secret thô hay dữ liệu cá nhân thật. Crate `ch110` chỉ audit snapshot read-only dùng vị trí ảo `virtual://`, không chạm OS/process/filesystem thật và cấm thu thập credential hay hướng dẫn evasion. Crate `ch111` kiểm tra Scope/RoE trước khi chạy module, tính CVSS 3.1 và kết xuất báo cáo JSON/Markdown tất định trên dữ liệu tổng hợp, tự động che secret/PII và cấm đưa credential thô hay claim khai thác chưa xác minh vào báo cáo. Crate `ch112` điều phối 6 adapter giả lập qua trait chung `PentestModule`, khóa checkpoint/resume, thực thi đối kháng Red-vs-Blue tất định và **giữ Cloud pentest nằm ngoài phạm vi Phần II**.
- **Công cụ khai thác dùng sẵn.** Không Metasploit, không Impacket, không `hashcat`, không `sqlmap`. Tất cả được cài lại từ đầu bằng Rust thuần `std` theo đặc tả RFC/FIPS công khai.
- **Nội dung bản quyền của các nguồn tham khảo.** Chúng ta dùng phân loại và tên bài để định hướng, rồi tự cài lại từ đầu bằng Rust.
- **Kết nối LLM thật, crawler mạng thật hay cửa sổ GPU thật trong Chủ đề 30–31.** Các crate từ Chương 113 đến 124 chạy 100% offline qua các `Mock*` trait/runtime (`MockRuntime`, `MockOmoHost`, `Drive`, `MockTerminal`, `MockOmpHost`, `MockSiteFixture`, `MockStudioShell`, `MockLlmProvider`, `InMemoryMcpClient`) trên đồng hồ ảo và `BTreeMap`, giữ kiểm thử tất định dưới 100 ms trên mọi hệ điều hành và sẵn sàng cho `wasm32-wasip1`. Riêng `ch121` bổ sung tùy chọn `--ollama` dùng `std::net::TcpStream` chỉ kích hoạt trên máy native (`#[cfg(not(target_arch = "wasm32"))]`).

---

## 10. Cách tự kiểm chứng

```bash
cd code
cargo build --workspace          # phải 0 cảnh báo, 0 lỗi
cargo test  --workspace          # phải toàn xanh
cargo run -p ch85                # hệ sinh thái HFT tích hợp, hai sàn
cargo run -p ch91                # đại dự án tác tử lập trình tự hành an toàn
cargo run -p ch97                # đại dự án đường ống micro-LLM suy luận end-to-end
cargo run -p ch104               # bộ công cụ Red Team, chứng minh bằng khai thác
cargo run -p ch105               # tác tử pentest tự hành đa tác tử, RL, red-vs-blue
cargo run -p ch106               # phòng lab wireless/OSWP trên dữ liệu tổng hợp
cargo run -p ch107               # AD enumeration/graph trên snapshot tổng hợp
cargo run -p ch108               # AD attack preconditions, telemetry và remediation giả
cargo run -p ch109               # Agentic OSINT thụ động, evidence graph và checkpoint giả
cargo run -p ch110               # Post-exploitation audit, persistence, lateral DFS và cleanup lũy đẳng giả
cargo run -p ch111               # Methodology, RoE/Scope, EvidenceChain, CVSS 3.1 & báo cáo tất định giả
cargo run -p ch112               # Red Team Capstone II: điều phối 6 module, checkpoint/resume, Red-vs-Blue & RL trên MockCapstoneLab
cargo run -p ch113               # OpenCode thuần hàm: CQRS EventLog, phân quyền đại số, ảnh chụp Merkle & MockRuntime
cargo run -p ch114               # Oh-My-OpenCode thuần hàm: định tuyến danh mục, hook Kleisli 5 tầng, cổng lũy đẳng & Boulder/WAL trên MockOmoHost
cargo run -p ch115               # OpenCode Rune thuần hàm: hạt nhân không unsafe, bộ lập lịch Kahn 4 pha, máy Attempt & DSL UI sinh trên Drive
cargo run -p ch116               # Pi thuần hàm: 4 công cụ, chuyển ngữ cảnh đa nhà cung cấp, cây phiên JSONL & TUI vi sai trên MockTerminal
cargo run -p ch117               # Oh-My-Pi thuần hàm: Hashline v2, TTSR du hành thời gian, VFS URL nội bộ & cô lập CoW trên MockOmpHost
cargo run -p ch118               # OpenSEO thuần hàm: tách HTML 0-DOM, AuditReport Monoid, đồ thị liên kết & GEO NullableSum trên MockSiteFixture
cargo run -p ch119               # OpenDesign thuần hàm: Token 4 tầng + HSV, Huet Zipper Undo/Redo, Critique Theater & CLI adapters
cargo run -p ch120               # Capstone III: Functional Agentic Studio hợp nhất cả 7 kiến trúc trên MockStudioShell
cargo run -p ch121               # Agent Harness M00-03: Baseline vs Vòng lặp tác tử + ToolRegistry thuần std (--ollama tùy chọn)
cargo run -p ch122               # Agent Harness M04-07: Ghim ngữ cảnh, Trí nhớ bền vững, Typestate DAG & Tự phản biện
cargo run -p ch123               # Agent Harness M08-11: Semaphore song song, HITL guardrails, Tracer JSONL/ASCII & Đa tác tử
cargo run -p ch124               # Capstone IV (M12-14): PromptRegistry, MicroUsd, Cache FNV-1a, MCP JSON-RPC & Kiểm toán 7 điểm
cargo run -p ch125               # Đồng thời tầng thấp: SpinLock, OneShot, MiniArc, TaggedTreiberStack, SeqSnapshot & Pin
cargo run -p ch126               # DSA nâng cao: AVL, LLRB Red-Black, LazySegTree, Aho-Corasick, Bellman-Ford, Tarjan SCC, A* & Dinic
cargo run -p ch127               # Trình biên dịch & Bytecode VM: Lexer<'src>, Pratt Parser, TypeChecker, Stack VM & Mark-Sweep GcHeap
cargo run -p ch128               # Động cơ SQL, CBO, Vectorized 64-Row ColumnBatch & Phục hồi sự cố ARIES 3 pha
cargo run -p ch129               # Mật mã học hiện đại: Constant-Time, ChaCha20-Poly1305, HKDF, X25519 & TLS 1.3 khớp RFC
cargo run -p ch130               # Unified GAP Gateway: Progressive Discovery (651 tokens), ADR-017 crossover & System-1 (0 tokens)
cargo run -p ch131               # Zero-Trust GAP Governance: Cedar RBAC, Rule-of-Two, SSRF IPv4/IPv6 CIDR & Chained ReceiptLedger
cargo run -p ch132               # Safe-Rust LMAX Disruptor: CachePadded<64B>, SPSC/MPSC/SPMC, Diamond 3-Lane WAL & MicroBatchCoalescer
cargo run -p ch133               # Capstone V (GAP v1.5.1): GAPB 10-byte Binary Wire, Two-Tier Cache, GatewayAdmission, RUN-060 & CUA-014/015
cargo run -p ch134               # Semantic-First Computer Use (M19 / CUA-001..016): RFC 6455, W3C WebMCP, SecretVault, Fixed-Argv & Panic-Free UI Graph
```

Nếu một con số trong sách không khớp với thứ máy bạn in ra, hãy tin cái máy bạn in ra và mở một issue.
