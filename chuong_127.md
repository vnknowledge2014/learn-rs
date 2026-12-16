# Chương 127: Trình Biên Dịch & Máy Ảo Bytecode Từ Số Không — Lexer, Pratt Parser, Type Checker & Stack VM (Crafting a Compiler & Bytecode VM)

> **Phạm vi thực thi (Thuần `std` & Không `unsafe`):** Toàn bộ đường ống trình biên dịch và máy ảo trong [code/ch127/src/main.rs](./code/ch127/src/main.rs) (`Lexer<'src>`, `Parser<'src>`, `TypeChecker`, `Compiler`, `Vm`, `GcHeap`) được viết từ đầu trên Rust 2024 thuần `std`, `#![forbid(unsafe_code)]`, hoàn toàn xác định và chạy thẳng trên bộ nhớ an toàn không cần JIT hay LLVM/Cranelift. Trong sản xuất khi cần sinh mã máy gốc, hãy kết hợp **Cranelift** hoặc **Inkwell (LLVM)**; chương này giải phẫu rành mạch toàn bộ chuỗi biên dịch front-end lẫn back-end.

## Giới thiệu & Mục tiêu học tập

Tại [Chương 69](./chuong_69.md) hay trong một số hệ thống xử lý DSL, nhiều bản mẫu chỉ dừng ở cây biểu thức thô (`tree-walking evaluator`) vốn phải cấp phát đệ quy trên từng phép tính và chậm hơn máy thực hàng chục lần vì miss cache nhánh cây AST. Một trình biên dịch và máy ảo bytecode hoàn chỉnh theo truyền thống *Crafting Interpreters* giải quyết trọn vẹn bài toán này qua **năm tầng biến đổi nối tiếp**:

```text
  Mã nguồn (&'src str)
         │
         ▼
  ┌──────────────────┐   Token<'src> zero-copy + Span { offset, len, line }
  │ 1. Lexer<'src>   │───────────────────────────────────────────────────────┐
  └──────────────────┘                                                       │
         │                                                                   │
         ▼                                                                   │
  ┌──────────────────┐   Pratt Top-Down Operator Precedence -> AST          │
  │ 2. Parser<'src>  │                                                       │
  └──────────────────┘                                                       │
         │                                                                   │
         ▼                                                                   │
  ┌──────────────────┐   Suy diễn & Kiểm soát kiểu tĩnh + Đường return      │
  │ 3. TypeChecker   │                                                       │
  └──────────────────┘                                                       │
         │                                                                   │
         ▼                                                                   │
  ┌──────────────────┐   Mảng OpCode phẳng + Nhảy vá đích (Backpatching)     │
  │ 4. Compiler      │                                                       │
  └──────────────────┘                                                       │
         │                                                                   ▼
         ▼                                                    Mọi lỗi mang số dòng
  ┌──────────────────┐   Stack + CallFrame + GcHeap Mark-Sweep 3 pha
  │ 5. Stack Vm      │───────────────────────────────────────────────────────► Kết quả / VmError
  └──────────────────┘
```

Tổng quan các thành phần được xác minh bởi `32` bài kiểm thử đơn vị trong [code/ch127/src/main.rs](./code/ch127/src/main.rs):

| Giai đoạn (`ch127`) | Kiểu dữ liệu cốt lõi | Bất biến & Bài toán được giải quyết |
|---|---|---|
| Từ vựng | `Lexer<'src>`, `Token<'src>`, `Span` | Quét zero-copy giữ lát cắt `&'src str` trực tiếp trên chuỗi nguồn |
| Phân tích cú pháp | `Parser<'src>`, `Expr`, `Stmt`, `FnDecl` | Pratt Parsing kiểm soát độ ưu tiên, kết hợp trái/phải, gọi hàm & block |
| Kiểm tra kiểu tĩnh | `TypeChecker`, `Ty::{Int, Bool, Str, Void}` | Phát hiện sai kiểu, thiếu nhánh `return`, sai số đối số trước lúc sinh mã |
| Sinh Bytecode | `Compiler`, `Chunk`, `OpCode`, `Chunk::disassemble` | Mã phẳng liên tiếp thân thiện cache, vá nhãn nhảy tiến/lùi & đoản mạch `&&`/`||` |
| Thực thi & GC | `Vm`, `CallFrame`, `Value`, `GcHeap` | Ngăn xếp khung hàm đệ quy giới hạn tầng + Mark-Sweep thu hồi cả chu trình vòng |

