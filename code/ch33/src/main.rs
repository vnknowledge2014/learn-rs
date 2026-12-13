#![forbid(unsafe_code)]

use std::fmt;

/// Kích thước trang vật lý mặc định của cơ sở dữ liệu (4KB).
pub const DEFAULT_PAGE_SIZE: usize = 4096;

/// Số khóa tối đa mặc định của một nút trước khi phân tách
/// (cố ý nhỏ để quan sát tách/vay/gộp nút; sản xuất dùng hàng trăm).
pub const NODE_CAPACITY: usize = 3;

/// Mã định danh của một nút trong kho trang — tương ứng `page_id` trên đĩa.
pub type NodeId = usize;

/// Lỗi tầng cấu trúc chỉ mục B-Tree và B+ Tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BTreeError {
    InvalidMaxKeys { min: usize, got: usize },
    InvalidPageGeometry(&'static str),
    InvalidFillFactor { pct: usize },
    UnsortedBulkData { index: usize },
    DuplicateBulkKey { index: usize },
}

impl fmt::Display for BTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMaxKeys { min, got } => {
                write!(f, "max_keys phải >= {min}, nhận được {got}")
            }
            Self::InvalidPageGeometry(msg) => write!(f, "Hình học trang không hợp lệ: {msg}"),
            Self::InvalidFillFactor { pct } => {
                write!(f, "fill_pct phải nằm trong 1..=100, nhận được {pct}")
            }
            Self::UnsortedBulkData { index } => {
                write!(f, "dữ liệu nạp hàng loạt không tăng dần tại chỉ số {index}")
            }
            Self::DuplicateBulkKey { index } => {
                write!(f, "trùng khóa nạp hàng loạt tại chỉ số {index}")
            }
        }
    }
}

impl std::error::Error for BTreeError {}

/// Thông số hình học của một trang đĩa cố định dùng để ước lượng hệ số phân nhánh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageGeometry {
    pub page_size: usize,
    pub header_bytes: usize,
    pub key_bytes: usize,
    pub ptr_bytes: usize,
    pub payload_bytes: usize,
}

/// Báo cáo hệ số phân nhánh và chiều cao lý thuyết cho `N` bản ghi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapacityReport {
    pub btree_order: usize,
    pub bplus_internal_fanout: usize,
    pub bplus_leaf_capacity: usize,
    pub bst_height_for_n: usize,
    pub btree_height_for_n: usize,
    pub bplus_height_for_n: usize,
}

impl PageGeometry {
    /// Khởi tạo và kiểm chứng tính hợp lệ của thông số trang đĩa.
    pub fn new(
        page_size: usize,
        header_bytes: usize,
        key_bytes: usize,
        ptr_bytes: usize,
        payload_bytes: usize,
    ) -> Result<Self, BTreeError> {
        let Some(usable) = page_size.checked_sub(header_bytes) else {
            return Err(BTreeError::InvalidPageGeometry(
                "header_bytes vượt quá page_size",
            ));
        };
        if key_bytes == 0 || ptr_bytes == 0 {
            return Err(BTreeError::InvalidPageGeometry(
                "key_bytes và ptr_bytes phải > 0",
            ));
        }
        let Some(entry_space) = usable.checked_sub(ptr_bytes) else {
            return Err(BTreeError::InvalidPageGeometry(
                "không đủ chỗ cho một con trỏ trang",
            ));
        };
        let bplus_internal_keys = entry_space / (key_bytes + ptr_bytes);
        let btree_internal_keys = entry_space / (key_bytes + payload_bytes + ptr_bytes);
        let bplus_leaf_keys = entry_space / (key_bytes + payload_bytes);
        if bplus_internal_keys < 2 || btree_internal_keys < 2 || bplus_leaf_keys < 2 {
            return Err(BTreeError::InvalidPageGeometry(
                "trang quá nhỏ để chứa tối thiểu 2 khóa mỗi nút",
            ));
        }
        Ok(Self {
            page_size,
            header_bytes,
            key_bytes,
            ptr_bytes,
            payload_bytes,
        })
    }

    /// Phân tích hệ số phân nhánh và chiều cao cần thiết cho `record_count` bản ghi.
    pub fn analyze(&self, record_count: u64) -> CapacityReport {
        let usable = self.page_size - self.header_bytes;
        let entry_space = usable - self.ptr_bytes;

        let bplus_internal_keys = entry_space / (self.key_bytes + self.ptr_bytes);
        let bplus_internal_fanout = bplus_internal_keys + 1;
        let bplus_leaf_capacity = entry_space / (self.key_bytes + self.payload_bytes);

        let btree_internal_keys =
            entry_space / (self.key_bytes + self.payload_bytes + self.ptr_bytes);
        let btree_order = btree_internal_keys + 1;

        CapacityReport {
            btree_order,
            bplus_internal_fanout,
            bplus_leaf_capacity,
            bst_height_for_n: bst_height(record_count),
            btree_height_for_n: btree_height(record_count, btree_order),
            bplus_height_for_n: bplus_height(
                record_count,
                bplus_internal_fanout,
                bplus_leaf_capacity,
            ),
        }
    }
}

fn bst_height(n: u64) -> usize {
    if n == 0 {
        return 0;
    }
    let mut h = 1usize;
    let mut cap = 1u128;
    while cap < n as u128 {
        cap = cap.saturating_mul(2).saturating_add(1);
        h += 1;
    }
    h
}

fn btree_height(n: u64, order: usize) -> usize {
    if n == 0 {
        return 1;
    }
    let mut h = 1usize;
    let mut pow = order as u128;
    while pow.saturating_sub(1) < n as u128 {
        pow = pow.saturating_mul(order as u128);
        h += 1;
    }
    h
}

fn bplus_height(n: u64, fanout: usize, leaf_cap: usize) -> usize {
    let mut h = 1usize;
    let mut cap = leaf_cap as u128;
    while cap < n as u128 {
        cap = cap.saturating_mul(fanout as u128);
        h += 1;
    }
    h
}

/// Thống kê số trang và phép so sánh đã chạm trong một truy vấn chỉ mục.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LookupStats {
    pub internal_hops: usize,
    pub leaf_hops: usize,
    pub comparisons: usize,
}

impl LookupStats {
    pub const fn total_pages(&self) -> usize {
        self.internal_hops + self.leaf_hops
    }
}

/// Một nút trong cây B-Tree truyền thống: cả nút trong lẫn nút lá đều mang dữ liệu `V`.
#[derive(Debug, Clone)]
pub struct ClassicBNode<K, V> {
    pub keys: Vec<K>,
    pub values: Vec<V>,
    pub children: Vec<NodeId>,
}

/// Cây B-Tree truyền thống (dùng kho trang chỉ số `NodeId`) để đối chiếu với B+ Tree.
#[derive(Debug, Clone)]
pub struct ClassicBTree<K, V> {
    nodes: Vec<ClassicBNode<K, V>>,
    root: NodeId,
    len: usize,
    max_keys: usize,
}

impl<K: Ord + Clone, V: Clone> ClassicBTree<K, V> {
    pub fn new() -> Self {
        Self::with_max_keys(NODE_CAPACITY).expect("NODE_CAPACITY >= 3 luôn hợp lệ")
    }

    pub fn with_max_keys(max_keys: usize) -> Result<Self, BTreeError> {
        if max_keys < 3 {
            return Err(BTreeError::InvalidMaxKeys {
                min: 3,
                got: max_keys,
            });
        }
        Ok(Self {
            nodes: vec![ClassicBNode {
                keys: Vec::new(),
                values: Vec::new(),
                children: Vec::new(),
            }],
            root: 0,
            len: 0,
            max_keys,
        })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn root_id(&self) -> NodeId {
        self.root
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn node(&self, id: NodeId) -> &ClassicBNode<K, V> {
        &self.nodes[id]
    }

    pub fn height(&self) -> usize {
        let mut h = 1;
        let mut id = self.root;
        while let Some(&first_child) = self.nodes[id].children.first() {
            id = first_child;
            h += 1;
        }
        h
    }

    /// Tìm kiếm điểm; trả về sớm ngay khi bắt gặp khóa tại nút trong ở tầng cao.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.get_with_stats(key).0
    }

    pub fn get_with_stats(&self, key: &K) -> (Option<&V>, LookupStats) {
        let mut stats = LookupStats::default();
        let mut id = self.root;
        loop {
            let node = &self.nodes[id];
            let is_leaf = node.children.is_empty();
            if is_leaf {
                stats.leaf_hops += 1;
            } else {
                stats.internal_hops += 1;
            }
            stats.comparisons += count_bsearch_steps(node.keys.len());
            match node.keys.binary_search(key) {
                Ok(idx) => return (Some(&node.values[idx]), stats),
                Err(idx) => {
                    if is_leaf {
                        return (None, stats);
                    }
                    id = node.children[idx];
                }
            }
        }
    }

    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        let (old, split) = self.insert_rec(self.root, key, value);
        if let Some((sep_k, sep_v, right)) = split {
            self.nodes.push(ClassicBNode {
                keys: vec![sep_k],
                values: vec![sep_v],
                children: vec![self.root, right],
            });
            self.root = self.nodes.len() - 1;
        }
        if old.is_none() {
            self.len += 1;
        }
        old
    }

