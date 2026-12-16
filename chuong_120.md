# Chương 120: Đại Dự Án Tích Hợp III — Xưởng Tác Tử Lập Trình Hàm End-to-End Hợp Nhất Cả Bảy Kiến Trúc (Capstone III: End-to-End Functional Agentic Studio)

> **Phạm vi clean-room & ranh giới Chủ đề 30:** Chương này khép lại toàn bộ **Chủ đề 30 (`ch113`–`ch120`)** bằng việc hợp nhất tất cả **bảy kiến trúc công cụ AI hiện đại** (`OpenCode`, `Oh-My-OpenCode`, `OpenCode Rune`, `Pi`, `Oh-My-Pi`, `OpenSEO`, `OpenDesign`) vào **một Lõi Thuần Hàm thống nhất (`Functional Agentic Studio`)** viết bằng **100% Rust 2024 thuần `std`**, `#![forbid(unsafe_code)]`, `[dependencies]` trống hoàn toàn. Toàn bộ quy trình chạy **100% offline và tất định từng bit** thông qua `BTreeMap`, `BTreeSet` và `VirtualClock` — tuyệt đối không mở socket mạng, không đọc/ghi đĩa thật, không gọi API LLM hay trình duyệt ngoài.

---

## 1. Giới thiệu, phạm vi clean-room & mục tiêu học tập

Trong bảy chương trước ([Chương 113](chuong_113.md) tới [Chương 119](chuong_119.md)), chúng ta đã giải phẫu từng dự án mã nguồn mở tiêu biểu ở trạng thái cô lập:

- **Lõi server sự kiện & an toàn bộ công cụ:** `OpenCode` (`ch113` — `anomalyco/opencode@5bfde9dd9d87`).
- **Điều phối đa tác tử & định tuyến theo danh mục:** `Oh-My-OpenCode` (`ch114` — `code-yeongyu/oh-my-openagent@f6fa4db30c3f`).
- **Hạt nhân giao diện phản ứng & máy trạng thái đơn điệu:** `OpenCode Rune` (`ch115` — `anomalyco/opencode-rune@7939c5a66431`).
- **Tối giản 4 công cụ, cây phiên JSONL & TUI vi sai:** `Pi` (`ch116` — `earendil-works/pi@38884a82562f`).
- **Tầng tăng tốc native Rust & rào chắn TTSR/CoW:** `Oh-My-Pi` (`ch117` — `can1357/oh-my-pi@fd4503d9cf04`).
- **Kiểm toán web 0-DOM, đồ thị liên kết & GEO AI:** `OpenSEO` (`ch118` — `every-app/open-seo@67c22388ece0` + `TahaHachana/OpenSEO@dc68a977c781`).
- **Phòng thiết kế AI, Token Compiler & Critique Jury:** `OpenDesign` (`ch119` — `nexu-io/open-design@de4359c6ee6b`).

Câu hỏi kiến trúc cuối cùng của Chủ đề 30 là: *Làm thế nào nối bảy hệ thống khác nhau từ thiết kế thị giác, sửa mã nguyên tử, kiểm soát luồng sinh token, quản trị phiên cây, kiểm toán SEO/GEO, tới giao diện TUI/thẻ UI thành **một đường ống duy nhất không bị rối loạn trạng thái**?*

Câu trả lời nằm ở **kiến trúc Lõi Thuần Hàm / Vỏ Mệnh Lệnh (Functional Core / Imperative Shell)** kế thừa từ [Chương 13–20](chuong_13.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Chương 86–91](chuong_86.md):

```text
pub fn step(state: StudioState, event: StudioEvent) -> (StudioState, Vec<StudioEffect>)
```

Thay vì để các module tự ý ghi đĩa, gọi mạng hay giữ tham chiếu chéo nhau, **mọi chuyển dịch trạng thái đều đi qua một hàm thuần `step` duy nhất**, còn `MockStudioShell` đóng vai trò Vỏ Mệnh Lệnh cấp phát thời gian ảo, chạy kịch bản ra mắt sản phẩm web **Aurora Studio** từ bản nháp đầu tiên tới khi vượt cổng phát hành.

### Mục tiêu học tập đo được

Hoàn tất chương này và chạy xanh toàn bộ 50 bài kiểm thử đơn vị của `code/ch120`, bạn có thể:

1. Hợp nhất 7 kiến trúc vào hàm thuần `step(StudioState, StudioEvent) -> (StudioState, Vec<StudioEffect>)` đạt phát lại khớp từng byte.
2. Kết nối rào chắn `OpenCode` và `Oh-My-OpenCode`: `EventLog` Monoid, `Policy` Lattice, `RevertSession`, `ModelGate`, `PromptAsyncGate` và `PlanWork`.
3. Biên dịch `TOKEN_SCHEMA` 4 tầng tối đa 2 `var(--accent)`, giải Figma IR, vá `NodeZipper` và chấm `CritiqueJuryState`.
4. Áp dụng Hashline v2 `[path#4HEX]` từ dưới lên, ngắt TTSR bảo toàn `User` và trộn CoW `WorkspaceOverlay`.
5. Kiểm toán HTML 0-DOM bằng `AuditReport` Monoid, bắt chu trình không đầu trên `SiteGraph` và tính GEO `NullableSum`.
6. Lưu nhánh JSONL v3 với `SessionTree` LCA, ưu tiên `Steering` trước `FollowUp` và kết xuất TUI vi sai `diff_screen`.
7. Lập lịch hạt nhân 4 pha Kahn qua `StudioKernel`, loại phản hồi trễ bằng `AttemptGuard` và kiểm thẻ `rune-parts`.

---

## 2. Hình tượng hóa đời sống & Sơ đồ kiến trúc hợp nhất

Hãy hình dung **một xưởng xuất bản sản phẩm số khép kín gồm 7 phân xưởng chuyên biệt nối với nhau qua một băng chuyền kiểm định duy nhất**:

1. **Phòng Kế hoạch & An ninh cổng (`Oh-My-OpenCode` + `OpenCode`):** Trước khi bật máy, trưởng dự án phải trình bản vẽ có đồ thị phụ thuộc cho thanh tra Momus ký (`PlanWork` Typestate), phân công từng tổ đúng năng lực mô hình (`ModelGate`), gom các yêu cầu trùng lặp ở quầy lễ tân (`PromptAsyncGate`), và tra bảng quy tắc cổng xem ai dám sửa tệp mật `.env` (`Policy` Lattice `Allow` < `Ask` < `Deny`).
2. **Xưởng Thiết kế & Hội đồng Thẩm định (`OpenDesign`):** Xưởng pha bảng màu chuẩn 4 tầng (`TOKEN_SCHEMA`) với hạn mức tối đa 2 điểm màu nhấn `--accent`, dựng bản vẽ Figma IR hai lượt (`Rc<DesignNode>`), đưa ra Hội đồng 5 giám khảo chấm điểm (`CritiqueJuryState`). Vòng 1 dưới `8.0` điểm thì người thợ dùng kẹp Huet `NodeZipper` sửa thẳng tiêu đề mà không chạm tới nhánh khác, sang vòng 2 đạt `>= 8.0` là đóng dấu phát hành dính vĩnh viễn.
3. **Trạm Biên tập Ngược Thời gian & Hợp nhất Song song (`Oh-My-Pi`):** Trong lúc tác tử phụ đang gõ nháp văn bản, bộ cảm biến TTSR vừa thấy cụm cấm `lorem ipsum` liền bấm nút tua ngược chỉ cắt phần phát ngôn lỗi và kết quả công cụ đi kèm, giữ nguyên mảnh giấy nhắn mới nhất của người dùng. Hai thợ phụ viết trang `/pricing` và `robots.txt` trên hai bàn CoW tách biệt (`WorkspaceOverlay`), rồi thợ cả khóa niêm phong `[path#4HEX]` trước khi sửa `index.html` bằng Hashline v2 và cất ảnh chụp Merkle vào kho (`SnapshotStore` + `RevertSession`).
4. **Cổng Kiểm định SEO/GEO, Hộp đen Phiên & Bảng điều khiển Hạt nhân (`OpenSEO` + `Pi` + `OpenCode Rune`):** Trước giờ xuất xưởng, máy quét không DOM một lượt phát hiện ngay trang thiếu mô tả, vòng lặp chuyển hướng không đầu `loop-a <-> loop-b` và tỷ lệ AI nhắc tên (`GEO` `NullableSum`) thấp → chặn cổng (`Blocked`), buộc sửa qua Hashline v2 rồi chấm lại đạt `100` điểm (`Passed`). Toàn bộ lịch sử rẽ nhánh được ghi vào sổ JSONL v3 (`SessionTree`), hàng đợi `Steering` luôn nhường ưu tiên cao hơn `FollowUp`, hạt nhân 4 pha Kahn (`Ingest -> Derive -> React -> Persist`) loại bỏ phản hồi lỗi thời `Attempt(1)` và chỉ phát các dòng ANSI thay đổi lên màn hình (`diff_screen`).