Mục tiêu học tập:
- Thiết kế **Lexer zero-copy** theo lifetime `'src`, tránh sao chép `String` cho hàng nghìn định danh.
- Nắm vững **Pratt Parsing (Top-Down Operator Precedence)** bằng cặp `(l_bp, r_bp)` — gọn hơn gấp nhiều lần so với chuỗi hàm đệ quy `parse_equality -> parse_term -> parse_factor`.
- Cài đặt **Static Type Checker** hai pha (gom chữ ký toàn cục trước, kiểm tra thân hàm & mọi nhánh `return` sau) cho phép đệ quy hỗ tương.
- Hiểu kỹ thuật **vá nhãn nhảy (Backpatching)** cho `if/else`, vòng lặp `while` và toán tử logic đoản mạch `&&`, `||`.
- Xây dựng **Stack VM** kết hợp bộ dọn rác **Mark-Sweep 3 pha (`GcHeap`)** thu hồi được cả cấu trúc vòng `A <-> B` mà đếm tham chiếu (`Rc`) bó tay.

---

## 1. Zero-Copy Lexer & Pratt Parser

### Quét Từ vựng không Cấp phát (`Lexer<'src>`)
Trong trình biên dịch thật (như `rustc`), từ khóa và định danh chiếm tỷ lệ áp đảo. Thay vì cấp phát `String` riêng cho mỗi token, `Token<'src>` chỉ giữ tham chiếu `&'src str` cắt trực tiếp từ chuỗi nguồn cùng `Span { offset, len, line }`. Nhờ vậy, quét cả tệp 100.000 dòng chỉ tạo một `Vec<Token<'src>>` phẳng duy nhất. Hàm `skip_whitespace_and_comments` cũng đồng thời tăng `line` mỗi khi gặp `b'\n'` và bỏ qua chú thích `// ...` để báo lỗi ở đúng dòng vật lý.

### Pratt Parsing — Thanh Lực Gắn Kết `(l_bp, r_bp)`
Thay vì viết 8 tầng hàm đệ quy rời rạc cho từng độ ưu tiên toán tử, **Vaughan Pratt (1973)** mô hình hóa độ ưu tiên bằng cặp số nguyên **binding power** `(left_bp, right_bp)`:

| Toán tử | `(l_bp, r_bp)` | Ngữ nghĩa kết hợp |
|---|---|---|
| `||` | `(1, 2)` | Kết hợp trái, ưu tiên thấp nhất |
| `&&` | `(3, 4)` | Kết hợp trái |
| `==`, `!=` | `(5, 6)` | Kết hợp trái |
| `<`, `<=`, `>`, `>=` | `(7, 8)` | Kết hợp trái |
| `+`, `-` | `(9, 10)` | Kết hợp trái (`20 - 5 - 3 = (20 - 5) - 3`) |
| `*`, `/`, `%` | `(11, 12)` | Kết hợp trái, chặt hơn `+`/`-` |
| Tiền tố `-`, `!` | `min_bp = 13` | Buộc toán hạng phải chặt hơn phép nhân (`-3 * 4 = (-3) * 4`) |

Quan sát hai quy tắc cốt lõi trong `Parser::parse_expr(min_bp)`:
1. Nếu `l_bp < r_bp` (`(9, 10)`), lời gọi đệ quy `parse_expr(r_bp)` dừng ngay khi gặp phép toán cùng mức ưu tiên kế tiếp, ép **kết hợp trái** (`20 - 5 - 3`).
2. Nếu muốn phép lũy thừa `^` hoặc gán `=` **kết hợp phải** (`2 ^ 3 ^ 2 = 2 ^ (3 ^ 2)`), ta chỉ cần đặt `l_bp > r_bp` (ví dụ `(14, 13)`) — một thay đổi một dòng thay vì cấu trúc lại cả văn phạm!

```rust
while let Some((l_bp, r_bp, op)) = Self::infix_bp(self.peek().kind) {
    if l_bp < min_bp {
        break;
    }
    let op_tok = self.advance();
    let rhs = self.parse_expr(r_bp)?;
    lhs = Expr::Binary {
        line: op_tok.span.line,
        op,
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
    };
}
```

