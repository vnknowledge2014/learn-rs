//! Chương 126: Cấu trúc Dữ liệu & Thuật toán Nâng cao —
//! AVL, Red-Black, Lazy Segment Tree, Aho-Corasick, Bellman-Ford, Tarjan SCC, A* & Dinic Max-Flow.
//! 100% pure `std`, `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, VecDeque};

// ============================================================================
// 1. AvlTree<K, V> — Cây nhị phân tìm kiếm tự cân bằng nghiêm ngặt (LL/RR/LR/RL)
// ============================================================================

#[derive(Debug, Clone)]
struct AvlNode<K, V> {
    key: K,
    val: V,
    height: i32,
    left: Option<Box<AvlNode<K, V>>>,
    right: Option<Box<AvlNode<K, V>>>,
}

impl<K: Ord, V> AvlNode<K, V> {
    fn new(key: K, val: V) -> Self {
        Self {
            key,
            val,
            height: 1,
            left: None,
            right: None,
        }
    }

    fn h(node: &Option<Box<Self>>) -> i32 {
        node.as_ref().map_or(0, |n| n.height)
    }

    fn update_height(&mut self) {
        self.height = 1 + Self::h(&self.left).max(Self::h(&self.right));
    }

    fn balance_factor(&self) -> i32 {
        Self::h(&self.left) - Self::h(&self.right)
    }

    fn rotate_right(mut y: Box<Self>) -> Box<Self> {
        let mut x = y.left.take().expect("rotate_right requires left child");
        y.left = x.right.take();
        y.update_height();
        x.right = Some(y);
        x.update_height();
        x
    }

    fn rotate_left(mut x: Box<Self>) -> Box<Self> {
        let mut y = x.right.take().expect("rotate_left requires right child");
        x.right = y.left.take();
        x.update_height();
        y.left = Some(x);
        y.update_height();
        y
    }

    fn rebalance(mut node: Box<Self>) -> Box<Self> {
        node.update_height();
        let bf = node.balance_factor();
        if bf > 1 {
            if let Some(left) = node.left.as_ref()
                && left.balance_factor() < 0
            {
                let l = node.left.take().unwrap();
                node.left = Some(Self::rotate_left(l));
            }
            return Self::rotate_right(node);
        }
        if bf < -1 {
            if let Some(right) = node.right.as_ref()
                && right.balance_factor() > 0
            {
                let r = node.right.take().unwrap();
                node.right = Some(Self::rotate_right(r));
            }
            return Self::rotate_left(node);
        }
        node
    }

    fn insert(node: Option<Box<Self>>, key: K, val: V) -> (Box<Self>, bool) {
        let Some(mut cur) = node else {
            return (Box::new(Self::new(key, val)), true);
        };
        let inserted = match key.cmp(&cur.key) {
            Ordering::Less => {
                let (l, ins) = Self::insert(cur.left.take(), key, val);
                cur.left = Some(l);
                ins
            }
            Ordering::Greater => {
                let (r, ins) = Self::insert(cur.right.take(), key, val);
                cur.right = Some(r);
                ins
            }
            Ordering::Equal => {
                cur.val = val;
                return (cur, false);
            }
        };
        (Self::rebalance(cur), inserted)
    }

    fn take_min(mut node: Box<Self>) -> (Box<Self>, Option<Box<Self>>) {
        match node.left.take() {
            None => {
                let right = node.right.take();
                (node, right)
            }
            Some(l) => {
                let (min_node, new_left) = Self::take_min(l);
                node.left = new_left;
                (min_node, Some(Self::rebalance(node)))
            }
        }
    }

    fn remove(node: Option<Box<Self>>, key: &K) -> (Option<Box<Self>>, Option<V>) {
        let Some(mut cur) = node else {
            return (None, None);
        };
        match key.cmp(&cur.key) {
            Ordering::Less => {
                let (l, removed) = Self::remove(cur.left.take(), key);
                cur.left = l;
                (Some(Self::rebalance(cur)), removed)
            }
            Ordering::Greater => {
                let (r, removed) = Self::remove(cur.right.take(), key);
                cur.right = r;
                (Some(Self::rebalance(cur)), removed)
            }
            Ordering::Equal => {
                let removed_val = cur.val;
                match (cur.left.take(), cur.right.take()) {
                    (None, None) => (None, Some(removed_val)),
                    (Some(l), None) => (Some(l), Some(removed_val)),
                    (None, Some(r)) => (Some(r), Some(removed_val)),
                    (Some(l), Some(r)) => {
                        let (mut succ, new_right) = Self::take_min(r);
                        succ.left = Some(l);
                        succ.right = new_right;
                        (Some(Self::rebalance(succ)), Some(removed_val))
                    }
                }
            }
        }
    }

    fn check_invariants(
        &self,
        min_bound: Option<&K>,
        max_bound: Option<&K>,
    ) -> Result<i32, String> {
        if let Some(lo) = min_bound
            && &self.key <= lo
        {
            return Err("BST lower bound violated".into());
        }
        if let Some(hi) = max_bound
            && &self.key >= hi
        {
            return Err("BST upper bound violated".into());
        }
        let hl = match self.left.as_ref() {
            Some(l) => l.check_invariants(min_bound, Some(&self.key))?,
            None => 0,
        };
        let hr = match self.right.as_ref() {
            Some(r) => r.check_invariants(Some(&self.key), max_bound)?,
            None => 0,
        };
        if (hl - hr).abs() > 1 {
            return Err(format!("AVL balance violated: |{hl} - {hr}| > 1"));
        }
        let expected_h = 1 + hl.max(hr);
        if self.height != expected_h {
            return Err(format!("stored height {} != {expected_h}", self.height));
        }
        Ok(expected_h)
    }
}

