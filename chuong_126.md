# Chương 126: Cấu trúc Dữ liệu & Thuật toán Nâng cao — AVL, Red-Black, Segment Tree, Aho-Corasick, SCC & Luồng Cực Đại (Advanced DSA: Balanced Trees, Strings & Network Flows)

> **Phạm vi thực thi (Thuần `std` & Không `unsafe`):** Toàn bộ tám cấu trúc dữ liệu và thuật toán trong [code/ch126/src/main.rs](./code/ch126/src/main.rs) (`AvlTree`, `RbTree`, `LazySegTree`, `AhoCorasick`, `bellman_ford`, `tarjan_scc`, `astar_grid`, `Dinic`) chạy hoàn toàn trên Rust 2024 thuần `std`, `#![forbid(unsafe_code)]`, dùng sở hữu cây `Option<Box<Node>>` và chỉ số phẳng `Vec` tránh bẫy con trỏ vòng hay `Rc<RefCell<_>>`. Trong hệ thống sản xuất, hãy cân nhắc `BTreeMap` cho độ thân thiện cache CPU hoặc crate `aho-corasick` với tối ưu SIMD/Teddy; chương này trang bị nền tảng phân tích độ phức tạp và bất biến toán học gốc.

## Giới thiệu & Mục tiêu học tập

Tại [Chương 27](./chuong_27.md)–[Chương 32](./chuong_32.md), chúng ta đã làm quen với mảng, cây nhị phân cơ bản, đồ thị BFS/DFS, đường đi ngắn nhất Dijkstra (cạnh không âm) và quy hoạch động. Nhưng ngay khi bước vào hệ quản trị cơ sở dữ liệu, trình biên dịch, định tuyến mạng hay bộ lọc bảo mật thời gian thực, các công cụ nhập môn chạm ngưỡng giới hạn:

1. **Cây nhị phân không tự cân bằng thoái hóa thành danh sách liên kết `O(n)`** khi dữ liệu chèn tăng dần theo khóa thời gian; đồng thời cần hiểu ranh giới đánh đổi giữa cân bằng chiều cao tuyệt đối (**AVL**) và cân bằng nới lỏng giảm số lần xoay (**Red-Black**).
2. **Cập nhật cả đoạn và truy vấn đoạn cùng lúc trên dãy động**: mảng cộng dồn (prefix sum) cập nhật mất `O(n)`; cây phân đoạn thường cập nhật đoạn mất `O(n log n)`; chỉ **Lazy Segment Tree** mới giữ được cả `range_add` lẫn `range_sum` ở `O(log n)` nhờ bất biến hoãn đẩy nhãn (lazy tag).
3. **Đồ thị tổng quát có trọng số âm, chu trình phụ thuộc và bài toán luồng cực đại**: Dijkstra thất bại khi xuất hiện cung âm; phân tích thứ tự biên dịch mô-đun đòi hỏi phân rã Thành phần Liên thông Mạnh (**Tarjan SCC**); còn phân bổ băng thông hay ghép cặp hai phía quy về mạng dòng (**Dinic Max-Flow / Min-Cut**).

Bảng ánh xạ các thành phần cài đặt và xác minh bởi `32` bài kiểm thử đơn vị trong [code/ch126/src/main.rs](./code/ch126/src/main.rs):

| Thành phần (`ch126`) | Độ phức tạp Thời gian | Bộ nhớ | Bất biến cốt lõi được chứng minh bằng test |
|---|---|---|---|
| `AvlTree<K, V>` | `O(log n)` tìm, chèn, xóa | `O(n)` | `|h(left) - h(right)| <= 1` ở mọi nút sau 450 thao tác ngẫu nhiên |
| `RbTree<K, V>` | `O(log n)` tìm, chèn | `O(n)` | Gốc đen, không Đỏ-Đỏ, mọi nhánh lá cùng *black-height* qua 300 khóa |
| `LazySegTree` | `O(log n)` cập nhật/tổng đoạn | `O(4n)` | Đối chiếu 100% với mảng cộng trừ trực tiếp trên 200 phép trộn |
| `AhoCorasick` | `O(n + m + z)` khớp đa mẫu | `O(m * Σ)` | Tìm đủ mọi mẫu chồng chéo (`ahishers` -> `his, she, he, hers`) |
| `bellman_ford` | `O(V * E)` | `O(V)` | Xử lý cung âm & bắt đúng chu trình âm đi tới từ nguồn |
| `tarjan_scc` | `O(V + E)` một lượt DFS | `O(V)` | Xuất chính xác thành phần liên thông mạnh theo thứ tự tô-pô ngược |
| `astar_grid` | Phụ thuộc heuristic thu nạp | `O(R * C)` | Tìm đúng khoảng cách ngắn nhất qua mê cung bằng Manhattan |
| `Dinic` | `O(V^2 * E)` (nhanh thực tế) | `O(V + E)` | Thỏa mãn Định lý Max-Flow = Min-Cut trên mạng CLRS (`flow == 23`) |

