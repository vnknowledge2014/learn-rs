# Chương 119: Xây Dựng OpenDesign Từ Đầu — Hợp Đồng Design Token 4 Tầng, Đồ Thị Cảnh Auto-Layout, Huet Zipper & Hội Đồng Thẩm Định Critique Theater (Building OpenDesign from Scratch: Token Compiler, Scene-Graph Zipper, Critique Theater & CLI Adapters)

> **Phạm vi clean-room & truy xuất mã nguồn thật:** Toàn bộ crate `code/ch119` được xây dựng lại từ đầu bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `[dependencies]` trống hoàn toàn, không `unsafe`, không mạng, không trình duyệt thật, không mở socket hay ghi tệp thật). Mọi kiến trúc, công thức toán học và bất biến đều được chưng cất trực tiếp từ kho mã nguồn mở [`nexu-io/open-design`](https://github.com/nexu-io/open-design) tại commit xác minh `de4359c6ee6b4f36f9585b7d6c146e26ccb7f2bf` theo kiến trúc **Lõi Thuần Hàm / Vỏ Mệnh Lệnh (Functional Core / Imperative Shell)**.

---

## 1. Giới thiệu & Mục tiêu học tập

Nếu Chương 113–117 bóc tách cách các harness dòng lệnh (`OpenCode`, `Oh-My-OpenCode`, `Pi`, `Oh-My-Pi`) suy luận và sửa mã nguồn, và [Chương 118](chuong_118.md) giải bài toán kiểm toán SEO/GEO trên web, thì **OpenDesign** (`nexu-io/open-design`) đặt ra câu hỏi ở tầng sáng tạo thị giác: *Làm sao biến chính các tác tử lập trình CLI sẵn có thành một xưởng thiết kế cộng tác có kỷ luật thẩm mỹ, sửa trực tiếp trên cây cảnh không gọi AI thừa, kiểm soát chất lượng đa giám khảo và giữ an toàn giữa hàng chục runtime khác nhau?*

Điểm bất ngờ quan trọng khi đọc mã nguồn `nexu-io/open-design`: OpenDesign **không** viết lại một nhân đồ họa GPU như Figma từ con số không, và cũng **không** viết lại vòng lặp suy luận LLM mới. Thay vào đó, nó xây **bảy lớp đại số kiểm soát xung quanh tác tử CLI**:

1. **Hợp đồng Design Token 4 tầng (`TOKEN_SCHEMA`) & Bộ suy diễn bảng màu HSV Ant Design:** khóa chặt các biến `--bg`, `--fg`, `--accent` thành giao diện chuẩn hóa và sinh biến thể sáng/tối/nén từ một `SeedToken` duy nhất, không phụ thuộc LLM.
2. **Đồ thị cảnh bất biến (`Rc<DesignNode>`) & Catamorphism Auto-Layout 2 lượt:** cầu nối hai chiều giữa Figma Capture IR (`FRAME` / `TEXT` / `RECTANGLE`) và trang web sống, kèm bộ kiểm toán tương phản WCAG AA và quy tắc chống rác AI (*anti-AI-slop*).
3. **Huet Tree Zipper, Đại số bản vá `EditPatch` 9 biến thể & Lịch sử Undo/Redo bền vững:** sửa văn bản, liên kết, ảnh, token, kiểu dáng trực tiếp trong giao diện `Edit` hoàn toàn tất định (zero AI call) mà không làm hỏng cấu trúc lồng nhau.
4. **Bộ sinh mã HTML/CSS & Rào chắn sản phẩm bàn giao:** biên dịch cây cảnh sang HTML gắn chặt `var(--*)`, khóa đường dẫn qua `SafeRelPath` và quét cân bằng thẻ/ngoặc `DeliverableSyntax`.
5. **Bộ ghép Prompt Vị nhóm 8 tầng (`PromptComposer`) & Hợp đồng Host:** cưỡng chế thứ tự ưu tiên từ `USAGE` tới `ACTIVE_SKILL`, tách bản sao kỹ năng giải tham chiếu vào `.od-skills/` và giữ duy nhất một nguồn chân lý cho hợp đồng `data-od-deck-protocol="1"`.
6. **Hội đồng Thẩm định Critique Theater ("Design Jury") & Conformance Ratchet:** phân tích luồng thẻ XML từ hội đồng 5 vai trò, tách payload artifact ra ngoài dây SSE, cách ly các vòng bằng `BTreeMap` và đóng băng pha kết thúc dính.
7. **Đặc tả tác tử thuần dữ liệu (`RuntimeAgentSpec`) & Proxy `od mcp` an toàn retry:** điều khiển 27 CLI qua bảng dữ liệu thuần (bao gồm `opencode`, `pi --mode rpc`, `claude`) và chặn phát lại các thao tác ghi mơ hồ khi daemon khởi động lại.

### Tiên quyết & tham chiếu chéo

Chương này nối tiếp trực tiếp các nền tảng đã học trước đó trong giáo trình:
- **Lập trình hàm & Đại số kiểu dữ liệu** ([Chương 13–20](chuong_13.md) và [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md)): Vị nhóm (*Monoid*), Phép gấp cây (*Catamorphism*), Con trỏ cây hai chiều (*Huet Tree Zipper*), Kiểu bọc kiểm chứng (*Parse, Don't Validate*), và Chia sẻ cấu trúc qua `Rc`.
- **Kiến trúc harness & giao thức tác tử** ([Chương 86–91](chuong_86.md), [Chương 113](chuong_113.md), [Chương 116](chuong_116.md), [Chương 118](chuong_118.md)): tách Lõi Thuần Hàm khỏi Vỏ Mệnh Lệnh, luồng sự kiện JSONL/RPC của `OpenCode` và `Pi`, và hợp đồng MCP JSON-RPC.

### Mục tiêu học tập

Hoàn tất chương này và chạy xanh toàn bộ 46 bài kiểm thử của `code/ch119`, bạn có thể:

1. Cài đặt `TOKEN_SCHEMA` 4 tầng, bảng màu HSV Ant Design 10 bậc, DFS kiểm tra chu trình `var(--*)` và ngân sách `--accent`.
2. Viết catamorphism `fold_node` giải Auto-Layout 2 lượt, chuyển đổi tọa độ Figma IR, rút trích token và kiểm toán WCAG AA.
3. Vận hành Huet `NodeZipper`, thực thi 9 biến thể `EditPatch` kèm rào an toàn, `History` bất biến và đường gióng căn lề.
4. Bảo vệ đầu ra bằng `SafeRelPath`, `ArtifactManifest`, bộ quét `DeliverableSyntax` và `PromptComposer` vị nhóm giữ `DECK_HOST_CONTRACT`.
5. Xây parser Critique Theater cắt chunk bất kỳ, reducer cô lập vòng kèm pha dính và proxy `od mcp` an toàn retry.

---

## 2. Hình tượng hóa đời sống & Sơ đồ kiến trúc tổng thể

Hãy tưởng tượng **một xưởng in ấn và thiết kế tạp chí cao cấp có phòng duyệt bài riêng**:

1. **Phòng pha mực theo công thức toán học (Token Compiler):** Thay vì để họa sĩ tự pha màu cảm tính mỗi trang một phách, xưởng chỉ chốt một bảng công thức gốc (`SeedToken`): từ một giọt màu xanh chủ đạo, máy pha tự động suy ra 10 sắc độ sáng/tối chuẩn mực, kiểm tra không có ống dẫn mực nào nối vòng tròn vào chính mình (`var(--a)` trỏ `var(--b)` rồi trỏ ngược `--a`), và quy định nghiêm ngặt màu nhấn đắt tiền `--accent` chỉ được chấm tối đa 2 chỗ trên một trang.
2. **Bản vẽ lắp ráp hai lượt & Kính lúp đo tương phản (`DesignNode` + WCAG):** Trước khi in, người thợ đo kích thước từng dòng chữ, từng khung ảnh từ trong ra ngoài (lượt 1), rồi mới đặt từng hộp vào đúng tọa độ trên trang giấy (lượt 2). Kính lúp WCAG đo độ chênh sáng chữ-nền để chữ nhạt không tàng hình, và gạch đỏ ngay mọi câu chữ giữ chỗ kiểu `lorem ipsum` hay sắc tím AI đại trà `#6366f1`.
3. **Bàn chỉnh sửa bằng kẹp Huet Zipper (`Edit` Mode):** Khi khách hàng chỉ vào dòng tiêu đề để sửa một chữ hoặc kéo nút bấm sang phải 16px, thợ không gọi cả đội thiết kế vẽ lại từ đầu. Họ dùng chiếc kẹp Zipper đi dọc theo chỉ mục `path-0-1-2`, thay đúng mảnh tiêu đề mới trong khi giữ nguyên con trỏ tới mọi cột ảnh không chạm tới, rồi cất ảnh chụp trang cũ vào ngăn kéo `past` để bấm Hoàn tác / Làm lại tức thì.
4. **Hội đồng Thẩm định 5 ghế (`Critique Theater`) & Thư ký ghi sổ MCP:** Trước khi xuất bản, 5 giám khảo (`designer`, `critic`, `brand`, `a11y`, `copy`) chấm điểm qua nhiều vòng. Bản thảo cồng kềnh được cất thẳng vào kho lưu trữ, chỉ gắn một phiếu tham chiếu nhỏ `ArtifactRef` lên bảng tin chung. Còn cô thư ký MCP ở quầy giao dịch biết phân biệt rõ: nếu máy chủ vừa khởi động lại trong lúc *xem hồ sơ* (`SafeRead`), cô lịch sự hỏi lại lần nữa; nhưng nếu máy chủ sập giữa lúc *tạo dự án mới* (`MutatingWrite`), cô tuyệt đối **không** bấm nút tạo lại kẻo đẻ ra hai dự án trùng nhau.

```text
  [ Vỏ Mệnh Lệnh Tất Định: MockCliStream · MockDaemonTransport · InMemoryFiles ]
                 │ XML Chunks / EditPatch / McpToolName       ▲ Html / Prompt / McpOutcome
                 ▼                                            │
  ┌────────────────────────────────────────────────────────────────────────────────────────┐
  │                 LÕI THUẦN HÀM OPENDESIGN (Pure std Rust 2024, Zero I/O)                │
  │                                                                                        │
  │  Step 1 Token Compiler : TOKEN_SCHEMA (4 layers) + Ant HSV 10-step + var() DFS lint    │
  │  Step 2 Scene Graph    : Rc<DesignNode> ─▶ 2-Pass Auto-Layout ─▶ Figma IR + WCAG/Craft │
  │  Step 3 Huet Zipper    : NodeZipper (path-0-1-2) + 9-variant EditPatch + History<T>    │
  │  Step 4 Codegen Guard  : emit_semantic_html + SafeRelPath + DeliverableSyntax          │
  │  Step 5 Prompt Monoid  : 8-layer PromptComposer + deref .od-skills + Deck Protocol     │
  │  Step 6 Critique Jury  : CritiqueStreamParser ─▶ reduce_critique ─▶ Ratchet M0..M3     │
  │  Step 7 Adapters & MCP : RuntimeAgentSpec (OpenCode/Pi/Claude/ACP) + SafeRead Retry    │
  └────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Bóc tách mã nguồn thật `nexu-io/open-design` & Bản chất Lập trình hàm

Bảng dưới đây đối chiếu trực tiếp các mô-đun cốt lõi trong [`nexu-io/open-design`](https://github.com/nexu-io/open-design) (`de4359c6ee6b4f36f9585b7d6c146e26ccb7f2bf`) với cấu trúc đại số thuần hàm trong `code/ch119/src/main.rs`:

| Tệp nguồn thật trong `open-design` | Biểu tượng & cơ chế gốc | Bản chất Lập trình hàm | Thành phần Rust 2024 trong `code/ch119` |
|---|---|---|---|
| `packages/contracts/src/design-systems/token-schema.ts`, `apps/daemon/src/design-systems/token-contract.ts` | `TOKEN_SCHEMA`, `BRAND_EXTENSIONS`, `buildDesignTokenContract`, `validateDesignTokenOutputs` | Đại số phân tầng `TokenLayer` + kiểm tra đồ thị tham chiếu DFS + bộ đếm ngân sách `--accent` | `TokenLayer`, `TOKEN_SCHEMA`, `BrandExtensionAllowlist`, `TokenSet::build_contract`, `TokenSet::validate`, `detect_var_cycles` |
| `apps/daemon/src/brands/engine/{palette,derive}.ts` | `generate()`, `darkColorMap`, `deriveTokens()`, `seedPrefersDark()` | Phép ánh xạ tất định không trạng thái `SeedToken -> ThemeAlgorithm -> DerivedTokens` | `Rgb`, `Hsv`, `generate_palette`, `SeedToken`, `ThemeAlgorithm`, `derive_tokens` |
| `figma-plugin/IR.md`, `apps/daemon/src/plugins/atoms/figma-extract.ts`, `craft/anti-ai-slop.md` | `FRAME`/`TEXT`/`RECTANGLE`, `liftTokens`, `AI_DEFAULT_INDIGO`, WCAG AA | Cây đệ quy `Rc<DesignNode>` + Phép gấp (`fold_node`) 2 lượt đo/đặt + trình kiểm toán thuần | `DesignNode`, `fold_node`, `solve_layout`, `abs_to_relative`, `emit_figma_ir_json`, `lift_tokens`, `lint_craft_and_wcag` |
| `apps/web/src/edit-mode/{types,source-patches,bridge}.ts` | `ManualEditPatch` 9 biến thể, `path-0-1-2`, `findSoleMeaningfulTextNode`, `ManualEditAlignmentGuide` | Huet Tree Zipper (`NodeZipper`) + `Rc` structural sharing + Lịch sử Undo/Redo bất biến | `FrameCrumb`, `NodeZipper`, `EditPatch`, `apply_patch`, `History<DesignDoc>`, `compute_alignment_guides` |
| `apps/daemon/src/artifacts/{manifest,deliverable-syntax}.ts` | `validateArtifactManifestInput`, `validateSupportingPath`, `checkDeliverableSyntax` | Kiểu bọc Parse-Don't-Validate `SafeRelPath` + trình quét cú pháp HTML/JS thuần | `SafeRelPath`, `ArtifactManifest`, `ArtifactLifecycle`, `emit_semantic_html`, `check_deliverable_syntax` |
| `docs/{prompt-composition,skills-protocol}.md`, `packages/contracts/src/prompts/deck-framework.ts` | 8 lớp prompt, `.od-skills/`, `DECK_SKELETON_HTML` (`data-od-deck-protocol="1"`) | Vị nhóm ưu tiên `PromptComposer` + nguồn chân lý đơn `DECK_HOST_CONTRACT` | `PromptLayer`, `PromptComposer`, `StrategyPath`, `DECK_HOST_CONTRACT`, `stage_dereferenced_skill_manifest` |
| `packages/contracts/src/critique.ts`, `apps/daemon/src/critique/{parsers/v1,scoreboard,ratchet}.ts`, `apps/web/src/components/Theater/state/reducer.ts` | `PanelEvent`, `parseV1`, `withRound`, `computeComposite`, `selectFallbackRound`, `evaluateRollout` | Máy trạng thái luồng streaming + Bộ giảm có pha kết thúc dính & `BTreeMap` theo vòng | `CritiqueStreamParser`, `PanelEvent`, `compute_composite`, `reduce_critique`, `select_fallback_round`, `evaluate_rollout` |
| `apps/daemon/src/runtimes/{types,defs/opencode,defs/pi}.ts`, `apps/daemon/src/mcp.ts` | `RuntimeAgentDef`, `SAFE_MCP_DAEMON_RETRY_CALLS`, `createMcpDaemonTarget` | Dữ liệu thuần thay kế thừa (`Data Spec`) + ranh giới kiểu tính lũy đẳng đọc/ghi | `RuntimeAgentSpec`, `default_runtime_specs`, `normalize_stream_line`, `McpToolMutability`, `McpDaemonProxy` |

> **Ghi chú đối chiếu phạm vi:** OpenDesign bản gốc còn giải mã nhị phân `.fig` (`fig-kiwi` ZIP + zstd) và chạy trình duyệt Chromium/Electron thật. Để tuân thủ ranh giới clean-room thuần `std` 100%, `code/ch119` tập trung vào biểu diễn trung gian JSON `Figma Capture IR`, bộ giải Auto-Layout thuần, trình vá Zipper, bộ ghép prompt, bộ giảm Critique Theater và tầng proxy MCP bất biến.

---

## 4. Mô hình dữ liệu & Bất biến trước thuật toán

Trong Rust 2024, mọi lỗi khó gỡ ở hệ thống thiết kế AI (chèn sai đường dẫn `../`, sửa văn bản đè mất thẻ con `<strong>`, sự kiện vòng cũ đè vòng mới, hoặc retry tạo trùng dự án khi daemon restart) đều có thể biến thành **trạng thái bất hợp lệ không biểu diễn được** nhờ Newtype, ADT đóng kín và Vị nhóm.

### 4.1 Kiểu bọc an toàn & Đại số tổng (`enum`) đóng kín

- **`SafeRelPath(String)`:** Kiểu bọc *Parse, Don't Validate*. Chỉ khởi tạo thành công qua `SafeRelPath::parse`, từ chối ngay từ biên nếu chuỗi rỗng, quá 260 ký tự, chứa null byte `\0`, bắt đầu bằng `/`, mang ổ đĩa Windows (`C:`), hoặc có đoạn `.` / `..`.
- **`Rc<DesignNode>`:** Cây bất biến với 3 biến thể (`Frame`, `Text`, `Rectangle`). Mọi thay đổi trên một nút lá qua `NodeZipper` chỉ cấp phát lại dọc đường đi từ nút đó về gốc (`O(depth)`), còn toàn bộ các nhánh anh chị em không liên quan dùng chung con trỏ `Rc::clone`.
- **`EditPatch` (9 biến thể):** Khớp 1-1 với `ManualEditPatch` (`SetText`, `SetLink`, `SetImage`, `RemoveElement`, `SetToken`, `SetStyle`, `SetAttributes`, `SetOuterHtml`, `SetFullSource`), giúp mọi lịch sử Undo/Redo lưu được bằng dữ liệu thuần thay vì callback đóng.
- **`McpToolMutability` (`SafeRead` vs `MutatingWrite`):** Khóa chặt quyền retry tại kiểu dữ liệu thay vì rải câu lệnh `if tool == "..."` khắp hàm mạng.

### 4.2 Hai Vị nhóm (Monoids) nền tảng

1. **`PromptComposer`:** Phần tử đơn vị `PromptComposer::empty()`; phép hợp `combine` gộp theo `BTreeMap<PromptLayer, String>` sao cho thứ tự xuất ra luôn là `Usage -> DesignMd -> ImportGuidance -> TokensCss -> ComponentsManifest -> FilePullIndex -> CraftRules -> ActiveSkill` bất kể thứ tự chèn của người gọi.
2. **Ngăn xếp lịch sử bền vững `History<DesignDoc>`:** Ba ngăn bất biến `(past, present, future)` thỏa đẳng thức hoàn tác/làm lại và xóa sạch `future` khi người dùng rẽ nhánh chỉnh sửa mới từ trạng thái đã hoàn tác.

### 4.3 Bảy bất biến cốt lõi của OpenDesign

| # | Bất biến bắt buộc | Nơi cưỡng chế trong `code/ch119` |
|---|---|---|
| **I1** | Mọi `tokens.css` phải đủ 100% mục `TOKEN_SCHEMA`, tầng C nằm trong allowlist, không vòng lặp `var(--*)` và dùng `var(--accent)` `<= 2` lần | `TokenSet::validate` + `detect_var_cycles` + `lint_craft_and_wcag` |
| **I2** | Từ 1 `SeedToken` + `ThemeAlgorithm`, bảng màu 10 bậc và tọa độ Auto-Layout phải tất định tuyệt đối và chuyển đổi thuận-nghịch `abs <-> rel` không sai số | `generate_palette`, `derive_tokens`, `solve_layout`, `abs_to_relative` |
| **I3** | Định vị bất kỳ `path-0-1-2` bằng Huet Zipper rồi đóng về gốc giữ nguyên cây (`to_root(focus_path(doc, path)) == doc`); cấm xóa gốc, cấm xóa con cuối, cấm ghi đè `data-od-*` | `NodeZipper::focus_path`, `apply_patch`, `remove_focus` |
| **I4** | Đường dẫn artifact/kỹ năng không được thoát khỏi gốc dự án; thẻ HTML và ngoặc/chuỗi JS trong `<script>` phải cân bằng trước khi phát hành | `SafeRelPath::parse`, `ArtifactManifest::validate`, `check_deliverable_syntax` |
| **I5** | Mọi đường dẫn ghép prompt (`Legacy*`, `ApiByok`, `OdNextStrategy`) khi chạy chế độ `Deck` đều phải mang hợp đồng `data-od-deck-protocol="1"` từ nguồn duy nhất | `DECK_HOST_CONTRACT` + `compose_system_prompt` |
| **I6** | Trong Critique Theater, pha kết thúc (`Shipped`, `Degraded`, `Interrupted`, `Failed`) có tính dính; sự kiện vòng 1 đến trễ không làm hỏng xô vòng 2 | `reduce_critique` + `BTreeMap<u32, RoundBucket>` + `CritiqueStreamParser` |
| **I7** | Proxy `od mcp` chỉ được tự thử lại `SafeRead` khi daemon restart; tuyệt đối **không** phát lại `MutatingWrite` mà trả `AmbiguousWrite` | `McpDaemonProxy::call_tool` + `McpToolName::mutability` |

---

## 5. Xây dựng từng bước từ số không (Step 1 → Step 7)

### Step 1: Hợp đồng `TOKEN_SCHEMA` 4 tầng & Thuật toán HSV 10 bậc Ant Design

Thay vì liệt kê màu cứng cho từng chế độ sáng/tối, OpenDesign giữ một danh sách chuẩn hóa `TOKEN_SCHEMA` (56 mục phủ đủ Surface, Foreground, Border, Accent, Semantic, Typography, Spacing, Radius, Elevation, Focus, Motion, Layout) phân chia vào 4 lớp (`A1-identity`, `A1-structure`, `A2`, `B-slot`), cộng lớp `C-extension` giới hạn qua `BrandExtensionAllowlist`.

Trái tim toán học của Brand Engine là hàm `generate_palette` chuyển hex `#rrggbb` sang hệ màu HSV, dịch sắc độ (`get_ant_hue` xoay ngược chiều giữa vùng mát `60..=240` độ và vùng ấm), giảm/tăng bão hòa (`get_ant_saturation`), điều chỉnh độ sáng (`get_ant_value`) để sinh **5 bậc sáng hơn, chính màu gốc ở chỉ số 5, và 4 bậc tối hơn**. Ở chế độ `ThemeAlgorithm::Dark`, 10 bậc sáng được trộn alpha (`Rgb::mix`) lên nền tối (`#141414`) theo công thức `DARK_COLOR_MAP`. Thuật toán này cho ra chính xác từng ký tự hex của Ant Design Blue `#1677FF`:

```text
  Light: [#e6f4ff, #bae0ff, #91caff, #69b1ff, #4096ff, #1677ff, #0958d9, #003eb3, #002c8c, #001d66]
  Dark : [#121e32, #152d4f, #213b5b, #284f7e, #3169ad, #3983dc, #61a1e8, #8bc1f3, #b5daf8, #e2f0fa]
```

Để minh họa cơ chế khóa đồ thị `var(--*)`, bộ kiểm tra `detect_var_cycles` chạy DFS 3 màu (`White`, `Gray`, `Black`) trên mọi cạnh `var(--*)`, bắt gọn các vòng lặp tự tham chiếu như `--fg-2 -> --meta -> --fg-2`. Khi tiếp nhận token từ một website bất kỳ qua `TokenSet::build_contract`, bộ biên dịch đối chiếu theo 4 cấp độ (`Exact` `High` → khớp vai trò `ROLE_HINTS` `Medium` → alias tầng B → fallback tầng A2/bảo thủ) và chấm điểm chất lượng tổng hợp theo công thức `((a1_cov * 0.7 + non_fb * 0.2 + non_alias * 0.1) * 100.0).round()` để phân hạng từ `NeedsRebuild` tới `Excellent`. Còn trong `derive_tokens`, hàm `seed_prefers_dark` kiểm tra điều kiện kép trên `quick_luminance` (`bg <= 0.3` và `fg >= 0.6`) để tự chuyển sang bảng màu tối ngay cả khi người dùng gọi `default_theme_algorithm`. Đoạn mã tối giản dưới đây cho thấy phép kiểm tra chu trình bằng Rust 2024 thuần:

```rust
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Unvisited,
    Visiting,
    Visited,
}

pub fn has_token_cycle(edges: &BTreeMap<&str, &str>) -> bool {
    fn dfs<'a>(
        node: &'a str,
        edges: &BTreeMap<&'a str, &'a str>,
        state: &mut BTreeMap<&'a str, VisitState>,
    ) -> bool {
        state.insert(node, VisitState::Visiting);
        if let Some(&next) = edges.get(node) {
            match state.get(next).copied() {
                Some(VisitState::Visiting) => return true,
                Some(VisitState::Unvisited) => {
                    if dfs(next, edges, state) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        state.insert(node, VisitState::Visited);
        false
    }

    let mut state: BTreeMap<&str, VisitState> =
        edges.keys().map(|&k| (k, VisitState::Unvisited)).collect();
    edges
        .keys()
        .any(|&k| state[k] == VisitState::Unvisited && dfs(k, edges, &mut state))
}
```

### Step 2: Cây cảnh bất biến `Rc<DesignNode>` & Catamorphism Auto-Layout 2 lượt

Cấu trúc `DesignNode` phản ánh trực tiếp đặc tả `figma-plugin/IR.md` với đúng 3 biến thể (`Frame`, `Text`, `Rectangle`). Hàm gấp tổng quát `fold_node` định nghĩa chuẩn mẫu **Catamorphism** trên cây `Rc`: mọi nút con được gấp trước thành `Vec<R>`, sau đó hàm đại số `algebra(&DesignNode, Vec<R>) -> R` tổng hợp kết quả tại nút cha.

Trên nền `fold_node`, bộ giải Auto-Layout chạy **2 lượt thuần túy**:
1. **Lượt 1 (Bottom-Up Catamorphism `measure_subtree`):** tính kích thước nội tại (`IntrinsicSize`) của từng văn bản/hình chữ nhật rồi gộp dọc hoặc ngang theo `FlexDirection`, `gap`, `padding` và `min_width`/`min_height`.
2. **Lượt 2 (Top-Down `allocate_layout`):** xuất phát từ `(origin_x, origin_y)`, phân bổ `abs_rect` (tọa độ tuyệt đối theo trang tài liệu dùng cho Figma Capture IR v1) và `rel_rect` (tọa độ tương đối theo nút cha dùng cho `figma.createFrame()`) thông qua `abs_to_relative`.

Ngoài bố cục, một lượt `fold_node` khác thực hiện `lift_tokens` gom toàn bộ màu, họ font, cỡ chữ, bo góc và bóng đổ vào các `BTreeSet` tất định; đồng thời `lint_craft_and_wcag` giải chuỗi `var(--*)` về màu thực để tính độ chói tuyến tính sRGB WCAG 2.1 (yêu cầu `>= 4.5:1` cho chữ thường và `>= 3.0:1` cho chữ lớn `>= 18px`) và bắt các dấu hiệu AI-slop (`#6366f1`, emoji icon, `lorem ipsum`, dùng `var(--accent)` quá 2 lần). Chẳng hạn trên `sample_landing_scene()`, cặp `#ffffff` (`--accent-on`) trên nền `#1677ff` (`--accent`) có độ tương phản đo được là `4.10:1` — trượt chuẩn `4.5:1` nếu để cỡ chữ `16px`, nhưng vượt qua chuẩn `3.0:1` nhờ nút `hero-cta` đặt `font_size = 18.0`. Tương tự, khi giải `solve_layout(&scene, 100.0, 50.0)`, nút gốc `hero-root` (`padding = 32`) đặt con đầu tiên `hero-eyebrow` tại `abs = (132, 82)` và `rel = (32, 32)`, bảo toàn tròn trịa phép nghịch đảo `relative_to_abs(parent.abs_rect, child.rel_rect) == child.abs_rect`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba tình huống trong bộ biên dịch Token (Step 1) và phép gấp Scene Graph (Step 2):
1. Khi gọi `derive_tokens(&SeedToken::default_light("default"), ThemeAlgorithm::Compact)` so với `ThemeAlgorithm::Default`, tại sao bảng màu `primary` giống hệt nhau còn `spacing_scale` thu gọn từ `[4, 8, 12, 16, 20, 24, 32, 48]` thành `[4, 8, 8, 12, 16, 16, 24, 32]` và `control_height` giảm xuống `28`? Trong trường hợp nào `default_theme_algorithm` tự chọn `ThemeAlgorithm::Dark`?
2. Nếu một `TokenSet` của thương hiệu `"default"` có `--fg-2` trỏ tới `var(--meta)`, `--meta` trỏ ngược về `var(--fg-2)`, đồng thời chèn thêm `--rogue-token` ở tầng `TokenLayer::CExtension`, và đoạn HTML đính kèm dùng `var(--accent)` đúng 3 lần, hàm `validate` xếp từng phát hiện vào `errors` hay `warnings`? Tại sao thuật toán DFS 3 màu phát hiện chu trình mà không lặp vô hạn?
3. Trong `solve_layout`, vì sao không thể gộp việc tính `abs_rect` vào chung một lượt duyệt duy nhất từ trên xuống? Và vì sao nút `hero-cta` chữ trắng `#ffffff` trên nền `#1677ff` (`4.10:1`) lại vượt qua `lint_craft_and_wcag` trong `sample_landing_scene()` nhưng rớt nếu hạ `font_size` xuống `16.0`?

- **Phân tích**:
  1. `derive_tokens` chỉ đổi `state_alg` sang `Dark` khi `is_dark || seed_prefers_dark(seed)`; với `Compact`, bảng màu giữ nguyên thuật toán sáng của `Default` nên `primary` bằng nhau từng hex, trong khi nhánh `is_compact` hạ `step = size_step.saturating_sub(2).max(2)` (từ `4` xuống `2`), dùng mảng bù `[-1, 0, 0, 1, 2, 2, 4, 6]` nhân `size_unit = 4` ra `[4, 8, 8, 12, 16, 16, 24, 32]` và gán cứng `control_height = 28`. Hàm `default_theme_algorithm` chỉ trả `ThemeAlgorithm::Dark` khi `seed_prefers_dark` thỏa cả hai điều kiện: `bg_lum <= 0.3` VÀ `fg_lum >= 0.6`.
  2. Hai mục rơi vào **`errors`** (khiến `report.ok == false`) là chu trình `var(--fg-2) -> var(--meta) -> var(--fg-2)` và token tầng C `--rogue-token` không nằm trong `BrandExtensionAllowlist::opendesign_defaults()` cho `"default"`. Ngược lại, dùng `var(--accent)` 3 lần rơi vào **`warnings`** (`accent_usage_count == 3`, vượt ngưỡng `<= 2`). Thuật toán `detect_var_cycles` đánh dấu nút đang thăm là `Color::Gray`; hễ cạnh `var(--*)` gặp lại một nút `Gray` trên ngăn xếp hiện hành là kết luận ngay có chu trình và trả `Err(TokenError::CyclicReference(...))`, còn nhánh đã duyệt xong được đánh dấu `Color::Black` để không duyệt lại.
  3. Để đặt tọa độ `cx, cy` và áp dụng `AlignItems::Center` / `AlignItems::End` hoặc `Stretch` ở lượt trên xuống, cha bắt buộc phải biết trước `inner_w`, `inner_h` và kích thước nội tại của tất cả các con (nằm sâu nhiều tầng) — điều chỉ có được sau lượt gấp từ dưới lên `measure_subtree` (`fold_node`). Về WCAG 2.1, cặp `#ffffff` trên `#1677ff` cho tỷ lệ tương phản `4.10:1`: ở `font_size = 18.0`, ngưỡng AA cho chữ lớn là `3.0:1` (`4.10 >= 3.0` → đạt), còn ở `font_size = 16.0`, ngưỡng tăng lên `4.5:1` (`4.10 < 4.5` → báo lỗi `WCAG_AA_CONTRAST`).

</details>

### Step 3: Huet Tree Zipper, Đại số `EditPatch` 9 biến thể & Undo/Redo bền vững

Trong chế độ sửa trực quan (`Edit`), iframe chỉ là bề mặt chọn; host nắm cây sự thật. Để cập nhật một nút sâu trong cây bất biến `Rc<DesignNode>` mà không làm phình bộ nhớ hay mất ngữ cảnh cha mẹ, ta dùng **Huet Tree Zipper (`NodeZipper`)**:

```text
  FrameCrumb (Cha: id, layout, style, left_siblings, right_siblings)
                 │
                 ▼  (tái tạo O(depth) với Rc::clone cho nhánh anh em không đổi)
  NodeZipper { focus: Rc<DesignNode>, crumbs: Vec<FrameCrumb> }
```

`NodeZipper::focus_path` phân tích chuỗi `path-0-1-2` (hoặc `"root"`) đi xuống từng chỉ số con, và `to_root()` đóng lần lượt từng `FrameCrumb` lên tới gốc — thỏa mãn luật đẳng cấu tròn trịa `to_root(focus_path(doc, path)) == doc`.

Hàm `apply_patch(doc, patch)` đối chiếu vét cạn cả 9 biến thể của `EditPatch` (`SetText`, `SetLink`, `SetImage`, `RemoveElement`, `SetToken`, `SetStyle`, `SetAttributes`, `SetOuterHtml`, `SetFullSource`) và cưỡng chế các rào an toàn từ `source-patches.ts`:
- `SetText` trên một `Frame` nhiều thẻ con lồng nhau bị chặn bằng `PatchError::NestedMarkupClobber` (chỉ cho phép khi `find_sole_text_child_index` tìm ra đúng một lá `Text` duy nhất và không có con lồng thêm nhánh con).
- `RemoveElement` chặn xóa gốc (`CannotDeleteRoot` khi `crumbs.is_empty()`) và chặn xóa phần tử hiển thị cuối cùng của thân tài liệu (`CannotDeleteLastChild` khi cha là gốc mà cả `left_siblings` lẫn `right_siblings` đều rỗng).
- `SetAttributes` cấm ghi đè bất kỳ thuộc tính nào mang tiền tố `data-od-*` (`ReservedHostAttribute`), còn `StylePatch::transform` ghi gợi ý an toàn vào khóa `"data-transform-hint"` thay vì đè trực tiếp `data-od-id`.

Bên cạnh đó, `History<DesignDoc>` quản lý ba ngăn `past`, `present`, `future` (mọi lần `commit` mới sau khi `undo` đều xóa `future` cũ để giữ lịch sử nhất quán), và hai hàm thuần `compute_alignment_guides` / `compute_spacing_measurements` tính ngay tọa độ đường gióng snap và thước đo khoảng cách tới cha/anh em.

### Step 4: Codegen Catamorphism & Rào chắn `DeliverableSyntax`

Từ `DesignDoc`, hàm `emit_semantic_html` lại dùng `fold_node` để kết xuất HTML5 ngữ nghĩa (`<main>`, `<section>`, `<h1>`, `<a>`, `<img />`), tự động gắn `data-od-id` và xuất khối `:root { ... }` đầy đủ để mọi nút chỉ tham chiếu `var(--*)` thay vì chép hex rời. Mọi chuỗi văn bản và thuộc tính đều đi qua `escape_html` ngăn chèn thẻ `<script>` giả mạo.

Trước khi lưu hoặc phát hành artifact, gói đầu ra phải vượt qua hai cửa kiểm soát:
1. **`SafeRelPath` & `ArtifactManifest::validate`:** khóa chặt đường dẫn không chứa `../`, `\0`, ổ đĩa tuyệt đối; kiểm chứng `exports` không rỗng, `supporting_files <= 128`, và phân biệt artifact tĩnh (`Normal`) với artifact tự làm mới (`Live` yêu cầu `refresh_interval_secs >= 5` và `data_source` hợp lệ).
2. **`check_deliverable_syntax`:** tôn trọng ngân sách `max_files = 100`, `2 MiB/file`, `8 MiB` tổng; quét cú pháp HTML (chú thích không đóng, thẻ trống void tags, lệch cặp thẻ mở-đóng, thẻ `<script>`/`<style>` treo) và kiểm tra cân bằng dấu ngoặc `{}`, `()`, `[]` cùng chuỗi/comment JavaScript bên trong `<script>`.

### Step 5: Vị nhóm `PromptComposer` 8 tầng & Nguồn chân lý Hợp đồng Host

Một lỗi thực tế rất thấm thía trong `nexu-io/open-design` (được ghi lại trong `docs/prompt-composition.md` qua hai PR `#7568` và `#7651`) là tồn tại **nhiều đường dẫn ghép prompt song song** (`LegacyClassic`, `LegacySlim`, `ApiByok`, `OdNextStrategy`). Khi một tính năng như bộ slide deck cập nhật hợp đồng giao tiếp phía host trên nhánh Legacy mà quên nhánh OD Next, toàn bộ tác tử chạy nhánh mới đều đẻ ra slide mất thanh điều hướng.

`code/ch119` giải quyết triệt để vấn đề này bằng hai thiết kế:
- **`PromptComposer` (Vị nhóm 8 tầng):** khóa chặt thứ tự ghép bằng `BTreeMap<PromptLayer, String>` (`Usage -> DesignMd -> ImportGuidance -> TokensCss -> ComponentsManifest -> FilePullIndex -> CraftRules -> ActiveSkill`).
- **`DECK_HOST_CONTRACT` duy nhất:** mọi `StrategyPath` đều tiêu thụ cùng một hằng số `DECK_HOST_CONTRACT` khi `SkillMode::Deck` được kích hoạt, bảo đảm `data-od-deck-protocol="1"`, `od:deck-ready`, `od:slide-state`, `od:slide`, `id="deck-stage"`, `@media print` và `data-od-comment-id` luôn có mặt đồng nhất.
- **Độ ưu tiên & Stage giải tham chiếu:** `resolve_active_skill` ưu tiên kỹ năng do người dùng quản lý đè lên bản đóng gói sẵn cùng tên, và `stage_dereferenced_skill_manifest` tạo bản sao thực vào `.od-skills/<slug>-<hash8>/` (với `hash8` từ `fnv1a_64` tất định, không dùng symlink) qua `SafeRelPath` để tác tử không sửa nhầm thư viện gốc. Ngoài ra, `PromptComposer::combine` nối văn bản khác nhau trên cùng tầng bằng `\n` nhưng bỏ qua nếu nội dung tầng trùng y hệt, giữ vững cả hai luật Vị nhóm (`empty` là đơn vị trái/phải và `combine` có tính kết hợp).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Kiểm tra nhanh ba cơ chế trong Huet Zipper (Step 3), Bộ canh gác Deliverable (Step 4) và Prompt Monoid (Step 5):
1. Trong `sample_landing_scene()`, nút gốc `hero-root` có 3 con (`path-0`: `hero-eyebrow`, `path-1`: `hero-title`, `path-2`: `hero-actions`). Khi gọi `apply_patch` với `EditPatch::SetText` vào `"path-1"`, hàm tạo mới bao nhiêu nút `DesignNode`, tại sao `Rc::ptr_eq(&doc0.root.children()[2], &doc1.root.children()[2])` trả về `true`, và điều gì xảy ra với ngăn xếp `future` nếu gọi `history.undo()?.commit(doc_branch, ...)`?
2. Tại sao `EditPatch::SetText` trên `"hero-root"` trả `Err(PatchError::NestedMarkupClobber(_))` trong khi gọi lên một `Frame` chỉ chứa 1 lá `Text` duy nhất lại thành công? Và vì sao `check_deliverable_syntax` trên chuỗi `"<div><script>function f(){return 1;</script></body></html>"` bắt được cả `JS_UNBALANCED_DELIMITER` lẫn `HTML_MISMATCHED_TAG`?
3. Nếu một chiến lược mới (`StrategyPath::OdNextStrategy`) ghép tầng theo thứ tự ngược (`ActiveSkill` trước `Usage`) vào `PromptComposer`, kết quả `render()` có đổi thứ tự thẻ `<od-section>` không? Và tại sao `stage_dereferenced_skill_manifest` luôn kiểm tra từng đường dẫn qua `SafeRelPath::parse` trước khi định dạng đường dẫn `.od-skills/<slug>-<hash8>/...`?

- **Phân tích**:
  1. `NodeZipper::focus_path(scene, "path-1")` đi xuống 1 nấc tạo 1 `FrameCrumb`; khi `replace_focus(updated).to_root()` đóng ngược lên, hệ thống chỉ cấp phát 2 `Rc::new(...)` mới (`hero-title` mới và `hero-root` mới) ở chi phí `O(depth)`, còn các nhánh anh chị em không chạm tới (`path-0` và `path-2`) được chia sẻ con trỏ `Rc::clone` nên `Rc::ptr_eq` trả `true`. Trong `History<DesignDoc>`, `commit` luôn gọi `self.future.clear()` để xóa nhánh tương lai cũ sau khi rẽ nhánh mới từ trạng thái đã hoàn tác (`can_redo() == false`).
  2. `find_sole_text_child_index` chỉ trả `Some(idx)` khi khung có đúng 1 nút `Text` và không chứa nhánh con đa tầng; với `"hero-root"` (có 2 `Text` + 1 `Frame`), hàm trả `None` để chặn `SetText` làm bẹp cấu trúc cây. Trong `check_deliverable_syntax`, `check_html_syntax` tách phần ruột `<script>...</script>` giao cho `check_js_balance` — hàm này thấy dấu `{` chưa đóng trên stack nên báo `JS_UNBALANCED_DELIMITER` — rồi `check_html_syntax` tiếp tục đọc tới `</body>` khi trên stack vẫn còn `<div>` chưa đóng nên báo tiếp `HTML_MISMATCHED_TAG`.
  3. Thứ tự không bao giờ đổi vì `PromptComposer` lưu các tầng trong `BTreeMap<PromptLayer, String>` có khóa `enum PromptLayer` với thứ tự từ `Usage = 1` đến `ActiveSkill = 8`. Còn `stage_dereferenced_skill_manifest` chạy `SafeRelPath::parse` cho cả `SKILL.md` lẫn mọi tệp trong `skill.files` để chặn đường dẫn độc hại (như `../outside.txt` hay `\0`) thoát ra ngoài thư mục `.od-skills/<slug>-<hash8>/`, đồng thời mọi `StrategyPath` đều chèn chung `DECK_HOST_CONTRACT.render_directive()` khi `SkillMode::Deck` bật.

</details>

### Step 6: Critique Theater Streaming Parser, Reducer & Conformance Ratchet

```text
  Chunks stdout ──▶ CritiqueStreamParser ──▶ PanelEvent (11 variants, chỉ giữ ArtifactRef nhẹ)
                         │                                │
                    [on_artifact]                         ▼
                  ExtractedArtifact             reduce_critique(state, action)
                                                  ├─ BTreeMap<u32, RoundBucket> (cô lập vòng)
                                                  └─ Pha kết thúc dính (Shipped/Degraded/...)
```

Bộ phân tích `CritiqueStreamParser` chịu được việc cắt gói dữ liệu tại bất kỳ ranh giới byte nào, nhận diện các thẻ `<CRITIQUE_RUN>`, `<ROUND>`, `<PANELIST>`, `<DIM>`, `<MUST_FIX>`, `<ROUND_END>`, `<SHIP>`, đồng thời xử lý khối `<![CDATA[...]]>` để mã HTML/JS chứa chữ `</SHIP>` bên trong không làm cắt cụt luồng sớm. Các bất biến giao thức được cưỡng chế chặt:
- Khối vượt quá `max_block_bytes` trả `DegradedReason::OversizeBlock`.
- Vòng 1 đóng mà thiếu `<ARTIFACT>` từ `designer`, hoặc `<SHIP>` thiếu `<ARTIFACT>`, trả `DegradedReason::MissingArtifact`.
- Điểm ngoài `[0, scale]` được kẹp lại kèm `ParserWarningKind::ScoreClamped`; `<SHIP>` lặp trả `ParserWarningKind::DuplicateShip` mà không phát hành lần hai.

Điểm tổng hợp dùng công thức `compute_composite` với trọng số v1 cố định (`designer: 0.0`, `critic: 0.4`, `brand: 0.2`, `a11y: 0.2`, `copy: 0.2`) và tự phân bổ lại tỷ lệ chuẩn hóa `weights.weight_of(r) / total_weight` cho các giám khảo có mặt. Hàm `decide_round` chỉ chốt `RoundDecision::Ship` khi đồng thời thỏa `composite >= threshold - 1e-9` VÀ `must_fix == 0`; còn nếu hết vòng hoặc bị gián đoạn, `select_fallback_round` với chính sách `ShipBest` chọn vòng có điểm cao nhất và tự động phá hòa theo vòng sau (`bucket.round > b.round`). Bộ giảm `reduce_critique` lưu dữ liệu từng vòng theo khóa `BTreeMap<u32, RoundBucket>` nên sự kiện trễ của vòng 1 không bao giờ ghi đè sang vòng 2, đồng thời khóa dính mọi pha kết thúc. Cuối cùng, `evaluate_rollout` tính trung bình có trọng số theo `total_runs` qua cửa sổ trượt ngày để quyết định giữ (`Hold`), thăng hạng (`Promote` `M0 -> M1 -> M2 -> M3` khi đủ ngày đạt `>= 90%` shipped và `>= 95%` clean parse), hoặc hạ cấp (`Demote` ngay khi bất kỳ ngày nào trong cửa sổ tụt dưới sàn `demote_floor = shipped_threshold * 0.5`).

### Step 7: Đặc tả `RuntimeAgentSpec` & Proxy `od mcp` phân biệt Đọc/Ghi

OpenDesign kết nối 27 CLI khác nhau không phải bằng 27 lớp kế thừa lồng ghép, mà bằng **bảng dữ liệu thuần `RuntimeAgentSpec`** (mô hình *Data Spec, Not a Class*). Mỗi mục chỉ khai báo `bin`, `stream_format`, `prompt_delivery`, các cờ cấu hình (`model_flag`, `reasoning_flag`, `resume_flag`, `cwd_flag`) và một hàm thuần `build_args(&self, &RuntimeContext) -> Vec<String>`. Toàn bộ 5 định dạng luồng (`OpenCodeJsonEvents`, `PiRpc`, `ClaudeStreamJson`, `AcpJsonRpc`, `Plain`) sau đó được `normalize_stream_line` quy về chung một kiểu tổng `NormalizedAgentEvent`.

Ở lớp `od mcp`, `McpDaemonProxy::call_tool` tách rạch ròi `McpToolMutability::SafeRead` (10 công cụ chỉ đọc như `get_file`, `get_project`, `list_skills`, `search_files`) khỏi `McpToolMutability::MutatingWrite` (7 công cụ ghi như `create_project`, `write_file`, `create_artifact`, `start_run`). Nếu lần gọi đầu gặp `DaemonTransportError::Unreachable`:
- Với `SafeRead`: proxy gọi `refresh_url()` sang cổng daemon mới và **tự động thử lại** đúng một lần (`retried: true`).
- Với `MutatingWrite`: nếu `recovered_url != first_url` (daemon vừa khởi động lại trong lúc ghi), proxy **tuyệt đối không phát lại** vì lệnh ghi cũ có thể đã kịp commit trước khi cổng đóng, mà trả về `McpCallOutcome::AmbiguousWrite` để người dùng/tác tử kiểm tra trạng thái trước khi hành động tiếp; còn nếu `recovered_url == first_url` (không tìm thấy daemon mới), proxy trả `McpCallOutcome::Unreachable`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng ba tình huống trong Critique Theater (Step 6) và Proxy `od mcp` (Step 7):
1. Một luồng XML được truyền vào `CritiqueStreamParser` theo từng mảnh `17` byte chứa `<SHIP ...><ARTIFACT mime="text/html"><![CDATA[<div></SHIP></div>]]></ARTIFACT><SUMMARY>OK</SUMMARY></SHIP>`. Tại sao `</SHIP>` nằm bên trong `CDATA` không làm parser cắt nhầm khối `<SHIP>`? Ngoài ra, điều gì phân biệt việc gặp một vai trò lạ `role="mystic"` với việc vòng 1 đóng mà thiếu `<ARTIFACT>` từ `designer`?
2. Trong `reduce_critique`, sau khi vòng 2 mở (`PanelistOpen { round: 2, .. }`), một sự kiện trễ `PanelistClose { round: 1, role: Brand, score: 7.5 }` tới sau; tiếp đó sau khi đã `Ship`, một sự kiện `Failed { cause: TotalTimeout }` cùng `run_id` tới muộn. Trạng thái `rounds` và `phase` thay đổi ra sao? Trong `evaluate_rollout`, nếu `shipped_threshold = 0.90` mà ngày `d1` có `shipped_rate = 0.20` khi đang ở `RolloutPhase::M0` so với `RolloutPhase::M2`, quyết định trả về khác nhau thế nào?
3. Với `MockDaemonTransport("http://127.0.0.1:4100", "http://127.0.0.1:4101", true)`: tại sao `McpDaemonProxy::call_tool(..., McpToolName::GetFile, "{}")` ghi nhận `invocations == 2` và `retried == true`, còn `McpToolName::CreateProject` ghi nhận `invocations == 1`, `committed_writes.len() == 1` và trả `AmbiguousWrite`? Nếu `restarted_url` vẫn là `"http://127.0.0.1:4100"` thì kết quả của `WriteFile` là gì?

- **Phân tích**:
  1. `CritiqueStreamParser` tìm thẻ đóng `</SHIP>` bằng hàm `index_of_outside_cdata`, vốn nhảy qua trọn khối `<![CDATA[...]]>` trước khi so khớp chuỗi đích `</SHIP>`, đồng thời `extract_tag_body` bóc bỏ lớp bọc `CDATA` để thu về đúng `"<div></SHIP></div>"`. Khi gặp `role="mystic"`, parser phát cảnh báo phi phá hủy `PanelEvent::ParserWarning { kind: UnknownRole, .. }` và bỏ qua khối đó mà vẫn cho luồng chạy tiếp; ngược lại, vòng 1 đóng khi `designer_artifact_in_r1 == false` vi phạm bất biến bắt buộc nên trả lỗi `Err(CritiqueParseError { reason: DegradedReason::MissingArtifact, .. })`.
  2. Vì `reduce_critique` tra cứu trực tiếp `state.rounds.entry(round)` trên `BTreeMap<u32, RoundBucket>`, sự kiện trễ vòng 1 chỉ ghi vào `rounds[&1]` và giữ nguyên vẹn `rounds[&2]`. Khi đã vào pha kết thúc dính (`Shipped`), dòng kiểm tra `!matches!(state.phase, CritiquePhase::Running { .. })` chặn `Failed` nên `phase` vẫn là `Shipped` (chỉ `ParserWarning` còn được ghi nhận). Ở `evaluate_rollout`, `ship_rate = 0.20 < 0.45` (`demote_floor`): ở `M2` hàm trả `RatchetDecision::Demote { from: M2, to: M1, .. }`, còn ở `M0` (`prev() == None`) hàm trả `Hold` vì đã ở sàn thấp nhất.
  3. `GetFile` thuộc `McpToolMutability::SafeRead`, nên sau lỗi `Unreachable` ở cổng `:4100` và `refresh_url()` sang `:4101`, proxy được phép gọi `invoke` lần hai và thành công (`retried: true`). Ngược lại, `CreateProject` thuộc `MutatingWrite`: `MockDaemonTransport` mô phỏng việc daemon cũ đã kịp ghi `committed_writes` trước khi sập; vì `recovered_url != first_url`, proxy dừng sau `invocations == 1` và trả `AmbiguousWrite` để tránh tạo 2 dự án trùng lặp. Nếu `recovered_url == first_url`, proxy kết luận daemon không đổi cổng hồi phục và trả `McpCallOutcome::Unreachable`.

</details>

### Cấu trúc Crate `code/ch119` & Kết quả chạy thực tế

| Phần trong `code/ch119/src/main.rs` | Thành phần chính |
|---|---|
| Bước 0 (Tiện ích tất định) | `escape_json`, `escape_html`, `fnv1a_64` |
| Bước 1 (Token 4 tầng & HSV) | `TokenLayer`, `TOKEN_SCHEMA` (56 mục), `BrandExtensionAllowlist`, `generate_palette`, `SeedToken`, `derive_tokens`, `TokenSet` (`validate`, `detect_var_cycles`, emitters) |
| Bước 2 (Scene Graph & WCAG) | `DesignNode`, `fold_node`, `solve_layout`, `abs_to_relative`, `relative_to_abs`, `emit_figma_ir_json`, `lift_tokens`, `lint_craft_and_wcag` |
| Bước 3 (Huet Zipper & History) | `FrameCrumb`, `NodeZipper`, `EditPatch` (9 biến thể), `apply_patch`, `History<DesignDoc>`, `compute_alignment_guides`, `compute_spacing_measurements` |
| Bước 4 (Codegen & Guard) | `SafeRelPath`, `ArtifactManifest`, `ArtifactLifecycle`, `emit_semantic_html`, `check_deliverable_syntax` |
| Bước 5 (Prompt Monoid) | `PromptLayer`, `PromptComposer`, `StrategyPath`, `DECK_HOST_CONTRACT`, `resolve_active_skill`, `stage_dereferenced_skill_manifest`, `compose_system_prompt` |
| Bước 6 (Critique Theater) | `CritiqueStreamParser`, `PanelEvent`, `compute_composite`, `decide_round`, `reduce_critique`, `select_fallback_round`, `evaluate_rollout` |
| Bước 7 (Adapters & MCP) | `RuntimeAgentSpec`, `default_runtime_specs`, `normalize_stream_line`, `McpToolName`, `McpDaemonProxy`, `MockDaemonTransport` |
| `main` & Kiểm thử | Minh họa đầu-cuối 7 bước và 46 unit tests trong `mod tests` |

Chạy trực tiếp toàn bộ pipeline bằng Rust 2024:

```bash
cargo run --manifest-path code/Cargo.toml -p ch119 --locked
```

Output thực tế quan sát được (tất định 100%):

```text
OpenDesign Rust 2024 — chạy tất định 7 bước từ số không
Step 1 tokens: schema=56 palette5=#1677ff dark5=#3983dc compact_ch=28 valid=true
Step 2 scene+layout: root_w=960 root_h=348 lifted_colors=6 craft_issues=0
Step 3 zipper+history: undo_restored=true can_redo=true guides=1 measures=3
Step 4 codegen+guard: files_checked=1 syntax_ok=true
Step 5 prompt+contracts: legacy_deck_v1=true od_next_deck_v1=true staged_files=2
Step 6 critique+ratchet: shipped=true artifacts=2 ratchet_promote=true
Step 7 adapters+mcp: specs=5 pi_args=["--mode", "rpc", "--model", "anthropic/claude-sonnet-4-5", "--thinking", "high"] read_retried=true write_ambiguous=true
```

---

## 6. Kiểm chứng Luật đại số & Ma trận kiểm thử

46 unit tests trong `code/ch119/src/main.rs` chứng minh toàn bộ các luật đại số và bất biến biên:

| Nhóm kiểm thử | Bài kiểm thử | Luật / Bất biến được chứng minh |
|---|---|---|
| **HSV & Token Contract** | `test_01` – `test_09` | Khớp từng bit bảng màu 10 bậc Ant Blue `#1677FF` sáng/tối; `Compact` giữ nguyên màu và thu gọn spacing về `[4,8,8,12,16,16,24,32]`, `control_height=28`; phát hiện `var(--*)` chưa khai báo, chu trình `var()`, tầng C ngoài allowlist và vượt ngưỡng 2 `--accent`. |
| **Scene Graph, Auto-Layout & Craft** | `test_10` – `test_13` | `relative_to_abs(p, abs_to_relative(p, c)) == c`; sinh đúng Figma IR `version: 1`; `lift_tokens` gom đủ token; bắt màu `#6366f1`, emoji icon, `lorem ipsum`, thiếu uppercase tracking và độ tương phản thấp dưới WCAG AA. |
| **Zipper, 9-Variant Patch & History** | `test_14` – `test_20` | Đẳng thức `to_root(focus_path(scene, p)) == scene` trên mọi đường dẫn; `Rc::ptr_eq` chứng minh chia sẻ cấu trúc nhánh không sửa; thử đủ 9 biến thể `EditPatch`; chặn xóa gốc, xóa con cuối, đè markup lồng nhau và ghi đè `data-od-*`; chứng minh luật nghịch đảo `undo(commit(h, x))` và xóa `future` khi rẽ nhánh. |
| **Codegen & Deliverable Guard** | `test_21` – `test_25` | HTML xuất ra trói `var(--*)` và escape chống XSS; `SafeRelPath` chặn `../`, `/etc/passwd`, `C:\`, `\0`; kiểm chứng `ArtifactManifest` (`Normal` vs `Live`); bắt ngoặc JS lệch và thẻ HTML chưa đóng trong `<script>`. |
| **Prompt Monoid & Contracts** | `test_26` – `test_28` | Luật đơn vị trái/phải và tính kết hợp của `PromptComposer`; tất cả 4 nhánh `StrategyPath` đều mang `data-od-deck-protocol="1"`; user-managed skill đè bundled và stage copy giải tham chiếu vào `.od-skills/`. |
| **Critique Theater & Ratchet** | `test_29` – `test_37`, `test_43` – `test_44` | Cắt stream theo lát 17 byte qua ranh giới thẻ vẫn phân tích sạch; `<![CDATA[<div></SHIP></div>]]>` không cắt sớm; bắt vòng 1 thiếu artifact, block quá tải byte, `<SHIP>` trước `<ROUND_END>`, kẹp điểm & cảnh báo `DuplicateShip`; cô lập sự kiện trễ giữa vòng 1 và vòng 2; khóa dính pha `Shipped`; kiểm chứng `ShipBest` tie-break và `evaluate_rollout` (`Promote`/`Hold`/`Demote`). |
| **Adapters & Safe-Retry MCP** | `test_38` – `test_42`, `test_45` – `test_46` | `RuntimeAgentSpec::build_args` sinh đúng cờ cho `opencode` và `pi --mode rpc`; chuẩn hóa cả 5 transport về `NormalizedAgentEvent`; chứng minh `SafeRead` tự retry sang cổng daemon mới, còn `MutatingWrite` trả `AmbiguousWrite` với `invocations == 1`. |

Chạy toàn bộ ma trận kiểm thử với mọi cảnh báo biến thành lỗi biên dịch:

```bash
RUSTFLAGS="-D warnings" cargo test --manifest-path code/Cargo.toml -p ch119 --locked
RUSTFLAGS="-D warnings" cargo clippy --manifest-path code/Cargo.toml -p ch119 --all-targets --locked -- -D warnings
```

---

## 7. Đối chiếu liên ngôn ngữ, kiến trúc & Chuẩn mực *Effective Rust*

Việc chuyển thể kiến trúc [`nexu-io/open-design`](https://github.com/nexu-io/open-design) từ TypeScript/Node.js sang Rust 2024 thuần `std` phơi bày rất rõ sự khác biệt giữa kiểm tra quy ước lúc chạy (*runtime discipline*) và khóa cứng bất biến ngay trên kiểu dữ liệu (*type-level enforcement*).

### 7.1. Bảng đối chiếu liên ngôn ngữ & kiến trúc

| Khía cạnh thiết kế | `C / C++` | `TypeScript` (`nexu-io/open-design`) | `Go` | `Rust 2024` (`code/ch119` thuần `std`) |
|---|---|---|---|---|
| **Hợp đồng Token 4 tầng & Đồ thị `var()`** | Mảng struct tĩnh + bảng băm dễ lọt tham chiếu treo hoặc lặp vô hạn nếu thiếu cờ thăm | `TOKEN_SCHEMA` + kiểm tra đồ thị bằng `Map`/`Set` tại runtime ở `token-contract.ts` | `map[string]Token` duyệt theo thứ tự ngẫu nhiên khiến `tokens.css` không ổn định | `TOKEN_SCHEMA` 56 mục + `TokenSet` dùng `BTreeMap` tất định + DFS 3 màu `detect_var_cycles` |
| **Cây cảnh & Sửa trực quan (`Edit` Mode)** | Con trỏ thô tới nút DOM dễ rò rỉ bộ nhớ hoặc sửa tại chỗ làm hỏng hoàn tác | Đột biến DOM `iframe` qua `source-patches.ts` kèm danh sách patch thủ công | Sao chép sâu toàn cây mỗi lần sửa `O(N)` hoặc khóa `sync.Mutex` quanh cây | Cây bất biến `Rc<DesignNode>` + Huet `NodeZipper` chia sẻ cấu trúc `O(depth)` + 9 biến thể `EditPatch` |
| **Rào chắn đường dẫn & Ghép Prompt** | Ghép chuỗi `sprintf`/`snprintf` dễ duyệt ngược `../` và lệch thứ tự lớp | `validateSupportingPath` + nhiều hàm dựng prompt riêng rẽ (`Legacy*` vs `OdNext`) | `filepath.Clean` vẫn cần kiểm thủ công đoạn `..` trước khi nối thư mục | `SafeRelPath` (*Parse, Don't Validate*) + `PromptComposer` Monoid (`BTreeMap<PromptLayer, String>`) + `DECK_HOST_CONTRACT` |
| **Critique Theater & Cô lập vòng** | Bộ đệm `char*` cắt chunk dễ đọc quá ranh giới hoặc nhầm `</SHIP>` trong dữ liệu | Bộ phân tích `parsers/v1.ts` + reducer React lưu trạng thái vòng và pha kết thúc | Kênh `chan PanelEvent` thiếu kiểu tổng đóng kín cho 11 biến thể sự kiện & pha dính | `CritiqueStreamParser` (`index_of_outside_cdata`) + `reduce_critique` với `BTreeMap<u32, RoundBucket>` & pha dính |
| **Adapter 27 CLI & Proxy `od mcp`** | Phân cấp lớp ảo nặng nề; retry socket mù quáng dễ lặp ghi trùng | `RuntimeAgentDef` thuần dữ liệu + `SAFE_MCP_DAEMON_RETRY_CALLS` kiểm tra bằng tập chuỗi | `interface` + `switch toolName` dễ quên cập nhật khi thêm công cụ MCP mới | `RuntimeAgentSpec` thuần dữ liệu + `match McpToolName` bắt buộc phân loại toàn diện `SafeRead` / `MutatingWrite` |

### 7.2. Hộp Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (*Effective Rust*, `✅`)

Hai cặp mã đối chiếu và ba quy tắc thiết kế dưới đây tổng kết những bẫy phổ biến nhất khi xây dựng OpenDesign bằng Rust 2024:

**1. Đột biến biến ngoài bên trong closure `Fn` của `fold_node` (`E0596`) & Bỏ qua kiểm tra đường dẫn vs Phép gấp thuần túy + `SafeRelPath`:**

```rust,ignore
// ❌ ĐỐI MẪU: Closure truyền cho fold (`Fn`) cố mượn khả biến biến bên ngoài -> E0596!
use std::collections::BTreeSet;
use std::rc::Rc;

enum Mini { Leaf(String), Group(Vec<Rc<Mini>>) }
fn fold<R, F: Fn(&Mini, Vec<R>) -> R>(n: &Rc<Mini>, f: &F) -> R {
    let kids = match n.as_ref() {
        Mini::Group(v) => v.iter().map(|c| fold(c, f)).collect(),
        Mini::Leaf(_) => Vec::new(),
    };
    f(n.as_ref(), kids)
}

fn bad_collect(root: &Rc<Mini>) -> BTreeSet<String> {
    let mut colors = BTreeSet::new();
    fold(root, &|n, _| {
        if let Mini::Leaf(c) = n { colors.insert(c.clone()); } // Lỗi E0596!
    });
    colors
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Trả thẳng BTreeSet từ đại số của fold + khóa đường dẫn qua Newtype
use std::collections::BTreeSet;
use std::rc::Rc;

enum Mini { Leaf(String), Group(Vec<Rc<Mini>>) }
fn fold<R, F: Fn(&Mini, Vec<R>) -> R>(n: &Rc<Mini>, f: &F) -> R {
    let kids = match n.as_ref() {
        Mini::Group(v) => v.iter().map(|c| fold(c, f)).collect(),
        Mini::Leaf(_) => Vec::new(),
    };
    f(n.as_ref(), kids)
}

#[derive(Debug, PartialEq, Eq)]
struct SafeRel(String);
impl SafeRel {
    fn parse(raw: &str) -> Result<Self, &'static str> {
        if raw.is_empty() || raw.starts_with('/') || raw.split('/').any(|s| s == "." || s == "..") {
            return Err("unsafe path");
        }
        Ok(Self(raw.to_string()))
    }
}

fn main() {
    let tree = Rc::new(Mini::Group(vec![Rc::new(Mini::Leaf("#1677ff".into()))]));
    let colors = fold(&tree, &|n, kids: Vec<BTreeSet<String>>| {
        let mut acc: BTreeSet<String> = kids.into_iter().flatten().collect();
        if let Mini::Leaf(c) = n { acc.insert(c.clone()); }
        acc
    });
    assert!(colors.contains("#1677ff"));
    assert!(SafeRel::parse("../secret").is_err());
    assert_eq!(SafeRel::parse("assets/deck.html"), Ok(SafeRel("assets/deck.html".into())));
}
```

**2. Tái sử dụng `History` đã move (`E0382`) & Giữ tham chiếu URL cũ qua `refresh_url()` (`E0502`) vs Chuỗi sở hữu thuần + `McpToolMutability`:**

```rust,ignore
// ❌ ĐỐI MẪU: Đọc lại bản ghi History sau khi commit (E0382) và mượn URL cũ qua &mut self (E0502)
#[derive(Clone)]
struct Hist(Vec<String>);
impl Hist {
    fn commit(mut self, label: &str) -> Self { self.0.push(label.into()); self }
}

struct Transport { url: String }
impl Transport {
    fn current_url(&self) -> &str { &self.url }
    fn refresh(&mut self) -> String { self.url = "http://127.0.0.1:4101".into(); self.url.clone() }
}

fn bad_history_and_proxy(h0: Hist, t: &mut Transport) {
    let _h1 = h0.commit("patch-1");
    let _old = h0.0.len(); // Lỗi E0382: h0 đã bị move vào commit!
    let first = t.current_url();
    let _new = t.refresh(); // Lỗi E0502: first vẫn đang mượn bất biến *t!
    let _ = first.len();
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Nối tiếp giá trị sở hữu của History và clone URL trước khi refresh
#[derive(Clone)]
struct Hist(Vec<String>);
impl Hist {
    fn commit(mut self, label: &str) -> Self { self.0.push(label.into()); self }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mutability { SafeRead, MutatingWrite }

struct Transport { url: String }
impl Transport {
    fn current_url(&self) -> &str { &self.url }
    fn refresh(&mut self) -> String { self.url = "http://127.0.0.1:4101".into(); self.url.clone() }
}

fn call_safe(t: &mut Transport, kind: Mutability) -> &'static str {
    let first_url = t.current_url().to_string();
    let recovered = t.refresh();
    match kind {
        Mutability::SafeRead => "retried_ok",
        Mutability::MutatingWrite if recovered != first_url => "ambiguous_write",
        Mutability::MutatingWrite => "unreachable",
    }
}

fn main() {
    let h0 = Hist(vec!["init".into()]);
    let h1 = h0.clone().commit("patch-1");
    assert_eq!((h0.0.len(), h1.0.len()), (1, 2));
    let mut t = Transport { url: "http://127.0.0.1:4100".into() };
    assert_eq!(call_safe(&mut t, Mutability::SafeRead), "retried_ok");
    assert_eq!(call_safe(&mut t, Mutability::MutatingWrite), "ambiguous_write");
}
```

**3. Ba bẫy kiến trúc đặc thù trong `open-design` cần tránh:**
- ❌ **Đối mẫu (Nhân bản hợp đồng Host giữa `LegacySlim` và `OdNextStrategy`)**: Sao chép chuỗi quy tắc `data-od-deck-protocol="1"` vào từng nhánh ghép prompt riêng biệt, dẫn tới khi cập nhật sự kiện `od:slide-state` ở nhánh cũ lại bỏ sót nhánh mới.
  ✅ **Chuẩn mực**: Trỏ mọi `StrategyPath` tới **một nguồn chân lý duy nhất `DECK_HOST_CONTRACT`** được ghép qua `PromptComposer` (`BTreeMap<PromptLayer, String>`).
- ❌ **Đối mẫu (Lưu vòng Critique Theater trong `Vec` và tìm `</SHIP>` thô)**: Đẩy sự kiện trễ vào `rounds.last_mut()` làm hỏng vòng mới hơn, hoặc cắt luồng XML ngay khi gặp `</SHIP>` nằm trong mã HTML mẫu.
  ✅ **Chuẩn mực**: Dùng **`BTreeMap<u32, RoundBucket>`**, quét bằng **`index_of_outside_cdata`** và khóa **pha kết thúc dính** (`Shipped` / `Degraded` / `Interrupted` / `Failed`).
- ❌ **Đối mẫu (Dùng `HashMap` / `HashSet` cho token, artifact và cây cảnh)**: Thứ tự khóa CSS trong `:root {}`, danh sách `LiftedTokens` và JSON Figma Capture IR trôi giữa các lần chạy.
  ✅ **Chuẩn mực**: Dùng **`BTreeMap` / `BTreeSet`** xuyên suốt 7 bước để đầu ra JSON/HTML/CSS khớp nhau từng bit (`test_45`).

---

## 8. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp lên Production

Crate `code/ch119` giữ ranh giới **100% clean-room** để biên dịch thuần `std` không cần Internet, Node.js hay Figma Desktop:

- **Không có tiến trình con & không mạng:** Mọi stream từ OpenCode/Pi/Claude và phản hồi daemon MCP đều chạy qua dữ liệu tổng hợp và `MockDaemonTransport`.
- **Không trình duyệt sandbox `iframe` hay giải mã nhị phân `.fig`:** Chế độ `Edit` thao tác trực tiếp trên cây `Rc<DesignNode>` thay cho DOM của `srcDoc` và mô hình hóa Figma Capture IR JSON v1 thay cho giải nén ZIP + `kiwi-schema`.
- **Độ dài thực tế của file thuần `std`:** Để biến thành dịch vụ sản xuất thật, chỉ cần giữ nguyên toàn bộ Lõi Thuần Hàm trong `code/ch119` và nối các Vỏ Mệnh Lệnh sau:
  1. Thay `MockDaemonTransport` bằng client HTTP/Unix-socket (`reqwest` hoặc `hyper`) trỏ tới cổng daemon cục bộ động và lưu DB qua SQLite (`rusqlite`) có kiểm tra `O_NOFOLLOW` khi ghi tệp artifact.
  2. Nối `RuntimeAgentSpec::build_args` vào `std::process::Command` kèm đọc từng dòng `BufReader` bất đồng bộ để đẩy thẳng vào `normalize_stream_line` và `CritiqueStreamParser`.
  3. Gắn bộ phân tích CSS/HTML thực thụ (`lightningcss` / `html5ever` / `oxc_parser`) sau cùng giao diện chẩn đoán của `TokenSet::validate` và `check_deliverable_syntax`.

---

## 9. Bảng tra cứu lỗi biên dịch `rustc` (`E0xxx`), Clippy & bẫy thiết kế

### 9.1. Bảng mã lỗi `rustc` (`E0xxx`) & Clippy thường gặp trong `ch119`

| Triệu chứng / Thông báo lỗi | Nguyên nhân gốc rễ trong `ch119` | Cách sửa chuẩn trong Rust 2024 |
|---|---|---|
| **`E0596`** (`cannot borrow ... as mutable, as it is a captured variable in a Fn closure`) | Truyền closure `Fn` biến đổi `BTreeSet` bên ngoài vào hàm gấp `fold_node` (`F: Fn(&DesignNode, Vec<R>) -> R`) | Trả thẳng `BTreeSet` hoặc `LiftedTokens` từ đại số truyền cho `fold_node` rồi gộp các tập con lại — giữ catamorphism thuần hàm 100% |
| **`E0382`** (`borrow of moved value: 'h0'` / `'state'`) | Tái sử dụng `History<DesignDoc>` hoặc `CritiqueState` sau khi đã truyền theo giá trị vào `commit`/`undo`/`redo` hoặc `reduce_critique` | Nối tiếp biến mới trả về theo chuỗi sở hữu (`h0.commit(...)`), hoặc gọi `.clone()` tường minh khi cần giữ mốc rẽ nhánh |
| **`E0502`** (`cannot borrow ... as mutable because it is also borrowed as immutable`) | Giữ tham chiếu `&str` từ `transport.current_url()` hoặc `&TokenBinding` qua lời gọi `&mut` (`refresh_url()`, `bindings.insert(...)`) | Chuyển thành chuỗi sở hữu `.to_string()` hoặc kết thúc sử dụng tham chiếu bất biến trước khi mượn khả biến |
| **`E0716`** (`temporary value dropped while borrowed`) | Truyền trực tiếp `&[item]` tạm thời vào `resolve_active_skill` rồi giữ tham chiếu `&SkillPackage` trả về | Gán lát cắt vào biến cục bộ (`let user_list = [user_skill];`) trước khi gọi hàm mượn |
| **`E0308`** / **`E0277`** | Truyền `&str` thô thay vì `SafeRelPath`, hoặc gắn `#[derive(Eq, Ord)]` cho kiểu chứa `f64` (`NodeStyle`, `Rgb`, `RoundBucket`) | Phân tích qua `SafeRelPath::parse(...)` và chỉ gắn `PartialEq` cho kiểu chứa `f64`, dùng `BTreeMap` với khóa nguyên/enum `Ord` |
| **`clippy::manual_clamp`** / **`manual_flatten`** / **`manual_strip`** | Tự viết `if v > 1.0`, `for opt in ... { if let Some(x) = opt }`, hoặc `rest[4..]` sau `starts_with` | Dùng `.clamp(0.0, 1.0)`, `.into_iter().flatten()` và `if let Some(s) = rest.strip_prefix(...)` |

### 9.2. Thực nghiệm chẩn đoán trực tiếp từ `rustc --edition 2024` (`E0596`, `E0382`, `E0502`)

Đoạn mã dưới đây tái hiện trực tiếp ba lỗi biên dịch phổ biến nhất khi mở rộng phép gấp `fold_node`, lịch sử `History` và proxy `DaemonTransport`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa E0596, E0382, E0502):
use std::collections::BTreeSet;
use std::rc::Rc;

enum MiniNode {
    Text(String),
    Frame(Vec<Rc<MiniNode>>),
}

fn fold_mini<R, F>(node: &Rc<MiniNode>, algebra: &F) -> R
where
    F: Fn(&MiniNode, Vec<R>) -> R,
{
    let kids = match node.as_ref() {
        MiniNode::Frame(cs) => cs.iter().map(|c| fold_mini(c, algebra)).collect(),
        MiniNode::Text(_) => Vec::new(),
    };
    algebra(node.as_ref(), kids)
}

#[derive(Clone)]
struct MiniHistory(Vec<String>);
impl MiniHistory {
    fn commit(mut self, label: &str) -> Self {
        self.0.push(label.to_string());
        self
    }
}

fn bad_opendesign_flow(root: &Rc<MiniNode>, h0: MiniHistory) {
    let mut colors = BTreeSet::new();
    fold_mini(root, &|n, _| {
        if let MiniNode::Text(c) = n {
            colors.insert(c.clone());
        }
    });

    let _h1 = h0.commit("set-text");
    let _old_len = h0.0.len();

    let mut urls = vec!["http://127.0.0.1:4100".to_string()];
    let first_url = urls[0].as_str();
    urls.push("http://127.0.0.1:4101".to_string());
    let _ = first_url.len();
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024 --crate-type lib src/main.rs`:

```text
error[E0596]: cannot borrow `colors` as mutable, as it is a captured variable in a `Fn` closure
  --> src/main.rs:33:13
   |
30 |     let mut colors = BTreeSet::new();
   |         ---------- `colors` declared here, outside the closure
31 |     fold_mini(root, &|n, _| {
   |                      ------ in this closure
32 |         if let MiniNode::Text(c) = n {
33 |             colors.insert(c.clone());
   |             ^^^^^^ cannot borrow as mutable

error[E0382]: borrow of moved value: `h0`
  --> src/main.rs:38:20
   |
29 | fn bad_opendesign_flow(root: &Rc<MiniNode>, h0: MiniHistory) {
   |                                             -- move occurs because `h0` has type `MiniHistory`, which does not implement the `Copy` trait
...
37 |     let _h1 = h0.commit("set-text");
   |                  ------------------ `h0` moved due to this method call
38 |     let _old_len = h0.0.len();
   |                    ^^^^ value borrowed here after move
   |
note: `MiniHistory::commit` takes ownership of the receiver `self`, which moves `h0`
  --> src/main.rs:23:19
   |
23 |     fn commit(mut self, label: &str) -> Self {
   |                   ^^^^

error[E0502]: cannot borrow `urls` as mutable because it is also borrowed as immutable
  --> src/main.rs:42:5
   |
41 |     let first_url = urls[0].as_str();
   |                     ---- immutable borrow occurs here
42 |     urls.push("http://127.0.0.1:4101".to_string());
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
43 |     let _ = first_url.len();
   |             --------- immutable borrow later used here
```

Cách sửa chuẩn Rust 2024 biên dịch sạch 0 cảnh báo:

```rust
use std::collections::BTreeSet;
use std::rc::Rc;

enum MiniNode {
    Text(String),
    Frame(Vec<Rc<MiniNode>>),
}

fn fold_mini<R, F>(node: &Rc<MiniNode>, algebra: &F) -> R
where
    F: Fn(&MiniNode, Vec<R>) -> R,
{
    let kids = match node.as_ref() {
        MiniNode::Frame(cs) => cs.iter().map(|c| fold_mini(c, algebra)).collect(),
        MiniNode::Text(_) => Vec::new(),
    };
    algebra(node.as_ref(), kids)
}

#[derive(Clone)]
struct MiniHistory(Vec<String>);
impl MiniHistory {
    fn commit(mut self, label: &str) -> Self {
        self.0.push(label.to_string());
        self
    }
}

fn good_opendesign_flow(root: &Rc<MiniNode>, h0: MiniHistory) -> (usize, usize, usize) {
    let colors = fold_mini(root, &|n, kids: Vec<BTreeSet<String>>| {
        let mut acc: BTreeSet<String> = kids.into_iter().flatten().collect();
        if let MiniNode::Text(c) = n {
            acc.insert(c.clone());
        }
        acc
    });

    let old_len = h0.0.len();
    let h1 = h0.commit("set-text");

    let mut urls = vec!["http://127.0.0.1:4100".to_string()];
    let first_url = urls[0].clone();
    urls.push("http://127.0.0.1:4101".to_string());
    (colors.len(), old_len + h1.0.len(), first_url.len())
}

fn main() {
    let root = Rc::new(MiniNode::Frame(vec![Rc::new(MiniNode::Text("--accent".into()))]));
    let h0 = MiniHistory(vec!["init".into()]);
    let (n_colors, h_sum, u_len) = good_opendesign_flow(&root, h0);
    assert_eq!((n_colors, h_sum, u_len), (1, 3, 21));
}
```

### 9.3. Bẫy thiết kế & logic đặc thù OpenDesign

| Bẫy logic / Thiết kế | Nguyên nhân gốc rễ | Cách sửa chuẩn trong `code/ch119` |
|---|---|---|
| **Nút chữ trắng trên `#1677ff` rớt kiểm tra WCAG AA** | `#ffffff` trên `#1677ff` đạt `4.10:1`, nhỏ hơn chuẩn `4.5:1` cho cỡ chữ `16px` | Dùng cỡ chữ lớn (`>= 18px`, ngưỡng `3.0:1`) cho nút CTA hoặc chọn sắc tối hơn trong thang màu (`palette[6]` `#0958d9`) |
| **Sự kiện `Critique Theater` vòng cũ làm hỏng điểm vòng đang chạy** | Lưu mảng tuyến tính `rounds.last_mut()` thay vì tra cứu theo khóa vòng | Dùng `BTreeMap<u32, RoundBucket>` và pha kết thúc dính trong `reduce_critique` |
| **Proxy `od mcp` tạo hai dự án trùng nhau khi daemon restart** | Tự động retry mọi công cụ khi gặp lỗi mất kết nối TCP | Tách `McpToolMutability::{SafeRead, MutatingWrite}`; chỉ retry `SafeRead`, còn `MutatingWrite` trả `AmbiguousWrite` |
| **Sửa văn bản trên `Frame` làm mất thẻ con lồng nhau** | Ghi đè thẳng `innerText` lên bất kỳ nút `Frame` nào được chọn | Dùng `find_sole_text_child_index` kiểm tra đúng 1 lá `Text` duy nhất; nếu lồng nhiều con trả `PatchError::NestedMarkupClobber` |

---

## 10. Bài tập thực hành (Kèm Gợi ý & Lời giải khớp API Crate)

### Bài 1 — Kiểm chứng hợp đồng `TOKEN_SCHEMA` 4 tầng, chu trình `var(--*)` & bảng màu Ant HSV

Viết hàm `pub fn exercise_step1_tokens_and_hsv_cycle() -> Result<(), Box<dyn std::error::Error>>`:
1. Sinh `DerivedTokens` từ `SeedToken::default_light("default")` cho cả `ThemeAlgorithm::Default` và `ThemeAlgorithm::Compact`; xác nhận màu `primary` trùng khớp nhau hoàn toàn, `spacing_scale` của `Compact` là `[4, 8, 8, 12, 16, 16, 24, 32]`, và bảng màu sáng tại chỉ số 5 là `"#1677ff"`.
2. Xây `TokenSet` từ `DerivedTokens` ánh sáng và xác nhận `validate(&BrandExtensionAllowlist::opendesign_defaults(), None).ok == true`.
3. Cố tình sửa `--fg-2` thành `"var(--meta)"` và `--meta` thành `"var(--fg-2)"`, sau đó thêm 3 lần `var(--accent)` trong chuỗi markup truyền vào `validate`; chứng minh `report.ok == false`, danh sách lỗi có thông báo chu trình, và `report.accent_usage_count == 3`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `SeedToken::default_light`, `derive_tokens`, `TokenSet::from_derived`, và chỉnh trực tiếp hai khóa trong `token_set.bindings` bằng `get_mut`. Truyền một đoạn HTML chứa ba thuộc tính `var(--accent)` làm tham số thứ hai của `validate`.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_step1_tokens_and_hsv_cycle() -> Result<(), Box<dyn std::error::Error>> {
    let seed = SeedToken::default_light("default");
    let light = derive_tokens(&seed, ThemeAlgorithm::Default)?;
    let compact = derive_tokens(&seed, ThemeAlgorithm::Compact)?;
    assert_eq!(light.primary, compact.primary);
    assert_eq!(light.primary_palette[5], "#1677ff");
    assert_eq!(compact.spacing_scale, [4, 8, 8, 12, 16, 16, 24, 32]);

    let mut set = TokenSet::from_derived(&seed, &light);
    let allowlist = BrandExtensionAllowlist::opendesign_defaults();
    assert!(set.validate(&allowlist, None).ok);

    if let Some(b) = set.bindings.get_mut("--fg-2") {
        b.value = "var(--meta)".to_string();
    }
    if let Some(b) = set.bindings.get_mut("--meta") {
        b.value = "var(--fg-2)".to_string();
    }
    let body = "<a style=\"color:var(--accent)\">1</a><b style=\"color:var(--accent)\">2</b><i style=\"color:var(--accent)\">3</i>";
    let report = set.validate(&allowlist, Some(body));
    assert!(!report.ok);
    assert!(report.errors.iter().any(|e| e.contains("chu trình")));
    assert_eq!(report.accent_usage_count, 3);
    assert_eq!(report.warnings.len(), 1);
    Ok(())
}
```

</details>

---

### Bài 2 — Giải Auto-Layout 2 lượt, chuyển tọa độ Figma IR & kiểm tra WCAG/Craft

Viết hàm `pub fn exercise_step2_autolayout_and_wcag_lint() -> Result<(), Box<dyn std::error::Error>>`:
1. Gọi `sample_landing_scene()` và `solve_layout(&scene, 40.0, 20.0)`. Lấy nút con đầu tiên và chứng minh `relative_to_abs(layout.abs_rect, child.rel_rect)` khớp đúng `child.abs_rect` trong sai số `1e-9`.
2. Sinh `emit_figma_ir_json(&scene, &layout, "https://open-design.example", "IR")` và kiểm tra kết quả chứa `"version":1` và `"type":"FRAME"`.
3. Tạo một cây `DesignNode::Frame` nền `"#ffffff"` chứa một nút `Text` dùng màu `"#6366f1"` (indigo AI mặc định) và chuỗi `"✨ Lorem ipsum"`, sau đó chạy `lint_craft_and_wcag` để xác nhận bắt đủ 3 mã lỗi `ANTI_SLOP_INDIGO`, `ANTI_SLOP_EMOJI_ICON` và `ANTI_SLOP_FILLER`.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `Rc::new(DesignNode::Frame { ... })` cùng `AutoLayout::default()` và `NodeStyle::default()`, rồi duyệt `issues.iter().any(|i| i.code == ...)` trên kết quả `lint_craft_and_wcag`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_step2_autolayout_and_wcag_lint() -> Result<(), Box<dyn std::error::Error>> {
    let scene = sample_landing_scene();
    let layout = solve_layout(&scene, 40.0, 20.0);
    let child = &layout.children[0];
    let roundtrip_abs = relative_to_abs(layout.abs_rect, child.rel_rect);
    assert!((roundtrip_abs.x - child.abs_rect.x).abs() < 1e-9);
    assert!((roundtrip_abs.y - child.abs_rect.y).abs() < 1e-9);

    let ir = emit_figma_ir_json(&scene, &layout, "https://open-design.example", "IR");
    assert!(ir.contains("\"version\":1"));
    assert!(ir.contains("\"type\":\"FRAME\""));

    let seed = SeedToken::default_light("default");
    let derived = derive_tokens(&seed, ThemeAlgorithm::Default)?;
    let tokens = TokenSet::from_derived(&seed, &derived);
    let bad = Rc::new(DesignNode::Frame {
        id: "bad-frame".to_string(),
        name: "Bad".to_string(),
        tag: "section".to_string(),
        layout: AutoLayout::default(),
        style: NodeStyle {
            background: Some("#ffffff".to_string()),
            ..NodeStyle::default()
        },
        children: vec![Rc::new(DesignNode::Text {
            id: "bad-txt".to_string(),
            name: "BadTxt".to_string(),
            tag: "p".to_string(),
            characters: "✨ Lorem ipsum".to_string(),
            style: NodeStyle {
                color: Some("#6366f1".to_string()),
                ..NodeStyle::default()
            },
        })],
    });
    let issues = lint_craft_and_wcag(&bad, &tokens);
    for code in ["ANTI_SLOP_INDIGO", "ANTI_SLOP_EMOJI_ICON", "ANTI_SLOP_FILLER"] {
        assert!(issues.iter().any(|i| i.code == code));
    }
    Ok(())
}
```

</details>

---

### Bài 3 — Định luật Huet Zipper, rào chắn `EditPatch` & Undo/Redo phân nhánh

Viết hàm `pub fn exercise_step3_zipper_patch_and_history() -> Result<(), Box<dyn std::error::Error>>`:
1. Kiểm chứng đẳng thức `NodeZipper::focus_path(Rc::clone(&scene), "path-2-1")?.to_root() == scene`.
2. Tạo `DesignDoc` và vá đổi chữ tại `"path-1"` qua `EditPatch::SetText`, xác nhận nhánh `scene.children()[2]` được chia sẻ cấu trúc `Rc::ptr_eq` giữa `doc0.root` và `doc1.root`.
3. Xác nhận `apply_patch` từ chối xóa gốc (`Err(PatchError::CannotDeleteRoot)`) và từ chối ghi đè thuộc tính `"data-od-id"` (`Err(PatchError::ReservedHostAttribute(_))`).
4. Đưa `doc1` vào `History::new(doc0.clone()).commit(...)`, gọi `undo()` để quay về `doc0`, sau đó `commit` một bản `doc2` mới và chứng minh `can_redo() == false`.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `Rc::ptr_eq(&doc0.root.children()[2], &doc1.root.children()[2])` để xác nhận không cấp phát lại nhánh anh em khi vá `"path-1"`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_step3_zipper_patch_and_history() -> Result<(), Box<dyn std::error::Error>> {
    let scene = sample_landing_scene();
    let z = NodeZipper::focus_path(Rc::clone(&scene), "path-2-1")?;
    assert_eq!(z.to_root(), scene);

    let seed = SeedToken::default_light("default");
    let derived = derive_tokens(&seed, ThemeAlgorithm::Default)?;
    let tokens = TokenSet::from_derived(&seed, &derived);
    let doc0 = DesignDoc::new(Rc::clone(&scene), &tokens);
    let doc1 = apply_patch(
        &doc0,
        &EditPatch::SetText {
            id: "path-1".to_string(),
            value: "Zipper Updated".to_string(),
        },
    )?;
    assert!(Rc::ptr_eq(&doc0.root.children()[2], &doc1.root.children()[2]));

    assert_eq!(
        apply_patch(
            &doc0,
            &EditPatch::RemoveElement {
                id: "hero-root".to_string()
            }
        ),
        Err(PatchError::CannotDeleteRoot)
    );
    let mut attrs = BTreeMap::new();
    attrs.insert("data-od-id".to_string(), "spoof".to_string());
    assert!(matches!(
        apply_patch(
            &doc0,
            &EditPatch::SetAttributes {
                id: "hero-title".to_string(),
                attributes: attrs
            }
        ),
        Err(PatchError::ReservedHostAttribute(_))
    ));

    let doc2 = apply_patch(
        &doc0,
        &EditPatch::SetToken {
            token: "--accent".to_string(),
            value: "#0284c7".to_string(),
        },
    )?;
    let h_undo = History::new(doc0.clone())
        .commit(doc1, "edit 1", "set-text")
        .undo()?;
    assert_eq!(h_undo.present(), &doc0);
    let h_branch = h_undo.commit(doc2.clone(), "branch", "set-token");
    assert!(!h_branch.can_redo());
    assert_eq!(h_branch.present(), &doc2);
    Ok(())
}
```

</details>

---

### Bài 4 — Rào chắn `SafeRelPath`, `DeliverableSyntax` & Hợp đồng `DECK_HOST_CONTRACT`

Viết hàm `pub fn exercise_step4_and_5_guard_and_prompt_contracts() -> Result<(), Box<dyn std::error::Error>>`:
1. Kiểm chứng `SafeRelPath::parse("../etc/passwd")` trả `Err(DeliverableError::UnsafePath(_))` còn `SafeRelPath::parse("assets/deck.html")` thành công.
2. Truyền một tệp `"broken.html"` chứa `"<div><script>const x = {;</script>"` vào `check_deliverable_syntax`; xác nhận `report.ok == false` và có cả `JS_UNBALANCED_DELIMITER` lẫn `HTML_UNCLOSED_TAG`.
3. Gọi `compose_system_prompt` với một `SkillPackage` có `SkillMode::Deck` trên cả hai nhánh `StrategyPath::LegacySlim` và `StrategyPath::OdNextStrategy`; xác nhận cả hai prompt kết xuất đều chứa `data-od-deck-protocol="1"` và bản sao kỹ năng nằm trong `.od-skills/`.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Dựng `BTreeMap<String, String>` cho `check_deliverable_syntax` với `DeliverableLimits::default()`, và tạo `DesignSystemPkg` mẫu tối giản khi gọi `compose_system_prompt`.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_step4_and_5_guard_and_prompt_contracts() -> Result<(), Box<dyn std::error::Error>> {
    assert!(matches!(
        SafeRelPath::parse("../etc/passwd"),
        Err(DeliverableError::UnsafePath(_))
    ));
    assert_eq!(SafeRelPath::parse("assets/deck.html")?.as_str(), "assets/deck.html");

    let mut files = BTreeMap::new();
    files.insert(
        "broken.html".to_string(),
        "<div><script>const x = {;</script>".to_string(),
    );
    let syn = check_deliverable_syntax(&files, DeliverableLimits::default());
    assert!(!syn.ok);
    assert!(syn.diagnostics.iter().any(|d| d.code == "JS_UNBALANCED_DELIMITER"));
    assert!(syn.diagnostics.iter().any(|d| d.code == "HTML_UNCLOSED_TAG"));

    let pkg = DesignSystemPkg {
        usage_md: "Read first".to_string(),
        design_md: "Crisp layout".to_string(),
        import_guidance: None,
        tokens_css: ":root { --accent: #1677ff; }".to_string(),
        components_manifest: "{}".to_string(),
        rich_files: vec![],
    };
    let skill = SkillPackage {
        id: "deck-ex".to_string(),
        name: "editorial-deck".to_string(),
        mode: SkillMode::Deck,
        body: "16:9 deck".to_string(),
        files: [("assets/base.css".to_string(), "body{}".to_string())]
            .into_iter()
            .collect(),
    };
    let c_leg = compose_system_prompt(StrategyPath::LegacySlim, &pkg, &[], &skill, "/work")?;
    let c_next = compose_system_prompt(StrategyPath::OdNextStrategy, &pkg, &[], &skill, "/work")?;
    assert!(c_leg.prompt_text.contains("data-od-deck-protocol=\"1\""));
    assert!(c_next.prompt_text.contains("data-od-deck-protocol=\"1\""));
    assert!(c_next.staged_copies[0].staged_path.starts_with("/work/.od-skills/editorial-deck-"));
    Ok(())
}
```

</details>

---

### Bài 5 — Critique Theater Reducer (cô lập vòng & pha dính) và Proxy `od mcp` an toàn retry

Viết hàm `pub fn exercise_step6_and_7_critique_and_mcp_safety() -> Result<(), Box<dyn std::error::Error>>`:
1. Chạy `CritiqueStreamParser` trên một chuỗi chứa `<CRITIQUE_RUN>`, `<ROUND n="1">` (có `<ARTIFACT>` của `designer`), `<ROUND_END decision="ship">`, và `<SHIP>` bọc `<![CDATA[<p></SHIP></p>]]>` được nạp làm 2 mảnh cắt giữa chừng; đưa toàn bộ sự kiện qua `reduce_critique`, xác nhận pha cuối là `CritiquePhase::Shipped` và khi đẩy thêm `PanelEvent::Failed` cùng `run_id`, trạng thái `phase` không đổi.
2. Chứng minh một sự kiện `PanelEvent::PanelistClose` cho vòng 1 gửi tới sau khi vòng 2 đã mở chỉ cập nhật `rounds[&1]` mà không chạm tới `rounds[&2]`.
3. Khởi tạo hai `MockDaemonTransport` cùng mô phỏng restart (`http://127.0.0.1:4100` -> `http://127.0.0.1:4101`, `drop_first_call = true`): chứng minh `McpToolName::GetFile` tự retry thành công (`retried == true`, `invocations == 2`), còn `McpToolName::WriteFile` trả `McpCallOutcome::AmbiguousWrite` với `invocations == 1`.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Dùng `split_at(stream.len() / 2)` để cắt luồng Critique thành 2 chunk trước khi gọi `feed_chunk` + `finish`, và tách riêng một chuỗi sự kiện khác chưa `Ship` để kiểm chứng cô lập vòng 1 và vòng 2.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_step6_and_7_critique_and_mcp_safety() -> Result<(), Box<dyn std::error::Error>> {
    let stream = "<CRITIQUE_RUN version=\"1\" maxRounds=\"2\" threshold=\"8.0\" scale=\"10\">\
        <ROUND n=\"1\">\
        <PANELIST role=\"designer\" score=\"8.5\"><ARTIFACT mime=\"text/html\"><![CDATA[<p></SHIP></p>]]></ARTIFACT></PANELIST>\
        <PANELIST role=\"critic\" score=\"8.6\"></PANELIST>\
        <ROUND_END n=\"1\" composite=\"8.6\" must_fix=\"0\" decision=\"ship\"><REASON>Đạt chuẩn</REASON></ROUND_END>\
        </ROUND>\
        <SHIP round=\"1\" composite=\"8.6\" status=\"shipped\"><ARTIFACT mime=\"text/html\"><![CDATA[<p></SHIP></p>]]></ARTIFACT><SUMMARY>OK</SUMMARY></SHIP>\
        </CRITIQUE_RUN>";
    let (c1, c2) = stream.split_at(stream.len() / 2);
    let mut parser = CritiqueStreamParser::new("ex5-run", "proj", "art", 65_536);
    let mut evs = parser.feed_chunk(c1).map_err(|e| e.message)?;
    evs.extend(parser.feed_chunk(c2).map_err(|e| e.message)?);
    evs.extend(parser.finish().map_err(|e| e.message)?);
    assert_eq!(parser.extracted_artifacts()[1].body, "<p></SHIP></p>");

    let shipped = evs
        .into_iter()
        .fold(CritiqueState::idle(), |st, ev| {
            reduce_critique(st, CritiqueAction::Event(ev))
        });
    assert!(matches!(shipped.phase, CritiquePhase::Shipped { .. }));
    let after_late_fail = reduce_critique(
        shipped.clone(),
        CritiqueAction::Event(PanelEvent::Failed {
            run_id: "ex5-run".to_string(),
            cause: FailedCause::TotalTimeout,
        }),
    );
    assert_eq!(after_late_fail.phase, shipped.phase);

    let mut iso = reduce_critique(
        CritiqueState::idle(),
        CritiqueAction::Event(PanelEvent::RunStarted {
            run_id: "iso".to_string(),
            protocol_version: 1,
            max_rounds: 3,
            threshold: 8.0,
            scale: 10,
        }),
    );
    iso = reduce_critique(
        iso,
        CritiqueAction::Event(PanelEvent::PanelistOpen {
            run_id: "iso".to_string(),
            round: 2,
            role: PanelistRole::Critic,
        }),
    );
    iso = reduce_critique(
        iso,
        CritiqueAction::Event(PanelEvent::PanelistClose {
            run_id: "iso".to_string(),
            round: 1,
            role: PanelistRole::A11y,
            score: 9.2,
        }),
    );
    assert_eq!(iso.rounds[&1].scores[&PanelistRole::A11y], 9.2);
    assert!(!iso.rounds[&2].scores.contains_key(&PanelistRole::A11y));

    let mut t_read = MockDaemonTransport::new("http://127.0.0.1:4100", "http://127.0.0.1:4101", true);
    let r_out = McpDaemonProxy::call_tool(&mut t_read, McpToolName::GetFile, "{}");
    assert_eq!(t_read.invocations, 2);
    assert!(matches!(
        r_out,
        McpCallOutcome::Succeeded { retried: true, .. }
    ));

    let mut t_write = MockDaemonTransport::new("http://127.0.0.1:4100", "http://127.0.0.1:4101", true);
    let w_out = McpDaemonProxy::call_tool(&mut t_write, McpToolName::WriteFile, "{}");
    assert_eq!(t_write.invocations, 1);
    assert!(matches!(
        w_out,
        McpCallOutcome::AmbiguousWrite {
            tool: McpToolName::WriteFile,
            ..
        }
    ));
    Ok(())
}
```

</details>

---

## 11. Tóm tắt, Checklist hoàn thành & Nguồn tham chiếu

- **Hợp đồng 4 tầng & HSV Brand Engine:** `TOKEN_SCHEMA` giữ chặt các lớp `A1`/`A2`/`B-slot`/`C-extension`, suy diễn thang màu 10 bậc Ant Design tất định cho cả `Default`, `Dark` và `Compact`, bắt vòng lặp `var(--*)` và giới hạn `var(--accent) <= 2`.
- **Cây cảnh `Rc<DesignNode>` & Huet Zipper:** Catamorphism `fold_node` giải Auto-Layout 2 lượt, rút trích token, kiểm tra WCAG AA + anti-AI-slop, và `NodeZipper` thực thi 9 biến thể `EditPatch` cùng `History<DesignDoc>` bất biến chia sẻ cấu trúc.
- **Bảo vệ sản phẩm & Prompt Monoid:** `SafeRelPath` chặn duyệt ngược thư mục, `check_deliverable_syntax` kiểm cân bằng HTML/JS, và `PromptComposer` 8 tầng giữ nguyên `data-od-deck-protocol="1"` xuyên suốt mọi nhánh chiến lược.
- **Critique Theater & Adapter an toàn:** `CritiqueStreamParser` và `reduce_critique` cô lập từng vòng qua `BTreeMap`, khóa pha kết thúc dính và đánh giá `evaluate_rollout` ratchet; `RuntimeAgentSpec` chuẩn hóa 5 định dạng CLI và `McpDaemonProxy` cấm phát lại `MutatingWrite` khi daemon khởi động lại.

### Checklist hoàn thành khi tự kiểm thử

- [x] `code/ch119/Cargo.toml` dùng Rust 2024 thuần `std`, `[dependencies]` trống, `#![forbid(unsafe_code)]`, không có `#[allow(dead_code)]`.
- [x] `rustc --edition 2024 --test -D warnings -o /tmp/wf_ch119 code/ch119/src/main.rs && /tmp/wf_ch119` đạt 0 cảnh báo và pass toàn bộ 46/46 unit tests.
- [x] Hoàn thiện 3/3 điểm kiểm tra tư duy chủ động, bảng đối chiếu liên ngôn ngữ, hộp đối mẫu Effective Rust (`❌` vs `✅`) và bảng tra cứu `rustc` (`E0xxx`).
- [x] `python3 scripts/check-book-code.py --chapters 119` biên dịch sạch toàn bộ khối mã và cả 5/5 lời giải trong `mod sol`.
- [x] `python3 scripts/check-katex.py --chapters 119` báo 0 lỗi KaTeX.

### Nguồn mã nguồn thật & đọc tiếp

- [`nexu-io/open-design` (`de4359c6ee6b4f36f9585b7d6c146e26ccb7f2bf`)](https://github.com/nexu-io/open-design): các tệp tham chiếu trực tiếp `packages/contracts/src/design-systems/token-schema.ts`, `packages/contracts/src/critique.ts`, `packages/contracts/src/prompts/deck-framework.ts`, `apps/daemon/src/brands/engine/{palette,derive}.ts`, `apps/daemon/src/design-systems/token-contract.ts`, `apps/daemon/src/artifacts/{manifest,deliverable-syntax}.ts`, `apps/daemon/src/critique/{parsers/v1,scoreboard,ratchet}.ts`, `apps/daemon/src/runtimes/{types,defs/opencode,defs/pi}.ts`, `apps/daemon/src/mcp.ts`, `apps/web/src/edit-mode/{types,source-patches,bridge}.ts`, `apps/web/src/components/Theater/state/reducer.ts`, `figma-plugin/IR.md`, `craft/anti-ai-slop.md`, `docs/{prompt-composition,skills-protocol}.md`.
- [W3C WCAG 2.1 Contrast (Minimum)](https://www.w3.org/TR/WCAG21/#contrast-minimum): công thức tuyến tính hóa sRGB và tỷ lệ tương phản `4.5:1` / `3.0:1`.

Chương trước: [Chương 118 — OpenSEO](chuong_118.md) · Chương tiếp theo: [Chương 120 — Đại Dự Án Tích Hợp III](chuong_120.md). Đọc tiếp toàn cảnh giáo trình tại [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Gary Bernhardt — *Functional Core, Imperative Shell* (SCNA, 2012) & Greg Young — *CQRS Documents and Event Sourcing*.
2. Gérard Huet — *The Zipper* (Journal of Functional Programming 7(5), 1997): duyệt và chỉnh sửa cấu trúc cây bất biến.
3. Các kho mã nguồn mở tham chiếu clean-room: `anomalyco/opencode` (MIT), `every-app/open-seo` (MIT), `nexu-io/open-design` (Apache-2.0).