/// Cây AVL cân bằng chiều cao chặt (`|height(left) - height(right)| <= 1`).
#[derive(Debug, Clone, Default)]
pub struct AvlTree<K, V> {
    root: Option<Box<AvlNode<K, V>>>,
    len: usize,
}

impl<K: Ord, V> AvlTree<K, V> {
    /// Tạo cây AVL rỗng.
    pub fn new() -> Self {
        Self { root: None, len: 0 }
    }

    /// Số phần tử đang lưu trong cây.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Trả về `true` nếu cây rỗng.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Chèn hoặc cập nhật khóa `key`; trả về `true` nếu là khóa mới.
    pub fn insert(&mut self, key: K, val: V) -> bool {
        let (root, inserted) = AvlNode::insert(self.root.take(), key, val);
        self.root = Some(root);
        if inserted {
            self.len += 1;
        }
        inserted
    }

    /// Tra cứu tham chiếu giá trị theo khóa `key` trong `O(log n)`.
    pub fn get(&self, key: &K) -> Option<&V> {
        let mut cur = self.root.as_deref();
        while let Some(node) = cur {
            match key.cmp(&node.key) {
                Ordering::Less => cur = node.left.as_deref(),
                Ordering::Greater => cur = node.right.as_deref(),
                Ordering::Equal => return Some(&node.val),
            }
        }
        None
    }

    /// Xóa khóa `key` và trả về giá trị cũ nếu có, vẫn duy trì cân bằng AVL.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let (root, removed) = AvlNode::remove(self.root.take(), key);
        self.root = root;
        if removed.is_some() {
            self.len -= 1;
        }
        removed
    }

    /// Trả về chiều cao hiện tại của gốc.
    pub fn height(&self) -> i32 {
        AvlNode::h(&self.root)
    }

    /// Xác minh toàn bộ bất biến BST + AVL + chiều cao lưu trữ.
    pub fn verify_invariants(&self) -> Result<i32, String> {
        match self.root.as_ref() {
            Some(r) => r.check_invariants(None, None),
            None => Ok(0),
        }
    }

    /// Duyệt trung thứ tự (in-order) thu các cặp `(&K, &V)`.
    pub fn inorder(&self) -> Vec<(&K, &V)> {
        fn walk<'a, K, V>(node: &'a Option<Box<AvlNode<K, V>>>, out: &mut Vec<(&'a K, &'a V)>) {
            if let Some(n) = node {
                walk(&n.left, out);
                out.push((&n.key, &n.val));
                walk(&n.right, out);
            }
        }
        let mut out = Vec::with_capacity(self.len);
        walk(&self.root, &mut out);
        out
    }
}

// ============================================================================
// 2. RbTree<K, V> — Cây Đỏ-Đen chuẩn (Left-Leaning Red-Black Tree)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Color {
    Red,
    Black,
}

#[derive(Debug, Clone)]
struct RbNode<K, V> {
    key: K,
    val: V,
    color: Color,
    left: Option<Box<RbNode<K, V>>>,
    right: Option<Box<RbNode<K, V>>>,
}

impl<K: Ord, V> RbNode<K, V> {
    fn new_red(key: K, val: V) -> Box<Self> {
        Box::new(Self {
            key,
            val,
            color: Color::Red,
            left: None,
            right: None,
        })
    }

    fn is_red(node: &Option<Box<Self>>) -> bool {
        matches!(node.as_deref(), Some(n) if n.color == Color::Red)
    }

    fn rotate_left(mut h: Box<Self>) -> Box<Self> {
        let mut x = h.right.take().expect("rotate_left requires right");
        h.right = x.left.take();
        x.color = h.color;
        h.color = Color::Red;
        x.left = Some(h);
        x
    }

    fn rotate_right(mut h: Box<Self>) -> Box<Self> {
        let mut x = h.left.take().expect("rotate_right requires left");
        h.left = x.right.take();
        x.color = h.color;
        h.color = Color::Red;
        x.right = Some(h);
        x
    }

    fn flip_colors(h: &mut Self) {
        h.color = match h.color {
            Color::Red => Color::Black,
            Color::Black => Color::Red,
        };
        if let Some(l) = h.left.as_mut() {
            l.color = Color::Black;
        }
        if let Some(r) = h.right.as_mut() {
            r.color = Color::Black;
        }
    }

    fn insert(node: Option<Box<Self>>, key: K, val: V) -> (Box<Self>, bool) {
        let Some(mut h) = node else {
            return (Self::new_red(key, val), true);
        };
        let inserted = match key.cmp(&h.key) {
            Ordering::Less => {
                let (l, ins) = Self::insert(h.left.take(), key, val);
                h.left = Some(l);
                ins
            }
            Ordering::Greater => {
                let (r, ins) = Self::insert(h.right.take(), key, val);
                h.right = Some(r);
                ins
            }
            Ordering::Equal => {
                h.val = val;
                return (h, false);
            }
        };

        if Self::is_red(&h.right) && !Self::is_red(&h.left) {
            h = Self::rotate_left(h);
        }
        if Self::is_red(&h.left) && h.left.as_ref().is_some_and(|left| Self::is_red(&left.left)) {
            h = Self::rotate_right(h);
        }
        if Self::is_red(&h.left) && Self::is_red(&h.right) {
            Self::flip_colors(&mut h);
        }
        (h, inserted)
    }