Mục tiêu học tập:
- Áp dụng **Định lý Thợ (Master Theorem)** và **Phân tích Thế năng Khấu hao (Potential Method)** để đánh giá thuật toán chia để trị và cấu trúc cây tự cân bằng.
- Cài đặt chuẩn xác **cây AVL** (`insert` + `remove` với 4 phép xoay LL/RR/LR/RL) và **cây Đỏ-Đen** (`LLRB`) hoàn toàn bằng `Option<Box<Node>>` trong Rust an toàn.
- Xây dựng **Lazy Segment Tree** và máy trạng thái **Aho-Corasick** cho khớp đa mẫu trong một lượt quét.
- Giải quyết đồ thị có cung âm (**Bellman-Ford**), chu trình phụ thuộc (**Tarjan SCC**), tìm đường dẫn hướng (**A\***) và **Luồng Cực Đại / Lát Cắt Cực Tiểu (Dinic)**.

---

## 1. Phân tích Độ phức tạp: Định lý Thợ & Thế năng Khấu hao (Potential Method)

Trước khi bước vào mã nguồn, cần phân biệt hai công cụ phân tích thường xuyên bị nhầm lẫn khi đọc sách giải thuật:

### Định lý Thợ (Master Theorem) cho Chia để trị
Xét hệ thức truy hồi $T(n) = a T(n / b) + f(n)$ với $a \ge 1, b > 1$ và $c_{\text{crit}} = \log_b a$:

| Trường hợp | Điều kiện so sánh $f(n)$ và $n^{\log_b a}$ | Kết quả $T(n)$ | Ví dụ tiêu biểu |
|---|---|---|---|
| Trường hợp 1 (Lá áp đảo) | $f(n) = O(n^{\log_b a - \epsilon})$ với $\epsilon > 0$ | $\Theta(n^{\log_b a})$ | Karatsuba ($a=3, b=2 \Rightarrow \Theta(n^{1.585})$) |
| Trường hợp 2 (Cân bằng các tầng) | $f(n) = \Theta(n^{\log_b a} \log^k n)$ với $k \ge 0$ | $\Theta(n^{\log_b a} \log^{k+1} n)$ | Merge Sort ($a=2, b=2, k=0 \Rightarrow \Theta(n \log n)$) |
| Trường hợp 3 (Gốc áp đảo) | $f(n) = \Omega(n^{\log_b a + \epsilon})$ + điều kiện chính quy | $\Theta(f(n))$ | Quickselect kỳ vọng ($T(n) \approx T(n/2) + n \Rightarrow \Theta(n)$) |

### Phương pháp Thế năng (Amortized Potential Analysis)
Nhiều thao tác (như đẩy nhãn lười trong `LazySegTree`, xoay cây Red-Black, hoặc đẩy phần tử vào mảng động `Vec`) thỉnh thoảng tốn rất nhiều thời gian, nhưng chi phí trung bình trên cả chuỗi dài vẫn nhỏ. Đặt hàm thế năng $\Phi(D_i) \ge 0$ đo "mức năng lượng tích trữ" tại trạng thái $D_i$ (với $\Phi(D_0) = 0$). Chi phí khấu hao của bước thứ $i$ là:

$$\hat{c}_i = c_i + \Phi(D_i) - \Phi(D_{i-1})$$

Lấy tổng trên chuỗi $m$ bước: $\sum_{i=1}^{m} c_i = \left(\sum_{i=1}^{m} \hat{c}_i\right) + \Phi(D_0) - \Phi(D_m) \le \sum_{i=1}^{m} \hat{c}_i$ vì $\Phi(D_m) \ge 0$. Áp dụng cho **Dynamic Array (`Vec::push`)**: chọn $\Phi = 2 \cdot \text{len} - \text{cap}$. Khi ghi vào ô trống ($\Phi$ tăng $+2$), $\hat{c}_i = 1 + 2 = 3 = O(1)$; khi hết chỗ nhân đôi dung lượng $k \to 2k$ ($c_i = k + 1$), $\Phi$ tụt từ $k$ xuống $2$, nên $\hat{c}_i = (k + 1) + (2 - k) = 3 = O(1)$. Tương tự, trong `Dinic` mỗi cạnh chỉ trở thành *cạnh bão hòa* hoặc được con trỏ `ptr` lướt qua có giới hạn theo pha BFS, nên tổng công tìm đường tăng luồng hiệu quả gấp bội lý thuyết tồi nhất.

