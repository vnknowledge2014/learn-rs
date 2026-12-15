# Chương 117: Xây Dựng Oh-My-Pi Từ Đầu — Đại Số Chỉnh Sửa Hashline v2, Luật Dòng Du Hành Thời Gian TTSR & Cô Lập Tác Tử Phụ CoW (Building Oh-My-Pi from Scratch: Hashline v2 Edit Algebra, TTSR Rollback & CoW Subagents)

> **Phạm vi clean-room & nguồn kiến trúc:** Toàn bộ crate `code/ch117` (`mini-omp`) được cài đặt từ số không bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `[dependencies]` trống hoàn toàn, không `unsafe`, không gọi mạng, không I/O đĩa thật, không đồng hồ tường). Kiến trúc và các bất biến trong chương được rút trực tiếp từ mã nguồn `https://github.com/can1357/oh-my-pi` (`v19.4.6` tại commit `fd4503d9cf0441b001e047d5f5cea82f0f493e33`). Toàn bộ tệp, mô hình phán quyết, mô hình cố vấn và đồng hồ đều chạy tất định 100% trong bộ nhớ qua `InMemoryVfs`, `BTreeMap`/`BTreeSet` và `VirtualClock`.

---

## 1. Giới thiệu, phạm vi clean-room & mục tiêu học tập

Nếu **Pi** ([Chương 116](chuong_116.md)) đại diện cho triết lý tối giản triệt để (*4 công cụ gốc và khung lắp ghép ngoài*), thì **Oh-My-Pi (`omp`)** đảo ngược hoàn toàn bài toán: **đưa cả IDE, trình vá mã native Rust, rào chắn dòng chảy thời gian thực và điều phối tác tử phụ cô lập vào thẳng lõi thực thi** — *"batteries included, native Rust core, zero fork/exec on the hot path"*.

Trong mã nguồn thật `can1357/oh-my-pi`, lớp hạ tầng hiệu năng cao được chuyển sang workspace **Rust 2024 gồm 13 crate nội bộ** (gần một triệu dòng Rust thô bao gồm `crates/edit`, `crates/iso`, `crates/shell`, `crates/builtins`, `crates/ast`, `crates/xfs`, `crates/natives`) kết nối với lớp điều phối TypeScript qua N-API (`napi-rs`). Chương 117 chưng cất **7 cơ chế bảo vệ và tăng tốc cốt lõi nhất** của Oh-My-Pi thành một lõi thuần hàm tất định bằng Rust 2024 thuần `std`.

### Tiên quyết & tham chiếu chéo

Chương này kế thừa trực tiếp hai trụ cột của giáo trình (không lặp lại lý thuyết nền):
- **Lập trình hàm & Đại số** ([Chương 13–20](chuong_13.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md)): giao dịch thuần túy, *Parse, Don't Validate* và tính giao hoán.
- **Harness & Hashline v1** ([Chương 86–91](chuong_86.md), [Chương 114](chuong_114.md), [Chương 116](chuong_116.md)): vòng lặp công cụ, KV-cache và Hashline v1 (`LINE#ID`).

### Mục tiêu học tập đo được

Hoàn tất chương này và chạy xanh toàn bộ 50 bài kiểm thử đơn vị của `code/ch117`, bạn có thể:

1. Dựng Hashline v2 DSL (`crates/edit`): băm `Xxh32` `[path#4HEX]`, phân tích `PUT`/`CUT`/`REM`/`MV`, kiểm tra `seen_lines`, boundary-echo và dời neo `relocate_lines`.
2. Thiết kế TTSR 3 tầng: phân loại `ConditionTraits`, quét `feed_ttsr_delta`, kiểm tra AST, chấm lô `0.7` và phẫu thuật `rollback_and_inject`.
3. Thống nhất tài nguyên qua `InternalUrlRouter` cho 5 giao thức `scheme://` kèm ranh giới bất biến chỉ đọc `ImmutableScheme`.
4. Cài giao thức sửa hai pha nguyên tử (`preview_ast_edit` ghi 0 byte trước `resolve_staged_action` hoặc `reject_staged_action` kiểm tra `base_tag`).
5. Cô lập tác tử phụ bằng `WorkspaceOverlay` CoW, chứng minh giao hoán trộn 3 chiều và kiểm chứng `Workpool` qua `YieldSchema`.
6. Xây `AdvisorWatcher` hai mô hình giữ prefix cache, chặn bí mật vắt qua ranh giới chunk và rollback khi lỗi.
7. Tối ưu đường nóng với `StablePrefix`, giữ thứ tự `LiveSteeringChannel` và đối soát `SpeculativeCoordinator` bằng `canonical_json`.

---

## 2. Hình tượng hóa đời sống & Kiến trúc tổng thể

Hãy hình dung **một dây chuyền xuất bản kỹ thuật tự động có hệ thống kiểm duyệt bay ngược thời gian**:

1. **Bản vá Hashline v2 — Bưu kiện có niêm phong toàn tệp & khay cắt-dán (`crates/edit`):** Ở Hashline v1 ([Chương 114](chuong_114.md)), mỗi dòng trong tài liệu đều phải dán một tem 8-bit riêng (`14#VK`). Sang Hashline v2, cả tệp chỉ mang **một con dấu 16-bit duy nhất ở tiêu đề (`[src/lib.rs#A1B2]`)**, có thêm kẹp đánh dấu cả hàm (`N*`), khay nháp mang tên (`CUT 6* @helper` -> dán sang tệp khác), và sổ theo dõi trang nào thợ in đã thực sự đọc (`seen_lines`). Nếu trang sách vừa có người chèn thêm 2 dòng tiêu đề ở đầu khiến thẻ cũ bị lệch, máy đối chiếu `relocate_lines` kiểm tra từng dòng: còn nguyên vẹn thì tự dời số dòng, nhưng hễ dòng mục tiêu đã bị sửa thì lập tức dừng tay thay vì in đè.
2. **TTSR — Biên tập viên ngắt ngay giữa câu & tua băng phẫu thuật:** Thay vì nhồi 200 trang nội quy vào đầu phiên làm việc, nội quy nằm ngủ yên. Ngay khoảnh khắc tác giả đang viết dở `"Box::leak(..."`, biên tập viên bấm còi dừng tức thì, **cắt bỏ duy nhất đoạn phát ngôn sai, các hóa đơn gọi công cụ đi kèm và ghi chú kỹ thuật bám đuôi**, nhưng **giữ nguyên mảnh giấy nhắn mới nhất mà đạo diễn vừa đưa vào hàng đợi**, rồi kẹp lời nhắc vào bối cảnh để tác giả viết lại ngay từ điểm tua ngược.
3. **Sửa hai pha `Preview` -> `Resolve` & `InternalUrlRouter`:** Mọi phép đại phẫu AST đều vẽ bản xem trước lên tấm kính trong suốt (`StagedActionQueue`); chỉ khi người điều phối ký lệnh `resolve` và dấu niêm phong mọi tệp vẫn khớp thì mực mới chạm giấy thật. Toàn bộ bộ nhớ dự án, kỹ năng, PR hay khối xung đột được truy cập đồng nhất qua các giao thức ảo `scheme://`.
4. **Phòng tối CoW, Cố vấn hai mô hình & Đường nóng KV-Cache:** Nhiều thợ phụ làm việc trên các bản sao *Copy-on-Write* tách biệt (`WorkspaceOverlay`), nộp kết quả có lược đồ kiểm chứng (`YieldSchema`) về bể `Workpool`. Trong lúc đó, một cố vấn độc lập đọc lướt từng thông điệp rời để giữ cache tiền tố cho mô hình cố vấn (nhưng tự hủy phát hành nếu phát hiện một mật khẩu bị xé đôi qua ranh giới hai thông điệp!).

