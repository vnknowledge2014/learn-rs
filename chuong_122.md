# Chương 122: Ngữ Cảnh Trượt, Trí Nhớ Bền Vững, Lập Kế Hoạch Typestate & Tự Phục Hồi (Context Compaction, Persistent Memory, Typestate Planning & Self-Correction)

> **Chuyển thể sạch hoàn toàn sang Rust 2024 thuần `std` (0 crate ngoài)** từ **Modules 04–07** của khóa học [Agent Harness Course (`jiminelee/agent-harness-course`, MIT)](https://jiminelee.github.io/agent-harness-course/). Mọi cơ chế quản lý cửa sổ token, lưu trữ trí nhớ, kiểm tra DAG kế hoạch bằng **Typestate** lúc biên dịch, và vòng phản biện sửa lỗi đều chạy ngoại tuyến tất định và sẵn sàng cho `wasm32-wasip1`.

Ở Chương 121, chúng ta đã có một tác tử chạy vòng lặp gọi công cụ. Nhưng ngay khi bước sang bài toán dài hơn 10 lượt hoặc chạy qua nhiều ngày, tác tử thô sơ sẽ vấp liên tiếp vào 4 bức tường:
1. **Tràn ngữ cảnh (Context Overflow):** Lịch sử dài quá `max_tokens`, hoặc cắt bừa khiến tác tử *quên mất mục tiêu ban đầu*.
2. **Mất trí nhớ (Stateless Amnesia):** Tắt chương trình là mất sạch quy tắc, sở thích và bài học đã rút ra ở phiên trước.
3. **Làm việc cảm tính (No Decomposition):** Tác tử nhảy ngay vào hành động khi chưa vạch đồ thị phụ thuộc (DAG), thậm chí chạy bước sau trước khi bước tiền đề hoàn thành.
4. **Sụp đổ hoặc lặp vô tận khi gặp lỗi (Fragile Error Loops):** Không phân biệt lỗi tạm thời (`429`), lỗi sai định dạng tham số (`MalformedToolCall`), và lỗi chí tử (`401 Unauthorized`).

Chương 122 dựng lên cả bốn hệ thống phòng thủ cho tác tử theo triết lý **bất biến kiểu tĩnh của Rust**.

---

## Mục tiêu chương

- Thiết kế `ContextManager` tự động nén các bước trung gian khi vượt ngưỡng token nhưng **luôn ghim bất biến** `System Prompt` và `Original Goal`.
- Xây dựng trait `MemoryStore` với hai cài đặt đối xứng: `InMemoryStore` (WASM/test) và `JsonFileStore` ghi nguyên tử qua file `.tmp` + `rename` trên native.
- Biểu diễn chu trình `Plan -> Execute -> Synthesize` bằng **Rust Typestate (`PlanSession<Draft | Executing | Done>`)** kết hợp thuật toán Kahn kiểm tra DAG không chu trình.
- Cài đặt `ReflectionRunner` phân loại 3 nhóm lỗi (`Transient`, `MalformedToolCall`, `Fatal`), dừng ngay lập tức với lỗi `Fatal` và truyền gợi ý tự phản biện cho lần thử kế tiếp.

---

## 1. Bốn Khớp Nối Bảo Vệ Vòng Đời Tác Tử

Hãy hình dung tác tử dài hơi như một phi hành đoàn thám hiểm qua nhiều ngày:

```
┌──────────────────────────────────────────────────────────────────────┐
│ M04: ContextManager — Ghim la bàn (System + Goal), cuộn nhật ký cũ   │
├──────────────────────────────────────────────────────────────────────┤
│ M05: MemoryStore    — Sổ tay bền vững vượt qua từng phiên làm việc   │
├──────────────────────────────────────────────────────────────────────┤
│ M06: PlanSession    — Typestate: Draft ──(Kahn DAG)──▶ Executing ──▶ │
│                       Done (chặn gọi complete/synthesize sai pha)    │
├──────────────────────────────────────────────────────────────────────┤
│ M07: ReflectionRunner — Phân loại lỗi -> Phản biện -> Retry có trần │
└──────────────────────────────────────────────────────────────────────┘
```

| Module gốc (`agent-harness-course`) | Cấu trúc Rust 2024 (`ch122`) | Đảm bảo kỹ thuật vượt trội Python |
|---|---|---|
| `module04_context_management.py` | `context::ContextManager` + `CompactionStats` | Tách biệt `pinned_system` & `pinned_goal` khỏi `stream` nên không thể vô tình xóa nhầm khi trượt |
| `module05_persistent_memory.py` | `trait MemoryStore`, `InMemoryStore`, `JsonFileStore` | Chuỗi record escape an toàn tab/newline; ghi nguyên tử `.tmp -> rename` tránh rách file khi mất điện |
| `module06_planning.py` | `PlanSession<Draft \| Executing \| Done>` | **Biên dịch lỗi ngay** nếu gọi `complete_step` trên bản nháp hoặc đọc `synthesis()` trước khi xong hết bước |
| `module07_error_recovery.py` | `ErrorClass`, `RetryPolicy`, `ReflectionRunner` | Chặn retry vô nghĩa khi gặp `401/403` (`Fatal`), chỉ tiêm `reflection_hint` khi lỗi tham số/tạm thời |

---

## 2. Quản Lý Ngữ Cảnh Với Ghim Bất Biến (`M04`)

Sai lầm kinh điển khi tự làm bộ nhớ đệm ngữ cảnh là giữ `messages[-N:]` (giữ `N` tin nhắn cuối). Khi hội thoại vượt ngưỡng, `messages[0]` (chỉ dẫn hệ thống) và `messages[1]` (yêu cầu gốc của người dùng) bị đẩy khỏi cửa sổ trước tiên — khiến tác tử mất phương hướng hoàn toàn.

`ContextManager` trong `ch122` khóa bất biến này bằng cấu trúc dữ liệu chứ không bằng lời hứa:
- `pinned_system: Option<ContextEntry>` và `pinned_goal: Option<ContextEntry>` nằm ngoài mảng `stream`.
- Hàm `render_window()` luôn lắp lại theo thứ tự `[pinned_system, pinned_goal, ...stream]`.
- Khi `total_tokens() > max_tokens`, `compact_if_needed()` chỉ rút gọn phần đầu của `stream` (giữ nguyên `keep_recent` bước mới nhất) thành một bản `[Tóm tắt K bước trước: ...]`, hoặc tỉa thêm đầu `stream` nếu ngân sách quá hẹp — nhưng **tuyệt đối không bao giờ chạm vào System và Goal**.

```rust,ignore
let mut ctx = ContextManager::new(45, 2);
ctx.set_system("System: Rust Harness");
ctx.set_goal("Goal: Deploy service");
ctx.push_step(MessageKind::Thought, "Kiểm tra kết nối...");
// Dù đẩy thêm hàng chục bước, win[0] và win[1] vẫn giữ nguyên System & Goal.
```

---

## 3. Kho Trí Nhớ Bền Vững CRUD & Ghi Nguyên Tử (`M05`)

Khác với ngữ cảnh ngắn hạn trong một phiên (`ContextManager`), **Persistent Memory** lưu các `MemoryEntry { key, value, category, updated_tick }` thuộc 4 nhóm: `Fact`, `Preference`, `Procedure`, `Lesson`.

Hai đặc điểm đáng chú ý trong `mod memory`:
1. **Tách giao diện và nền tảng:** `InMemoryStore` dùng `BTreeMap<String, MemoryEntry>` thuần `std`, chạy mượt mà trên cả WebAssembly `wasm32-wasip1`. Trên native (`#[cfg(not(target_arch = "wasm32"))]`), `JsonFileStore` bọc `InMemoryStore` và đồng bộ xuống đĩa sau mỗi thao tác `save` / `delete`.
2. **Atomic Write Pattern:** `JsonFileStore::flush()` không mở file đích ghi đè trực tiếp (dễ gây file hỏng nửa chừng nếu tiến trình tắt giữa lúc ghi). Thay vào đó, nó ghi vào file tạm `.tmp` rồi gọi `std::fs::rename(&tmp_path, &self.path)` để hệ điều hành tráo đổi con trỏ file một cách nguyên tử.
3. **Xếp hạng tìm kiếm tất định:** `search(query)` tìm kiếm không phân biệt hoa thường trên `key`, `value`, `category`, sau đó sắp xếp giảm dần theo `updated_tick` rồi tăng dần theo `key`.

---

## 4. Lập Kế Hoạch Bằng Typestate & Thuật Toán Kahn (`M06`)

Trong Python, một lớp `Plan` thường kiểm tra trạng thái bằng biến `self.status = "draft"` rồi ném ngoại lệ `RuntimeError` nếu lập trình viên gọi sai thứ tự. Rust cho phép chúng ta **nâng kiểm tra vòng đời từ runtime lên compile-time** nhờ **Typestate Pattern** với `PhantomData<State>`:

```
  PlanSession<Draft>
      │ .add_step(id, desc, deps)
      │ .validate_and_start()  ──(Thuật toán Kahn kiểm DAG)──▶ Err(CyclicGraph / UnknownDependency)
      ▼
  PlanSession<Executing>
      │ .ready_steps()         ──(chỉ trả bước mọi deps đã Completed)
      │ .complete_step(id, out) / .fail_step(id, err)
      │ .synthesize(summary)   ──(kiểm remaining Pending == 0)
      ▼
  PlanSession<Done>
      └─ .goal(), .synthesis(), .steps()
```

Lợi ích kép:
- **Kiểm tra cấu trúc ngay đầu vào:** `validate_and_start(self)` tiêu thụ (`move`) `PlanSession<Draft>`, dựng bảng bậc vào (`indegree`) và chạy **Kahn topological sort**. Nếu có chu trình (`A -> B -> A`) hoặc phụ thuộc ma (`step -> ghost`), phiên thực thi thậm chí không thể được tạo ra.
- **Khóa quyền gọi hàm:** Trình biên dịch Rust không cho phép gọi `complete_step` trên `PlanSession<Draft>` hay `PlanSession<Done>`, và không cho đọc `synthesis()` khi bước phụ thuộc chưa kết thúc.

---

## 5. Phân Loại Lỗi & Vòng Tự Phản Biện (`M07`)

Thử lại mù quáng (`retry 3 times`) vừa tốn chi phí vừa nguy hiểm: nếu token xác thực bị từ chối (`401 Unauthorized`), thử lại 100 lần vẫn vô ích; còn nếu mô hình truyền thiếu trường JSON (`MalformedToolCall`), thử lại nguyên trạng với đầu vào cũ cũng thất bại y hệt!

`ReflectionRunner` giải quyết triệt để qua 3 pha:
1. **`classify_error`:**
   - `Fatal` (`401`, `unauthorized`, `forbidden`, `blocked`): **Dừng ngay ở lần đầu (`attempts == 1`)** và đánh dấu `fatal: true`.
   - `MalformedToolCall` (`invalid`, `missing`, `parse`, `unknown tool`, `schema`): Tạo chuỗi `reflection_hint` hướng dẫn mô hình sửa định dạng tham số ở lượt kế tiếp.
   - `Transient` (timeout, 429, 503): Cho phép thử lại tới `max_attempts`.
2. **Bảo vệ biên:** `max_attempts.max(1)` ngăn chặn cấu hình `0` làm rớt vòng lặp không hồi đáp.

---

## 6. Chạy Demo & Kiểm Thử `ch122`

```bash
cd code
cargo run -p ch122
cargo test -p ch122
```

---

## 7. Bài Tập Thực Hành

### Bài 1 — Ghim Bất Biến Ngữ Cảnh & Xếp Hạng Trí Nhớ

Viết hàm `pub fn exercise_context_and_memory()`:
1. Tạo `ContextManager::new(40, 1)`, đặt `set_system("SYS_CORE")` và `set_goal("GOAL_DEPLOY")`. Đẩy liên tiếp 6 bước `MessageKind::Thought` dài mỗi bước 32 ký tự. Xác nhận cửa sổ trả về từ `render_window()` luôn có phần tử `[0]` là `"SYS_CORE"`, `[1]` là `"GOAL_DEPLOY"`, và độ dài tổng cửa sổ không vượt quá `4` phần tử.
2. Trên `InMemoryStore`, lưu 2 mục cùng nhắc tới `"json"`: `"old_rule"` (`updated_tick: 1`) và `"new_rule"` (`updated_tick: 10`), sau đó xóa `"old_rule"`. Xác nhận kết quả `search("json")` ban đầu xếp `"new_rule"` lên trước và sau khi xóa chỉ còn 1 mục.

<details><summary>Gợi ý</summary>

Dùng `ctx.render_window()` để kiểm tra thứ tự phần tử ở chỉ số `0` và `1`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_context_and_memory() {
    let mut ctx = ContextManager::new(40, 1);
    ctx.set_system("SYS_CORE");
    ctx.set_goal("GOAL_DEPLOY");
    for i in 0..6 {
        ctx.push_step(
            MessageKind::Thought,
            format!("step {i} verifying workspace crate metadata"),
        );
    }
    let window = ctx.render_window();
    assert_eq!(window[0].text, "SYS_CORE");
    assert_eq!(window[1].text, "GOAL_DEPLOY");
    assert!(window.len() <= 4);

    let mut store = InMemoryStore::new();
    store
        .save(MemoryEntry {
            key: "old_rule".to_string(),
            value: "parse json loosely".to_string(),
            category: MemoryCategory::Fact,
            updated_tick: 1,
        })
        .expect("save old");
    store
        .save(MemoryEntry {
            key: "new_rule".to_string(),
            value: "parse json strictly with BTreeMap".to_string(),
            category: MemoryCategory::Lesson,
            updated_tick: 10,
        })
        .expect("save new");

    let hits = store.search("json");
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].key, "new_rule");

    store.delete("old_rule").expect("delete old");
    assert_eq!(store.search("json").len(), 1);
}
```

</details>

---

### Bài 2 — Typestate Planner Chặn Chu Trình & Thứ Tự Phụ Thuộc

Viết hàm `pub fn exercise_typestate_dag_planner()`:
1. Dựng một `PlanSession::new("Cycle Check")` chứa 3 bước `a -> b -> c -> a`. Xác nhận `validate_and_start()` trả `Err(PlanError::CyclicGraph)`.
2. Dựng một `PlanSession::new("Release Flow")` với 3 bước dạng kim cương nhẹ: `"prep"` (không phụ thuộc), `"compile"` & `"audit"` (cùng phụ thuộc `"prep"`), và `"publish"` (phụ thuộc cả `"compile"` và `"audit"`). Kiểm chứng:
   - Không thể gọi `complete_step("publish", ...)` trước khi `"compile"` và `"audit"` hoàn thành.
   - Sau khi hoàn thành lần lượt theo `ready_steps()`, gọi `synthesize("Release ready")` thành công và lấy được `done.synthesis() == "Release ready"`.

<details><summary>Gợi ý</summary>

`ready_steps()` trả về danh sách tham chiếu bất biến, hãy thu thập `Vec<String>` tên các `id` sẵn sàng trước khi gọi `complete_step` trên `&mut exec`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_typestate_dag_planner() {
    let mut bad = PlanSession::new("Cycle Check");
    bad.add_step("a", "A", vec!["c".to_string()]).expect("add a");
    bad.add_step("b", "B", vec!["a".to_string()]).expect("add b");
    bad.add_step("c", "C", vec!["b".to_string()]).expect("add c");
    assert_eq!(bad.validate_and_start().unwrap_err(), PlanError::CyclicGraph);

    let mut good = PlanSession::new("Release Flow");
    good.add_step("prep", "Prepare env", vec![]).expect("prep");
    good.add_step("compile", "Compile code", vec!["prep".to_string()])
        .expect("compile");
    good.add_step("audit", "Security audit", vec!["prep".to_string()])
        .expect("audit");
    good.add_step(
        "publish",
        "Publish artifact",
        vec!["compile".to_string(), "audit".to_string()],
    )
    .expect("publish");

    let mut exec = good.validate_and_start().expect("valid DAG");
    assert!(matches!(
        exec.complete_step("publish", "early"),
        Err(PlanError::DependencyNotReady { .. })
    ));

    loop {
        let batch: Vec<String> = exec
            .ready_steps()
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        if batch.is_empty() {
            break;
        }
        for id in batch {
            exec.complete_step(&id, format!("done:{id}")).expect("step");
        }
    }

    let done = exec.synthesize("Release ready").expect("synthesize");
    assert_eq!(done.synthesis(), "Release ready");
    assert_eq!(done.steps().len(), 4);
}
```