---

## 2. Cây Tự Cân Bằng: `AvlTree<K, V>` vs `RbTree<K, V>`

### Cây AVL & Bốn Phép Xoay Chặt
Cây AVL (Adelson-Velsky & Landis, 1962) áp đặt **hệ số cân bằng** $bf(u) = h(u.\text{left}) - h(u.\text{right}) \in \{-1, 0, +1\}$ ở **mọi nút**. Gọi $N(h)$ là số nút ít nhất của cây AVL chiều cao $h$: $N(h) = N(h-1) + N(h-2) + 1$ (liên hệ trực tiếp dãy Fibonacci), suy ra $h < 1{,}44 \log_2(n + 2) - 0{,}328$. Với $n = 100$, chiều cao tối đa chỉ là `9` (đã xác minh trong `avl_min_height_vs_fibonacci_bound`).

Khi chèn hoặc xóa làm $|bf| = 2$, chỉ cần chọn một trong 4 mẫu xoay cục bộ:

```text
  Mất cân bằng Lệch Trái-Trái (LL, bf > 1, child bf >= 0) -> Xoay Phải tại y:
          [y]                            [x]
         /   \       rotate_right       /   \
       [x]   T3   ─────────────────►  T1    [y]
      /   \                                 /   \
     T1   T2                               T2   T3

  Mất cân bằng Trái-Phải (LR, bf > 1, child bf < 0) -> Xoay Trái con, rồi Xoay Phải gốc:
          [z]                  [z]                     [y]
         /   \     rot_left   /   \     rot_right     /   \
       [x]   T4  ─────────► [y]   T4  ────────────► [x]   [z]
       / \                  / \                     / \   / \
      T1 [y]              [x] T3                   T1 T2 T3 T4
         / \              / \
        T2 T3            T1 T2
```

Trong Rust an toàn, **không cần con trỏ `parent`** gây kẹt trình kiểm tra mượn! `AvlNode::insert` và `AvlNode::remove` dùng đệ quy trả sở hữu `(Option<Box<AvlNode<K, V>>>, result)`: khi ngăn xếp đệ quy thu hồi về gốc, mỗi nút trên đường đi gọi `rebalance(cur)` nhận lại quyền sở hữu đầy đủ cả cây con trái lẫn cây con phải qua `.take()`.

### Cây Đỏ-Đen (`RbTree<K, V>`)
Nếu ứng dụng ghi/xóa liên tục (như bộ lập lịch tiến trình Linux CFS hoặc `std::collections::BTreeMap` trên ý tưởng anh em 2-3-4), ràng buộc $|h_L - h_R| \le 1$ của AVL buộc phải xoay dọc nhiều nút khi xóa. **Cây Đỏ-Đen** nới lỏng cân bằng thành 4 luật:
1. Mọi nút mang màu Đỏ hoặc Đen; mọi nút `None` (lá NIL) coi là Đen.
2. Nút gốc luôn là **Đen**.
3. **Không có hai nút Đỏ liên tiếp** (con của nút Đỏ phải Đen).
4. Mọi đường từ một nút tới bất kỳ lá `None` nào đều chứa **cùng số nút Đen (Black-Height)**.