    fn check_rb(&self, min_b: Option<&K>, max_b: Option<&K>) -> Result<usize, String> {
        if let Some(lo) = min_b
            && &self.key <= lo
        {
            return Err("RB lower bound violated".into());
        }
        if let Some(hi) = max_b
            && &self.key >= hi
        {
            return Err("RB upper bound violated".into());
        }
        if Self::is_red(&self.right) {
            return Err("Red right link violated LLRB invariant".into());
        }
        if self.color == Color::Red && (Self::is_red(&self.left) || Self::is_red(&self.right)) {
            return Err("Two consecutive Red nodes".into());
        }
        let bh_left = match self.left.as_ref() {
            Some(l) => l.check_rb(min_b, Some(&self.key))?,
            None => 1,
        };
        let bh_right = match self.right.as_ref() {
            Some(r) => r.check_rb(Some(&self.key), max_b)?,
            None => 1,
        };
        if bh_left != bh_right {
            return Err(format!("Black height mismatch: {bh_left} vs {bh_right}"));
        }
        Ok(bh_left + usize::from(self.color == Color::Black))
    }
}

/// Cây Đỏ-Đen (biến thể LLRB của Sedgewick): thỏa mọi bất biến cây Đỏ-Đen kinh điển.
#[derive(Debug, Clone, Default)]
pub struct RbTree<K, V> {
    root: Option<Box<RbNode<K, V>>>,
    len: usize,
}

impl<K: Ord, V> RbTree<K, V> {
    /// Tạo cây Đỏ-Đen rỗng.
    pub fn new() -> Self {
        Self { root: None, len: 0 }
    }

    /// Số cặp khóa/giá trị trong cây.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Kiểm tra rỗng.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Chèn hoặc cập nhật `(key, val)`; giữ gốc luôn màu Đen.
    pub fn insert(&mut self, key: K, val: V) -> bool {
        let (mut root, inserted) = RbNode::insert(self.root.take(), key, val);
        root.color = Color::Black;
        self.root = Some(root);
        if inserted {
            self.len += 1;
        }
        inserted
    }

    /// Tra cứu theo khóa.
    pub fn get(&self, key: &K) -> Option<&V> {
        let mut cur = self.root.as_deref();
        while let Some(node) = cur {
            match key.cmp(&node.key) {
                Ordering::Less => cur = node.left.as_deref(),
                Ordering::Greater => cur = node.right.as_deref(),
                Ordering::Equal => return Some(&node.val),
            }
        }
        None
    }

    /// Kiểm tra cả 4 bất biến Đỏ-Đen (gốc đen, không Đỏ-Đỏ, chiều cao đen đồng nhất, thứ tự BST).
    pub fn verify_rb_invariants(&self) -> Result<usize, String> {
        let Some(root) = self.root.as_ref() else {
            return Ok(1);
        };
        if root.color != Color::Black {
            return Err("Root must be Black".into());
        }
        root.check_rb(None, None)
    }
}

// ============================================================================
// 3. LazySegTree — Cây Phân Đoạn lan truyền lười (Range Add + Range Sum)
// ============================================================================

/// Cây phân đoạn hỗ trợ cộng trên đoạn `[l, r]` và tính tổng đoạn `[l, r]` trong `O(log n)`.
#[derive(Debug, Clone)]
pub struct LazySegTree {
    n: usize,
    tree: Vec<i64>,
    lazy: Vec<i64>,
}

impl LazySegTree {
    /// Xây dựng từ lát cắt ban đầu trong `O(n)`.
    pub fn from_slice(data: &[i64]) -> Self {
        let n = data.len();
        let size = (n.max(1)) * 4;
        let mut st = Self {
            n,
            tree: vec![0; size],
            lazy: vec![0; size],
        };
        if n > 0 {
            st.build(1, 0, n - 1, data);
        }
        st
    }

    fn build(&mut self, idx: usize, l: usize, r: usize, data: &[i64]) {
        if l == r {
            self.tree[idx] = data[l];
            return;
        }
        let mid = l + (r - l) / 2;
        self.build(idx * 2, l, mid, data);
        self.build(idx * 2 + 1, mid + 1, r, data);
        self.tree[idx] = self.tree[idx * 2] + self.tree[idx * 2 + 1];
    }

    fn push_down(&mut self, idx: usize, l: usize, r: usize) {
        let tag = self.lazy[idx];
        if tag == 0 || l == r {
            return;
        }
        let mid = l + (r - l) / 2;
        let left_len = (mid - l + 1) as i64;
        let right_len = (r - mid) as i64;
        self.tree[idx * 2] += tag * left_len;
        self.lazy[idx * 2] += tag;
        self.tree[idx * 2 + 1] += tag * right_len;
        self.lazy[idx * 2 + 1] += tag;
        self.lazy[idx] = 0;
    }

    /// Cộng `delta` vào toàn bộ phần tử thuộc đoạn đóng `[ql, qr]`.
    pub fn range_add(&mut self, ql: usize, qr: usize, delta: i64) {
        if self.n == 0 || ql > qr || qr >= self.n {
            return;
        }
        self.update_rec(1, 0, self.n - 1, ql, qr, delta);
    }

    fn update_rec(&mut self, idx: usize, l: usize, r: usize, ql: usize, qr: usize, delta: i64) {
        if ql <= l && r <= qr {
            self.tree[idx] += delta * (r - l + 1) as i64;
            self.lazy[idx] += delta;
            return;
        }
        self.push_down(idx, l, r);
        let mid = l + (r - l) / 2;
        if ql <= mid {
            self.update_rec(idx * 2, l, mid, ql, qr, delta);
        }
        if qr > mid {
            self.update_rec(idx * 2 + 1, mid + 1, r, ql, qr, delta);
        }
        self.tree[idx] = self.tree[idx * 2] + self.tree[idx * 2 + 1];
    }

    /// Truy vấn tổng đoạn đóng `[ql, qr]`.
    pub fn range_sum(&mut self, ql: usize, qr: usize) -> i64 {
        if self.n == 0 || ql > qr || qr >= self.n {
            return 0;
        }
        self.query_rec(1, 0, self.n - 1, ql, qr)
    }