    fn insert_rec(&mut self, id: NodeId, key: K, value: V) -> (Option<V>, Option<(K, V, NodeId)>) {
        enum Action {
            Update(usize),
            InsertAtLeaf(usize),
            Descend(usize, NodeId),
        }

        let action = match self.nodes[id].keys.binary_search(&key) {
            Ok(idx) => Action::Update(idx),
            Err(idx) => {
                if self.nodes[id].children.is_empty() {
                    Action::InsertAtLeaf(idx)
                } else {
                    Action::Descend(idx, self.nodes[id].children[idx])
                }
            }
        };

        let old = match action {
            Action::Update(idx) => {
                let old = std::mem::replace(&mut self.nodes[id].values[idx], value);
                return (Some(old), None);
            }
            Action::InsertAtLeaf(idx) => {
                self.nodes[id].keys.insert(idx, key);
                self.nodes[id].values.insert(idx, value);
                None
            }
            Action::Descend(idx, child_id) => {
                let (old, split) = self.insert_rec(child_id, key, value);
                let Some((sep_k, sep_v, right)) = split else {
                    return (old, None);
                };
                self.nodes[id].keys.insert(idx, sep_k);
                self.nodes[id].values.insert(idx, sep_v);
                self.nodes[id].children.insert(idx + 1, right);
                old
            }
        };

        if self.nodes[id].keys.len() > self.max_keys {
            (old, Some(self.split_node(id)))
        } else {
            (old, None)
        }
    }

    fn split_node(&mut self, id: NodeId) -> (K, V, NodeId) {
        let new_id = self.nodes.len();
        let node = &mut self.nodes[id];
        let mid = node.keys.len() / 2;
        let mut right_keys = node.keys.split_off(mid);
        let mut right_values = node.values.split_off(mid);
        let sep_k = right_keys.remove(0);
        let sep_v = right_values.remove(0);
        let right_children = if node.children.is_empty() {
            Vec::new()
        } else {
            node.children.split_off(mid + 1)
        };
        self.nodes.push(ClassicBNode {
            keys: right_keys,
            values: right_values,
            children: right_children,
        });
        (sep_k, sep_v, new_id)
    }

    /// Quét dải trên B-Tree truyền thống: phải duyệt trung thứ tự qua các nút trong.
    pub fn range_with_stats(&self, min_key: &K, max_key: &K) -> (Vec<(K, V)>, LookupStats) {
        let mut out = Vec::new();
        let mut stats = LookupStats::default();
        if min_key > max_key {
            return (out, stats);
        }
        self.range_rec(self.root, min_key, max_key, &mut out, &mut stats);
        (out, stats)
    }

    fn range_rec(
        &self,
        id: NodeId,
        min_key: &K,
        max_key: &K,
        out: &mut Vec<(K, V)>,
        stats: &mut LookupStats,
    ) {
        let node = &self.nodes[id];
        let is_leaf = node.children.is_empty();
        if is_leaf {
            stats.leaf_hops += 1;
        } else {
            stats.internal_hops += 1;
        }
        let start = node.keys.partition_point(|k| k < min_key);
        stats.comparisons += count_bsearch_steps(node.keys.len());
        if is_leaf {
            for (k, v) in node.keys[start..].iter().zip(&node.values[start..]) {
                if k > max_key {
                    break;
                }
                out.push((k.clone(), v.clone()));
            }
            return;
        }
        for idx in start..=node.keys.len() {
            if idx > start && &node.keys[idx - 1] > max_key {
                break;
            }
            self.range_rec(node.children[idx], min_key, max_key, out, stats);
            if idx < node.keys.len() && &node.keys[idx] <= max_key {
                out.push((node.keys[idx].clone(), node.values[idx].clone()));
            }
        }
    }

    /// Kiểm tra toàn bộ bất biến của Classic B-Tree.
    pub fn check_invariants(&self) -> Result<usize, String> {
        let min_keys = self.max_keys / 2;
        let depth = self.check_node(self.root, None, None, min_keys, true)?;
        Ok(depth)
    }

    fn check_node(
        &self,
        id: NodeId,
        lower: Option<&K>,
        upper: Option<&K>,
        min_keys: usize,
        is_root: bool,
    ) -> Result<usize, String> {
        let node = &self.nodes[id];
        if node.keys.len() != node.values.len() {
            return Err("keys.len() != values.len()".into());
        }
        if node.keys.len() > self.max_keys {
            return Err("nút vượt quá max_keys".into());
        }
        if !is_root && node.keys.len() < min_keys {
            return Err("nút không phải gốc thiếu khóa".into());
        }
        if !node.keys.windows(2).all(|w| w[0] < w[1]) {
            return Err("khóa trong nút không tăng ngặt".into());
        }
        for k in &node.keys {
            if lower.is_some_and(|lo| k <= lo) || upper.is_some_and(|hi| k >= hi) {
                return Err("khóa B-Tree nằm ngoài cận của cha".into());
            }
        }
        if node.children.is_empty() {
            return Ok(1);
        }
        if node.children.len() != node.keys.len() + 1 {
            return Err("nút trong không có đúng keys + 1 con".into());
        }
        let mut expected_depth = None;
        for i in 0..node.children.len() {
            let lo = if i == 0 {
                lower
            } else {
                Some(&node.keys[i - 1])
            };
            let hi = if i == node.keys.len() {
                upper
            } else {
                Some(&node.keys[i])
            };
            let d = self.check_node(node.children[i], lo, hi, min_keys, false)?;
            match expected_depth {
                None => expected_depth = Some(d),
                Some(prev) if prev != d => return Err("các lá B-Tree không cùng độ sâu".into()),
                _ => {}
            }
        }
        Ok(expected_depth.unwrap_or(0) + 1)
    }
}

impl<K: Ord + Clone, V: Clone> Default for ClassicBTree<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// Chính sách tách lá khi chèn tăng dần ở rìa phải.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitPolicy {
    /// Chia đôi 50/50 chuẩn mực (độ đầy ~69% với khóa ngẫu nhiên).
    Balanced,
    /// Khi nút tràn là lá tận cùng bên phải, giữ đầy nút trái để tránh lãng phí 50% với khóa tự tăng.
    RightEdgeSkew,
}

/// Báo cáo tổng quan cấu trúc và độ đầy của cây B+ Tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeStats {
    pub len: usize,
    pub height: usize,
    pub leaf_count: usize,
    pub internal_count: usize,
    pub allocated_slots: usize,
    pub free_slots: usize,
    pub avg_leaf_fill_bps: u32,
}

/// Cấu tạo của một Nút trong cây B+ Tree.
#[derive(Debug, Clone)]
pub enum BPlusNode<K, V> {
    /// NÚT TRONG (Internal Node): Chỉ chứa Khóa chỉ dẫn và mã các nút con.
    /// Con thứ i quản lý các khoá k với keys[i-1] <= k < keys[i].
    Internal { keys: Vec<K>, children: Vec<NodeId> },
    /// NÚT LÁ (Leaf Node): Chứa Khóa, Dữ liệu thực tế và mã của lá kế tiếp.
    Leaf {
        keys: Vec<K>,
        values: Vec<V>,
        next_leaf: Option<NodeId>,
    },
}

/// Cấu trúc cây B+ Tree hoàn chỉnh chạy trên kho trang arena tái chế được slot.
#[derive(Debug, Clone)]
pub struct BPlusTree<K, V> {
    nodes: Vec<Option<BPlusNode<K, V>>>,
    free_list: Vec<NodeId>,
    root: NodeId,
    len: usize,
    max_keys: usize,
    split_policy: SplitPolicy,
}

impl<K: Ord + Clone, V: Clone> BPlusTree<K, V> {
    /// Cây rỗng: chỉ có một nút lá rỗng làm gốc với sức chứa mặc định `NODE_CAPACITY`.
    pub fn new() -> Self {
        Self::with_config(NODE_CAPACITY, SplitPolicy::Balanced)
            .expect("NODE_CAPACITY >= 3 luôn hợp lệ")
    }

    /// Khởi tạo cây với sức chứa khóa tùy biến (`max_keys >= 3`).
    pub fn with_max_keys(max_keys: usize) -> Result<Self, BTreeError> {
        Self::with_config(max_keys, SplitPolicy::Balanced)
    }

    /// Khởi tạo cây với sức chứa khóa và chính sách tách nút rìa phải tùy biến.
    pub fn with_config(max_keys: usize, split_policy: SplitPolicy) -> Result<Self, BTreeError> {
        if max_keys < 3 {
            return Err(BTreeError::InvalidMaxKeys {
                min: 3,
                got: max_keys,
            });
        }
        Ok(Self {
            nodes: vec![Some(BPlusNode::Leaf {
                keys: Vec::new(),
                values: Vec::new(),
                next_leaf: None,
            })],
            free_list: Vec::new(),
            root: 0,
            len: 0,
            max_keys,
            split_policy,
        })
    }