---

## 2. Bộ Kiểm Tra Kiểu Tĩnh Hai Pha (`TypeChecker`)

Một thông dịch viên động chỉ phát hiện lỗi `"1 + true"` khi nhánh `if` chứa nó được chạy tới — đôi khi hàng tháng sau trên hệ thống thực tế. `TypeChecker` ngăn chặn toàn bộ lỗi loại này trước khi phát sinh bất kỳ lệnh bytecode nào:

1. **Pha 1 — Đăng ký chữ ký toàn cục (`FnSig`)**: Duyệt toàn bộ `program.functions`, kiểm tra trùng tên hàm và lưu danh sách kiểu tham số + kiểu trả về. Bước này giúp hàm `is_even` ở trên gọi được hàm `is_odd` khai báo bên dưới (**đệ quy hỗ tương**).
2. **Pha 2 — Kiểm tra thân hàm & Tầm vực từ vựng (`scopes: Vec<BTreeMap<String, Ty>>`)**:
   - Đẩy một khung `BTreeMap` mới khi vào khối `{ ... }` của `if`, `else`, `while`, và pop ra khi kết thúc khối — tự động cô lập biến bóng (`shadowing`), giữ nguyên biến `x` bên ngoài sau khi khối `if { let x = 99; }` kết thúc.
   - Kiểm chứng phân tích luồng điều khiển (`always_returns`): nếu hàm khai báo trả về `Ty::Int` (hoặc bất kỳ kiểu khác `Ty::Void`), **cả hai nhánh `then` và `else` phải đảm bảo `return`** nếu hàm dùng `if` làm câu lệnh cuối cùng — không cho phép thoát hàm âm thầm với giá trị rác.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Tại sao `Stmt::While` luôn trả về `guaranteed_ret = false` trong `TypeChecker::check_stmt`, ngay cả khi bên trong thân `while cond { return 1; }` chắc chắn có lệnh `return`?

**Phân tích:** Bộ kiểm tra kiểu tĩnh coi biểu thức điều kiện `cond` của vòng `while` là một biểu thức động tại thời điểm chạy (trừ khi thực hiện hằng gấp phức tạp — constant folding — với `while true` không có `break`). Vì `cond` có thể sai ngay từ lần đầu (`0` vòng lặp), trình kiểm tra phải coi `while` là **có khả năng không đi vào thân**, bắt buộc hàm phải có một lệnh `return` dự phòng ngay sau `while` — đúng y hệt quy tắc của `rustc` khi viết `while x < 10 { return 1; }`.

</details>

---

## 3. Sinh Bytecode, Vá Nhãn Nhảy & Đoản Mạch (`Compiler` + `Chunk`)

Thay vì thực thi con trỏ AST nằm rải rác trên heap, `Compiler` làm phẳng từng hàm thành một `Chunk` gồm dãy liên tiếp `Vec<OpCode>` đặt cạnh bảng hằng chuỗi `str_pool` và ánh xạ dòng `lines`. Lệnh thao tác ngăn xếp mang kích thước nhỏ gọn và có thể kiểm tra trực quan qua `Chunk::disassemble()`.

### Vá Nhãn Nhảy (Backpatching) cho `if/else` và `&&`/`||`
Khi biên dịch câu lệnh `if cond { then } else { else }`, tại thời điểm phát lệnh `JumpIfFalse`, trình biên dịch **chưa biết khối `then` dài bao nhiêu lệnh**:

```text
  Phát mã tuần tự:
  ┌──────────────────────────────┐
  │ [0..k]   eval(cond)          │
  │ [k+1]    JumpIfFalse(???)    │ ◄─── Lưu vị trí idx = k+1; tạm ghi đích = 0
  │ [k+2]    Pop                 │      (Nếu đúng: pop điều kiện, chạy nhánh then)
  │ [...]    compile(then_block) │
  │ [m]      Jump(???)           │ ◄─── Lưu vị trí jump_over_else = m
  │ [else]   Pop                 │ ◄─── else_target! Vá lại [k+1] = JumpIfFalse(else)
  │ [...]    compile(else_block) │
  │ [end]    ...                 │ ◄─── end_target! Vá lại [m] = Jump(end)
  └──────────────────────────────┘
```