    fn query_rec(&mut self, idx: usize, l: usize, r: usize, ql: usize, qr: usize) -> i64 {
        if ql <= l && r <= qr {
            return self.tree[idx];
        }
        self.push_down(idx, l, r);
        let mid = l + (r - l) / 2;
        let mut ans = 0;
        if ql <= mid {
            ans += self.query_rec(idx * 2, l, mid, ql, qr);
        }
        if qr > mid {
            ans += self.query_rec(idx * 2 + 1, mid + 1, r, ql, qr);
        }
        ans
    }
}

// ============================================================================
// 4. AhoCorasick — Máy trạng thái tìm đa mẫu trùng khớp đồng thời O(n + m + z)
// ============================================================================

/// Kết quả khớp một mẫu tại khoảng byte `[start..end]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcMatch {
    pub pattern_id: usize,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone)]
struct AcState {
    next: [usize; 256],
    fail: usize,
    outputs: Vec<(usize, usize)>, // (pattern_id, pattern_len)
}

impl AcState {
    fn new() -> Self {
        Self {
            next: [0; 256],
            fail: 0,
            outputs: Vec::new(),
        }
    }
}

/// Máy tự động Aho-Corasick theo byte ASCII/UTF-8 hỗ trợ khớp chồng chéo.
#[derive(Debug, Clone)]
pub struct AhoCorasick {
    states: Vec<AcState>,
}

impl AhoCorasick {
    /// Biên dịch tập mẫu `patterns` thành máy trạng thái và liên kết thất bại (BFS).
    pub fn new<S: AsRef<[u8]>>(patterns: &[S]) -> Self {
        let mut states = vec![AcState::new()];
        for (pid, pat) in patterns.iter().enumerate() {
            let bytes = pat.as_ref();
            if bytes.is_empty() {
                continue;
            }
            let mut cur = 0;
            for &b in bytes {
                let c = b as usize;
                if states[cur].next[c] == 0 {
                    let next_id = states.len();
                    states.push(AcState::new());
                    states[cur].next[c] = next_id;
                }
                cur = states[cur].next[c];
            }
            states[cur].outputs.push((pid, bytes.len()));
        }

        // Xây dựng transition đầy đủ kiểu DFA kết hợp fail link trong một lượt BFS.
        let mut queue = VecDeque::new();
        for c in 0..256 {
            let child = states[0].next[c];
            if child != 0 {
                states[child].fail = 0;
                queue.push_back(child);
            }
        }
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

        Self { states }
    }

    /// Tìm mọi lần xuất hiện (kể cả lồng/chồng) trong `haystack`.
    pub fn find_all(&self, haystack: &[u8]) -> Vec<AcMatch> {
        let mut res = Vec::new();
        let mut state = 0usize;
        for (pos, &b) in haystack.iter().enumerate() {
            state = self.states[state].next[b as usize];
            for &(pid, plen) in &self.states[state].outputs {
                let end = pos + 1;
                res.push(AcMatch {
                    pattern_id: pid,
                    start: end - plen,
                    end,
                });
            }
        }
        res
    }
}

// ============================================================================
// 5. Bellman-Ford — Đường đi ngắn nhất có trọng số âm & phát hiện chu trình âm
// ============================================================================

/// Lỗi báo hiệu tồn tại chu trình tổng trọng số âm đi tới được từ đỉnh nguồn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NegativeCycleError;

/// Tìm đường đi ngắn nhất từ `src` trên đồ thị có hướng `n` đỉnh (trọng số `i64` có thể âm).
pub fn bellman_ford(
    n: usize,
    edges: &[(usize, usize, i64)],
    src: usize,
) -> Result<Vec<Option<i64>>, NegativeCycleError> {
    let mut dist = vec![None; n];
    if src < n {
        dist[src] = Some(0);
    } else {
        return Ok(dist);
    }

    for _ in 0..n.saturating_sub(1) {
        let mut updated = false;
        for &(u, v, w) in edges {
            if let Some(du) = dist[u] {
                let cand = du.saturating_add(w);
                if dist[v].is_none_or(|dv| cand < dv) {
                    dist[v] = Some(cand);
                    updated = true;
                }
            }
        }
        if !updated {
            break;
        }
    }

    for &(u, v, w) in edges {
        if let Some(du) = dist[u]
            && dist[v].is_none_or(|dv| du.saturating_add(w) < dv)
        {
            return Err(NegativeCycleError);
        }
    }
    Ok(dist)
}

// ============================================================================
// 6. Tarjan SCC — Phân rã thành phần liên thông mạnh trong O(V + E)
// ============================================================================

/// Phân rã đồ thị có hướng `n` đỉnh thành các thành phần liên thông mạnh (SCC).
/// Thứ tự đầu ra là thứ tự tô-pô ngược (chìm trước — sink SCC xuất hiện đầu tiên).
pub fn tarjan_scc(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut adj = vec![Vec::new(); n];
    for &(u, v) in edges {
        if u < n && v < n {
            adj[u].push(v);
        }
    }

    struct State {
        timer: usize,
        disc: Vec<usize>,
        low: Vec<usize>,
        on_stack: Vec<bool>,
        stack: Vec<usize>,
        sccs: Vec<Vec<usize>>,
    }

    fn dfs(u: usize, adj: &[Vec<usize>], st: &mut State) {
        st.timer += 1;
        st.disc[u] = st.timer;
        st.low[u] = st.timer;
        st.stack.push(u);
        st.on_stack[u] = true;

        for &v in &adj[u] {
            if st.disc[v] == 0 {
                dfs(v, adj, st);
                st.low[u] = st.low[u].min(st.low[v]);
            } else if st.on_stack[v] {
                st.low[u] = st.low[u].min(st.disc[v]);
            }
        }

        if st.low[u] == st.disc[u] {
            let mut comp = Vec::new();
            while let Some(w) = st.stack.pop() {
                st.on_stack[w] = false;
                comp.push(w);
                if w == u {
                    break;
                }
            }
            comp.sort_unstable();
            st.sccs.push(comp);
        }
    }

    let mut st = State {
        timer: 0,
        disc: vec![0; n],
        low: vec![0; n],
        on_stack: vec![false; n],
        stack: Vec::new(),
        sccs: Vec::new(),
    };
    for v in 0..n {
        if st.disc[v] == 0 {
            dfs(v, &adj, &mut st);
        }
    }
    st.sccs
}