Hệ quả toán học trực tiếp: đường đi dài nhất (xen kẽ Đỏ-Đen) dài tối đa gấp $2\times$ đường đi ngắn nhất (toàn Đen), giữ chặt $h \le 2 \log_2(n + 1) = O(\log n)$. Để tránh hàng chục nhánh `if/else` rườm rà khi cài đặt cây Đỏ-Đen cổ điển, `ch126` dùng biến thể **Left-Leaning Red-Black Tree (LLRB)** của Robert Sedgewick đẳng cấu 1-1 với cây 2-3, bảo trì toàn bộ cân bằng bằng đúng **ba bước nối tiếp** khi thoát đệ quy chèn:
```rust
if Self::is_red(&h.right) && !Self::is_red(&h.left) {
    h = Self::rotate_left(h);
}
if Self::is_red(&h.left)
    && h.left.as_ref().is_some_and(|l| Self::is_red(&l.left))
{
    h = Self::rotate_right(h);
}
if Self::is_red(&h.left) && Self::is_red(&h.right) {
    Self::flip_colors(&mut h);
}
```
Ba quy tắc này giữ nguyên cả 4 bất biến Đỏ-Đen kinh điển lẫn tính chất không có liên kết Đỏ nghiêng phải (`verify_rb_invariants` kiểm tra sau mỗi lần trong `300` phép chèn tăng dần, giảm dần và ngẫu nhiên).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Tại sao thuật toán **xóa (delete)** trong cây AVL vẫn có thể phải thực hiện **tới $O(\log n)$ phép xoay** suốt đường leo ngược lên gốc, trong khi thao tác **chèn (insert)** AVL chỉ cần **tối đa 1 phép xoay đơn hoặc 1 phép xoay kép (`O(1)` lần xoay)**?

**Phân tích:** Khi chèn vào một cây AVL hợp lệ, chỉ có cây con vừa nhận phần tử mới có thể tăng chiều cao thêm `+1`. Ngay khi gặp tổ tiên đầu tiên bị lệch (`|bf| = 2`), một phép xoay đơn (LL/RR) hoặc kép (LR/RL) kéo chiều cao cụm đó giảm trở về **đúng chiều cao cũ trước khi chèn** — mọi tổ tiên phía trên không đổi hệ số cân bằng nên quá trình xoay dừng ngay lập tức! Trái lại, khi **xóa** một nút, phép xoay tại một tổ tiên có thể làm chiều cao cụm đó **giảm thêm 1**, lan truyền độ lệch lên tổ tiên cao hơn dọc theo toàn bộ chiều cao cây tới gốc.

</details>

---

## 3. Cây Phân Đoạn Lan Truyền Lười (`LazySegTree`)

Xét mảng `A[0..n]` cần phục vụ hai truy vấn xen kẽ với độ phức tạp $O(\log n)$:
- `range_add(ql, qr, delta)`: cộng thêm `delta` vào mọi `A[i]` với `ql <= i <= qr`.
- `range_sum(ql, qr)`: trả về tổng $\sum_{i=ql}^{qr} A[i]$.

Mỗi nút `idx` đại diện cho đoạn `[l, r]` lưu `tree[idx]` (tổng đoạn đã cập nhật) và `lazy[idx]` (giá trị `delta` nợ các nút con chưa đẩy xuống):

```text
                       [0..3]: tree=40, lazy=+2
                       /                        \
        [0..1]: tree=10, lazy=0          [2..3]: tree=30, lazy=0
               │  (khi truy vấn đi xuống: gọi push_down!)  │
               ▼                                           ▼
     tree[2] += 2 * len([0..1])                 tree[3] += 2 * len([2..3])
     lazy[2] += 2                               lazy[3] += 2
```

**Bất biến cốt lõi (`Invariant`)**: tại mọi nút `idx`, `tree[idx]` **luôn phản ánh chính xác** tổng hiện thời của đoạn `[l, r]` (bao gồm mọi cập nhật áp dụng cho chính `idx` hoặc tổ tiên của nó đã đẩy xuống tới `idx`); chỉ những nút nằm *dưới* `idx` mới chưa nhận giá trị `lazy[idx]`. Do đó:
- Khi đoạn nút nằm lọt trong vùng truy vấn (`ql <= l && r <= qr`), ta cộng ngay `delta * (r - l + 1)` vào `tree[idx]`, ghi sổ nợ `lazy[idx] += delta`, rồi **dừng đệ quy ngay lập tức**.
- Trước bất kỳ lần rẽ nhánh nào đi xuống `idx * 2` và `idx * 2 + 1`, gọi `push_down(idx, l, r)` để thanh toán khoản nợ `lazy[idx]` xuống hai con rồi đặt `lazy[idx] = 0`.

Vì ở mỗi tầng cây đệ quy chỉ thăm tối đa 4 nút biên, cả `range_add` lẫn `range_sum` đều chạy chặt trong $O(\log n)$.

---

## 4. Máy Trạng Thái Tìm Đa Mẫu `AhoCorasick`