```text
  [ Tệp & Ngữ cảnh: InMemoryVfs · UrlEnv · VirtualClock · MockJudge · MockAdvisor ]
            │                                                        ▲
            ▼                                                        │
  ┌─────────────────────────────────────────────────────────────────────────────────┐
  │                 LÕI THUẦN HÀM OH-MY-PI (Pure std Rust 2024, Zero I/O)           │
  │                                                                                 │
  │  Step 1 Hashline v2 : [path#4HEX] -> parse_hashline -> seen_lines / blocks      │
  │                       -> check_boundary_echo -> relocate_lines -> stage/commit  │
  │  Step 2 TTSR 3-Tier : ConditionTraits -> feed_ttsr_delta ─▶ AST ─▶ judge 0.7    │
  │                       -> rollback_and_inject (bảo toàn User + surviving rec)    │
  │  Step 3 VFS URLs    : InternalUrlRouter (conflict / agent / skill / memory /pr) │
  │  Step 4 Staged Edit : preview_ast_edit (0 VFS write) ─▶ resolve / reject        │
  │  Step 5 CoW & Pool  : WorkspaceOverlay + merge_overlays + Workpool + Yield      │
  │  Step 6 Advisor     : render_advisor_delta_chunks (secret guard) + Watcher      │
  │  Step 7 Hot Path    : StablePrefix + LiveSteeringChannel + SpeculativeCoord     │
  └─────────────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Bóc tách mã nguồn thật `can1357/oh-my-pi` & Bản chất Lập trình hàm

Bảng dưới đây ánh xạ trực tiếp các tệp và biểu tượng đã kiểm chứng từ kho `can1357/oh-my-pi` (`v19.4.6`, SHA `fd4503d9cf0441b001e047d5f5cea82f0f493e33`) sang kiến trúc Rust 2024 thuần `std` trong `code/ch117/src/main.rs`:

| Thành phần thật trong `oh-my-pi` | Đường dẫn & biểu tượng nguồn thật | Bản chất Lập trình hàm | Cấu trúc tương ứng trong `code/ch117` |
|---|---|---|---|
| Động cơ Hashline v2 native Rust | `crates/edit/src/store.rs` (`file_hash`, `EditStore`, `Clipboard`, `NOOP_HARD_LIMIT`), `grammars/hashline.lark`, `modes/hashline/{parser,block,apply,recovery}.rs` | Đại số bản vá thuần hàm + giao dịch `fork`/`commit_from` + difflib `relocate_lines` | `compute_file_tag`, `parse_hashline`, `EditSnapshotStore`, `Clipboard`, `BraceIndentBlockResolver`, `check_boundary_echo`, `relocate_lines`, `stage_patch` |
| Luật dòng chảy du hành thời gian | `packages/coding-agent/src/export/ttsr.ts` (`ConditionTraits`, `StreamBuffer`, `judgeRules`, `JUDGED_RULE_THRESHOLD`), `session/ttsr-coordinator.ts` | Ô-tô-mát tăng tiến theo dòng + tổ hợp quay ngược lịch sử thuần | `analyze_condition`, `feed_ttsr_delta`, `check_ast_tool_call`, `judge_rules`, `rollback_and_inject`, `TtsrInjectionRecord` |
| Bộ định tuyến URI nội bộ | `packages/coding-agent/src/internal-urls/{router.ts,conflict-protocol.ts,types.ts}` | Đa hình `SchemeHandler` + ranh giới `immutable` ở biên định tuyến | `parse_internal_uri`, `SchemeHandler`, `InternalUrlRouter`, `ConflictProtocolHandler`, `AgentProtocolHandler`, `PrProtocolHandler` |
| Sửa AST xem trước hai pha | `packages/coding-agent/src/tools/{ast-edit.ts,resolve.ts}` (`PREVIEW_PENDING_NOTICE`, `queueResolveHandler`) | Máy trạng thái 2 pha (Preview bất biến -> Resolve nguyên tử / Reject) | `StagedActionQueue`, `preview_ast_edit`, `resolve_staged_action`, `reject_staged_action` |
| Cô lập CoW, bể subagent & yield | `crates/iso/src/lib.rs`, `task/{ovnfs.ts,workpool.ts,structured-subagent.ts}` | Bản đồ bất biến phân tầng `base + upper` + phép trộn giao hoán 3 chiều | `WorkspaceOverlay`, `merge_overlays`, `Workpool`, `YieldSchema`, `validate_yield_value` |
| Cố vấn hai mô hình & che bí mật | `packages/coding-agent/src/advisor/{runtime.ts,delta-split.ts,loop-guard.ts}` | Bộ tách thuần giữ tiền tố + bất biến che bí mật + checkpoint rollback | `SecretObfuscator`, `render_advisor_delta_chunks`, `AdvisorWatcher`, `AdvisorSeverity` |
| Tối ưu KV-cache, live steer & suy đoán | `packages/agent/src/{append-only-context,live-steering,speculative-execution}.ts` | Chuẩn hóa chính tắc + hàng đợi bảo toàn thứ tự + đối soát đẳng thức JSON | `StablePrefix`, `LiveSteeringChannel`, `canonical_json`, `SpeculativeCoordinator` |

### 3.1 Đối chiếu trực diện: Hashline v1 (Chương 114) vs Hashline v2 (Chương 117)

Tại sao Oh-My-Pi không giữ thiết kế gắn thẻ từng dòng như Hashline v1 ở [Chương 114](chuong_114.md) mà viết lại toàn bộ thành `crates/edit` dài hơn 30 nghìn dòng Rust? Bảng so sánh dưới đây làm rõ bước nhảy kiến trúc:

| Tiêu chí kỹ thuật | Hashline v1 (`ch114` — `oh-my-openagent`) | Hashline v2 (`ch117` — `oh-my-pi/crates/edit`) |
|---|---|---|
| **Độ dài & phạm vi thẻ băm** | Thẻ **8-bit per-line** (`LINE#ID` qua bảng 256 từ `HASHLINE_DICT`) lặp lại ở mọi dòng | Thẻ **16-bit toàn tệp** `[path#4HEX]` tính một lượt streaming `Xxh32` bỏ khoảng trắng cuối dòng |
| **Chi phí token ngữ cảnh** | Cao: mọi dòng đọc đều mang cặp `số#2ký_tự`, mô hình phải lặp lại cả neo khi sửa | Rất gọn: chỉ gắn một tiêu đề `[path#4HEX]`, thân `PUT`/`CUT` chỉ dùng số dòng hoặc neo khối |
| **Địa chỉ cấu trúc (AST/Block)** | Không có — phải đếm thủ công dòng đầu và dòng cuối của cả hàm | Có `PUT N*:`, `PUT >N*:`, `CUT N*` tự tìm phạm vi ngoặc `{...}` hoặc thụt lề kèm `///`/`#[...]` |
| **Thanh ghi cắt-dán liên tệp** | Không có — dời một hàm giữa hai tệp phải in lại toàn bộ nội dung bằng token | Có `CUT ... @reg` và `PUT ... @reg` với `Clipboard` giao dịch (`fork`/`commit_from`) |
| **Bảo vệ provenance & vòng lặp** | Không lưu vết dòng đã đọc và số lần lặp no-op | Có `seen_lines` (+ `RetiredProvenance`), chặn boundary-echo và `NOOP_HARD_LIMIT = 3` |
| **Khôi phục neo khi tệp lệch dòng** | Từ chối toàn bộ lô khi bất kỳ thẻ dòng nào lệch | Tính `UnchangedRun` bằng Myers/LCS `relocate_lines`: tự dời nếu dòng neo `Exact`, từ chối ngay nếu `Changed`/`Removed` |

---

## 4. Mô hình dữ liệu & Bất biến trước thuật toán

### 4.1 Hợp đồng kiểu dữ liệu & bất biến trung tâm

Thay vì dùng cờ boolean rời rạc hay sửa trực tiếp bản ghi dùng chung, `code/ch117` đóng gói toàn bộ quy tắc an toàn vào các **ADT** và kiểu dữ liệu có bất biến rõ ràng:

- **`SnapshotTag(pub u16)` & `Locator`:** Thẻ snapshot 16-bit chỉ hợp lệ khi đủ 4 chữ số hex viết hoa (`FromStr`); `Locator` là kiểu tổng đóng kín 6 biến thể (`Range`, `Block`, `GapBefore`, `GapAfter`, `GapAfterBlock`, `Eof`), loại bỏ hoàn toàn khả năng nhập nhằng giữa sửa dải dòng và chèn khe.
- **`ConcreteOp` nửa mở `[lo..hi)`:** Khi hạ bậc từ `Locator`, mọi phép sửa/xóa dải dòng lẫn phép chèn khe (`lo == hi`) đều quy về cùng một khoảng nửa mở 0-indexed. Nhờ vậy kiểm tra xung đột nội bộ trong cùng một tệp trở thành một biểu thức đại số duy nhất (không còn lỗi sót trường hợp `GapAfter` chồng lấn với `Range`).
- **`TtsrDecision` & `TtsrRuleKind`:** Tách rạch ròi 3 tầng luật (`StreamPattern`, `AstPattern`, `Judged`) và 3 phán quyết (`Allow`, `DeferNotice`, `InterruptAndRollback`).
- **`JsonValue` + `canonical_json`:** Dùng `BTreeMap` làm khóa cho JSON Object luôn sắp thứ tự từ điển cố định, đồng thời từ chối mọi số `NaN`/`Infinity` (`CanonicalJsonError::NonFiniteNumber`) để phục vụ đối soát suy đoán từng byte.

### 4.2 Bảy bất biến bất khả xâm phạm (`I1`–`I7`)

| # | Bất biến hệ thống | Điểm cưỡng chế trong `code/ch117` |
|---|---|---|
| **I1** | Bản vá hỏng (thẻ sai, dòng chưa đọc, boundary-echo, hunk chồng lấn, thanh ghi thiếu) không bao giờ tạo ghi nửa vời hay làm rò rỉ `@reg`. | `stage_patch` thao tác trên `Clipboard::fork()`, chỉ gọi `commit_staged_patch` khi toàn bộ tệp hợp lệ |
| **I2** | Phục hồi stale-tag chỉ được phép khi mọi dòng neo là `Relocation::Exact` và ngữ cảnh lân cận không đổi; dòng bị sửa hoặc xóa phải bị từ chối. | `relocate_lines` + kiểm tra lân cận trong `stage_patch` |
| **I3** | Phẫu thuật TTSR `rollback_and_inject` chỉ loại bỏ lượt trợ lý bị ngắt, `ToolResult` tương ứng và `DeveloperNotice` bám đuôi, tuyệt đối **không xóa tin nhắn `User` đang xếp hàng**; danh sách luật đã tiêm phải sống qua compaction. | `rollback_and_inject` + `TtsrState::compaction_surviving_records` |
| **I4** | `InternalUrlRouter::write` luôn chặn scheme đánh dấu `immutable` (`pr://`, `skill://`, `agent://`) trước khi chạm tới handler. | `SchemeSpec::immutable` trong `InternalUrlRouter::write` |
| **I5** | Giao thức `preview_ast_edit` ghi đúng `0` byte lên VFS; `resolve_staged_action` chỉ commit khi mọi tệp còn nguyên `base_tag`, ngược lại giữ nguyên `pending`. | `StagedActionQueue` + kiểm tra trước tất cả `base_tag` |
| **I6** | Lớp `base` của `WorkspaceOverlay` là bất biến; phép trộn CoW trên các tệp rời nhau thỏa luật giao hoán `merge(base, [a, b]) == merge(base, [b, a])`. | `WorkspaceOverlay` + `merge_overlays` |
| **I7** | `Advisor` tự hủy nếu mật khẩu vắt qua ranh giới chunk; `LiveSteeringChannel` khóa `accepted` ngay khi có thông điệp rơi vào `deferred`; `SpeculativeCoordinator` chỉ commit khi `canonical_json` khớp tuyệt đối. | `render_advisor_delta_chunks`, `LiveSteeringChannel::try_claim_live`, `SpeculativeCoordinator::reconcile_final_calls` |

---

## 5. Xây dựng từng bước từ số không (Step 1 → Step 7)

### Step 1: Native Rust Hashline v2 DSL (`crates/edit`)

Ở tầng đầu tiên, `compute_file_tag` quét chuỗi một lượt bằng `Xxh32::new(0)` và bỏ qua `' '`, `'\t'`, `'\r'` ở cuối từng dòng mà không tạo chuỗi bản sao:

```rust
pub fn mini_compute_tag(text: &str) -> u16 {
    let mut acc: u32 = 0;
    for line in text.split('\n') {
        let kept = line.trim_end_matches([' ', '\t', '\r']);
        for &b in kept.as_bytes() {
            acc = acc.wrapping_mul(31).wrapping_add(u32::from(b));
        }
        acc = acc.wrapping_mul(31).wrapping_add(u32::from(b'\n'));
    }
    (acc & 0xffff) as u16
}
```

Khi phân tích cú pháp, `parse_hashline` nhận tiêu đề `[path#4HEX]` kèm các hunk `PUT`, `CUT`, `REM`, `MV` (bao gồm cả cú pháp mỏ neo cuối tệp viết trên dòng `PUT` riêng):

```text
*** Begin Patch
[src/lib.rs#A1B2]
CUT 6* @helper_fn
[NOTES.md#0C44]
PUT >$ @helper_fn
PUT >$
+moved
*** End Patch
```

Trong `stage_patch`, mỗi thao tác trải qua đúng 5 cổng kiểm tra trước khi chạm tới `commit_staged_patch`:
1. Đối chiếu thẻ `[path#4HEX]` với tệp trực tiếp; nếu lệch, tra cứu `EditSnapshotStore::find_by_tag` và gọi `relocate_lines` (LCS `compute_unchanged_runs` + tìm kiếm nhị phân `partition_point`). Mọi neo đều phải ra `Relocation::Exact` và giữ ngữ cảnh lân cận nếu dòng đó xuất hiện nhiều lần trong tệp.
2. Kiểm tra provenance `enforce_seen_lines` (từ chối sửa dòng chưa đọc; giữ vết cả sau khi snapshot bị đẩy khỏi LRU qua `RetiredProvenance`).
3. Hạ bậc khối `N*` bằng `BraceIndentBlockResolver` (gom cả `///` và `#[...]` liền trên, hoặc thụt lề kiểu Python kèm gợi ý `hint_next_block` / `hint_enclosing` nếu sai dòng).
4. Kiểm tra `check_boundary_echo` ngăn mô hình chép lại dòng trên/dưới khoảng đang sửa mà làm hụt nội dung bên trong.
5. Nếu bản vá không tạo thay đổi thực sự (`is_noop`), bộ đếm tăng dần và ngắt cứng ở `NOOP_HARD_LIMIT = 3`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba tình huống trong động cơ Hashline v2 (`crates/edit`):
1. Một `EditSnapshotStore::with_limits(1, 8)` lưu tệp `"s.rs"` (5 dòng) với `seen_lines = Some({1, 2})`. Sau đó ta ghi một phiên bản `"other\n"` làm bản cũ bị đẩy khỏi `histories`, rồi ghi lại đúng nội dung ban đầu của `"s.rs"` kèm `seen_lines = Some({4})`. Khi vá dòng `4` so với vá dòng `3`, `enforce_seen_lines` xử lý từng trường hợp ra sao?
2. Ảnh chụp cũ của một tệp có hai dòng giống hệt nhau `"    return 0;"` ở dòng 3 và dòng 7. Nếu tệp hiện tại bị chèn thêm dòng ở đầu và `stage_patch` chạy phục hồi stale-tag lên dòng 3, tại sao chỉ kiểm tra `Relocation::Exact` là chưa đủ, và điều kiện `prev_nb_ok || next_nb_ok` bảo vệ điều gì?
3. Khi cùng một tệp có hai hunk `PUT 1.=2:` và `PUT >2:`, tại sao hạ bậc sang khoảng nửa mở `[lo..hi)` lại cho phép hai hunk hợp nhất sạch mà không báo lỗi chồng lấn?