```text
  [ Vỏ Mệnh Lệnh Tất Định: MockStudioShell · VirtualClock · PreShipSeoGeoGate ]
                │  StudioEvent                                        ▲ Vec<StudioEffect>
                ▼                                                     │
  ┌─────────────────────────────────────────────────────────────────────────────────────────┐
  │                 LÕI THUẦN HÀM HỢP NHẤT (`step`, Pure std Rust 2024, Zero I/O)           │
  │                                                                                         │
  │  ┌─ 1. OpenCode (ch113) ─────► EventLog Monoid · Policy Lattice/Reach · Merkle Revert   │
  │  ├─ 2. Oh-My-OpenCode (ch114)► ModelGate · PromptAsyncGate · PlanWork/Boulder/Goal      │
  │  ├─ 3. OpenDesign (ch119) ───► TOKEN_SCHEMA (<=2 accent) · Rc IR · NodeZipper · Jury    │
  │  ├─ 4. Oh-My-Pi (ch117) ─────► Hashline v2 [path#4HEX] · TTSR Rollback · CoW Overlay    │
  │  ├─ 5. OpenSEO (ch118) ──────► 0-DOM Stream · AuditReport Monoid · SiteGraph · GEO Gate │
  │  ├─ 6. Pi (ch116) ───────────► SessionTree JSONL v3 (LCA) · Dual-Queue · diff_screen    │
  │  └─ 7. OpenCode Rune (ch115) ► Kahn 4-Phase StudioKernel · Attempt Guard · rune-parts   │
  └─────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Bản đồ hợp nhất 7 kiến trúc & Bản chất Lập trình hàm

Bảng dưới đây cho thấy cách `code/ch120` chưng cất từng kiến trúc thành một cấu trúc đại số gắn kết trong `StudioState` mà không sao chép mã rườm rà:

| Kiến trúc nguồn | Cơ chế cốt lõi giữ lại | Bản chất Lập trình hàm | Thành phần hợp nhất trong `code/ch120` |
|---|---|---|---|
| **OpenCode (`ch113`)** | CQRS `EventLog`, dàn phân quyền `Policy` + `ReachableSet`, cây Merkle & hoàn tác 2 pha | Vị nhóm tự do (`Monoid`), Dàn nối (`Allow < Ask < Deny`), Diễn giải trừu tượng an toàn, Typestate `RevertIdle -> RevertStaged` | `EventLog<DurableStudioEvent>`, `StudioProjection::replay`, `Policy`, `ReachableSet`, `SnapshotStore`, `RevertSession<S>` |
| **Oh-My-OpenCode (`ch114`)** | Định tuyến theo danh mục, gộp prompt lũy đẳng, vòng lặp tiếp tục có kiểm chứng | Ràng buộc `ModelGate`, khóa lũy đẳng + dedupe ngữ nghĩa, Typestate 4 pha `PlanDraft -> PlanCompleted` | `TaskCategory`, `resolve_model`, `ModelGate`, `PromptAsyncGate`, `PlanWork<S>`, `BoulderState`, `GoalLoopState` |
| **OpenDesign (`ch119`)** | Token 4 tầng, Figma Capture IR, chỉnh sửa trực quan không gọi LLM, Critique Jury | Hợp đồng bất biến, DFS 3 màu `var()`, Catamorphism `fold_design_node`, Huet `NodeZipper` + `Rc`, Reducer pha dính | `TOKEN_SCHEMA`, `TokenSet::validate`, `DesignNode`, `solve_layout`, `NodeZipper`, `apply_design_patch`, `CritiqueJuryState` |
| **Oh-My-Pi (`ch117`)** | Vá tệp theo thẻ nội dung `[path#4HEX]`, ngắt dòng giữa chừng TTSR, cô lập CoW | Băm streaming `xxh32`, kiểm chứng `seen_tags`, vá bottom-up nguyên tử, biến đổi danh sách bảo toàn `User`, trộn 3 chiều | `compute_file_tag`, `parse_hashline_v2`, `apply_hashline_v2`, `feed_ttsr_stream`, `ttsr_discard_rollback`, `WorkspaceOverlay`, `merge_workspace_overlays` |
| **OpenSEO (`ch118`)** | Tách HTML 0-DOM, báo cáo tự khử trùng lặp, đồ thị liên kết 2 lượt, GEO SoV | Gập luồng O(1), Vị nhóm giao hoán lũy đẳng `AuditReport`, đồ thị 2 lượt bắt chu trình không đầu, Vị nhóm `NullableSum` | `stream_analyze_html`, `AuditReport`, `SiteGraph`, `NullableSum`, `compute_geo_share_of_voice`, `evaluate_seo_geo_gate` |
| **Pi (`ch116`)** | Cây phiên JSONL v3 chỉ-thêm, 2 hàng đợi ưu tiên, vẽ màn hình vi sai | Cây bền vững + con trỏ `leaf` + LCA, hàng đợi FIFO bất biến, đẳng thức framebuffer `apply_term_ops(prev, diff) == next` | `SessionTree`, `FifoQueue<T>`, `step_dual_queue`, `diff_screen`, `apply_term_ops`, `encode_term_ops` |
| **OpenCode Rune (`ch115`)** | Lịch trình 4 pha sắp xếp tô-pô, bộ đếm chống quá hạn, thẻ UI sinh | Thuật toán Kahn `BTreeSet`, thẻ đơn điệu `Attempt`/`Seq`, F-Algebra `OutlineAlgebra` & `fold_outline` | `KernelPhase`, `kahn_topo_sort`, `StudioKernel`, `AttemptGuard`, `UiPartNode`, `fold_outline`, `check_card_budget` |

---

## 4. Mô hình dữ liệu & Bất biến toàn cục trước thuật toán

Thay vì để 7 module giữ 7 trạng thái tách rời khó kiểm chứng tính nhất quán khi replay, `code/ch120` gom toàn bộ dữ liệu miền vào **`StudioState`**, mọi kích thích từ môi trường vào kiểu tổng **`StudioEvent`** (15 biến thể), và mọi yêu cầu tác dụng phụ ra ngoài vào **`StudioEffect`** (15 biến thể).

### 4.1 Hợp đồng Lõi Thuần Hàm và Kiểu Đại số

- **Mọi kết quả I/O đều là dữ liệu:** `step` không in ra màn hình, không ghi tệp và không tự gọi mạng. Khi `TickKernelAndRender` chạy xong 4 pha Kahn, nó chỉ phát ra `StudioEffect::RenderTuiDiff { ops, ansi }` và `StudioEffect::LaunchCardRendered { html, plain_words }`.
- **Phân tầng dữ liệu theo vòng đời:**
  - *Bền vững bất biến:* `EventLog<DurableStudioEvent>` (Free Monoid), `SnapshotStore` (Merkle SHA-256), `SessionTree` (JSONL v3 chỉ-thêm).
  - *Tác nghiệp theo phiên:* `PromptAsyncGate`, `CritiqueJuryState`, `TtsrGuardState`, `AttemptGuard`, `DualQueueState`, `SiteGraph`.
  - *Typestate kiểm chứng tại lúc biên dịch:* `PlanWork<PlanDraft>` / `<PlanApproved>` / `<PlanExecuting>` / `<PlanCompleted>` và `RevertSession<RevertIdle>` / `<RevertStaged>`.

### 4.2 Bảy bất biến liên kiến trúc bắt buộc (I1–I7)

| # | Bất biến liên kiến trúc | Cơ chế cưỡng chế trong `code/ch120` |
|---|---|---|
| **I1** | Mọi bản vá `ApplyHashlineEdit` đều phải qua `Policy` (`Allow` < `Ask` < `Deny`) trước khi kiểm `seen_tags` và chạm `vfs`; mọi `ReachableSet` bao phủ mọi kết quả `evaluate` | `Policy::evaluate` trong `step`, `Policy::reachable_effects`, `RevertSession::clear(stage(vfs)) == vfs` |
| **I2** | Không một fallback hay override nào được vượt qua `ModelGate::strict`; bão lời nhắc cùng nghĩa bị gộp thành `<= 1` lần phát | `resolve_model`, `PromptAsyncGate::try_dispatch`, `PlanWork::approve_with_momus` |
| **I3** | Tập token đủ `TOKEN_SCHEMA`, không chu trình `var()`, `var(--accent) <= 2`; Huet Zipper giữ `to_root(focus_path(doc, p)) == doc` và chia sẻ nhánh qua `Rc::ptr_eq`; Jury chỉ ship khi `composite >= 8.0` và `must_fixes.is_empty()` | `TokenSet::validate`, `NodeZipper`, `apply_design_patch`, `reduce_critique_round` |
| **I4** | Hashline v2 từ chối tệp chưa có trong `seen_tags` hoặc sai `[path#4HEX]`, vá đa hunk từ dưới lên không lệch chỉ số; TTSR rollback giữ nguyên mọi lượt `User { queued_live: true }`; trộn CoW giao hoán trên tệp rời nhau | `apply_hashline_v2`, `ttsr_discard_rollback`, `merge_workspace_overlays` |
| **I5** | Kiểm toán SEO `AuditReport` thỏa 4 luật Monoid giao hoán lũy đẳng; `SiteGraph` bắt được chu trình không đầu `loop-a <-> loop-b`, bỏ qua `403 WAF`, khóa orphan sau crawl hoàn tất; GEO `NullableSum` tách `None` khỏi `Some(0)` | `stream_analyze_html`, `AuditReport`, `SiteGraph::analyze_all`, `compute_geo_share_of_voice`, `evaluate_seo_geo_gate` |
| **I6** | `SessionTree` JSONL v3 bảo toàn chuỗi `parent_id` qua `to_jsonl`/`from_jsonl`; `Steering` luôn chiếm quyền trước `FollowUp`; khung hình TUI thỏa `apply_term_ops(prev, diff_screen(prev, next, ...)) == next` | `SessionTree`, `step_dual_queue`, `diff_screen`, `apply_term_ops` |
| **I7** | `StudioKernel` chạy đúng thứ tự Kahn 4 pha `Ingest -> Derive -> React -> Persist` và từ chối chu trình; `AttemptGuard` vứt bỏ mọi phản hồi `attempt < latest_issued`; hai lần chạy `MockStudioShell::run_end_to_end()` khớp nhau từng byte | `build_studio_kernel`, `kahn_topo_sort`, `AttemptGuard`, `fold_outline`, `MockStudioShell` |

---

## 5. Xây dựng Xưởng Hợp Nhất từng bước (Step 1 → Step 8)

Toàn bộ phần cài đặt nằm trong một tệp thuần `std` duy nhất [`code/ch120/src/main.rs`](code/ch120/src/main.rs), tổ chức thành 9 phân đoạn rõ ràng:

| Phân đoạn trong `code/ch120/src/main.rs` | Dòng mã | Thành phần chính & API công khai | Vai trò trong quy trình ra mắt |
|---|---|---|---|
| **Mục 0 (Nền tảng)** | `31–289` | `VirtualClock`, `Monoid`, `fold_monoid`, `xxh32`, `sha256_hex`, `escape_html`, `escape_json`, `StudioError` | Đồng hồ ảo, hàm băm chuẩn FIPS 180-4 & XXH32, lỗi thống nhất |
| **Mục 1 (`OpenCode`)** | `290–785` | `EventLog<E>`, `DurableStudioEvent`, `StudioProjection`, `PermEffect`, `Policy`, `ReachableSet`, `SnapshotStore`, `RevertSession<S>` | Nhật ký CQRS, dàn phân quyền + xấp xỉ trừu tượng, Merkle snapshot & hoàn tác 2 pha |
| **Mục 2 (`Oh-My-OpenCode`)** | `786–1260` | `TaskCategory`, `ModelGate`, `resolve_model`, `PromptAsyncGate`, `PlanWork<S>`, `BoulderState`, `GoalLoopState` | Kế hoạch Momus Typestate, định tuyến mô hình, gộp prompt, vòng lặp Goal có Oracle |
| **Mục 3 (`OpenDesign`)** | `1261–2213` | `TOKEN_SCHEMA`, `TokenSet`, `DesignNode`, `solve_layout`, `emit_figma_ir_json`, `render_design_html`, `NodeZipper`, `CritiqueJuryState` | Token 4 tầng + giới hạn `--accent`, Figma IR 2 lượt, Huet Zipper, Jury `>= 8.0` |
| **Mục 4 (`Oh-My-Pi`)** | `2214–2805` | `SnapshotTag`, `compute_file_tag`, `parse_hashline_v2`, `apply_hashline_v2`, `TtsrRule`, `ttsr_discard_rollback`, `WorkspaceOverlay`, `merge_workspace_overlays` | Vá `[path#4HEX]` nguyên tử, ngắt giữa luồng TTSR, trộn 3 chiều CoW |
| **Mục 5 (`OpenSEO`)** | `2806–3498` | `stream_analyze_html`, `AuditReport`, `SiteGraph`, `NullableSum`, `compute_geo_share_of_voice`, `evaluate_seo_geo_gate` | Tách HTML 0-DOM, Monoid kiểm toán, đồ thị chu trình, cổng GEO Share-of-Voice |
| **Mục 6 (`Pi`)** | `3499–4098` | `SessionTree`, `FifoQueue<T>`, `DualQueueState`, `step_dual_queue`, `TermOp`, `diff_screen`, `apply_term_ops` | Cây phiên JSONL v3 (LCA), hàng đợi kép `Steering`/`FollowUp`, TUI vi sai |
| **Mục 7 (`OpenCode Rune`)** | `4099–4398` | `KernelPhase`, `kahn_topo_sort`, `StudioKernel`, `AttemptGuard`, `UiPartNode`, `fold_outline`, `check_card_budget` | Hạt nhân 4 pha Kahn, chống phản hồi quá hạn, thẻ UI `rune-parts` |
| **Mục 8–9 (`Studio` & Kiểm thử)** | `4399–7247` | `StudioState`, `StudioEvent`, `StudioEffect`, `build_launch_summary_card`, `step`, `MockStudioShell`, `fn main()`, `50 unit tests` | Lõi thuần hàm thống nhất, kịch bản ra mắt end-to-end & 50 test bất biến |

### Minh họa mẫu phối hợp lõi thuần hàm (biên dịch độc lập với `rustc --edition 2024`)

Đoạn mã rút gọn dưới đây minh họa cách **bài toán kiểm soát cổng tiền-phát-hành** nối trực tiếp cấu trúc đại số **Monoid** (OpenSEO) với **Lattice** (OpenCode) trong một hàm thuần duy nhất không chạm đĩa:

```rust
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GateVerdict {
    Allow = 0,
    Ask = 1,
    Deny = 2,
}

impl GateVerdict {
    pub const fn join(self, other: Self) -> Self {
        if (self as u8) >= (other as u8) { self } else { other }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombinedIssueSet(pub BTreeSet<String>);

impl CombinedIssueSet {
    pub fn empty() -> Self {
        Self(BTreeSet::new())
    }

    pub fn combine(&self, other: &Self) -> Self {
        Self(self.0.union(&other.0).cloned().collect())
    }

    pub fn decide_ship(&self, policy_verdict: GateVerdict) -> GateVerdict {
        if !self.0.is_empty() {
            GateVerdict::Deny
        } else {
            policy_verdict
        }
    }
}
```

### Cụm A (Mục 0–2, dòng `31–1260`): Tiền-thực-thi & Kiểm soát Quyền/Kế hoạch (`OpenCode` + `Oh-My-OpenCode`)

Cụm đầu tiên khóa chặt mọi rủi ro trước khi bất kỳ tác tử nào được phép sinh thiết kế hay sửa mã:

1. **Nền tảng tất định (`Mục 0`, dòng `31–289`):** Mọi dấu thời gian đi qua `VirtualClock`, băm nội dung ngắn qua `xxh32`, băm mật mã qua `sha256_hex` (FIPS 180-4) kèm đóng khung độ dài `push_lp` (`{len}:{field};`), và mọi lỗi của 7 miền quy về một enum đóng `StudioError` có 10 biến thể tường minh.
2. **Nhật ký CQRS, Chính sách Dàn & Hoàn tác Merkle (`Mục 1`, dòng `290–785`):** `EventLog<DurableStudioEvent>` cài `Monoid` tự do (`empty`, `combine`) để `StudioProjection::replay` gấp lại toàn bộ trạng thái đọc từ đầu mà không lưu bản sao khả biến ẩn. Hệ phân quyền `Policy` phân tách rõ `Override` (luật sau thắng luật trước theo `wildcard_match`) với `Fallback` (chỉ chuyển sang nhánh phụ khi nhánh chính trả `None` hoặc `Some(PermEffect::Ask)`), còn `reachable_effects` tính xấp xỉ trên `ReachableSet` theo từng `action` để chứng minh tính an toàn (soundness). Cuối cùng, `SnapshotStore` lưu blob/tree SHA-256 bất biến cho `RevertSession<RevertIdle>` chuyển pha qua `stage` sang `RevertStaged`, bảo đảm `staged.clear(&store)? == current_vfs`.
3. **Định tuyến Mô hình, Gộp Lời nhắc & Kế hoạch Typestate (`Mục 2`, dòng `786–1260`):** `resolve_model` dò lần lượt 4 tầng `Override -> CategoryDefault -> ProviderFallback -> SystemDefault` qua bộ lọc `available_models.contains(c) && gate.allows(c)`. Ở tầng kích hoạt, `PromptAsyncGate::try_dispatch` dọn các đặt chỗ đã hết hạn so với `now_ms`, chặn trùng lặp đặt chỗ (`SkippedReserved`), chặn phiên đang chạy (`SkippedSessionBusy`), và gộp trùng ngữ nghĩa bằng băm `xxh32` chuỗi đã chuẩn hóa khoảng trắng (`SkippedSemanticDedupe`). Ở lớp điều phối dài hạn, `PlanWork<S>` khóa luồng `PlanDraft -> PlanApproved (MomusReview) -> PlanExecuting (Boulder) -> PlanCompleted`, kết hợp `BoulderState::reconcile_stale_works` hạ cấp tác vụ treo quá `threshold_ms` và `GoalLoopState::advance_on_idle` cắt vòng lặp khi Oracle xác nhận hoặc chạm trần trì trệ `max_stagnation` / `max_iterations`.

```text
  PlanWork<PlanDraft> ──approve_with_momus──▶ PlanWork<PlanApproved> ──start_boulder──▶ PlanExecuting
         ▲                                                                                   │
         │ (từ chối nếu thiếu dependency_graph / parallel_waves / qa_criteria)               ▼
   Err(PlanValidation)                                                               finalize(ok, ts)
                                                                                             │
  Policy::evaluate("edit", ".env") == Deny ──▶ chặn TRƯỚC apply_hashline_v2 / seen_tags ◀────┘
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba câu hỏi cơ chế ở Cụm A (`OpenCode` + `Oh-My-OpenCode`):
1. Trong `Policy::reachable_effects`, khi gặp nút `Policy::Fallback { base, secondary }` và tập hiệu ứng của `base` chứa `PermEffect::Ask`, vì sao thuật toán phải gọi `b.without(PermEffect::Ask).union(secondary.reachable_effects(action))` thay vì giữ lại `Ask` của `base`? Và trong `step(StudioState, StudioEvent::ApplyHashlineEdit { .. })`, lớp nào chạy trước giữa `state.policy.evaluate` và `apply_hashline_v2`?
2. Trên `PromptAsyncGate`, nếu gửi hai yêu cầu liên tiếp cùng `session_id = "ex2"`, `prompt_body` lần lượt là `"Audit   Aurora   Site"` và `"Audit Aurora Site"`, đặt `post_dispatch_hold_ms = 0` và `semantic_dedupe_hold_ms = 500` ở `t = 1000` rồi `t = 1200`, kết quả trả về là gì? Điều gì xảy ra nếu `is_continuation = true`?
3. Khi `RevertSession::<RevertIdle>::new().stage(&mut store, &v2, &t1)` thành công, gọi `.clear(&store)` trả về `v2` hay `t1`? Còn trong `GoalLoopState::new(5, 2)`, chuỗi hai lần gọi `advance_on_idle(false, false)` liên tiếp kết thúc ở biến thể nào của `GoalStepOutcome`?

- **Phân tích:**
  1. Theo ngữ nghĩa cụ thể của `Policy::Fallback`, bất cứ khi nào `base` trả `Ask` (hoặc không khớp luật nào nên mặc định là `Ask`), quyền quyết định được chuyển sang `secondary`; vì vậy `Ask` của `base` chỉ còn có thể xuất hiện nếu chính `secondary` cũng trả `Ask`, nên `b.without(PermEffect::Ask).union(secondary.reachable_effects(action))` vừa chặt chẽ hơn vừa bảo toàn định lý soundness (`reachable_effects` luôn bao phủ mọi `evaluate`). Trong `step`, `ApplyHashlineEdit` phân tích cú pháp DSL rồi kiểm tra `state.policy.evaluate("edit", &fp.path) == PermEffect::Deny` cho mọi tệp **trước khi** gọi `apply_hashline_v2` kiểm tra `seen_tags` — nhờ đó `.env` bị chặn bằng `ActionDeniedByPolicy` ngay từ cổng chính sách.
  2. Vì `post_dispatch_hold_ms = 0`, bảng `reservations` không khóa phiên, nên yêu cầu thứ hai vượt qua kiểm tra `SkippedReserved` và `SkippedSessionBusy` để tới `recent_dedupes`. Hàm `dedupe_key` tách từ bằng `split_whitespace().collect::<Vec<_>>().join(" ")` khiến cả hai chuỗi đều băm về cùng khóa `semantic:...` (`1200 < 1000 + 500`), nên lượt 1 trả `Dispatched` và lượt 2 trả `SkippedSemanticDedupe`. Nếu `is_continuation = true`, `dedupe_key` trả thẳng hằng `"semantic:continuation"` để gom mọi lời nhắc tiếp nối bất kể nội dung chữ.
  3. `stage` lưu `original_snapshot = store.capture(&v2)` trước khi khôi phục tạm `v1`, nên `.clear(&store)` trả lại nguyên vẹn `v2` (`clear(stage(vfs)) == vfs`). Trong `GoalLoopState::new(5, 2)`, hai lần `advance_on_idle(false, false)` liên tiếp làm `stagnation_count` tăng lên `2 == max_stagnation`, khiến lần gọi thứ hai chuyển `active = false` và trả `GoalStepOutcome::StoppedStagnated` dù `iteration` mới là `2 < 5`.
</details>

### Cụm B (Mục 3–4, dòng `1261–2805`): Sáng tạo Thiết kế & Chỉnh sửa Nguyên tử (`OpenDesign` + `Oh-My-Pi`)

Cụm thứ hai kết nối trực tiếp quá trình thiết kế thị giác có kiểm soát với cơ chế sửa mã an toàn và cô lập song song:

1. **Token 4 tầng, Figma IR, Huet `NodeZipper` & Critique Jury (`Mục 3`, dòng `1261–2213`):** `TOKEN_SCHEMA` định nghĩa 12 token cốt lõi qua các tầng `A1Identity`, `A1Structure`, `A2Fallback`, `BSlotAlias`, cộng tầng mở rộng `CExtension` bị khóa bởi `c_allowlist`. `TokenSet::validate` kiểm tra đủ schema, kiểm tra allowlist tầng C, chạy DFS 3 màu (`0`/`1`/`2`) phát hiện chu trình `var()`, và đếm `var(--accent)` bảo đảm `<= 2`. Ở tầng cảnh, `solve_layout` chạy 2 lượt (`measure_subtree` đo từ dưới lên qua catamorphism `fold_design_node`, rồi `allocate_layout` gán tọa độ `abs`/`rel` từ trên xuống) để xuất `emit_figma_ir_json`. Khi cần chỉnh sửa không gọi LLM, Huet `NodeZipper` (`FrameCrumb { left, right, ... }`) tập trung vào nút đích qua `focus_path` hoặc `focus_by_id`, thay nút mới rồi dựng lại đường đi về gốc bằng `Rc::clone` các nhánh anh chị em không đổi (`Rc::ptr_eq`), đồng thời cấm xóa nút gốc và con cuối cùng của gốc. Kết thúc mỗi vòng, `reduce_critique_round` chuẩn hóa trọng số các giám khảo có mặt (`Critic=0.4`, `Brand=0.2`, `A11y=0.2`, `Copy=0.2`), cô lập lịch sử vòng trong `BTreeMap<u32, RoundRecord>`, và khóa pha dính `CritiquePhase::Shipped` ngay khi `composite >= threshold - 1e-9 && must_fixes.is_empty()`.
2. **Hashline v2, TTSR Rollback & CoW `WorkspaceOverlay` (`Mục 4`, dòng `2214–2805`):** `compute_file_tag` chuẩn hóa bỏ `' '`, `'\t'`, `'\r'` cuối mỗi dòng rồi lấy 16 bit thấp của `xxh32` làm `SnapshotTag` (`4HEX`). `apply_hashline_v2` buộc tệp phải có mặt trong `seen_tags` và khớp thẻ trực tiếp `live_tag == fp.expected_tag`, giải phóng thanh ghi `@register` từ ảnh gốc, kiểm tra chồng lấn khoảng 0-indexed (`if s0 == e0 && s1 == e1 { s0 == s1 } else { s1 < e0 }`), rồi áp dụng các hunk theo thứ tự từ dưới lên (`.into_iter().rev()`). Khi luồng sinh nháp phát sinh mẫu cấm trong `feed_ttsr_stream` (mỗi luật tối đa một lần qua `injected_rules`), `ttsr_discard_rollback` cắt duy nhất lượt `Assistant` vi phạm, các `ToolResult` mồ côi gắn `call_id` của nó, và lượt `aborted_empty` rỗng kế sau, nhưng giữ trọn mọi tin nhắn `User` (kể cả `queued_live: true`). Song song đó, nhiều worker làm việc trên `WorkspaceOverlay` (`base` bất biến + `upper` hỗ trợ tombstone `None`) và hợp nhất qua `merge_workspace_overlays` (sắp xếp theo `worker_id` để giao hoán trên tệp rời nhau, trộn 3 chiều theo `line_hunks` trên dòng không chồng lấn).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng ba bất biến cốt lõi ở Cụm B (`OpenDesign` + `Oh-My-Pi`):
1. Trên `sample_product_scene()`, khi dùng `apply_design_patch` với `DesignPatch::SetText { id: "hero-title", .. }`, vì sao `Rc::ptr_eq(&scene.children()[1], &patched.children()[1])` trả `true` còn `Rc::ptr_eq(&scene.children()[0], &patched.children()[0])` trả `false`? Và nếu gọi `reduce_critique_round` ở vòng 3 với điểm `1.0` sau khi vòng 2 đã vào `CritiquePhase::Shipped`, trạng thái hội đồng có bị hạ cấp về `Rejected` không?
2. Xét bản vá Hashline v2 trên `"app.txt"` gồm `"A\nB\nC\n"` với chuỗi lệnh `CUT 2.=2 @r`, `PUT 1.=1` (`+A1`), và `PUT 3.=3 @r`. Tại sao `apply_hashline_v2` đọc `@r` ngay ở vòng duyệt `fp.hunks` (trước `splice`) và sắp xếp rồi đảo ngược `.into_iter().rev()` khi áp dụng? Nếu đổi thứ tự áp từ trên xuống dưới thì hậu quả gì xảy ra?
3. Vì sao `ttsr_discard_rollback` xóa cả `ToolResult` mang `call_id` của lượt `Assistant` bị ngắt nhưng lại bảo toàn `User { queued_live: true }` nằm sau nó? Và trong `merge_workspace_overlays`, biểu thức `if s0 == e0 { s0 == s1 } else { s1 < e0 }` phân biệt trường hợp nào so với viết gộp `s1 < e0`?

- **Phân tích:**
  1. `"hero-title"` là con ở chỉ số `0` của `hero-root`, nên `NodeZipper::go_down(0)` cất `children[1..]` vào `FrameCrumb::right` bằng `Rc::clone`; khi `go_up()` dựng lại `hero-root` mới, chỉ nút `hero-title` (và nút cha `hero-root`) được cấp phát mới, còn `children[1]` (`hero-subtitle`) và `children[2]` (`hero-cta-row`) chia sẻ đúng cùng địa chỉ heap nên `Rc::ptr_eq` là `true`. Đối với `reduce_critique_round`, câu lệnh `if matches!(state.phase, CritiquePhase::Shipped { .. }) { return state; }` khóa cứng tính chất dính (*sticky*), nên vòng 3 điểm `1.0` bị bỏ qua hoàn toàn.
  2. Vòng duyệt đầu giải quyết `CUT` trên `lines` gốc (chưa sửa) để nạp `registers["r"] = vec!["B"]` và tạo ba khoảng 0-indexed rời nhau `(1, 2, [])`, `(0, 1, ["A1"])`, `(2, 3, ["B"])`. Sau khi sắp theo `(start, end)` và kiểm tra không chồng lấn, `.into_iter().rev()` vá từ chỉ số cao nhất xuống thấp nhất (`2..3`, rồi `1..2`, rồi `0..1`) nên chỉ số dòng của các hunk nằm phía trên không bao giờ bị dịch chuyển; nếu vá từ trên xuống (`1..2` xóa dòng 2 trước), vị trí `2..3` sẽ lệch ra ngoài hoặc ghi đè sai dòng.
  3. Giữ lại `ToolResult` mà không còn lượt `Assistant` chứa `tool_call_id` tương ứng sẽ tạo kết quả công cụ mồ côi làm API LLM từ chối (`400 Bad Request`), trong khi `User { queued_live: true }` là chỉ dẫn mới của người dùng cần chạy ở lượt sửa kế tiếp. Trong kiểm tra chồng lấn hunk giữa hai worker, một phép chèn thuần túy tại khe dòng `s` có biểu diễn nửa mở `s0 == e0 == s`: hai worker cùng chèn tại cùng một khe (`s0 == s1`) thực sự xung đột (`true`), trong khi viết `s1 < e0` sẽ đánh giá `s < s` là `false` và bỏ lọt xung đột chèn trùng vị trí!
</details>

### Cụm C (Mục 5–8, dòng `2806–5934`): Cổng SEO/GEO, Phiên Cây, Hạt nhân Kahn 4 pha & Lõi `step` (`OpenSEO` + `Pi` + `OpenCode Rune`)

Cụm cuối cùng hợp nhất cổng kiểm định phát hành, hộp đen hội thoại phân nhánh và vòng lặp kết xuất hạt nhân:

1. **Tách HTML 0-DOM, `SiteGraph` & Cổng GEO `NullableSum` (`Mục 5`, dòng `2806–3498`):** `stream_analyze_html` quét chuỗi HTML trong một lượt dùng biến đếm `suppress_depth` để bỏ qua nội dung bên trong `<svg>`, `<noscript>`, `<script>`, `<style>`, đồng thời `attr_value` bắt buộc ranh giới khoảng trắng (`abs == 0 || lower.as_bytes()[abs - 1].is_ascii_whitespace()`) trước `attr=`. Mọi phát hiện gom vào `AuditReport` (`BTreeSet<AuditFinding>`), tạo thành Vị nhóm giao hoán lũy đẳng với điểm sức khỏe `100 - min(penalty, 100)`. Trên toàn đồ thị, `SiteGraph::find_redirect_chains_and_loops` chạy **hai lượt** (lượt 1 đi từ các nút bậc vào bằng `0`, lượt 2 đi qua các nút chưa thăm `!walked.contains(node)` để bắt chu trình không đầu `loop-a <-> loop-b`); `find_broken_internal_links` bỏ qua trang `waf_blocked` (`403`); `find_orphan_pages` chỉ chạy khi `crawl_complete && link_graph_complete`. Cuối cùng, `compute_geo_share_of_voice` dùng `NullableSum` phân tách `None` (loại khỏi mẫu số) với `Some(0)` (`0.0%`) trước khi `evaluate_seo_geo_gate` quyết định `Passed` hoặc `Blocked`.
2. **Sổ Phiên JSONL v3, Hàng đợi Kép & TUI Vi sai (`Mục 6`, dòng `3499–4098`):** `SessionTree` là cây bất biến chỉ-thêm xuất/nhập JSONL `"version":3`, hỗ trợ `branch_with_summary` và `common_ancestor` (LCA). `step_dual_queue` bảo đảm hàng đợi `Steering` (`FifoQueue<String>`) luôn được rút hết tại `StartTurn`, `ToolLoopDone` và trước `FollowUp` tại `ModelDone`. Ở lớp đầu cuối, `diff_screen` sinh dãy `TermOp` tối thiểu được bao bởi `BeginSync`/`EndSync` (`CSI ?2026h/l`), rơi về `FullRedraw` nếu thay đổi vượt lên vùng scrollback `first < viewport_top` hoặc đổi bề rộng, và thỏa đẳng thức `apply_term_ops(prev, diff_screen(prev, next, ...)) == next`.
3. **Hạt nhân Kahn 4 pha, `AttemptGuard`, `rune-parts` & Lõi `step` (`Mục 7–8`, dòng `4099–5934`):** `build_studio_kernel` phân nhóm hệ thống vào 4 pha `Ingest -> Derive -> React -> Persist` rồi dùng `kahn_topo_sort` trên `BTreeSet<&'static str>` để cố định thứ tự thực thi và từ chối chu trình/thiếu phụ thuộc. `AttemptGuard` chỉ chấp nhận phản hồi có `attempt == latest_issued`, ghi mọi gói đến muộn vào `dropped_stale`. Catamorphism `fold_outline` biến đổi cùng AST `UiPartNode` sang HTML (`HtmlCardAlgebra`) và văn bản đếm từ (`PlainTextAlgebra`) sau khi `check_card_budget` kiểm soát số từ và độ sâu khung. Tất cả 7 phân hệ hội tụ về hàm thuần duy nhất `step(StudioState, StudioEvent) -> (StudioState, Vec<StudioEffect>)` do `MockStudioShell::run_end_to_end` điều khiển theo nhịp `VirtualClock`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba tình huống hợp nhất ở Cụm C (`OpenSEO` + `Pi` + `OpenCode Rune`):
1. Trong `SiteGraph::find_redirect_chains_and_loops`, vì sao vòng lặp lượt 1 (`if targets.contains(head) { continue; }`) bỏ sót cặp `loop-a (302 -> loop-b)` và `loop-b (302 -> loop-a)`, và lượt 2 xử lý nó ra sao? Ngoài ra, nếu một đối thủ `"UnmeasuredComp"` mang giá trị `None` trong `GeoBrandOutcome`, mẫu số `denominator` và phần trăm của đối thủ `"Zero"` (`Some(0)`) tính được là gì?
2. Trên `DualQueueState`, người dùng đẩy lần lượt `FollowUp("Generate final report")` rồi `Steer("Verify SEO score first")` trước khi gọi `FlushQueueStep { tool_loop_done: true }`. Mục nào chạy trước? Và trong `diff_screen`, điều gì xảy ra nếu dòng thay đổi đầu tiên `first` nhỏ hơn `viewport_top`?
3. Nếu một lập trình viên thêm cạnh `.after("react_tui_frame")` (thuộc `KernelPhase::React`) vào hệ thống `sys_derive_card` (thuộc `KernelPhase::Derive`) trong `build_studio_kernel`, hàm trả về kết quả gì? Và vì sao `AttemptGuard::accept_reply(Attempt(1))` trả `false` sau khi `issue()` được gọi hai lần?

- **Phân tích:**
  1. Trong chu trình khép kín `loop-a <-> loop-b`, cả `loop-a` lẫn `loop-b` đều xuất hiện trong tập đích `targets`, nên không có nút nào có bậc vào bằng `0` để lượt 1 khởi chạy! Lượt 2 duyệt mọi khóa trong `redirects` chưa nằm trong `walked` để bắt trọn chu trình không đầu bằng `AuditIssueType::RedirectLoop`. Với GEO, `NullableSum` coi `None` là phần tử đơn vị không đóng góp vào tổng, nên `"UnmeasuredComp"` bị loại khỏi `denominator` và giữ cặp `(None, None)`, trong khi `"Zero"` có `Some(0)` vẫn đóng góp `0` vào mẫu số và nhận `(Some(0), Some(0.0))`.
  2. Tại `FlushQueueStep { tool_loop_done: true }`, nhánh `ToolLoopDone` chỉ kiểm tra và rút hàng đợi `steering`, đẩy `"Verify SEO score first"` vào `dispatched_order`, còn `"Generate final report"` trong `follow_up` phải đợi tới lúc `ModelDone` khi `steering` đã rỗng — bảo toàn bất biến `Steering` luôn ưu tiên trước `FollowUp`. Trong `diff_screen`, khi `first < viewport_top`, việc di chuyển con trỏ ngược lên trên vùng cuộn cũ có thể làm hỏng lịch sử scrollback đầu cuối, nên hàm lập tức phát `[BeginSync, FullRedraw(next), EndSync]`.
  3. `build_studio_kernel` gom các hệ thống vào 4 thùng `by_phase[0..4]` riêng biệt và gọi `kahn_topo_sort` trên từng pha; vì `"react_tui_frame"` nằm ở pha `React` chứ không có mặt trong `by_phase[Derive]`, `kahn_topo_sort` phát hiện `!in_deg.contains_key("react_tui_frame")` và trả ngay `Err(StudioError::KernelTopoCycle("hệ thống 'derive_launch_card' phụ thuộc vào nút không tồn tại 'react_tui_frame'"))`. Với `AttemptGuard`, hai lần `issue()` nâng `latest_issued` lên `Some(Attempt(2))`; mọi gói tin mang `Attempt(1)` không bằng `latest_issued` đều bị ghi vào `dropped_stale` và trả `false`.
</details>

### Luồng vận hành End-to-End trong `MockStudioShell::run_end_to_end`

Khi thực thi `MockStudioShell::run_end_to_end()`, xưởng chạy tuần tự 7 chặng trên đồng hồ ảo `VirtualClock`:

1. **Khởi tạo & Kiểm soát Cổng (`ch114` + `ch113`):** Dựng `PlanWork` duyệt qua Momus, định tuyến mô hình `VisualCraft`, chứng minh `PromptAsyncGate` gộp 2 yêu cầu trùng thành 1, và kiểm chứng `Policy` từ chối tuyệt đối (`PermEffect::Deny`) thao tác Hashline nhắm vào `.env`.
2. **Thiết kế, Vá Zipper & Thẩm định (`ch119`):** Biên dịch `TOKEN_SCHEMA` màu chủ đạo `#1677ff`, chạy Critique Round 1 bị từ chối (`composite < 8.0` và có `1` must-fix), vá tiêu đề `"hero-title"` tức thì bằng Huet `NodeZipper`, xuất Figma IR JSON, rồi chấm Round 2 đạt ngưỡng `>= 8.0` để chốt pha dính `Shipped`.
3. **Bảo vệ TTSR giữa luồng & Trộn CoW (`ch117`):** Bắt mẫu cấm `lorem ipsum` ngay khi streaming delta, gọi `ttsr_discard_rollback` xóa bỏ lượt trợ lý lỗi + `ToolResult` mồ côi nhưng giữ trọn `2` thông điệp `User` (kể cả `queued_live: true`), rồi trộn sạch delta CoW từ 2 worker tạo `pricing.html` và `robots.txt`.
4. **Cổng SEO/GEO & Hoàn tác Merkle (`ch118` + `ch113` + `ch117`):** Chạy `RunSeoGeoPreShipGate` lần 1 trên bản HTML còn liên kết gãy `/missing`, trang `404`, chu trình không đầu `loop-a <-> loop-b`, và GEO SoV thấp (`2/12`) ⇒ **bị chặn (`Blocked`)**. Kiểm chứng `RevertSession` 2 pha (`clear(stage(vfs)) == vfs`), dùng Hashline v2 `[index.html#4HEX]` gỡ liên kết gãy và bổ sung nội dung, chạy lại cổng với GEO SoV `75.0%` (`UnmeasuredComp = None` loại khỏi mẫu số) ⇒ **`Passed` (`health_score = 100`, `launched = true`)**.
5. **Sổ Phiên Cây, Hàng đợi Kép, Hạt nhân Kahn & TUI Vi sai (`ch116` + `ch115`):** Gắn nhánh `BranchSummary` trên `SessionTree` JSONL v3 và tìm tổ tiên chung LCA `e2`, chứng minh `Steering` chiếm quyền trước `FollowUp`, loại phản hồi lỗi thời `Attempt(1)` khi `Attempt(2)` là mới nhất, rồi chạy `StudioKernel` 4 pha (`ingest_events -> derive_projection -> derive_launch_card -> react_tui_frame -> persist_merkle`) và kiểm chứng `apply_term_ops(prev, diff_screen(...)) == next`.

### Kết quả chạy thực tế `cargo run`

```bash
cargo run --manifest-path code/Cargo.toml -p ch120 --locked
```

Output tất định quan sát được (trùng khớp 100% qua hai lần phát lại độc lập):

```text
Functional Agentic Studio (ch120) — 7-architecture pure std Rust 2024
plan_completed=true critique_shipped=true ttsr_rollbacks=1 overlay_clean=true
seo_blocked_then_passed=true health_score=100 geo_sov_pct=75.0 revert_exact=true
stale_dropped=true lca=e2 tui_equiv=true kernel_phases=ingest_events->derive_projection->derive_launch_card->react_tui_frame->persist_merkle
replay_identical=true figma_ir_bytes=633 html_bytes=1365 jsonl_bytes=580 digest=7b47aa1390dde454
```

---

## 6. Kiểm chứng Luật đại số, Tính tất định & Ma trận 50 kiểm thử

Crate `code/ch120` bao gồm **50 bài kiểm thử đơn vị** bao phủ mọi luật toán học của cả 7 kiến trúc cùng kiểm chứng tích hợp và replay tất định:

| Miền kiến trúc | Bài kiểm thử | Luật đại số & Bất biến được chứng minh |
|---|---|---|
| **OpenCode (`ch113`)** | `test_01` – `test_06` | Luật đơn vị/kết hợp `EventLog` Free Monoid; phát lại CQRS `StudioProjection`; luật dàn `PermEffect` (`Allow < Ask < Deny`); ngữ nghĩa `Override`/`Fallback`; định lý soundness `ReachableSet`; `clear(stage(vfs)) == vfs` trên `SnapshotStore` |
| **Oh-My-OpenCode (`ch114`)** | `test_07` – `test_10` | `resolve_model` theo `Provenance` + chặn thoát `ModelGate::strict`; gộp lũy đẳng `PromptAsyncGate` (`Reserved`/`Busy`/`SemanticDedupe`); vòng đời Typestate `PlanWork` + Momus; `BoulderState::reconcile_stale_works` & trần `GoalLoopState` |
| **OpenDesign (`ch119`)** | `test_11` – `test_20` | Đủ `TOKEN_SCHEMA` 4 tầng + allowlist tầng C; DFS 3 màu `detect_var_cycles` + biến chưa khai báo; giới hạn `<= 2 --accent`; Auto-Layout 2 lượt & Figma IR v1; `to_root(focus_path) == scene`, `Rc::ptr_eq`, cấm xóa gốc/con cuối; `compute_composite_score`, `BTreeMap` cô lập vòng, pha dính `Shipped` |
| **Oh-My-Pi (`ch117`)** | `test_21` – `test_28` | Băm `[path#4HEX]` bất biến khoảng trắng cuối dòng; `seen_tags` & từ chối thẻ lỗi thời; `CUT`/`PUT @reg` đa hunk từ dưới lên; ngắt luồng TTSR một lần/luật; `ttsr_discard_rollback` giữ trọn `User` queued; CoW `WorkspaceOverlay` bất biến gốc, giao hoán rời rạc, trộn 3 chiều & bắt xung đột |
| **OpenSEO (`ch118`)** | `test_29` – `test_36` | Bộ tách 0-DOM bỏ `<svg><title>`/`<script>`/`<noscript>`; ranh giới tên thuộc tính `attr_value`; 4 luật Monoid giao hoán lũy đẳng `AuditReport`; `SiteGraph` bắt chuỗi + chu trình không đầu `x <-> y`, bỏ `403 WAF`, khóa orphan; `NullableSum` tách `None` khỏi `Some(0)`; cổng `evaluate_seo_geo_gate` |
| **Pi (`ch116`)** | `test_37` – `test_41` | `SessionTree` bất biến + `branch_with_summary` + LCA `common_ancestor`; khứ hồi JSONL v3; `Steering` chiếm quyền trước `FollowUp`; `diff_screen` trả rỗng khi không đổi, bảo vệ scrollback & thỏa `apply_term_ops(prev, diff) == next` |
| **OpenCode Rune (`ch115`)** | `test_42` – `test_45` | Sắp xếp Kahn 4 pha `Ingest -> Derive -> React -> Persist` & từ chối chu trình/thiếu phụ thuộc; `AttemptGuard` vứt bỏ `Attempt` cũ; `fold_outline` catamorphism & `check_card_budget` |
| **Tích hợp & Replay (`ch120`)** | `test_46` – `test_50` | Chặn `.env` từ tầng `Policy` trước Hashline v2; Critique reject → Zipper fix → Ship; SEO/GEO block → fix → Launch; `TickKernelAndRender` tạo thẻ UI + TUI diff hợp lệ; phát lại hai lần độc lập cho cùng `digest_sha256`, `vfs`, `event_log`, `SessionTree` JSONL và `StudioProjection` |

Chạy kiểm tra toàn bộ với mọi cảnh báo trở thành lỗi biên dịch:

```bash
cargo fmt --manifest-path code/Cargo.toml --check
RUSTFLAGS="-D warnings" cargo clippy --manifest-path code/Cargo.toml -p ch120 --all-targets --locked -- -D warnings
RUSTFLAGS="-D warnings" cargo test --manifest-path code/Cargo.toml -p ch120 --locked
```

---

## 7. Đối chiếu liên ngôn ngữ, kiến trúc & Chuẩn mực *Effective Rust*

Việc hợp nhất bảy công cụ AI vốn được viết trên nhiều hệ sinh thái khác nhau (TypeScript/Bun, Rust+N-API, WebGPU, Python/DOM) vào một lõi Rust 2024 thuần `std` bộc lộ rõ cách kiểu đại số, quyền sở hữu và tập hợp có thứ tự của Rust thay thế các rào chắn chạy lúc runtime:

### 7.1. Bảng đối chiếu liên ngôn ngữ & kiến trúc hợp nhất

| Miền bài toán hợp nhất | `C / C++` | `TypeScript / Python (gốc 7 dự án)` | `Go` | `Rust 2024` (`code/ch120` thuần `std`) |
|---|---|---|---|---|
| **Hợp nhất trạng thái & Replay tất định (`step`)** | Biến toàn cục hoặc struct có con trỏ chéo dễ rò rỉ dữ liệu khi replay nhiều phân hệ | Event bus bất đồng bộ + `Date.now()` + `Object.keys` khó tái lập khớp từng bit giữa 2 lần chạy | Goroutine chia sẻ `map` (thứ tự duyệt ngẫu nhiên) và đồng hồ tường `time.Now()` | Hàm thuần `step(StudioState, StudioEvent) -> (StudioState, Vec<StudioEffect>)` + `BTreeMap`/`BTreeSet` + `VirtualClock` cho chữ ký SHA-256 trùng từng byte |
| **Kiểm soát luồng & Giao thức an toàn** | Cờ `bool approved` dễ bị gọi nhầm thứ tự trước khi kiểm duyệt | Kiểm tra điều kiện tại runtime (`if (!plan.approved) throw`), dễ lọt nhánh phụ | Struct gắn cờ trạng thái có thể chỉnh trực tiếp từ ngoài gói nếu quên kiểm | Typestate `PlanWork<PlanDraft..PlanCompleted>`, `RevertSession<RevertIdle\|RevertStaged>`, `Policy` Lattice (`Allow < Ask < Deny`) & `ReachableSet` |
| **Chỉnh sửa cây & tệp nguyên tử** | Con trỏ thô tới nút cây cảnh hoặc ghi đè tệp tại chỗ dễ hỏng nửa chừng | `structuredClone` tốn chi phí sao chép toàn cây; hash dòng rời rạc ở tầng JS | Đệ quy sao chép slice thiếu kiểm soát bất biến cấu trúc khi hoàn tác | `Rc<DesignNode>` + Huet `NodeZipper` (`Rc::ptr_eq`), `CritiqueJuryState` pha dính `Shipped`, Hashline v2 `[path#4HEX]` vá `.into_iter().rev()` & CoW `WorkspaceOverlay` |
| **Phân tích luồng & Ngắt giữa chừng** | Phân tích chuỗi bằng con trỏ `char*` dễ vượt biên; callback mạng trễ ghi đè biến chung | Dựng cây DOM đầy đủ (Cheerio/JSDOM) tốn RAM; `Array.filter` dễ xóa nhầm tin nhắn `User` | Parser XML/HTML nặng hoặc `context.WithCancel` vẫn dễ sót gói đến muộn | Bộ tách HTML 0-DOM `O(1)` `suppress_depth`, `ttsr_discard_rollback` giữ `User`, `AttemptGuard` đơn điệu loại gói quá hạn |
| **Đồ thị & Kết xuất vi sai** | Quản lý bậc vào bằng `std::unordered_map` làm trôi thứ tự hệ thống và thẻ UI | `toposort` JS thiếu tổng thứ tự cố định; diff DOM/ANSI dựa trên đối chiếu chuỗi lỏng lẻo | Duyệt `map[string]Node` ngẫu nhiên hóa thứ tự tô-pô ở mỗi tiến trình | `kahn_topo_sort` trên `BTreeSet`, `SiteGraph` 2 lượt bắt chu trình không đầu, `AuditReport` Monoid, `fold_outline` + `diff_screen` (`apply_term_ops(prev, diff) == next`) |

### 7.2. Hộp Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (*Effective Rust*, `✅`)

Năm cặp đối mẫu dưới đây tổng hợp các bẫy biên dịch và thiết kế quan trọng nhất khi hợp nhất cả bảy kiến trúc trong Rust 2024:

**1. Dẫn xuất `Eq` trên kiểu chứa `f64` (`E0277`) vs `PartialEq` kết hợp số nguyên định chuẩn khi vào `Monoid: Eq`:**

```rust,ignore
// ❌ ĐỐI MẪU: `f64` không cài `Eq` (vì NaN != NaN), nên `#[derive(Eq)]` báo lỗi E0277!
#[derive(Debug, Clone, PartialEq, Eq)]
struct BadStudioMetrics {
    sov_pct: f64,
    health: u8,
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Chỉ derive `PartialEq` ở tầng báo cáo `f64`, quy đổi sang `u64` (`composite_milli`) cho `EventLog: Monoid`
#[derive(Debug, Clone, PartialEq)]
struct GoodStudioMetrics {
    sov_pct: f64,
    health: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DurableMetricEvent {
    sov_milli: u64,
    health: u8,
}

fn to_durable(m: &GoodStudioMetrics) -> Result<DurableMetricEvent, &'static str> {
    if !m.sov_pct.is_finite() || m.sov_pct < 0.0 {
        return Err("sov_pct phải hữu hạn và không âm");
    }
    Ok(DurableMetricEvent {
        sov_milli: (m.sov_pct * 1000.0).round() as u64,
        health: m.health,
    })
}

fn main() {
    let m = GoodStudioMetrics { sov_pct: 75.0, health: 100 };
    assert_eq!(
        to_durable(&m),
        Ok(DurableMetricEvent { sov_milli: 75_000, health: 100 })
    );
    assert!(to_durable(&GoodStudioMetrics { sov_pct: f64::NAN, health: 0 }).is_err());
}
```

**2. Giữ mượn `&str` từ `vfs` qua lời gọi `&mut vfs` (`E0502`) & tiêu thụ `StudioState` không gán lại (`E0382`):**

```rust,ignore
// ❌ ĐỐI MẪU: Vừa giữ lát cắt `&str` từ `vfs.get(...)` vừa gọi `vfs.insert(...)` -> E0502,
// hoặc truyền `state` theo giá trị vào `step(state, ...)` rồi đọc lại `state` cũ -> E0382!
use std::collections::BTreeMap;

fn bad_update(vfs: &mut BTreeMap<String, String>) -> usize {
    let old = vfs.get("index.html").unwrap();
    vfs.insert("index.html".to_string(), format!("{old}\n<!-- ok -->"));
    old.len() // Lỗi E0502
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Kết thúc mượn bằng `.cloned()` trước khi ghi VFS và nhận lại `(next_st, ...)` từ `step`
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
struct GoodStudioState {
    vfs: BTreeMap<String, String>,
    launched: bool,
}

fn good_vfs_borrow(vfs: &mut BTreeMap<String, String>) -> usize {
    let old = vfs.get("index.html").cloned().unwrap_or_default();
    let next = format!("{old}\n<!-- ok -->");
    vfs.insert("index.html".to_string(), next);
    old.len()
}

fn good_step(mut st: GoodStudioState) -> (GoodStudioState, usize) {
    let n = good_vfs_borrow(&mut st.vfs);
    st.launched = true;
    (st, n)
}

fn main() {
    let mut st = GoodStudioState {
        vfs: BTreeMap::from([("index.html".to_string(), "<h1>Aurora</h1>".to_string())]),
        launched: false,
    };
    let (next_st, old_len) = good_step(st);
    st = next_st;
    assert_eq!(old_len, 15);
    assert!(st.launched);
}
```

**3. `HashMap` / `HashSet` vs `BTreeMap` / `BTreeSet` xuyên suốt 7 phân hệ:**
- ❌ **Đối mẫu**: Dùng `HashMap` cho `vfs`, `SnapshotStore`, `TokenSet`, `SiteGraph`, `kahn_topo_sort`, khiến `emit_css()`, thứ tự nút Kahn, danh sách xung đột CoW và `digest_sha256` dao động theo seed ngẫu nhiên của `RandomState`.
- ✅ **Chuẩn mực**: Dùng **`BTreeMap` / `BTreeSet`** đồng bộ trên mọi cấu trúc để hai lần phát lại độc lập khớp từng bit (`digest = 7b47aa1390dde454`).

**4. Vá Hashline v2 trước khi kiểm `Policy` hoặc vá từ trên xuống dưới:**
- ❌ **Đối mẫu**: Để `apply_hashline_v2` đọc/sửa VFS trước rồi mới kiểm `Policy`, hoặc `splice` các hunk theo thứ tự từ đầu tệp xuống cuối tệp làm trôi chỉ số các hunk phía sau.
- ✅ **Chuẩn mực**: Cưỡng chế `Policy::evaluate("edit", &fp.path)` **ngay trong `step`** trước khi chạm `apply_hashline_v2`, giải phóng `@register` từ ảnh gốc, kiểm tra chồng lấn nửa mở `[start..end)`, rồi `splice` **từ dưới lên** (`.into_iter().rev()`).

**5. Dùng `#![allow(dead_code)]` để giấu API chưa nối vs Vận hành đầy đủ qua `step` & `MockStudioShell`:**
- ❌ **Đối mẫu**: Gắn `#![allow(dead_code)]` ở đầu `main.rs` khiến các module chết trôi lệch khỏi đường ống tích hợp chính mà không hay biết.
- ✅ **Chuẩn mực**: Không dùng `#![allow(dead_code)]`; nối toàn bộ 7 miền API qua `step(...)`, `MockStudioShell::run_end_to_end()` và `fn main()` để `RUSTFLAGS="-D warnings"` xác nhận 100% mã nguồn đều sống.

---

## 8. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp lên Production

Để giữ tính tất định 100% và biên dịch sạch không phụ thuộc ngoài, `code/ch120` thiết lập các rào chắn mô phỏng chủ ý:

- **Không mạng, không đĩa thật, không tiến trình con:** VFS (`BTreeMap<String, String>`), mô hình LLM, bộ đếm thời gian và kết quả kiểm tra đa nền tảng GEO đều chạy hoàn toàn trong bộ nhớ qua `MockStudioShell` và `VirtualClock`.
- **Tổng hợp gọn các lõi đại số:** Mỗi phân hệ được cô đọng vào đúng hạt nhân bất biến giao tiếp trực tiếp qua `step(...)` (chi tiết sâu hơn như bộ phân tích SSFR DNS/IPv6 hay bộ sinh bảng màu HSV 10 bậc đầy đủ nằm ở các chương chuyên sâu [Chương 113](chuong_113.md)–[Chương 119](chuong_119.md)).

Lộ trình nâng cấp `Functional Agentic Studio` lên sản phẩm thật mà **giữ nguyên 100% Lõi Thuần Hàm `step`**:

1. **Thay `MockStudioShell` bằng Vỏ Mệnh Lệnh bất đồng bộ:** Ánh xạ từng biến thể `StudioEffect` sang `tokio` + `reqwest` (API mô hình và crawler HTTP có `SafePublicUrl` chống SSRF từng hop), `sqlx`/SQLite (lưu `EventLog` và `AuditReport` theo khóa dedupe), và `crossterm` (xuất thẳng chuỗi ANSI `CSI ?2026h/l` từ `diff_screen`).
2. **Nối tệp thật cho `SnapshotStore` & Hashline v2:** Gắn kho Merkle bóng tách khỏi `.git` người dùng và bộ ghi nguyên tử có kiểm tra `O_NOFOLLOW` kèm giữ nguyên định dạng CRLF/LF.
3. **Đẩy luồng SSE/RPC thật vào `stream` & `AttemptGuard`:** Tách sự kiện JSONL/RPC của `OpenCode` hoặc `Pi` theo thời gian thực để đưa vào `StreamDraftDelta`, gắn chặt thẻ `Attempt` đơn điệu nhằm triệt tiêu hiện tượng phản hồi cũ ghi đè trạng thái mới trên giao diện.

---

## 9. Bảng tra cứu lỗi biên dịch `rustc` (`E0xxx`), Clippy & bẫy tích hợp đa kiến trúc

### 9.1. Bảng mã lỗi `rustc` (`E0xxx`), Clippy & bẫy tích hợp

| Triệu chứng / Mã lỗi | Nguyên nhân gốc rễ khi ghép 7 hệ thống | Cách sửa chuẩn trong Rust 2024 |
|---|---|---|
| **`E0277`** (`the trait bound f64: Eq is not satisfied`) | Gắn `#[derive(Eq)]` lên kiểu trạng thái hoặc báo cáo chứa điểm số `f64` (`CritiquePhase`, `GeoShareReport`, `StudioState`) | Chỉ dẫn xuất `PartialEq` cho kiểu chứa `f64`; khi ghi vào `EventLog: Monoid` (`Eq`), quy đổi sang `u64` (`composite_milli`) |
| **`E0502`** (`cannot borrow *vfs as mutable because it is also borrowed as immutable`) | Giữ tham chiếu `&str` từ `vfs.get(...)` qua lời gọi `vfs.insert(...)` hoặc giữ `&state.rules` khi gọi `&mut state` | Chốt bản sao sở hữu (`.cloned()`) hoặc tính xong `SnapshotTag` trước khi đột biến `vfs` |
| **`E0382`** (`borrow of moved value: state`) | Truyền `StudioState` theo giá trị vào `step(state, ev)` rồi đọc tiếp `state.launched` ở dòng sau | Gán lại `(state, effects) = step(state, ev);` theo chuẩn Lõi Thuần Hàm |
| **`E0308`** (`mismatched types: expected SnapshotTag, found u16 / &str`) | Truyền thô `u16` hoặc `&str` vào API Hashline v2 đòi `SnapshotTag` hoặc nhầm `TreeHash` với `BlobHash` | Dùng các kiểu bọc newtype (`SnapshotTag`, `EntryId`, `Attempt`, `TreeHash`) và hàm phân tích tại biên |
| **`clippy::chunks_exact_to_as_chunks` ở bộ băm `xxh32`** | Dùng `input.chunks_exact(16)` trên lát cắt `&[u8]` với hằng số `16` ở Rust 2024 | Thay bằng `for chunk in input.as_chunks::<16>().0` để trình biên dịch kiểm chứng kích thước mảng tĩnh |
| **`clippy::if_same_then_else` khi kiểm chồng lấn CoW** | Tách hai nhánh `s0 == e0 && s1 == e1` và `s0 == e0` có cùng biểu thức thân `s0 == s1` | Gộp thành `if s0 == e0 { s0 == s1 } else { s1 < e0 }` |
| **Vá nhiều hunk Hashline v2 làm lệch chỉ số dòng** | Áp dụng tuần tự các lệnh `PUT`/`CUT` từ trên xuống dưới làm dời số dòng của hunk sau | Phân giải mọi `HashLocator` sang khoảng 0-indexed trên ảnh gốc, kiểm tra chồng lấn rồi `splice` **từ dưới lên** (`.into_iter().rev()`) |
| **`attr_value` bắt nhầm `data-name=` thay vì `name=`** | Gọi `lower.find("name=")` mà không kiểm tra ký tự đứng trước | Đòi hỏi ranh giới từ (`abs == 0` hoặc ký tự trước là khoảng trắng ASCII) trước tên thuộc tính |
| **Hai khung hình TUI liên tiếp trật vị trí con trỏ đầu dòng** | `diff_screen` cập nhật dòng đầu tiên xong dừng con trỏ ở dòng `0` thay vì dòng cuối `next.len() - 1` | Bổ sung bước `park` di chuyển con trỏ về `next.len() - 1` ở cuối `diff_screen` trước `EndSync` |
| **Cảnh báo `dead_code` khi không dùng `#![allow(dead_code)]`** | Khai báo các kiểu/hàm `pub` chỉ gọi trong `#[cfg(test)]` trên crate nhị phân | Vận hành toàn bộ các API lõi qua `step(...)` và `MockStudioShell::run_end_to_end()` trong `fn main()` |
| **Vỡ KaTeX trong văn bản Markdown** | Để ký tự đô-la trần (ví dụ ký hiệu cuối tệp) trong văn xuôi hoặc inline backticks | Đẩy ký hiệu chứa đô-la vào trong khối mã hàng rào ```` ```text ```` / ```` ```rust ```` hoặc mô tả bằng lời |

### 9.2. Thực nghiệm chẩn đoán trực tiếp từ `rustc --edition 2024` (`E0277`, `E0502`, `E0382`)

Đoạn mã dưới đây tái hiện đồng thời ba lỗi biên dịch đặc trưng nhất khi hợp nhất `GeoShareReport` (`f64`), `vfs` (`BTreeMap`) và Lõi Thuần Hàm `step`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa E0277, E0502, E0382):
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
struct BadStudioMetrics {
    sov_pct: f64,
    health: u8,
}

fn bad_vfs_borrow(vfs: &mut BTreeMap<String, String>) -> usize {
    let old = vfs.get("index.html").unwrap();
    vfs.insert("index.html".to_string(), format!("{old}\n<!-- ok -->"));
    old.len()
}

fn bad_move_state(state: Vec<String>) -> usize {
    let _consumed = state;
    state.len()
}
```

Đầu ra chẩn đoán thực tế thu được từ `rustc --edition 2024`:

```text
error[E0277]: the trait bound `f64: Eq` is not satisfied
   --> src/main.rs:5:5
    |
  3 | #[derive(Debug, Clone, PartialEq, Eq)]
    |                                   -- in this derive macro expansion
  4 | struct BadStudioMetrics {
  5 |     sov_pct: f64,
    |     ^^^^^^^^^^^^ the trait `Eq` is not implemented for `f64`

error[E0502]: cannot borrow `*vfs` as mutable because it is also borrowed as immutable
  --> src/main.rs:11:5
   |
10 |     let old = vfs.get("index.html").unwrap();
   |               --- immutable borrow occurs here
11 |     vfs.insert("index.html".to_string(), format!("{old}\n<!-- ok -->"));
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
12 |     old.len()
   |     --- immutable borrow later used here

error[E0382]: borrow of moved value: `state`
  --> src/main.rs:17:5
   |
15 | fn bad_move_state(state: Vec<String>) -> usize {
   |                   ----- move occurs because `state` has type `Vec<String>`, which does not implement the `Copy` trait
16 |     let _consumed = state;
   |                     ----- value moved here
17 |     state.len()
   |     ^^^^^ value borrowed here after move
```

Cách sửa chuẩn Rust 2024 (tách `PartialEq` cho `f64`, kết thúc mượn trước khi ghi `vfs` và trả lại giá trị mới sau mỗi bước):

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
struct FixedStudioMetrics {
    sov_pct: f64,
    health: u8,
}

fn fixed_vfs_borrow(vfs: &mut BTreeMap<String, String>) -> usize {
    let old = vfs.get("index.html").cloned().unwrap_or_default();
    let updated = format!("{old}\n<!-- ok -->");
    vfs.insert("index.html".to_string(), updated);
    old.len()
}

fn fixed_move_state(state: Vec<String>) -> (Vec<String>, usize) {
    let len = state.len();
    (state, len)
}

fn main() {
    let mut vfs = BTreeMap::from([("index.html".to_string(), "<h1>Aurora</h1>".to_string())]);
    assert_eq!(fixed_vfs_borrow(&mut vfs), 15);
    let (next_state, count) = fixed_move_state(vec!["step".to_string()]);
    assert_eq!(count, 1);
    assert_eq!(next_state.len(), 1);
    let m = FixedStudioMetrics {
        sov_pct: 75.0,
        health: 100,
    };
    assert_eq!(m.health, 100);
}
```

---

## 10. Bài tập thực hành (Kèm Gợi ý & Lời giải khớp API Crate)

Mỗi bài tập dưới đây biên dịch trực tiếp cùng `code/ch120/src/main.rs` bên trong `mod sol { use super::*; ... }` dưới `rustc --edition 2024`.

### Bài 1 — OpenCode: `Policy` Lattice, Sound `ReachableSet`, CQRS `EventLog` & Hoàn tác Merkle hai pha

Viết hàm `pub fn exercise_opencode_policy_merkle_and_cqrs() -> Result<(), Box<dyn std::error::Error>>`:
1. Bắt đầu từ `Policy::studio_default()`, gắn `.override_with(vec![PermRule::new("edit", "draft/*", PermEffect::Ask)])` và `.fallback_to(Policy::from_rules(vec![PermRule::new("edit", "draft/ok.md", PermEffect::Allow)]))`. Xác nhận `.env` trả `PermEffect::Deny`, `"draft/ok.md"` trả `PermEffect::Allow`, và chứng minh định lý soundness `reachable_effects` bao phủ mọi kết quả `evaluate` trên bộ mẫu tài nguyên.
2. Tạo `SnapshotStore`, chụp hai ảnh `v1` và `v2`, chạy `RevertSession::new().stage(&mut store, &v2, &t1)?` rồi chứng minh `staged.clear(&store)? == v2` (`clear(stage(vfs)) == vfs`).
3. Kết hợp `EventLog` qua `combine` và phát lại bằng `StudioProjection::replay` để xác nhận `launched == true` và `shipped_round == Some(2)`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `PermRule::new`, `Policy::studio_default()`, `SnapshotStore::capture` và `RevertSession::new().stage(...)`. Với `EventLog`, dùng `EventLog::empty().append(...)` và `combine`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_opencode_policy_merkle_and_cqrs() -> Result<(), Box<dyn std::error::Error>> {
    let policy = Policy::studio_default()
        .override_with(vec![PermRule::new("edit", "draft/*", PermEffect::Ask)])
        .fallback_to(Policy::from_rules(vec![PermRule::new(
            "edit",
            "draft/ok.md",
            PermEffect::Allow,
        )]));

    assert_eq!(policy.evaluate("edit", ".env"), PermEffect::Deny);
    assert_eq!(policy.evaluate("edit", "draft/ok.md"), PermEffect::Allow);

    for action in ["edit", "deploy"] {
        let reach = policy.reachable_effects(action);
        for res in [".env", "index.html", "draft/ok.md", "draft/wip.md", "prod"] {
            assert!(reach.contains(policy.evaluate(action, res)));
        }
    }

    let mut store = SnapshotStore::new();
    let v1 = BTreeMap::from([("index.html".to_string(), "<h1>v1</h1>".to_string())]);
    let t1 = store.capture(&v1);
    let v2 = BTreeMap::from([("index.html".to_string(), "<h1>v2</h1>".to_string())]);
    let _t2 = store.capture(&v2);

    let (staged, restored) = RevertSession::new().stage(&mut store, &v2, &t1)?;
    assert_eq!(restored, v1);
    assert_eq!(staged.clear(&store)?, v2);

    let log_a = EventLog::single(DurableStudioEvent {
        seq: 1,
        timestamp_ms: 100,
        kind: DurableEventKind::DesignShipped {
            round: 2,
            composite_milli: 8900,
        },
    });
    let log_b = EventLog::single(DurableStudioEvent {
        seq: 2,
        timestamp_ms: 200,
        kind: DurableEventKind::LaunchApproved { health_score: 100 },
    });
    let proj = StudioProjection::replay(&log_a.combine(&log_b));
    assert_eq!(proj.shipped_round, Some(2));
    assert!(proj.launched);
    Ok(())
}
```

</details>

---

### Bài 2 — Oh-My-OpenCode: `ModelGate::strict`, `PromptAsyncGate` & `PlanWork` Typestate

Viết hàm `pub fn exercise_omo_model_gate_typestate_and_async_gate() -> Result<(), Box<dyn std::error::Error>>`:
1. Gọi `resolve_model` với `ModelGate::strict(&["gpt-5.3-codex"])` khi danh mục chỉ có `"anthropic/claude-sonnet-4-6"` và `"openai/gpt-5.2"`, chứng minh trả `Err(StudioError::RoutingGateRefused(_))`. Sau đó dùng `ModelGate::ungated()` cho `TaskCategory::VisualCraft`, xác nhận `Provenance::CategoryDefault`.
2. Trên `PromptAsyncGate::new()`, gửi 2 `PromptGateRequest` giống nhau về ngữ nghĩa (khác khoảng trắng) trong cùng cửa sổ `semantic_dedupe_hold_ms` và `post_dispatch_hold_ms = 0`, chứng minh lượt 1 là `Dispatched` và lượt 2 là `SkippedSemanticDedupe`.
3. Kiểm chứng `PlanWork::new` bị `approve_with_momus` từ chối khi `has_dependency_graph = false`, rồi duyệt hợp lệ → `start_boulder` → `complete_step` → `finalize(true, 5_000)`.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Đặt `post_dispatch_hold_ms: 0` và `semantic_dedupe_hold_ms: 500` trên `PromptGateRequest` để kiểm tra nhánh `GateDispatchOutcome::SkippedSemanticDedupe` tách biệt khỏi đặt chỗ thời gian.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_omo_model_gate_typestate_and_async_gate() -> Result<(), Box<dyn std::error::Error>> {
    let defaults = BTreeMap::from([(
        TaskCategory::VisualCraft,
        "anthropic/claude-sonnet-4-6".to_string(),
    )]);
    let avail = BTreeSet::from([
        "anthropic/claude-sonnet-4-6".to_string(),
        "openai/gpt-5.2".to_string(),
    ]);

    let strict_res = resolve_model(&ModelRequest {
        category: TaskCategory::VisualCraft,
        override_model: Some("anthropic/claude-sonnet-4-6".to_string()),
        category_defaults: defaults.clone(),
        fallback_chain: vec!["openai/gpt-5.2".to_string()],
        system_default: Some("openai/gpt-5.2".to_string()),
        gate: ModelGate::strict(&["gpt-5.3-codex"]),
        available_models: avail.clone(),
    });
    assert!(matches!(strict_res, Err(StudioError::RoutingGateRefused(_))));

    let ok = resolve_model(&ModelRequest {
        category: TaskCategory::VisualCraft,
        override_model: None,
        category_defaults: defaults,
        fallback_chain: vec!["openai/gpt-5.2".to_string()],
        system_default: None,
        gate: ModelGate::ungated(),
        available_models: avail,
    })?;
    assert_eq!(ok.provenance, Provenance::CategoryDefault);

    let mut gate = PromptAsyncGate::new();
    let req1 = PromptGateRequest {
        session_id: "ex2".to_string(),
        source: "test".to_string(),
        prompt_body: "Audit   Aurora   Site".to_string(),
        is_continuation: false,
        post_dispatch_hold_ms: 0,
        semantic_dedupe_hold_ms: 500,
    };
    assert!(matches!(
        gate.try_dispatch(req1, 1_000),
        GateDispatchOutcome::Dispatched { .. }
    ));
    let req2 = PromptGateRequest {
        session_id: "ex2".to_string(),
        source: "test".to_string(),
        prompt_body: "Audit Aurora Site".to_string(),
        is_continuation: false,
        post_dispatch_hold_ms: 0,
        semantic_dedupe_hold_ms: 500,
    };
    assert!(matches!(
        gate.try_dispatch(req2, 1_200),
        GateDispatchOutcome::SkippedSemanticDedupe { .. }
    ));

    let steps = vec![PlanStepItem {
        id: "s1".to_string(),
        title: "Launch".to_string(),
        category: TaskCategory::Architecture,
        completed: false,
    }];
    assert!(
        PlanWork::new("bad", steps.clone())
            .approve_with_momus(MomusReview {
                has_dependency_graph: false,
                has_parallel_waves: true,
                has_qa_criteria: true,
                notes: "missing dag".to_string(),
            })
            .is_err()
    );
    let mut exec = PlanWork::new("ok", steps)
        .approve_with_momus(MomusReview {
            has_dependency_graph: true,
            has_parallel_waves: true,
            has_qa_criteria: true,
            notes: "approved".to_string(),
        })?
        .start_boulder("w-ex2");
    exec.complete_step("s1")?;
    let done = exec.finalize(true, 5_000)?;
    assert_eq!(done.completed_at_ms, Some(5_000));
    Ok(())
}
```

</details>

---

### Bài 3 — OpenDesign: `TOKEN_SCHEMA` 4 tầng (`<= 2 --accent`), Huet `NodeZipper` & Critique Jury

Viết hàm `pub fn exercise_opendesign_tokens_zipper_and_critique_jury() -> Result<(), Box<dyn std::error::Error>>`:
1. Kiểm chứng `TokenSet::from_seed("#1677ff", false)` vượt `validate` với 2 lần `var(--accent)`, rớt khi có 3 lần `var(--accent)`, và phát hiện chu trình `--fg-2 -> --meta -> --fg-2` qua `detect_var_cycles`.
2. Trên `sample_product_scene()`, kiểm tra `NodeZipper::focus_path(Rc::clone(&scene), "path-2-0")?.to_root() == scene`, áp dụng `DesignPatch::SetText` vào `"hero-title"` và chứng minh `Rc::ptr_eq(&scene.children()[1], &patched.children()[1])`.
3. Chạy `reduce_critique_round`: vòng 1 bị từ chối khi còn `must_fixes`, vòng 2 đạt `>= 8.0` và rỗng `must_fixes` chuyển sang `CritiquePhase::Shipped`, và vòng 3 điểm `1.0` không thể ghi đè trạng thái `Shipped`.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Sửa trực tiếp `tokens.bindings.get_mut("--fg-2")` và `tokens.bindings.get_mut("--meta")` trước khi gọi `detect_var_cycles()`. Với `sample_product_scene()`, con ở chỉ số `[1]` và `[2]` không bị chỉnh sửa khi vá `"hero-title"`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_opendesign_tokens_zipper_and_critique_jury() -> Result<(), Box<dyn std::error::Error>> {
    let mut tokens = TokenSet::from_seed("#1677ff", false);
    let ok_html = r#"<a style="color:var(--accent)">1</a><b style="color:var(--accent)">2</b>"#;
    assert!(tokens.validate(Some(ok_html)).ok);
    let bad_html = format!("{ok_html}<span style=\"color:var(--accent)\">3</span>");
    assert!(!tokens.validate(Some(&bad_html)).ok);

    tokens.bindings.get_mut("--fg-2").unwrap().1 = "var(--meta)".to_string();
    tokens.bindings.get_mut("--meta").unwrap().1 = "var(--fg-2)".to_string();
    assert!(!tokens.detect_var_cycles().is_empty());

    let scene = sample_product_scene();
    assert_eq!(
        NodeZipper::focus_path(Rc::clone(&scene), "path-2-0")?.to_root(),
        scene
    );
    let patched = apply_design_patch(
        &scene,
        &DesignPatch::SetText {
            id: "hero-title".to_string(),
            text: "Aurora Exercise 3".to_string(),
        },
    )?;
    assert!(Rc::ptr_eq(&scene.children()[1], &patched.children()[1]));

    let mut jury = CritiqueJuryState::new(8.0);
    jury = reduce_critique_round(
        jury,
        "ex3",
        1,
        BTreeMap::from([(PanelistRole::Critic, 8.5)]),
        vec!["need contrast fix".to_string()],
    );
    assert!(matches!(jury.phase, CritiquePhase::Rejected { .. }));
    jury = reduce_critique_round(
        jury,
        "ex3",
        2,
        BTreeMap::from([
            (PanelistRole::Critic, 8.6),
            (PanelistRole::A11y, 9.0),
        ]),
        Vec::new(),
    );
    let shipped_phase = jury.phase.clone();
    assert!(matches!(shipped_phase, CritiquePhase::Shipped { round: 2, .. }));

    let after_late = reduce_critique_round(
        jury,
        "ex3",
        3,
        BTreeMap::from([(PanelistRole::Critic, 1.0)]),
        vec!["late".to_string()],
    );
    assert_eq!(after_late.phase, shipped_phase);
    Ok(())
}
```

</details>

---

### Bài 4 — Oh-My-Pi: Hashline v2 `[path#4HEX]`, Phẫu thuật TTSR & Trộn 3 chiều CoW

Viết hàm `pub fn exercise_oh_my_pi_hashline_ttsr_and_cow_merge() -> Result<(), Box<dyn std::error::Error>>`:
1. Tạo VFS chứa `"app.txt" = "A\nB\nC\n"`, dựng `seen_tags` hợp lệ, dùng `parse_hashline_v2` và `apply_hashline_v2` với `CUT 2.=2 @r`, `PUT 1.=1` thành `"A1"`, và `PUT 3.=3 @r`; kiểm tra nội dung mới là `"A1\nB\n"` rồi chứng minh thẻ lỗi thời bị từ chối.
2. Cho `feed_ttsr_stream` quét mẫu `"#6366f1"` và gọi `ttsr_discard_rollback` trên danh sách gồm `User`, `Assistant` vi phạm (`tool_call_ids = ["c1"]`), `ToolResult { call_id: "c1" }`, và `User { queued_live: true }`; xác nhận cả hai tin nhắn `User` được bảo toàn và `ToolResult` mồ côi bị xóa.
3. Tạo hai `WorkspaceOverlay` sửa các dòng không chồng lấn trên cùng `"shared.txt"` và kiểm chứng `merge_workspace_overlays` trộn sạch giao hoán; sau đó cho cả hai cùng sửa dòng 2 để kiểm chứng `clean == false`.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Với chuỗi `"A\nB\nC\n"`, các khoảng `1.=1`, `2.=2`, `3.=3` lần lượt là `[0..1)`, `[1..2)` và `[2..3)` — hoàn toàn rời nhau nên vá bottom-up sẽ cắt dòng 2 (`B`) và chèn xuống dòng 3.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_oh_my_pi_hashline_ttsr_and_cow_merge() -> Result<(), Box<dyn std::error::Error>> {
    let vfs = BTreeMap::from([("app.txt".to_string(), "A\nB\nC\n".to_string())]);
    let tag = compute_file_tag(&vfs["app.txt"]);
    let seen = BTreeMap::from([("app.txt".to_string(), tag)]);
    let dsl = format!("[app.txt#{tag}]\nCUT 2.=2 @r\nPUT 1.=1\n+A1\nPUT 3.=3 @r");
    let patches = parse_hashline_v2(&dsl)?;
    let next = apply_hashline_v2(&vfs, &patches, &seen)?;
    assert_eq!(next["app.txt"], "A1\nB\n");

    assert!(apply_hashline_v2(&next, &patches, &seen).is_err());

    let rules = vec![TtsrRule {
        name: "no-indigo".to_string(),
        literal_pattern: "#6366f1".to_string(),
        reminder: "Use var(--accent)".to_string(),
        interrupt: true,
    }];
    let mut guard = TtsrGuardState::default();
    assert!(feed_ttsr_stream(&mut guard, &rules, "color:#6366f1").is_some());

    let transcript = vec![
        TtsrTranscriptMsg::User {
            id: "u1".to_string(),
            text: "Style hero".to_string(),
            queued_live: false,
        },
        TtsrTranscriptMsg::Assistant {
            id: "a1".to_string(),
            text: "color:#6366f1".to_string(),
            tool_call_ids: vec!["c1".to_string()],
            aborted_empty: false,
        },
        TtsrTranscriptMsg::ToolResult {
            call_id: "c1".to_string(),
            output: "wrote css".to_string(),
        },
        TtsrTranscriptMsg::User {
            id: "u2".to_string(),
            text: "Check contrast too".to_string(),
            queued_live: true,
        },
    ];
    let rolled = ttsr_discard_rollback(
        &transcript,
        1,
        TtsrTranscriptMsg::TtsrInjection {
            rules: vec!["no-indigo".to_string()],
            reminder: "Use var(--accent)".to_string(),
        },
    );
    assert_eq!(
        rolled
            .iter()
            .filter(|m| matches!(m, TtsrTranscriptMsg::User { .. }))
            .count(),
        2
    );
    assert!(!rolled.iter().any(|m| matches!(m, TtsrTranscriptMsg::ToolResult { .. })));

    let base = BTreeMap::from([("shared.txt".to_string(), "1\n2\n3\n".to_string())]);
    let mut w1 = WorkspaceOverlay::new(base.clone());
    w1.write("shared.txt", "1-a\n2\n3\n");
    let mut w2 = WorkspaceOverlay::new(base.clone());
    w2.write("shared.txt", "1\n2\n3-b\n");
    let m1 = merge_workspace_overlays(&base, &[w1.into_delta("w1"), w2.into_delta("w2")]);
    assert!(m1.clean);
    assert_eq!(m1.merged["shared.txt"], "1-a\n2\n3-b\n");

    let mut c1 = WorkspaceOverlay::new(base.clone());
    c1.write("shared.txt", "1\nX\n3\n");
    let mut c2 = WorkspaceOverlay::new(base.clone());
    c2.write("shared.txt", "1\nY\n3\n");
    let conflict = merge_workspace_overlays(&base, &[c1.into_delta("w1"), c2.into_delta("w2")]);
    assert!(!conflict.clean);
    Ok(())
}
```

</details>

---

### Bài 5 — Hợp nhất OpenSEO + Pi + OpenCode Rune: Zero-DOM, GEO `NullableSum`, JSONL v3, Kahn & `Attempt`

Viết hàm `pub fn exercise_openseo_pi_and_rune_end_to_end_gate() -> Result<(), Box<dyn std::error::Error>>`:
1. Phân tích một trang HTML chứa `<svg><title>Icon</title></svg><title>Aurora</title>` bằng `stream_analyze_html`, kiểm tra `title == "Aurora"`. Tính `compute_geo_share_of_voice` với `"Aurora"` (`Some(12)`), `"Zero"` (`Some(0)`), `"Ghost"` (`None`), xác nhận `denominator == 12` và `"Zero"` có `0.0%` còn `"Ghost"` là `(None, None)`.
2. Dựng `SessionTree` rẽ nhánh kèm `BranchSummary`, kiểm tra `common_ancestor` và khứ hồi `from_jsonl(&tree.to_jsonl())`, kèm `apply_term_ops(&prev, &diff_screen(&prev, &next, 0, false)) == next`.
3. Kiểm tra `kahn_topo_sort` bắt chu trình, `AttemptGuard` từ chối `Attempt(1)` sau khi phát `Attempt(2)`, và `step(StudioState::initial(100), StudioEvent::TickKernelAndRender { timestamp_ms: 200, viewport_top: 0 })` giữ ngân sách thẻ `check_card_budget(&st.launch_card, 150, 3)?`.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Để kiểm tra khứ hồi JSONL v3 của `SessionTree`, so sánh `decoded.entries() == tree.entries()` và `decoded.leaf() == tree.leaf()`. Dùng `diff_screen(&prev, &next, 0, false)` trên lát cắt `Vec<String>`.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_openseo_pi_and_rune_end_to_end_gate() -> Result<(), Box<dyn std::error::Error>> {
    let html = "<html><head><svg><title>Icon</title></svg><title>Aurora</title></head><body><h1>Aurora</h1></body></html>";
    let facts = stream_analyze_html("https://aurora.example/", html);
    assert_eq!(facts.title, "Aurora");

    let geo = compute_geo_share_of_voice(
        &[GeoBrandOutcome {
            platform: "perplexity".to_string(),
            brand_mentions: BTreeMap::from([
                ("Aurora".to_string(), Some(12)),
                ("Zero".to_string(), Some(0)),
            ]),
        }],
        "Aurora",
        &["Zero", "Ghost"],
    );
    assert_eq!(geo.denominator, 12);
    assert_eq!(geo.per_brand["Zero"], (Some(0), Some(0.0)));
    assert_eq!(geo.per_brand["Ghost"], (None, None));

    let tree = SessionTree::new("ex5")
        .append(EntryId("e1".to_string()), 1, SessionPayload::UserPrompt("start".to_string()))?
        .append(EntryId("e2".to_string()), 2, SessionPayload::AssistantNote("b1".to_string()))?
        .branch_with_summary(
            Some(&EntryId("e1".to_string())),
            EntryId("e3".to_string()),
            3,
            "branch".to_string(),
        )?;
    assert_eq!(
        tree.common_ancestor(&EntryId("e2".to_string()), &EntryId("e3".to_string())),
        Some(EntryId("e1".to_string()))
    );
    let decoded = SessionTree::from_jsonl(&tree.to_jsonl())?;
    assert_eq!(decoded.entries(), tree.entries());
    assert_eq!(decoded.leaf(), tree.leaf());

    let prev = vec!["L1".to_string(), "L2".to_string()];
    let next = vec!["L1-new".to_string(), "L2".to_string(), "L3".to_string()];
    let ops = diff_screen(&prev, &next, 0, false);
    assert_eq!(apply_term_ops(&prev, &ops), next);

    let cycle = vec![
        TopoNode { name: "a", after: vec!["b"] },
        TopoNode { name: "b", after: vec!["a"] },
    ];
    assert!(kahn_topo_sort(&cycle).is_err());

    let mut guard = AttemptGuard::default();
    let a1 = guard.issue();
    let a2 = guard.issue();
    assert!(!guard.accept_reply(a1));
    assert!(guard.accept_reply(a2));

    let (st, effs) = step(
        StudioState::initial(100),
        StudioEvent::TickKernelAndRender {
            timestamp_ms: 200,
            viewport_top: 0,
        },
    );
    assert!(check_card_budget(&st.launch_card, 150, 3).is_ok());
    assert!(effs.iter().any(|e| matches!(e, StudioEffect::LaunchCardRendered { .. })));
    Ok(())
}
```

</details>

---

## 11. Tóm tắt, Checklist hoàn thành & Khép lại Chủ đề 30

Chương 120 hoàn tất hành trình **Chủ đề 30** bằng việc chứng minh bảy kiến trúc công cụ AI thực chiến hoàn toàn có thể chung sống trong **một Lõi Thuần Hàm thuần `std` Rust 2024 duy nhất**:

- **An toàn trước & sau khi chạm tệp (`OpenCode` + `Oh-My-OpenCode`):** `PlanWork` Typestate khóa quy trình, `ModelGate` chặn thoát mô hình, `PromptAsyncGate` gộp bão yêu cầu, `Policy` Lattice (`Allow < Ask < Deny`) & `ReachableSet` chặn thao tác cấm từ biên, và `SnapshotStore` + `RevertSession` bảo đảm `clear(stage(vfs)) == vfs`.
- **Sáng tạo có kiểm soát (`OpenDesign` + `Oh-My-Pi`):** `TOKEN_SCHEMA` giữ `<= 2 --accent`, Huet `NodeZipper` sửa cây `Rc<DesignNode>` tại chỗ, Critique Jury chỉ ship khi `>= 8.0`, TTSR ngắt giữa luồng bảo toàn lượt `User`, `WorkspaceOverlay` trộn delta 3 chiều và Hashline v2 `[path#4HEX]` khóa chặt phiên bản trước khi ghi.
- **Kiểm định xuất xưởng & Giao diện phản ứng (`OpenSEO` + `Pi` + `OpenCode Rune`):** `stream_analyze_html` + `AuditReport` Monoid + `SiteGraph` + `NullableSum` bảo vệ cổng phát hành; `SessionTree` JSONL v3 lưu lịch sử nhánh bất biến; `StudioKernel` 4 pha Kahn, `AttemptGuard`, `fold_outline` và `diff_screen` đồng bộ hóa kết xuất cuối cùng.

### Checklist hoàn thành Chủ đề 30 (`ch113`–`ch120`)

- [x] Hoàn thiện 3/3 điểm kiểm tra tư duy chủ động, bảng đối chiếu liên ngôn ngữ, hộp đối mẫu *Effective Rust* (`❌` vs `✅`), bảng tra cứu `rustc` (`E0xxx`) và 5/5 bài tập biên dịch sạch.
- [x] `rustc --edition 2024 --test -D warnings` pass toàn bộ `50` unit tests và bản chạy nhị phân tất định không dùng `#![allow(dead_code)]`.
- [x] `python3 scripts/check-book-code.py --chapters 120` biên dịch sạch toàn bộ khối mã Rust và cả 5 lời giải trong `mod sol`.
- [x] `python3 scripts/check-katex.py --chapters 120` và `python3 scripts/check-docs.py` đạt `0` lỗi.
- [ ] `cargo fmt --manifest-path code/Cargo.toml --check`, `RUSTFLAGS="-D warnings" cargo clippy --manifest-path code/Cargo.toml -p ch120 --all-targets --locked -- -D warnings`, `cargo test --manifest-path code/Cargo.toml -p ch120 --locked` và `./scripts/build-book.sh` xanh khi chạy Wave Gate toàn workspace.

### Nguồn kiến trúc hợp nhất & đọc tiếp

- Hệ sinh thái 7 dự án tham chiếu của Chủ đề 30: `anomalyco/opencode` (`ch113`), `code-yeongyu/oh-my-openagent` (`ch114`), `anomalyco/opencode-rune` (`ch115`), `earendil-works/pi` (`ch116`), `can1357/oh-my-pi` (`ch117`), `every-app/open-seo` & `TahaHachana/OpenSEO` (`ch118`), và `nexu-io/open-design` (`ch119`).

Chương trước: [Chương 119 — Xây Dựng OpenDesign Từ Đầu](chuong_119.md) | Chương tiếp: [Chương 121 — Từ Một Lời Gọi LLM Đến Vòng Lặp Tác Tử & Sổ Đăng Ký Công Cụ Định Kiểu](chuong_121.md). Đọc tiếp toàn cảnh giáo trình tại [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Gary Bernhardt — *Functional Core, Imperative Shell* (SCNA, 2012) & Greg Young — *CQRS Documents and Event Sourcing*.
2. Gérard Huet — *The Zipper* (Journal of Functional Programming 7(5), 1997): duyệt và chỉnh sửa cấu trúc cây bất biến.
3. Các kho mã nguồn mở tham chiếu clean-room: `anomalyco/opencode` (MIT), `every-app/open-seo` (MIT), `nexu-io/open-design` (Apache-2.0).