Nếu dùng KMP để tìm $k$ mẫu chữ ký mã độc/từ khóa trên một văn bản dài $n$ byte, ta phải quét văn bản $k$ lần tốn $O(k \cdot n + \sum m_i)$. **Aho-Corasick (1975)** gộp toàn bộ $k$ mẫu thành một Trie duy nhất, sau đó dùng BFS theo từng lớp độ sâu để tính **liên kết thất bại (`fail[u]`)** — tương tự KMP nhưng trỏ tới trạng thái ứng với hậu tố thực sự dài nhất của tiền tố `u` đồng thời là một tiền tố hợp lệ trong Trie.

Hơn thế nữa, trong `code/ch126/src/main.rs`, vòng lặp BFS nâng cấp cấu trúc thành **DFA hoàn chỉnh** (`states[u].next[c] = states[states[u].fail].next[c]` khi thiếu cạnh `c`) và gộp luôn `states[fail].outputs` vào `states[u].outputs` (`output link`):

```rust
while let Some(u) = queue.pop_front() {
    for c in 0..256 {
        let v = states[u].next[c];
        if v != 0 {
            let f = states[states[u].fail].next[c];
            states[v].fail = f;
            let extra = states[f].outputs.clone();
            states[v].outputs.extend(extra);
            queue.push_back(v);
        } else {
            states[u].next[c] = states[states[u].fail].next[c];
        }
    }
}
```

Nhờ bảng chuyển DFA nối sẵn qua `fail`, hàm `find_all(haystack)` chỉ cần **đúng một phép tra mảng `self.states[state].next[b as usize]` cho mỗi byte**, không cần vòng `while` nhảy `fail` tại thời điểm khớp — đạt $O(n + z)$ với $z$ là tổng số lần khớp (kể cả lồng và chồng chéo như `"she"` chứa `"he"` trong `"ahishers"`).

---

## 5. Đồ thị Nâng cao: Bellman-Ford, Tarjan SCC, A-Star & Dinic Max-Flow

### Bellman-Ford & Phát hiện Chu trình Âm
Khi trọng số cạnh mang giá trị âm (ví dụ chênh lệch tỷ giá hối đoái quy về $-\log(\text{rate})$ để tìm cơ hội kinh doanh chênh lệch giá — arbitrage), tham lam kiểu Dijkstra sai vì đỉnh đã đóng vẫn có thể giảm chi phí sau khi đi qua cạnh âm. `bellman_ford` thực hiện tối đa $V - 1$ pha nới lỏng (relaxation) toàn bộ tập cạnh `E`. Nếu sang lượt thứ $V$ vẫn còn cạnh `(u, v, w)` làm giảm `dist[v]`, theo nguyên lý Dirichlet chắc chắn tồn tại đường đi đi qua ít nhất một đỉnh lặp lại tạo thành **chu trình tổng trọng số âm** đi tới được từ `src`.

### Tarjan SCC (Strongly Connected Components)
Một đồ thị có hướng bất kỳ luôn phân rã duy nhất thành các Thành phần Liên thông Mạnh (nơi mọi cặp đỉnh đều đi tới được nhau), và khi co mỗi SCC thành một siêu đỉnh ta thu được **DAG cô đặc (Condensation DAG)**. Thuật toán **Tarjan (1972)** làm điều này chỉ trong **một lượt DFS $O(V + E)$** (khác Kosaraju cần 2 lượt DFS và dựng đồ thị đảo ngược):
- `disc[u]`: thời điểm đầu tiên DFS chạm đỉnh `u`.
- `low[u]`: giá trị `disc` nhỏ nhất của đỉnh nằm trên ngăn xếp đang hoạt động (`on_stack == true`) mà từ cây con gốc `u` có thể vươn tới thông qua tối đa một cạnh ngược/chéo.
- Khi thoát khỏi `dfs(u)`, nếu `low[u] == disc[u]`, `u` chính là **gốc của một SCC**: rút toàn bộ đỉnh từ đỉnh ngăn xếp cho tới khi gặp `u`. (Chú ý bẫy kinh điển: *không* cập nhật `low[u]` qua đỉnh `v` đã bị rút khỏi ngăn xếp ở SCC khác trước đó — phải kiểm tra `st.on_stack[v]`).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Nếu trong Tarjan SCC ta viết nhầm `else if disc[v] < disc[u]` mà quên điều kiện `st.on_stack[v]`, điều gì sẽ xảy ra trên đồ thị có cạnh chéo nối từ nhánh đang xét sang một SCC đã tách hoàn chỉnh từ trước?

