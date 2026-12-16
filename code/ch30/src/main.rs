#![forbid(unsafe_code)]

//! Chương 30: Bảng băm, Đồ thị & Các thuật toán tìm kiếm, sắp xếp cốt lõi.
//!
//! Crate này cài đặt hoàn toàn bằng Safe Rust 2024 thuần `std` năm phân hệ gắn kết:
//! 1. Bảng băm (`word_frequencies`, `top_k_frequent`, `hash_join`, `LinearProbingMap` & mô phỏng HashDoS).
//! 2. Đồ thị chỉ số (`Graph` vô hướng với BFS khoảng cách/lộ trình/liên thông, `DirectedGraph` với sắp xếp topo Kahn).
//! 3. Cấu trúc tập rời rạc `UnionFind` (nén đường lặp & hợp theo hạng).
//! 4. Đồ thị có trọng số `WeightedGraph` (Dijkstra kèm truy vết đường đi) & `kruskal_mst`.
//! 5. Tìm kiếm nhị phân (`lower_bound`, `binary_search`), `quicksort` 3 chiều & `mergesort` ổn định.

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::fmt;
use std::hash::{BuildHasher, Hash, Hasher};

// ============================================================================
// 1. BẢNG BĂM: ENTRY API, HASH JOIN & BẢNG BĂM ĐỊA CHỈ MỞ (HASHDoS DEMO)
// ============================================================================

/// Thống kê tần suất xuất hiện của từng từ (chuẩn hóa chữ thường) bằng `HashMap::entry`.
pub fn word_frequencies(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for word in text.split_whitespace() {
        let normalized = word.to_lowercase();
        let count = counts.entry(normalized).or_insert(0);
        *count += 1;
    }
    counts
}

/// Trả về `k` từ phổ biến nhất theo thứ tự giảm dần tần suất;
/// nếu đồng hạng tần suất, sắp xếp tăng dần theo thứ tự từ điển để kết quả tất định.
pub fn top_k_frequent(text: &str, k: usize) -> Vec<(String, usize)> {
    let counts = word_frequencies(text);
    let mut pairs: Vec<(String, usize)> = counts.into_iter().collect();
    pairs.sort_by(|(w1, c1), (w2, c2)| c2.cmp(c1).then_with(|| w1.cmp(w2)));
    pairs.truncate(k);
    pairs
}

/// Thực hiện phép nối băm (`Hash Join`) hai quan hệ theo khóa `K` trong thời gian trung bình O(N + M).
/// Dựng chỉ mục băm trên bảng phải `right`, sau đó quét tuần tự qua bảng trái `left`.
pub fn hash_join<'a, K, L, R>(left: &'a [(K, L)], right: &'a [(K, R)]) -> Vec<(&'a K, &'a L, &'a R)>
where
    K: Eq + Hash,
{
    let mut index: HashMap<&'a K, Vec<&'a R>> = HashMap::with_capacity(right.len());
    for (k, r_val) in right {
        index.entry(k).or_default().push(r_val);
    }

    let mut joined = Vec::new();
    for (k, l_val) in left {
        if let Some(matches) = index.get(k) {
            for &r_val in matches {
                joined.push((k, l_val, r_val));
            }
        }
    }
    joined
}

/// Bộ băm FNV-1a 64-bit tất định (không chống HashDoS, chỉ dùng làm mô hình đối chiếu nhanh).
#[derive(Debug, Clone, Default)]
pub struct Fnv1aBuildHasher;

pub struct Fnv1aHasher(u64);

impl Hasher for Fnv1aHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(FNV_PRIME);
        }
    }
}

impl BuildHasher for Fnv1aBuildHasher {
    type Hasher = Fnv1aHasher;

    fn build_hasher(&self) -> Self::Hasher {
        Fnv1aHasher(0xcbf2_9ce4_8422_2325)
    }
}

/// Bộ băm suy biến luôn trả về cùng một mã băm `0` để mô phỏng tấn công va chạm HashDoS.
#[derive(Debug, Clone, Default)]
pub struct CollidingBuildHasher;

pub struct CollidingHasher;

impl Hasher for CollidingHasher {
    fn finish(&self) -> u64 {
        0
    }

    fn write(&mut self, _bytes: &[u8]) {}
}

impl BuildHasher for CollidingBuildHasher {
    type Hasher = CollidingHasher;