    /// Nạp hàng loạt từ danh sách `(K, V)` đã sắp xếp tăng ngặt theo khóa.
    /// Dựng tầng lá trước ở độ đầy `fill_pct`, rồi dựng các tầng nút trong từ dưới lên.
    pub fn bulk_load(
        entries: Vec<(K, V)>,
        max_keys: usize,
        fill_pct: usize,
    ) -> Result<Self, BTreeError> {
        if max_keys < 3 {
            return Err(BTreeError::InvalidMaxKeys {
                min: 3,
                got: max_keys,
            });
        }
        if !(1..=100).contains(&fill_pct) {
            return Err(BTreeError::InvalidFillFactor { pct: fill_pct });
        }
        for i in 1..entries.len() {
            if entries[i].0 == entries[i - 1].0 {
                return Err(BTreeError::DuplicateBulkKey { index: i });
            }
            if entries[i].0 < entries[i - 1].0 {
                return Err(BTreeError::UnsortedBulkData { index: i });
            }
        }
        if entries.is_empty() {
            return Self::with_max_keys(max_keys);
        }

        let min_leaf = max_keys.div_ceil(2);
        let min_internal = max_keys / 2;
        let target_leaf = ((max_keys * fill_pct) / 100).clamp(min_leaf, max_keys);
        let target_children = ((max_keys * fill_pct) / 100).clamp(min_internal, max_keys) + 1;

        let total_len = entries.len();
        let mut leaf_buckets: Vec<Vec<(K, V)>> = Vec::new();
        let mut cur = Vec::with_capacity(target_leaf);
        for item in entries {
            cur.push(item);
            if cur.len() == target_leaf {
                leaf_buckets.push(cur);
                cur = Vec::with_capacity(target_leaf);
            }
        }
        if !cur.is_empty() {
            leaf_buckets.push(cur);
        }

        // Bảo toàn bất biến tối thiểu `min_leaf` ở lá cuối cùng nếu có >= 2 lá.
        if leaf_buckets.len() >= 2 {
            let last_len = leaf_buckets.last().map_or(0, Vec::len);
            if last_len < min_leaf {
                let last = leaf_buckets.pop().expect("len >= 2");
                let prev = leaf_buckets.last_mut().expect("len >= 1");
                if prev.len() + last.len() <= max_keys {
                    prev.extend(last);
                } else {
                    let cut = (prev.len() + last.len()).div_ceil(2);
                    let mut combined = prev.split_off(cut);
                    combined.extend(last);
                    leaf_buckets.push(combined);
                }
            }
        }

        let mut nodes: Vec<Option<BPlusNode<K, V>>> = Vec::new();
        let mut level: Vec<(K, NodeId)> = Vec::with_capacity(leaf_buckets.len());
        let leaf_count = leaf_buckets.len();
        for (idx, bucket) in leaf_buckets.into_iter().enumerate() {
            let first_key = bucket[0].0.clone();
            let mut keys = Vec::with_capacity(bucket.len());
            let mut values = Vec::with_capacity(bucket.len());
            for (k, v) in bucket {
                keys.push(k);
                values.push(v);
            }
            let next_leaf = if idx + 1 < leaf_count {
                Some(idx + 1)
            } else {
                None
            };
            nodes.push(Some(BPlusNode::Leaf {
                keys,
                values,
                next_leaf,
            }));
            level.push((first_key, idx));
        }

        while level.len() > 1 {
            let mut groups: Vec<Vec<(K, NodeId)>> = Vec::new();
            let mut cur_group = Vec::with_capacity(target_children);
            for pair in level {
                cur_group.push(pair);
                if cur_group.len() == target_children {
                    groups.push(cur_group);
                    cur_group = Vec::with_capacity(target_children);
                }
            }
            if !cur_group.is_empty() {
                groups.push(cur_group);
            }
            let min_children = min_internal + 1;
            if groups.len() >= 2 && groups.last().map_or(0, Vec::len) < min_children {
                let last = groups.pop().expect("len >= 2");
                let prev = groups.last_mut().expect("len >= 1");
                if prev.len() + last.len() <= max_keys + 1 {
                    prev.extend(last);
                } else {
                    let cut = (prev.len() + last.len()).div_ceil(2);
                    let mut combined = prev.split_off(cut);
                    combined.extend(last);
                    groups.push(combined);
                }
            }

            let mut next_level = Vec::with_capacity(groups.len());
            for group in groups {
                let min_k = group[0].0.clone();
                let mut keys = Vec::with_capacity(group.len() - 1);
                let mut children = Vec::with_capacity(group.len());
                for (idx, (k, cid)) in group.into_iter().enumerate() {
                    if idx > 0 {
                        keys.push(k);
                    }
                    children.push(cid);
                }
                let id = nodes.len();
                nodes.push(Some(BPlusNode::Internal { keys, children }));
                next_level.push((min_k, id));
            }
            level = next_level;
        }

        let root = level[0].1;
        Ok(Self {
            nodes,
            free_list: Vec::new(),
            root,
            len: total_len,
            max_keys,
            split_policy: SplitPolicy::Balanced,
        })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn max_keys(&self) -> usize {
        self.max_keys
    }

    pub fn split_policy(&self) -> SplitPolicy {
        self.split_policy
    }

    pub fn root_id(&self) -> NodeId {
        self.root
    }

    pub fn node(&self, id: NodeId) -> &BPlusNode<K, V> {
        self.nodes[id]
            .as_ref()
            .expect("NodeId đã bị giải phóng hoặc nằm ngoài phạm vi")
    }

    pub fn try_node(&self, id: NodeId) -> Option<&BPlusNode<K, V>> {
        self.nodes.get(id).and_then(|slot| slot.as_ref())
    }

    fn node_mut(&mut self, id: NodeId) -> &mut BPlusNode<K, V> {
        self.nodes[id]
            .as_mut()
            .expect("NodeId đã bị giải phóng hoặc nằm ngoài phạm vi")
    }

    fn alloc_node(&mut self, node: BPlusNode<K, V>) -> NodeId {
        if let Some(id) = self.free_list.pop() {
            self.nodes[id] = Some(node);
            id
        } else {
            let id = self.nodes.len();
            self.nodes.push(Some(node));
            id
        }
    }

    fn free_node(&mut self, id: NodeId) -> BPlusNode<K, V> {
        let removed = self.nodes[id]
            .take()
            .expect("không thể giải phóng NodeId vốn đang trống");
        self.free_list.push(id);
        removed
    }

    const fn min_leaf_keys(&self) -> usize {
        self.max_keys.div_ceil(2)
    }

    const fn min_internal_keys(&self) -> usize {
        self.max_keys / 2
    }

    /// Chiều cao cây (cây chỉ có một lá có chiều cao 1).
    pub fn height(&self) -> usize {
        let mut h = 1;
        let mut id = self.root;
        while let BPlusNode::Internal { children, .. } = self.node(id) {
            id = children[0];
            h += 1;
        }
        h
    }

    /// Số liệu thống kê độ đầy trang và tái sử dụng bộ nhớ arena.
    pub fn stats(&self) -> TreeStats {
        let mut leaf_count = 0usize;
        let mut internal_count = 0usize;
        let mut leaf_keys_total = 0usize;

        let mut stack = vec![self.root];
        while let Some(id) = stack.pop() {
            match self.node(id) {
                BPlusNode::Internal { children, .. } => {
                    internal_count += 1;
                    stack.extend_from_slice(children);
                }
                BPlusNode::Leaf { keys, .. } => {
                    leaf_count += 1;
                    leaf_keys_total += keys.len();
                }
            }
        }

        let denom = leaf_count * self.max_keys;
        let avg_leaf_fill_bps = (leaf_keys_total * 10_000).checked_div(denom).unwrap_or(0) as u32;

        TreeStats {
            len: self.len,
            height: self.height(),
            leaf_count,
            internal_count,
            allocated_slots: self.nodes.len(),
            free_slots: self.free_list.len(),
            avg_leaf_fill_bps,
        }
    }

    /// Đi từ gốc xuống nút lá có thể chứa `key` — mỗi tầng là một lần đọc trang.
    fn find_leaf_with_stats(&self, key: &K) -> (NodeId, LookupStats) {
        let mut id = self.root;
        let mut stats = LookupStats::default();
        while let BPlusNode::Internal { keys, children } = self.node(id) {
            stats.internal_hops += 1;
            stats.comparisons += count_bsearch_steps(keys.len());
            // Số khoá chỉ dẫn <= key chính là chỉ số nhánh con cần đi xuống.
            let idx = keys.partition_point(|k| k <= key);
            id = children[idx];
        }
        stats.leaf_hops = 1;
        (id, stats)
    }

    fn find_leaf(&self, key: &K) -> NodeId {
        self.find_leaf_with_stats(key).0
    }

    fn leftmost_leaf(&self) -> NodeId {
        let mut id = self.root;
        while let BPlusNode::Internal { children, .. } = self.node(id) {
            id = children[0];
        }
        id
    }

    /// Trả về cặp `(khóa, giá trị)` nhỏ nhất trong cây (tương ứng `SELECT MIN(k)`).
    pub fn first(&self) -> Option<(&K, &V)> {
        let leaf_id = self.leftmost_leaf();
        match self.node(leaf_id) {
            BPlusNode::Leaf { keys, values, .. } => keys.first().zip(values.first()),
            BPlusNode::Internal { .. } => unreachable!(),
        }
    }

    /// Trả về cặp `(khóa, giá trị)` lớn nhất trong cây (tương ứng `SELECT MAX(k)`).
    pub fn last(&self) -> Option<(&K, &V)> {
        let mut id = self.root;
        while let BPlusNode::Internal { children, .. } = self.node(id) {
            id = *children.last().expect("nút trong luôn có ít nhất 2 con");
        }
        match self.node(id) {
            BPlusNode::Leaf { keys, values, .. } => keys.last().zip(values.last()),
            BPlusNode::Internal { .. } => unreachable!(),
        }
    }

    /// Tìm kiếm điểm (Point Query).
    pub fn get(&self, key: &K) -> Option<&V> {
        self.get_with_stats(key).0
    }

    /// Tìm kiếm điểm kèm thống kê số tầng trang nội bộ, trang lá và phép so sánh.
    pub fn get_with_stats(&self, key: &K) -> (Option<&V>, LookupStats) {
        let (leaf_id, mut stats) = self.find_leaf_with_stats(key);
        match self.node(leaf_id) {
            BPlusNode::Leaf { keys, values, .. } => {
                stats.comparisons += count_bsearch_steps(keys.len());
                let hit = keys.binary_search(key).ok().map(|idx| &values[idx]);
                (hit, stats)
            }
            BPlusNode::Internal { .. } => unreachable!("find_leaf luôn dừng ở nút lá"),
        }
    }

    /// Thêm (hoặc cập nhật) một cặp khoá–giá trị. Trả về giá trị cũ nếu khoá đã có.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        let (old, split) = self.insert_rec(self.root, key, value);
        if let Some((separator, right)) = split {
            // Gốc bị tách -> sinh gốc mới, cây cao thêm đúng một tầng.
            let new_root = self.alloc_node(BPlusNode::Internal {
                keys: vec![separator],
                children: vec![self.root, right],
            });
            self.root = new_root;
        }
        if old.is_none() {
            self.len += 1;
        }
        old
    }