**Phân tích:** Đỉnh `v` thuộc một SCC chìm (sink SCC) đã hoàn tất và rơi khỏi ngăn xếp, nhưng `disc[v]` của nó có thể *nhỏ hơn* `disc[u]` nếu nhánh chứa `v` được thăm sớm hơn! Nếu quên kiểm tra `st.on_stack[v]`, đỉnh `u` sẽ hạ sai `low[u]` bằng `disc[v]`, dẫn đến `low[u] < disc[u]` nên `u` **không chịu tự tách SCC ở đúng gốc**, hoặc nhầm hai SCC rời nhau thuộc về cùng một thành phần. Biến `on_stack[v]` chính là điều kiện xác định cạnh chéo `u -> v` có thực sự quay về tổ tiên/nhánh đang mở trên cây tìm kiếm hay không.

</details>

### Tìm Đường Dẫn Hướng A-Star (Admissible Heuristic)
A\* mở rộng Dijkstra bằng cách gán mức ưu tiên `f(n) = g(n) + h(n)` trong hàng đợi ưu tiên (`BinaryHeap<Reverse<...>>`), với `g(n)` là chi phí thực từ điểm xuất phát và `h(n)` là hàm ước lượng tới đích. Miễn `h(n)` là **thu nạp được (admissible)** — tức không bao giờ ước lượng lố chi phí thực tế ($0 \le h(n) \le h^*(n)$), như khoảng cách **Manhattan** $|r_1 - r_2| + |c_1 - c_2|$ trên lưới di chuyển 4 hướng chi phí 1 — A\* **đảm bảo tìm đúng đường đi ngắn nhất** mà cắt tỉa mạnh vùng không gian đi lệch khỏi đích.

### Luồng Cực Đại & Lát Cắt Cực Tiểu: Thuật toán Dinic (1970)
Edmonds-Karp dùng BFS tìm từng đường tăng luồng một mất $O(V E^2)$. **Dinic** nâng tốc độ vượt trội (thực tế gần tuyến tính trên mạng thưa và $O(E \sqrt{V})$ trên mạng ghép cặp đơn vị) bằng hai bước xen kẽ:
1. **Dựng Đồ thị Mức (`bfs`)**: đánh dấu khoảng cách ngắn nhất `level[v] = level[u] + 1` trên mạng thặng dư (`cap > 0`). Nếu đích `t` không với tới (`level[t] < 0`), thuật toán kết thúc.
2. **Đẩy Luồng Chặn (`Blocking Flow` qua `dfs` + tối ưu `ptr[u]`)**: chỉ đi dọc các cạnh thỏa mãn `level[v] == level[u] + 1`. Con trỏ **`ptr[u]` (current-arc optimization)** ghi nhớ chỉ số cung đang xét ở đỉnh `u` trong pha hiện tại: nếu một cung không thể đẩy thêm luồng tới `t`, ta nâng `ptr[u] += 1` để **không bao giờ kiểm tra lại cung chết đó trong cùng pha**.

Cuối cùng, theo **Định lý Max-Flow Min-Cut (Ford-Fulkerson)**: khi không còn đường tăng luồng từ `s` tới `t`, tập các đỉnh `S` vẫn đi tới được qua cung thặng dư `cap > 0` (`min_cut_reachable(s)`) tạo nên Lát cắt Cực tiểu `(S, V \ S)` có tổng dung lượng các cung đi từ `S` sang `V \ S` đúng bằng `max_flow` (`cut_cap == 23` trên ví dụ mạng CLRS Chương 26!).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Trong cài đặt `Dinic::dfs`, tại sao ta **không** tăng `self.ptr[u] += 1` ngay khi `tr > 0` (tức vừa đẩy thành công một lượng luồng `tr` qua cung `u -> to`), mà chỉ tăng `ptr[u]` khi cung đó hết đẩy được (`level` lệch hoặc `tr == 0` hoặc đã quét xong)?

**Phân tích:** Vì lời gọi `dfs(to, t, pushed.min(cap))` có thể bị giới hạn bởi `pushed` từ nhánh cấp trên hoặc nhánh con chưa bão hòa hết `cap` của cung `u -> to` (`tr < cap`)! Nếu vội tăng `ptr[u] += 1` ngay khi `tr > 0`, một lần gọi `dfs` khác trong cùng pha có thể đi theo nhánh khác tới `u` nhưng lại bỏ qua phần dung lượng `cap - tr` vẫn còn thừa trên cạnh `u -> to` — phá vỡ tính chất *Blocking Flow* (luồng chặn tối đại trong pha) và tăng số pha BFS thừa thãi.