// ============================================================================
// 7. A* Pathfinding trên lưới 2D (Manhattan heuristic thu nạp)
// ============================================================================

/// Tìm chi phí đường đi ngắn nhất 4 hướng từ `start` đến `goal` trên lưới (`0` đi qua, `1` tường).
pub fn astar_grid(grid: &[Vec<u8>], start: (usize, usize), goal: (usize, usize)) -> Option<usize> {
    let rows = grid.len();
    if rows == 0 {
        return None;
    }
    let cols = grid[0].len();
    if start.0 >= rows
        || start.1 >= cols
        || goal.0 >= rows
        || goal.1 >= cols
        || grid[start.0][start.1] != 0
        || grid[goal.0][goal.1] != 0
    {
        return None;
    }

    let heuristic = |r: usize, c: usize| -> usize { r.abs_diff(goal.0) + c.abs_diff(goal.1) };

    let mut g_score = vec![vec![usize::MAX; cols]; rows];
    let mut heap = BinaryHeap::new();
    g_score[start.0][start.1] = 0;
    heap.push(Reverse((heuristic(start.0, start.1), 0usize, start)));

    const DIRS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

    while let Some(Reverse((_f, g, (r, c)))) = heap.pop() {
        if (r, c) == goal {
            return Some(g);
        }
        if g > g_score[r][c] {
            continue;
        }
        for (dr, dc) in DIRS {
            let nr = r as isize + dr;
            let nc = c as isize + dc;
            if nr >= 0 && nr < rows as isize && nc >= 0 && nc < cols as isize {
                let (ur, uc) = (nr as usize, nc as usize);
                if grid[ur][uc] == 0 {
                    let next_g = g + 1;
                    if next_g < g_score[ur][uc] {
                        g_score[ur][uc] = next_g;
                        let f = next_g + heuristic(ur, uc);
                        heap.push(Reverse((f, next_g, (ur, uc))));
                    }
                }
            }
        }
    }
    None
}

// ============================================================================
// 8. Dinic Max-Flow — Đồ thị mức (Level BFS) + Blocking Flow DFS + Min-Cut
// ============================================================================

#[derive(Debug, Clone)]
struct FlowEdge {
    to: usize,
    rev: usize,
    cap: i64,
}

/// Giải bài toán luồng cực đại / lát cắt cực tiểu bằng thuật toán Dinic.
#[derive(Debug, Clone)]
pub struct Dinic {
    adj: Vec<Vec<FlowEdge>>,
    level: Vec<i32>,
    ptr: Vec<usize>,
}

impl Dinic {
    /// Khởi tạo mạng dòng với `n` đỉnh (`0..n`).
    pub fn new(n: usize) -> Self {
        Self {
            adj: vec![Vec::new(); n],
            level: vec![-1; n],
            ptr: vec![0; n],
        }
    }

    /// Thêm cung có hướng `u -> v` với dung lượng `cap >= 0` cùng cung ngược thặng dư `0`.
    pub fn add_edge(&mut self, u: usize, v: usize, cap: i64) {
        let rev_u = self.adj[v].len();
        let rev_v = self.adj[u].len();
        self.adj[u].push(FlowEdge {
            to: v,
            rev: rev_u,
            cap,
        });
        self.adj[v].push(FlowEdge {
            to: u,
            rev: rev_v,
            cap: 0,
        });
    }

    fn bfs(&mut self, s: usize, t: usize) -> bool {
        self.level.fill(-1);
        let mut q = VecDeque::new();
        self.level[s] = 0;
        q.push_back(s);
        while let Some(u) = q.pop_front() {
            for e in &self.adj[u] {
                if e.cap > 0 && self.level[e.to] < 0 {
                    self.level[e.to] = self.level[u] + 1;
                    q.push_back(e.to);
                }
            }
        }
        self.level[t] >= 0
    }

    fn dfs(&mut self, u: usize, t: usize, pushed: i64) -> i64 {
        if pushed == 0 || u == t {
            return pushed;
        }
        let deg = self.adj[u].len();
        while self.ptr[u] < deg {
            let idx = self.ptr[u];
            let (to, rev, cap) = (
                self.adj[u][idx].to,
                self.adj[u][idx].rev,
                self.adj[u][idx].cap,
            );
            if self.level[to] == self.level[u] + 1 && cap > 0 {
                let tr = self.dfs(to, t, pushed.min(cap));
                if tr > 0 {
                    self.adj[u][idx].cap -= tr;
                    self.adj[to][rev].cap += tr;
                    return tr;
                }
            }
            self.ptr[u] += 1;
        }
        0
    }

    /// Tính luồng cực đại từ nguồn `s` tới đích `t`.
    pub fn max_flow(&mut self, s: usize, t: usize) -> i64 {
        if s == t {
            return 0;
        }
        let mut total = 0i64;
        while self.bfs(s, t) {
            self.ptr.fill(0);
            loop {
                let pushed = self.dfs(s, t, i64::MAX);
                if pushed == 0 {
                    break;
                }
                total += pushed;
            }
        }
        total
    }