</details>

---

### Bài 3 — Vòng Phản Biện Tự Sửa Lỗi & Cắt Sớm Lỗi Fatal

Viết hàm `pub fn exercise_reflection_recovery()`:
1. Chạy `ReflectionRunner::new(RetryPolicy { max_attempts: 4, allow_reflection_on_malformed: true })` với tác vụ mà lần 1 trả `Err("missing required field 'expression'")`, lần 2 nhận được `hint` chứa `"missing required field"` và trả `Ok(42)`. Xác minh `RecoveryOutcome::Succeeded { value: 42, attempts: 2, .. }` và `trace.len() == 1`.
2. Chạy cùng runner đó với tác vụ trả `Err("401 unauthorized token")`. Xác minh bộ đếm số lần gọi dừng ngay ở `attempts == 1` và `fatal == true`.

<details><summary>Gợi ý</summary>

`RecoveryOutcome` là enum có hai nhánh `Succeeded { value, attempts, trace }` và `Exhausted { attempts, last_error, fatal, trace }`.

</details>

<details><summary>Lời giải</summary>

```rust
pub fn exercise_reflection_recovery() {
    let runner = ReflectionRunner::new(RetryPolicy {
        max_attempts: 4,
        allow_reflection_on_malformed: true,
    });

    let ok_res = runner.run(|attempt, hint| {
        if attempt == 1 {
            Err("missing required field 'expression'".to_string())
        } else {
            assert!(
                hint.unwrap_or("").contains("missing required field"),
                "expected reflection hint on attempt 2"
            );
            Ok(42)
        }
    });
    match ok_res {
        RecoveryOutcome::Succeeded {
            value,
            attempts,
            trace,
        } => {
            assert_eq!(value, 42);
            assert_eq!(attempts, 2);
            assert_eq!(trace.len(), 1);
            assert_eq!(trace[0].error_class, ErrorClass::MalformedToolCall);
        }
        RecoveryOutcome::Exhausted { .. } => panic!("expected recovery success"),
    }

    let mut fatal_calls = 0usize;
    let fatal_res: RecoveryOutcome<()> = runner.run(|_, _| {
        fatal_calls += 1;
        Err("401 unauthorized token".to_string())
    });
    assert_eq!(fatal_calls, 1);
    assert!(matches!(
        fatal_res,
        RecoveryOutcome::Exhausted {
            attempts: 1,
            fatal: true,
            ..
        }
    ));
}
```

</details>

---

Chương trước: [Chương 121 — Từ Một Lời Gọi LLM Đến Vòng Lặp Tác Tử & Sổ Đăng Ký Công Cụ Định Kiểu](chuong_121.md) | Chương tiếp: [Chương 123 — Thực Thi Song Song, Hàng Rào An Toàn HITL, Truy Vết Observability & Đa Tác Tử](chuong_123.md). Tham khảo thêm [OUTLINE Chủ đề 31](docs/CHU_DE_31_OUTLINE.md), [ROADMAP](ROADMAP.md) và [Bảng thuật ngữ](GLOSSARY.md).