</details>

---

## Đối chiếu Lỗi Ngây thơ vs Thiết kế An toàn & Bảng Lỗi Biên Dịch

| Thuật toán / Cấu trúc | ❌ Sai lầm phổ biến | ✅ Bất biến trong `ch126` |
|---|---|---|
| Cây nhị phân trong Rust | Dùng `Rc<RefCell<Node>>` trỏ 2 chiều → rò rỉ tham chiếu vòng (`memory leak`) | Thuần sở hữu `Option<Box<Node>>` + trả về cây con mới sau đệ quy (`#!(forbid(unsafe_code))`) |
| `LazySegTree` | Cập nhật `tree[idx]` nhưng quên giữ `lazy[idx]`, hoặc rẽ xuống con mà chưa `push_down` | Mọi nhánh đệ quy xuống con luôn gọi `push_down(idx, l, r)` trước |
| `Tarjan SCC` | Quên `on_stack[v]`, cập nhật nhầm `low[u]` qua cạnh chéo vào SCC đã chốt | Chỉ cập nhật `low[u] = low[u].min(disc[v])` khi `st.on_stack[v] == true` |
| `Bellman-Ford` | Nhầm `dist[u].saturating_add(w)` với `i64::MAX + (-1)` hoặc duyệt cạnh khi `dist[u]` còn vô cực | Dùng `Option<i64>` (`None` = vô cực), chỉ nới lỏng từ đỉnh đã `Some(du)` |
| `Dinic` | Quên reset `self.ptr.fill(0)` trước mỗi vòng pha BFS mới | Xóa `ptr` về `0` sau mỗi `bfs(s, t)` và giữ cung ngược `rev` đồng bộ |

| Mã lỗi Rust | Nguyên nhân hay gặp khi viết cây / đồ thị | Cách xử lý đúng idiomatic Rust |
|---|---|---|
| `E0382` (use of moved value) | Chiếm `cur.left` trong `Box` mà không thay thế lại trước khi trả `cur` | Dùng `cur.left.take()` chuyển sở hữu tạm sang hàm con rồi gán lại `cur.left = new_l` |
| `E0502` / `E0499` | Mượn bất biến `self.adj[u]` trong vòng `for` cùng lúc sửa `self.adj[to][rev].cap` | Dùng vòng `while self.ptr[u] < self.adj[u].len()` và trích bản sao `(to, rev, cap)` cục bộ |
| `E0597` / lifetime | Trả tham chiếu lồng sâu từ `RefCell::borrow()` khi dùng cây kiểu Java/C++ | Thiết kế cây sở hữu bằng `Option<Box<Node>>` hoặc bảng arena chỉ số `Vec<Node>` |

---

## Bài tập Thực hành

> Mỗi bài tập dưới đây biên dịch và chạy kiểm chứng trực tiếp với thư viện công khai của [code/ch126/src/main.rs](./code/ch126/src/main.rs).

### Bài tập 1: Kiểm tra đồ thị có hướng có phải là DAG bằng `tarjan_scc`

Sử dụng `tarjan_scc(n, edges)` để viết hàm `is_dag_via_scc(n: usize, edges: &[(usize, usize)]) -> bool` xác định xem đồ thị có hướng (không xét self-loop khi cần hoặc xét tổng quát: mọi thành phần SCC có kích thước đúng `1` và không có cung tự lặp `(u, u)`) có không chứa chu trình hay không.

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn is_dag_via_scc(n: usize, edges: &[(usize, usize)]) -> bool {
    let has_self_loop = edges.iter().any(|&(u, v)| u < n && u == v);
    if has_self_loop {
        return false;
    }
    tarjan_scc(n, edges).into_iter().all(|comp| comp.len() == 1)
}

#[cfg(test)]
mod ex1_tests {
    use super::*;