Đặc biệt chú ý cách `OpCode::JumpIfFalse` giữ nguyên giá trị `cond` trên đỉnh ngăn xếp khi kiểm tra (`stack.last()`), và khối nào thực thi sẽ gọi `OpCode::Pop` đầu tiên! Kỹ thuật tinh gọn này cho phép **cài đặt toán tử đoản mạch `lhs && rhs` và `lhs || rhs` dùng chung đúng cơ chế**: với `lhs && rhs`, nếu `lhs` là `false`, `JumpIfFalse(end)` nhảy thẳng qua `rhs` **mà vẫn giữ nguyên giá trị `false` của `lhs` trên đỉnh stack** làm kết quả cả biểu thức `&&`, tránh hoàn toàn việc đánh giá `rhs` (ví dụ `d != 0 && (10 / d) > 1` trong bài test `vm_short_circuit_and_avoids_division_by_zero`).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Tại sao biểu thức `if false { let a = 1; }` vẫn giữ bảng `locals` ngoài block gọn gàng dù biến `a` nằm trong khung `locals` của toàn hàm?

**Phân tích:** Trong `Compiler::compile_block`, khi kết thúc một block lồng (`pop_scope == true`), mọi `LocalSlot` có `depth == depth_hiện_tại` đều bị pop khỏi danh sách ánh xạ tên `locals` tại thời điểm **biên dịch** (`Compile-Time Scope`). Nhờ vậy, ở lần tra cứu tên sau block, biến `a` bên trong biến mất khỏi tầm vực; còn về phía runtime, các biến cùng hàm dùng một mảng phẳng `self.locals[base..base + chunk.local_count]` định vị bằng `usize` tĩnh trong `O(1)` mà không cần bất kỳ phép tra `HashMap` hay cấp phát bảng băm nào lúc thực thi!

</details>

---

## 4. Máy Ảo Ngăn Xếp (`Vm`) & Thu Gom Rác Mark-Sweep (`GcHeap`)

### Khung Gọi Hàm (`CallFrame`) và Hàng Rào Runtime
Mỗi lần gặp `OpCode::Call { fn_id, arity }`, máy ảo thực hiện bốn bước xác định:
1. Kiểm tra `self.frames.len() >= self.max_frames` → trả về `VmError::StackOverflow(line)` an toàn trước khi đệ quy vô tận làm tràn ngăn xếp hệ điều hành.
2. Cấp phát cửa sổ biến cục bộ mới tại `new_base = self.locals.len()` có kích thước `callee.local_count`.
3. Rút đúng `arity` đối số đang nằm trên đỉnh ngăn xếp giá trị `self.stack` chép vào `locals[new_base..new_base + arity]`.
4. Đẩy `CallFrame { chunk_id: fn_id, ip: 0, locals_base: new_base }` lên chồng khung. Khi gặp `OpCode::Return`, giá trị trả về được lấy ra, khung được rút, `self.locals.truncate(popped.locals_base)` giải phóng tức thì mọi biến cục bộ của hàm con, rồi đặt kết quả lên đỉnh stack của hàm gọi.

### Bộ Thu Gom Rác Ba Pha (`GcHeap`) — Giải quyết Chu trình Vòng
Mọi chuỗi động tạo ra trong VM (như phép nối chuỗi `a + b`) hay nút cặp `GcObj::Pair(Option<GcRef>, Option<GcRef>)` đều cấp phát vào các khe của `GcHeap`. Vì sao VM/ngôn ngữ kịch bản không thể chỉ dùng `Rc<T>`? Vì ngay khi hai đối tượng trỏ chéo sang nhau (`cyc_a -> cyc_b` và `cyc_b -> cyc_a`), bộ đếm tham chiếu của cả hai luôn `>= 1` dù không còn biến nào trên stack trỏ tới chúng (**rò rỉ bộ nhớ kinh điển**).

Thuật toán **Mark-Sweep** của John McCarthy (1960) giải quyết triệt để vấn đề này trong ba pha:

```text
  Pha 1 (Mark Roots)     Pha 2 (Trace Worklist)         Pha 3 (Sweep + Reuse)
  stack & locals  ──►    Duyệt BFS/DFS đồ thị qua   ──► Ô không đánh dấu -> None
  chỉ ra GcRef           marked[id] = true (dừng        Đẩy chỉ số vào free_list
                         tự động nếu gặp lại chu        Reset marked = false cho
                         trình!)                        lần chạy kế tiếp
```