    /// Chèn đệ quy. Nếu nút `id` bị tách, trả về (khoá phân tách, mã nút mới bên phải).
    fn insert_rec(&mut self, id: NodeId, key: K, value: V) -> (Option<V>, Option<(K, NodeId)>) {
        enum Step {
            UpdateLeaf(usize),
            InsertLeaf(usize),
            Descend(usize, NodeId),
        }

        let step = match self.node(id) {
            BPlusNode::Leaf { keys, .. } => match keys.binary_search(&key) {
                Ok(idx) => Step::UpdateLeaf(idx),
                Err(idx) => Step::InsertLeaf(idx),
            },
            BPlusNode::Internal { keys, children } => {
                let idx = keys.partition_point(|k| k <= &key);
                Step::Descend(idx, children[idx])
            }
        };

        match step {
            Step::UpdateLeaf(idx) => {
                let BPlusNode::Leaf { values, .. } = self.node_mut(id) else {
                    unreachable!()
                };
                (Some(std::mem::replace(&mut values[idx], value)), None)
            }
            Step::InsertLeaf(idx) => {
                let overflow = {
                    let max_keys = self.max_keys;
                    let BPlusNode::Leaf { keys, values, .. } = self.node_mut(id) else {
                        unreachable!()
                    };
                    keys.insert(idx, key);
                    values.insert(idx, value);
                    keys.len() > max_keys
                };
                if overflow {
                    (None, Some(self.split_leaf(id)))
                } else {
                    (None, None)
                }
            }
            Step::Descend(idx, child) => {
                let (old, split) = self.insert_rec(child, key, value);
                let Some((separator, right)) = split else {
                    return (old, None);
                };
                let overflow = {
                    let max_keys = self.max_keys;
                    let BPlusNode::Internal { keys, children } = self.node_mut(id) else {
                        unreachable!()
                    };
                    keys.insert(idx, separator);
                    children.insert(idx + 1, right);
                    keys.len() > max_keys
                };
                if overflow {
                    (old, Some(self.split_internal(id)))
                } else {
                    (old, None)
                }
            }
        }
    }

    /// Tách nút lá: nửa sau sang lá mới, khóa đầu lá mới được CHÉP lên cha (copy-up).
    fn split_leaf(&mut self, id: NodeId) -> (K, NodeId) {
        let policy = self.split_policy;
        let mut right_leaf_data = {
            let BPlusNode::Leaf {
                keys,
                values,
                next_leaf,
            } = self.node_mut(id)
            else {
                unreachable!()
            };
            let split_at = if policy == SplitPolicy::RightEdgeSkew && next_leaf.is_none() {
                // Giữ nút trái đầy 100% ở rìa phải; chỉ chuyển đúng 1 khóa sang lá mới bên phải.
                keys.len() - 1
            } else {
                keys.len() / 2
            };
            let right_keys = keys.split_off(split_at);
            let right_values = values.split_off(split_at);
            let old_next = *next_leaf;
            (right_keys, right_values, old_next)
        };

        let separator = right_leaf_data.0[0].clone();
        let new_id = self.alloc_node(BPlusNode::Leaf {
            keys: std::mem::take(&mut right_leaf_data.0),
            values: std::mem::take(&mut right_leaf_data.1),
            next_leaf: right_leaf_data.2,
        });
        let BPlusNode::Leaf { next_leaf, .. } = self.node_mut(id) else {
            unreachable!()
        };
        *next_leaf = Some(new_id);
        (separator, new_id)
    }

    /// Tách nút trong: khóa giữa được CHUYỂN lên cha (move-up).
    fn split_internal(&mut self, id: NodeId) -> (K, NodeId) {
        let (separator, right_keys, right_children) = {
            let BPlusNode::Internal { keys, children } = self.node_mut(id) else {
                unreachable!()
            };
            let mid = keys.len() / 2;
            let mut right_keys = keys.split_off(mid);
            let separator = right_keys.remove(0);
            let right_children = children.split_off(mid + 1);
            (separator, right_keys, right_children)
        };
        let new_id = self.alloc_node(BPlusNode::Internal {
            keys: right_keys,
            children: right_children,
        });
        (separator, new_id)
    }

    /// Xóa một khóa khỏi cây B+ Tree; tự động vay mượn, gộp nút và co gốc nếu cần.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let removed = self.remove_rec(self.root, key)?;
        self.len -= 1;

        if let BPlusNode::Internal { keys, children } = self.node(self.root)
            && keys.is_empty()
        {
            debug_assert_eq!(children.len(), 1);
            let new_root = children[0];
            let old_root = self.root;
            self.root = new_root;
            self.free_node(old_root);
        }