    /// Sau khi chạy `max_flow`, trả về mặt nạ các đỉnh thuộc phía nguồn `S` của Lát cắt Cực tiểu.
    pub fn min_cut_reachable(&self, s: usize) -> Vec<bool> {
        let mut vis = vec![false; self.adj.len()];
        let mut q = VecDeque::new();
        vis[s] = true;
        q.push_back(s);
        while let Some(u) = q.pop_front() {
            for e in &self.adj[u] {
                if e.cap > 0 && !vis[e.to] {
                    vis[e.to] = true;
                    q.push_back(e.to);
                }
            }
        }
        vis
    }
}

fn main() {
    let mut avl = AvlTree::new();
    for k in [30, 10, 20, 40, 50, 25] {
        avl.insert(k, k * 10);
    }
    println!(
        "AVL height={} len={} key25={:?}",
        avl.height(),
        avl.len(),
        avl.get(&25)
    );

    let ac = AhoCorasick::new(&["he", "she", "hers", "his"]);
    println!(
        "Aho-Corasick matches on 'ahishers': {:?}",
        ac.find_all(b"ahishers").len()
    );

    let mut dinic = Dinic::new(4);
    dinic.add_edge(0, 1, 10);
    dinic.add_edge(0, 2, 10);
    dinic.add_edge(1, 3, 10);
    dinic.add_edge(2, 3, 10);
    println!("Dinic diamond max_flow = {}", dinic.max_flow(0, 3));
}