Cờ `entry.marked` vừa phân biệt vật thể sống vừa là cờ `visited` chống vòng lặp vô tận trên chu trình tham chiếu. Sau pha Sweep, chỉ số khe vừa thu hồi được đẩy vào `free_list` để cấp phát tái sử dụng ngay ở lần `alloc` sau. Test `gc_heap_reclaims_unreachable_cycle_while_keeping_live_roots` khẳng định toàn bộ nút trong chu trình cô lập `cyc_a <-> cyc_b` bị thu hồi sạch sẽ mà không chạm tới gốc sống `live_pair`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Điều gì xảy ra nếu trong một phép tối ưu hóa tương lai bạn đặt ngưỡng kích hoạt `Vm::gc_collect()` ngay giữa lệnh `OpCode::Add` nối hai chuỗi (sau khi `stack.pop()` lấy ra cả `ra` và `rb`, nhưng trước khi đẩy `combined` vào lại stack)?

**Phân tích:** Đó chính là **bẫy thiếu GC Root tạm thời** kinh điển của máy ảo! Khi `ra` và `rb` vừa bị `pop()` khỏi `self.stack`, nếu không còn biến `local` nào giữ `ra`/`rb`, việc chạy `gc_collect()` *trước* khi xong phép `format!("{sa}{sb}")` sẽ quét mất `ra` và `rb` ngay khi VM đang chuẩn bị đọc chúng! Đó là lý do các VM thật (CPython, Lua, JVM, Lox) luôn đọc xong chuỗi nguồn trước khi `alloc` (hoặc giữ nguyên `ra`, `rb` trên stack tới sau khi đẩy kết quả mới pop), và `Vm` của `ch127` chỉ kích hoạt `gc_collect()` tại ranh giới đầu vòng lặp thực thi lệnh khi mọi giá trị sống đều nằm gọn trên `stack` hoặc `locals`.

</details>

---

## Đối chiếu Lỗi Ngây thơ vs Thiết kế An toàn & Bảng Lỗi Biên Dịch

| Thành phần trình biên dịch | ❌ Thiết kế ngây thơ | ✅ Thiết kế chuẩn trong `ch127` |
|---|---|---|
| Thu token (`Lexer`) | Copy `String` mới cho mọi chữ cái/định danh | Zero-copy `&'src str` kèm `Span { offset, len, line }` |
| Phân tích biểu thức | Viết 8–10 hàm đệ quy lồng nhau khó mở rộng | Pratt Parser bằng bảng `(l_bp, r_bp)` cho mọi phép nhị phân |
| Kiểm soát kiểu | Ép kiểu lỏng lẻo lúc chạy (cộng `int + bool` rồi panic) | `TypeChecker` hai pha tĩnh bắt sai kiểu & thiếu nhánh `return` |
| Toán tử `&&` / `||` | Đánh giá cả `lhs` và `rhs` trước rồi mới AND/OR bit | Đoản mạch bằng `JumpIfFalse` giữ giá trị ngắn mạch trên stack |
| Bộ thu gom rác | Chỉ dùng `Rc` dẫn đến treo bộ nhớ khi có vòng `A <-> B` | `GcHeap` Mark-Sweep kèm worklist & `free_list` thu hồi mọi chu trình |

| Lỗi Rust khi tự viết AST / VM | Nguyên nhân gốc | Hướng xử lý idiomatic |
|---|---|---|
| `E0502` / `E0499` trên `Vm` | Vay `&self.heap` để đọc chuỗi `sa` rồi gọi `self.heap.alloc(...)` (`&mut`) đồng thời | Trích bản sao hoặc hoàn tất đọc cả `sa`, `sb` trước khi gọi `&mut self.heap.alloc(...)` |
| `E0521` / lifetime `'src` | Cố lưu `Token<'src>` chung struct tự sở hữu `src: String` | Tách `src: &str` bên ngoài rồi truyền `&'src str` vào `Lexer<'src>` và `Parser<'src>` |
| Stack overflow trong đệ quy AST | Viết đệ quy không giới hạn chiều sâu hoặc quên cấp khung mới | Giới hạn `max_frames` & `max_steps` tường minh trong `Vm`, trả `Err(VmError::...)` |