    #[test]
    fn verify_is_dag_via_scc() {
        assert!(is_dag_via_scc(4, &[(0, 1), (1, 2), (0, 3), (3, 2)]));
        assert!(!is_dag_via_scc(3, &[(0, 1), (1, 2), (2, 0)]));
        assert!(!is_dag_via_scc(2, &[(1, 1)]));
    }
}
```

</details>

### Bài tập 2: Khoảng cách chẵn/lẻ hoặc tổng trung bình đoạn động bằng `LazySegTree`

Viết cấu trúc `RangeCounter` bọc `LazySegTree` hỗ trợ thêm hàm `set_range_delta_and_average_floor(&mut self, l: usize, r: usize, delta: i64) -> i64` cộng `delta` vào đoạn `[l, r]` rồi trả về trung bình nguyên (chia lấy phần nguyên) của đoạn đó.

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct RangeCounter {
    inner: LazySegTree,
}

impl RangeCounter {
    pub fn new(initial: &[i64]) -> Self {
        Self {
            inner: LazySegTree::from_slice(initial),
        }
    }

    pub fn add_and_avg_floor(&mut self, l: usize, r: usize, delta: i64) -> i64 {
        assert!(l <= r, "invalid range");
        self.inner.range_add(l, r, delta);
        let sum = self.inner.range_sum(l, r);
        let count = (r - l + 1) as i64;
        sum.div_euclid(count)
    }
}

#[cfg(test)]
mod ex2_tests {
    use super::*;

    #[test]
    fn verify_range_counter() {
        let mut rc = RangeCounter::new(&[2, 4, 6, 8]);
        assert_eq!(rc.add_and_avg_floor(1, 2, 10), 15);
        assert_eq!(rc.add_and_avg_floor(0, 3, -5), 5);
    }
}
```

</details>

### Bài tập 3: Lọc nội dung & Đếm tần suất từ khóa qua `AhoCorasick` và `AvlTree`

Viết hàm `count_keyword_hits(keywords: &[&str], text: &str) -> Vec<(String, usize)>` dùng `AhoCorasick` tìm mọi từ khóa xuất hiện trong `text`, tổng hợp số lần xuất hiện của từng `pattern_id` vào một `AvlTree<usize, usize>`, và trả về danh sách các cặp `(keyword, count)` theo thứ tự từ điển tăng dần chỉ số `pattern_id` (chỉ gồm các từ khóa xuất hiện ít nhất 1 lần).

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn count_keyword_hits(keywords: &[&str], text: &str) -> Vec<(String, usize)> {
    let ac = AhoCorasick::new(keywords);
    let mut tree: AvlTree<usize, usize> = AvlTree::new();
    for m in ac.find_all(text.as_bytes()) {
        let next = tree.get(&m.pattern_id).copied().unwrap_or(0) + 1;
        tree.insert(m.pattern_id, next);
    }
    tree.inorder()
        .into_iter()
        .map(|(&pid, &cnt)| (keywords[pid].to_string(), cnt))
        .collect()
}

#[cfg(test)]
mod ex3_tests {
    use super::*;

    #[test]
    fn verify_count_keyword_hits() {
        let hits = count_keyword_hits(&["rust", "safe", "zero"], "rust is safe and rust is zero-cost");
        assert_eq!(
            hits,
            vec![
                ("rust".to_string(), 2),
                ("safe".to_string(), 1),
                ("zero".to_string(), 1),
            ]
        );
    }
}
```

</details>

---

## Tài liệu gốc & Đọc thêm

1. Thomas H. Cormen, Charles E. Leiserson, Ronald L. Rivest, Clifford Stein — *Introduction to Algorithms (CLRS)*, 4th ed. (MIT Press, 2022): Chương 4 (Master Method), Chương 13 (Red-Black Trees), Chương 16 (Amortized Potential Method), Chương 22–24 (Bellman-Ford & Max-Flow).
2. Robert Sedgewick — *Left-Leaning Red-Black Trees* (Princeton University, 2008): mô tả phép đẳng cấu 2-3 giúp rút gọn thao tác cân bằng Đỏ-Đen xuống 3 luật nối tiếp.
3. Alfred V. Aho & Margaret J. Corasick — *Efficient String Matching: An Aid to Bibliographic Search* (Communications of the ACM 18(6), 1975): bài báo gốc về máy trạng thái tìm đa mẫu tuyến tính.
4. Robert E. Tarjan — *Depth-First Search and Linear Graph Algorithms* (SIAM Journal on Computing 1(2), 1972): chứng minh chuẩn cho thuật toán SCC một lượt DFS `O(V + E)`.
5. Yefim A. Dinitz — *Algorithm for Solution of a Problem of Maximum Flow in Networks with Power Estimation* (Soviet Mathematics Doklady 11, 1970) & Peter E. Hart, Nils J. Nilsson, Bertram Raphael — *A Formal Basis for the Heuristic Determination of Minimum Cost Paths* (IEEE Trans. Syst. Sci. Cybern., 1968 — bài báo gốc A\*).