- **Phân tích**:
  1. Khi bản cũ bị đẩy khỏi `histories`, `record_snapshot` nén `{1, 2}` thành `RetiredProvenance` theo khóa `(path, fnv1a_64(normalized))`. Khi nạp lại đúng văn bản gốc kèm `{4}`, kho hợp nhất `{1, 2}` từ `retired` với `{4}` thành `{1, 2, 4}`! Do đó sửa dòng `4` hợp lệ, còn chạm dòng `3` bị từ chối ngay bởi `EditError::UnseenLines { lines: [3], .. }`.
  2. Nếu một dòng lặp lại nhiều lần trong tệp (`prev_counts.get(p_line) > 1`), phép căn LCS có thể khớp nhầm một bản sao này sang vị trí bản sao khác khi ngữ cảnh quanh nó đã bị viết lại. Vì vậy `stage_patch` dựng `full_map` và đòi hỏi ít nhất một dòng lân cận (`orig - 1` hoặc `orig + 1`) phải dịch chuyển cùng độ dời `offset = mapped - orig`; nếu không, nó từ chối bằng `EditError::StaleTargetModified`.
  3. `PUT 1.=2:` hạ bậc thành `[0..2)` (`p_lo = 0, p_hi = 2`), còn `PUT >2:` (`GapAfter(2)`) hạ bậc thành khe rỗng `[2..2)` (`lo = hi = 2`). Kiểm tra va chạm khe kiểm `p_lo < lo && lo < p_hi`, tức `0 < 2 && 2 < 2` -> `false`. Khi sắp xếp theo `(lo, hi)` và áp ngược từ cuối lên đầu, khe `[2..2)` được chèn trước rồi mới thay thế `[0..2)`, tránh hoàn toàn lỗi ghi đè nhầm khi xếp theo 1-based `(start, end)`.
</details>

### Step 2: TTSR 3 Tầng & Tổ hợp Hoàn tác Phẫu thuật

`analyze_condition` đọc tĩnh biểu thức để tách đường nóng: luật `line_local` chỉ quét phần từ `settled_line_end` (sau ký tự `\n` cuối cùng đã chốt) trở đi ở độ phức tạp tuyến tính `O(delta)`, còn luật liên dòng quét lại theo bước tăng trưởng hình học `FULL_RESCAN_GROWTH = 0.25`. Tầng 2 (`check_ast_tool_call`) chỉ kiểm tra mẫu cấu trúc khi tham số `edit`/`write` đã chốt, còn tầng 3 (`judge_rules`) gom mọi câu hỏi đủ điều kiện vào đúng một lượt hỏi và chỉ báo cảnh báo khi điểm đạt từ `JUDGED_RULE_THRESHOLD = 0.7` trở lên.

Khi một luật ngắt nổ giữa dòng, `rollback_and_inject` thực thi một lượt lọc thuần trên `Vec<TranscriptMsg>` không làm mất các thông điệp người dùng xếp hàng song song:

```rust
pub fn surgical_filter_example(has_queued_user: bool) -> Vec<&'static str> {
    let mut kept = vec!["User(u0)"];
    // Assistant(a_bad), ToolResult(bad_tc), DeveloperNotice(agent), Assistant(aborted_empty) bị bỏ
    if has_queued_user {
        kept.push("User(u_queued)");
    }
    kept.push("Custom(ttsr-injection)");
    kept
}
```

Đồng thời `TtsrState::record_injection` lưu `TtsrInjectionRecord` tách khỏi mảng tin nhắn, nên dù compaction nén sạch lịch sử hội thoại cũ thì quy tắc mang chính sách `RepeatPolicy::Once` hay `CooldownTurns(10)` vẫn nhớ mình đã từng được tiêm.

### Step 3 & Step 4: `InternalUrlRouter` & Sửa hai pha `Preview` -> `Resolve`

`InternalUrlRouter` chuẩn hóa URI qua `parse_internal_uri` và phân phối sang 5 trình xử lý (`ConflictProtocolHandler`, `AgentProtocolHandler`, `SkillProtocolHandler`, `MemoryProtocolHandler`, `PrProtocolHandler`). Mọi scheme có `SchemeSpec { immutable: true, .. }` như `pr://`, `skill://`, `agent://` bị chặn ngay tại cổng `InternalUrlRouter::write`.

Với tác vụ viết lại nhiều tệp nhạy cảm, `preview_ast_edit` tính diff cấu trúc, đóng gói `StagedAction` (gắn `base_tag` cho từng tệp) và trả về `PREVIEW_PENDING_NOTICE` khi **VFS chưa đổi dù chỉ một byte**. Pha `resolve_staged_action` kiểm tra toàn bộ `base_tag` trước khi ghi: chỉ cần một tệp trôi phiên bản (`StageError::StaleTarget`), toàn bộ thao tác hủy và `StagedAction` vẫn được giữ lại trong hàng đợi để tác tử chọn `reject` hoặc xem trước lại.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Phân tích ba tình huống ở tầng TTSR, `InternalUrlRouter` và giao thức sửa hai pha:
1. Trong `feed_ttsr_delta`, với mẫu `"Box::leak"`, chunk 1 là `"clean line\n"` (`is_final = false`) và chunk 2 là `"let p = Box::leak(v);"` (`is_final = false`). Tại sao ở chunk 2 hàm chỉ quét phần từ `settled_line_end` trở đi, còn với mẫu liên dòng chứa ký tự xuống dòng thì lại quét theo `FULL_RESCAN_GROWTH = 0.25`?
2. Cho lịch sử `msgs` gồm `[User(u0), Assistant(a_bad, tool_calls=[tc1]), ToolResult(tc1), DeveloperNotice("agent"), User(u_live, queued_live=true), Assistant(aborted_empty=true)]`. Khi gọi `rollback_and_inject(&msgs, 1, inj)`, những phần tử nào bị xóa, phần tử nào sống sót, và tại sao phải xóa cả `ToolResult(tc1)`?
3. Giả sử `preview_ast_edit` xem trước trên `["a.rs", "b.rs"]`. Trước khi `resolve_staged_action` chạy, chỉ `"b.rs"` bị đổi trong VFS còn `"a.rs"` giữ nguyên. Điều gì xảy ra với `"a.rs"` và `queue.is_pending()`? Nếu gọi `reject_staged_action` hai lần liên tiếp thì lần thứ hai trả về gì?

- **Phân tích**:
  1. `analyze_condition("Box::leak")` phân loại tĩnh `line_local = true` và `monotonic = true`, nên ở chunk 2 hàm chỉ cắt lát `&entry.buffer[entry.settled_line_end..]` (phần sau ký tự `\n` cuối cùng ở chunk 1) để quét với chi phí `O(delta)`. Ngược lại, mẫu liên dòng đặt `line_local = false` và có thể cắt ngang hai dòng nên chỉ quét lại `entry.buffer` khi buffer nhỏ hơn `4096` byte, khi `is_final = true`, hoặc khi độ dài tăng ít nhất `25%` so với `last_rescan_len`.
  2. `rollback_and_inject` xóa `Assistant(a_bad)`, thu tập `dropped_call_ids = {tc1}` để xóa `ToolResult(tc1)` (tránh lỗi HTTP 400 do kết quả công cụ mồ côi), xóa `DeveloperNotice("agent")` ngay liền sau (`follows_dropped_result == true`), và xóa `Assistant(aborted_empty = true)`. Quan trọng nhất: `User(u_live)` vẫn được giữ nguyên vẹn trước khi nối `inj` vào cuối danh sách.
  3. Vì `resolve_staged_action` kiểm tra `compute_file_tag(live) == edit.base_tag` cho **mọi** tệp trước khi gọi `queue.pending.take()`, khi `"b.rs"` trượt thẻ thì hàm trả `Err(StageError::StaleTarget { path: "b.rs", .. })`, `"a.rs"` vẫn không bị ghi nửa vời (`0` byte đổi), và `queue.is_pending()` vẫn là `true`. Gọi `reject_staged_action` lần một trả `Ok(ResolveOutcome::Discarded { .. })`, gọi lần hai vẫn thành công lũy đẳng với `Ok(ResolveOutcome::NothingPending { .. })`.
</details>

### Step 5 & Step 6: CoW `WorkspaceOverlay`, `Workpool`, `YieldSchema` & `AdvisorWatcher`

Trong mô phỏng đa tác tử phụ:
- `WorkspaceOverlay` giữ bản đồ `base` bất biến và chỉ ghi sửa/tombstone `None` vào `upper`. `merge_overlays` sắp xếp khóa đường dẫn và `worker_id` theo thứ tự từ điển, hợp nhất tự động các dải dòng không giao nhau theo 3 chiều, và gói gọn phần đụng độ vào `ConflictEntry` để người dùng giải quyết ngay bằng `conflict://1`.
- `Workpool` phân phối việc tới các worker trong giới hạn `concurrency_limit`, ép mọi đầu ra đi qua `validate_yield_value(&schema, &value)` trước khi cho phép truy cập bằng `agent://<worker_id>/<dot.path>`.
- `AdvisorWatcher` gọi `render_advisor_delta_chunks` tách từng thông điệp nguồn thành chunk riêng (đặt `"### Session update"` ở đầu chunk đầu và dấu WIP ở cuối chunk cuối để không phá prefix cache của mô hình cố vấn). Nếu `SecretObfuscator` phát hiện chuỗi bí mật nối qua ranh giới chunk khiến `obfuscate(full_text) != join(obfuscate(chunk))`, hệ thống hủy phát hành ngay lập tức (`AdvisorTurnOutcome::RedactionAborted`); nếu mô hình cố vấn lỗi, toàn bộ trạng thái tạm được rollback sạch về checkpoint trước lượt.

### Step 7: `StablePrefix`, `LiveSteeringChannel`, `SpeculativeCoordinator` & `MockOmpHost`