---

## Bài tập Thực hành

> Mỗi bài tập dưới đây biên dịch và chạy kiểm chứng trực tiếp với toàn bộ API công khai của [code/ch127/src/main.rs](./code/ch127/src/main.rs).

### Bài tập 1: Phân tích thống kê lệnh Bytecode trên mỗi `CompiledModule`

Viết hàm `opcode_histogram(module: &CompiledModule) -> BTreeMap<&'static str, usize>` đếm số lượng từng nhóm lệnh (`"const"`, `"local"`, `"arith"`, `"cmp"`, `"branch"`, `"call_ret"`) xuất hiện trên toàn bộ các `Chunk` của `module`. Kiểm chứng trên hàm đệ quy `fact(n)`.

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn opcode_histogram(module: &CompiledModule) -> BTreeMap<&'static str, usize> {
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for chunk in &module.chunks {
        for op in &chunk.code {
            let bucket = match op {
                OpCode::ConstInt(_)
                | OpCode::ConstBool(_)
                | OpCode::ConstStr(_)
                | OpCode::ConstVoid => "const",
                OpCode::GetLocal(_) | OpCode::SetLocal(_) | OpCode::Pop => "local",
                OpCode::Add
                | OpCode::Sub
                | OpCode::Mul
                | OpCode::Div
                | OpCode::Mod
                | OpCode::Neg
                | OpCode::Not => "arith",
                OpCode::Eq
                | OpCode::Ne
                | OpCode::Lt
                | OpCode::Le
                | OpCode::Gt
                | OpCode::Ge => "cmp",
                OpCode::Jump(_) | OpCode::JumpIfFalse(_) | OpCode::Loop(_) => "branch",
                OpCode::Call { .. } | OpCode::Return => "call_ret",
            };
            *counts.entry(bucket).or_insert(0) += 1;
        }
    }
    counts
}

#[cfg(test)]
mod ex1_tests {
    use super::*;

    #[test]
    fn verify_opcode_histogram() {
        let m = compile_source("fn sq(x: int) -> int { return x * x; } return sq(5);").unwrap();
        let hist = opcode_histogram(&m);
        assert!(hist.get("call_ret").copied().unwrap_or(0) >= 3);
        assert!(hist.get("arith").copied().unwrap_or(0) >= 1);
    }
}
```

</details>

### Bài tập 2: Chạy nhiều kịch bản liên tiếp và theo dõi thu gom `GcHeap`

Viết hàm `run_and_measure_gc(scripts: &[&str]) -> Result<(Vec<i64>, usize), String>` dùng **cùng một thực thể `Vm`** chạy lần lượt danh sách biểu thức trả `int`, gọi `vm.gc_collect()` sau mỗi lượt, và trả về danh sách kết quả cùng tổng số đối tượng đã thu hồi (`vm.heap.total_collected()`).

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn run_and_measure_gc(scripts: &[&str]) -> Result<(Vec<i64>, usize), String> {
    let mut vm = Vm::new();
    let mut outputs = Vec::with_capacity(scripts.len());
    for &src in scripts {
        let module = compile_source(src).map_err(|e| e.to_string())?;
        let val = vm.run(&module).map_err(|e| format!("{e:?}"))?;
        let Value::Int(n) = val else {
            return Err("expected Int return".into());
        };
        outputs.push(n);
        vm.gc_collect();
    }
    Ok((outputs, vm.heap.total_collected()))
}

#[cfg(test)]
mod ex2_tests {
    use super::*;

    #[test]
    fn verify_run_and_measure_gc() {
        let s1 = r#"let a = "hello" + "world"; return 10;"#;
        let s2 = r#"let b = "foo" + "bar"; return 20;"#;
        let (outs, collected) = run_and_measure_gc(&[s1, s2]).unwrap();
        assert_eq!(outs, vec![10, 20]);
        assert!(collected >= 6);
    }
}
```

</details>

### Bài tập 3: Trình biên dịch an toàn có kiểm tra độ sâu biểu thức lồng nhau

