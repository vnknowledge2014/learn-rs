# Chương 114: Xây Dựng Oh-My-OpenCode Từ Đầu — Định Tuyến Danh Mục, Hook Kleisli 5 Tầng, Cổng Lũy Đẳng & Vòng Lặp Bền Bỉ (Building Oh-My-OpenCode from Scratch: Category Routing, Kleisli Hooks & Continuation Loops)

> **Phạm vi clean-room & nguồn kiến trúc:** chương này tái dựng có chọn lọc kiến trúc điều phối đa tác tử của dự án mã nguồn mở **Oh-My-OpenCode** (`code-yeongyu/oh-my-openagent`, phiên bản `v5.1.101`, commit `f6fa4db30c3f41d82b9fa14d2bd9dd31355a0690`) bằng **Rust 2024 thuần `std`**, `#![forbid(unsafe_code)]`, hoàn toàn không phụ thuộc ngoài (`[dependencies]` trống). Toàn bộ crate `code/ch114` (`mini-omo`) chạy **100% offline và tất định** trên `BTreeMap`/`BTreeSet`, đồng hồ ảo và hệ thống tệp ảo trong bộ nhớ — tuyệt đối không mở socket, không gọi API LLM thật, không đọc tệp hay biến môi trường thật của máy chủ.

---

## 1. Giới thiệu, phạm vi clean-room & mục tiêu học tập

Ở Chương 113, chúng ta đã dựng xong lõi máy chủ sự kiện và chính sách quyền của **OpenCode** — nền móng nơi các phiên làm việc và công cụ vận hành. Nhưng một bộ khung tác tử (agent harness) đơn lẻ khi bước vào dự án lớn sẽ nhanh chóng đụng phải 5 căn bệnh cố hữu của điều phối đa tác tử ngoài đời thực:

1. **Leo thang đặc quyền qua cấu hình dự án:** một kho mã lạ gửi kèm cấu hình dự án ghi đè danh sách biến môi trường được phép truyền cho máy chủ MCP (`mcp_env_allowlist`) hoặc tham số khởi chạy trình duyệt.
2. **Định tuyến mô hình âm thầm hạ cấp:** một tác vụ đòi hỏi suy luận sâu (`ultrabrain`) lặng lẽ rơi xuống mô hình nhanh giá rẻ khi danh mục nhà cung cấp gặp trục trặc, làm suy sụp chất lượng đầu ra.
3. **Vá tệp sai lệch số dòng & xung đột đồng thời:** mô hình sửa tệp theo số dòng cũ sau một lần chèn dòng trước đó, hoặc hai hook (`TaskCompleted` và `SessionIdle`) cùng quan sát thấy phiên rảnh rồi bơm trùng lời nhắc tiếp nối.
4. **Vòng lặp gọi công cụ mất kiểm soát & mất trạng thái sau sự cố:** tác tử con lặp lại đúng một lệnh đọc tệp hàng chục lần, hoặc quá trình chạy đồ thị nhiệm vụ (DAG) sập giữa chừng làm mất dấu vết các nút đã xong.
5. **Tác nhân lập kế hoạch phá luật sửa mã nguồn trực tiếp:** tác tử chuyên lập chiến lược (`Prometheus`) tự ý sửa thẳng tệp `.rs` thay vì chỉ xuất kế hoạch Markdown có kiểm duyệt.

**Oh-My-OpenCode** giải quyết trọn bộ 5 bài toán này bằng một kiến trúc plugin 5 tầng hook, 11 tác tử chuyên biệt, 9 danh mục định tuyến và các máy trạng thái bền bỉ. Trong chương này, ta chưng cất tinh hoa đó thành mô hình **Lõi Thuần Hàm / Vỏ Mệnh Lệnh (Functional Core / Imperative Shell)** bằng Rust 2024, kế thừa trực tiếp nền tảng vị nhóm, hàm tử áp dụng, phép ghép Kleisli và Typestate từ Chương 13–20 cũng như kỹ nghệ vòng lặp tác tử từ Chương 86–91 và Chương 113.

### Mục tiêu học tập đo được

Sau khi hoàn tất chương này và chạy toàn bộ 44 bài kiểm thử đơn vị trong `code/ch114`, bạn có thể:

1. Thiết kế cấu trúc cấu hình phân tầng `ConfigLayer` thỏa mãn hai luật **Vị nhóm (Monoid)** (kết hợp và phần tử đơn vị), kèm chứng nhận kiểu bọc `ProjectSafeLayer` (*Parse, Don't Validate*) tước bỏ các khóa đặc quyền người dùng (`USER_ONLY_KEYS`) và khóa ô nhiễm nguyên mẫu (`UNSAFE_OBJECT_KEYS`).
2. Cài đặt đường ống định tuyến thuần hàm `resolve_model` cho **11 tác tử** và **9 danh mục** với kiểu `Provenance`, cổng lọc nghiêm ngặt `ModelGate` (từ chối hạ cấp cho `ultrabrain`, `deep-low`, `deep-high`, `writing`), cùng bộ phân loại lỗi cho hai cơ chế dự phòng chủ động và phản ứng.
3. Cài đặt **Hashline v1** từ số không: hàm băm thuần `xxh32`, bảng từ điển 256 token `HASHLINE_DICT`, quy tắc tách seed `0` (dòng có chữ/số) và seed `line_number` (dòng trống/dấu ngoặc), kiểm chứng lô theo kiểu **Hàm tử áp dụng (Applicative)** gom đủ mọi neo sai trước khi vá nguyên tử từ dưới lên.
4. Dựng chuỗi hook 5 tầng bằng phép ghép nội biến **Kleisli** trên `HookVerdict<T>` (`Continue | ShortCircuit | Deny`), cưỡng chế `prometheus-md-only`, `no-hephaestus-non-gpt`, `write-existing-file-guard` và `tool-output-truncator`.
5. Vận hành bể cấp phát đồng thời 3 tầng `ConcurrencyPool` (bàn giao FIFO qua cờ `settled`) và cổng lũy đẳng `PromptGateState` chứng minh mọi làn sóng sự kiện đồng thời (`TaskCompleted` + `SessionIdle` + `SessionError`) gộp lại thành **tối đa một** lệnh phát đi.
6. Xây dựng bộ giảm thuần `step_background` kèm cầu dao 20 lần `ToolCallWindow`, máy trạng thái Typestate `PlanWork<S>` qua cổng `Momus`, máy trạng thái `Boulder` & `RalphGoalMachine`, bộ phát lại nhật ký WAL DAG (`replay_wal`), cùng bộ khớp mẫu cấu trúc AST-Grep và bộ giảm đổi tên ký hiệu LSP an toàn va chạm.

---

## 2. Hình tượng hóa đời sống: Trung tâm Phẫu thuật & Dây chuyền Xưởng Đa Chuyên khoa

Hãy hình dung một bệnh viện tuyến cuối vận hành hoàn toàn theo quy trình số hóa thay vì ghi giấy truyền miệng:

- **Sổ quy chế phân tầng (`ConfigLayer` + `ProjectSafeLayer`):** Nội quy phòng mổ (tầng người dùng) quy định loại thuốc gây mê nào được phép lưu trong kho. Một hồ sơ bệnh án chuyển từ tuyến dưới lên (tầng dự án) được phép ghi chú thói quen dị ứng, nhưng **bộ phận tiếp nhận tước ngay mọi dòng tự cấp quyền mở kho thuốc gây mê** trước khi kẹp vào bệnh án chính.
- **Điều phối viên & 9 bàn mổ chuyên khoa (`AgentKind` + `CategoryKind` + `ModelGate`):** Bệnh nhân chấn thương sọ não (`ultrabrain`) chỉ được đưa vào phòng có bác sĩ phẫu thuật thần kinh đúng chuyên khoa (`gpt-6.2-astra`). Nếu phòng đó bận hoặc mất điện, hệ thống **từ chối phẫu thuật** thay vì đẩy bệnh nhân sang phòng khám cảm cúm cho xong việc.
- **Nhãn niêm phong từng dòng hồ sơ (`Hashline` `LINE#ID`):** Trước khi bác sĩ chỉnh sửa chỉ định ở dòng 14, hệ thống bắt buộc phải đọc kèm mã băm 2 ký tự gắn tại dòng 14 (ví dụ `14#VK`). Nếu điều dưỡng vừa chèn thêm 2 dòng phía trên khiến dòng 14 trôi xuống dòng 16, mã neo cũ lập tức bị bác bỏ hàng loạt trước khi đụng dao kéo.
- **5 trạm kiểm tra an ninh liên hoàn (`HookChain`):** Mỗi hành động đều đi qua 5 trạm từ đầu tới cuối. Chỉ cần trạm 1 phát hiện bác sĩ tư vấn dinh dưỡng (`Prometheus`) cầm dao mổ (ghi tệp `.rs`), hay bác sĩ `Hephaestus` dùng sai bộ dụng cụ không phải họ GPT, trạm gác đóng cửa (`Deny`) ngay lập tức.
- **Chuông gọi kíp trực có khóa chốt (`ConcurrencyPool` + `PromptGateState`):** Nếu cả máy đo nhịp tim, cảm biến huyết áp và y tá trực cùng bấm chuông báo ca mổ vừa xong trong cùng một mili-giây, khóa liên động chỉ phát **đúng một** lệnh gọi kíp trưởng và giữ cửa chốt suốt khoảng nghỉ ngắn (`post_dispatch_hold_ms`). Nếu một robot xét nghiệm lặp đi lặp lại đúng một thao tác soi kính 20 lần liên tiếp, cầu dao tự ngắt để tránh kiệt tài nguyên.

```text
  [ Tầng User ] ──┐
                  ├──(sanitize_project_layer)──▶ ConfigLayer Monoid ──▶ SkillScope (4 > 3 > 2 > 1)
  [ Tầng Project ]┘
                                                        │
                                                        ▼
  Prometheus (.omo/*.md) ──▶ Momus Review ──▶ PlanWork<Approved> ──▶ DagCheckpoint (WAL Frontier)
        │                                                                      │
   HookChain 5 Tầng                                                   ConcurrencyPool (3 tầng FIFO)
   (Session → ToolGuard → Transform → Continuation → Skill)                    │
        │                                                                      ▼
        └──▶ Hashline LINE#ID + AST-Grep/LSP ◀── Sisyphus-Junior ◀── BackgroundManager (Breaker 20)
                                                        │
                                                        ▼
                                             PromptGateState (<= 1 Wake) ──▶ RalphGoal + Oracle Gate
```

---

## 3. Bóc tách mã nguồn thật & bản chất Lập trình hàm

Khi đối chiếu trực tiếp kho mã nguồn `code-yeongyu/oh-my-openagent` (`v5.1.101`, commit `f6fa4db30c3f41d82b9fa14d2bd9dd31355a0690`), toàn bộ kiến trúc plugin `packages/omo-opencode/src/` và 20 gói lõi Pure TypeScript bộc lộ rõ các cấu trúc đại số ẩn bên dưới lớp mã bất đồng bộ:

| Thành phần thật trong `oh-my-openagent` | Tệp / Biểu tượng gốc đã kiểm tra | Chuyển hóa sang Rust 2024 + Lập trình hàm (`code/ch114`) |
|---|---|---|
| Hợp nhất cấu hình & lọc khóa nguy hiểm | `packages/omo-config-core/src/loader/merge.ts` (`mergeOmoConfigRecords`, `isUnsafeObjectKey`), `packages/omo-opencode/src/config/validate.ts` (`mcp_env_allowlist`) | `ConfigLayer` Monoid (kết hợp thiên phải, đơn vị `empty()`) + `ProjectSafeLayer` Newtype witness qua `sanitize_project_layer` |
| Thứ tự ưu tiên kỹ năng | `packages/skills-loader-core/src/tools/skill/scope-priority.ts` (`SCOPE_PRIORITY`, `sortByScopePriority`) | `SkillScope` toàn phần `Project(4) > User(3) > Workspace(2) > Builtin(1)` + `resolve_skills` bất biến hoán vị |
| 11 tác tử & 9 danh mục định tuyến | `packages/omo-opencode/src/agents/builtin-agents.ts`, `tools/delegate-task/builtin-categories.ts` (`categoryGateServedModels`), `packages/model-core/src/model-resolution-pipeline.ts` (`resolveModelPipeline`) | Enum đóng `AgentKind` (11), `CategoryKind` (9), `resolve_model` thuần hàm kèm `Provenance`, `filter_catalog_by_gate` & `ModelGate` |
| Phân loại lỗi & fallback 2 hệ | `packages/model-core/src/runtime-fallback-error-classifier.ts` (`classifyRuntimeFallbackError`), `hooks/model-fallback`, `hooks/runtime-fallback` | `FallbackErrorKind`, `classify_runtime_error`, `is_retryable_error`, `ProactiveFallbackController`, `reactive_fallback_next` |
| Vá tệp neo băm nội dung | `packages/hashline-core/src/{constants.ts,xxhash32.ts,hash-computation.ts,validation.ts,edit-operations.ts}` (`HASHLINE_DICT`, `computeLineHash`, `validateLineRefs`, `applyHashlineEdits`) | `xxh32` thuần + bảng 256 thẻ `HASHLINE_DICT` + `compute_line_hash` + `validate_hash_edits` (Applicative) + `apply_hashline_edits` từ dưới lên |
| Chuỗi 5 tầng lifecycle hooks | `packages/omo-opencode/src/create-hooks.ts`, `hooks/{prometheus-md-only,no-hephaestus-non-gpt,tool-output-truncator}` | `HookTier` + `HookVerdict<T>` (`bind_same` Kleisli endomorphism) + `run_hook_chain` |
| Bể đồng thời & Cổng prompt bất đồng bộ | `packages/omo-opencode/src/features/background-agent/concurrency.ts` (`ConcurrencyManager`), `packages/utils/src/prompt-async-gate/` (`dispatchAfterSessionIdle`, `finishPromptReservation`) | `ConcurrencyPool` FIFO 3 tầng (cờ `settled`) + `PromptGateState` (`reservations`, `recent_dispatches`, rollback trạng thái lạc quan) |
| Trình quản lý nền & cầu dao | `packages/omo-opencode/src/features/background-agent/{manager.ts,loop-detector.ts,constants.ts}` (`ToolCallWindow`, `DEFAULT_CIRCUIT_BREAKER_CONSECUTIVE_THRESHOLD = 20`) | Reducer thuần `step_background(BgState, BgEvent) -> (BgState, Vec<BgEffect>)` + `ToolCallWindow::record_call` |
| Vòng lặp bền bỉ & WAL DAG | `packages/boulder-state/src/types.ts`, `hooks/{atlas,ralph-loop,goal}`, `packages/senpi-task/src/dag/{journal.ts,scheduler-frontier.ts}` | Typestate `PlanWork<S>`, `BoulderState`, `step_ralph_goal`, `replay_wal` (lũy đẳng bỏ qua lặp lại) + `admit_ready_frontier` |
| Khớp cấu trúc & đổi tên ký hiệu | `packages/ast-grep-mcp/src/pattern-hints.ts`, `packages/lsp-core/src/tools/{definitions.ts,rename.ts,symbols.ts}` | `ast_grep_search` / `ast_grep_rewrite` (ràng buộc đồng nhất biến mẫu) + `LspWorkspace` an toàn va chạm |

Một điểm tinh tế đáng chú ý trong mã nguồn gốc: trong `merge.ts` của TypeScript, nếu một khóa bất kỳ bị đổi kiểu qua 3 lớp `Object` rồi `Scalar` rồi `Object`, phép gộp động không phải lúc nào cũng kết hợp (`(O1 ◇ S) ◇ O2 = O2` khác với `O1 ◇ (S ◇ O2) = O1 ◇ O2`). Khi chuyển sang Rust định kiểu tĩnh ở Chương 114, từng trường của `ConfigLayer` có kiểu cố định — `Option<T>` là Monoid `Last<T>`, `BTreeMap<K, V>` hợp nhất từng khóa, `BTreeSet<T>` hợp nhất tập — nên tính kết hợp trở thành **định lý đúng với mọi đầu vào**.

---

## 4. Mô hình dữ liệu & Bất biến trước thuật toán

### 4.1 Biên tin cậy `ProjectSafeLayer` (*Parse, Don't Validate*)

Thay vì để hàm hợp nhất kiểm tra cờ `"đây là cấu hình dự án"` bằng câu lệnh `if` rải rác lúc chạy, Rust cho phép khóa chặt biên bảo mật ngay trong hệ thống kiểu:

```rust
pub struct ProjectSafeLayer(ConfigLayer); // Trường bên trong giữ riêng tư

impl ProjectSafeLayer {
    pub fn as_layer(&self) -> &ConfigLayer {
        &self.0
    }
}

pub fn sanitize_project_layer(mut raw: ConfigLayer) -> ProjectSafeLayer {
    raw.mcp_env_allowlist = None;
    raw.playwright_mcp_args = None;
    raw.custom_flags.retain(|key, _| {
        !USER_ONLY_KEYS.contains(&key.as_str())
            && !UNSAFE_OBJECT_KEYS.contains(&key.as_str())
            && !key.ends_with(".playwright_mcp_args")
    });
    ProjectSafeLayer(raw)
}
```

Hàm `compose_config_layers` nhận tham số `&ProjectSafeLayer` chứ không nhận `&ConfigLayer` cho tầng dự án. Do đó mọi đường đi cố tình đưa cấu hình dự án thô vào hệ thống đều bị trình biên dịch `rustc` chặn đứng ngay lúc biên dịch.

### 4.2 Đại số phán quyết `HookVerdict<T>` và Phép ghép Kleisli nội biến

Trong TypeScript, các hook tự gọi nhau hoặc đột biến đối tượng `output` tại chỗ, khiến rất khó kiểm chứng khi nào hook sau còn được chạy. Ta mô hình hóa kết quả hook bằng kiểu tổng 3 nhánh:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookVerdict<T> {
    Continue(T),
    ShortCircuit(T),
    Deny(String),
}
```

Tại sao phép ghép chuỗi hook dùng `bind_same(self, f: impl FnOnce(T) -> Self) -> Self` thay vì `bind<U>` tổng quát? Bởi nhánh `ShortCircuit(val)` mang theo một giá trị kiểu `T` nhưng phải **dừng chuỗi và không gọi hàm `f`**. Với phép nội biến `T -> HookVerdict<T>`, `ShortCircuit(val)` giữ nguyên `val` đi ra khỏi ống dẫn trong một bước duy nhất, không cần hàm chuyển đổi giả tạo và thỏa mãn đầy đủ 3 luật Monad (đơn vị trái, đơn vị phải và kết hợp).

### 4.3 Máy trạng thái Typestate `PlanWork<S>`

Kế hoạch chiến lược từ `Prometheus` không bao giờ được phép nhảy thẳng vào pha thực thi `Boulder` nếu thiếu con dấu duyệt từ `Momus` (bắt buộc đủ đồ thị phụ thuộc, các sóng song song và tiêu chí kiểm định QA). Kiểu `PlanWork<S>` dùng 4 nhãn rỗng `Draft`, `Approved`, `Executing`, `Completed` cùng `PhantomData<S>`:

```text
  PlanWork<Draft> ──[approve_with_momus(MomusReview)]──▶ PlanWork<Approved>
                                                               │
                                                        [start_boulder]
                                                               ▼
  PlanWork<Completed> ◀──[finalize(final_wave_approved)]── PlanWork<Executing>
```

Không một lời gọi nào ở bên ngoài có thể gọi `complete_task` trên `PlanWork<Draft>` hay gọi `finalize` khi chưa qua `MomusReview` — mọi chuyển trạng thái sai bị loại trừ ở tầng kiểu tĩnh (zero-cost lúc chạy).

---

## 5. Xây dựng từng bước từ số không (Bước 1 → Bước 8)

Toàn bộ mã nguồn của chương nằm trong tệp duy nhất `code/ch114/src/main.rs` gồm 8 bước kiến trúc liên hoàn:

| Bước | Thành phần chính trong `code/ch114/src/main.rs` | Nhiệm vụ cốt lõi & Bất biến bảo vệ |
|---|---|---|
| **Bước 1** | `ConfigLayer`, `ProjectSafeLayer`, `SkillScope`, `resolve_skills` | Monoid hợp nhất cấu hình nhiều tầng, lọc `UNSAFE_OBJECT_KEYS`/`USER_ONLY_KEYS`, di trú `ralph_loop` sang `goal`, giải quyết kỹ năng theo `Project(4) > User(3) > Workspace(2) > Builtin(1)` |
| **Bước 2** | `AgentKind` (11), `CategoryKind` (9), `resolve_model`, `ModelGate`, `classify_runtime_error` | Định tuyến 6 bậc ưu tiên kèm `Provenance`, cổng nghiêm ngặt chặn hạ cấp, phân loại lỗi 429/5xx vs `ContextOverflow` |
| **Bước 3** | `xxh32`, `HASHLINE_DICT`, `compute_line_hash`, `validate_hash_edits`, `apply_hashline_edits` | Gắn thẻ `LINE#ID`, seed `0` vs `line_number`, gom mọi neo lệch kiểu Applicative, vá từ dưới lên chống dịch dòng |
| **Bước 4** | `HookTier`, `HookVerdict<T>`, `run_hook_chain`, `default_omo_hooks` | Chuỗi Kleisli 5 tầng (`Session` → `ToolGuard` → `Transform` → `Continuation` → `Skill`), kiểm `prometheus-md-only` & `no-hephaestus-non-gpt` |
| **Bước 5** | `ConcurrencyPool`, `PromptGateState` | Giới hạn đồng thời 3 tầng (`model -> provider -> 5`), cờ `settled` chống race khi hủy waiter, cổng lũy đẳng gộp nhiều wake đồng thời thành `<= 1` |
| **Bước 6** | `ToolCallWindow`, `BgState`, `step_background` | Bộ giảm thuần tác vụ nền, chuỗi thử lại fallback, timeout 45 phút, cầu dao ngắt mạch ở đúng lần gọi giống nhau thứ 20 |
| **Bước 7** | `PlanWork<S>`, `BoulderState`, `step_ralph_goal`, `replay_wal`, `ast_grep_*`, `LspWorkspace` | Typestate kiểm duyệt kế hoạch, hạ cấp work treo, vòng lặp `Ralph`→`Goal` qua cổng `Oracle`, phục hồi WAL DAG, khớp/đổi tên AST-Grep & LSP |
| **Bước 8** | `MockOmoHost`, `E2eSimulationReport`, `main()` | Vỏ mệnh lệnh chạy toàn trình kịch bản từ lúc lập kế hoạch đến khi kết thúc hoàn toàn tất định, kiểm tra dấu vân tay khớp từng bit |

### 5.1 Bước 1 & Bước 2 — Hợp nhất cấu hình Monoid và Cổng mô hình nghiêm ngặt

Trong `ConfigLayer`, phép gộp lồng nhau cho `agents` và `categories` dùng hàm bậc cao `merge_named_map` tái sử dụng chung trên `BTreeMap<String, V>` để không bao giờ trùng lặp logic. Khi tầng dự án qua `sanitize_project_layer`, các trường đặc quyền bị đặt về `None`, nên khi gộp vào tầng người dùng (`user.merge(project.as_layer())`), danh sách `mcp_env_allowlist` của người dùng được bảo toàn nguyên vẹn.

Ở đường ống `resolve_model`, thứ tự ưu tiên 6 bậc đi qua: `ui_selected_model` (chỉ áp dụng cho tác tử `Primary`) → `user_model` (kế thừa `variant` khớp trong `fallback_chain`) → `category_default_model` → `user_fallback_models` → `fallback_chain` (đã lọc qua `filter_catalog_by_gate`) → `system_default_model`. Riêng 4 danh mục `ultrabrain`, `deep-low`, `deep-high`, `writing` đặt `requires_any_model = true`, nên nếu danh mục hiện hành chỉ có mô hình nhanh (như `openai/gpt-6.2-sol-fast`), hàm bắt buộc trả về `RoutingError::GateRefused` thay vì tự ý mượn `system_default_model`.

### 5.2 Bước 3 — Băm dòng `Hashline` v1 & Kiểm chứng Applicative

Thuật toán `compute_line_hash(line_number, content)` chuẩn hóa dòng bằng cách bỏ `\r` và cắt khoảng trắng cuối dòng (`trim_end()`), nhưng giữ nguyên thụt lề đầu dòng. Sau đó nó kiểm tra xem dòng có chứa ký tự chữ hoặc số Unicode nào hay không:

- Nếu có (dòng mã có ý nghĩa): dùng `seed = 0` để dòng vẫn giữ nguyên mã băm khi di chuyển vị trí nếu nội dung không đổi.
- Nếu không (dòng trống hoặc dòng chỉ có dấu ngoặc `{}`): dùng `seed = line_number as u32` để hai dòng đóng ngoặc giống hệt nhau ở dòng 1 và dòng 2 mang chữ ký khác biệt.

Một hệ quả thú vị của Hashline v1 khi nén băm `xxh32` 32-bit xuống một byte (256 ô trong `HASHLINE_DICT`) là hiện tượng va chạm ngày sinh ở 8 bit thấp: ví dụ trên chuỗi rỗng `""`, `xxh32(b"", 1) = 0x0b2cb792` và `xxh32(b"", 2) = 0x7a109d92` khác nhau ở giá trị 32-bit nhưng cùng kết thúc bằng `0x92` (ô 146 = `"KM"`), trong khi dòng 2 và dòng 3 cho kết quả khác hẳn (`"KM"` vs `"YH"`). Vì vậy khi viết kiểm thử đối chiếu quy mô byte, ta luôn kiểm tra cả tính khác biệt của băm 32-bit gốc lẫn cặp dòng cụ thể.

Khi `apply_hashline_edits` nhận một lô nhiều lệnh sửa, hàm thực hiện tuần tự 4 pha thuần túy: (1) khử trùng lặp các lệnh giống nhau, (2) chạy `validate_hash_edits` duyệt **toàn bộ** neo trong lô để gom đủ mọi `HashMismatch` thành `Err(HashlineError::StaleAnchors(vec))` (hợp nhất lỗi kiểu Applicative thay vì dừng ngay ở lỗi đầu tiên), (3) phát hiện các dải chồng lấn (`OverlappingRanges`), và (4) sắp xếp giảm dần theo số dòng (`line DESC`) để sửa từ dưới lên trên mà không làm dịch số dòng phía trên.

### 5.3 Bước 4 & Bước 5 — Chuỗi Hook Kleisli, Hàng đợi FIFO `settled` & Cổng `PromptGateState`

Mọi hook trong `default_omo_hooks()` đều có chữ ký `fn(HookInvocation) -> HookVerdict<HookInvocation>`. Bộ thực thi `run_hook_chain` sắp xếp hook theo `HookTier` tăng dần (`1..=5`), bỏ qua các hook nằm trong `disabled_hooks`, rồi gấp qua `bind_same`:

- Tầng `Session`: `no-hephaestus-non-gpt` chặn `Hephaestus` nếu `resolved_model` không bắt đầu bằng `gpt-`; `prometheus-md-only` chặn `Prometheus` ghi ra ngoài thư mục `.omo/` hoặc khác đuôi `.md`.
- Tầng `ToolGuard`: `write-existing-file-guard` bắt buộc đọc tệp trước khi ghi đè; `plan-format-validator` yêu cầu tệp kế hoạch của `Prometheus` phải có thẻ `<plan>` và `</plan>`; `tool-output-truncator` cắt ngắn đầu ra vượt quá `max_output_chars`.
- Tầng `Transform` → `Continuation` → `Skill`: `keyword-detector` phát hiện từ khóa ý định (`ultrawork`, `ulw`, `analyze`...); `stop-continuation-guard` trả `ShortCircuit` khi có cờ dừng, khiến tầng `Skill` phía sau không bao giờ được kích hoạt.

Ở tầng điều phối đồng thời, `ConcurrencyPool` giữ bản đồ đếm `counts` và hàng đợi `VecDeque<QueueEntry>`. Mỗi `QueueEntry` mang một cờ `settled: bool`: khi `cancel_waiter` hủy một tác vụ đang chờ, nó đánh dấu `settled = true` và rút phần tử khỏi hàng đợi; khi `release` chạy, nó bỏ qua mọi phần tử đã `settled` rồi bàn giao slot trực tiếp cho người chờ hợp lệ kế tiếp mà **không giảm `counts`** (giữ bất biến đúng số lượng slot đang chiếm).

Bên cạnh đó, `PromptGateState` khóa mỗi phiên bằng 4 lớp bảo vệ tại `try_dispatch`: (1) dọn các đặt chỗ đã hết hạn `post_dispatch_hold_ms`, (2) từ chối ngay nếu phiên đã có `PromptReservation`, (3) từ chối và phát `GateEffect::RollbackOptimisticLoop` nếu phiên đang bận hoặc còn công cụ đang chạy, (4) kiểm tra dấu vết `recent_dispatches` trong cửa sổ `semantic_dedupe_hold_ms`. Nhờ đó khi 3 sự kiện `TaskCompleted`, `SessionIdle` và `SessionError` cùng ập tới trong `dispatch_concurrent_wave`, chỉ có đúng sự kiện đầu tiên phát ra `GateEffect::DispatchPrompt`.

### 5.4 Bước 6 & Bước 7 — `BackgroundManager`, WAL DAG, AST-Grep & LSP

Bộ giảm `step_background(state, event)` xử lý toàn bộ vòng đời tác vụ nền không dùng khóa hệ điều hành:

- Kiểm soát độ sâu sinh con (`spawn_depth <= max_spawn_depth`).
- Theo dõi từng lời gọi công cụ qua `ToolCallWindow::canonical_signature` (sắp xếp khóa đối số bằng `BTreeMap`): từ lần 1 đến 19 giữ nguyên `Running`, đến **đúng lần thứ 20** giống hệt nhau liền kề thì lập tức chuyển sang `BgTaskStatus::Interrupt`, phát `BgEffect::AbortDoomLoop`, trả lại khe đồng thời và đánh thức phiên cha qua `PromptGateState`.
- Khi `TaskFailed` xảy ra, bộ giảm gọi `classify_runtime_error` để phân biệt lỗi có thể thử lại (`429`, `5xx`, `QuotaExceeded`, `ModelNotFound`) với lỗi phải dừng/nhường compaction (`ContextOverflow`, `TerminalQuotaAbort`, `Abort`), rồi chuyển mô hình sang nấc tiếp theo trong `fallback_chain` và ghi nhận `BgTaskAttempt` mới.

Ở tầng kế hoạch dài hạn, `step_ralph_goal` chỉ kết thúc khi **cả hai** điều kiện cùng thỏa: phản hồi của trợ lý chứa cặp thẻ `<promise>` khớp với `completion_promise` **và** cổng `Oracle` đã xác nhận (`OracleVerified` hoặc `ORACLE_VERIFIED` trong đầu ra công cụ), đồng thời tự tạm dừng nếu bộ đếm đình trệ `stagnation_count` chạm ngưỡng `max_stagnation` hoặc người dùng kích hoạt `UserAbort`. Song song đó, động cơ DAG `senpi-task` dùng `replay_wal` với kiểm tra đơn điệu `entry.seq <= cp.checkpoint_seq` và bảo vệ `node.state != DagNodeState::Completed` để khôi phục chính xác nút biên sẵn sàng (`admit_ready_frontier`) sau sự cố mà không bao giờ áp dụng trùng chuyển trạng thái.

Cuối cùng, `ast_grep_search` chuyển mẫu cấu trúc thành luồng token có khoảng vị trí, phân biệt biến mẫu đơn (bắt đầu bằng một dấu tiền tố) và biến mẫu đa đối số (bắt đầu bằng ba dấu lặp lại), đồng thời cưỡng chế bất biến **cùng tên biến phải khớp cùng văn bản con** (nên mẫu cộng hai biến giống nhau sẽ chỉ khớp `add(x, x)` chứ không khớp `add(x, y)`). Ví dụ cú pháp mẫu cấu trúc đầy đủ nằm gọn trong khối mã sau:

```text
Mẫu biến đơn lặp:   add($V, $V)          ── khớp `add(x, x)`, từ chối `add(x, y)`
Mẫu đa đối số:      call($$$ARGS)        ── bắt toàn bộ danh sách `p1, p2, p3`
Viết lại cấu trúc:  invoke($$$ARGS)      ── xuất `invoke(p1, p2, p3)`
```

### 5.5 Chạy trình diễn `MockOmoHost`

Chạy toàn bộ kịch bản mô phỏng end-to-end trong `code/ch114`:

```bash
cargo run --manifest-path code/Cargo.toml -p ch114 --locked
```

Đầu ra thực tế đo được trên đồng hồ ảo (`replay_identical=true`, `digest=4d7a8086`):

```text
mini-omo (ch114) — Mô phỏng clean-room Oh-My-OpenCode thuần std Rust 2024
agents=11 categories=9 allowlist_stripped=true skill_winner=Project
routing: ultrabrain=openai/gpt-6.2-astra strict_gate_refused=true reactive_fallback=anthropic/claude-sonnet-5-5
hooks: prometheus_rs_denied=true hephaestus_non_gpt_denied=true hashline_applied=true
concurrency: wake_dispatches=1 doom_loop_tripped_at=20 wal_replay_identical=true
refactor & loop: ast_rewrites=1 lsp_renamed_refs=1 ralph_iters=2 completed=true replay_identical=true digest=4d7a8086
```

---

## 6. Kiểm chứng Luật đại số & Ma trận kiểm thử

Crate `code/ch114` đi kèm **44 bài kiểm thử đơn vị** (`cargo test --manifest-path code/Cargo.toml -p ch114 --locked`) chứng minh cả tính đúng đắn nghiệp vụ lẫn các luật đại số cốt lõi:

| Nhóm kiểm chứng | Luật / Bất biến được chứng minh | Bài test đại diện |
|---|---|---|
| **Monoid & Bảo mật cấu hình** | Phần tử đơn vị trái/phải (`empty.merge(a) == a == a.merge(empty)`), tính kết hợp `(a ◇ b) ◇ c == a ◇ (b ◇ c)`, tước `UNSAFE_OBJECT_KEYS`, `ProjectSafeLayer` bảo toàn `mcp_env_allowlist` của user, di trú `ralph_loop` → `goal`, `resolve_skills` độc lập hoán vị | `test_01`–`test_06` |
| **Định tuyến & Cổng mô hình** | Đủ 11 tác tử & 9 danh mục, thứ tự chính tắc bộ tứ đầu, độ ưu tiên `Override > CategoryDefault > ProviderFallback > SystemDefault`, `ModelGate` từ chối hạ cấp cho `ultrabrain`/`deep-low`/`deep-high`/`writing`, phân loại lỗi `429` vs `ContextOverflow` | `test_07`–`test_11`, `test_30`, `test_39`, `test_42` |
| **Hashline v1** | 256 thẻ duy nhất trong `HASHLINE_DICT`, `xxh32` tất định, tách seed theo nội dung/số dòng, gom đủ mọi neo lệch kiểu Applicative, vá từ dưới lên không dịch dòng, chặn dải chồng lấn, đếm `deduplicated_edits`/`noop_edits` | `test_12`–`test_16`, `test_31`–`test_32`, `test_38` |
| **Hook Kleisli 5 tầng** | Đủ 3 luật Monad nội biến trên `HookVerdict<T>`, `ShortCircuit` ngắt các tầng sau, `prometheus-md-only` chặn `.rs`/ngoài `.omo/`, `no-hephaestus-non-gpt`, `write-existing-file-guard`, `plan-format-validator`, hook tắt trở thành đơn vị | `test_17`–`test_18`, `test_33`–`test_34`, `test_41` |
| **Đồng thời & Cổng lũy đẳng** | 3 tầng `ConcurrencyPool` (`model -> provider -> 5`), `0` ánh xạ vô hạn, cờ `settled` ngăn double-handoff sau `cancel_waiter`, 3 sự kiện đồng thời gộp thành `<= 1` dispatch, rollback lạc quan khi bận, hết hạn `post_dispatch_hold_ms` vs `semantic_dedupe_hold_ms` | `test_19`–`test_20`, `test_29`, `test_35` |
| **Nền, Vòng lặp, DAG & Mã** | Cầu dao ngắt chính xác ở lần 20 (lần 19 chưa ngắt), giới hạn độ sâu & timeout 45 phút, `PlanWork` qua `Momus`, `Boulder` hạ cấp work treo, `RalphGoal` qua `Oracle` & đếm đình trệ, `replay_wal` lũy đẳng & `cascade_skipped_dependents`, AST-Grep biến lặp, LSP rename chống trùng tên, replay E2E khớp từng bit | `test_21`–`test_28`, `test_36`–`test_37`, `test_40`, `test_43`–`test_44` |

---

## 7. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp

- **Ranh giới clean-room:** `mini-omo` mô hình hóa toàn bộ luồng dữ liệu điều phối bằng bộ nhớ trong và đồng hồ ảo; mọi dữ liệu tác tử, tên mô hình và tệp mã nguồn trong ví dụ đều là dữ liệu tổng hợp phục vụ giảng dạy.
- **Lộ trình nâng cấp lên hạ tầng thực tế (Production Mapping):**
  1. Thay `MockOmoHost::vfs` bằng cổng thực thi tệp có chuẩn hóa đường dẫn thực (`realpath`) và kiểm tra symlink thật giống `path-policy.ts` của `prometheus-md-only`.
  2. Thay danh sách mô hình tĩnh trong `MockOmoHost::catalog` bằng bộ đồng bộ danh mục động qua HTTPS/SSE và truyền cấu hình môi trường MCP chỉ sau khi đối chiếu `USER_ONLY_KEYS`.
  3. Thay `LspWorkspace` trong bộ nhớ bằng trình khách JSON-RPC kết nối `lsp-daemon` dùng chung qua Unix socket hoặc named pipe, và thay `ast_grep_search` cấp token bằng cây cú pháp `tree-sitter` đầy đủ 25 ngôn ngữ.
  4. Lưu `WalEntry` và `DagCheckpoint` ra đĩa theo cơ chế append-only kèm khóa tệp nguyên tử để phục hồi qua nhiều tiến trình thật.

---

## 8. Bảng tra cứu lỗi biên dịch `rustc` / `clippy` & bẫy thiết kế

| Triệu chứng / Mã lỗi | Nguyên nhân gốc rễ | Cách sửa chuẩn Rust 2024 |
|---|---|---|
| `unreachable call` trong `HookVerdict::and_then` | Cố chuyển nhánh `ShortCircuit(T)` sang `HookVerdict<U>` dù `ShortCircuit` cấm gọi closure `f` | Dùng phép ghép nội biến `bind_same(self, f: impl FnOnce(T) -> Self) -> Self` cho chuỗi hook cùng kiểu `T` |
| `clippy::redundant-closure` khi truyền `\|x\| HookVerdict::Continue(x)` | Closure chỉ bọc lại biến thể tuple của enum | Truyền trực tiếp hàm tạo biến thể `HookVerdict::Continue` |
| Va chạm 8-bit `compute_line_hash` trên hai dòng trống liên tiếp `1` và `2` | `HASHLINE_DICT` chỉ giữ 256 giá trị (8 bit thấp của `xxh32`), nên `seed = 1` và `seed = 2` tình cờ trùng byte cuối `0x92` | Kiểm chứng `xxh32` 32-bit khác nhau, đồng thời chọn cặp dòng không va chạm 8-bit (hoặc cân nhắc mở rộng mã băm dài hơn ở hệ thống thực) |
| Phép gộp cấu hình 3 tầng không thỏa tính kết hợp | Dùng một kiểu động vừa là Object vừa là Scalar khiến `Object ◇ Scalar ◇ Object` mất dữ liệu nhánh trái | Tách trường cấu hình tường minh thành sản phẩm các Monoid (`Option<T>` là `Last<T>`, `BTreeMap` gộp từng khóa, `BTreeSet` hợp nhất) |
| `dead_code` dưới `RUSTFLAGS="-D warnings"` ở crate binary | Định nghĩa `pub struct` / `pub fn` chỉ gọi trong `#[cfg(test)]` mà không chạm tới từ `fn main()` | Tổ chức demo E2E hoặc hàm kiểm chứng năng lực chạm hết toàn bộ bề mặt API công khai từ `main()`, không dùng `#![allow(dead_code)]` |
| Double-handoff slot khi hủy tác vụ đang đợi | Hàm `cancel_waiter` xóa/bỏ tác vụ nhưng `release` vẫn nắm giữ bản sao hoặc nhầm lẫn vị trí hàng đợi | Gắn cờ `settled: bool` trên mỗi `QueueEntry` và không giảm `counts` khi bàn giao trực tiếp cho waiter chưa `settled` |

---

## 9. Bài tập thực hành

> **Hướng dẫn biên dịch lời giải:** mỗi hàm `pub fn exercise_*` trong phần **Lời giải** được thiết kế để biên dịch trực tiếp khi đặt trong `mod sol { use super::*; ... }` ở cuối `code/ch114/src/main.rs`.

### Bài 1 — Luật Vị nhóm `ConfigLayer`, Ranh giới `ProjectSafeLayer` & `SkillScope`

Viết hàm `pub fn exercise_config_monoid_and_security() -> Result<(), Box<dyn std::error::Error>>`:
1. Tạo 3 tầng `a`, `b`, `c` có đủ `categories`, `disabled_providers`, `default_concurrency` và `custom_flags` (kèm khóa `"__proto__"` trong `with_flag`); chứng minh tính kết hợp `a.merge(&b).merge(&c) == a.merge(&b.merge(&c))` và khóa `"__proto__"` bị loại bỏ.
2. Tạo tầng `user` có `mcp_env_allowlist = Some(vec!["SAFE_TOKEN".into()])`, và tầng `project` cố tình chèn `mcp_env_allowlist = Some(vec!["EVIL".into()])` cùng `playwright_mcp_args`. Chuyển `project` qua `sanitize_project_layer`, gọi `compose_config_layers`, và xác nhận `mcp_env_allowlist` của người dùng không đổi còn `playwright_mcp_args` là `None`.
3. Gọi `resolve_skills` với 2 bản sao kỹ năng `"hyperplan"` ở phạm vi `SkillScope::User` và `SkillScope::Project`; xác nhận kết quả giữ đúng 1 mục với phạm vi `SkillScope::Project`.

<details><summary>Gợi ý</summary>

Dùng `ConfigLayer::empty().with_flag(...)`, `sanitize_project_layer`, `compose_config_layers` và `resolve_skills` từ Bước 1. Để kiểm tra bất biến thứ tự đầu vào, hãy thử gọi `resolve_skills` theo hai chiều ngược nhau và so sánh bằng `assert_eq!`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_config_monoid_and_security() -> Result<(), Box<dyn std::error::Error>> {
    let a = ConfigLayer {
        default_concurrency: Some(2),
        disabled_providers: BTreeSet::from(["xai".to_string()]),
        ..ConfigLayer::empty()
    }
    .with_flag("__proto__", ScalarValue::Bool(true))
    .with_flag("mode", ScalarValue::Str("safe".to_string()));
    assert!(!a.custom_flags.contains_key("__proto__"));

    let b = ConfigLayer {
        categories: BTreeMap::from([(
            "quick".to_string(),
            CategoryOverride {
                model: Some("openai/gpt-6-luna-fast".to_string()),
                variant: Some(Effort::Low),
                prompt_append: None,
            },
        )]),
        ..ConfigLayer::empty()
    };
    let c = ConfigLayer {
        default_concurrency: Some(6),
        disabled_providers: BTreeSet::from(["deepseek".to_string()]),
        ..ConfigLayer::empty()
    };
    assert_eq!(a.merge(&b).merge(&c), a.merge(&b.merge(&c)));

    let user = ConfigLayer {
        mcp_env_allowlist: Some(vec!["SAFE_TOKEN".to_string()]),
        ..ConfigLayer::empty()
    };
    let untrusted_project = ConfigLayer {
        mcp_env_allowlist: Some(vec!["EVIL".to_string()]),
        playwright_mcp_args: Some(vec!["--disable-web-security".to_string()]),
        default_model: Some("anthropic/claude-sonnet-5-5".to_string()),
        ..ConfigLayer::empty()
    };
    let safe_project = sanitize_project_layer(untrusted_project);
    let merged = compose_config_layers(
        &user,
        &safe_project,
        &ConfigLayer::empty(),
        &ConfigLayer::empty(),
    );
    assert_eq!(
        merged.mcp_env_allowlist,
        Some(vec!["SAFE_TOKEN".to_string()])
    );
    assert!(merged.playwright_mcp_args.is_none());
    assert_eq!(
        merged.default_model.as_deref(),
        Some("anthropic/claude-sonnet-5-5")
    );

    let s_user = SkillEntry {
        name: "hyperplan".to_string(),
        scope: SkillScope::User,
        description: "user".to_string(),
        mcp_server: None,
    };
    let s_proj = SkillEntry {
        name: "hyperplan".to_string(),
        scope: SkillScope::Project,
        description: "project".to_string(),
        mcp_server: None,
    };
    let r1 = resolve_skills(&[s_user.clone(), s_proj.clone()]);
    let r2 = resolve_skills(&[s_proj, s_user]);
    assert_eq!(r1, r2);
    assert_eq!(r1.len(), 1);
    assert_eq!(r1[0].scope, SkillScope::Project);
    Ok(())
}
```

</details>

---

### Bài 2 — Cổng nghiêm ngặt `ModelGate`, Định tuyến & Phân loại lỗi Fallback

Viết hàm `pub fn exercise_routing_gate_and_fallback() -> Result<(), Box<dyn std::error::Error>>`:
1. Dựng `ModelCatalog` chỉ chứa `openai/gpt-6.2-sol-fast` và `anthropic/claude-haiku-5-5`. Gọi `resolve_model` cho danh mục `CategoryKind::DeepLow` với `system_default_model` là `anthropic/claude-haiku-5-5`; xác nhận trả về `Err(RoutingError::GateRefused { .. })`.
2. Thêm `openai/gpt-6.2-sol` vào danh mục và gọi lại; xác nhận chọn đúng `openai/gpt-6.2-sol` với `Provenance::ProviderFallback`.
3. Gọi `classify_runtime_error` cho 2 tình huống: mã `429` (`RateLimitError`) và `ContextOverflowError`; chứng minh `reactive_fallback_next` chuyển sang mô hình dự phòng khi gặp `429` nhưng trả `None` khi gặp `ContextOverflow`.

<details><summary>Gợi ý</summary>

Lấy đặc tả qua `CategoryKind::DeepLow.default_spec()` để có sẵn `gate` và `fallback_chain`. Nhớ tạo `BTreeSet<ModelId>` mới chứa `openai/gpt-6.2-sol` đã thất bại trước khi gọi `reactive_fallback_next`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_routing_gate_and_fallback() -> Result<(), Box<dyn std::error::Error>> {
    let mut available = BTreeSet::from([
        ModelId::new("openai/gpt-6.2-sol-fast").expect("valid"),
        ModelId::new("anthropic/claude-haiku-5-5").expect("valid"),
    ]);
    let spec = CategoryKind::DeepLow.default_spec();
    let req = ModelRequest {
        is_primary: false,
        ui_selected_model: None,
        user_model: None,
        user_fallback_models: Vec::new(),
        category_default_model: None,
        gate: spec.gate.clone(),
        fallback_chain: spec.fallback_chain.clone(),
        system_default_model: ModelId::new("anthropic/claude-haiku-5-5").ok(),
    };

    let refused = resolve_model(
        &req,
        &ModelCatalog {
            available_models: available.clone(),
            connected_providers: None,
        },
    );
    assert!(matches!(refused, Err(RoutingError::GateRefused { .. })));

    let exact_sol = ModelId::new("openai/gpt-6.2-sol").expect("valid");
    available.insert(exact_sol.clone());
    let ok = resolve_model(
        &req,
        &ModelCatalog {
            available_models: available,
            connected_providers: None,
        },
    )
    .expect("deep-low phải khớp đúng gpt-6.2-sol");
    assert_eq!(ok.model, exact_sol);
    assert_eq!(ok.provenance, Provenance::ProviderFallback);

    let k429 = classify_runtime_error(Some(429), "RateLimitError", "limit");
    let k_ctx = classify_runtime_error(Some(400), "ContextOverflowError", "context overflow");
    let next_m = ModelId::new("anthropic/claude-sonnet-5-5").expect("valid");
    let failed = BTreeSet::from([exact_sol.clone()]);

    assert_eq!(
        reactive_fallback_next(&[exact_sol.clone(), next_m.clone()], &failed, &k429, &[429, 503]),
        Some(next_m.clone())
    );
    assert_eq!(
        reactive_fallback_next(&[exact_sol, next_m], &failed, &k_ctx, &[429, 503]),
        None
    );
    Ok(())
}
```

</details>

---

### Bài 3 — Hashline v1: Bắt toàn bộ neo lệch & Vá từ dưới lên

Viết hàm `pub fn exercise_hashline_applicative_and_atomic() -> Result<(), Box<dyn std::error::Error>>`:
1. Với chuỗi `"fn a() {}\n{}\nlet y = 2;"`, kiểm tra dòng 2 (`"{}"`) và dòng 3 dùng `compute_line_hash` ở các số dòng khác nhau để thấy dòng ngoặc `{}` phụ thuộc `line_number` còn dòng có chữ/số thì không.
2. Gửi một lô gồm 2 lệnh `ReplaceLine` có cả 2 neo sai (`"1#ZZ"`, `"3#HH"` hoặc khác hash thật) vào `apply_hashline_edits`; chứng minh kết quả trả về `Err(HashlineError::StaleAnchors(mismatches))` chứa **đủ 2** lỗi (kiểm chứng Applicative).
3. Tính đúng hash thật cho dòng 1 và dòng 3, gửi đồng thời một lệnh chèn sau dòng 1 (`InsertAfter`) và một lệnh thay thế dòng 3 (`ReplaceLine`); xác nhận nội dung kết quả khớp chính xác từng dòng dù chèn phía trên có làm tăng độ dài tệp.

<details><summary>Gợi ý</summary>

Dùng `compute_line_hash(line_no, line_text)` để tạo neo hợp lệ dạng `format!("{line_no}#{hash}")`, còn để ép neo sai chắc chắn, chọn hai ký tự hợp lệ trong `NIBBLE_STR` khác `compute_line_hash`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_hashline_applicative_and_atomic() -> Result<(), Box<dyn std::error::Error>> {
    assert_ne!(compute_line_hash(1, "{}"), compute_line_hash(2, "{}"));
    assert_eq!(
        compute_line_hash(3, "let y = 2;"),
        compute_line_hash(99, "let y = 2;")
    );

    let source = "fn a() {}\n{}\nlet y = 2;";
    let h1 = compute_line_hash(1, "fn a() {}");
    let h3 = compute_line_hash(3, "let y = 2;");
    let wrong1 = if h1 == "ZZ" { "ZP" } else { "ZZ" };
    let wrong3 = if h3 == "HH" { "HY" } else { "HH" };

    let stale_err = apply_hashline_edits(
        source,
        &[
            HashEdit::ReplaceLine {
                pos: format!("1#{wrong1}"),
                lines: vec!["x".to_string()],
            },
            HashEdit::ReplaceLine {
                pos: format!("3#{wrong3}"),
                lines: vec!["y".to_string()],
            },
        ],
    );
    match stale_err {
        Err(HashlineError::StaleAnchors(list)) => assert_eq!(list.len(), 2),
        other => return Err(format!("kỳ vọng StaleAnchors, nhận {other:?}").into()),
    }

    let report = apply_hashline_edits(
        source,
        &[
            HashEdit::InsertAfter {
                pos: format!("1#{h1}"),
                lines: vec!["// added".to_string()],
            },
            HashEdit::ReplaceLine {
                pos: format!("3#{h3}"),
                lines: vec!["let y = 42;".to_string()],
            },
        ],
    )
    .expect("vá từ dưới lên phải thành công");
    assert_eq!(report.content, "fn a() {}\n// added\n{}\nlet y = 42;");
    Ok(())
}
```

</details>

---

### Bài 4 — Hook Kleisli 5 tầng, `ConcurrencyPool` FIFO & Cổng `PromptGateState`

Viết hàm `pub fn exercise_hooks_concurrency_and_gate() -> Result<(), Box<dyn std::error::Error>>`:
1. Chạy `run_hook_chain(&default_omo_hooks(), ...)` cho `AgentKind::Prometheus` khi ghi vào `"src/app.rs"` (kỳ vọng `Deny`), và cho `AgentKind::Sisyphus` với `stop_requested = true` cùng `category = Some(CategoryKind::Quick)` (kỳ vọng `ShortCircuit` và không gắn `skill-reminder`).
2. Tạo `ConcurrencyPool` với `model_concurrency` cho `"openai/gpt-6.2-astra"` là `1`; chiếm cho `t1`, xếp hàng `t2` và `t3`, hủy `t2` bằng `cancel_waiter`, rồi `release`; xác nhận `release` trả về `Some("t3")` và `active_count` vẫn bằng `1`.
3. Tạo `PromptGateState`, gọi `dispatch_concurrent_wave` với 3 yêu cầu từ `"task-completed"`, `"session-idle"`, `"session-error"` cho cùng `"s-demo"`; xác nhận tổng số `GateEffect::DispatchPrompt` phát ra đúng bằng `1`.

<details><summary>Gợi ý</summary>

Dùng `HookInvocation::new(agent, model)` rồi sửa các trường công khai cần thiết thay vì tự điền cả 15 trường. Nhớ gọi `ModelId::new(...)` cho mô hình truyền vào hook.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_hooks_concurrency_and_gate() -> Result<(), Box<dyn std::error::Error>> {
    let hooks = default_omo_hooks();
    let opus = ModelId::new("anthropic/claude-opus-5-5").expect("valid");

    let mut prom = HookInvocation::new(AgentKind::Prometheus, opus.clone());
    prom.tool_name = Some("write".to_string());
    prom.target_path = Some("src/app.rs".to_string());
    prom.file_content = Some("<plan>ok</plan>".to_string());
    assert!(matches!(run_hook_chain(&hooks, prom), HookVerdict::Deny(_)));

    let mut stopped = HookInvocation::new(AgentKind::Sisyphus, opus);
    stopped.stop_requested = true;
    stopped.category = Some(CategoryKind::Quick);
    match run_hook_chain(&hooks, stopped) {
        HookVerdict::ShortCircuit(ctx) => {
            assert!(!ctx.annotations.iter().any(|a| a.starts_with("skill-reminder")));
        }
        other => return Err(format!("kỳ vọng ShortCircuit, nhận {other:?}").into()),
    }

    let mut pool = ConcurrencyPool::new(ConcurrencyConfig {
        default_concurrency: Some(5),
        provider_concurrency: BTreeMap::new(),
        model_concurrency: BTreeMap::from([("openai/gpt-6.2-astra".to_string(), 1)]),
    });
    assert!(matches!(
        pool.acquire("openai/gpt-6.2-astra", "t1"),
        AcquireOutcome::AcquiredNow { .. }
    ));
    assert!(matches!(
        pool.acquire("openai/gpt-6.2-astra", "t2"),
        AcquireOutcome::Queued { .. }
    ));
    assert!(matches!(
        pool.acquire("openai/gpt-6.2-astra", "t3"),
        AcquireOutcome::Queued { .. }
    ));
    assert!(pool.cancel_waiter("openai/gpt-6.2-astra", "t2"));
    assert_eq!(pool.release("openai/gpt-6.2-astra"), Some("t3".to_string()));
    assert_eq!(pool.active_count("openai/gpt-6.2-astra"), 1);

    let mut gate = PromptGateState::new();
    let mk = |src: &str| PromptDispatchRequest {
        session_id: "s-demo".to_string(),
        source: src.to_string(),
        prompt_body: "resume".to_string(),
        is_continuation: true,
        post_dispatch_hold_ms: DEFAULT_POST_DISPATCH_HOLD_MS,
        semantic_dedupe_hold_ms: DEFAULT_SEMANTIC_DEDUPE_HOLD_MS,
    };
    let (_, effects) = gate.dispatch_concurrent_wave(
        vec![mk("task-completed"), mk("session-idle"), mk("session-error")],
        10_000,
    );
    let dispatches = effects
        .iter()
        .filter(|e| matches!(e, GateEffect::DispatchPrompt { .. }))
        .count();
    assert_eq!(dispatches, 1);
    Ok(())
}
```

</details>

---

### Bài 5 — Cầu dao 20 lần, `PlanWork` Typestate, `RalphGoal` & Phục hồi WAL DAG

Viết hàm `pub fn exercise_breaker_typestate_goal_and_wal() -> Result<(), Box<dyn std::error::Error>>`:
1. Sinh tác vụ nền `"bg-watch"` trên `step_background`, quan sát 19 lần gọi công cụ giống hệt nhau (chưa ngắt mạch), rồi lần thứ 20 xác nhận xuất hiện `BgEffect::AbortDoomLoop` và trạng thái chuyển sang `BgTaskStatus::Interrupt`.
2. Đưa một `PlanWork<Draft>` qua `approve_with_momus`, `start_boulder`, hoàn tất đầu mục và `finalize(true, 500)`.
3. Chạy `step_ralph_goal` khi trợ lý xuất thẻ kết thúc mục tiêu nhưng `oracle_tool_output` là `None` (xác nhận phát `LoopEffect::RequestOracleVerification`), sau đó gửi `LoopEvent::OracleVerified` để chuyển sang `GoalStatus::Complete`.
4. Phục hồi `DagCheckpoint` qua `replay_wal` với nút `"N1"` hoàn tất và `"N2"` phụ thuộc `"N1"`, kèm một bản ghi WAL trùng lặp ở cuối; xác nhận `admit_ready_frontier(&cp, 4) == vec!["N2"]`.

<details><summary>Gợi ý</summary>

Để kiểm tra thẻ kết thúc mục tiêu trong hàm bài tập, hãy tạo chuỗi chứa cặp thẻ đóng mở khớp với `completion_promise` của `GoalLoopState` (ví dụ `format!("<{tag}>{promise}</{tag}>")` với `tag = "promise"`).

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_breaker_typestate_goal_and_wal() -> Result<(), Box<dyn std::error::Error>> {
    let mut bg = BgState::new(ConcurrencyConfig::default());
    let (s, _) = step_background(
        bg,
        BgEvent::SpawnTask {
            task_id: "bg-watch".to_string(),
            parent_session_id: "p".to_string(),
            model: ModelId::new("openai/gpt-6-luna-fast").expect("valid"),
            fallback_chain: Vec::new(),
            spawn_depth: 1,
            now_ms: 0,
        },
    );
    bg = s;
    let args = BTreeMap::from([("q".to_string(), "foo".to_string())]);
    for i in 1..=19 {
        let (next, eff) = step_background(
            bg,
            BgEvent::ObserveToolCall {
                task_id: "bg-watch".to_string(),
                tool: "grep".to_string(),
                args: args.clone(),
                now_ms: i,
            },
        );
        bg = next;
        assert!(eff.is_empty());
    }
    let (bg, eff20) = step_background(
        bg,
        BgEvent::ObserveToolCall {
            task_id: "bg-watch".to_string(),
            tool: "grep".to_string(),
            args,
            now_ms: 20,
        },
    );
    assert_eq!(bg.tasks["bg-watch"].status, BgTaskStatus::Interrupt);
    assert!(eff20.iter().any(|e| matches!(e, BgEffect::AbortDoomLoop { .. })));

    let draft = PlanWork::<Draft>::new(
        "ex5",
        vec![PlanTaskItem {
            id: "N1".to_string(),
            wave: 1,
            category: CategoryKind::Quick,
            title: "t".to_string(),
            completed: false,
        }],
    );
    let mut exec = draft
        .approve_with_momus(MomusReview {
            has_dependency_graph: true,
            has_parallel_waves: true,
            has_qa_criteria: true,
            reviewer_notes: "ok".to_string(),
        })
        .expect("approved")
        .start_boulder("w-ex5", 100);
    exec.complete_task("N1").expect("N1");
    let done = exec.finalize(true, 500).expect("finalized");
    assert_eq!(done.completed_at_ms, Some(500));

    let goal = GoalLoopState {
        session_id: "s-ex5".to_string(),
        objective: "ship".to_string(),
        active: true,
        status: GoalStatus::Active,
        iteration: 1,
        max_iterations: 4,
        completion_promise: "SHIP".to_string(),
        stagnation_count: 0,
        max_stagnation: 2,
        oracle_verdict: OracleVerdict::Pending,
        stop_continuation: false,
        strategy: LoopStrategy::Continue,
        tokens_used: 0,
        time_used_seconds: 0,
    };
    let (goal, eff_req) = step_ralph_goal(
        goal,
        LoopEvent::SessionIdle {
            assistant_text: "<promise>SHIP</promise>".to_string(),
            oracle_tool_output: None,
            made_progress: true,
            tokens_delta: 120,
            elapsed_seconds: 2,
        },
    );
    assert!(matches!(
        eff_req.as_slice(),
        [LoopEffect::RequestOracleVerification { .. }]
    ));
    let (goal, _) = step_ralph_goal(goal, LoopEvent::OracleVerified);
    assert_eq!(goal.status, GoalStatus::Complete);

    let nodes = vec![
        DagNode {
            id: "N1".to_string(),
            category: CategoryKind::Quick,
            skill: "rust".to_string(),
            wave: 1,
            depends_on: BTreeSet::new(),
            state: DagNodeState::Pending,
            output: None,
        },
        DagNode {
            id: "N2".to_string(),
            category: CategoryKind::Ultrabrain,
            skill: "review".to_string(),
            wave: 2,
            depends_on: BTreeSet::from(["N1".to_string()]),
            state: DagNodeState::Pending,
            output: None,
        },
    ];
    let wal = vec![
        WalEntry {
            seq: 1,
            at_ms: 1,
            kind: WalEventKind::RunStarted,
        },
        WalEntry {
            seq: 2,
            at_ms: 2,
            kind: WalEventKind::NodeCompleted {
                node_id: "N1".to_string(),
                output: "ok".to_string(),
            },
        },
        WalEntry {
            seq: 2,
            at_ms: 3,
            kind: WalEventKind::NodeCompleted {
                node_id: "N1".to_string(),
                output: "dup".to_string(),
            },
        },
    ];
    let cp = replay_wal(nodes, &wal);
    assert_eq!(cp.nodes["N1"].output.as_deref(), Some("ok"));
    assert_eq!(admit_ready_frontier(&cp, 4), vec!["N2".to_string()]);
    Ok(())
}
```

</details>

---

## 10. Tóm tắt, Checklist hoàn thành & Nguồn tham chiếu

- **Cấu hình & Kỹ năng theo quy luật đại số:** `ConfigLayer` là một Vị nhóm thiên phải có phần tử đơn vị `empty()`; biên tin cậy `ProjectSafeLayer` loại bỏ đặc quyền người dùng (`mcp_env_allowlist`, `playwright_mcp_args`) và khóa ô nhiễm ngay tại hàm khởi tạo.
- **Định tuyến có chứng cứ & cổng cứng:** 11 tác tử và 9 danh mục chạy qua đường ống thuần `resolve_model` lưu dấu vết `Provenance`; 4 danh mục đòi hỏi suy luận sâu từ chối hạ cấp dưới `ModelGate`; lỗi runtime phân tầng cho proactive và reactive fallback.
- **Sửa tệp an toàn & Hook Kleisli 5 tầng:** `Hashline` v1 băm `xxh32` theo dòng (tách biệt seed cho dòng trống/ngoặc), kiểm chứng đồng loạt kiểu Applicative và áp dụng từ dưới lên; chuỗi hook 5 tầng trên `HookVerdict<T>` ngăn rẽ nhánh nguy hiểm của `Prometheus` và `Hephaestus`.
- **Đồng thời tất định & Phục hồi bền bỉ:** Cờ `settled` trên `ConcurrencyPool` tránh race giữa hủy và bàn giao; `PromptGateState` gộp mọi làn sóng đánh thức đồng thời thành `<= 1` lệnh; `ToolCallWindow` ngắt vòng lặp vô tận ở lần 20; `PlanWork<S>`, `Boulder`, `RalphGoalMachine` và `replay_wal` bảo đảm khả năng phục hồi khớp từng bit.

Checklist xác minh chất lượng trước khi đóng góp chương mới vào giáo trình:

- [ ] `cargo fmt --manifest-path code/Cargo.toml --check` xanh, không có `#![allow(dead_code)]` và giữ `#![forbid(unsafe_code)]`.
- [ ] `RUSTFLAGS="-D warnings" cargo clippy --manifest-path code/Cargo.toml -p ch114 --all-targets -- -D warnings` và `cargo test -p ch114` đạt 44/44 pass.
- [ ] Cả 5 lời giải `<details><summary>Lời giải</summary>` biên dịch sạch khi ghép với `code/ch114/src/main.rs` trong `mod sol`.
- [ ] Không có ký hiệu đô-la trần ngoài khối code fence, không có thẻ `<...>` trần ngoài backtick, không nhắc số chương lớn hơn 114.

### Nguồn mã nguồn thật tham chiếu

- [`code-yeongyu/oh-my-openagent`](https://github.com/code-yeongyu/oh-my-openagent) (`v5.1.101`, commit `f6fa4db30c3f41d82b9fa14d2bd9dd31355a0690`): kiến trúc 5-tier hooks, `omo-config-core`, `model-core`, `hashline-core`, `prompt-async-gate`, `background-agent`, `boulder-state`, `senpi-task/src/dag/`, `ast-grep-mcp` và `lsp-core`.

Chương trước: [Chương 113 — Xây Dựng OpenCode Từ Đầu](chuong_113.md) · Chương tiếp theo: [Chương 115 — Xây Dựng OpenCode Rune Từ Đầu](chuong_115.md). Đọc tiếp lộ trình toàn bộ giáo trình tại [ROADMAP](ROADMAP.md).
