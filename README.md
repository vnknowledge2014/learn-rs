# 🦀 Rust Masterclass: Hành Trình Từ Con Số 0 Đến System Design

Chào mừng bạn đến với khóa học **Rust Masterclass** bằng tiếng Việt! Đây không phải một cuốn sách giáo khoa khô khan. Đây là một hành trình được thiết kế đặc biệt dành cho **những người chưa từng viết một dòng code nào** và **không có nền tảng về toán học**.

Dựa trên cốt lõi của cuốn *Rust All-in-One For Dummies*, giáo trình đã được biên soạn lại hoàn toàn, mở rộng và tùy biến để giải thích những khái niệm phức tạp nhất của khoa học máy tính thông qua các ví dụ thực tế trong đời sống hằng ngày (quán phở, bãi đỗ xe, thư viện, phòng công chứng, cửa kiểm tra sân bay).

**134 chương · 33 chủ đề · 142 crate · 4.439 bài kiểm thử.** Toàn bộ mã nguồn biên dịch được; 142/142 crate đều có bộ kiểm thử tự động riêng.

---

## 🎯 Đối Tượng Của Khóa Học

- **Người mới bắt đầu tuyệt đối:** Bạn không cần biết gì về lập trình.
- **Người "sợ toán":** Không có công thức đại số hay hình học nào bắt buộc. Mọi khái niệm — kể cả Big-O hay Vị nhóm — đều được giải thích bằng tư duy logic và ví dụ đời thực trước, ký hiệu toán học chỉ đến sau.
- **Lập trình viên muốn học Rust:** Nếu bạn đã biết code nhưng thấy Rust khó hiểu (đặc biệt là Borrow Checker), những "ví dụ không dùng toán" ở đây sẽ giúp bạn giác ngộ.
- **Kỹ sư muốn đi xuống tầng thấp hoặc ra ngoài web:** Chủ đề 18–21 đưa bạn tới hệ điều hành, giao thức mạng, vi điều khiển `no_std`, thiết kế mạch số, game engine và hệ thống giao dịch — những nơi Rust có lợi thế thật sự chứ không chỉ là lựa chọn thời thượng.
- **Người muốn đi thật sâu vào một lĩnh vực:** Chủ đề 22–33 (Chương 70–134) là mười hai chặng chuyên sâu độc lập — blockchain dựng từ số không, hệ sinh thái giao dịch tần suất cao, hiệu năng cấp phần cứng FPGA/CPU/GPU, tài chính định lượng, kỹ nghệ bộ khung tác tử AI cấp sản xuất, kiến trúc suy luận/hậu huấn luyện LLM/RLVR từ số không, kỹ sư bảo mật tấn công/tác tử pentest tự hành, wireless/Active Directory/Agentic OSINT/kiểm kê hậu khai thác/methodology-reporting-CVSS cùng Red Team Capstone II, xây dựng lại từ đầu bảy hệ sinh thái công cụ AI hiện đại kèm đại dự án Capstone III, chuyển thể trọn vẹn khóa học **Agent Harness** (`jiminelee/agent-harness-course`, Modules 00–14) sang Rust 2024 thuần `std` kèm giao thức MCP & kiểm toán sản xuất Capstone IV, nền tảng Khoa học Máy tính & Hệ thống Cốt lõi nâng cao (Atomics/Pin/Lock-Free, AVL/Red-Black/Segment Tree/Aho-Corasick/Tarjan/Dinic, Compiler/Pratt/Bytecode VM/Mark-Sweep GC, Động cơ SQL + CBO + Vectorized Batch + ARIES 3 pha, Mật mã học hiện đại ChaCha20-Poly1305/HKDF/X25519/TLS 1.3 đối chiếu RFC), và **Kiến trúc Giao thức Agent Hiệu năng cao GraphProtocol GAP v1.5.1 / M17–M20** (Unified Gateway & Progressive Discovery `651` token / System-1 & M18 `NOUL`/Conformal `output_tokens == 0`, Zero-Trust Cedar + SSRF/IMDS CIDR + Multi-URI `Redactor` + TOFU + `ReceiptLedger`, Safe-Rust LMAX Disruptor + `PublishGuard`/`ParkSignal` & Diamond WAL, Capstone V `GAPB v1` 10B binary + `GAPB_KNOWN_FLAGS_MASK` + Two-Tier Cache `35.15x` + `GatewayAdmission`/`RUN-060` + `CUA-014/015`, và **Semantic-First Computer Use `CUA-001..016` + `canonicalize_hotkey` + `gap-approval-v2`**). Mỗi chặng đọc được riêng sau khi đã xong Chương 01–30.
- **Người đã biết Rust muốn học lập trình hàm nghiêm túc:** Chủ đề 3 (Chương 13–20) đi trọn con đường từ hàm thuần túy tới Monad và mô hình hóa nghiệp vụ bằng kiểu — đầy đủ luật, đầy đủ kiểm thử.

---

## 🚀 Bắt Đầu Trong 3 Phút