Ba cơ chế tối ưu vòng lặp cuối cùng đảm bảo tốc độ mà không đánh đổi tính đúng đắn:
- `StablePrefix::build` sắp xếp `ToolDecl` theo `(presentation_order, name)`, giúp hoán vị thứ tự đầu vào vẫn khớp 100% vân tay tiền tố (cache hit = `false` rebuild).
- `LiveSteeringChannel` giữ bất biến FIFO tuyệt đối: ngay khi có một thông điệp rơi vào `deferred`, `can_accept_live()` trở thành `false` và mọi thông điệp kế tiếp nhận `LiveClaimOutcome::BlockedByDeferred` cho tới biên lượt.
- `SpeculativeCoordinator` cho phép đọc suy đoán sớm lúc tham số còn đang stream, rồi dùng `canonical_json` đối soát lại toàn bộ sau khi hook chạy xong — chỉ commit phần khớp chính xác từng byte chính tắc.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Kiểm tra nhanh ba bất biến ở CoW, `AdvisorWatcher` và đường nóng:
1. Trong `merge_overlays`, worker `w1` sửa dòng 1 của `"f.rs"` (4 dòng), worker `w2` sửa dòng 4 của cùng `"f.rs"`, còn ở một kịch bản khác worker `c1` sửa `"del.rs"` và `c2` gọi `delete("del.rs")`. Hai trường hợp này cho kết quả `MergeOutcome` ra sao, và liệu đổi thứ tự `&[d2, d1]` có làm đổi kết quả không?
2. Tại sao `render_advisor_delta_chunks` phải gọi `obfuscator.obfuscate` tới hai lần — một lần trên `chunks.join("\n")` và một lần trên từng phần tử `chunk` — rồi đối chiếu đẳng thức trước khi phát hành cho mô hình cố vấn?
3. Trong `LiveSteeringChannel`, sau khi `m1` được `AcceptedLive` và `m2` bị `DeferredToBoundary` (`provider_accepts = false`), nếu nhà cung cấp đột ngột sẵn sàng (`provider_accepts = true`) khi `m3` tới lượt, `m3` có được đẩy vào `accepted` không? Và vì sao `SpeculativeCoordinator::launch_speculative` từ chối `JsonValue::Float(f64::NAN)`?

- **Phân tích**:
  1. `merge_overlays` sắp xếp mọi delta theo `worker_id` ngay từ đầu nên luôn thỏa **luật giao hoán** (`merge(base, &[d1, d2]) == merge(base, &[d2, d1])`). Ở kịch bản 1, `try_three_way_line_merge` tách `LineHunk` theo `compute_unchanged_runs` và tự trộn sạch dòng 1 với dòng 4 (`clean = true`). Ở kịch bản 2, vì `has_delete == true` nên xung đột sửa-vs-xóa được đưa ngay vào `ConflictEntry` (`id = "1"`) để người dùng giải quyết qua `conflict://1`.
  2. Khi chuỗi bí mật nằm vắt ngang qua ký tự `\n` ngăn cách hai thông điệp, phép che từng chunk riêng lẻ sẽ **không** khớp thấy bí mật trong khi `obfuscate(full_text)` phát hiện ra. So sánh `obfuscated_full != individually.join("\n")` giúp bắt chính xác rò rỉ xuyên ranh giới chunk và trả `None`, khiến `AdvisorWatcher` dừng phát hành an toàn (`AdvisorTurnOutcome::RedactionAborted`).
  3. Tuyệt đối **không**: khi `deferred` không rỗng, `can_accept_live()` trả `false` và `try_claim_live(true)` lập tức trả `LiveClaimOutcome::BlockedByDeferred` để `m3` không bao giờ nhảy cóc trước `m2` trong `drain_ordered()`. Còn `SpeculativeCoordinator` chuẩn hóa tham số qua `canonical_json`, vốn từ chối `NaN`/`Infinity` bằng `CanonicalJsonError::NonFiniteNumber` vì số thực không hữu hạn vừa không hợp lệ theo chuẩn JSON vừa làm hỏng phép so sánh bằng tuyệt đối khi đối soát suy đoán.
</details>

### Cấu trúc tổng thể `code/ch117/src/main.rs` & Kết quả chạy thực tế

| Khối trong `src/main.rs` | Các kiểu & hàm chính (`pub`) |
|---|---|
| **0. Nền tảng tất định** | `Xxh32`, `fnv1a_64`, `VirtualClock`, `FileView`, `InMemoryVfs`, `JsonValue`, `canonical_json` |
| **1. Hashline v2 DSL** | `SnapshotTag`, `compute_file_tag`, `Locator`, `HashlineOp`, `parse_hashline`, `Clipboard`, `BraceIndentBlockResolver`, `EditSnapshotStore`, `enforce_seen_lines`, `relocate_lines`, `check_boundary_echo`, `stage_patch`, `commit_staged_patch` |
| **2. TTSR 3 tầng** | `ConditionTraits`, `analyze_condition`, `TtsrRule`, `TtsrState`, `feed_ttsr_delta`, `check_ast_tool_call`, `judge_rules`, `TranscriptMsg`, `rollback_and_inject` |
| **3. URL VFS nội bộ** | `ParsedInternalUri`, `SchemeHandler`, `UrlEnv`, `InternalUrlRouter`, `ConflictProtocolHandler`, `AgentProtocolHandler`, `SkillProtocolHandler`, `MemoryProtocolHandler`, `PrProtocolHandler` |
| **4. Xem trước nguyên tử** | `AstEditRule`, `apply_ast_rule`, `StagedActionQueue`, `preview_ast_edit`, `resolve_staged_action`, `reject_staged_action` |
| **5. CoW, Pool & Yield** | `WorkspaceOverlay`, `WorkerDelta`, `merge_overlays`, `YieldSchema`, `validate_yield_value`, `Workpool` |
| **6. Cố vấn hai mô hình** | `AdvisorSeverity`, `SecretObfuscator`, `render_advisor_delta_chunks`, `AdvisorModel`, `AdvisorWatcher` |
| **7. Đường nóng & Host** | `StablePrefix`, `LiveSteeringChannel`, `SpeculativeCoordinator`, `MockOmpHost`, `run_full_simulation`, `main()` |

Chạy trình diễn hoàn chỉnh:

```bash
cargo run --manifest-path code/Cargo.toml -p ch117 --locked
```

Đầu ra thực tế đo được (tất định tuyệt đối, khớp nhau từng bit giữa hai lần chạy liên tiếp):

```text
mini-omp (ch117) — Mô phỏng clean-room Oh-My-Pi thuần std Rust 2024
hashline-v2: stale_recovered=true | ttsr: rolled_back_len=3 user_preserved=true
vfs-urls: pr_write_blocked=true conflict_resolved=true | staged_preview_clean=true
cow-pool: merge_clean=true | advisor_notes=1 | prefix_cache_hit=true spec_committed=1
determinism: replay_identical=true vfs_digest=02eace9bd2fc4387 finished_at_ms=1765000000250
```

---

## 6. Kiểm chứng Luật đại số & Ma trận kiểm thử

Crate `code/ch117` gồm **50 bài kiểm thử đơn vị** (`RUSTFLAGS="-D warnings" cargo test --manifest-path code/Cargo.toml -p ch117 --locked`) kiểm chứng cả tính đúng đắn nghiệp vụ lẫn các luật đại số cốt lõi:

| Phân hệ | Luật / Bất biến được chứng minh | Bài test |
|---|---|---|
| **Hashline v2 DSL** | `Xxh32` khớp vector chuẩn, bất biến khoảng trắng cuối dòng, đủ mọi định vị & `REM`/`MV`, cắt-dán ẩn danh ở cuối tệp, rollback `Clipboard` khi lỗi, block `{...}` & Python indent, `seen_lines` + khôi phục `RetiredProvenance`, `NOOP_HARD_LIMIT = 3`, `relocate_lines` (`Exact`/`Changed`/`Removed`), phục hồi stale-tag & từ chối khi đích đổi, boundary-echo, hunk chồng lấn, nửa mở `[lo..hi)` | `test_01`–`test_16` |
| **TTSR 3 tầng** | Phân loại tĩnh `ConditionTraits`, quét `line_local` từ sau `\n` vs quét lại hình học, lọc `RuleScope` & cooldown `repeat_gap`, hook AST tiền công cụ, `judge_rules` theo lô ở ngưỡng `0.7`, `rollback_and_inject` giữ nguyên `User` turn & loại orphan `ToolResult`, bản ghi sống qua compaction | `test_17`–`test_25` |
| **`InternalUrlRouter`** | Đọc/ghi `conflict://` với `@ours`/`@theirs`, truy vấn đường dẫn chấm `agent://`, `memory://` đọc-ghi, chặn ghi `skill://` và `pr://` (`ImmutableScheme`), báo lỗi URI sai | `test_26`–`test_30` |
| **Staged Edit 2 pha** | `preview_ast_edit` không chạm VFS (`0` byte), `resolve` commit đa tệp nguyên tử, giữ `pending` nếu một tệp bị trôi phiên bản (`StaleTarget`), `reject` sạch & lũy đẳng khi rỗng, chặn preview lồng nhau | `test_31`–`test_35` |
| **CoW, Pool & Yield** | Bất biến `base` + tombstone `None`, **luật giao hoán rời rạc** `merge([a, b]) == merge([b, a])`, trộn 3 chiều theo dải dòng không giao nhau, phát hiện đụng độ/sửa-vs-xóa đưa sang `conflict://`, giới hạn đồng thời `Workpool`, kiểm chứng `YieldSchema` | `test_36`–`test_41` |
| **`AdvisorWatcher`** | Bảo toàn prefix heading + WIP marker khi tách delta, **rào chắn rò rỉ bí mật xuyên chunk**, chặn lặp ghi chú trùng, rollback sạch khi model cố vấn lỗi & ngắt cầu dao | `test_42`–`test_45` |
| **Đường nóng & E2E** | Chuẩn hóa thứ tự `ToolDecl` giữ cache hit `StablePrefix`, bất biến `accepted`/`deferred` không đảo thứ tự của `LiveSteeringChannel`, `canonical_json` từ chối `NaN`/`Infinity`, đối soát `SpeculativeCoordinator`, replay E2E khớp từng bit | `test_46`–`test_50` |

---

## 7. Đối chiếu liên ngôn ngữ, kiến trúc & Chuẩn mực *Effective Rust*

Việc tái dựng lõi `can1357/oh-my-pi` từ kiến trúc lai TypeScript + N-API (13 Rust crates) về một lõi Rust 2024 thuần `std` làm nổi bật cách hệ thống kiểu và quyền sở hữu của Rust thay thế các lớp bảo vệ runtime trong ba hệ sinh thái khác.

### 7.1. Bảng đối chiếu liên ngôn ngữ & kiến trúc