    fn build_hasher(&self) -> Self::Hasher {
        CollidingHasher
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProbeSlot<K, V> {
    Empty,
    Occupied { key: K, value: V },
    Tombstone,
}

/// Bảng băm địa chỉ mở dùng dò tuyến tính (*Linear Probing*) có đánh dấu bia mộ (*Tombstone*)
/// và tự động tái băm khi vượt hệ số tải `75%`.
pub struct LinearProbingMap<K, V, S = Fnv1aBuildHasher> {
    slots: Vec<ProbeSlot<K, V>>,
    len: usize,
    tombstones: usize,
    build_hasher: S,
}

impl<K: Eq + Hash, V, S: BuildHasher> LinearProbingMap<K, V, S> {
    /// Tạo bảng băm mặc định với bộ băm `S::default()` và sức chứa ban đầu `8` ô.
    pub fn new() -> Self
    where
        S: Default,
    {
        Self::with_hasher(S::default())
    }

    /// Tạo bảng băm dùng `build_hasher` tùy chỉnh (sức chứa khởi tạo `8` ô là lũy thừa của 2).
    pub fn with_hasher(build_hasher: S) -> Self {
        let slots = std::iter::repeat_with(|| ProbeSlot::Empty)
            .take(8)
            .collect();
        Self {
            slots,
            len: 0,
            tombstones: 0,
            build_hasher,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn tombstone_count(&self) -> usize {
        self.tombstones
    }

    fn hash_index(&self, key: &K, cap: usize) -> usize {
        (self.build_hasher.hash_one(key) as usize) & (cap - 1)
    }

    fn rehash(&mut self, new_cap: usize) {
        let mut new_slots: Vec<ProbeSlot<K, V>> = std::iter::repeat_with(|| ProbeSlot::Empty)
            .take(new_cap)
            .collect();
        let old_slots = std::mem::take(&mut self.slots);
        self.tombstones = 0;

        for slot in old_slots {
            if let ProbeSlot::Occupied { key, value } = slot {
                let mut idx = self.hash_index(&key, new_cap);
                while matches!(new_slots[idx], ProbeSlot::Occupied { .. }) {
                    idx = (idx + 1) & (new_cap - 1);
                }
                new_slots[idx] = ProbeSlot::Occupied { key, value };
            }
        }
        self.slots = new_slots;
    }

    /// Chèn cặp `(key, value)` vào bảng. Nếu khóa đã tồn tại, ghi đè và trả về giá trị cũ.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        let cap = self.slots.len();
        if (self.len + self.tombstones + 1) * 4 > cap * 3 {
            let next_cap = if self.len * 2 >= cap { cap * 2 } else { cap };
            self.rehash(next_cap);
        }

        let cap = self.slots.len();
        let mut idx = self.hash_index(&key, cap);
        let mut first_tombstone: Option<usize> = None;

        loop {
            match &mut self.slots[idx] {
                ProbeSlot::Empty => {
                    let target_idx = match first_tombstone {
                        Some(t_idx) => {
                            self.tombstones -= 1;
                            t_idx
                        }
                        None => idx,
                    };
                    self.slots[target_idx] = ProbeSlot::Occupied { key, value };
                    self.len += 1;
                    return None;
                }
                ProbeSlot::Tombstone => {
                    if first_tombstone.is_none() {
                        first_tombstone = Some(idx);
                    }
                }
                ProbeSlot::Occupied {
                    key: existing_key,
                    value: existing_val,
                } => {
                    if existing_key == &key {
                        return Some(std::mem::replace(existing_val, value));
                    }
                }
            }
            idx = (idx + 1) & (cap - 1);
        }
    }

    /// Tra cứu giá trị theo khóa kèm số bước dò (*probe steps*) thực tế đã đi qua.
    pub fn get_with_probes(&self, key: &K) -> (Option<&V>, usize) {
        let cap = self.slots.len();
        let mut idx = self.hash_index(key, cap);
        let mut probes = 0;

        loop {
            probes += 1;
            match &self.slots[idx] {
                ProbeSlot::Empty => return (None, probes),
                ProbeSlot::Occupied { key: k, value } if k == key => return (Some(value), probes),
                ProbeSlot::Occupied { .. } | ProbeSlot::Tombstone => {
                    if probes >= cap {
                        return (None, probes);
                    }
                    idx = (idx + 1) & (cap - 1);
                }
            }
        }
    }

    /// Tra cứu tham chiếu tới giá trị theo khóa.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.get_with_probes(key).0
    }

    /// Xóa khóa khỏi bảng bằng cách thay bằng `Tombstone` để không làm đứt chuỗi dò các khóa sau.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let cap = self.slots.len();
        let mut idx = self.hash_index(key, cap);
        let mut visited = 0;

        while visited < cap {
            visited += 1;
            match &self.slots[idx] {
                ProbeSlot::Empty => return None,
                ProbeSlot::Occupied { key: k, .. } if k == key => {
                    let old = std::mem::replace(&mut self.slots[idx], ProbeSlot::Tombstone);
                    self.len -= 1;
                    self.tombstones += 1;
                    if let ProbeSlot::Occupied { value, .. } = old {
                        return Some(value);
                    }
                    unreachable!("ô vừa thay thế chắc chắn là Occupied");
                }
                ProbeSlot::Occupied { .. } | ProbeSlot::Tombstone => {
                    idx = (idx + 1) & (cap - 1);
                }
            }
        }
        None
    }
}

impl<K: Eq + Hash, V, S: BuildHasher> Default for LinearProbingMap<K, V, S>
where
    S: Default,
{
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 2. ĐỒ THỊ CHỈ SỐ: ĐỒ THỊ VÔ HƯỚNG (BFS) & ĐỒ THỊ CÓ HƯỚNG (KAHN TOPO SORT)
// ============================================================================

/// Cấu trúc đồ thị vô hướng dùng danh sách kề theo chỉ số `usize` (100% Safe Rust, không vòng `Rc`).
pub struct Graph {
    adjacency_list: Vec<Vec<usize>>,
    vertex_names: Vec<String>,
}

impl Graph {
    pub fn new() -> Self {
        Graph {
            adjacency_list: Vec::new(),
            vertex_names: Vec::new(),
        }
    }

    /// Thêm một đỉnh mới vào đồ thị và trả về chỉ số của đỉnh đó.
    pub fn add_vertex(&mut self, name: &str) -> usize {
        let index = self.vertex_names.len();
        self.vertex_names.push(name.to_string());
        self.adjacency_list.push(Vec::new());
        index
    }

    /// Thêm một cạnh nối hai chiều giữa hai đỉnh `u` và `v`.
    pub fn add_edge(&mut self, u: usize, v: usize) {
        if u < self.adjacency_list.len() && v < self.adjacency_list.len() {
            self.adjacency_list[u].push(v);
            if u != v {
                self.adjacency_list[v].push(u);
            }
        }
    }

    pub fn vertex_count(&self) -> usize {
        self.vertex_names.len()
    }

    pub fn vertex_name(&self, index: usize) -> &str {
        &self.vertex_names[index]
    }

    pub fn neighbors(&self, index: usize) -> Option<&[usize]> {
        self.adjacency_list.get(index).map(Vec::as_slice)
    }

    /// Thuật toán BFS tìm khoảng cách ngắn nhất (số cạnh) giữa `start` và `target`.
    pub fn bfs_shortest_distance(&self, start: usize, target: usize) -> Option<usize> {
        if start >= self.adjacency_list.len() || target >= self.adjacency_list.len() {
            return None;
        }

        let mut visited = vec![false; self.adjacency_list.len()];
        let mut queue: VecDeque<(usize, usize)> = VecDeque::new();

        // Đánh dấu `visited` NGAY KHI đẩy vào hàng đợi để tránh chèn trùng trên lưới dày đặc.
        visited[start] = true;
        queue.push_back((start, 0));

        while let Some((current, distance)) = queue.pop_front() {
            if current == target {
                return Some(distance);
            }
            for &neighbor in &self.adjacency_list[current] {
                if !visited[neighbor] {
                    visited[neighbor] = true;
                    queue.push_back((neighbor, distance + 1));
                }
            }
        }
        None
    }

    /// Thuật toán BFS truy vết toàn bộ lộ trình ngắn nhất từ `start` tới `target`.
    pub fn bfs_shortest_path(&self, start: usize, target: usize) -> Option<Vec<usize>> {
        let n = self.adjacency_list.len();
        if start >= n || target >= n {
            return None;
        }
        if start == target {
            return Some(vec![start]);
        }

        let mut visited = vec![false; n];
        let mut parent: Vec<Option<usize>> = vec![None; n];
        let mut queue = VecDeque::new();

        visited[start] = true;
        queue.push_back(start);

        while let Some(current) = queue.pop_front() {
            if current == target {
                let mut path = Vec::new();
                let mut cursor = Some(target);
                while let Some(node) = cursor {
                    path.push(node);
                    cursor = parent[node];
                }
                path.reverse();
                return Some(path);
            }
            for &neighbor in &self.adjacency_list[current] {
                if !visited[neighbor] {
                    visited[neighbor] = true;
                    parent[neighbor] = Some(current);
                    queue.push_back(neighbor);
                }
            }
        }
        None
    }

    /// Phân rã đồ thị thành danh sách các thành phần liên thông theo thứ tự chỉ số đỉnh tăng dần.
    pub fn connected_components(&self) -> Vec<Vec<usize>> {
        let n = self.adjacency_list.len();
        let mut visited = vec![false; n];
        let mut components = Vec::new();

        for start in 0..n {
            if visited[start] {
                continue;
            }
            let mut comp = Vec::new();
            let mut queue = VecDeque::new();
            visited[start] = true;
            queue.push_back(start);

            while let Some(u) = queue.pop_front() {
                comp.push(u);
                for &v in &self.adjacency_list[u] {
                    if !visited[v] {
                        visited[v] = true;
                        queue.push_back(v);
                    }
                }
            }
            comp.sort_unstable();
            components.push(comp);
        }
        components
    }
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

/// Lỗi phát hiện chu trình khi sắp xếp thứ tự phụ thuộc (Topological Sort).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleError {
    pub processed_count: usize,
    pub total_vertices: usize,
}

impl fmt::Display for CycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "phát hiện chu trình phụ thuộc: chỉ sắp xếp được {}/{} đỉnh",
            self.processed_count, self.total_vertices
        )
    }
}