Viết hàm `max_expr_depth(expr: &Expr) -> usize` tính độ sâu tối đa của cây AST biểu thức, rồi viết hàm `compile_with_depth_cap(src: &str, max_depth: usize) -> Result<CompiledModule, CompileError>` từ chối biên dịch bằng lỗi giai đoạn `"parse"` nếu bất kỳ biểu thức nào vượt quá `max_depth`.

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn max_expr_depth(expr: &Expr) -> usize {
    match expr {
        Expr::Int { .. } | Expr::Bool { .. } | Expr::Str { .. } | Expr::Var { .. } => 1,
        Expr::Unary { rhs, .. } => 1 + max_expr_depth(rhs),
        Expr::Binary { lhs, rhs, .. } => 1 + max_expr_depth(lhs).max(max_expr_depth(rhs)),
        Expr::Call { args, .. } => 1 + args.iter().map(max_expr_depth).max().unwrap_or(0),
    }
}

fn check_stmts_depth(stmts: &[Stmt], max_depth: usize) -> Result<(), CompileError> {
    for st in stmts {
        match st {
            Stmt::Let { line, init, .. } => {
                if max_expr_depth(init) > max_depth {
                    return Err(CompileError::new("parse", *line, "expression depth exceeded"));
                }
            }
            Stmt::Assign { line, value, .. } => {
                if max_expr_depth(value) > max_depth {
                    return Err(CompileError::new("parse", *line, "expression depth exceeded"));
                }
            }
            Stmt::If { line, cond, then_block, else_block } => {
                if max_expr_depth(cond) > max_depth {
                    return Err(CompileError::new("parse", *line, "expression depth exceeded"));
                }
                check_stmts_depth(then_block, max_depth)?;
                check_stmts_depth(else_block, max_depth)?;
            }
            Stmt::While { line, cond, body } => {
                if max_expr_depth(cond) > max_depth {
                    return Err(CompileError::new("parse", *line, "expression depth exceeded"));
                }
                check_stmts_depth(body, max_depth)?;
            }
            Stmt::Return { line, value: Some(e) } | Stmt::ExprStmt { line, expr: e } => {
                if max_expr_depth(e) > max_depth {
                    return Err(CompileError::new("parse", *line, "expression depth exceeded"));
                }
            }
            Stmt::Return { value: None, .. } => {}
        }
    }
    Ok(())
}

pub fn compile_with_depth_cap(src: &str, max_depth: usize) -> Result<CompiledModule, CompileError> {
    let tokens = Lexer::new(src).tokenize()?;
    let prog = Parser::new(tokens).parse_program()?;
    for f in &prog.functions {
        check_stmts_depth(&f.body, max_depth)?;
    }
    check_stmts_depth(&prog.stmts, max_depth)?;
    Compiler::compile(&prog)
}

#[cfg(test)]
mod ex3_tests {
    use super::*;

    #[test]
    fn verify_compile_with_depth_cap() {
        assert!(compile_with_depth_cap("return 1 + 2;", 2).is_ok());
        assert!(compile_with_depth_cap("return ((1 + 2) + 3) + 4;", 2).is_err());
    }
}
```

</details>

---

## Tài liệu gốc & Đọc thêm

1. Robert Nystrom — *Crafting Interpreters* (Genever Benning, 2021): đặc biệt Phần III (*A Bytecode Virtual Machine*: Chunk, Pratt Parsing, Backpatching, CallFrames, Mark-Sweep GC).
2. Alfred V. Aho, Monica S. Lam, Ravi Sethi, Jeffrey D. Ullman — *Compilers: Principles, Techniques, and Tools (Dragon Book)*, 2nd ed. (Addison-Wesley, 2006): lý thuyết phân tích từ vựng, kiểm tra kiểu và sinh mã trung gian.
3. Vaughan R. Pratt — *Top Down Operator Precedence* (ACM POPL, 1973): bài báo gốc khai sinh thuật toán Pratt Parser bằng *left/right binding power*.
4. Benjamin C. Pierce — *Types and Programming Languages (TaPL)* (MIT Press, 2002): quy tắc gõ kiểu tĩnh và chứng minh an toàn kiểu (*Progress* + *Preservation*).
5. Richard Jones, Antony Hosking, Eliot Moss — *The Garbage Collection Handbook*, 2nd ed. (Chapman & Hall/CRC, 2023): nền tảng toán học cho Mark-Sweep và thu hồi chu trình tham chiếu.