| Khía cạnh thiết kế | `C / C++` | `TypeScript + N-API (can1357/oh-my-pi)` | `Go` | `Rust 2024 (ch117 thuần std)` |
|---|---|---|---|---|
| **Hashline v2 & Giao dịch vá** | Con trỏ `char*` thô dễ lệch biên UTF-8 hoặc rò rỉ thanh ghi khi rollback | Điều phối chuỗi UTF-16 ở TS gọi qua N-API sang `crates/edit` Rust native | `[]byte`/`[]rune` phải tự sao chép lát cắt và thiếu `enum` đóng cho `Locator` | Streaming `Xxh32` không cấp phát phụ, ADT `Locator` + nửa mở `[lo..hi)`, `Clipboard::fork()` giao dịch |
| **TTSR & Hoàn tác phẫu thuật** | Sửa trực tiếp `std::vector` dễ gây *iterator invalidation* khi xóa `ToolResult` | `Array.filter` đột biến trạng thái phiên và lưu vết qua lớp persistence ngoài | Slice dùng chung vùng đệm dễ ghi đè ngầm nếu quên `slices.Clone` | Hàm thuần `feed_ttsr_delta(TtsrState, ...) -> (TtsrState, TtsrDecision)` + `rollback_and_inject` giữ `User` turn |
| **URL nội bộ & Sửa hai pha** | Callback `void*` và chuỗi định danh thô thiếu ranh giới chỉ đọc tĩnh | `Map<string, Handler>` kiểm tra cờ `immutable` và khóa bất đồng bộ ở runtime | `interface{}` thiếu tập lỗi đóng kín ở biên router | `SchemeSpec { immutable }` chặn trước handler + `resolve_staged_action` kiểm `base_tag` toàn lô |
| **Cô lập CoW & Trộn 3 chiều** | Tự quản lý cây lớp phủ con trỏ dễ phát sinh *data race* khi trộn nhiều worker | `ovnfs.ts` gọi xuống `crates/iso` (`clonefile`/`OverlayFS`) qua async FFI | Thứ tự duyệt `map` **ngẫu nhiên hóa theo thiết kế** làm xáo trộn mã `conflict://` | `WorkspaceOverlay` dùng `BTreeMap` bảo đảm `merge([a, b]) == merge([b, a])` tất định từng bit |
| **Advisor & Đường nóng KV-Cache** | `std::unordered_map` làm xáo trộn thứ tự tool và phá tiền tố cache | `JSON.stringify` giữ thứ tự chèn khóa thay vì sắp từ điển chính tắc | `encoding/json` sắp khóa map nhưng không ngăn `NaN` rò tới tận lúc marshal | `JsonValue::Object(BTreeMap)` + `canonical_json` chặn `NaN`/`Inf`, `StablePrefix` chuẩn hóa thứ tự tool |

### 7.2. Hộp Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (*Effective Rust*, `✅`)

Năm cặp đối mẫu dưới đây tóm lược những cạm bẫy phổ biến nhất khi hiện thực lại hạ tầng kiểu Oh-My-Pi bằng Rust 2024:

**1. Giữ lát cắt `&str` từ `vfs.get(...)` qua lời gọi `vfs.write_file(...)` (`E0502`) vs Sở hữu bản sao trước khi ghi:**

```rust,ignore
// ❌ ĐỐI MẪU: Giữ tham chiếu bất biến `old` qua lời gọi mượn khả biến `vfs.insert(...)` -> E0502!
use std::collections::BTreeMap;

fn stale_borrow(vfs: &mut BTreeMap<String, String>) -> usize {
    let old = vfs.get("src/lib.rs").unwrap();
    vfs.insert("src/lib.rs".to_string(), format!("// top\n{old}"));
    old.len() // Lỗi E0502: `old` vẫn mượn bất biến `*vfs`!
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Chốt bản sao sở hữu hoặc kết thúc phạm vi mượn trước khi ghi vào VFS
use std::collections::BTreeMap;

fn clean_update(vfs: &mut BTreeMap<String, String>) -> usize {
    let old_owned = vfs.get("src/lib.rs").cloned().unwrap_or_default();
    let shifted = format!("// top\n{old_owned}");
    vfs.insert("src/lib.rs".to_string(), shifted);
    old_owned.len()
}

fn main() {
    let mut vfs = BTreeMap::from([("src/lib.rs".to_string(), "fn a() {}".to_string())]);
    assert_eq!(clean_update(&mut vfs), 9);
}
```

**2. Dẫn xuất `#[derive(Eq)]` lên kiểu chứa `f64` (`E0277`) vs Chỉ dùng `PartialEq` + `canonical_json` kiểm tra hữu hạn:**

```rust,ignore
// ❌ ĐỐI MẪU: Gắn `Eq` cho `JsonValue` chứa `Float(f64)` — vi phạm phản xạ vì `NaN != NaN` (`E0277`)
#[derive(PartialEq, Eq)]
enum BadValue {
    Float(f64),
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Chỉ derive `PartialEq` cho enum chứa `f64` và chặn `NaN`/`Infinity` ở biên tuần tự hóa
#[derive(Debug, Clone, PartialEq)]
enum SafeValue {
    Float(f64),
}

fn to_canonical_num(v: &SafeValue) -> Result<String, &'static str> {
    match v {
        SafeValue::Float(x) if x.is_finite() => {
            let norm = if *x == 0.0 { 0.0 } else { *x };
            Ok(norm.to_string())
        }
        SafeValue::Float(_) => Err("số không hữu hạn bị từ chối"),
    }
}

fn main() {
    assert_eq!(to_canonical_num(&SafeValue::Float(-0.0)), Ok("0".to_string()));
    assert!(to_canonical_num(&SafeValue::Float(f64::NAN)).is_err());
}
```

**3. Mutate `Clipboard` trực tiếp giữa lúc đọc từng tệp hoặc sắp hunk theo 1-based `(start, end)`:**
- ❌ **Đối mẫu**: Ghi thẳng kết quả `CUT ... @reg` vào `store.clipboard` trước khi kiểm tra tệp tiếp theo trong bản vá đa tệp (khiến tệp thứ hai báo lỗi nhưng `@reg` đã bị rò rỉ sang batch sau), hoặc kiểm tra xung đột `GapAfter(N)` với `Range(M..=N)` trên tọa độ 1-based rời rạc.
- ✅ **Chuẩn mực**: Toàn bộ `stage_patch` chạy trên bản rẽ nhánh **`Clipboard::fork()`** và chỉ gọi `commit_clipboard` khi mọi tệp đều hợp lệ; mọi thao tác đều hạ bậc về **khoảng nửa mở 0-indexed `[lo..hi)`** để phép kiểm tra giao nhau áp dụng thống nhất.

**4. Che bí mật từng chunk riêng lẻ trong `Advisor` hoặc cho `LiveSteeringChannel` nhận tin mới vượt mặt tin bị hoãn:**
- ❌ **Đối mẫu**: Che bí mật độc lập trên từng thông điệp nguồn rồi gửi thẳng cho mô hình cố vấn (làm sót chuỗi bí mật bị xé qua ranh giới `\n`), hoặc tiếp tục bơm tin nhắn thứ ba vào `accepted` dù tin nhắn thứ hai đang nằm trong hàng `deferred`.
- ✅ **Chuẩn mực**: So sánh **`obfuscate(full_text) == join(obfuscate(chunk_i))`** trước khi phát hành (`RedactionAborted` nếu lệch), và khóa cứng **`can_accept_live() == deferred.is_empty()`** trong `LiveSteeringChannel`.

**5. Dùng `HashMap` cho `WorkspaceOverlay`, `Workpool`, `JsonValue::Object`:**
- ❌ **Đối mẫu**: Lưu cây tệp CoW hoặc khóa JSON trong `HashMap`, khiến `InMemoryVfs::digest()`, thứ tự đánh số `ConflictEntry` và chuỗi JSON suy đoán thay đổi ngẫu nhiên giữa các lần chạy.
- ✅ **Chuẩn mực**: Dùng **`BTreeMap` / `BTreeSet`** xuyên suốt 7 tầng để bảo đảm **replay khớp từng bit** trên mọi nền tảng và tối đa hóa cache hit cho `StablePrefix`.

---

## 8. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp

- **Ranh giới clean-room:** `mini-omp` không sử dụng `unsafe`, không đọc biến môi trường, không gọi mạng hay tạo tiến trình con; mọi ví dụ về `Box::leak` hay `unwrap()` chỉ là chuỗi văn bản mô phỏng trong `InMemoryVfs`.
- **Bản đồ nâng cấp lên hệ thống thật (`can1357/oh-my-pi`):**
  1. **`crates/edit` & `crates/ast`:** thay `BraceIndentBlockResolver` và `apply_ast_rule` bằng bộ phân tích cú pháp `tree-sitter` + `ast-grep` thực thụ hỗ trợ đa ngôn ngữ (`node_chain`, `parses_cleanly`) và cache LRU 512 mục.
  2. **`crates/iso` & `crates/xfs`:** thay `WorkspaceOverlay` trong bộ nhớ bằng backend CoW cấp nhân hệ điều hành (`APFS clonefile`, `Btrfs subvolume`, `ZFS clone`, `OverlayFS`, `ReFS`) để cô lập hàng trăm tệp dự án thật trong vài mili-giây.
  3. **`crates/shell` & `crates/builtins`:** thay công cụ giả lập bằng máy ảo Bash 5.3 nhúng cùng hơn 58 tiện ích UNIX biên dịch nội bộ không tốn `fork/exec`.
  4. **`packages/mnemopi` & `packages/snapcompact`:** thay `UrlEnv::memories` bằng kho SQLite episodic/triple graph kèm vector nhị phân MMR, và bổ sung nén ngữ cảnh bằng khung bitmap PNG khi không muốn gọi thêm LLM tóm tắt.

---

## 9. Bảng tra cứu lỗi biên dịch `rustc` (`E0xxx`), Clippy & bẫy thiết kế

### 9.1. Bảng mã lỗi `rustc` (`E0xxx`) & Clippy thường gặp trong `ch117`

| Triệu chứng / Mã lỗi | Nguyên nhân gốc rễ trong `ch117` | Cách sửa chuẩn Rust 2024 |
|---|---|---|
| **`E0277`** (`the trait bound f64: Eq is not satisfied`) | Đưa `Float(f64)` vào `JsonValue` rồi dẫn xuất `#[derive(Eq)]` trên struct bọc ngoài như `ToolCallSpec` hoặc `UrlEnv` | Chỉ dẫn xuất `PartialEq` cho kiểu chứa `f64`, và kiểm tra `is_finite()` trong `canonical_json` |
| **`E0502`** (`cannot borrow *vfs as mutable because it is also borrowed as immutable`) | Giữ lát cắt `&str` từ `vfs.get(...)` qua lời gọi `vfs.write_file(...)` rồi mới gọi `compute_file_tag` | `.to_string()` lát cắt cũ (hoặc tính xong `SnapshotTag`) trước khi gọi hàm `&mut vfs` |
| **`E0382`** (`borrow of moved value: state`) | Truyền `TtsrState` theo giá trị vào `feed_ttsr_delta(state, ...)` rồi lại đọc `state.streams` thay vì dùng giá trị trả về mới | Gán lại `(next_state, decision) = feed_ttsr_delta(...)` theo phong cách thuần hàm |
| **`E0308`** (`mismatched types: expected SnapshotTag, found &str`) | Truyền chuỗi hex `"A1B2"` trực tiếp vào hàm đòi `SnapshotTag` hoặc nhầm `&BTreeMap<String, String>` với `&InMemoryVfs` | Phân tích qua `SnapshotTag::from_str(...)` hoặc `compute_file_tag(...)` theo nguyên tắc *Parse, Don't Validate* |
| **`E0038`** (`the trait SchemeHandler is not dyn compatible`) | Thêm phương thức generic `<T>` vào `trait SchemeHandler` hoặc `trait TtsrJudge` được lưu dưới dạng `Box<dyn ...>` | Giữ phương thức động dùng kiểu cụ thể (`&UrlEnv`, `VirtualResource`), hoặc tách hàm generic ra ngoài trait |
| **`clippy::collapsible_match` & `if_same_then_else`** | Nhánh `match` lồng `if` trả sớm trong `parses_cleanly`, hoặc hai nhánh `if`/`else if` cùng đẩy `'\n'` | Gộp guard `b')' if stack.pop() != Some(b'(') => return false` và hợp nhất nhánh kết thúc dòng |

### 9.2. Thực nghiệm chẩn đoán trực tiếp từ `rustc --edition 2024` (`E0277`, `E0502`, `E0382`)

