# Chương 119: Xây Dựng OpenDesign Từ Đầu — Hợp Đồng Design Token 4 Tầng, Đồ Thị Cảnh Auto-Layout, Huet Zipper & Hội Đồng Thẩm Định Critique Theater (Building OpenDesign from Scratch: Token Compiler, Scene-Graph Zipper, Critique Theater & CLI Adapters)

> **Phạm vi clean-room & truy xuất mã nguồn thật:** Toàn bộ crate `code/ch119` được xây dựng lại từ đầu bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `[dependencies]` trống hoàn toàn, không `unsafe`, không mạng, không trình duyệt thật, không mở socket hay ghi tệp thật). Mọi kiến trúc, công thức toán học và bất biến đều được chưng cất trực tiếp từ kho mã nguồn mở [`nexu-io/open-design`](https://github.com/nexu-io/open-design) tại commit xác minh `de4359c6ee6b4f36f9585b7d6c146e26ccb7f2bf` theo kiến trúc **Lõi Thuần Hàm / Vỏ Mệnh Lệnh (Functional Core / Imperative Shell)**.

---

## 1. Giới thiệu, phạm vi clean-room & mục tiêu học tập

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

### Mục tiêu học tập đo được

Hoàn tất chương này và chạy xanh toàn bộ 46 bài kiểm thử của `code/ch119`, bạn có thể:

1. **Cài đặt `TOKEN_SCHEMA` 4 tầng và thuật toán bảng màu HSV 10 bậc:** tạo đúng từng mã hex cho dải sáng/tối từ một `SeedToken`, kiểm tra chu trình đồ thị `var(--*)` bằng DFS 3 màu, chặn token tầng C ngoài danh sách cho phép, và giữ ngân sách `var(--accent)` tối đa 2 lần trên màn hình.
2. **Viết phép gấp `fold_node` giải Auto-Layout 2 lượt & kiểm toán WCAG AA:** đo kích thước nội tại từ dưới lên (*bottom-up*), phân bổ `LayoutRect` từ trên xuống (*top-down*), chuyển đổi qua lại tọa độ tuyệt đối và tọa độ theo cha, đồng thời rút trích `lift_tokens`.
3. **Vận hành Huet `NodeZipper` và `History<DesignDoc>`:** định vị bằng `path-0-1-2` hoặc ID, chứng minh đẳng thức `to_root(focus_path(doc, path)) == doc`, thực thi đủ 9 biến thể `EditPatch` (từ chối xóa gốc, từ chối xóa con cuối, chặn ghi đè `data-od-*`), và tính đường gióng căn lề.
4. **Bảo vệ sản phẩm bàn giao và ghép prompt Vị nhóm:** áp dụng `SafeRelPath`, `ArtifactManifest` (`Normal` vs `Live`), bộ quét cú pháp HTML/JS `check_deliverable_syntax`, và `PromptComposer` 8 tầng giữ nguyên `data-od-deck-protocol="1"` qua mọi nhánh chiến lược.
5. **Xây dựng bộ máy Critique Theater & Lớp adapter/MCP an toàn:** phân tích luồng chunked XML với `CDATA`, cài bộ giảm trạng thái có pha kết thúc dính + `BTreeMap` theo vòng + `evaluate_rollout` ratchet, chuẩn hóa sự kiện từ 5 định dạng CLI và cài `McpDaemonProxy` phân tách `SafeRead` vs `MutatingWrite`.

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
  ┌─────────────────────────────────────────────────────────────────────────────────────┐
  │                 LÕI THUẦN HÀM OPENDESIGN (Pure std Rust 2024, Zero I/O)             │
  │                                                                                     │
  │  Step 1 Token Compiler : TOKEN_SCHEMA (4 layers) + Ant HSV 10-step + var() DFS lint │
  │  Step 2 Scene Graph    : Rc<DesignNode> ─▶ 2-Pass Auto-Layout ─▶ Figma IR + WCAG/Craft│
  │  Step 3 Huet Zipper    : NodeZipper (path-0-1-2) + 9-variant EditPatch + History<T> │
  │  Step 4 Codegen Guard  : emit_semantic_html + SafeRelPath + DeliverableSyntax       │
  │  Step 5 Prompt Monoid  : 8-layer PromptComposer + deref .od-skills + Deck Protocol  │
  │  Step 6 Critique Jury  : CritiqueStreamParser ─▶ reduce_critique ─▶ Ratchet M0..M3  │
  │  Step 7 Adapters & MCP : RuntimeAgentSpec (OpenCode/Pi/Claude/ACP) + SafeRead Retry │
  └─────────────────────────────────────────────────────────────────────────────────────┘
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

Để minh họa cơ chế khóa đồ thị `var(--*)`, bộ kiểm tra `detect_var_cycles` chạy DFS 3 màu (`White`, `Gray`, `Black`) trên mọi cạnh `var(--*)`, bắt gọn các vòng lặp tự tham chiếu như `--fg-2 -> --meta -> --fg-2`. Đoạn mã tối giản dưới đây cho thấy phép trộn màu và kiểm tra chu trình bằng Rust 2024 thuần:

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

Ngoài bố cục, một lượt `fold_node` khác thực hiện `lift_tokens` gom toàn bộ màu, họ font, cỡ chữ, bo góc và bóng đổ vào các `BTreeSet` tất định; đồng thời `lint_craft_and_wcag` giải chuỗi `var(--*)` về màu thực để tính độ chói tuyến tính sRGB WCAG 2.1 (yêu cầu `>= 4.5:1` cho chữ thường và `>= 3.0:1` cho chữ lớn `>= 18px`) và bắt các dấu hiệu AI-slop (`#6366f1`, emoji icon, `lorem ipsum`, dùng `var(--accent)` quá 2 lần).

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
- `SetText` trên một `Frame` nhiều thẻ con lồng nhau bị chặn bằng `PatchError::NestedMarkupClobber` (chỉ cho phép khi có đúng một lá văn bản duy nhất `find_sole_text_child_index`).
- `RemoveElement` chặn xóa gốc (`CannotDeleteRoot`) và chặn xóa phần tử hiển thị cuối cùng của thân tài liệu (`CannotDeleteLastChild`).
- `SetAttributes` cấm ghi đè bất kỳ thuộc tính nào mang tiền tố `data-od-*` (`ReservedHostAttribute`).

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
- **Độ ưu tiên & Stage giải tham chiếu:** `resolve_active_skill` ưu tiên kỹ năng do người dùng quản lý đè lên bản đóng gói sẵn cùng tên, và `stage_dereferenced_skill_manifest` tạo bản sao thực vào `.od-skills/<slug>-<hash8>/` (không dùng symlink) qua `SafeRelPath` để tác tử không sửa nhầm thư viện gốc.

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

Điểm tổng hợp dùng công thức `compute_composite` với trọng số v1 cố định (`designer: 0.0`, `critic: 0.4`, `brand: 0.2`, `a11y: 0.2`, `copy: 0.2`) và tự phân bổ lại tỷ lệ cho các giám khảo có mặt. Bộ giảm `reduce_critique` lưu dữ liệu từng vòng theo khóa `BTreeMap<u32, RoundBucket>` nên sự kiện trễ của vòng 1 không bao giờ ghi đè sang vòng 2, đồng thời khóa dính mọi pha kết thúc. Cuối cùng, `evaluate_rollout` tính trung bình có trọng số theo `total_runs` qua cửa sổ trượt ngày để quyết định giữ (`Hold`), thăng hạng (`Promote` `M0 -> M1 -> M2 -> M3` khi đủ ngày đạt `>= 90%` shipped và `>= 95%` clean parse), hoặc hạ cấp (`Demote` khi tụt dưới nửa ngưỡng `45%`).

### Step 7: Đặc tả `RuntimeAgentSpec` & Proxy `od mcp` phân biệt Đọc/Ghi

OpenDesign kết nối 27 CLI khác nhau không phải bằng 27 lớp kế thừa lồng ghép, mà bằng **bảng dữ liệu thuần `RuntimeAgentSpec`** (mô hình *Data Spec, Not a Class*). Mỗi mục chỉ khai báo `bin`, `stream_format`, `prompt_delivery`, các cờ cấu hình (`model_flag`, `reasoning_flag`, `resume_flag`, `cwd_flag`) và một hàm thuần `build_args(&self, &RuntimeContext) -> Vec<String>`. Toàn bộ 5 định dạng luồng (`OpenCodeJsonEvents`, `PiRpc`, `ClaudeStreamJson`, `AcpJsonRpc`, `Plain`) sau đó được `normalize_stream_line` quy về chung một kiểu tổng `NormalizedAgentEvent`.

Ở lớp `od mcp`, `McpDaemonProxy::call_tool` tách rạch ròi `McpToolMutability::SafeRead` (như `get_file`, `get_project`, `list_skills`, `search_files`) khỏi `McpToolMutability::MutatingWrite` (như `create_project`, `write_file`, `create_artifact`, `start_run`). Nếu lần gọi đầu gặp `DaemonTransportError::Unreachable`:
- Với `SafeRead`: proxy gọi `refresh_url()` sang cổng daemon mới và **tự động thử lại** (`retried: true`).
- Với `MutatingWrite`: nếu `recovered_url != first_url` (daemon vừa khởi động lại trong lúc ghi), proxy **tuyệt đối không phát lại** vì lệnh ghi cũ có thể đã kịp commit, mà trả về `McpCallOutcome::AmbiguousWrite` để người dùng/tác tử kiểm tra trạng thái trước khi hành động tiếp.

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

## 7. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp lên Production

Crate `code/ch119` giữ ranh giới **100% clean-room** để biên dịch thuần `std` không cần Internet, Node.js hay Figma Desktop:

- **Không có tiến trình con & không mạng:** Mọi stream từ OpenCode/Pi/Claude và phản hồi daemon MCP đều chạy qua dữ liệu tổng hợp và `MockDaemonTransport`.
- **Không trình duyệt sandbox `iframe` hay giải mã nhị phân `.fig`:** Chế độ `Edit` thao tác trực tiếp trên cây `Rc<DesignNode>` thay cho DOM của `srcDoc` và mô hình hóa Figma Capture IR JSON v1 thay cho giải nén ZIP + `kiwi-schema`.
- **Độ dài thực tế của file thuần `std`:** Để biến thành dịch vụ sản xuất thật, chỉ cần giữ nguyên toàn bộ Lõi Thuần Hàm trong `code/ch119` và nối các Vỏ Mệnh Lệnh sau:
  1. Thay `MockDaemonTransport` bằng client HTTP/Unix-socket (`reqwest` hoặc `hyper`) trỏ tới cổng daemon cục bộ động và lưu DB qua SQLite (`rusqlite`) có kiểm tra `O_NOFOLLOW` khi ghi tệp artifact.
  2. Nối `RuntimeAgentSpec::build_args` vào `std::process::Command` kèm đọc từng dòng `BufReader` bất đồng bộ để đẩy thẳng vào `normalize_stream_line` và `CritiqueStreamParser`.
  3. Gắn bộ phân tích CSS/HTML thực thụ (`lightningcss` / `html5ever` / `oxc_parser`) sau cùng giao diện chẩn đoán của `TokenSet::validate` và `check_deliverable_syntax`.

---

## 8. Bảng tra cứu lỗi biên dịch `rustc`/`clippy` & lỗi thiết kế thường gặp

| Triệu chứng / Thông báo lỗi | Nguyên nhân gốc rễ | Cách sửa chuẩn trong Rust 2024 |
|---|---|---|
| `error[E0596]: cannot borrow ... as mutable, as it is a captured variable in a Fn closure` | Truyền closure `Fn` biến đổi biến `BTreeSet` bên ngoài vào hàm gấp `fold_node` | Trả thẳng `BTreeSet` từ đại số truyền cho `fold_node` và gộp các tập con lại — giữ phép gấp thuần hàm 100% |
| `error[E0716]: temporary value dropped while borrowed` | Truyền trực tiếp `&[item]` tạm thời vào hàm trả về tham chiếu `&SkillPackage` | Gán lát cắt vào biến cục bộ (`let list = [item];`) trước khi gọi hàm mượn |
| `clippy::manual_clamp` / `clippy::manual_flatten` / `clippy::manual_strip` | Tự viết `if v > 1.0`, `for opt in ... { if let Some(x) = opt }`, hoặc `rest[4..]` sau `starts_with` | Dùng `.clamp(0.0, 1.0)`, `.into_iter().flatten()` và `if let Some(s) = rest.strip_prefix(...)` |
| Nút chữ trắng trên `#1677ff` rớt kiểm tra WCAG AA | `#ffffff` trên `#1677ff` đạt `4.10:1`, nhỏ hơn chuẩn `4.5:1` cho cỡ chữ `16px` | Dùng cỡ chữ lớn (`>= 18px`, ngưỡng `3.0:1`) cho nút CTA hoặc chọn sắc tối hơn trong thang màu (`palette[6]` `#0958d9`) |
| Sự kiện `Critique Theater` vòng cũ làm hỏng điểm vòng đang chạy | Lưu mảng tuyến tính `rounds.last_mut()` thay vì tra cứu theo khóa vòng | Dùng `BTreeMap<u32, RoundBucket>` và pha kết thúc dính trong `reduce_critique` |
| Proxy `od mcp` tạo hai dự án trùng nhau khi daemon restart | Tự động retry mọi công cụ khi gặp lỗi mất kết nối TCP | Tách `McpToolMutability::{SafeRead, MutatingWrite}`; chỉ retry `SafeRead`, còn `MutatingWrite` trả `AmbiguousWrite` |

---

## 9. Bài tập thực hành (Kèm Gợi ý & Lời giải khớp API Crate)

### Bài 1 — Kiểm chứng hợp đồng `TOKEN_SCHEMA` 4 tầng, chu trình `var(--*)` & bảng màu Ant HSV

Viết hàm `pub fn exercise_step1_tokens_and_hsv_cycle() -> Result<(), Box<dyn std::error::Error>>`:
1. Sinh `DerivedTokens` từ `SeedToken::default_light("default")` cho cả `ThemeAlgorithm::Default` và `ThemeAlgorithm::Compact`; xác nhận màu `primary` trùng khớp nhau hoàn toàn, `spacing_scale` của `Compact` là `[4, 8, 8, 12, 16, 16, 24, 32]`, và bảng màu sáng tại chỉ số 5 là `"#1677ff"`.
2. Xây `TokenSet` từ `DerivedTokens` ánh sáng và xác nhận `validate(&BrandExtensionAllowlist::opendesign_defaults(), None).ok == true`.
3. Cố tình sửa `--fg-2` thành `"var(--meta)"` và `--meta` thành `"var(--fg-2)"`, sau đó thêm 3 lần `var(--accent)` trong chuỗi markup truyền vào `validate`; chứng minh `report.ok == false`, danh sách lỗi có thông báo chu trình, và `report.accent_usage_count == 3`.

<details><summary>Gợi ý</summary>

Dùng `SeedToken::default_light`, `derive_tokens`, `TokenSet::from_derived`, và chỉnh trực tiếp hai khóa trong `token_set.bindings` bằng `get_mut`. Truyền một đoạn HTML chứa ba thuộc tính `var(--accent)` làm tham số thứ hai của `validate`.

</details>

<details><summary>Lời giải</summary>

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

<details><summary>Gợi ý</summary>

Dùng `Rc::new(DesignNode::Frame { ... })` cùng `AutoLayout::default()` và `NodeStyle::default()`, rồi duyệt `issues.iter().any(|i| i.code == ...)` trên kết quả `lint_craft_and_wcag`.

</details>

<details><summary>Lời giải</summary>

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

<details><summary>Gợi ý</summary>

Dùng `Rc::ptr_eq(&doc0.root.children()[2], &doc1.root.children()[2])` để xác nhận không cấp phát lại nhánh anh em khi vá `"path-1"`.

</details>

<details><summary>Lời giải</summary>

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

<details><summary>Gợi ý</summary>

Dựng `BTreeMap<String, String>` cho `check_deliverable_syntax` với `DeliverableLimits::default()`, và tạo `DesignSystemPkg` mẫu tối giản khi gọi `compose_system_prompt`.

</details>

<details><summary>Lời giải</summary>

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

<details><summary>Gợi ý</summary>

Dùng `split_at(stream.len() / 2)` để cắt luồng Critique thành 2 chunk trước khi gọi `feed_chunk` + `finish`, và tách riêng một chuỗi sự kiện khác chưa `Ship` để kiểm chứng cô lập vòng 1 và vòng 2.

</details>

<details><summary>Lời giải</summary>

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

## 10. Tóm tắt, Checklist hoàn thành & Nguồn tham chiếu

- **Hợp đồng 4 tầng & HSV Brand Engine:** `TOKEN_SCHEMA` giữ chặt các lớp `A1`/`A2`/`B-slot`/`C-extension`, suy diễn thang màu 10 bậc Ant Design tất định cho cả `Default`, `Dark` và `Compact`, bắt vòng lặp `var(--*)` và giới hạn `var(--accent) <= 2`.
- **Cây cảnh `Rc<DesignNode>` & Huet Zipper:** Catamorphism `fold_node` giải Auto-Layout 2 lượt, rút trích token, kiểm tra WCAG AA + anti-AI-slop, và `NodeZipper` thực thi 9 biến thể `EditPatch` cùng `History<DesignDoc>` bất biến chia sẻ cấu trúc.
- **Bảo vệ sản phẩm & Prompt Monoid:** `SafeRelPath` chặn duyệt ngược thư mục, `check_deliverable_syntax` kiểm cân bằng HTML/JS, và `PromptComposer` 8 tầng giữ nguyên `data-od-deck-protocol="1"` xuyên suốt mọi nhánh chiến lược.
- **Critique Theater & Adapter an toàn:** `CritiqueStreamParser` và `reduce_critique` cô lập từng vòng qua `BTreeMap`, khóa pha kết thúc dính và đánh giá `evaluate_rollout` ratchet; `RuntimeAgentSpec` chuẩn hóa 5 định dạng CLI và `McpDaemonProxy` cấm phát lại `MutatingWrite` khi daemon khởi động lại.

### Checklist hoàn thành khi tự kiểm thử

- [ ] `cargo fmt --manifest-path code/Cargo.toml --check` xanh sạch.
- [ ] `RUSTFLAGS="-D warnings" cargo clippy --manifest-path code/Cargo.toml -p ch119 --all-targets --locked -- -D warnings` đạt 0 cảnh báo.
- [ ] `RUSTFLAGS="-D warnings" cargo test --manifest-path code/Cargo.toml -p ch119 --locked` pass toàn bộ 46 unit tests.
- [ ] `python3 scripts/check-book-code.py --chapters 119` biên dịch sạch cả 5 lời giải trong `mod sol`.
- [ ] `python3 scripts/check-katex.py --chapters 119` báo 0 lỗi KaTeX, `scripts/check-docs.py` và `./scripts/build-book.sh` xanh không cảnh báo.

### Nguồn mã nguồn thật & đọc tiếp

- [`nexu-io/open-design` (`de4359c6ee6b4f36f9585b7d6c146e26ccb7f2bf`)](https://github.com/nexu-io/open-design): các tệp tham chiếu trực tiếp `packages/contracts/src/design-systems/token-schema.ts`, `packages/contracts/src/critique.ts`, `packages/contracts/src/prompts/deck-framework.ts`, `apps/daemon/src/brands/engine/{palette,derive}.ts`, `apps/daemon/src/design-systems/token-contract.ts`, `apps/daemon/src/artifacts/{manifest,deliverable-syntax}.ts`, `apps/daemon/src/critique/{parsers/v1,scoreboard,ratchet}.ts`, `apps/daemon/src/runtimes/{types,defs/opencode,defs/pi}.ts`, `apps/daemon/src/mcp.ts`, `apps/web/src/edit-mode/{types,source-patches,bridge}.ts`, `apps/web/src/components/Theater/state/reducer.ts`, `figma-plugin/IR.md`, `craft/anti-ai-slop.md`, `docs/{prompt-composition,skills-protocol}.md`.
- [W3C WCAG 2.1 Contrast (Minimum)](https://www.w3.org/TR/WCAG21/#contrast-minimum): công thức tuyến tính hóa sRGB và tỷ lệ tương phản `4.5:1` / `3.0:1`.

Chương trước: [Chương 118 — OpenSEO](chuong_118.md) · Chương tiếp theo: [Chương 120 — Đại Dự Án Tích Hợp III](chuong_120.md). Đọc tiếp toàn cảnh giáo trình tại [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).
