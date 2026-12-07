# Chủ đề 30 — Xây Dựng 7 Công Cụ AI Hiện Đại Từ Số Không Bằng Rust 2024 Thuần `std` & Lập Trình Hàm (`ch113`–`ch120`)

> Trạng thái: **đã hoàn thành**. Toàn bộ tám chương `ch113`–`ch120` cùng tám crate Rust 2024 thuần `std` (`code/ch113`–`code/ch120`) đã được xuất bản lên nhánh `feat/chu-de-30-functional-oss-agents`, đăng ký trong `SUMMARY.md` (Chủ đề 30), `Cargo.toml` / `Cargo.lock`, `README.md`, `ROADMAP.md`, `GLOSSARY.md` (Mục 23), `AGENTS.md` và vượt qua toàn bộ 7 kiểm tra CI (**120 chương · 30 chủ đề · 125 crate · 2.559 bài kiểm thử**).

---

## 1. Mục tiêu, Triết lý & Ranh giới Clean-Room

Chủ đề 30 hợp nhất hai trụ cột mạnh nhất của giáo trình `learn-rs`:
1. **Chủ đề 3 (`ch13–20` & Phụ lục A):** các cấu trúc đại số và luật toán học của Lập trình hàm (Monoid, Semigroup, Functor, Applicative, Monad, Endomorphism, Kleisli, Zipper, Catamorphism, Typestate, *Parse, Don't Validate*).
2. **Chủ đề 26 (`ch86–91`):** kỹ nghệ bộ khung tác tử AI cấp sản xuất (vòng lặp SSE, kinh tế học KV-cache, WAL, Saga, Kahn DAG).

Thay vì dạy lại các nguyên lý cơ bản ở quy mô đồ chơi hoặc lặp lại vòng lặp mệnh lệnh ở `ch86–91`, Chủ đề 30 phân tích mã nguồn thật của **7 dự án mã nguồn mở tiêu biểu nhất trong hệ sinh thái công cụ AI 2025–2026** rồi xây dựng lại bản chất cốt lõi của chúng từ đầu bằng **Rust 2024 thuần `std`** theo kiến trúc **Lõi Thuần Hàm / Vỏ Mệnh Lệnh (Functional Core / Imperative Shell)**:

```text
  [ Vỏ Mệnh Lệnh Tất Định (MockClock · MockLlm · MockVfs · MockFetcher · MockTerminal) ]
                     │ InputEvent                                   ▲ Vec<Effect>
                     ▼                                              │
  ┌──────────────────────────────────────────────────────────────────────────────────┐
  │                 LÕI THUẦN HÀM (Zero I/O, #![forbid(unsafe_code)])                │
  │                                                                                  │
  │  step(state: State, event: Event) -> (State, Vec<Effect>)                        │
  │  • Bất biến, không mạng/đĩa/đồng hồ tường, không panic                           │
  │  • Kiểm chứng trực tiếp các luật đại số (Monoid, Soundness, Zipper, Diff-Eq)     │
  └──────────────────────────────────────────────────────────────────────────────────┘
```

### Nguyên tắc bất biến toàn Chủ đề 30

- **100% pure `std` Rust 2024:** mỗi crate `code/ch113`–`code/ch120` để trống `[dependencies]`, dùng một tệp `src/main.rs` duy nhất (có thể chia `pub mod ... { ... }` nội tuyến) để `scripts/check-book-code.py` biên dịch sạch toàn bộ lời giải bài tập bằng `rustc --edition 2024`.
- **`#![forbid(unsafe_code)]`, không `#![allow(dead_code)]`:** kiểm soát hoàn toàn bởi `cargo clippy --workspace --all-targets --locked -- -D warnings` và `RUSTFLAGS="-D warnings"`.
- **Tất định đa nền tảng:** dùng `BTreeMap`/`BTreeSet`, `SplitMix64`, đồng hồ ảo và dấu thời gian cố định; tuyệt đối không phụ thuộc thứ tự `HashMap`, tệp hệ thống, socket hay biến môi trường thật — chạy giống nhau từng bit trên Linux, macOS và Windows.
- **Clean-room hoàn toàn:** nghiên cứu kiến trúc và bất biến từ mã nguồn thật ở các commit đã xác minh; không sao chép mã nguồn TypeScript/Rust bên thứ ba, không gọi API LLM/SERP/MCP hay crawler ra Internet thật.
- **Chính sách KaTeX & mdBook sạch 100%:** `check-katex.py --chapters 113-120` phải ra `0` span lỗi; mọi generic kiểu `<T>`, `<Effect>`, `<State>` và thẻ XML/HTML trong văn xuôi đều nằm trong backticks; dùng sơ đồ ASCII ```` ```text ```` (không dùng `mermaid`).

---

## 2. Bảng Truy Xuất Mã Nguồn Thật (Verified Source Provenance)

| Chương | Dự án | Repo chính thức đã kiểm tra | Ngôn ngữ nguồn | Commit SHA đã kiểm tra | Trọng tâm kiến trúc chưng cất |
|---|---|---|---|---|---|
| **ch113** | **OpenCode** | `anomalyco/opencode` (`v2.4.5`, MIT; *redirect từ `sst/opencode`*) | TypeScript (`effect@4.1.0`) + Rust 2024 | `5bfde9dd9d878d58e1921a57044bc732f9a81b49` | Event-Sourced CQRS SQLite, `Policy` ADT + `Allow<Ask<Deny` + Abstract Interpretation, `Endo<S>` plugins, Shadow Merkle `TreeStore` + 2-Phase `Revert`, 5-level Compaction, Doorbell `RunCoordinator` |
| **ch114** | **Oh-My-OpenCode** | `code-yeongyu/oh-my-openagent` (`v5.1.101`; *redirect từ `oh-my-opencode`*) | TypeScript (Bun) + Rust | `f6fa4db30c3f41d82b9fa14d2bd9dd31355a0690` | 11-agent & 9-category `resolveModelPipeline` + `ModelGate`, `ConfigLayer` Monoid + `UserOnlyKeys`, per-line `LINE#ID` Hashline, 5-tier Kleisli hooks, `ConcurrencyManager` FIFO + `PromptAsyncGate`, `BackgroundManager` 20-call breaker, Boulder/Ralph→Goal & WAL DAG |
| **ch115** | **OpenCode Rune** | `anomalyco/opencode-rune` (*trên `anomalyco/rune`*, khác `Rune-kit/rune`) | Rust 2024 (65 crates) + Psychoscript JS | `7939c5a66431cc79db94c6ac9cd72071d1ff28d9` | Zero-`unsafe` `Slot<T>`/`Tracked<T>`, Typestate `KernelBuilder` + Kahn 4-phase `LifecycleScheduler` + `Arc` split-borrow, `OverlayStack` & `OverlayDispatcher`, `Attempt`-guarded `PromptQueue` & `WriteBehind`, `rune-parts` 18-part UI DSL + `BudgetProfile` + catamorphism, `ContractSpec` + `CommandRegistry`, headless `Drive` |
| **ch116** | **Pi** | `earendil-works/pi` (`v1.8.0`; *301 từ `badlogic/pi-mono`*) | TypeScript + Rust 2024 (`pi-env`) | `38884a82562f5dade0a86ba838e3c6c32c440462` | 4 công cụ tối giản, `EventStream` Mealy fold + `transformMessages` 2 lượt xuyên nhà cung cấp + `SystemMessage` delta monoid, Dual-Queue `Steering`/`FollowUp` state machine, JSONL v3 `SessionTree` + con trỏ `leafId` + `findCutPoint` + LCA branch summary, `ExtensionRunner` + Differential TUI `diff_screen` (`CSI ?2026h/l`) |
| **ch117** | **Oh-My-Pi** | `can1357/oh-my-pi` (`v19.4.6`) | TypeScript + 13 Rust 2024 crates | `fd4503d9cf0441b001e047d5f5cea82f0f493e33` | Native Rust Hashline v2 (`[path#4HEX]` tag, `PUT`/`CUT`/`N*` blocks, `@register` clipboard, `seen_lines`, `relocate_lines`), 3-tier TTSR (`ConditionTraits` + stream matcher + surgical `discard` rollback), `InternalUrlRouter`, CoW `WorkspaceOverlay`, dual-model `Advisor`, `StablePrefix`/`LiveSteering` |
| **ch118** | **OpenSEO** | `every-app/open-seo` (`v0.1.34`, MIT) + ref phụ `TahaHachana/OpenSEO` | TypeScript (CF Workers/DO) + Rust ref | `67c22388ece0ed8a7cdc0ea99120875263459a53` & `dc68a977c781ebcc1d068d8a2b9f793e9db3e8cf` | `SafePublicUrl` hop-by-hop SSRF + `robots.txt`/sitemap đệ quy, streaming 0-DOM HTML fold + `SourceMap`, 31+ `AuditIssueType` + `AuditReport` Monoid + `RenderDiff`, `SiteGraph` (dupes, headed redirect chains + headless cycles, broken links, orphans), Priority Frontier (chống đói sitemap) + 429 backoff, GEO offset-preserving match + `NullableSum` SoV, MCP server |
| **ch119** | **OpenDesign** | `nexu-io/open-design` (Apache-2.0) | TypeScript | `de4359c6ee6b4f36f9585b7d6c146e26ccb7f2bf` | 4-layer `TOKEN_SCHEMA` + HSV 10-step palette + `var(--*)` lint, Figma Capture IR `Rc<DesignNode>` + 2-pass Auto-Layout catamorphism, Huet `NodeZipper` + 9-variant `EditPatch` + Persistent Undo/Redo, Codegen + `DeliverableSyntax` guard, 8-layer Monoidal `PromptComposer`, Critique Theater Jury reducer + ratchet, Data-driven `RuntimeAgentSpec` (OpenCode/Pi) & safe-retry `od mcp` |
| **ch120 ★** | **Capstone III** | Hợp nhất toàn bộ `ch113`–`ch119` | Rust 2024 thuần `std` | — | Một lõi thuần hàm `(StudioState, StudioEvent) -> (StudioState, Vec<StudioEffect>)` điều phối kịch bản ra mắt sản phẩm end-to-end qua cả 7 kiến trúc |

---

## 3. Đồ thị phụ thuộc & Thứ tự Land/Commit Tuần tự

```text
ch13–20 (FP & Laws) + ch86–91 (Agent Harness)
   │
   ├──→ ch113 OpenCode (Event Sourcing, Policy Lattice, Merkle Revert)
   │       │
   │       ├──→ ch114 Oh-My-OpenCode (Category Routing, Kleisli Hooks, Gate, Boulder/WAL)
   │       │
   │       └──→ ch115 OpenCode Rune (Safe Shell Kernel, Kahn 4-Phase, Attempt Machines, UI DSL)
   │
   ├──→ ch116 Pi (4-Tool Core, Cross-Provider Handoff, JSONL Tree, Differential TUI)
   │       │
   │       └──→ ch117 Oh-My-Pi (Hashline v2, TTSR Rollback, CoW Overlay, Internal URL)
   │
   ├──→ ch118 OpenSEO (Zero-DOM Fold, Audit Monoid, Link-Graph Cycles, GEO NullableSum)
   │
   └──→ ch119 OpenDesign (Token Compiler, Scene Graph, Huet Zipper, Critique Jury)
           │
           ▼
        ch120 ★ Capstone III: Functional Agentic Studio (Hợp nhất ch113–119)
```

Thứ tự land và commit trên nhánh `feat/chu-de-30-functional-oss-agents`: **Outline → 113 → 114 → 115 → 116 → 117 → 118 → 119 → 120**.
Mỗi chương là **1 commit sạch qua `but commit`**, cập nhật đồng bộ: `chuong_N.md`, `chuong_{N-1}.md` (link tiếp theo), `code/chN/Cargo.toml`, `code/chN/src/main.rs`, `code/Cargo.toml`, `code/Cargo.lock`, `SUMMARY.md`, `README.md` (8 vị trí) và `ROADMAP.md` (7 vị trí). Commit `ch120` đồng thời hoàn tất `GLOSSARY.md` (Mục 23), `AGENTS.md` (§6) và cập nhật trạng thái hoàn thành trong tài liệu này.

---

## 4. Ma trận Không Lặp Lại vs `ch13–20` & `ch86–91`

| Chủ đề cũ đã dạy (CHỈ tham chiếu chéo) | Khoảng trống được lấp đầy bởi Chủ đề 30 (`ch113`–`ch120`) |
|---|---|
| `ch13–20` & Phụ lục A: khái niệm Monoid/Functor/Monad/Typestate trên đơn hàng nhỏ; `Window<T>` 1D | Nâng lên kiến trúc hệ thống thực tế: Effect-Algebra `(State, Event) -> (State, Vec<Effect>)`, Huet Tree Zipper 2 chiều, Kleisli hook pipelines, Abstract Interpretation trên cây `Policy`, Catamorphism trên Scene Graph & UI Outline |
| `ch86`: UTF-8 SSE framing, `PicoDollars`, `TwoTierCompactor` mệnh lệnh | `EventStream` Mealy fold + `transformMessages` 2 lượt xuyên nhà cung cấp + 5 mức progressive pruning + TTSR mid-stream abort & surgical rollback |
| `ch87`: `SearchReplacePatcher` khớp chuỗi chính xác, `PermissionGate` phẳng | Hashline v1 `LINE#ID` (`ch114`), Hashline v2 `[path#4HEX]` + `PUT`/`CUT` + `@register` + `relocate_lines` (`ch117`), `Policy` AST (`Override`/`Fallback`) + lattice (`ch113`) |
| `ch88–90`: `PlanDag` Kahn tĩnh, `HashMap` `SessionTree`, `MediatorOrchestrator` | JSONL v3 `SessionTree` bất biến + con trỏ `leafId` + LCA branch summary (`ch116`), `KernelBuilder` Kahn 4 pha + `StateSlots` + `Attempt` machines (`ch115`), `PromptAsyncGate` & `ConcurrencyPool` FIFO (`ch114`), CoW `WorkspaceOverlay` (`ch117`) |
| `ch62–63`: React signal counter & Elm Todo toy | Bộ kết xuất TUI vi sai `diff_screen` kèm luật tương đương framebuffer (`ch116`), hệ thống 4 tầng Design Token + Huet Zipper Undo/Redo + Critique Theater Jury (`ch119`), kiểm toán SEO/GEO 0-DOM & đồ thị liên kết (`ch118`) |

---

## 5. Khuôn Bắt Buộc 10 Mục Cho Mọi Chương (`ch113`–`ch120`)

1. **Giới thiệu, phạm vi clean-room & mục tiêu học tập đo được** (kèm commit SHA repo tham chiếu & liên kết tham chiếu chéo `ch13–20` / `ch86–91`).
2. **Hình tượng hóa đời sống & sơ đồ ASCII ```` ```text ````** trước khi đưa vào thuật ngữ kỹ thuật.
3. **Bóc tách mã nguồn thật & bản chất Lập trình hàm** (trích đúng đường dẫn tệp/biểu tượng thật từ báo cáo nghiên cứu + bảng ánh xạ sang cấu trúc đại số Rust 2024).
4. **Mô hình dữ liệu & Bất biến trước thuật toán** (Newtypes, ADTs, Typestate, Monoids).
5. **Xây dựng từng bước từ số không (Step 1 → Step N)** — trình bày súc tích (~600–900 dòng tổng toàn bài, **không** dán cả crate 2.500 dòng vào Markdown), kèm bảng cấu trúc crate và mẫu output `cargo run -p chNNN`.
6. **Kiểm chứng Luật đại số & Ma trận kiểm thử** (35–55 unit tests mỗi crate).
7. **Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp lên crate production**.
8. **Bảng tra cứu lỗi biên dịch `rustc`/`clippy` & lỗi thiết kế thường gặp**.
9. **5 bài tập thực hành** — mỗi bài có đúng 2 thẻ tách rời `<details><summary>Gợi ý</summary>` (không chứa từ `"lời giải"`/`"Đáp án"`) và `<details><summary>Lời giải</summary>` chứa mã Rust biên dịch sạch khi ghép trực tiếp vào `code/chNNN/src/main.rs` trong `mod sol { use super::*; ... }`.
10. **Tóm tắt, Checklist hoàn thành, Nguồn mã nguồn thật & liên kết chương trước/sau** (không nhắc `Chương M` với `M > N`).

---

## 6. Tóm Tắt Từng Chương (`ch113`–`ch120`)

### ch113 — OpenCode (`code/ch113`)
- **Mục tiêu:** Dựng lại lõi server/agent của `anomalyco/opencode` v2.4.5 bằng pure `std` Rust 2024 theo 10 bước từ mô hình dữ liệu tới `MockRuntime`.
- **API & Bất biến:** `ToolPart<Streaming | Running | Settled>`, `Usage`/`PicoDollars` Monoid, `EventLog` Free Monoid & `SessionProjection` CQRS fold, `reach` Steer/Queue inbox, `Policy` (`Rules`/`Override`/`Fallback`) + `PermEffect` lattice + `ReachableSet` abstract interpretation (`eval ∈ reachable`), `ShellScanner` fail-closed, `Endo<S>` `TransformRegistry` + Kleisli `PluginHooks`, Merkle `TreeStore` + `Revert<Idle | Staged>` (`clear(stage(vfs)) == vfs`), 3-tier `edit` + LCS CRLF, 5-level progressive compactor, Doorbell `RunCoordinator` + 5 loop breakers (4 v2 + `DoomLoopDetector`), bounded SSE `EventFeed`.

### ch114 — Oh-My-OpenCode (`code/ch114`)
- **Mục tiêu:** Dựng lại kiến trúc điều phối đa tác tử của `code-yeongyu/oh-my-openagent` v5.1.101 theo 8 bước.
- **API & Bất biến:** `ConfigLayer` Monoid + `UserOnlyKeys` trust boundary (`sanitize_project_layer`), `SkillScope` precedence, 11-agent roster + 9-category `resolve_model` với `Provenance` & strict `ModelGate`, per-line `LINE#ID` Hashline (`xxh32` + significant-char/line seed + applicative validation), 5-tier Kleisli `HookChain`, 3-tier `ConcurrencyPool` FIFO (`settled` flag), idempotent `PromptAsyncGate`, `BackgroundManager` + 20-call `ToolCallWindow` circuit breaker, Typestate `PlanWork` + Boulder/Goal + WAL DAG frontier + AST-Grep/LSP symbol reducer.

### ch115 — OpenCode Rune (`code/ch115`)
- **Mục tiêu:** Dựng lại hạt nhân giao diện Rust 2024 thuần và các máy trạng thái `Attempt` của `anomalyco/opencode-rune` theo 8 bước.
- **API & Bất biến:** Zero-`unsafe` `Slot<T>` (`AtomicUsize` + `PhantomData<fn(T)->T>`) + `StateSlots` + `Tracked<T>` + `Memo`, Typestate `KernelBuilder<Unbuilt>` → `Kernel<S>` với Kahn topo-sort 4 pha (`Ingest → Derive → React → Persist`) + `Arc<Schedule<S>>`, `OverlayStack` (`Empty | Active`) + Kahn `OverlayDispatcher`, monotonic `Seq`/`Attempt` + 4-state `PromptQueue`, `WriteBehind<K, V>` (`Drop` scrub + backoff `64x`), `mini-rune-parts` 18-part outline parser + `BudgetProfile` linter + `fold_outline` catamorphism (ANSI + HTML), `ContractSpec` + `CommandRegistry` `OrderSlot` Monoid, headless `Drive`.

### ch116 — Pi (`code/ch116`)
- **Mục tiêu:** Dựng lại lõi tối giản 4 công cụ, chuyển ngữ cảnh đa nhà cung cấp, phiên cây JSONL v3 và bộ kết xuất TUI vi sai của `earendil-works/pi` v1.8.0 theo 6 bước.
- **API & Bất biến:** `FifoQueue` 2 ngăn xếp + `EventStream` Mealy fold, `SystemMessage`/`ToolDelta` replay Monoid, 2-pass `transform_messages_for_model` (loại `thinking` ngoại lai, chuẩn hóa tool ID, đóng orphan tool call, hạ cấp ảnh), `PendingQueue` (`OneAtATime | All`) + Dual-Queue `step_agent` (`Steering` vs `FollowUp`) + từ chối tool cắt cụt khi `StopReason::Length` + trả kết quả song song đúng thứ tự nguồn, `SessionTree` JSONL v3 + con trỏ `leaf` + `ContextEdit` + `find_cut_point` + LCA `common_ancestor` + `FileOps` Monoid, 4 công cụ + `ControlFlow` extension hooks (`restore_system_messages`), `diff_screen` (`CSI ?2026h/l`) kiểm chứng luật `apply_ops(prev, diff_screen(prev, next)) == next`.

### ch117 — Oh-My-Pi (`code/ch117`)
- **Mục tiêu:** Dựng lại tầng mở rộng native Rust & guardrail của `can1357/oh-my-pi` v19.4.6 theo 7 bước.
- **API & Bất biến:** Hashline v2 (`[path#4HEX]` tag, `PUT`/`CUT`/`N*` block/`@register`/`REM`/`MV`, `seen_lines`, `NOOP_HARD_LIMIT=3`, Myers/LCS `relocate_lines` — đối chiếu trực diện với `ch114`), TTSR 3 tầng (`ConditionTraits`, incremental line-local `StreamMatcher`, AST pre-tool, batched judge `0.7`, `rollback_and_inject` bảo toàn user turn + sống qua compaction), `InternalUrlRouter` (`conflict://`, `agent://`, `skill://`, `memory://`, `pr://`), `Preview`→`Resolve`/`Reject` 2 pha, CoW `WorkspaceOverlay` 3-way merge/conflict + `Workpool` & `YieldSchema`, `AdvisorWatcher`, `StablePrefix`/`LiveSteeringChannel`/`SpeculativeCoordinator`.

### ch118 — OpenSEO (`code/ch118`)
- **Mục tiêu:** Dựng lại động cơ kiểm toán SEO/GEO, đồ thị liên kết và MCP server của `every-app/open-seo` v0.1.34 (cộng `RenderDiff` & `SourceMap` từ `TahaHachana/OpenSEO`) theo 7 bước.
- **API & Bất biến:** `SafePublicUrl` kiểm tra SSRF từng hop (RFC1918, CGNAT, `169.254.169.254`, `::ffff:`, rò rỉ thông tin xác thực qua redirect), RFC 9309 `robots.txt` + sitemap XML đệ quy có giới hạn, bộ tách HTML 0-DOM `Iterator::fold` (độ sâu O(1), `<svg><title>`/`<noscript>`, tách từ CJK/Việt, SPA `javascript_shell`), `AuditReport` Commutative Monoid (`BTreeSet` dedup + `SeverityCounts` + `PenaltySum`), `RenderDiff::compare`, `SiteGraph` (`find_duplicates`, chuỗi redirect có đầu + chu trình không đầu, broken internal links, orphan pages), Priority Frontier bảo toàn ngân sách sitemap + 429 `ThrottleState`, GEO `ai_mention_spans` + `NullableSum` Share-of-Voice Monoid, MCP JSON-RPC dispatcher.

### ch119 — OpenDesign (`code/ch119`)
- **Mục tiêu:** Dựng lại không gian thiết kế AI, bộ biên dịch token 4 tầng, đồ thị cảnh Huet Zipper, Critique Theater và bộ điều hợp CLI đa mô hình của `nexu-io/open-design` theo 7 bước.
- **API & Bất biến:** 4-layer `TOKEN_SCHEMA` (`A1`/`A2`/`B`/`C`) + `SeedToken` → bảng màu HSV 10 bậc (`default`/`dark`/`compact`) + kiểm tra vòng lặp `var(--*)` & giới hạn `<= 2 --accent`, Figma Capture IR `Rc<DesignNode>` + Auto-Layout 2 lượt (`measure` + `layout`) + `lift_tokens` + kiểm tra tương phản WCAG AA, Huet `NodeZipper` (`path-0-1-2`) + `EditPatch` 9 biến thể + Persistent Undo/Redo `History` (cấm xóa root/last child) + alignment guides, Codegen HTML/CSS + `SafeRelPath` + `DeliverableSyntax` guard, 8-layer `PromptComposer` (`data-od-deck-protocol="1"`), Critique Theater Design Jury reducer (0.4/0.2/0.2/0.2, pha kết thúc dính, `ShipBest`, ratchet), `RuntimeAgentSpec` (OpenCode/Pi/Claude/ACP) + `od mcp` phân biệt retry đọc an toàn vs ghi không phát lại.

### ch120 ★ — Capstone III: Functional Agentic Studio (`code/ch120`)
- **Mục tiêu:** Hợp nhất tất cả 7 kiến trúc vào một xưởng tác tử thuần hàm `(StudioState, StudioEvent) -> (StudioState, Vec<StudioEffect>)` + `MockStudioShell` chạy kịch bản ra mắt sản phẩm end-to-end với replay khớp từng byte qua 2 phiên độc lập.

---

## 7. Cổng Nghiệm Thu (Definition of Done)

Mỗi commit chương trên nhánh `feat/chu-de-30-functional-oss-agents` đã vượt qua toàn bộ 7 cổng kiểm tra:
1. `RUSTFLAGS="-D warnings" cargo fmt --all --check`
2. `RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets --locked -- -D warnings`
3. `RUSTFLAGS="-D warnings" cargo test --workspace --locked` (**2.559 passed, 0 failed**)
4. `python3 scripts/check-docs.py` (**120 chương, 125 crate: 0 lỗi**)
5. `python3 scripts/check-book-code.py --jobs 4` (quét toàn bộ 120 chương: **Không có LỖI**)
6. `python3 scripts/check-katex.py --chapters 113-120` (**0** span lỗi)
7. `./scripts/build-book.sh` (**0** cảnh báo ngoài whitelist)

Khi xong `ch120`, toàn nhánh có lịch sử commit sạch từng chương, `GLOSSARY.md` (Mục 23), `AGENTS.md` (§6) và tài liệu này đều đã được cập nhật trạng thái hoàn thành — dừng trước `but push` để người dùng tự kiểm tra.