impl std::error::Error for CycleError {}

/// Đồ thị có hướng (DAG) dùng danh sách kề chỉ số, hỗ trợ sắp xếp topo bằng thuật toán Kahn.
pub struct DirectedGraph {
    adj: Vec<Vec<usize>>,
    names: Vec<String>,
}

impl DirectedGraph {
    pub fn new() -> Self {
        Self {
            adj: Vec::new(),
            names: Vec::new(),
        }
    }

    pub fn add_vertex(&mut self, name: &str) -> usize {
        let idx = self.names.len();
        self.names.push(name.to_string());
        self.adj.push(Vec::new());
        idx
    }

    /// Thêm cạnh có hướng `from -> to` (`from` phải hoàn thành trước `to`).
    pub fn add_edge(&mut self, from: usize, to: usize) -> bool {
        if from < self.adj.len() && to < self.adj.len() {
            self.adj[from].push(to);
            true
        } else {
            false
        }
    }

    pub fn vertex_name(&self, index: usize) -> &str {
        &self.names[index]
    }

    /// Sắp xếp topo tất định theo thuật toán Kahn: sử dụng `BinaryHeap<Reverse<usize>>`
    /// để ưu tiên chỉ số nhỏ hơn khi nhiều đỉnh cùng có bậc vào bằng 0.
    pub fn topological_sort(&self) -> Result<Vec<usize>, CycleError> {
        let n = self.adj.len();
        let mut in_degree = vec![0usize; n];
        for neighbors in &self.adj {
            for &v in neighbors {
                in_degree[v] += 1;
            }
        }

        let mut ready = BinaryHeap::new();
        for (idx, &deg) in in_degree.iter().enumerate() {
            if deg == 0 {
                ready.push(Reverse(idx));
            }
        }

        let mut order = Vec::with_capacity(n);
        while let Some(Reverse(u)) = ready.pop() {
            order.push(u);
            for &v in &self.adj[u] {
                in_degree[v] -= 1;
                if in_degree[v] == 0 {
                    ready.push(Reverse(v));
                }
            }
        }

        if order.len() == n {
            Ok(order)
        } else {
            Err(CycleError {
                processed_count: order.len(),
                total_vertices: n,
            })
        }
    }
}

impl Default for DirectedGraph {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 3. UNION-FIND (DISJOINT SET UNION) VỚI NÉN ĐƯỜNG LẶP & HỢP THEO HẠNG
// ============================================================================

/// Cấu trúc quản lý các tập hợp rời rạc, đạt độ phức tạp khấu hao O(α(N)).
pub struct UnionFind {
    parent: Vec<usize>,
    rank: Vec<usize>,
    components: usize,
}

impl UnionFind {
    /// Khởi tạo `n` tập rời rạc, mỗi phần tử là gốc đại diện của chính nó.
    pub fn new(n: usize) -> Self {
        UnionFind {
            parent: (0..n).collect(),
            rank: vec![0; n],
            components: n,
        }
    }

    /// Tìm gốc đại diện của `x` bằng vòng lặp hai lượt (không đệ quy, tránh tràn ngăn xếp).
    pub fn find(&mut self, x: usize) -> usize {
        let mut root = x;
        while self.parent[root] != root {
            root = self.parent[root];
        }
        let mut curr = x;
        while self.parent[curr] != root {
            let next = self.parent[curr];
            self.parent[curr] = root;
            curr = next;
        }
        root
    }

    /// Hợp nhất hai tập chứa `x` và `y`. Trả về `false` nếu chúng đã chung một tập.
    pub fn union(&mut self, x: usize, y: usize) -> bool {
        let root_x = self.find(x);
        let root_y = self.find(y);
        if root_x == root_y {
            return false;
        }
        match self.rank[root_x].cmp(&self.rank[root_y]) {
            Ordering::Less => self.parent[root_x] = root_y,
            Ordering::Greater => self.parent[root_y] = root_x,
            Ordering::Equal => {
                self.parent[root_y] = root_x;
                self.rank[root_x] += 1;
            }
        }
        self.components -= 1;
        true
    }

    /// Kiểm tra `x` và `y` có thuộc cùng một thành phần liên thông hay không.
    pub fn connected(&mut self, x: usize, y: usize) -> bool {
        self.find(x) == self.find(y)
    }