// ============================================================================
// Kiểm thử đơn vị — >= 32 test bảo chứng từng cấu trúc & bất biến toán học
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(seed: &mut u64) -> u64 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *seed >> 16
    }

    #[test]
    fn avl_triggers_ll_rr_lr_rl_rotations() {
        // LL -> right rotate; RR -> left rotate; LR & RL double rotations.
        let mut ll = AvlTree::new();
        for k in [30, 20, 10] {
            ll.insert(k, k);
        }
        assert_eq!(ll.height(), 2);
        ll.verify_invariants().unwrap();

        let mut rr = AvlTree::new();
        for k in [10, 20, 30] {
            rr.insert(k, k);
        }
        assert_eq!(rr.height(), 2);
        rr.verify_invariants().unwrap();

        let mut lr = AvlTree::new();
        for k in [30, 10, 20] {
            lr.insert(k, k);
        }
        assert_eq!(lr.height(), 2);
        lr.verify_invariants().unwrap();

        let mut rl = AvlTree::new();
        for k in [10, 30, 20] {
            rl.insert(k, k);
        }
        assert_eq!(rl.height(), 2);
        rl.verify_invariants().unwrap();
    }

    #[test]
    fn avl_overwrite_preserves_len_and_updates_val() {
        let mut tree = AvlTree::new();
        assert!(tree.insert(5, "v1"));
        assert!(!tree.insert(5, "v2"));
        assert_eq!(tree.len(), 1);
        assert_eq!(tree.get(&5), Some(&"v2"));
    }

    #[test]
    fn avl_remove_leaf_one_child_and_two_children() {
        let mut tree = AvlTree::new();
        for k in [20, 10, 30, 5, 15, 25, 35, 2] {
            tree.insert(k, k * 10);
        }
        assert_eq!(tree.remove(&2), Some(20)); // leaf
        tree.verify_invariants().unwrap();
        assert_eq!(tree.remove(&5), Some(50)); // after leaf removed
        tree.verify_invariants().unwrap();
        assert_eq!(tree.remove(&20), Some(200)); // root with 2 children
        tree.verify_invariants().unwrap();
        assert_eq!(tree.remove(&999), None);
        assert_eq!(tree.len(), 5);
    }

    #[test]
    fn avl_stress_250_inserts_and_deletes_always_balanced() {
        let mut tree = AvlTree::new();
        let mut seed = 42u64;
        for _ in 0..250 {
            let k = (lcg(&mut seed) % 120) as i32;
            tree.insert(k, k * 2);
            tree.verify_invariants().unwrap();
        }
        for _ in 0..200 {
            let k = (lcg(&mut seed) % 120) as i32;
            tree.remove(&k);
            tree.verify_invariants().unwrap();
        }
        let keys: Vec<i32> = tree.inorder().into_iter().map(|(&k, _)| k).collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn rb_ascending_300_maintains_black_height_and_no_red_red() {
        let mut rb = RbTree::new();
        for i in 0..300 {
            rb.insert(i, i * 10);
            rb.verify_rb_invariants().unwrap();
        }
        assert_eq!(rb.len(), 300);
        assert_eq!(rb.get(&299), Some(&2990));
        assert_eq!(rb.get(&300), None);
    }

    #[test]
    fn rb_descending_and_random_300_keys_invariants() {
        let mut rb_desc = RbTree::new();
        for i in (0..300).rev() {
            rb_desc.insert(i, i);
            rb_desc.verify_rb_invariants().unwrap();
        }
        let mut rb_rand = RbTree::new();
        let mut seed = 1337u64;
        for _ in 0..300 {
            let k = (lcg(&mut seed) % 500) as i32;
            rb_rand.insert(k, k + 1);
            rb_rand.verify_rb_invariants().unwrap();
        }
        assert!(!rb_rand.is_empty());
    }

    #[test]
    fn rb_overwrite_keeps_len_unchanged() {
        let mut rb = RbTree::new();
        assert!(rb.insert("alpha", 1));
        assert!(!rb.insert("alpha", 2));
        assert_eq!(rb.len(), 1);
        assert_eq!(rb.get(&"alpha"), Some(&2));
    }

    #[test]
    fn lazy_seg_tree_single_point_and_full_range() {
        let mut st = LazySegTree::from_slice(&[1, 2, 3, 4, 5]);
        assert_eq!(st.range_sum(0, 4), 15);
        st.range_add(1, 3, 10);
        assert_eq!(st.range_sum(0, 4), 45);
        assert_eq!(st.range_sum(2, 2), 13);
        st.range_add(0, 4, -2);
        assert_eq!(st.range_sum(0, 0), -1);
    }

    #[test]
    fn lazy_seg_tree_matches_brute_force_over_200_ops() {
        let n = 37;
        let mut brute = vec![0i64; n];
        for (i, slot) in brute.iter_mut().enumerate() {
            *slot = (i as i64 * 3) - 20;
        }
        let mut st = LazySegTree::from_slice(&brute);
        let mut seed = 9999u64;
        for step in 0..200 {
            let a = (lcg(&mut seed) % n as u64) as usize;
            let b = (lcg(&mut seed) % n as u64) as usize;
            let (l, r) = (a.min(b), a.max(b));
            if step % 2 == 0 {
                let delta = (lcg(&mut seed) % 41) as i64 - 20;
                for slot in &mut brute[l..=r] {
                    *slot += delta;
                }
                st.range_add(l, r, delta);
            } else {
                let expected: i64 = brute[l..=r].iter().sum();
                assert_eq!(st.range_sum(l, r), expected);
            }
        }
    }

    #[test]
    fn lazy_seg_tree_handles_empty_and_invalid_ranges() {
        let mut empty = LazySegTree::from_slice(&[]);
        empty.range_add(0, 0, 5);
        assert_eq!(empty.range_sum(0, 0), 0);

        let mut st = LazySegTree::from_slice(&[5, 6]);
        assert_eq!(st.range_sum(1, 0), 0);
        assert_eq!(st.range_sum(0, 10), 0);
    }

    #[test]
    fn aho_corasick_classic_ahishers_overlapping_matches() {
        let ac = AhoCorasick::new(&["he", "she", "hers", "his"]);
        let matches = ac.find_all(b"ahishers");
        assert_eq!(
            matches,
            vec![
                AcMatch {
                    pattern_id: 3,
                    start: 1,
                    end: 4
                }, // his
                AcMatch {
                    pattern_id: 1,
                    start: 3,
                    end: 6
                }, // she
                AcMatch {
                    pattern_id: 0,
                    start: 4,
                    end: 6
                }, // he
                AcMatch {
                    pattern_id: 2,
                    start: 4,
                    end: 8
                }, // hers
            ]
        );
    }

    #[test]
    fn aho_corasick_nested_suffix_chains_and_repeats() {
        let ac = AhoCorasick::new(&["a", "aa", "aaa", "ba"]);
        let matches = ac.find_all(b"baaa");
        // b@0; 'a'@1; 'a'@2, 'aa'@1..3, 'ba'@0..2...
        assert!(matches.contains(&AcMatch {
            pattern_id: 3,
            start: 0,
            end: 2
        }));
        assert!(matches.contains(&AcMatch {
            pattern_id: 2,
            start: 1,
            end: 4
        }));
        assert_eq!(matches.len(), 7);
    }

    #[test]
    fn aho_corasick_no_match_and_empty_patterns() {
        let ac = AhoCorasick::new(&["", "xyz"]);
        assert!(ac.find_all(b"abcdef").is_empty());
        assert!(ac.find_all(b"").is_empty());
    }

    #[test]
    fn bellman_ford_negative_edges_without_cycle() {
        // 0 -> 1 (4), 0 -> 2 (5), 1 -> 2 (-3), 2 -> 3 (2)
        let edges = [(0, 1, 4), (0, 2, 5), (1, 2, -3), (2, 3, 2)];
        let d = bellman_ford(4, &edges, 0).expect("no negative cycle");
        assert_eq!(d, vec![Some(0), Some(4), Some(1), Some(3)]);
    }

    #[test]
    fn bellman_ford_detects_reachable_negative_cycle() {
        let edges = [(0, 1, 1), (1, 2, -2), (2, 1, -1), (2, 3, 5)];
        assert_eq!(bellman_ford(4, &edges, 0), Err(NegativeCycleError));
    }

    #[test]
    fn bellman_ford_ignores_unreachable_negative_cycle() {
        let edges = [(0, 1, 3), (2, 3, -5), (3, 2, -5)];
        let d = bellman_ford(4, &edges, 0).expect("unreachable cycle ignored");
        assert_eq!(d, vec![Some(0), Some(3), None, None]);
    }

    #[test]
    fn tarjan_scc_classic_graph() {
        // Cycles: {0,1,2}, {3,4}, singleton {5}
        let edges = [(0, 1), (1, 2), (2, 0), (1, 3), (3, 4), (4, 3), (4, 5)];
        let sccs = tarjan_scc(6, &edges);
        assert_eq!(sccs, vec![vec![5], vec![3, 4], vec![0, 1, 2]]);
    }

    #[test]
    fn tarjan_scc_pure_dag_all_singletons() {
        let edges = [(0, 1), (1, 2), (0, 2), (2, 3)];
        let sccs = tarjan_scc(4, &edges);
        assert_eq!(sccs.len(), 4);
        assert!(sccs.iter().all(|c| c.len() == 1));
    }

    #[test]
    fn tarjan_scc_single_cycle_one_component() {
        let edges = [(0, 1), (1, 2), (2, 3), (3, 0)];
        let sccs = tarjan_scc(4, &edges);
        assert_eq!(sccs, vec![vec![0, 1, 2, 3]]);
    }

    #[test]
    fn astar_grid_open_and_maze_shortest_path() {
        let grid = vec![
            vec![0, 0, 0, 1, 0],
            vec![1, 1, 0, 1, 0],
            vec![0, 0, 0, 0, 0],
            vec![0, 1, 1, 1, 0],
            vec![0, 0, 0, 0, 0],
        ];
        assert_eq!(astar_grid(&grid, (0, 0), (4, 4)), Some(8));
        assert_eq!(astar_grid(&grid, (0, 0), (0, 4)), Some(8));
    }

    #[test]
    fn astar_grid_unreachable_or_blocked_returns_none() {
        let grid = vec![vec![0, 1, 0], vec![1, 1, 0], vec![0, 0, 0]];
        assert_eq!(astar_grid(&grid, (0, 0), (2, 2)), None);
        assert_eq!(astar_grid(&grid, (0, 1), (2, 2)), None);
        assert_eq!(astar_grid(&grid, (0, 0), (0, 0)), Some(0));
    }

    #[test]
    fn dinic_clrs_textbook_network_max_flow_is_23() {
        // CLRS Chapter 26 textbook example: s=0, v1=1, v2=2, v3=3, v4=4, t=5 -> max flow = 23.
        let mut g = Dinic::new(6);
        g.add_edge(0, 1, 16);
        g.add_edge(0, 2, 13);
        g.add_edge(1, 2, 10);
        g.add_edge(2, 1, 4);
        g.add_edge(1, 3, 12);
        g.add_edge(3, 2, 9);
        g.add_edge(2, 4, 14);
        g.add_edge(4, 3, 7);
        g.add_edge(3, 5, 20);
        g.add_edge(4, 5, 4);
        let flow = g.max_flow(0, 5);
        assert_eq!(flow, 23);

        // Verify Max-Flow == Min-Cut on original edges crossing S -> T!
        let orig = [
            (0, 1, 16),
            (0, 2, 13),
            (1, 2, 10),
            (2, 1, 4),
            (1, 3, 12),
            (3, 2, 9),
            (2, 4, 14),
            (4, 3, 7),
            (3, 5, 20),
            (4, 5, 4),
        ];
        let in_s = g.min_cut_reachable(0);
        assert!(in_s[0] && !in_s[5]);
        let cut_cap: i64 = orig
            .iter()
            .filter(|&&(u, v, _)| in_s[u] && !in_s[v])
            .map(|&(_, _, c)| c)
            .sum();
        assert_eq!(cut_cap, flow);
    }

    #[test]
    fn dinic_bipartite_matching_reduction() {
        // 3 workers (1..=3) -> 3 tasks (4..=6), source=0, sink=7.
        let mut g = Dinic::new(8);
        for w in 1..=3 {
            g.add_edge(0, w, 1);
        }
        for t in 4..=6 {
            g.add_edge(t, 7, 1);
        }
        g.add_edge(1, 4, 1);
        g.add_edge(2, 4, 1);
        g.add_edge(2, 5, 1);
        g.add_edge(3, 5, 1);
        g.add_edge(3, 6, 1);
        assert_eq!(g.max_flow(0, 7), 3);
    }

    #[test]
    fn dinic_disconnected_sink_returns_zero() {
        let mut g = Dinic::new(4);
        g.add_edge(0, 1, 50);
        g.add_edge(2, 3, 50);
        assert_eq!(g.max_flow(0, 3), 0);
        assert_eq!(g.max_flow(0, 0), 0);
    }

    #[test]
    fn avl_min_height_vs_fibonacci_bound() {
        // AVL tree with N=100 nodes has height <= floor(1.44 * log2(N+2) - 0.328) < 10.
        let mut tree = AvlTree::new();
        for i in 0..100 {
            tree.insert(i, i);
        }
        assert!(tree.height() <= 9);
    }

    #[test]
    fn rb_max_black_height_logarithmic_bound() {
        let mut rb = RbTree::new();
        for i in 0..255 {
            rb.insert(i, i);
        }
        let bh = rb.verify_rb_invariants().unwrap();
        assert!(bh <= 9);
    }

    #[test]
    fn aho_corasick_single_byte_patterns_and_utf8() {
        let ac = AhoCorasick::new(&["đồng", "tiền", "tệ"]);
        let text = "đồng tiền và tiền tệ".as_bytes();
        let hits = ac.find_all(text);
        assert_eq!(hits.len(), 4);
    }

    #[test]
    fn bellman_ford_self_negative_loop_fails() {
        let edges = [(0, 1, 1), (1, 1, -1)];
        assert_eq!(bellman_ford(2, &edges, 0), Err(NegativeCycleError));
    }

    #[test]
    fn tarjan_scc_isolated_vertices_and_self_loops() {
        let edges = [(0, 0), (2, 2)];
        let sccs = tarjan_scc(3, &edges);
        assert_eq!(sccs, vec![vec![0], vec![1], vec![2]]);
    }

    #[test]
    fn astar_grid_matches_bfs_distance_on_snaking_corridor() {
        let grid = vec![
            vec![0, 1, 0, 0, 0],
            vec![0, 1, 0, 1, 0],
            vec![0, 0, 0, 1, 0],
            vec![1, 1, 1, 1, 0],
            vec![0, 0, 0, 0, 0],
        ];
        assert_eq!(astar_grid(&grid, (0, 0), (4, 0)), Some(16));
    }

    #[test]
    fn lazy_seg_tree_negative_sums_and_zeros() {
        let mut st = LazySegTree::from_slice(&[10, 10, 10, 10]);
        st.range_add(0, 3, -15);
        assert_eq!(st.range_sum(0, 3), -20);
        st.range_add(1, 2, 5);
        assert_eq!(st.range_sum(1, 2), 0);
    }

    #[test]
    fn dinic_parallel_edges_accumulate_capacity() {
        let mut g = Dinic::new(2);
        g.add_edge(0, 1, 7);
        g.add_edge(0, 1, 11);
        g.add_edge(0, 1, 5);
        assert_eq!(g.max_flow(0, 1), 23);
    }
}