        Some(removed)
    }

    fn remove_rec(&mut self, id: NodeId, key: &K) -> Option<V> {
        enum Step<V> {
            LeafRemoved(Option<V>),
            Descend(usize, NodeId),
        }

        let step = match self.node_mut(id) {
            BPlusNode::Leaf { keys, values, .. } => match keys.binary_search(key) {
                Ok(idx) => {
                    keys.remove(idx);
                    Step::LeafRemoved(Some(values.remove(idx)))
                }
                Err(_) => Step::LeafRemoved(None),
            },
            BPlusNode::Internal { keys, children } => {
                let idx = keys.partition_point(|k| k <= key);
                Step::Descend(idx, children[idx])
            }
        };

        match step {
            Step::LeafRemoved(res) => res,
            Step::Descend(child_idx, child_id) => {
                let removed = self.remove_rec(child_id, key)?;
                self.rebalance_child(id, child_idx);
                Some(removed)
            }
        }
    }

    fn rebalance_child(&mut self, parent_id: NodeId, child_idx: usize) {
        let (child_id, child_count) = {
            let BPlusNode::Internal { children, .. } = self.node(parent_id) else {
                unreachable!()
            };
            (children[child_idx], children.len())
        };

        match self.node(child_id) {
            BPlusNode::Leaf { keys, .. } => {
                if keys.len() >= self.min_leaf_keys() {
                    return;
                }
                self.rebalance_leaf(parent_id, child_idx, child_id, child_count);
            }
            BPlusNode::Internal { keys, .. } => {
                if keys.len() >= self.min_internal_keys() {
                    return;
                }
                self.rebalance_internal(parent_id, child_idx, child_id, child_count);
            }
        }
    }

    fn rebalance_leaf(
        &mut self,
        parent_id: NodeId,
        child_idx: usize,
        child_id: NodeId,
        sibling_count: usize,
    ) {
        let min_leaf = self.min_leaf_keys();
        let child_len = match self.node(child_id) {
            BPlusNode::Leaf { keys, .. } => keys.len(),
            _ => unreachable!(),
        };

        // 1. Thử vay/phân bổ lại từ anh em bên trái.
        if child_idx > 0 {
            let left_id = match self.node(parent_id) {
                BPlusNode::Internal { children, .. } => children[child_idx - 1],
                _ => unreachable!(),
            };
            let left_len = match self.node(left_id) {
                BPlusNode::Leaf { keys, .. } => keys.len(),
                _ => unreachable!(),
            };
            if left_len > min_leaf && left_len + child_len >= 2 * min_leaf {
                let move_count = min_leaf - child_len;
                let (moved_k, moved_v) = {
                    let BPlusNode::Leaf { keys, values, .. } = self.node_mut(left_id) else {
                        unreachable!()
                    };
                    let cut = keys.len() - move_count;
                    (keys.split_off(cut), values.split_off(cut))
                };
                let new_sep = {
                    let BPlusNode::Leaf { keys, values, .. } = self.node_mut(child_id) else {
                        unreachable!()
                    };
                    let mut combined_k = moved_k;
                    combined_k.append(keys);
                    *keys = combined_k;
                    let mut combined_v = moved_v;
                    combined_v.append(values);
                    *values = combined_v;
                    keys[0].clone()
                };
                let BPlusNode::Internal { keys, .. } = self.node_mut(parent_id) else {
                    unreachable!()
                };
                keys[child_idx - 1] = new_sep;
                return;
            }
        }

        // 2. Thử vay/phân bổ lại từ anh em bên phải.
        if child_idx + 1 < sibling_count {
            let right_id = match self.node(parent_id) {
                BPlusNode::Internal { children, .. } => children[child_idx + 1],
                _ => unreachable!(),
            };
            let right_len = match self.node(right_id) {
                BPlusNode::Leaf { keys, .. } => keys.len(),
                _ => unreachable!(),
            };
            if right_len > min_leaf && right_len + child_len >= 2 * min_leaf {
                let move_count = min_leaf - child_len;
                let (moved_k, moved_v, new_sep) = {
                    let BPlusNode::Leaf { keys, values, .. } = self.node_mut(right_id) else {
                        unreachable!()
                    };
                    let mk: Vec<K> = keys.drain(..move_count).collect();
                    let mv: Vec<V> = values.drain(..move_count).collect();
                    (mk, mv, keys[0].clone())
                };
                {
                    let BPlusNode::Leaf { keys, values, .. } = self.node_mut(child_id) else {
                        unreachable!()
                    };
                    keys.extend(moved_k);
                    values.extend(moved_v);
                }
                let BPlusNode::Internal { keys, .. } = self.node_mut(parent_id) else {
                    unreachable!()
                };
                keys[child_idx] = new_sep;
                return;
            }
        }

        // 3. Không vay được -> gộp với lá liền kề và giải phóng một NodeId vào free_list.
        if child_idx > 0 {
            let left_id = match self.node_mut(parent_id) {
                BPlusNode::Internal { keys, children } => {
                    keys.remove(child_idx - 1);
                    children.remove(child_idx);
                    children[child_idx - 1]
                }
                _ => unreachable!(),
            };
            let BPlusNode::Leaf {
                mut keys,
                mut values,
                next_leaf,
            } = self.free_node(child_id)
            else {
                unreachable!()
            };
            let BPlusNode::Leaf {
                keys: left_k,
                values: left_v,
                next_leaf: left_next,
            } = self.node_mut(left_id)
            else {
                unreachable!()
            };
            left_k.append(&mut keys);
            left_v.append(&mut values);
            *left_next = next_leaf;
        } else {
            let right_id = match self.node_mut(parent_id) {
                BPlusNode::Internal { keys, children } => {
                    keys.remove(0);
                    children.remove(1)
                }
                _ => unreachable!(),
            };
            let BPlusNode::Leaf {
                mut keys,
                mut values,
                next_leaf,
            } = self.free_node(right_id)
            else {
                unreachable!()
            };
            let BPlusNode::Leaf {
                keys: left_k,
                values: left_v,
                next_leaf: left_next,
            } = self.node_mut(child_id)
            else {
                unreachable!()
            };
            left_k.append(&mut keys);
            left_v.append(&mut values);
            *left_next = next_leaf;
        }
    }

    fn rebalance_internal(
        &mut self,
        parent_id: NodeId,
        child_idx: usize,
        child_id: NodeId,
        sibling_count: usize,
    ) {
        let min_int = self.min_internal_keys();

        // 1. Thử vay 1 khóa từ nút trong bên trái qua khóa phân tách trên cha.
        if child_idx > 0 {
            let left_id = match self.node(parent_id) {
                BPlusNode::Internal { children, .. } => children[child_idx - 1],
                _ => unreachable!(),
            };
            let left_len = match self.node(left_id) {
                BPlusNode::Internal { keys, .. } => keys.len(),
                _ => unreachable!(),
            };
            if left_len > min_int {
                let (left_last_k, left_last_child) = {
                    let BPlusNode::Internal { keys, children } = self.node_mut(left_id) else {
                        unreachable!()
                    };
                    (
                        keys.pop().expect("len > 0"),
                        children.pop().expect("len > 1"),
                    )
                };
                let parent_sep = {
                    let BPlusNode::Internal { keys, .. } = self.node_mut(parent_id) else {
                        unreachable!()
                    };
                    std::mem::replace(&mut keys[child_idx - 1], left_last_k)
                };
                let BPlusNode::Internal { keys, children } = self.node_mut(child_id) else {
                    unreachable!()
                };
                keys.insert(0, parent_sep);
                children.insert(0, left_last_child);
                return;
            }
        }

        // 2. Thử vay 1 khóa từ nút trong bên phải.
        if child_idx + 1 < sibling_count {
            let right_id = match self.node(parent_id) {
                BPlusNode::Internal { children, .. } => children[child_idx + 1],
                _ => unreachable!(),
            };
            let right_len = match self.node(right_id) {
                BPlusNode::Internal { keys, .. } => keys.len(),
                _ => unreachable!(),
            };
            if right_len > min_int {
                let (right_first_k, right_first_child) = {
                    let BPlusNode::Internal { keys, children } = self.node_mut(right_id) else {
                        unreachable!()
                    };
                    (keys.remove(0), children.remove(0))
                };
                let parent_sep = {
                    let BPlusNode::Internal { keys, .. } = self.node_mut(parent_id) else {
                        unreachable!()
                    };
                    std::mem::replace(&mut keys[child_idx], right_first_k)
                };
                let BPlusNode::Internal { keys, children } = self.node_mut(child_id) else {
                    unreachable!()
                };
                keys.push(parent_sep);
                children.push(right_first_child);
                return;
            }
        }

        // 3. Gộp nút trong và kéo khóa phân tách từ cha xuống giữa hai nút con.
        if child_idx > 0 {
            let (sep, left_id) = match self.node_mut(parent_id) {
                BPlusNode::Internal { keys, children } => {
                    let sep = keys.remove(child_idx - 1);
                    children.remove(child_idx);
                    (sep, children[child_idx - 1])
                }
                _ => unreachable!(),
            };
            let BPlusNode::Internal {
                mut keys,
                mut children,
            } = self.free_node(child_id)
            else {
                unreachable!()
            };
            let BPlusNode::Internal {
                keys: left_k,
                children: left_c,
            } = self.node_mut(left_id)
            else {
                unreachable!()
            };
            left_k.push(sep);
            left_k.append(&mut keys);
            left_c.append(&mut children);
        } else {
            let (sep, right_id) = match self.node_mut(parent_id) {
                BPlusNode::Internal { keys, children } => (keys.remove(0), children.remove(1)),
                _ => unreachable!(),
            };
            let BPlusNode::Internal {
                mut keys,
                mut children,
            } = self.free_node(right_id)
            else {
                unreachable!()
            };
            let BPlusNode::Internal {
                keys: left_k,
                children: left_c,
            } = self.node_mut(child_id)
            else {
                unreachable!()
            };
            left_k.push(sep);
            left_k.append(&mut keys);
            left_c.append(&mut children);
        }
    }

    /// Quét dải [min_key, max_key]: đi xuống đúng MỘT lá, rồi men theo chuỗi `next_leaf`.
    pub fn range(&self, min_key: K, max_key: K) -> Vec<(K, V)> {
        self.range_with_stats(&min_key, &max_key).0
    }

    /// Quét dải kèm thống kê chính xác số trang nội bộ và số trang lá đã đọc.
    pub fn range_with_stats(&self, min_key: &K, max_key: &K) -> (Vec<(K, V)>, LookupStats) {
        let mut out = Vec::new();
        if min_key > max_key {
            return (out, LookupStats::default());
        }
        let (first_leaf, mut stats) = self.find_leaf_with_stats(min_key);
        let mut current = Some(first_leaf);
        let mut is_first_leaf = true;
        while let Some(id) = current {
            if !is_first_leaf {
                stats.leaf_hops += 1;
            }
            is_first_leaf = false;
            let BPlusNode::Leaf {
                keys,
                values,
                next_leaf,
            } = self.node(id)
            else {
                unreachable!()
            };
            let start = keys.partition_point(|k| k < min_key);
            stats.comparisons += count_bsearch_steps(keys.len());
            for (k, v) in keys[start..].iter().zip(&values[start..]) {
                if k > max_key {
                    return (out, stats);
                }
                out.push((k.clone(), v.clone()));
            }
            current = *next_leaf;
        }
        (out, stats)
    }

    /// Bộ lặp lười trên toàn bộ cây theo thứ tự khóa tăng dần, không cấp phát Vec.
    pub fn iter(&self) -> BPlusRangeIter<'_, K, V> {
        BPlusRangeIter {
            tree: self,
            current_leaf: Some(self.leftmost_leaf()),
            pos: 0,
            max_key: None,
        }
    }

    /// Bộ lặp lười trên dải [min_key, max_key]: dừng ngay khi đủ `take(k)`.
    pub fn range_iter(&self, min_key: K, max_key: K) -> BPlusRangeIter<'_, K, V> {
        if min_key > max_key {
            return BPlusRangeIter {
                tree: self,
                current_leaf: None,
                pos: 0,
                max_key: None,
            };
        }
        let leaf_id = self.find_leaf(&min_key);
        let pos = match self.node(leaf_id) {
            BPlusNode::Leaf { keys, .. } => keys.partition_point(|k| k < &min_key),
            BPlusNode::Internal { .. } => unreachable!(),
        };
        BPlusRangeIter {
            tree: self,
            current_leaf: Some(leaf_id),
            pos,
            max_key: Some(max_key),
        }
    }

    /// Mã của các nút lá theo thứ tự chuỗi `next_leaf`, bắt đầu từ lá trái nhất.
    pub fn leaf_chain(&self) -> Vec<NodeId> {
        let mut id = self.leftmost_leaf();
        let mut chain = vec![id];
        while let BPlusNode::Leaf {
            next_leaf: Some(next),
            ..
        } = self.node(id)
        {
            chain.push(*next);
            id = *next;
        }
        chain
    }

    /// Kiểm chứng toàn bộ bất biến cấu trúc và trả về chiều cao cây.
    pub fn check_invariants(&self) -> Result<usize, String> {
        let mut visited_leaves = Vec::new();
        let mut total_items = 0usize;
        let depth = self.check_node(
            self.root,
            None,
            None,
            true,
            &mut visited_leaves,
            &mut total_items,
        )?;
        if total_items != self.len {
            return Err(format!(
                "tổng khóa trong lá ({total_items}) != len ({})",
                self.len
            ));
        }
        if visited_leaves != self.leaf_chain() {
            return Err("chuỗi next_leaf không khớp thứ tự duyệt trái-sang-phải".into());
        }
        let live_nodes = self.nodes.iter().filter(|s| s.is_some()).count();
        if live_nodes + self.free_list.len() != self.nodes.len() {
            return Err("số slot sống + free_list không khớp kích thước arena".into());
        }
        Ok(depth)
    }

    fn check_node(
        &self,
        id: NodeId,
        lower: Option<&K>,
        upper: Option<&K>,
        is_root: bool,
        visited_leaves: &mut Vec<NodeId>,
        total_items: &mut usize,
    ) -> Result<usize, String> {
        match self.node(id) {
            BPlusNode::Leaf {
                keys,
                values,
                next_leaf,
            } => {
                if keys.len() != values.len() {
                    return Err("keys.len() != values.len() tại lá".into());
                }
                if keys.len() > self.max_keys {
                    return Err("lá vượt quá max_keys".into());
                }
                if !is_root {
                    let min_allowed =
                        if self.split_policy == SplitPolicy::RightEdgeSkew && next_leaf.is_none() {
                            1
                        } else {
                            self.min_leaf_keys()
                        };
                    if keys.len() < min_allowed {
                        return Err(format!(
                            "lá {id} thiếu khóa: {} < {min_allowed}",
                            keys.len()
                        ));
                    }
                }
                if !keys.windows(2).all(|w| w[0] < w[1]) {
                    return Err("khóa trong lá không tăng ngặt".into());
                }
                for k in keys {
                    if lower.is_some_and(|lo| k < lo) || upper.is_some_and(|hi| k >= hi) {
                        return Err("khóa lá nằm ngoài hành lang cha".into());
                    }
                }
                visited_leaves.push(id);
                *total_items += keys.len();
                Ok(1)
            }
            BPlusNode::Internal { keys, children } => {
                if children.len() != keys.len() + 1 {
                    return Err("nút trong không có đúng keys + 1 con".into());
                }
                if keys.len() > self.max_keys {
                    return Err("nút trong vượt quá max_keys".into());
                }
                let min_int = if is_root { 1 } else { self.min_internal_keys() };
                if keys.len() < min_int {
                    return Err(format!(
                        "nút trong {id} thiếu khóa: {} < {min_int}",
                        keys.len()
                    ));
                }
                if !keys.windows(2).all(|w| w[0] < w[1]) {
                    return Err("khóa trong nút trong không tăng ngặt".into());
                }
                for k in keys {
                    if lower.is_some_and(|lo| k < lo) || upper.is_some_and(|hi| k >= hi) {
                        return Err("khóa nút trong nằm ngoài hành lang cha".into());
                    }
                }
                let mut expected_depth = None;
                for i in 0..children.len() {
                    let lo = if i == 0 { lower } else { Some(&keys[i - 1]) };
                    let hi = if i == keys.len() {
                        upper
                    } else {
                        Some(&keys[i])
                    };
                    let d =
                        self.check_node(children[i], lo, hi, false, visited_leaves, total_items)?;
                    match expected_depth {
                        None => expected_depth = Some(d),
                        Some(prev) if prev != d => {
                            return Err("các lá không cùng độ sâu".into());
                        }
                        _ => {}
                    }
                }
                Ok(expected_depth.unwrap_or(0) + 1)
            }
        }
    }
}