Đoạn mã dưới đây tái hiện trực tiếp ba lỗi biên dịch hay gặp nhất khi mở rộng `JsonValue`, `InMemoryVfs` và chuyển trạng thái thuần hàm:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa E0277, E0502, E0382):
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
enum BadJson {
    Float(f64),
    Object(BTreeMap<String, BadJson>),
}

fn bad_borrow_and_move(vfs: &mut BTreeMap<String, String>, tag_fn: fn(&str) -> u16) -> u16 {
    let old = vfs.get("a.rs").unwrap();
    vfs.insert("a.rs".to_string(), format!("// hdr\n{old}"));
    tag_fn(old)
}

fn bad_consume_state(state: Vec<String>) -> usize {
    drop(state);
    state.len()
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0277]: the trait bound `f64: Eq` is not satisfied
  --> src/main.rs:5:11
   |
 3 | #[derive(Debug, Clone, PartialEq, Eq)]
   |                                   -- in this derive macro expansion
 4 | enum BadJson {
 5 |     Float(f64),
   |           ^^^ the trait `Eq` is not implemented for `f64`

error[E0502]: cannot borrow `*vfs` as mutable because it is also borrowed as immutable
  --> src/main.rs:11:5
   |
10 |     let old = vfs.get("a.rs").unwrap();
   |               --- immutable borrow occurs here
11 |     vfs.insert("a.rs".to_string(), format!("// hdr\n{old}"));
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
12 |     tag_fn(old)
   |            --- immutable borrow later used here

error[E0382]: borrow of moved value: `state`
  --> src/main.rs:17:5
   |
15 | fn bad_consume_state(state: Vec<String>) -> usize {
   |                      ----- move occurs because `state` has type `Vec<String>`, which does not implement the `Copy` trait
16 |     drop(state);
   |          ----- value moved here
17 |     state.len()
   |     ^^^^^ value borrowed here after move
```

Cách sửa chuẩn Rust 2024 biên dịch sạch 0 cảnh báo:

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
enum GoodJson {
    Float(f64),
    Object(BTreeMap<String, GoodJson>),
}

fn good_borrow_and_move(vfs: &mut BTreeMap<String, String>, tag_fn: fn(&str) -> u16) -> u16 {
    let old = vfs.get("a.rs").cloned().unwrap_or_default();
    let updated = format!("// hdr\n{old}");
    vfs.insert("a.rs".to_string(), updated);
    tag_fn(&old)
}

fn good_consume_state(state: Vec<String>) -> (Vec<String>, usize) {
    let len = state.len();
    (state, len)
}

fn main() {
    let mut vfs = BTreeMap::from([("a.rs".to_string(), "fn a() {}".to_string())]);
    assert_eq!(good_borrow_and_move(&mut vfs, |s| s.len() as u16), 9);
    let (_next, len) = good_consume_state(vec!["rule-1".to_string()]);
    assert_eq!(len, 1);
    let _obj = GoodJson::Object(BTreeMap::from([("k".to_string(), GoodJson::Float(0.7))]));
}
```

### 9.3. Bẫy thiết kế & logic đặc thù Oh-My-Pi

| Bẫy logic / Thiết kế | Nguyên nhân gốc rễ | Cách sửa chuẩn trong `code/ch117` |
|---|---|---|
| **`GapAfter(N)` ghi đè nhầm khi xếp cùng `Range(M..=N)`** | Sắp xếp thao tác theo 1-based `(start, end)` khiến chèn khe sau dòng `N` chạy trước hoặc chồng lên `Range` | Quy đổi toàn bộ thao tác về **khoảng nửa mở 0-indexed `[lo..hi)`** (`GapAfter(N)` thành `[N..N)`) để sắp xếp và kiểm tra giao nhau đồng nhất |
| **Dời nhầm dòng trùng lặp khi phục hồi stale-tag** | `relocate_lines` trả `Exact` cho dòng xuất hiện nhiều lần dù ngữ cảnh xung quanh dòng đó đã thay đổi | Kiểm tra `prev_counts[line] > 1` và bắt buộc ít nhất một lân cận (`orig - 1` hoặc `orig + 1`) dịch chuyển cùng `offset` |
| **Rò rỉ bí mật vắt qua ranh giới chunk trong `Advisor`** | Che bí mật độc lập trên từng chunk làm sót token bị cắt đôi bởi `\n` nối giữa 2 tin nhắn | So sánh `obfuscate(full_text)` với `join(obfuscate(chunk_i))`; nếu khác nhau thì hủy phát hành (`RedactionAborted`) |
| **Tin nhắn `User` mới nhảy vượt lên trước tin nhắn bị hoãn trong `LiveSteeringChannel`** | Cho phép `try_claim_live` tiếp tục bơm thẳng vào luồng đang chạy dù hàng `deferred` đang có phần tử | Khóa cứng điều kiện `can_accept_live() == deferred.is_empty()`; trả `BlockedByDeferred` nếu hàng hoãn không rỗng |

---

## 10. Bài tập thực hành

> **Hướng dẫn biên dịch lời giải:** Mỗi hàm `pub fn exercise_*` trong phần **Lời giải** biên dịch trực tiếp khi đặt bên trong `mod sol { use super::*; ... }` ở cuối `code/ch117/src/main.rs`.

### Bài 1 — Hashline v2: Cắt-dán `@register`, phục hồi `relocate_lines` & các rào chắn an toàn

Viết hàm `pub fn exercise_step1_hashline_v2_clipboard_and_recovery() -> Result<(), Box<dyn std::error::Error>>`:
1. Đưa tệp `"src/main.rs"` (gồm 1 dòng chú thích và một hàm `fn calc() { 1 }`) và `"src/extra.rs"` vào `InMemoryVfs`, ghi snapshot (trong đó `"src/main.rs"` chỉ đánh dấu `seen_lines` gồm dòng `1..=3`), cắt khối `2*` vào `@calc_reg` rồi dán vào mỏ neo cuối tệp của `"src/extra.rs"`.
2. Chứng minh vá lại `"src/main.rs"` tại dòng chưa đọc (ví dụ chèn thêm một tệp có dòng chưa đọc) bị từ chối bởi `EditError::UnseenLines`, và kiểm tra một bản vá no-op giống hệt nhau lặp lại đến lần thứ 3 (`NOOP_HARD_LIMIT`) trả `Err(EditError::NoopLimitExceeded { .. })`.
3. Chèn 2 dòng chú thích vào đầu `"src/extra.rs"` trong VFS sau khi giữ thẻ cũ, rồi áp bản vá cũ lên dòng neo cũ — xác nhận `stage_patch` tự phục hồi thành công kèm `warnings` không rỗng; đồng thời kiểm tra `check_boundary_echo` từ chối echo dòng trên bằng `Err(EditError::AmbiguousBoundaryEcho { .. })`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `EditSnapshotStore::record_snapshot`, `parse_hashline`, `stage_patch`, `commit_staged_patch`, `BraceIndentBlockResolver`, và `check_boundary_echo`. Chú ý khi gõ chuỗi mẫu Hashline có lệnh cuối tệp: đặt ký hiệu mỏ neo cuối tệp ở sau `PUT ` bên trong chuỗi literal Rust.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_step1_hashline_v2_clipboard_and_recovery() -> Result<(), Box<dyn std::error::Error>>
{
    let mut vfs = InMemoryVfs::new();
    let main_src = "// main\nfn calc() {\n    let x = 1;\n}\n";
    let extra_src = "// extra\nlet keep = 0;\n";
    vfs.write_file("src/main.rs", main_src);
    vfs.write_file("src/extra.rs", extra_src);

    let mut store = EditSnapshotStore::new();
    let tag_main = store.record_snapshot("src/main.rs", main_src, Some(BTreeSet::from([1, 2, 3, 4])));
    let tag_extra = store.record_snapshot("src/extra.rs", extra_src, None);

    let move_patch = format!(
        "[src/main.rs#{tag_main}]\nCUT 2* @calc_reg\n[src/extra.rs#{tag_extra}]\nPUT >$ @calc_reg"
    );
    let parsed_move = parse_hashline(&move_patch)?;
    let staged_move = stage_patch(&parsed_move, &vfs, &store, &BraceIndentBlockResolver)?;
    commit_staged_patch(&mut vfs, &mut store, &move_patch, staged_move)?;
    assert!(vfs.get("src/extra.rs").unwrap().contains("fn calc()"));

    // Kiểm tra seen_lines trên một tệp mới chỉ đọc dòng 1.
    let gated_src = "line1\nline2\nline3\n";
    vfs.write_file("gated.rs", gated_src);
    let tag_gated = store.record_snapshot("gated.rs", gated_src, Some(BTreeSet::from([1])));
    let unseen_patch = parse_hashline(&format!("[gated.rs#{tag_gated}]\nPUT 3.=3:\n+edited"))?;
    assert!(matches!(
        stage_patch(&unseen_patch, &vfs, &store, &BraceIndentBlockResolver),
        Err(EditError::UnseenLines { .. })
    ));

    // Kiểm tra NOOP_HARD_LIMIT = 3.
    let noop_raw = format!("[gated.rs#{tag_gated}]\nPUT 1.=1:\n+line1");
    let noop_parsed = parse_hashline(&noop_raw)?;
    for _ in 0..2 {
        let s = stage_patch(&noop_parsed, &vfs, &store, &BraceIndentBlockResolver)?;
        commit_staged_patch(&mut vfs, &mut store, &noop_raw, s)?;
    }
    let s3 = stage_patch(&noop_parsed, &vfs, &store, &BraceIndentBlockResolver)?;
    assert!(matches!(
        commit_staged_patch(&mut vfs, &mut store, &noop_raw, s3),
        Err(EditError::NoopLimitExceeded { count: NOOP_HARD_LIMIT, .. })
    ));

    // Kiểm tra phục hồi stale-tag trên src/extra.rs sau khi chèn thêm dòng trên đầu.
    let old_extra = vfs.get("src/extra.rs").unwrap().to_string();
    let old_extra_tag = compute_file_tag(&old_extra);
    store.record_snapshot("src/extra.rs", &old_extra, None);
    vfs.write_file("src/extra.rs", format!("// top1\n// top2\n{old_extra}"));
    let stale_patch = parse_hashline(&format!("[src/extra.rs#{old_extra_tag}]\nPUT 2.=2:\n+let keep = 99;"))?;
    let recovered = stage_patch(&stale_patch, &vfs, &store, &BraceIndentBlockResolver)?;
    assert!(!recovered.warnings.is_empty());

    // Kiểm tra boundary-echo.
    let lines = ["above", "mid1", "mid2", "below"];
    assert!(matches!(
        check_boundary_echo(&lines, 2, 3, &["above".to_string(), "new1".to_string()]),
        Err(EditError::AmbiguousBoundaryEcho { .. })
    ));
    Ok(())
}
```

</details>

---

### Bài 2 — TTSR 3 tầng, Phẫu thuật `rollback_and_inject` & Sống qua Compaction

Viết hàm `pub fn exercise_step2_ttsr_3tier_and_surgical_rollback() -> Result<(), Box<dyn std::error::Error>>`:
1. Tạo danh sách luật gồm: luật tầng 1 ngắt giữa luồng (`"Box::leak"`, `RepeatPolicy::Once`), luật tầng 2 `AstPattern` bắt lệnh `mem::forget` cùng biến mẫu, và luật tầng 3 phán quyết (`question: "Thiếu kiểm thử?"`).
2. Chạy `feed_ttsr_delta` với chunk chứa `"Box::leak"`, xác nhận trả về `TtsrDecision::InterruptAndRollback`. Sau đó gọi `rollback_and_inject` trên một kịch bản có lượt `Assistant` lỗi + `ToolResult` tương ứng + `DeveloperNotice` (`attribution == "agent"`) + một lượt `User` xếp hàng đồng thời (`"u_live"`). Kiểm tra `ToolResult` lỗi và `DeveloperNotice` bị loại bỏ, còn `"u_live"` và `Custom("ttsr-injection")` được giữ lại.
3. Gọi `record_injection` cho luật tầng 1 và chứng minh `is_rule_eligible` trả `false`; đồng thời cài một `TtsrJudge` giả lập trả điểm `0.72` để xác nhận `judge_rules` trả `TtsrDecision::DeferNotice`.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Nhớ truyền chỉ số đúng của lượt `Assistant` bị ngắt vào `rollback_and_inject`. Định nghĩa một struct cục bộ cài `TtsrJudge` bên trong hàm bài tập.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_step2_ttsr_3tier_and_surgical_rollback() -> Result<(), Box<dyn std::error::Error>> {
    struct LocalJudge;
    impl TtsrJudge for LocalJudge {
        fn evaluate_batch(
            &self,
            _subject: &str,
            _content: &str,
            questions: &BTreeMap<String, String>,
        ) -> Result<BTreeMap<String, f64>, String> {
            Ok(questions.keys().map(|k| (k.clone(), 0.72)).collect())
        }
    }

    let rules = vec![
        TtsrRule {
            name: "no-box-leak".to_string(),
            scope: RuleScope::Text,
            kind: TtsrRuleKind::StreamPattern {
                literal_or_prefix: "Box::leak".to_string(),
                traits: analyze_condition("Box::leak"),
            },
            interrupt: true,
            repeat: RepeatPolicy::Once,
            reminder: "Dùng Arc::<str>".to_string(),
        },
        TtsrRule {
            name: "no-forget".to_string(),
            scope: RuleScope::Tool {
                tool_name: Some("edit".to_string()),
                path_suffix: Some(".rs".to_string()),
            },
            kind: TtsrRuleKind::AstPattern {
                pattern: "mem::forget($X)".to_string(),
            },
            interrupt: true,
            repeat: RepeatPolicy::Once,
            reminder: "Không rò rỉ tài nguyên".to_string(),
        },
        TtsrRule {
            name: "need-tests".to_string(),
            scope: RuleScope::Text,
            kind: TtsrRuleKind::Judged {
                question: "Thiếu kiểm thử?".to_string(),
                prefilter_keyword: None,
            },
            interrupt: false,
            repeat: RepeatPolicy::Once,
            reminder: "Thêm test".to_string(),
        },
    ];

    let ctx = TtsrMatchContext {
        stream_key: "ex2".to_string(),
        source: StreamSource::Text,
    };
    let (mut st, dec1) = feed_ttsr_delta(
        TtsrState::new(ContextMode::Discard),
        &rules,
        &ctx,
        "let p = Box::leak(v);",
        false,
    );
    assert!(matches!(dec1, TtsrDecision::InterruptAndRollback { .. }));

    let ast_dec = check_ast_tool_call(&st, &rules, "edit", "src/lib.rs", "mem::forget(guard);");
    assert!(matches!(ast_dec, TtsrDecision::InterruptAndRollback { .. }));

    let msgs = vec![
        TranscriptMsg::User {
            id: "u0".to_string(),
            content: "Sửa".to_string(),
            queued_live: false,
        },
        TranscriptMsg::Assistant {
            id: "a_bad".to_string(),
            text: "Box::leak".to_string(),
            tool_calls: vec![ToolCallSpec {
                id: "tc_bad".to_string(),
                name: "edit".to_string(),
                args: JsonValue::Null,
            }],
            aborted_empty: false,
        },
        TranscriptMsg::ToolResult {
            tool_call_id: "tc_bad".to_string(),
            tool_name: "edit".to_string(),
            output: "x".to_string(),
            is_error: false,
        },
        TranscriptMsg::DeveloperNotice {
            attribution: "agent".to_string(),
            content: "hook".to_string(),
        },
        TranscriptMsg::User {
            id: "u_live".to_string(),
            content: "Đừng quên test".to_string(),
            queued_live: true,
        },
    ];
    let rolled = rollback_and_inject(
        &msgs,
        1,
        TranscriptMsg::Custom {
            custom_type: "ttsr-injection".to_string(),
            content: "Tránh Box::leak".to_string(),
            rules: vec!["no-box-leak".to_string()],
        },
    );
    assert_eq!(rolled.len(), 3);
    assert!(!rolled.iter().any(|m| matches!(m, TranscriptMsg::ToolResult { .. })));
    assert!(!rolled.iter().any(|m| matches!(m, TranscriptMsg::DeveloperNotice { .. })));
    assert!(rolled.iter().any(|m| matches!(m, TranscriptMsg::User { id, .. } if id == "u_live")));

    st.record_injection(vec!["no-box-leak".to_string()], 2);
    assert!(!st.is_rule_eligible(&rules[0]));
    assert!(matches!(
        judge_rules(&st, &rules, &LocalJudge, "reply", "code")?,
        TtsrDecision::DeferNotice(_)
    ));
    Ok(())
}
```

</details>

---

### Bài 3 — `InternalUrlRouter` & Xem trước / Giải quyết nguyên tử hai pha

Viết hàm `pub fn exercise_step3_and_4_internal_urls_and_staged_resolve() -> Result<(), Box<dyn std::error::Error>>`:
1. Dựng `InternalUrlRouter::with_builtin_schemes()` và `UrlEnv` chứa `pr://7`, `agent://worker-1/findings.0.path` = `"src/core.rs"`, và `memory://`. Chứng minh `write("pr://7", ...)` trả `Err(UriError::ImmutableScheme(_))`, `write("memory://key", "val")` thành công và đọc lại được `"val"`, còn `read("agent://worker-1/findings.0.path")` trả `"src/core.rs"`.
2. Trên `InMemoryVfs` chứa `"a.rs"` (`"x.unwrap()"`) và `"b.rs"` (`"y.unwrap()"`), gọi `preview_ast_edit` thay `.unwrap()` bằng `?`. Chứng minh VFS không đổi (`digest` giữ nguyên) và `notice == PREVIEW_PENDING_NOTICE`.
3. Sửa `"b.rs"` trực tiếp trong VFS sau khi preview, gọi `resolve_staged_action` và xác nhận trả `Err(StageError::StaleTarget { .. })`, `"a.rs"` vẫn giữ nguyên và `queue.is_pending() == true`, cuối cùng gọi `reject_staged_action` để dọn sạch hàng đợi.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `JsonValue::Object` và `JsonValue::Array` khi nạp dữ liệu cho `env.agent_yields`. Kiểm tra `vfs.digest()` trước và sau `preview_ast_edit`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_step3_and_4_internal_urls_and_staged_resolve()
-> Result<(), Box<dyn std::error::Error>> {
    let router = InternalUrlRouter::with_builtin_schemes();
    let mut env = UrlEnv::default();
    env.pull_requests.insert(
        "7".to_string(),
        PullRequestRecord {
            id: "7".to_string(),
            title: "Staged AST".to_string(),
            author: "omp".to_string(),
            diff_summary: "+5 -1".to_string(),
        },
    );
    env.agent_yields.insert(
        "worker-1".to_string(),
        JsonValue::Object(BTreeMap::from([(
            "findings".to_string(),
            JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([(
                "path".to_string(),
                JsonValue::Str("src/core.rs".to_string()),
            )]))]),
        )])),
    );

    assert!(matches!(
        router.write("pr://7", "mut", &mut env),
        Err(UriError::ImmutableScheme(_))
    ));
    router.write("memory://key", "val", &mut env)?;
    assert_eq!(router.read("memory://key", &env)?.content, "val");
    assert_eq!(
        router.read("agent://worker-1/findings.0.path", &env)?.content,
        "src/core.rs"
    );

    let mut vfs = InMemoryVfs::new();
    vfs.write_file("a.rs", "let a = x.unwrap();");
    vfs.write_file("b.rs", "let b = y.unwrap();");
    let before = vfs.digest();

    let mut queue = StagedActionQueue::new();
    let preview = preview_ast_edit(
        &mut queue,
        &vfs,
        &["a.rs", "b.rs"],
        &AstEditRule {
            pattern: ".unwrap()".to_string(),
            replacement: "?".to_string(),
        },
        "Đổi sang ?",
    )?;
    assert_eq!(preview.notice, PREVIEW_PENDING_NOTICE);
    assert_eq!(vfs.digest(), before);

    // Làm trôi tệp b.rs -> resolve phải thất bại nguyên tử và giữ pending.
    vfs.write_file("b.rs", "let b = other.unwrap();");
    assert!(matches!(
        resolve_staged_action(&mut queue, &mut vfs, "Áp dụng"),
        Err(StageError::StaleTarget { ref path, .. }) if path == "b.rs"
    ));
    assert_eq!(vfs.get("a.rs"), Some("let a = x.unwrap();"));
    assert!(queue.is_pending());

    let disc = reject_staged_action(&mut queue, "Tệp đã đổi")?;
    assert!(matches!(disc, ResolveOutcome::Discarded { .. }));
    assert!(!queue.is_pending());
    Ok(())
}
```

</details>

---

### Bài 4 — Cô lập CoW `WorkspaceOverlay`, Luật giao hoán, `Workpool` & `YieldSchema`

Viết hàm `pub fn exercise_step5_cow_overlay_workpool_and_yield_schema() -> Result<(), Box<dyn std::error::Error>>`:
1. Tạo `base` gồm `"a.rs"` (`"line1\nline2\nline3"`) và `"b.rs"` (`"b0"`). Cho hai worker độc lập sửa `"a.rs"` (từ `WorkspaceOverlay` riêng) thành `"a1"` và `"b.rs"` thành `"b1"`. Chứng minh `base` không bị thay đổi và `merge_overlays(&base, &[d1, d2]) == merge_overlays(&base, &[d2, d1])`.
2. Cho hai worker khác sửa đè cùng dòng 1 của `"a.rs"` (`"mine"` vs `"theirs"`), lấy `ConflictEntry` nạp vào `UrlEnv::conflicts` và giải quyết qua `router.write("conflict://1", "@theirs", &mut env)`.
3. Tạo `Workpool` giới hạn 1 worker đồng thời, nạp `"t1"` và `"t2"`, chứng minh `dispatch_ready` chỉ giao 1 việc mỗi đợt; hoàn tất `"t1"` qua `YieldSchema` đòi trường bắt buộc `"score": Int`, rồi kiểm tra thiếu trường bị từ chối.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Dùng `ov.into_delta("w1")` và nhân bản `WorkerDelta` để thử cả hai hoán vị trong `merge_overlays`.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_step5_cow_overlay_workpool_and_yield_schema()
-> Result<(), Box<dyn std::error::Error>> {
    let base = BTreeMap::from([
        ("a.rs".to_string(), "line1\nline2\nline3".to_string()),
        ("b.rs".to_string(), "b0".to_string()),
    ]);
    let mut ov1 = WorkspaceOverlay::new(base.clone());
    ov1.write("a.rs", "a1");
    assert_eq!(ov1.base().get("a.rs").map(String::as_str), Some("line1\nline2\nline3"));

    let mut ov2 = WorkspaceOverlay::new(base.clone());
    ov2.write("b.rs", "b1");

    let d1 = ov1.into_delta("w1");
    let d2 = ov2.into_delta("w2");
    let m12 = merge_overlays(&base, &[d1.clone(), d2.clone()]);
    let m21 = merge_overlays(&base, &[d2, d1]);
    assert!(m12.clean);
    assert_eq!(m12, m21);

    let mut c1 = WorkspaceOverlay::new(base.clone());
    c1.write("a.rs", "mine\nline2\nline3");
    let mut c2 = WorkspaceOverlay::new(base.clone());
    c2.write("a.rs", "theirs\nline2\nline3");
    let clash = merge_overlays(&base, &[c1.into_delta("c1"), c2.into_delta("c2")]);
    assert!(!clash.clean);

    let router = InternalUrlRouter::with_builtin_schemes();
    let mut env = UrlEnv::default();
    for c in clash.conflicts {
        env.conflicts.insert(c.id.clone(), c);
    }
    router.write("conflict://1", "@theirs", &mut env)?;
    assert!(router.read("conflict://1/resolved", &env)?.content.starts_with("theirs"));

    let mut pool = Workpool::new("ex4", 1);
    pool.enqueue("t1", "p1");
    pool.enqueue("t2", "p2");
    let batch1 = pool.dispatch_ready();
    assert_eq!(batch1.len(), 1);
    assert_eq!(pool.status().queued, 1);

    let schema = YieldSchema {
        fields: BTreeMap::from([(
            "score".to_string(),
            YieldFieldSpec {
                kind: YieldType::Int,
                required: true,
            },
        )]),
    };
    let bad = JsonValue::Object(BTreeMap::new());
    assert!(validate_yield_value(&schema, &bad).is_err());

    let ok_val = JsonValue::Object(BTreeMap::from([("score".to_string(), JsonValue::Int(100))]));
    pool.complete_item("t1", ok_val, &schema, WorkspaceOverlay::new(base))?;
    assert_eq!(pool.dispatch_ready().len(), 1);
    Ok(())
}
```