```bash
# 1. Cài Rust (nếu chưa có)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh     # macOS / Linux
# Windows: tải rustup-init.exe từ https://rustup.rs/
# Yêu cầu Rust 1.95 trở lên (edition 2024). Đã kiểm tra với 1.95 và 1.98; bản cũ hơn chưa được thử.

# 2. Chạy thử chương trình minh họa của một chương bất kỳ
cd code
cargo run -p ch14        # Chương 14: Ghép hàm, Curry hóa, Áp dụng từng phần
cargo run -p ch20        # Chương 20: Newtype, Smart Constructor, Typestate

# 3. Chạy toàn bộ bài kiểm thử trong sách
cargo test --workspace
```

Không muốn cài gì cả? Các đoạn mã chỉ dùng thư viện chuẩn đều copy-paste chạy được trên [Rust Playground](https://play.rust-lang.org/).

---

## 📚 Lộ Trình Học Tập (33 Chủ Đề — 134 Chương)

Mục lục đầy đủ nằm ở **[SUMMARY.md](./SUMMARY.md)**. Thứ tự đọc, đồ thị phụ thuộc và tám nhánh theo mục tiêu nằm ở **[ROADMAP.md](./ROADMAP.md)** — đọc nó trước. Lộ trình chia làm ba chặng:

| Chặng | Chủ đề | Chương | Bạn có được gì |
|---|---|---|---|
| **I. Nền tảng** | 1–5 | 01–30 | Viết Rust thành thạo: sở hữu, lập trình hàm, macro, cấu trúc dữ liệu |
| **II. Hệ thống** | 6–21 | 31–69 | Dựng sản phẩm thật: CSDL, bảo mật, phân tán, web, nhúng, HĐH, game |
| **III. Chuyên sâu** | 22–33 | 70–134 | Mười hai lĩnh vực Rust, Khoa học Máy tính & Giao thức Agent GAP v1.5.1 |

Tóm tắt từng chủ đề:

| # | Chủ đề | Chương | Nội dung cốt lõi |
|---|---|---|---|
| 1 | **Lập Trình Cơ Bản** | 01–05 | CPU, RAM, bit và byte (ví dụ: công tắc đèn), cài đặt Rust, biến, hàm, vòng lặp, Stack vs Heap |
| 2 | **Cú Pháp & Thiết Kế Rust** | 06–12 | Chinh phục Borrow Checker bằng ví dụ sổ đỏ nhà đất và thẻ thư viện. Struct, Enum, `Option`, `Result`, Trait, Generic |
| 3 | **Lập Trình Hàm** | 13–20 | Hàm thuần túy → ghép hàm & curry hóa → closure → đường ống iterator đầy đủ → bộ kết hợp & lập trình hai đường ray → nửa nhóm/vị nhóm kèm luật → hàm tử/đơn nguyên → mô hình hóa nghiệp vụ bằng kiểu |
| 4 | **Siêu Lập Trình** | 21–24 | `macro_rules!`, tính vệ sinh, macro thủ tục với `syn`/`quote`, custom derive |
| 5 | **Cấu Trúc Dữ Liệu & Thuật Toán** | 25–30 | Big-O không dùng đại số, mảng, danh sách liên kết, ngăn xếp, hàng đợi, cây, bảng băm, đồ thị |
| 6 | **Cơ Sở Dữ Liệu Từ Bên Trong** | 31–36 | Slotted-Page, Buffer Pool, B+ Tree, WAL, LSM-Tree, MVCC, và tự viết engine Mini-Bitcask |
| 7 | **Bảo Mật & Tấn Công Hệ Thống** | 37–42 | Bản đồ bộ nhớ ảo, Buffer Overflow, Use-After-Free, Format String, Unsafe Rust, tự chế công cụ quét cổng |
| 8 | **Vibe Coding cùng AI** | 43–47 | Từ "thợ gõ phím" thành kiến trúc sư: prompt hệ thống, cửa sổ ngữ cảnh, SDD, trình biên dịch làm trọng tài |
| 9 | **Thiết Kế Hệ Thống Phân Tán** | 48–54 | Tokio & epoll, mô hình Actor, REST/gRPC, Redis caching, định lý CAP, thuật toán Raft, đại dự án tốt nghiệp |
| 10 | **Kiểm Thử & Chất Lượng** | 55 | Kim tự tháp kiểm thử: unit/integration/E2E, TDD, BDD, property-based, doctest, mocking, fuzzing |
| 11 | **Kỹ Nghệ Tác Tử AI** | 56 | Context/Harness/Loop/Graph Engineering — ngân sách ngữ cảnh, công cụ như hợp đồng kiểu, vòng lặp có phanh, GraphRAG |
| 12 | **Bảo Mật Web (OSWE)** | 57 | SQLi, XSS, IDOR, SSRF, xác thực, path traversal, Top 10 OWASP dưới góc nhìn Rust |
| 13 | **Kỹ Nghệ Dữ Liệu (DE/DA)** | 58 | Mini-DataFrame dạng cột, ETL, group-by, window, join — nền của Polars/Arrow |
| 14 | **Thiết Kế Hệ Thống Mở Rộng** | 59 | Cân bằng tải, băm nhất quán, giới hạn tần suất, back-pressure |
| 15 | **Khoa Học Máy Tính** | 60 | Quy hoạch động, quay lui, tham lam, lý thuyết số — LeetCode kinh điển |
| 16 | **Web: Backend & Frontend** | 61–62 | Axum (định tuyến, extractor, state); Leptos/WASM (reactivity, Virtual DOM) |
| 17 | **Desktop & Đa Nền Tảng** | 63 | Kiến trúc Elm, IPC; Tauri 2.0 + Svelte, gpui, wgpu |
| 18 | **Hệ Điều Hành & Mạng** | 64–65 | Lập lịch CPU, phân trang & nghịch lý Bélády, bế tắc; đóng gói theo tầng, máy trạng thái TCP, AIMD, CIDR, DNS |
| 19 | **Nhúng & Phần Cứng Số** | 66–67 | `no_std`, MMIO, typestate cho GPIO, số Q16.16; cổng logic, flip-flop, đường ống, đường tới hạn |
| 20 | **Lập Trình Game** | 68 | Vòng lặp bước cố định, Euler nửa ẩn, va chạm AABB, băm không gian, kiến trúc ECS |
| 21 | **Giao Dịch Thuật Toán** | 69 | Sổ lệnh ưu tiên giá–thời gian, động cơ khớp lệnh, cổng rủi ro typestate, bộ kiểm định chiến lược |
| 22 | **Blockchain & Web3** | 70–73 | SHA-256 tự cài đối chiếu FIPS, cây Merkle, UTXO, PoW; Kademlia, gossip, quorum Byzantine đúng công thức; CosmWasm & Solana; Keccak-256 kiểm bằng selector ERC-20, ABI, RLP, EIP-1559 |
| 23 | **Hệ Sinh Thái HFT** | 74–78, **85** | Phân vị độ trễ, vòng Disruptor, giao thức nhị phân & phát hiện khe, sổ lệnh L2/L3, phục dựng phiên bằng đồng hồ ảo, cổng rủi ro trước lệnh, AMM/MEV/chênh lệch CEX–DEX — và **chương 85 nối cả năm thành một hệ chạy end-to-end trên hai sàn** |
| 24 | **Hiệu Năng Phần Cứng** | 79–81 | Tư duy FPGA cho giao dịch (RHDL/Hardcaml); cache, dự đoán rẽ nhánh, ILP, SIMD (LeetCPU); SIMT, gộp truy cập, xung đột ngân hàng (LeetGPU) |
| 25 | **Tài Chính Định Lượng** | 82–84 | Chỉ báo có bất biến chống nhìn trộm tương lai; Black-Scholes, Greeks, biến động ngụ ý; đồng liên kết, Kalman, VaR/ES, kiểm định tiến (OpenAlgo) |
| 26 | **Kỹ Nghệ Tác Tử Cấp Sản Xuất** | 86–91 | Vòng lặp SSE, kinh tế học KV-cache & LiveContextMirror, chuẩn SKILL.md, đồ thị kép InfoGraph & StateGraph HITL, độ bền WAL/Saga, MCP/A2A/ANP, điều phối đa tác tử, LoopDrill evals và đại dự án Coding-Agent |
| 27 | **LLM & RLVR Từ Số Không** | 92–97 | Byte-Level BPE & autograd ngược; Transformer hiện đại (RMSNorm, RoPE/YaRN, SwiGLU, GQA, MLA, MoE); Muon & Paged/RadixAttention, giải mã suy đoán, Int8; Masked SFT, LoRA, DPO..KTO; RLVR (GRPO/Dr.GRPO/DAPO/GSPO) và đại dự án Micro-LLM |
| 28 | **OSCP Thế Hệ Mới** | 98–105 | Phòng thí nghiệm khai thác nhị phân (De Bruijn, shellcode encoder, ROP); bộ công cụ mạng (SOCKS5, fingerprint, ARP/DNS spoofing); động cơ khai thác web & bảo mật LLM (blind SQLi, JWT, prompt injection); Kerberos & bẻ khoá băm (MD4/MD5/RC4/AES, ASN.1); leo thang đặc quyền Linux/Windows có kiểm chứng sự thật nền; xoay chiều & C2 (ChaCha20, X25519, obfuscation); và hai đại dự án: Red Team Exploit Kit + Tác tử Pentest Tự hành đa tác tử |
| 29 | **OSWP, Active Directory, OSINT & Red Team Methodology — Phần II** | 106–112 | RF/802.11, WPA2/WPA3, handshake/PMKID trên `MockWiFiLab`; AD domain/LDAP/Kerberos/GPO/ACL và typed graph trên `MockADMapper`; roasting/delegation/DCSync/PtH-OPtH, evidence và remediation trên `MockADAttacks`; Agentic OSINT thụ động, 6 nguồn mock, evidence graph và checkpoint/resume trên `MockOSINTAgent`; kiểm kê hậu khai thác read-only, persistence, lateral DFS, telemetry gap, exfil-risk metadata và cleanup lũy đẳng trên `MockPostExploit`; Rules of Engagement, Scope/third-party/stop-condition gates, EvidenceChain tự che secret/PII, khử trùng lặp độc lập hoán vị, CVSS v3.1 FIRST.org (Roundup Appendix A), BusinessPriority, retest và báo cáo JSON/Markdown tất định trên `MockReportingLab`; và đại dự án tốt nghiệp Red Team Capstone II trên `MockCapstoneLab` (trait `PentestModule` chung cho 6 adapter, `ModuleRegistry`, preflight chặn trước module 1, `OrchestratorCheckpoint`/`resume`, đối kháng Red-vs-Blue, thưởng RL với bảng penalty dương trừ trong công thức, và `CapstoneEvaluator` khớp byte); không radio, socket, directory, OSINT network call, Cloud pentest hay thao tác OS thật |
| 30 | **Công Cụ AI Hiện Đại Bằng Rust Thuần & Lập Trình Hàm** | 113–120 | Ch 113 OpenCode (Event Sourcing CQRS, phân quyền đại số `Policy`, `Endo<S>` plugins, Shadow Merkle, nén 5 mức, SSE `EventFeed`); Ch 114 Oh-My-OpenCode (`ConfigLayer` Monoid + `UserOnlyKeys`, định tuyến 9 danh mục + `ModelGate`, Hashline v1 `LINE#ID`, hook Kleisli 5 tầng, `ConcurrencyPool` FIFO + `PromptAsyncGate`, Boulder/Ralph→Goal & WAL DAG + AST-Grep/LSP); Ch 115 OpenCode Rune (zero-`unsafe` `Slot<T>`/`Tracked<T>`, Typestate `KernelBuilder` Kahn 4 pha, `OverlayStack` & `OverlayDispatcher`, `Attempt`-guarded `PromptQueue` & `WriteBehind`, DSL UI `mini-rune-parts` + catamorphism, `ContractSpec` + `CommandRegistry` & headless `Drive`); Ch 116 Pi (tối giản 4 công cụ, `EventStream` Mealy fold + chuyển ngữ cảnh đa nhà cung cấp `transform_messages`, máy trạng thái 2 hàng đợi `Steering`/`FollowUp`, cây phiên JSONL v3 + con trỏ `leaf` + LCA, hook `ControlFlow` bảo toàn `SystemMessage` & TUI vi sai `diff_screen`); Ch 117 Oh-My-Pi (Hashline v2 `[path#4HEX]` + `PUT`/`CUT` + `@register` + `relocate_lines`, TTSR 3 tầng & hoàn tác phẫu thuật `discard`, `InternalUrlRouter`, CoW `WorkspaceOverlay` + `Workpool` + `AdvisorWatcher` + `StablePrefix`/`LiveSteering`); Ch 118 OpenSEO (`SafePublicUrl` SSRF từng hop, bộ tách HTML 0-DOM `Iterator::fold` + `SourceMap`, `AuditReport` Monoid + `RenderDiff`, `SiteGraph` chu trình/mồ côi, Priority Frontier + 429 backoff, GEO `NullableSum` & MCP JSON-RPC); Ch 119 OpenDesign (hợp đồng token 4 tầng + bảng màu HSV 10 bậc, Figma IR `Rc<DesignNode>` + Auto-Layout 2 lượt, Huet `NodeZipper` + `EditPatch` Undo/Redo, Codegen + `DeliverableSyntax`, `PromptComposer` 8 tầng, Critique Theater Jury & bộ thích ứng CLI hướng dữ liệu); và **Ch 120 Capstone III: Functional Agentic Studio** hợp nhất cả 7 kiến trúc trong một Lõi Thuần Hàm tất định trên `MockStudioShell` |
| 31 | **Tác Tử AI Thực Chiến Bằng Rust Thuần `std` (Agent Harness)** | 121–124 | Chuyển thể trọn vẹn 15 mô-đun từ `jiminelee/agent-harness-course` (MIT) sang Rust 2024 thuần `std` (0 crate ngoài): Ch 121 JSON RFC-8259 tất định (`BTreeMap`), `MockLlmProvider` + `OllamaTcpProvider` (`TcpStream`), máy tính đệ quy xuống `eval_math_expr` & `ToolRegistry`; Ch 122 `ContextManager` ghim `System + Goal`, `InMemoryStore`/`JsonFileStore` ghi nguyên tử, Typestate `PlanSession<Draft \| Executing \| Done>` + Kahn DAG & `ReflectionRunner`; Ch 123 `Semaphore` (`Mutex + Condvar` + RAII), HITL `ApprovalGate` + `AuditLog`, `Tracer` JSONL/ASCII & `SubAgentOrchestrator` cô lập ngữ cảnh; và **Ch 124 Capstone IV** hợp nhất `PromptRegistry`, kế toán số nguyên `MicroUsd`, cache FNV-1a, **MCP JSON-RPC 2.0 thuần `std`** (`inspect_tools` 0 token LLM) & kiểm toán 7 tiêu chí sản xuất |
| 32 | **Nền tảng Khoa học Máy tính & Hệ thống Cốt lõi Nâng cao** | 125–129 | Năm trụ cột giáo trình đại học & sản xuất bằng Rust 2024 thuần `std`: Ch 125 Đồng thời tầng thấp (`SpinLock` TTAS, `OneShotSlot` + `Drop`, `MiniArc` `Release`/`Acquire` fence, `TaggedTreiberStack` chống ABA, Boehm-2012 UB-free `SeqSnapshot`, `SelfRefBuffer` `Pin<Box>` + `PhantomPinned`); Ch 126 DSA nâng cao (`AvlTree`, `RbTree` LLRB, `LazySegTree`, `AhoCorasick`, `bellman_ford`, `tarjan_scc`, `astar_grid`, `Dinic` Max-Flow/Min-Cut); Ch 127 Trình biên dịch & Máy ảo (`Lexer<'src>` zero-copy, Pratt Parser, `TypeChecker` 2 pha, `Compiler` backpatching, Stack `Vm` & Mark-Sweep `GcHeap` thu hồi chu trình); Ch 128 Động cơ SQL (`parse_sql`, CBO đẩy lọc/tỉa cột/chọn nhánh build, Volcano vs Vectorized 64-Row `ColumnBatch` khớp 100%, phục hồi sự cố **ARIES 3 pha** kèm `CLR`); Ch 129 Mật mã học ứng dụng (`ct_eq`/`ct_cswap`, SHA-256, HMAC, HKDF, ChaCha20-Poly1305, X25519, TLS 1.3 Key Schedule khớp từng byte các chuẩn RFC 8439/5869/7748/8446) |
| 33 | **Giao thức Agent Hiệu năng cao (GraphProtocol GAP v1.5.1)** | 130–134 | Chuyển thể clean-room GraphProtocol (`GAP v1.5.1` / Milestones M17–M20, Apache-2.0) sang Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`): Ch 130 `SchemaCatalog`, `SnapshotRegistry`, Progressive Discovery `651` token + `ADR-017`, `DataLoaderBatcher`, `confluent_tree_fold`, System-1 `Query.gap.decide` + M18 `NOUL`/Conformal/`CalibrationTable` + M20 `safe_fetch_limit`/NaN fail-closed; Ch 131 Cedar RBAC + cô lập tenant, `<gap:untrusted source="...">`, Multi-URI `Redactor`, `EgressGuard` IPv4/IPv6 + IMDS CIDR, fragment bomb/`T2 extend type`, PQC LAN TOFU & `ReceiptLedger`; Ch 132 Safe-Rust LMAX Disruptor (`CachePadded<64B>`, `ParkSignal` `SeqCst` fence, `PublishGuard`, Diamond 3-Lane WAL, `INV-12`, `MicroBatchCoalescer`); **Ch 133 Capstone V** `GAPB v1` (`GAPB_KNOWN_FLAGS_MASK`, `checked_add`), Two-Tier Cache (`35.15x`), `GatewayAdmission`, `RUN-060`, `CUA-014/015`; và **Ch 134** Semantic-First Computer Use (`CUA-001..016`, URL CRLF/`\`, `canonicalize_hotkey`, `gap-approval-v2`, `prod` fail-closed & panic-free UI graph) |

**Phụ lục tra cứu:**
- **[Lộ trình học tập](./ROADMAP.md)**: đồ thị phụ thuộc giữa các chương, tám nhánh học theo mục tiêu, bản đồ phủ 15 nguồn kỹ nghệ tác tử & LLM từ số không, bản đồ phủ 33 kho Red/Blue team cho Chủ đề 28, bản đồ phủ các kho công cụ AI hiện đại cho Chủ đề 30, bản đồ phủ khóa **Agent Harness (Modules 00–14)** cho Chủ đề 31, bản đồ phủ **GraphProtocol `GAP v1.5.1` / Milestones M17–M20** cho Chủ đề 33, bản đồ phủ đầy đủ OpenAlgo (13 khoá / 407 chương), LeetCPU (22 bài) và LeetGPU (99 thử thách) — kèm danh sách những gì **cố tình không** có trong giáo trình.
- **[Phụ lục A: 24 Cấu trúc Đại số Fantasy Land trong Rust](./PHU_LUC_A_FANTASY_LAND.md)**: bản đồ đầy đủ từ Setoid tới Profunctor, mỗi cấu trúc kèm định nghĩa, luật, ánh xạ sang thư viện chuẩn Rust và mã chạy được. Đọc sau Chương 18–20.
- **[Bảng thuật ngữ Việt–Anh](./GLOSSARY.md)**: 753 thuật ngữ đối chiếu nhất quán trên toàn hệ thống (bao gồm bảo mật mục 21, công cụ AI & FP mục 23, Agent Harness & MCP mục 24, KHMT & hệ thống cốt lõi ở mục 25, và giao thức GAP v1.5.1 / M18–M20 ở mục 26), cộng hơn 1500 cặp đối chiếu định danh cũ ↔ mới cho ai đã đọc bản trước.

---

## 🧭 Cấu Trúc Mỗi Chương

Mọi chương đều theo cùng một khuôn, để bạn luôn biết mình đang ở đâu:

1. **Giới thiệu & Mục tiêu học tập** — bạn sẽ làm được gì sau chương này.
2. **Hình tượng hóa đời sống** — một ví dụ đời thực kèm sơ đồ, trước khi có bất kỳ dòng mã nào.
3. **Khái niệm & Cơ chế kỹ thuật chuyên sâu** — chuyện gì thực sự xảy ra dưới nắp ca-pô.
4. **Mã nguồn minh họa thực chiến** — một chương trình hoàn chỉnh, chạy được, có trong thư mục [`code/`](./code/).
5. **Bảng tra cứu lỗi biên dịch** — những lỗi `rustc` bạn *sẽ* gặp, kèm nguyên nhân và cách sửa.
6. **Tóm tắt & Bài tập rèn luyện** — **mọi chương có bài tập đều kèm Gợi ý và Lời giải** ẩn trong thẻ gập (bấm để mở). Toàn bộ lời giải dạng mã đều biên dịch sạch và khớp API của crate tương ứng.

---

## 🔤 Quy Ước Ngôn Ngữ Trong Mã Nguồn

**Định danh bằng tiếng Anh, giảng nghĩa bằng comment tiếng Việt.**

```rust
/// Cổng rủi ro trước lệnh — chặn lệnh xấu **trước khi** nó rời khỏi máy.
/// Không có đường vòng: mọi lệnh đều phải qua đây.
pub struct RiskGate {
    /// Hạn mức vị thế ròng, tính CẢ lệnh đang treo và đang bay.
    pub max_position: Quantity,
    /// Công tắc ngắt khẩn cấp. Vẫn cho lệnh HUỶ đi qua — chặn cả
    /// đường rút chân là cái bẫy, không phải biện pháp an toàn.
    pub kill_switch_on: bool,
}
```

Lý do: bạn học Rust để đọc được mã nguồn thật, mà mọi crate ngoài đời đều đặt tên bằng tiếng Anh. Một cái tên như `SoLenh` chỉ tồn tại trong sách này; `OrderBook` thì bạn sẽ gặp lại ở khắp nơi. Comment tiếng Việt còn giảng được **nhiều hơn** tên biến tiếng Việt từng làm được — nó nói được cả *vì sao*, không chỉ *là gì*.

Toàn bộ văn xuôi, tiêu đề, sơ đồ và bảng biểu vẫn bằng tiếng Việt.

**Thuật ngữ kỹ thuật theo ba tầng**: (1) dịch kèm tiếng Anh ở lần đầu mỗi chương — *quyền sở hữu (ownership)*; (2) giữ nguyên tiếng Anh khi dịch ra sẽ xa lạ hơn — `trait`, `closure`, `borrow checker`; (3) thuật ngữ hiếm thì tra ở bảng. Quy ước đầy đủ và lý do nằm ở đầu **[GLOSSARY.md](./GLOSSARY.md)**. Bảng đối chiếu tên cũ ↔ tên mới: mục 22 của **[GLOSSARY.md](./GLOSSARY.md)**.

---

## 🛠 Mã Nguồn Chạy Được

Toàn bộ chương trình minh họa nằm trong [`code/`](./code/), tổ chức thành một **Cargo workspace** gồm 142 crate (134 crate chương + 1 crate mở rộng Chương 16 + 2 crate macro thủ tục thật cho Chương 23–24 + 3 companion crate thực chiến cho Chương 47, 49, 80 + 1 crate Axum thật cho Chương 61 + 1 crate Phụ lục A):

```bash
cd code
cargo run  -p ch18              # Chương 18: kiểm chứng luật nửa nhóm/vị nhóm
cargo run  -p ch16_mo_rong      # Bộ công cụ Iterator đầy đủ
cargo run  -p ch70              # Chương 70: SHA-256 tự cài + cây Merkle + PoW
cargo run  -p ch76              # Chương 76: phát lại phiên giao dịch bằng đồng hồ ảo
cargo run  -p ch85              # Chương 85: hệ sinh thái HFT tích hợp, hai loại sàn
cargo run  -p ch91              # Chương 91: đại dự án tác tử lập trình tự hành an toàn
cargo run  -p ch97              # Chương 97: đại dự án đường ống micro-LLM suy luận end-to-end
cargo run  -p ch101             # Chương 101: bẻ khoá băm + giao thức Kerberos tự cài
cargo run  -p ch105             # Chương 105: tác tử pentest tự hành đa tác tử, phần thưởng RL, red-vs-blue
cargo run  -p ch106             # Chương 106: wireless security/OSWP với MockWiFiLab tổng hợp
cargo run  -p ch107             # Chương 107: AD/LDAP/Kerberos/graph với MockADMapper tổng hợp
cargo run  -p ch108             # Chương 108: AD attack paths/detection với MockADAttacks tổng hợp
cargo run  -p ch109             # Chương 109: Agentic OSINT & evidence graph với MockOSINTAgent tổng hợp
cargo run  -p ch110             # Chương 110: Post-exploitation/persistence audit & cleanup trên MockPostExploit tổng hợp
cargo run  -p ch111             # Chương 111: Methodology, RoE/Scope, EvidenceChain, CVSS 3.1 & deterministic reporting trên MockReportingLab
cargo run  -p ch112             # Chương 112: Red Team Capstone II — tác tử đa module tự hành, checkpoint/resume & Red-vs-Blue trên MockCapstoneLab
cargo run  -p ch113             # Chương 113: OpenCode từ đầu — Event Sourcing CQRS, phân quyền đại số, ảnh chụp Merkle & lõi thuần hàm trên MockRuntime
cargo run  -p ch114             # Chương 114: Oh-My-OpenCode từ đầu — định tuyến danh mục, hook Kleisli 5 tầng, cổng lũy đẳng & Boulder/WAL trên MockOmoHost
cargo run  -p ch115             # Chương 115: OpenCode Rune từ đầu — hạt nhân không unsafe, bộ lập lịch Kahn 4 pha, máy Attempt & DSL UI sinh trên Drive
cargo run  -p ch116             # Chương 116: Pi từ đầu — 4 công cụ, chuyển ngữ cảnh đa nhà cung cấp, cây phiên JSONL & TUI vi sai trên MockTerminal
cargo run  -p ch117             # Chương 117: Oh-My-Pi từ đầu — Hashline v2, TTSR du hành thời gian, VFS URL nội bộ & cô lập CoW trên MockOmpHost
cargo run  -p ch118             # Chương 118: OpenSEO từ đầu — bộ tách HTML 0-DOM, AuditReport Monoid, đồ thị liên kết & GEO NullableSum trên MockSiteFixture
cargo run  -p ch119             # Chương 119: OpenDesign từ đầu — Token 4 tầng + HSV, Huet Zipper Undo/Redo, Critique Theater & CLI adapters
cargo run  -p ch120             # Chương 120: Capstone III — Functional Agentic Studio hợp nhất cả 7 kiến trúc trên MockStudioShell
cargo run  -p ch121             # Chương 121: Agent Harness M00-03 — Baseline vs Vòng lặp tác tử + ToolRegistry thuần std (--ollama tùy chọn)
cargo run  -p ch122             # Chương 122: Agent Harness M04-07 — Ghim ngữ cảnh, Trí nhớ bền vững, Typestate DAG & Tự phản biện
cargo run  -p ch123             # Chương 123: Agent Harness M08-11 — Semaphore song song, HITL guardrails, Tracer JSONL/ASCII & Đa tác tử
cargo run  -p ch124             # Chương 124: Capstone IV (M12-14) — PromptRegistry, MicroUsd, Cache FNV-1a, MCP JSON-RPC & Kiểm toán 7 điểm
cargo run  -p ch125             # Chương 125: Đồng thời tầng thấp — SpinLock, OneShot, MiniArc, TaggedTreiberStack, SeqSnapshot & Pin
cargo run  -p ch126             # Chương 126: DSA nâng cao — AVL, LLRB Red-Black, LazySegTree, Aho-Corasick, SCC, A* & Dinic Max-Flow
cargo run  -p ch127             # Chương 127: Trình biên dịch & Bytecode VM — Lexer, Pratt Parser, TypeChecker, Stack VM & Mark-Sweep GC
cargo run  -p ch128             # Chương 128: Động cơ SQL, CBO, Vectorized 64-Row ColumnBatch & Phục hồi sự cố ARIES 3 pha
cargo run  -p ch129             # Chương 129: Mật mã học hiện đại — ChaCha20-Poly1305, HKDF, X25519 & TLS 1.3 khớp vector RFC
cargo run  -p ch130             # Chương 130: Unified GAP Gateway, Progressive Discovery (651 tokens) & System-1 Routing
cargo run  -p ch131             # Chương 131: Zero-Trust Governance — Cedar RBAC, Rule-of-Two, SSRF CIDR & ReceiptLedger
cargo run  -p ch132             # Chương 132: Safe-Rust LMAX Disruptor — CachePadded<64B>, SPSC/MPSC/SPMC, Diamond WAL & Coalescer
cargo run  -p ch133             # Chương 133: Capstone V — Giao thức nhị phân GAPB v1, Two-Tier Fast-Path, Hot-Toggle Transports & CUA-014/015
cargo run  -p ch134             # Chương 134: Semantic-First Computer Use (M19 / CUA-001..016) — RFC 6455, W3C WebMCP, SecretVault & Panic-Free UI Graph
cargo test -p ch19              # Chạy riêng bài kiểm thử của Chương 19
cargo test --workspace          # Chạy TẤT CẢ
```

Các chương về lập trình hàm đi kèm bộ kiểm thử biến **luật toán học thành bài test chạy được**: luật kết hợp, luật đơn vị, hai luật Functor, ba luật Monad — tất cả đều được kiểm chứng bằng `cargo test`, chứ không chỉ nằm trên giấy.

---

## 📖 Đọc Dưới Dạng Sách Điện Tử (tùy chọn)

Giáo trình đã có sẵn cấu hình [mdBook](https://rust-lang.github.io/mdBook/) — biến 134 tệp Markdown thành một website có mục lục, tìm kiếm toàn văn và chế độ tối:

```bash
cargo install mdbook
mdbook serve --open     # mở sách trong trình duyệt, tự tải lại khi bạn sửa nội dung
```

### 🧪 Phòng Thí Nghiệm Tương Tác Web (Svelte 5 + `rustc.wasm` 2024 + 6 Teardown 3D + SQLite + AI Tutor STE100)

Ngoài mdBook, thư mục `web/` cung cấp ứng dụng web tương tác chạy hoàn toàn trên trình duyệt (**zero-backend**, triển khai 1 chạm lên **GitHub Pages / Vercel / Cloudflare Workers**): trình biên dịch **`rustc.wasm` (Rust 2024 Edition → `wasm32-wasip1`) + `libstd` sysroot** chia chunk `<= 16 MiB` kèm Cache API offline (biên dịch, kiểm tra lỗi `rustc` và chạy `#[test]` ngay trên trình duyệt, không cần server và không cần header COOP/COEP), 7 sơ đồ Isometric SVG có Auto-Tour, 6 mô phỏng 3D Teardown Cutaway chọn lọc cho 14 chương phần cứng/hệ thống, SQLite WASM + IndexedDB, tìm kiếm 753 thuật ngữ / 72 mã lỗi `rustc`, và gia sư AI **80% ASD-STE100**:

```bash
cd web
npm install
npm run fetch:rustc   # tải và chia chunk <=16 MiB cho rustc.wasm + sysroot (tùy chọn khi bật biên dịch WASM local)
npm run dev           # phát triển cục bộ
npm run build:full    # build đầy đủ (dist/ deploy thẳng GitHub Pages, Vercel hoặc npx wrangler deploy)
```

---

## 💡 Hướng Dẫn Sử Dụng

1. **Bắt đầu từ đâu?** Mở **[ROADMAP.md](./ROADMAP.md)** để chọn nhánh phù hợp, rồi dùng **[SUMMARY.md](./SUMMARY.md)** làm mục lục. Bấm vào `chuong_01.md` và bắt đầu.
2. **Đừng nhảy cóc**, đặc biệt là 12 chương đầu. Rust có triết lý quản lý bộ nhớ rất độc đáo (Ownership); bỏ qua nền tảng sẽ khiến bạn khổ sở về sau.
3. **Luôn tự làm bài tập trước khi mở Lời giải.** Phần lời giải nằm trong thẻ gập chính là để bạn không vô tình liếc thấy đáp án. Mọi chương đều có lời giải; mã nguồn đầy đủ của chương nằm trong crate tương ứng để bạn đối chiếu.
4. **Gõ lại mã, đừng chỉ đọc.** Cách nhanh nhất để hiểu Borrow Checker là để nó từ chối bạn vài chục lần.
5. **Gặp thuật ngữ lạ?** Tra ngay ở **[GLOSSARY.md](./GLOSSARY.md)** — bảng đối chiếu Việt–Anh cho toàn bộ giáo trình.

---

## ✅ Cam Kết Chất Lượng

- **Toàn bộ mã nguồn biên dịch được** bằng `rustc` bản ổn định, Rust 2024 Edition — và bạn có thể tự kiểm chứng bằng `cargo build --workspace`.
- **Mọi bài kiểm thử đều xanh**: `cargo test --workspace` — 4.238 passed, 0 failed.
- **`cargo clippy --workspace --all-targets -- -D warnings` sạch.** Những chỗ cố ý viết dài để *dạy* (ví dụ `assert_eq!(x.and_then(f), x.map(f).flatten())` kiểm chứng **luật Monad**) được giữ nguyên bằng `#[allow(clippy::…)]` cục bộ kèm chú thích giải thích vì sao. Đừng chạy `clippy --fix` mù quáng trên kho này.
- **`cargo fmt --check` sạch**, và GitHub Actions chạy cả bốn bước (fmt, clippy, build, test) trên mỗi push/PR.
- Các đoạn mã **cố tình sai** (dùng để minh họa lỗi biên dịch) đều được đánh dấu rõ bằng ký hiệu `❌` và đóng trong dấu chú thích, để chúng không phá vỡ quá trình biên dịch.

---

## 🌱 Nguồn Tham Khảo Để Học Tiếp

Sau khi hoàn thành giáo trình này, đây là những nguồn tiếng Anh đáng đọc tiếp:

- **The Rust Programming Language** (sách chính thức) — <https://doc.rust-lang.org/book/>
- **Rust Book Experiment** (bản có quiz và sơ đồ quyền sở hữu tương tác) — <https://rust-book.cs.brown.edu/>
- **Rust by Example** — <https://doc.rust-lang.org/rust-by-example/>
- **Domain Modeling Made Functional** (Scott Wlaschin) — nền tảng cho Chương 20
- **Functional Programming Made Easier** (Charles Scalfani) — nền tảng cho Chương 18–19
- **fp-core.rs** — <https://github.com/JasonShin/fp-core.rs> — thư viện FP trong Rust, minh họa cách mô phỏng HKT
- **The Embedded Rust Book** — <https://github.com/rust-embedded/book> — nền tảng cho Chương 66
- **30 Days of Rust** — <https://github.com/Hunterdii/30-Days-Of-Rust> — bài tập ngắn ôn lại toàn bộ nền tảng
- **rhdl** (kế thừa `rust-hdl`) — thiết kế phần cứng số bằng Rust; nền cho Chương 67 và 79
- **Bevy** — <https://bevyengine.org/> — game engine ECS, tiếp nối Chương 68
- **alloy-rs** — <https://github.com/alloy-rs> — bộ công cụ Ethereum bằng Rust; tiếp nối Chương 73
- **rust-libp2p** — <https://github.com/libp2p/rust-libp2p> — ngăn xếp mạng ngang hàng sản xuất; tiếp nối Chương 71
- **CosmWasm Book** — <https://book.cosmwasm.com/> và **Anchor** — <https://www.anchor-lang.com/> — tiếp nối Chương 72
- **LeetGPU challenges** — <https://github.com/AlphaGPU/leetgpu-challenges> — 99 bài tập GPU; tiếp nối Chương 81
- **OpenAlgo Learn** — <https://www.openalgo.in/learn> — giáo trình gốc của Chương 82–84
- **Agent Harness Course** — <https://jiminelee.github.io/agent-harness-course/> (MIT) — giáo trình gốc Modules 00–14 được chuyển thể 100% sang Rust 2024 thuần `std` ở Chương 121–124

Chúc bạn có một hành trình học Rust đầy thú vị và không còn "sợ" lập trình nữa! 🦀🚀