impl<K: Ord + Clone, V: Clone> Default for BPlusTree<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// Bộ lặp lười không cấp phát trên chuỗi lá của `BPlusTree`.
pub struct BPlusRangeIter<'a, K, V> {
    tree: &'a BPlusTree<K, V>,
    current_leaf: Option<NodeId>,
    pos: usize,
    max_key: Option<K>,
}

impl<'a, K: Ord + Clone, V: Clone> Iterator for BPlusRangeIter<'a, K, V> {
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let id = self.current_leaf?;
            let BPlusNode::Leaf {
                keys,
                values,
                next_leaf,
            } = self.tree.node(id)
            else {
                unreachable!()
            };
            if self.pos < keys.len() {
                let k = &keys[self.pos];
                if self.max_key.as_ref().is_some_and(|hi| k > hi) {
                    self.current_leaf = None;
                    return None;
                }
                let v = &values[self.pos];
                self.pos += 1;
                return Some((k, v));
            }
            self.current_leaf = *next_leaf;
            self.pos = 0;
        }
    }
}

const fn count_bsearch_steps(len: usize) -> usize {
    if len == 0 {
        0
    } else {
        (usize::BITS - len.leading_zeros()) as usize
    }
}

fn main() {
    println!("==================================================================");
    println!("   CHƯƠNG 33: CHỈ MỤC HIỆU NĂNG CAO B-TREE & B+ TREE (4KB PAGE)   ");
    println!("==================================================================");

    // [1] Mô hình hóa trang 4KB cho bảng 50 triệu công dân (bản ghi 200 byte)
    let geom = PageGeometry::new(DEFAULT_PAGE_SIZE, 24, 8, 4, 200).expect("hình học hợp lệ");
    let report = geom.analyze(50_000_000);
    println!(
        "[1] Bảng 50 triệu dòng (trang 4KB, bản ghi 200B):\n    - BST chiều cao = {} tầng\n    - B-Tree bậc {} -> chiều cao = {} tầng\n    - B+ Tree (nút trong fan-out = {}, lá = {} bản ghi) -> chiều cao = {} tầng",
        report.bst_height_for_n,
        report.btree_order,
        report.btree_height_for_n,
        report.bplus_internal_fanout,
        report.bplus_leaf_capacity,
        report.bplus_height_for_n
    );

    // [2] Đối chiếu B-Tree truyền thống và B+ Tree trên bộ dữ liệu mẫu + cây 250 khóa
    let mut small_bplus = BPlusTree::new();
    let people = [
        (50, "Cường (TP.HCM)"),
        (10, "Alice (Hà Nội)"),
        (90, "Emmy (Hải Phòng)"),
        (30, "Bình (Đà Nẵng)"),
        (70, "Dũng (Cần Thơ)"),
        (20, "Giang (Huế)"),
        (80, "Hà (Vinh)"),
        (40, "Khánh (Quy Nhơn)"),
        (60, "Lan (Nha Trang)"),
    ];
    for (k, v) in people {
        small_bplus.insert(k, v);
    }
    print!("\n[2a] Chuỗi lá của cây 9 người:");
    for id in small_bplus.leaf_chain() {
        if let BPlusNode::Leaf { keys, .. } = small_bplus.node(id) {
            print!(" {:?} ->", keys);
        }
    }
    println!(" None");
    assert_eq!(small_bplus.first(), Some((&10, &"Alice (Hà Nội)")));
    assert_eq!(small_bplus.last(), Some((&90, &"Emmy (Hải Phòng)")));

    let mut classic = ClassicBTree::new();
    let mut bplus = BPlusTree::new();
    for k in 0..250i32 {
        classic.insert(k, k);
        bplus.insert(k, k);
    }
    let (c_res, c_range_stats) = classic.range_with_stats(&20, &180);
    let (p_res, p_range_stats) = bplus.range_with_stats(&20, &180);
    assert_eq!(c_res, p_res);
    println!(
        "[2b] Quét dải [20..=180] trên 250 bản ghi ({} kết quả):\n    - Classic B-Tree: {} nút trong + {} lá (tổng {} trang)\n    - B+ Tree       : {} nút trong + {} lá qua next_leaf (tổng {} trang)",
        p_res.len(),
        c_range_stats.internal_hops,
        c_range_stats.leaf_hops,
        c_range_stats.total_pages(),
        p_range_stats.internal_hops,
        p_range_stats.leaf_hops,
        p_range_stats.total_pages()
    );

    // [3] Chứng minh xóa, vay/gộp nút và thu hồi slot arena
    for k in [10, 20, 30, 40, 50] {
        assert!(small_bplus.remove(&k).is_some());
    }
    small_bplus.check_invariants().expect("bất biến sau xóa");
    let st_after_del = small_bplus.stats();
    println!(
        "\n[3] Sau khi xóa 5/9 khóa: len={}, height={}, free_slots={} (sẽ tái chế ở lần chèn mới)",
        st_after_del.len, st_after_del.height, st_after_del.free_slots
    );

    // [4] So sánh độ đầy lá giữa Balanced vs RightEdgeSkew vs BulkLoad
    let mut seq_balanced = BPlusTree::with_config(16, SplitPolicy::Balanced).unwrap();
    let mut seq_skew = BPlusTree::with_config(16, SplitPolicy::RightEdgeSkew).unwrap();
    let mut bulk_entries = Vec::with_capacity(500);
    for k in 0..500i32 {
        seq_balanced.insert(k, k);
        seq_skew.insert(k, k);
        bulk_entries.push((k, k));
    }
    let bulk_tree = BPlusTree::bulk_load(bulk_entries, 16, 95).unwrap();
    println!(
        "\n[4] Độ đầy lá trung bình khi nạp 500 khóa tăng dần (max_keys=16):\n    - Balanced Split   : {:.1}%\n    - RightEdgeSkew    : {:.1}%\n    - Bulk Load (95%)  : {:.1}%",
        seq_balanced.stats().avg_leaf_fill_bps as f64 / 100.0,
        seq_skew.stats().avg_leaf_fill_bps as f64 / 100.0,
        bulk_tree.stats().avg_leaf_fill_bps as f64 / 100.0,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn pseudo_random_keys(n: usize) -> Vec<i64> {
        let mut x: u64 = 0x2545_F491_4F6C_DD1D;
        let mut keys = Vec::with_capacity(n);
        for _ in 0..n {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            keys.push((x >> 33) as i64 % 10_000);
        }
        keys
    }

    #[test]
    fn page_geometry_computes_realistic_fanout_and_rejects_invalid() {
        let geom = PageGeometry::new(4096, 24, 8, 4, 200).unwrap();
        let rep = geom.analyze(50_000_000);
        assert_eq!(rep.bplus_internal_fanout, 340);
        assert_eq!(rep.bplus_leaf_capacity, 19);
        assert_eq!(rep.btree_order, 20);
        assert_eq!(rep.bplus_height_for_n, 4);
        assert_eq!(rep.btree_height_for_n, 6);
        assert_eq!(rep.bst_height_for_n, 26);

        assert!(PageGeometry::new(16, 32, 8, 4, 200).is_err());
        assert!(PageGeometry::new(4096, 24, 0, 4, 200).is_err());
        assert!(PageGeometry::new(64, 24, 16, 8, 200).is_err());
    }

    #[test]
    fn empty_bplus_tree_behaves_cleanly() {
        let tree: BPlusTree<i32, i32> = BPlusTree::new();
        assert!(tree.is_empty());
        assert_eq!(tree.len(), 0);
        assert_eq!(tree.height(), 1);
        assert_eq!(tree.get(&1), None);
        assert!(tree.range(0, 100).is_empty());
        assert_eq!(tree.iter().count(), 0);
        assert_eq!(tree.check_invariants().unwrap(), 1);
    }

    #[test]
    fn invalid_max_keys_rejected() {
        assert_eq!(
            BPlusTree::<i32, i32>::with_max_keys(2).unwrap_err(),
            BTreeError::InvalidMaxKeys { min: 3, got: 2 }
        );
        assert_eq!(
            ClassicBTree::<i32, i32>::with_max_keys(1).unwrap_err(),
            BTreeError::InvalidMaxKeys { min: 3, got: 1 }
        );
    }

    #[test]
    fn leaf_split_copies_separator_up_while_internal_split_moves_up() {
        let mut tree = BPlusTree::new();
        for k in 1..=4 {
            tree.insert(k, k * 10);
        }
        let BPlusNode::Internal { keys, children } = tree.node(tree.root_id()) else {
            panic!("gốc phải là nút trong sau khi tách lá")
        };
        assert_eq!(keys, &vec![3]);
        let BPlusNode::Leaf { keys: right, .. } = tree.node(children[1]) else {
            panic!()
        };
        assert_eq!(right, &vec![3, 4], "copy-up giữ khóa 3 ở lá phải");

        // Chèn thêm để buộc nút trong gốc tràn và tách (move-up)
        for k in 5..=12 {
            tree.insert(k, k * 10);
        }
        assert!(tree.height() >= 3);
        assert_eq!(tree.check_invariants().unwrap(), tree.height());
    }

    #[test]
    fn insert_get_and_invariants_match_btreemap() {
        let mut tree = BPlusTree::new();
        let mut model = BTreeMap::new();
        for (i, k) in pseudo_random_keys(2_000).into_iter().enumerate() {
            assert_eq!(tree.insert(k, i), model.insert(k, i));
        }
        assert_eq!(tree.len(), model.len());
        assert_eq!(tree.check_invariants().unwrap(), tree.height());
        for (k, v) in &model {
            assert_eq!(tree.get(k), Some(v));
        }
        assert_eq!(tree.get(&-1), None);
    }

    #[test]
    fn updating_existing_key_does_not_grow_tree() {
        let mut tree = BPlusTree::new();
        assert_eq!(tree.insert(7, "a"), None);
        assert_eq!(tree.insert(7, "b"), Some("a"));
        assert_eq!(tree.len(), 1);
        assert_eq!(tree.get(&7), Some(&"b"));
        assert_eq!(tree.height(), 1);
    }

    #[test]
    fn range_scan_and_lazy_iter_match_btreemap() {
        let mut tree = BPlusTree::new();
        let mut model = BTreeMap::new();
        for k in pseudo_random_keys(1_000) {
            tree.insert(k, k * 10);
            model.insert(k, k * 10);
        }
        for (lo, hi) in [
            (0, 10_000),
            (123, 456),
            (5_000, 5_000),
            (9_990, 20_000),
            (-50, 3),
        ] {
            let expected: Vec<(i64, i64)> = model.range(lo..=hi).map(|(k, v)| (*k, *v)).collect();
            assert_eq!(tree.range(lo, hi), expected);
            let lazy: Vec<(i64, i64)> = tree.range_iter(lo, hi).map(|(k, v)| (*k, *v)).collect();
            assert_eq!(lazy, expected);
        }
        assert!(tree.range(10, 5).is_empty());
        assert_eq!(tree.range_iter(10, 5).count(), 0);
        assert_eq!(
            tree.range_iter(0, 10_000).take(5).count(),
            5.min(tree.len())
        );
    }

    #[test]
    fn leaf_chain_visits_every_key_in_order() {
        let mut tree = BPlusTree::new();
        for k in (0..100).rev() {
            tree.insert(k, ());
        }
        let mut all = Vec::new();
        for id in tree.leaf_chain() {
            let BPlusNode::Leaf { keys, .. } = tree.node(id) else {
                panic!()
            };
            all.extend_from_slice(keys);
        }
        assert_eq!(all, (0..100).collect::<Vec<_>>());
    }

    #[test]
    fn bplus_range_scan_visits_fewer_internal_pages_than_classic_btree() {
        let mut bplus = BPlusTree::new();
        let mut classic = ClassicBTree::new();
        for k in 0..200i32 {
            bplus.insert(k, k);
            classic.insert(k, k);
        }
        let (p_out, p_stats) = bplus.range_with_stats(&20, &150);
        let (c_out, c_stats) = classic.range_with_stats(&20, &150);
        assert_eq!(p_out, c_out);
        assert!(p_stats.internal_hops < c_stats.internal_hops);
        assert_eq!(p_stats.internal_hops, bplus.height() - 1);
    }

    #[test]
    fn classic_btree_supports_early_internal_hit_and_matches_btreemap() {
        let mut classic = ClassicBTree::new();
        let mut model = BTreeMap::new();
        for (i, k) in pseudo_random_keys(600).into_iter().enumerate() {
            assert_eq!(classic.insert(k, i), model.insert(k, i));
        }
        assert_eq!(classic.len(), model.len());
        classic.check_invariants().unwrap();

        // Kiểm chứng khóa nằm trong gốc trả về sớm với leaf_hops == 0
        let root_key = classic.node(classic.root_id()).keys[0];
        let (val, stats) = classic.get_with_stats(&root_key);
        assert_eq!(val, model.get(&root_key));
        assert_eq!(stats.internal_hops, 1);
        assert_eq!(stats.leaf_hops, 0);

        for (k, v) in &model {
            assert_eq!(classic.get(k), Some(v));
        }
    }

    #[test]
    fn remove_triggers_leaf_borrow_and_merge_and_root_collapse() {
        let mut tree = BPlusTree::new();
        for k in 1..=10 {
            tree.insert(k, k * 100);
        }
        let initial_height = tree.height();
        assert!(initial_height >= 2);

        // Xóa một khóa không tồn tại
        assert_eq!(tree.remove(&999), None);

        // Xóa toàn bộ các khóa theo thứ tự trộn lẫn -> phải co gốc về chiều cao 1 và trống
        for k in [5, 1, 9, 3, 7, 2, 10, 4, 8, 6] {
            assert_eq!(tree.remove(&k), Some(k * 100));
            tree.check_invariants().unwrap();
        }
        assert!(tree.is_empty());
        assert_eq!(tree.height(), 1);
        assert!(tree.stats().free_slots > 0);
    }

    #[test]
    fn randomized_mixed_insert_and_remove_preserves_invariants_across_capacities() {
        for max_keys in [3usize, 4, 5, 8] {
            let mut tree = BPlusTree::with_max_keys(max_keys).unwrap();
            let mut model = BTreeMap::new();
            let keys = pseudo_random_keys(1_200);

            for (i, &k) in keys.iter().enumerate() {
                assert_eq!(tree.insert(k, i), model.insert(k, i));
                if i % 3 == 0 {
                    let target = keys[i / 2];
                    assert_eq!(tree.remove(&target), model.remove(&target));
                }
            }
            assert_eq!(tree.len(), model.len());
            assert_eq!(tree.check_invariants().unwrap(), tree.height());
            let tree_all: Vec<_> = tree.iter().map(|(k, v)| (*k, *v)).collect();
            let model_all: Vec<_> = model.into_iter().collect();
            assert_eq!(tree_all, model_all);
        }
    }

    #[test]
    fn arena_free_list_reuses_slots_without_leaking() {
        let mut tree = BPlusTree::with_max_keys(4).unwrap();
        for k in 0..300 {
            tree.insert(k, k);
        }
        for k in 0..290 {
            assert_eq!(tree.remove(&k), Some(k));
        }
        let st_mid = tree.stats();
        assert!(st_mid.free_slots > 10);
        let slots_before = st_mid.allocated_slots;

        // Chèn lại 100 khóa mới -> lấy lại từ free_list thay vì phình Vec
        for k in 1000..1100 {
            tree.insert(k, k);
        }
        let st_after = tree.stats();
        assert_eq!(st_after.allocated_slots, slots_before);
        assert!(st_after.free_slots < st_mid.free_slots);
        tree.check_invariants().unwrap();
    }

    #[test]
    fn right_edge_skew_beats_balanced_fill_on_sequential_keys() {
        let mut bal = BPlusTree::with_config(16, SplitPolicy::Balanced).unwrap();
        let mut skew = BPlusTree::with_config(16, SplitPolicy::RightEdgeSkew).unwrap();
        for k in 0..1_000i32 {
            bal.insert(k, k);
            skew.insert(k, k);
        }
        bal.check_invariants().unwrap();
        skew.check_invariants().unwrap();

        let bal_fill = bal.stats().avg_leaf_fill_bps;
        let skew_fill = skew.stats().avg_leaf_fill_bps;
        assert!(
            bal_fill < 6_000,
            "balanced sequential fill ~50%: {bal_fill}"
        );
        assert!(skew_fill > 9_000, "right-edge skew fill >90%: {skew_fill}");
    }

    #[test]
    fn right_edge_skew_supports_deletes_and_merges_cleanly() {
        let mut skew = BPlusTree::with_config(6, SplitPolicy::RightEdgeSkew).unwrap();
        let mut model = BTreeMap::new();
        for k in 0..120i32 {
            skew.insert(k, k * 2);
            model.insert(k, k * 2);
        }
        // Xóa ngược từ rìa phải (chạm trực tiếp các lá có 1 khóa!) và từ giữa
        for k in (80..120).rev().chain(20..50) {
            assert_eq!(skew.remove(&k), model.remove(&k));
            skew.check_invariants().unwrap();
        }
        let got: Vec<_> = skew.iter().map(|(k, v)| (*k, *v)).collect();
        let exp: Vec<_> = model.into_iter().collect();
        assert_eq!(got, exp);
    }

    #[test]
    fn random_inserts_converge_near_ln2_fill_factor() {
        // Kiểm chứng định lý Yao (1978): với khóa ngẫu nhiên, độ đầy ổn định quanh ln 2 (~69%)
        let mut tree = BPlusTree::with_max_keys(32).unwrap();
        for k in pseudo_random_keys(4_000) {
            tree.insert(k, ());
        }
        tree.check_invariants().unwrap();
        let fill_bps = tree.stats().avg_leaf_fill_bps;
        assert!(
            (5_800..=8_000).contains(&fill_bps),
            "độ đầy khóa ngẫu nhiên thực tế = {fill_bps} bps"
        );
    }

    #[test]
    fn bulk_load_succeeds_across_sizes_and_rejects_bad_inputs() {
        assert_eq!(
            BPlusTree::bulk_load(vec![(1, 1)], 2, 90).unwrap_err(),
            BTreeError::InvalidMaxKeys { min: 3, got: 2 }
        );
        assert_eq!(
            BPlusTree::bulk_load(vec![(1, 1)], 4, 0).unwrap_err(),
            BTreeError::InvalidFillFactor { pct: 0 }
        );
        assert_eq!(
            BPlusTree::bulk_load(vec![(5, 1), (5, 2)], 4, 90).unwrap_err(),
            BTreeError::DuplicateBulkKey { index: 1 }
        );
        assert_eq!(
            BPlusTree::bulk_load(vec![(5, 1), (2, 2)], 4, 90).unwrap_err(),
            BTreeError::UnsortedBulkData { index: 1 }
        );

        for n in 0..=40usize {
            let entries: Vec<(usize, usize)> = (0..n).map(|i| (i * 2, i)).collect();
            let mut tree = BPlusTree::bulk_load(entries.clone(), 5, 95).unwrap();
            assert_eq!(tree.len(), n);
            tree.check_invariants().unwrap();
            let got: Vec<_> = tree.iter().map(|(k, v)| (*k, *v)).collect();
            assert_eq!(got, entries);
            // Đảm bảo vẫn tiếp tục chèn và xóa bình thường sau bulk_load
            tree.insert(999, 999);
            assert_eq!(tree.remove(&999), Some(999));
            tree.check_invariants().unwrap();
        }
    }

    #[test]
    fn bulk_load_large_tree_respects_fill_factor() {
        let entries: Vec<(i32, i32)> = (0..2_000).map(|i| (i, i)).collect();
        let tree = BPlusTree::bulk_load(entries, 20, 90).unwrap();
        tree.check_invariants().unwrap();
        let st = tree.stats();
        assert!(
            st.avg_leaf_fill_bps >= 8_500,
            "fill={}",
            st.avg_leaf_fill_bps
        );
        assert_eq!(tree.get(&1337), Some(&1337));
    }

    #[test]
    fn string_keys_work_without_copy_trait() {
        let mut tree: BPlusTree<String, u32> = BPlusTree::with_max_keys(3).unwrap();
        for (k, v) in [
            ("ha_noi", 1),
            ("da_nang", 2),
            ("sai_gon", 3),
            ("hue", 4),
            ("vinh", 5),
        ] {
            tree.insert(k.to_string(), v);
        }
        tree.check_invariants().unwrap();
        assert_eq!(tree.get(&"hue".to_string()), Some(&4));
        assert_eq!(tree.remove(&"da_nang".to_string()), Some(2));
        let keys: Vec<String> = tree.iter().map(|(k, _)| k.clone()).collect();
        assert_eq!(keys, vec!["ha_noi", "hue", "sai_gon", "vinh"]);
    }

    #[test]
    fn stale_parent_separator_after_non_underflowing_delete_stays_valid() {
        // Khi xóa 3 từ lá [3, 4, 5], lá không thiếu khóa -> khóa 3 ở cha có thể giữ làm mốc dẫn đường
        let mut tree = BPlusTree::with_max_keys(3).unwrap();
        for k in [1, 2, 3, 4, 5] {
            tree.insert(k, k);
        }
        assert_eq!(tree.remove(&3), Some(3));
        tree.check_invariants().unwrap();
        assert_eq!(tree.get(&3), None);
        assert_eq!(tree.get(&4), Some(&4));
        assert_eq!(tree.range(2, 5), vec![(2, 2), (4, 4), (5, 5)]);
    }

    #[test]
    fn lookup_stats_reflect_tree_height_and_leaf_hops() {
        let entries: Vec<(i32, i32)> = (0..100).map(|i| (i, i)).collect();
        let tree = BPlusTree::bulk_load(entries, 4, 100).unwrap();
        let (val, pt_stats) = tree.get_with_stats(&42);
        assert_eq!(val, Some(&42));
        assert_eq!(pt_stats.internal_hops, tree.height() - 1);
        assert_eq!(pt_stats.leaf_hops, 1);

        let (slice, rng_stats) = tree.range_with_stats(&10, &60);
        assert_eq!(slice.len(), 51);
        assert_eq!(rng_stats.internal_hops, tree.height() - 1);
        assert!(rng_stats.leaf_hops > 5);
    }

    #[test]
    fn classic_btree_range_matches_btreemap() {
        let mut classic = ClassicBTree::with_max_keys(4).unwrap();
        let mut model = BTreeMap::new();
        for k in pseudo_random_keys(500) {
            classic.insert(k, k * 3);
            model.insert(k, k * 3);
        }
        for (lo, hi) in [(0, 10_000), (100, 900), (4_000, 4_000)] {
            let expected: Vec<(i64, i64)> = model.range(lo..=hi).map(|(k, v)| (*k, *v)).collect();
            let (got, _) = classic.range_with_stats(&lo, &hi);
            assert_eq!(got, expected);
        }
        let (rev_got, _) = classic.range_with_stats(&50, &10);
        assert!(rev_got.is_empty());
    }

    #[test]
    fn first_and_last_track_extremes_after_inserts_and_deletes() {
        let mut tree: BPlusTree<i32, i32> = BPlusTree::default();
        assert_eq!(tree.first(), None);
        assert_eq!(tree.last(), None);

        for k in 10..=50 {
            tree.insert(k, k * 10);
        }
        assert_eq!(tree.first(), Some((&10, &100)));
        assert_eq!(tree.last(), Some((&50, &500)));

        tree.remove(&10);
        tree.remove(&50);
        assert_eq!(tree.first(), Some((&11, &110)));
        assert_eq!(tree.last(), Some((&49, &490)));
    }

    #[test]
    fn try_node_returns_none_for_freed_and_oob_ids() {
        let mut tree = BPlusTree::new();
        for k in 1..=8 {
            tree.insert(k, k);
        }
        for k in 1..=6 {
            tree.remove(&k);
        }
        assert!(tree.try_node(tree.root_id()).is_some());
        assert!(tree.try_node(999_999).is_none());
        let has_freed_slot =
            (0..tree.stats().allocated_slots).any(|id| tree.try_node(id).is_none());
        assert!(has_freed_slot);
    }

    #[test]
    fn error_display_and_classic_default_are_well_formed() {
        let classic: ClassicBTree<i32, i32> = ClassicBTree::default();
        assert!(classic.is_empty());
        assert_eq!(classic.height(), 1);
        assert_eq!(classic.node_count(), 1);
        assert_eq!(classic.check_invariants().unwrap(), 1);

        let err = BPlusTree::<i32, i32>::with_max_keys(1).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("max_keys"));
        let err_dyn: &dyn std::error::Error = &err;
        assert!(err_dyn.source().is_none());
    }
}