</details>

---

### Bài 5 — `AdvisorWatcher` bảo vệ bí mật, `StablePrefix`, `LiveSteeringChannel` & `SpeculativeCoordinator`

Viết hàm `pub fn exercise_step6_and_7_advisor_prefix_steering_and_speculative() -> Result<(), Box<dyn std::error::Error>>`:
1. Kiểm tra `render_advisor_delta_chunks` trả `None` và `AdvisorWatcher::observe_turn` trả `AdvisorTurnOutcome::RedactionAborted` khi bí mật bị xé qua hai thông điệp, đồng thời kiểm tra mô hình cố vấn trả `Err` làm tăng `consecutive_failures` nhưng vẫn bảo toàn `notes()`.
2. Kiểm tra `StablePrefix::build` cho kết quả hit (`false`) khi nạp lại cùng công cụ dù đảo ngược thứ tự mảng đầu vào.
3. Kiểm tra `LiveSteeringChannel` nhận `s1` (`AcceptedLive`), hoãn `s2` (`DeferredToBoundary`), rồi từ chối `s3` (`BlockedByDeferred`), và `drain_ordered()` giữ đúng `[s1, s2, s3]`.
4. Kiểm tra `SpeculativeCoordinator::reconcile_final_calls` commit `"sp1"` có tham số khớp `canonical_json` nhưng loại bỏ `"sp2"` bị sửa tham số.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Để kích hoạt nhánh `DeferredToBoundary` cho `s2`, truyền `false` vào `try_claim_live(false)`, sau đó truyền `true` cho `s3` để kiểm chứng bất biến không nhảy cóc.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_step6_and_7_advisor_prefix_steering_and_speculative()
-> Result<(), Box<dyn std::error::Error>> {
    struct ErrAdvisor;
    impl AdvisorModel for ErrAdvisor {
        fn review(&self, _: &[String]) -> Result<Option<(AdvisorSeverity, String)>, String> {
            Err("upstream 503".to_string())
        }
    }

    let obf = SecretObfuscator::new().with_secret("SEC\nUser: 123");
    let split_secret_delta = vec![
        TranscriptMsg::User {
            id: "1".to_string(),
            content: "tok=SEC".to_string(),
            queued_live: false,
        },
        TranscriptMsg::User {
            id: "2".to_string(),
            content: "123".to_string(),
            queued_live: false,
        },
    ];
    assert!(render_advisor_delta_chunks(&split_secret_delta, &obf, false).is_none());

    let mut watcher = AdvisorWatcher::new(3);
    assert_eq!(
        watcher.observe_turn(&split_secret_delta, &ErrAdvisor, &obf, false, 1),
        AdvisorTurnOutcome::RedactionAborted
    );
    let safe_delta = vec![TranscriptMsg::User {
        id: "3".to_string(),
        content: "ok".to_string(),
        queued_live: false,
    }];
    assert!(matches!(
        watcher.observe_turn(&safe_delta, &ErrAdvisor, &SecretObfuscator::new(), false, 2),
        AdvisorTurnOutcome::RolledBackOnError { retained_notes: 0, .. }
    ));
    assert_eq!(watcher.consecutive_failures(), 1);

    let mut prefix = StablePrefix::new();
    let t1 = ToolDecl {
        name: "a".to_string(),
        description: "da".to_string(),
        schema_json: "{}".to_string(),
        presentation_order: 1,
    };
    let t2 = ToolDecl {
        name: "b".to_string(),
        description: "db".to_string(),
        schema_json: "{}".to_string(),
        presentation_order: 2,
    };
    let sys = vec!["sys".to_string()];
    assert!(prefix.build(&sys, &[t2.clone(), t1.clone()]));
    assert!(!prefix.build(&sys, &[t1, t2]));

    let mut steering = LiveSteeringChannel::new();
    for id in ["s1", "s2", "s3"] {
        steering.enqueue(TranscriptMsg::User {
            id: id.to_string(),
            content: id.to_string(),
            queued_live: true,
        });
    }
    assert_eq!(
        steering.try_claim_live(true),
        LiveClaimOutcome::AcceptedLive("s1".to_string())
    );
    assert_eq!(
        steering.try_claim_live(false),
        LiveClaimOutcome::DeferredToBoundary("s2".to_string())
    );
    assert_eq!(steering.try_claim_live(true), LiveClaimOutcome::BlockedByDeferred);
    let ordered: Vec<String> = steering
        .drain_ordered()
        .into_iter()
        .filter_map(|m| match m {
            TranscriptMsg::User { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(ordered, vec!["s1", "s2", "s3"]);

    let mut coord = SpeculativeCoordinator::new();
    let a1 = JsonValue::Object(BTreeMap::from([("p".to_string(), JsonValue::Str("1".to_string()))]));
    let a2 = JsonValue::Object(BTreeMap::from([("p".to_string(), JsonValue::Str("2".to_string()))]));
    coord.launch_speculative("sp1", "read", &a1, |_| "out1".to_string())?;
    coord.launch_speculative("sp2", "read", &a2, |_| "out2".to_string())?;
    let finals = BTreeMap::from([
        ("sp1".to_string(), a1),
        (
            "sp2".to_string(),
            JsonValue::Object(BTreeMap::from([("p".to_string(), JsonValue::Str("changed".to_string()))])),
        ),
    ]);
    let res = coord.reconcile_final_calls(&finals)?;
    assert!(matches!(res[0], ReconcileDecision::Committed { .. }));
    assert!(matches!(res[1], ReconcileDecision::Discarded { .. }));
    Ok(())
}
```

</details>

---

## 11. Tóm tắt, Checklist hoàn thành & Nguồn tham chiếu

- **Hashline v2 (`crates/edit`):** Tiêu đề `[path#4HEX]` streaming `Xxh32`, định vị `N.=M` / `N*` / `<N` / `>N` / `>N*` / mỏ neo cuối tệp, thanh ghi `@reg` giao dịch, `seen_lines`, chặn boundary-echo, `NOOP_HARD_LIMIT = 3` và phục hồi an toàn `relocate_lines` — gọn hơn, an toàn hơn và giải quyết trọn vẹn va chạm 8-bit của Hashline v1 ([Chương 114](chuong_114.md)).
- **TTSR 3 tầng:** Đánh giá tăng tiến `line_local`, kiểm tra AST sau khi chốt tham số, phán quyết theo lô ở ngưỡng `0.7`, và `rollback_and_inject` phẫu thuật bảo toàn tin nhắn `User` kèm bản ghi sống qua compaction.
- **`InternalUrlRouter` & Sửa hai pha:** Hợp nhất 5 giao thức `scheme://` với ranh giới `immutable`; xem trước không chạm VFS rồi `resolve` toàn bộ nguyên tử hoặc `reject` sạch.
- **CoW, `Advisor` & Đường nóng:** `WorkspaceOverlay` giao hoán trên tệp rời nhau + trộn 3 chiều + đẩy xung đột về `conflict://`; `AdvisorWatcher` bảo vệ bí mật xuyên ranh giới chunk; `StablePrefix`, `LiveSteeringChannel` và `SpeculativeCoordinator` giữ hiệu năng KV-cache và thứ tự chặt chẽ.

### Checklist hoàn thành khi tự kiểm thử

- [x] `code/ch117/Cargo.toml` dùng Rust 2024 thuần `std`, `[dependencies]` trống, `#![forbid(unsafe_code)]`, không có `#![allow(dead_code)]`.
- [x] `rustc --edition 2024 --test -D warnings -o /tmp/wf_ch117 code/ch117/src/main.rs && /tmp/wf_ch117` đạt 0 cảnh báo và pass toàn bộ 50/50 unit tests.
- [x] 3/3 điểm kiểm tra tư duy chủ động, bảng đối chiếu liên ngôn ngữ, hộp đối mẫu Effective Rust (`❌` vs `✅`) và bảng tra cứu `rustc` (`E0xxx`).
- [x] `python3 scripts/check-book-code.py --chapters 117` biên dịch sạch toàn bộ khối mã và cả 5 lời giải trong `mod sol`.
- [x] `python3 scripts/check-katex.py --chapters 117` báo 0 lỗi KaTeX và `scripts/check-docs.py` xanh.

### Nguồn mã nguồn thật & đọc tiếp

- [can1357/oh-my-pi (`v19.4.6` @ `fd4503d9cf0441b001e047d5f5cea82f0f493e33`)](https://github.com/can1357/oh-my-pi): các thành phần tham chiếu trực tiếp `crates/edit`, `crates/iso`, `packages/coding-agent/src/{export/ttsr.ts,session/ttsr-coordinator.ts,internal-urls,tools/resolve.ts,task,advisor}`, và `packages/agent/src/{append-only-context,live-steering,speculative-execution}.ts`.

Chương trước: [Chương 116 — Pi](chuong_116.md) · Chương tiếp theo: [Chương 118 — Xây Dựng OpenSEO Từ Đầu](chuong_118.md). Đọc tiếp toàn cảnh giáo trình tại [ROADMAP](ROADMAP.md), [Phụ lục A](PHU_LUC_A_FANTASY_LAND.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Gary Bernhardt — *Functional Core, Imperative Shell* (SCNA, 2012) & Greg Young — *CQRS Documents and Event Sourcing*.
2. Gérard Huet — *The Zipper* (Journal of Functional Programming 7(5), 1997): duyệt và chỉnh sửa cấu trúc cây bất biến.
3. Các kho mã nguồn mở tham chiếu clean-room: `anomalyco/opencode` (MIT), `every-app/open-seo` (MIT), `nexu-io/open-design` (Apache-2.0).