    /// Trả về số lượng tập hợp rời rạc còn lại hiện tại.
    pub fn component_count(&self) -> usize {
        self.components
    }
}

// ============================================================================
// 4. ĐỒ THỊ CÓ TRỌNG SỐ (DIJKSTRA) & CÂY KHUNG NHỎ NHẤT (KRUSKAL MST)
// ============================================================================

/// Đồ thị có trọng số không âm biểu diễn bằng danh sách kề chỉ số.
pub struct WeightedGraph {
    adj: Vec<Vec<(usize, u64)>>,
}

impl WeightedGraph {
    pub fn new(n: usize) -> Self {
        WeightedGraph {
            adj: vec![Vec::new(); n],
        }
    }

    /// Thêm cạnh có hướng từ `u` đến `v` với trọng số không âm `w`.
    pub fn add_edge(&mut self, u: usize, v: usize, w: u64) {
        if u < self.adj.len() && v < self.adj.len() {
            self.adj[u].push((v, w));
        }
    }

    /// Thêm cạnh vô hướng giữa `u` và `v` với trọng số `w`.
    pub fn add_undirected_edge(&mut self, u: usize, v: usize, w: u64) {
        if u < self.adj.len() && v < self.adj.len() {
            self.adj[u].push((v, w));
            if u != v {
                self.adj[v].push((u, w));
            }
        }
    }

    /// Thuật toán Dijkstra tính khoảng cách ngắn nhất từ `start` tới mọi đỉnh trong O((V + E) log V).
    pub fn dijkstra(&self, start: usize) -> Vec<Option<u64>> {
        let n = self.adj.len();
        let mut dist: Vec<Option<u64>> = vec![None; n];
        if start >= n {
            return dist;
        }
        dist[start] = Some(0);

        let mut heap: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();
        heap.push(Reverse((0, start)));

        while let Some(Reverse((cost, u))) = heap.pop() {
            if let Some(d) = dist[u]
                && cost > d
            {
                continue;
            }

            for &(v, w) in &self.adj[u] {
                if let Some(new_dist) = cost.checked_add(w) {
                    let is_shorter = match dist[v] {
                        None => true,
                        Some(old) => new_dist < old,
                    };
                    if is_shorter {
                        dist[v] = Some(new_dist);
                        heap.push(Reverse((new_dist, v)));
                    }
                }
            }
        }

        dist
    }

    /// Thuật toán Dijkstra trả về đồng thời `(tổng_trọng_số, lộ_trình)` từ `start` đến `target`.
    pub fn dijkstra_path(&self, start: usize, target: usize) -> Option<(u64, Vec<usize>)> {
        let n = self.adj.len();
        if start >= n || target >= n {
            return None;
        }
        let mut dist: Vec<Option<u64>> = vec![None; n];
        let mut parent: Vec<Option<usize>> = vec![None; n];
        let mut heap: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();

        dist[start] = Some(0);
        heap.push(Reverse((0, start)));

        while let Some(Reverse((cost, u))) = heap.pop() {
            if u == target {
                let mut path = Vec::new();
                let mut cursor = Some(target);
                while let Some(node) = cursor {
                    path.push(node);
                    cursor = parent[node];
                }
                path.reverse();
                return Some((cost, path));
            }

            if let Some(d) = dist[u]
                && cost > d
            {
                continue;
            }

            for &(v, w) in &self.adj[u] {
                if let Some(new_dist) = cost.checked_add(w) {
                    let is_shorter = match dist[v] {
                        None => true,
                        Some(old) => new_dist < old,
                    };
                    if is_shorter {
                        dist[v] = Some(new_dist);
                        parent[v] = Some(u);
                        heap.push(Reverse((new_dist, v)));
                    }
                }
            }
        }
        None
    }
}

/// Cạnh có trọng số dùng cho thuật toán cây khung nhỏ nhất Kruskal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub u: usize,
    pub v: usize,
    pub weight: u64,
}

/// Tìm cây khung nhỏ nhất (hoặc rừng khung nhỏ nhất nếu đồ thị không liên thông)
/// bằng thuật toán Kruskal kết hợp `UnionFind` trong O(E log E).
pub fn kruskal_mst(num_vertices: usize, edges: &mut [Edge]) -> (u64, Vec<&Edge>) {
    edges.sort_by_key(|e| (e.weight, e.u, e.v));

    let mut uf = UnionFind::new(num_vertices);
    let mut total_weight: u64 = 0;
    let mut mst_edges: Vec<&Edge> = Vec::new();

    for edge in edges.iter() {
        if edge.u < num_vertices && edge.v < num_vertices && uf.union(edge.u, edge.v) {
            total_weight += edge.weight;
            mst_edges.push(edge);
        }
    }

    (total_weight, mst_edges)
}

// ============================================================================
// 5. TÌM KIẾM NHỊ PHÂN (`lower_bound`) & SẮP XẾP CỐT LÕI (`quicksort`, `mergesort`)
// ============================================================================

/// Tìm chỉ số đầu tiên `idx` trong lát cắt đã sắp xếp sao cho `slice[idx] >= target`
/// (hoặc `slice.len()` nếu mọi phần tử đều nhỏ hơn `target`).
/// Dùng nửa khoảng `[lo, hi)` và `lo + (hi - lo) / 2` để loại bỏ hoàn toàn lỗi tràn/âm chỉ số.
pub fn lower_bound<T: Ord>(slice: &[T], target: &T) -> usize {
    let mut lo = 0;
    let mut hi = slice.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if &slice[mid] < target {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Tìm kiếm nhị phân trả về vị trí khớp đầu tiên của `target` trong lát cắt tăng dần.
pub fn binary_search<T: Ord>(slice: &[T], target: &T) -> Option<usize> {
    let idx = lower_bound(slice, target);
    if idx < slice.len() && &slice[idx] == target {
        Some(idx)
    } else {
        None
    }
}

/// Đặt trung vị của 3 vị trí `(0, mid, len - 1)` lên đầu lát cắt `slice[0]`.
fn choose_median_of_three_pivot<T: Ord>(slice: &mut [T]) {
    let len = slice.len();
    let mid = len / 2;
    let last = len - 1;
    if slice[mid] < slice[0] {
        slice.swap(0, mid);
    }
    if slice[last] < slice[0] {
        slice.swap(0, last);
    }
    if slice[mid] < slice[last] {
        // Khi đó slice[0] <= slice[mid] < slice[last], đưa `mid` (trung vị) về vị trí 0
        slice.swap(0, mid);
    } else {
        // slice[0] <= slice[last] <= slice[mid], đưa `last` (trung vị) về vị trí 0
        slice.swap(0, last);
    }
}

/// Thuật toán Quicksort tại chỗ dùng phân vùng 3 chiều (`<`, `=`, `>`), chốt trung vị ba điểm
/// và luôn đệ quy vào nửa nhỏ hơn để giới hạn độ sâu ngăn xếp cuộc gọi ở O(log N).
pub fn quicksort<T: Ord>(mut data: &mut [T]) {
    while data.len() > 1 {
        if data.len() == 2 {
            if data[0] > data[1] {
                data.swap(0, 1);
            }
            return;
        }

        choose_median_of_three_pivot(data);

        // Bất biến phân vùng Dutch National Flag:
        // data[0..lt]      < pivot
        // data[lt..i]     == pivot (luôn chứa ít nhất 1 phần tử tại `lt`)
        // data[i..=gt]     chưa phân loại
        // data[gt + 1..]   > pivot
        let mut lt = 0;
        let mut i = 1;
        let mut gt = data.len() - 1;

        while i <= gt {
            match data[i].cmp(&data[lt]) {
                Ordering::Less => {
                    data.swap(lt, i);
                    lt += 1;
                    i += 1;
                }
                Ordering::Greater => {
                    data.swap(i, gt);
                    gt -= 1;
                }
                Ordering::Equal => {
                    i += 1;
                }
            }
        }

        let (left, rest) = data.split_at_mut(lt);
        let right = &mut rest[(gt - lt + 1)..];
        if left.len() < right.len() {
            quicksort(left);
            data = right;
        } else {
            quicksort(right);
            data = left;
        }
    }
}

/// Thuật toán sắp xếp trộn (*Mergesort*) bảo toàn thứ tự tương đối của các phần tử bằng nhau (*stable*),
/// cấp phát đúng một vùng đệm phụ duy nhất O(N) và đạt O(N log N) ở mọi trường hợp.
pub fn mergesort<T: Ord + Clone>(data: &mut [T]) {
    if data.len() <= 1 {
        return;
    }
    let mut scratch = data.to_vec();
    mergesort_with_scratch(data, &mut scratch);
}

fn mergesort_with_scratch<T: Ord + Clone>(data: &mut [T], scratch: &mut [T]) {
    let n = data.len();
    if n <= 1 {
        return;
    }
    let mid = n / 2;
    mergesort_with_scratch(&mut data[..mid], &mut scratch[..mid]);
    mergesort_with_scratch(&mut data[mid..], &mut scratch[mid..]);

    scratch[..n].clone_from_slice(data);
    let (left, right) = scratch[..n].split_at(mid);
    let (mut i, mut j, mut k) = (0, 0, 0);

    while i < left.len() && j < right.len() {
        if left[i] <= right[j] {
            data[k] = left[i].clone();
            i += 1;
        } else {
            data[k] = right[j].clone();
            j += 1;
        }
        k += 1;
    }
    while i < left.len() {
        data[k] = left[i].clone();
        i += 1;
        k += 1;
    }
    while j < right.len() {
        data[k] = right[j].clone();
        j += 1;
        k += 1;
    }
}

// ============================================================================
// 6. CHƯƠNG TRÌNH MINH HỌA CHỦ ĐẠO
// ============================================================================

fn main() {
    println!("====================================================================");
    println!(" CHƯƠNG 30: BẢNG BĂM, ĐỒ THỊ, TÌM KIẾM NHỊ PHÂN & SẮP XẾP CỐT LÕI");
    println!("====================================================================");

    // 1. Bảng băm: Entry API, Top-K, Hash Join & LinearProbingMap vs HashDoS
    println!("[1] Bảng băm: Entry API, Hash Join & Địa chỉ mở LinearProbingMap:");
    let text = "học rust thật vui học lập trình rust thật tuyệt vời rust";
    let frequencies = word_frequencies(text);
    let top2 = top_k_frequent(text, 2);
    println!(
        "    - Tần suất 'rust'={}, top-2={top2:?}",
        frequencies["rust"]
    );

    let users = [(1, "An"), (2, "Bình"), (3, "Chi")];
    let orders = [(1, "Sách Rust"), (1, "Bàn phím"), (3, "Màn hình")];
    let joined = hash_join(&users, &orders);
    println!(
        "    - Hash Join user-order thu được {} bản ghi",
        joined.len()
    );

    let mut fnv_map: LinearProbingMap<String, usize, Fnv1aBuildHasher> = LinearProbingMap::new();
    let mut dos_map: LinearProbingMap<String, usize, CollidingBuildHasher> =
        LinearProbingMap::new();
    for i in 0..6 {
        let key = format!("khóa-{i}");
        fnv_map.insert(key.clone(), i * 10);
        dos_map.insert(key, i * 10);
    }
    let (_, fnv_probes) = fnv_map.get_with_probes(&String::from("khóa-5"));
    let (dos_val, dos_probes) = {
        let (val, probes) = dos_map.get_with_probes(&String::from("khóa-5"));
        (val.copied(), probes)
    };
    dos_map.remove(&String::from("khóa-2"));
    println!(
        "    - Dò 'khóa-5': FNV-1a tốn {fnv_probes} bước, HashDoS tốn {dos_probes} bước (val={dos_val:?}); tombstones={}, len={}, cap={}, empty={}",
        dos_map.tombstone_count(),
        dos_map.len(),
        dos_map.capacity(),
        dos_map.is_empty()
    );
    assert_eq!(dos_map.get(&String::from("khóa-5")), Some(&50));

    // 2. Đồ thị vô hướng (BFS lộ trình & thành phần liên thông) + Đồ thị có hướng (Kahn Topo Sort)
    println!("\n[2] Đồ thị chỉ số: BFS lộ trình, liên thông & Sắp xếp Topo (Kahn):");
    let mut net = Graph::new();
    let an = net.add_vertex("An");
    let binh = net.add_vertex("Bình");
    let chi = net.add_vertex("Chi");
    let dung = net.add_vertex("Dũng");
    let hoa = net.add_vertex("Hoa");
    net.add_edge(an, binh);
    net.add_edge(binh, chi);
    net.add_edge(chi, dung);
    net.add_edge(an, dung);
    let dist = net.bfs_shortest_distance(an, chi);
    let path = net.bfs_shortest_path(an, chi).unwrap();
    let comps = net.connected_components();
    println!(
        "    - Tổng {} đỉnh; kề của '{}'={:?}; An->Chi={dist:?}, path={path:?}, components={comps:?}",
        net.vertex_count(),
        net.vertex_name(an),
        net.neighbors(an)
    );
    assert_eq!(net.bfs_shortest_distance(an, hoa), None);

    let mut dag = DirectedGraph::new();
    let core = dag.add_vertex("core");
    let parser = dag.add_vertex("parser");
    let cli = dag.add_vertex("cli");
    dag.add_edge(core, parser);
    dag.add_edge(parser, cli);
    let build_order: Vec<&str> = dag
        .topological_sort()
        .expect("DAG không chu trình")
        .into_iter()
        .map(|idx| dag.vertex_name(idx))
        .collect();
    println!("    - Thứ tự biên dịch Topo: {build_order:?}");

    // 3. Union-Find, Dijkstra lộ trình & Kruskal MST
    println!("\n[3] Union-Find, Dijkstra & Kruskal MST:");
    let mut uf = UnionFind::new(4);
    uf.union(0, 1);
    uf.union(2, 3);
    println!(
        "    - UnionFind: 0-1={}, 0-2={}, số cụm={}",
        uf.connected(0, 1),
        uf.connected(0, 2),
        uf.component_count()
    );

    let mut wgraph = WeightedGraph::new(4);
    wgraph.add_undirected_edge(0, 1, 4);
    wgraph.add_edge(0, 2, 1);
    wgraph.add_edge(2, 1, 2);
    wgraph.add_edge(1, 3, 1);
    let all_dist = wgraph.dijkstra(0);
    let best_route = wgraph.dijkstra_path(0, 3);
    println!("    - Dijkstra từ 0: all={all_dist:?}, route 0->3={best_route:?}");

    let mut cables = vec![
        Edge {
            u: 0,
            v: 1,
            weight: 10,
        },
        Edge {
            u: 0,
            v: 2,
            weight: 6,
        },
        Edge {
            u: 0,
            v: 3,
            weight: 5,
        },
        Edge {
            u: 2,
            v: 3,
            weight: 4,
        },
    ];
    let (mst_cost, mst_edges) = kruskal_mst(4, &mut cables);
    println!(
        "    - Kruskal MST: tổng chi phí={mst_cost}, số cạnh={}",
        mst_edges.len()
    );

    // 4. Tìm kiếm nhị phân & Sắp xếp (Quicksort 3 chiều vs Mergesort ổn định)
    println!("\n[4] Tìm kiếm nhị phân, Quicksort 3 chiều & Mergesort ổn định:");
    let sorted = [10, 20, 20, 20, 35, 50];
    let lb = lower_bound(&sorted, &20);
    let found = binary_search(&sorted, &35);
    println!("    - lower_bound(20)={lb}, binary_search(35)={found:?}");

    let mut q_arr = [42, 12, 88, 5, 63, 19, 77, 3, 19, 19];
    quicksort(&mut q_arr);
    let mut m_arr = [42, 12, 88, 5, 63, 19, 77, 3, 19, 19];
    mergesort(&mut m_arr);
    assert_eq!(q_arr, m_arr);
    println!("    - Quicksort & Mergesort khớp nhau: {q_arr:?}");
}

// ============================================================================
// 7. BỘ KIỂM THỬ ĐƠN VỊ TẤT ĐỊNH (25 UNIT TESTS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_word_frequencies_and_top_k_deterministic_ties() {
        let freq = word_frequencies("Rust rust an toàn rust an");
        assert_eq!(freq.get("rust"), Some(&3));
        assert_eq!(freq.get("an"), Some(&2));
        assert_eq!(freq.get("không-có"), None);

        // "b" và "a" đều xuất hiện 2 lần -> ưu tiên thứ tự từ điển ("a" trước "b")
        let top = top_k_frequent("b a c b a", 2);
        assert_eq!(top, vec![("a".to_string(), 2), ("b".to_string(), 2)]);
    }

    #[test]
    fn test_02_hash_join_matches_inner_join_and_handles_duplicates() {
        let left = vec![(1, "An"), (2, "Bình"), (4, "Dũng")];
        let right = vec![(1, 100), (1, 200), (3, 300), (2, 400)];
        let joined = hash_join(&left, &right);
        assert_eq!(
            joined,
            vec![(&1, &"An", &100), (&1, &"An", &200), (&2, &"Bình", &400),]
        );
    }

    #[test]
    fn test_03_linear_probing_insert_overwrite_and_resize() {
        let mut map: LinearProbingMap<i32, String> = LinearProbingMap::new();
        assert_eq!(map.capacity(), 8);
        assert!(map.is_empty());

        for i in 0..20 {
            assert_eq!(map.insert(i, format!("v-{i}")), None);
        }
        assert_eq!(map.len(), 20);
        assert!(map.capacity() >= 32);
        assert_eq!(
            map.insert(5, String::from("updated")),
            Some(String::from("v-5"))
        );
        assert_eq!(map.get(&5), Some(&String::from("updated")));
        assert_eq!(map.get(&999), None);
    }

    #[test]
    fn test_04_linear_probing_tombstone_preserves_chain_and_reclaims_space() {
        // Dùng CollidingBuildHasher ép mọi khóa băm vào đúng cùng một ô 0!
        let mut map: LinearProbingMap<&str, i32, CollidingBuildHasher> = LinearProbingMap::new();
        map.insert("a", 1);
        map.insert("b", 2);
        map.insert("c", 3);

        // Xóa "b" ở giữa chuỗi dò: "c" phía sau vẫn phải tìm thấy được nhờ Tombstone!
        assert_eq!(map.remove(&"b"), Some(2));
        assert_eq!(map.tombstone_count(), 1);
        assert_eq!(map.get(&"c"), Some(&3));
        assert_eq!(map.get(&"b"), None);

        // Chèn khóa mới tái sử dụng được ô Tombstone
        assert_eq!(map.insert("d", 4), None);
        assert_eq!(map.tombstone_count(), 0);
        assert_eq!(map.get(&"d"), Some(&4));
    }

    #[test]
    fn test_05_hashdos_degradation_demonstration() {
        let mut good: LinearProbingMap<usize, usize, Fnv1aBuildHasher> = LinearProbingMap::new();
        let mut bad: LinearProbingMap<usize, usize, CollidingBuildHasher> = LinearProbingMap::new();
        for i in 0..40 {
            good.insert(i, i);
            bad.insert(i, i);
        }
        let (v_good, probes_good) = good.get_with_probes(&39);
        let (v_bad, probes_bad) = bad.get_with_probes(&39);
        assert_eq!(v_good, Some(&39));
        assert_eq!(v_bad, Some(&39));
        assert!(
            probes_bad >= 35,
            "tấn công va chạm phải ép dò tuyến tính O(N)"
        );
        assert!(probes_good < probes_bad);
    }

    #[test]
    fn test_06_linear_probing_repeated_delete_insert_does_not_leak_tombstones() {
        let mut map: LinearProbingMap<usize, usize> = LinearProbingMap::new();
        for i in 0..100 {
            map.insert(i, i);
            assert_eq!(map.remove(&i), Some(i));
        }
        assert!(map.is_empty());
        assert!(
            map.capacity() <= 16,
            "tái băm phải dọn sạch tombstone mà không phình mảng"
        );
    }

    #[test]
    fn test_07_bfs_shortest_distance_and_path_reconstruction() {
        let mut g = Graph::new();
        let a = g.add_vertex("A");
        let b = g.add_vertex("B");
        let c = g.add_vertex("C");
        let d = g.add_vertex("D");
        let e = g.add_vertex("E");
        g.add_edge(a, b);
        g.add_edge(b, c);
        g.add_edge(c, e);
        g.add_edge(a, d);
        g.add_edge(d, e);

        assert_eq!(g.bfs_shortest_distance(a, e), Some(2));
        assert_eq!(g.bfs_shortest_path(a, e), Some(vec![a, d, e]));
        assert_eq!(g.bfs_shortest_path(a, a), Some(vec![a]));
        assert_eq!(g.bfs_shortest_distance(a, 99), None);
    }

    #[test]
    fn test_08_bfs_reports_no_path_and_finds_connected_components() {
        let mut g = Graph::new();
        let a = g.add_vertex("A");
        let b = g.add_vertex("B");
        let c = g.add_vertex("C");
        let d = g.add_vertex("D");
        g.add_edge(a, b);
        g.add_edge(c, d);

        assert_eq!(g.bfs_shortest_distance(a, c), None);
        assert_eq!(g.bfs_shortest_path(a, c), None);
        assert_eq!(g.connected_components(), vec![vec![a, b], vec![c, d]]);
    }

    #[test]
    fn test_09_directed_graph_topological_sort_happy_path() {
        let mut dag = DirectedGraph::new();
        let v0 = dag.add_vertex("libc");
        let v1 = dag.add_vertex("alloc");
        let v2 = dag.add_vertex("std");
        let v3 = dag.add_vertex("app");
        assert!(dag.add_edge(v0, v1));
        assert!(dag.add_edge(v1, v2));
        assert!(dag.add_edge(v2, v3));
        assert!(!dag.add_edge(v0, 99));

        assert_eq!(dag.topological_sort(), Ok(vec![v0, v1, v2, v3]));
    }

    #[test]
    fn test_10_directed_graph_topological_sort_detects_cycle() {
        let mut dag = DirectedGraph::new();
        let a = dag.add_vertex("A");
        let b = dag.add_vertex("B");
        let c = dag.add_vertex("C");
        dag.add_edge(a, b);
        dag.add_edge(b, c);
        dag.add_edge(c, b); // Chu trình B <-> C

        let err = dag.topological_sort().unwrap_err();
        assert_eq!(
            err,
            CycleError {
                processed_count: 1,
                total_vertices: 3
            }
        );
        assert!(err.to_string().contains("1/3"));
    }

    #[test]
    fn test_11_union_find_connectivity_and_component_count() {
        let mut uf = UnionFind::new(5);
        assert_eq!(uf.component_count(), 5);
        assert!(uf.union(0, 1));
        assert!(uf.union(2, 3));
        assert_eq!(uf.component_count(), 3);
        assert!(!uf.union(0, 1));
        assert!(uf.connected(0, 1));
        assert!(!uf.connected(0, 2));

        assert!(uf.union(1, 3));
        assert_eq!(uf.component_count(), 2);
        assert!(uf.connected(0, 2));
        assert!(!uf.connected(0, 4));
    }

    #[test]
    fn test_12_union_find_deep_chain_iterative_path_compression() {
        let n = 5_000;
        let mut uf = UnionFind::new(n);
        for i in 1..n {
            uf.union(i - 1, i);
        }
        assert_eq!(uf.component_count(), 1);
        assert!(uf.connected(0, n - 1));
    }

    #[test]
    fn test_13_dijkstra_shortest_distance_and_path() {
        let mut g = WeightedGraph::new(4);
        g.add_edge(0, 1, 4);
        g.add_edge(0, 2, 1);
        g.add_edge(2, 1, 2);
        g.add_edge(1, 3, 1);
        g.add_edge(2, 3, 5);

        let dist = g.dijkstra(0);
        assert_eq!(dist, vec![Some(0), Some(3), Some(1), Some(4)]);
        assert_eq!(g.dijkstra_path(0, 3), Some((4, vec![0, 2, 1, 3])));
        assert_eq!(g.dijkstra_path(3, 0), None);
    }

    #[test]
    fn test_14_dijkstra_edge_cases_and_overflow_safety() {
        let mut g = WeightedGraph::new(3);
        g.add_edge(0, 1, u64::MAX);
        g.add_edge(1, 2, 10);
        // Cạnh 0->1 đã đạt u64::MAX nên phép cộng sang 2 phải bị bỏ qua an toàn thay vì tràn!
        let dist = g.dijkstra(0);
        assert_eq!(dist[0], Some(0));
        assert_eq!(dist[1], Some(u64::MAX));
        assert_eq!(dist[2], None);
        assert!(g.dijkstra(99).iter().all(Option::is_none));
    }

    #[test]
    fn test_15_kruskal_mst_and_disconnected_forest() {
        let mut edges = vec![
            Edge {
                u: 0,
                v: 1,
                weight: 1,
            },
            Edge {
                u: 1,
                v: 2,
                weight: 2,
            },
            Edge {
                u: 2,
                v: 3,
                weight: 3,
            },
            Edge {
                u: 0,
                v: 3,
                weight: 4,
            },
            Edge {
                u: 0,
                v: 2,
                weight: 10,
            },
        ];
        let (total, mst) = kruskal_mst(4, &mut edges);
        assert_eq!(total, 6);
        assert_eq!(mst.len(), 3);

        let mut forest_edges = vec![
            Edge {
                u: 0,
                v: 1,
                weight: 5,
            },
            Edge {
                u: 2,
                v: 3,
                weight: 7,
            },
        ];
        let (forest_total, forest) = kruskal_mst(4, &mut forest_edges);
        assert_eq!(forest_total, 12);
        assert_eq!(forest.len(), 2);
    }

    #[test]
    fn test_16_lower_bound_and_binary_search_boundaries() {
        let empty: [i32; 0] = [];
        assert_eq!(lower_bound(&empty, &10), 0);
        assert_eq!(binary_search(&empty, &10), None);

        let arr = [2, 4, 4, 4, 8, 12];
        assert_eq!(lower_bound(&arr, &1), 0);
        assert_eq!(lower_bound(&arr, &4), 1);
        assert_eq!(lower_bound(&arr, &5), 4);
        assert_eq!(lower_bound(&arr, &99), 6);

        assert_eq!(binary_search(&arr, &2), Some(0));
        assert_eq!(binary_search(&arr, &4), Some(1));
        assert_eq!(binary_search(&arr, &12), Some(5));
        assert_eq!(binary_search(&arr, &7), None);
    }

    #[test]
    fn test_17_quicksort_matches_std_sort_on_mixed_inputs() {
        let mut a = vec![5, 2, 9, 1, 5, 6, 3, 3, 8, -4, 0, 99, -12];
        let mut b = a.clone();
        quicksort(&mut a);
        b.sort();
        assert_eq!(a, b);
    }

    #[test]
    fn test_18_quicksort_handles_adversarial_sorted_reversed_and_all_equal() {
        let mut empty: Vec<i32> = vec![];
        quicksort(&mut empty);
        assert!(empty.is_empty());

        let mut single = vec![42];
        quicksort(&mut single);
        assert_eq!(single, vec![42]);

        // Mảng lớn đã sắp xếp xuôi, ngược và toàn phần tử giống hệt nhau — không sập ngăn xếp!
        let mut sorted: Vec<i32> = (0..10_000).collect();
        quicksort(&mut sorted);
        assert_eq!(sorted, (0..10_000).collect::<Vec<i32>>());

        let mut reversed: Vec<i32> = (0..10_000).rev().collect();
        quicksort(&mut reversed);
        assert_eq!(reversed, (0..10_000).collect::<Vec<i32>>());

        let mut all_equal = vec![7; 10_000];
        quicksort(&mut all_equal);
        assert_eq!(all_equal, vec![7; 10_000]);
    }

    #[test]
    fn test_19_mergesort_is_stable_on_tied_keys() {
        #[derive(Debug, Clone, PartialEq, Eq)]
        struct Record {
            score: u32,
            order: usize,
        }
        impl Ord for Record {
            fn cmp(&self, other: &Self) -> Ordering {
                self.score.cmp(&other.score)
            }
        }
        impl PartialOrd for Record {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }

        let mut records = vec![
            Record { score: 2, order: 0 },
            Record { score: 1, order: 1 },
            Record { score: 2, order: 2 },
            Record { score: 1, order: 3 },
            Record { score: 2, order: 4 },
        ];
        mergesort(&mut records);
        let orders: Vec<usize> = records.iter().map(|r| r.order).collect();
        assert_eq!(orders, vec![1, 3, 0, 2, 4]);
    }

    #[test]
    fn test_20_mergesort_matches_std_sort_and_handles_empty_single() {
        let mut empty: Vec<i32> = vec![];
        mergesort(&mut empty);
        assert!(empty.is_empty());

        let mut two = vec![9, 1];
        mergesort(&mut two);
        assert_eq!(two, vec![1, 9]);

        let mut data: Vec<i32> = (0..500).map(|i| (i * 73 + 19) % 101).collect();
        let mut expected = data.clone();
        mergesort(&mut data);
        expected.sort();
        assert_eq!(data, expected);
    }

    #[test]
    fn test_21_quicksort_works_on_non_clone_ord_types() {
        #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
        struct NonCloneKey(u32);

        let mut items = vec![
            NonCloneKey(5),
            NonCloneKey(1),
            NonCloneKey(3),
            NonCloneKey(1),
            NonCloneKey(2),
        ];
        quicksort(&mut items);
        assert_eq!(
            items,
            vec![
                NonCloneKey(1),
                NonCloneKey(1),
                NonCloneKey(2),
                NonCloneKey(3),
                NonCloneKey(5),
            ]
        );
    }

    #[test]
    fn test_22_directed_graph_empty_and_diamond_topo_deterministic() {
        let empty = DirectedGraph::new();
        assert_eq!(empty.topological_sort(), Ok(vec![]));

        let mut dag = DirectedGraph::new();
        let a = dag.add_vertex("a");
        let b = dag.add_vertex("b");
        let c = dag.add_vertex("c");
        let d = dag.add_vertex("d");
        dag.add_edge(a, b);
        dag.add_edge(a, c);
        dag.add_edge(b, d);
        dag.add_edge(c, d);
        // Khi `b` (1) và `c` (2) cùng sẵn sàng, BinaryHeap<Reverse<usize>> luôn chọn 1 trước 2
        assert_eq!(dag.topological_sort(), Ok(vec![a, b, c, d]));
    }

    #[test]
    fn test_23_graph_bounds_and_self_loop_safety() {
        let mut g = Graph::new();
        let a = g.add_vertex("A");
        g.add_edge(a, a);
        g.add_edge(a, 42); // Bị bỏ qua an toàn, không hoảng loạn
        assert_eq!(g.vertex_count(), 1);
        assert_eq!(g.neighbors(a), Some(&[a][..]));
        assert_eq!(g.neighbors(99), None);
        assert_eq!(g.bfs_shortest_distance(a, a), Some(0));
    }

    #[test]
    fn test_24_weighted_graph_undirected_and_out_of_bounds_safety() {
        let mut g = WeightedGraph::new(3);
        g.add_undirected_edge(0, 1, 7);
        g.add_undirected_edge(1, 2, 3);
        g.add_edge(0, 99, 1); // Bị bỏ qua an toàn

        assert_eq!(g.dijkstra_path(2, 0), Some((10, vec![2, 1, 0])));
        assert_eq!(g.dijkstra_path(0, 99), None);
    }

    #[test]
    fn test_25_hash_join_empty_relations_and_top_k_zero() {
        let left: Vec<(i32, &str)> = vec![(1, "A")];
        let empty_right: Vec<(i32, &str)> = vec![];
        assert!(hash_join(&left, &empty_right).is_empty());
        assert!(hash_join(&empty_right, &left).is_empty());
        assert!(top_k_frequent("rust rust", 0).is_empty());
        assert!(top_k_frequent("", 5).is_empty());
    }
}
