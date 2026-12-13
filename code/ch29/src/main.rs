#![forbid(unsafe_code)]

//! Chương 29: Cây, Cây nhị phân tìm kiếm & Duyệt đệ quy an toàn
//! (Trees, Binary Search Trees & Safe Recursive Traversals).

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::fmt;
use std::mem;

// ============================================================================
// 1. CẤU TRÚC NÚT & CÂY NHỊ PHÂN TÌM KIẾM AN TOÀN (BOX<T> + ITERATIVE DROP)
// ============================================================================

/// Lỗi khi dựng cây BST trực tiếp từ lát cắt khóa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BstError {
    NotStrictlySorted { index: usize },
}

impl fmt::Display for BstError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotStrictlySorted { index } => write!(
                f,
                "lát cắt đầu vào không tăng ngặt hoặc chứa khóa trùng tại chỉ số {index}"
            ),
        }
    }
}

impl std::error::Error for BstError {}

/// Một nút trong cây nhị phân sở hữu độc quyền hai cây con qua `Option<Box<TreeNode<T>>>`.
/// Nhờ Tối ưu hóa Khe trống (NPO), mỗi trường liên kết chỉ chiếm đúng `size_of::<usize>()` byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode<T> {
    pub value: T,
    pub left: Option<Box<TreeNode<T>>>,
    pub right: Option<Box<TreeNode<T>>>,
}

impl<T> TreeNode<T> {
    /// Khởi tạo một nút lá mới với hai nhánh con `None`.
    pub fn new(value: T) -> Self {
        Self {
            value,
            left: None,
            right: None,
        }
    }

    /// Gấp cây con theo trung thứ tự (Trái -> Gốc -> Phải) — phép gấp catamorphism.
    pub fn fold_in_order<A, F>(&self, init: A, f: &mut F) -> A
    where
        F: FnMut(A, &T) -> A,
    {
        let mut acc = init;
        if let Some(left) = &self.left {
            acc = left.fold_in_order(acc, f);
        }
        acc = f(acc, &self.value);
        if let Some(right) = &self.right {
            acc = right.fold_in_order(acc, f);
        }
        acc
    }

    /// Gấp cây con theo hậu thứ tự (Trái -> Phải -> Gốc) — tự nhiên cho tính toán từ lá lên gốc.
    pub fn fold_post_order<A, F>(&self, init: A, f: &mut F) -> A
    where
        F: FnMut(A, &T) -> A,
    {
        let mut acc = init;
        if let Some(left) = &self.left {
            acc = left.fold_post_order(acc, f);
        }
        if let Some(right) = &self.right {
            acc = right.fold_post_order(acc, f);
        }
        f(acc, &self.value)
    }
}

/// Cây nhị phân tìm kiếm (Binary Search Tree) không trùng lặp khóa, 100% Safe Rust.
/// Ràng buộc `T: Ord` được đặt trên khối `impl` thay vì định nghĩa `struct`
/// để `Drop`, `len`, `is_empty` và các phép duyệt đọc hoạt động với mọi `T`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinarySearchTree<T> {
    root: Option<Box<TreeNode<T>>>,
    size: usize,
}

impl<T> Drop for BinarySearchTree<T> {
    /// Giải phóng toàn bộ nút bằng ngăn xếp tường minh trên Heap.
    /// Tránh tràn ngăn xếp cuộc gọi (Stack Overflow) khi cây suy biến sâu hàng trăm nghìn tầng.
    fn drop(&mut self) {
        dismantle_iteratively(self.root.take());
    }
}

fn dismantle_iteratively<T>(root: Option<Box<TreeNode<T>>>) {
    let Some(first) = root else {
        return;
    };
    let mut stack = vec![first];
    while let Some(mut node) = stack.pop() {
        if let Some(left) = node.left.take() {
            stack.push(left);
        }
        if let Some(right) = node.right.take() {
            stack.push(right);
        }
        // Lúc này `node.left` và `node.right` đều là `None`: hủy `node` chỉ tốn O(1) khung Stack.
    }
}

impl<T> BinarySearchTree<T> {
    /// Khởi tạo cây BST rỗng (0 byte cấp phát trên Heap).
    pub fn new() -> Self {
        Self {
            root: None,
            size: 0,
        }
    }

    /// Trả về số lượng nút hiện có trong cây trong O(1).
    pub fn len(&self) -> usize {
        self.size
    }

    /// Kiểm tra cây có đang rỗng hay không trong O(1).
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// Xóa sạch toàn bộ cây theo cơ chế lặp an toàn O(1) ngăn xếp cuộc gọi.
    pub fn clear(&mut self) {
        dismantle_iteratively(self.root.take());
        self.size = 0;
    }

    /// Cho phép kiểm tra nút gốc từ ngoài cấu trúc (chỉ đọc) phục vụ phân tích cấu trúc cây.
    pub fn root_value(&self) -> Option<&T> {
        self.root.as_deref().map(|n| &n.value)
    }

    /// Tính chiều cao của cây (cây rỗng = 0, một nút lá = 1).
    /// Dùng duyệt theo tầng (`VecDeque`) để an toàn ngăn xếp ngay cả khi cây suy biến sâu.
    pub fn height(&self) -> usize {
        let Some(root) = self.root.as_deref() else {
            return 0;
        };
        let mut queue = VecDeque::new();
        queue.push_back(root);
        let mut levels = 0;
        while !queue.is_empty() {
            let level_len = queue.len();
            levels += 1;
            for _ in 0..level_len {
                if let Some(node) = queue.pop_front() {
                    if let Some(left) = node.left.as_deref() {
                        queue.push_back(left);
                    }
                    if let Some(right) = node.right.as_deref() {
                        queue.push_back(right);
                    }
                }
            }
        }
        levels
    }

    /// Duyệt trung thứ tự đệ quy (In-order: Trái -> Gốc -> Phải).
    /// Với BST hợp lệ, kết quả luôn tăng dần ngặt.
    pub fn in_order_walk(&self) -> Vec<&T> {
        let mut out = Vec::with_capacity(self.size);
        Self::collect_in_order(&self.root, &mut out);
        out
    }

    fn collect_in_order<'a>(node: &'a Option<Box<TreeNode<T>>>, out: &mut Vec<&'a T>) {
        if let Some(current) = node {
            Self::collect_in_order(&current.left, out);
            out.push(&current.value);
            Self::collect_in_order(&current.right, out);
        }
    }

    /// Duyệt trung thứ tự bằng ngăn xếp tường minh trên Heap — miễn nhiễm Stack Overflow.
    pub fn in_order_iterative(&self) -> Vec<&T> {
        let mut out = Vec::with_capacity(self.size);
        let mut stack: Vec<&TreeNode<T>> = Vec::new();
        let mut current = self.root.as_deref();

        while current.is_some() || !stack.is_empty() {
            while let Some(node) = current {
                stack.push(node);
                current = node.left.as_deref();
            }
            if let Some(node) = stack.pop() {
                out.push(&node.value);
                current = node.right.as_deref();
            }
        }
        out
    }

    /// Duyệt tiền thứ tự đệ quy (Pre-order: Gốc -> Trái -> Phải).
    /// Thứ tự này cho phép lưu và dựng lại nguyên hình dạng cây ban đầu.
    pub fn pre_order_walk(&self) -> Vec<&T> {
        let mut out = Vec::with_capacity(self.size);
        Self::collect_pre_order(&self.root, &mut out);
        out
    }

    fn collect_pre_order<'a>(node: &'a Option<Box<TreeNode<T>>>, out: &mut Vec<&'a T>) {
        if let Some(current) = node {
            out.push(&current.value);
            Self::collect_pre_order(&current.left, out);
            Self::collect_pre_order(&current.right, out);
        }
    }

    /// Duyệt hậu thứ tự đệ quy (Post-order: Trái -> Phải -> Gốc).
    pub fn post_order_walk(&self) -> Vec<&T> {
        let mut out = Vec::with_capacity(self.size);
        Self::collect_post_order(&self.root, &mut out);
        out
    }

    fn collect_post_order<'a>(node: &'a Option<Box<TreeNode<T>>>, out: &mut Vec<&'a T>) {
        if let Some(current) = node {
            Self::collect_post_order(&current.left, out);
            Self::collect_post_order(&current.right, out);
            out.push(&current.value);
        }
    }

    /// Duyệt theo từng tầng (Level-order / BFS) dùng `VecDeque`.
    pub fn level_order_walk(&self) -> Vec<&T> {
        let mut out = Vec::with_capacity(self.size);
        let Some(root) = self.root.as_deref() else {
            return out;
        };
        let mut queue = VecDeque::new();
        queue.push_back(root);
        while let Some(node) = queue.pop_front() {
            out.push(&node.value);
            if let Some(left) = node.left.as_deref() {
                queue.push_back(left);
            }
            if let Some(right) = node.right.as_deref() {
                queue.push_back(right);
            }
        }
        out
    }

    /// Gấp toàn bộ cây theo trung thứ tự bằng phép `fold`.
    pub fn fold_in_order<A, F>(&self, init: A, mut f: F) -> A
    where
        F: FnMut(A, &T) -> A,
    {
        match &self.root {
            None => init,
            Some(root) => root.fold_in_order(init, &mut f),
        }
    }

    /// Gấp toàn bộ cây theo hậu thứ tự bằng phép `fold`.
    pub fn fold_post_order<A, F>(&self, init: A, mut f: F) -> A
    where
        F: FnMut(A, &T) -> A,
    {
        match &self.root {
            None => init,
            Some(root) => root.fold_post_order(init, &mut f),
        }
    }

    /// Trả về bộ lặp lười biếng duyệt trung thứ tự theo chuẩn `Iterator<Item = &T>`.
    /// Chỉ giữ tối đa O(h) con trỏ mượn trên ngăn xếp Heap tại mọi thời điểm.
    pub fn iter(&self) -> BstIter<'_, T> {
        let mut iter = BstIter { stack: Vec::new() };
        iter.push_left_spine(self.root.as_deref());
        iter
    }
}

/// Bộ lặp lười biếng trung thứ tự cho `BinarySearchTree<T>`.
pub struct BstIter<'a, T> {
    stack: Vec<&'a TreeNode<T>>,
}

impl<'a, T> BstIter<'a, T> {
    fn push_left_spine(&mut self, mut node: Option<&'a TreeNode<T>>) {
        while let Some(current) = node {
            self.stack.push(current);
            node = current.left.as_deref();
        }
    }
}

impl<'a, T> Iterator for BstIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.stack.pop()?;
        self.push_left_spine(node.right.as_deref());
        Some(&node.value)
    }
}

impl<'a, T> IntoIterator for &'a BinarySearchTree<T> {
    type Item = &'a T;
    type IntoIter = BstIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T: Ord> BinarySearchTree<T> {
    /// Chèn khóa mới theo con trỏ lặp `&mut Option<Box<TreeNode<T>>>`.
    /// Trả về `true` nếu chèn thành công, `false` nếu khóa đã tồn tại (không trùng lặp).
    pub fn insert(&mut self, value: T) -> bool {
        let mut slot = &mut self.root;
        while let Some(ord) = slot.as_ref().map(|node| value.cmp(&node.value)) {
            match ord {
                Ordering::Less => {
                    if let Some(node) = slot {
                        slot = &mut node.left;
                    }
                }
                Ordering::Greater => {
                    if let Some(node) = slot {
                        slot = &mut node.right;
                    }
                }
                Ordering::Equal => return false,
            }
        }
        *slot = Some(Box::new(TreeNode::new(value)));
        self.size += 1;
        true
    }

    /// Dựng cây BST cân bằng chiều cao tối thiểu từ lát cắt đã sắp xếp tăng dần ngặt.
    pub fn from_sorted_slice(sorted: &[T]) -> Result<Self, BstError>
    where
        T: Clone,
    {
        for i in 1..sorted.len() {
            if sorted[i - 1] >= sorted[i] {
                return Err(BstError::NotStrictlySorted { index: i });
            }
        }
        fn build<T: Clone>(slice: &[T]) -> Option<Box<TreeNode<T>>> {
            if slice.is_empty() {
                return None;
            }
            let mid = slice.len() / 2;
            let mut node = TreeNode::new(slice[mid].clone());
            node.left = build(&slice[..mid]);
            node.right = build(&slice[mid + 1..]);
            Some(Box::new(node))
        }
        Ok(Self {
            root: build(sorted),
            size: sorted.len(),
        })
    }

    /// Kiểm tra khóa có tồn tại trong cây hay không với độ phức tạp O(h).
    pub fn contains_key(&self, value: &T) -> bool {
        self.get(value).is_some()
    }

    /// Tìm và trả về tham chiếu tới khóa trong cây (nếu tồn tại).
    pub fn get(&self, value: &T) -> Option<&T> {
        let mut current = self.root.as_deref();
        while let Some(node) = current {
            match value.cmp(&node.value) {
                Ordering::Equal => return Some(&node.value),
                Ordering::Less => current = node.left.as_deref(),
                Ordering::Greater => current = node.right.as_deref(),
            }
        }
        None
    }

    /// Trả về khóa nhỏ nhất hiện có (tương đương `BTreeSet::first`).
    pub fn first(&self) -> Option<&T> {
        let mut current = self.root.as_deref()?;
        while let Some(left) = current.left.as_deref() {
            current = left;
        }
        Some(&current.value)
    }

    /// Trả về khóa lớn nhất hiện có (tương đương `BTreeSet::last`).
    pub fn last(&self) -> Option<&T> {
        let mut current = self.root.as_deref()?;
        while let Some(right) = current.right.as_deref() {
            current = right;
        }
        Some(&current.value)
    }

    /// Xóa một khóa khỏi cây theo thuật toán Hibbard 3 trường hợp trong 100% Safe Rust,
    /// không đòi hỏi `T: Clone` và giữ nguyên bất biến BST.
    pub fn remove(&mut self, value: &T) -> Option<T> {
        let mut slot = &mut self.root;
        while let Some(ord) = slot.as_ref().map(|node| value.cmp(&node.value)) {
            match ord {
                Ordering::Less => {
                    if let Some(node) = slot {
                        slot = &mut node.left;
                    }
                }
                Ordering::Greater => {
                    if let Some(node) = slot {
                        slot = &mut node.right;
                    }
                }
                Ordering::Equal => {
                    let removed = Self::unlink_slot(slot);
                    self.size -= 1;
                    return Some(removed);
                }
            }
        }
        None
    }

    fn unlink_slot(slot: &mut Option<Box<TreeNode<T>>>) -> T {
        let Some(mut boxed) = slot.take() else {
            unreachable!("đã kiểm tra khớp khóa trước khi gọi unlink_slot");
        };

        match (boxed.left.is_some(), boxed.right.is_some()) {
            (false, false) => {
                *slot = None;
                boxed.value
            }
            (true, false) => {
                *slot = boxed.left.take();
                boxed.value
            }
            (false, true) => {
                *slot = boxed.right.take();
                boxed.value
            }
            (true, true) => {
                let successor = Self::take_min(&mut boxed.right);
                let old_value = mem::replace(&mut boxed.value, successor.value);
                *slot = Some(boxed);
                old_value
            }
        }
    }

    fn take_min(mut slot: &mut Option<Box<TreeNode<T>>>) -> Box<TreeNode<T>> {
        while slot.as_ref().is_some_and(|node| node.left.is_some()) {
            if let Some(node) = slot {
                slot = &mut node.left;
            }
        }
        let Some(mut min_node) = slot.take() else {
            unreachable!("cây con phải luôn chứa ít nhất một nút khi xóa nút 2 con");
        };
        *slot = min_node.right.take();
        min_node
    }

    /// Truy vấn tất cả khóa nằm trong đoạn đóng `[low, high]` theo thứ tự tăng dần.
    /// Cắt tỉa nhánh ngoài biên nên đạt O(h + K) với K là số khóa thỏa mãn.
    pub fn range(&self, low: &T, high: &T) -> Vec<&T> {
        let mut out = Vec::new();
        if low > high {
            return out;
        }
        fn collect_range<'a, T: Ord>(
            node: Option<&'a TreeNode<T>>,
            low: &T,
            high: &T,
            out: &mut Vec<&'a T>,
        ) {
            let Some(current) = node else {
                return;
            };
            if &current.value > low {
                collect_range(current.left.as_deref(), low, high, out);
            }
            if &current.value >= low && &current.value <= high {
                out.push(&current.value);
            }
            if &current.value < high {
                collect_range(current.right.as_deref(), low, high, out);
            }
        }
        collect_range(self.root.as_deref(), low, high, &mut out);
        out
    }

    /// Trả về khóa nhỏ thứ `k` (chỉ số bắt đầu từ `0`) bằng bộ lặp lười không cấp phát mảng phụ.
    pub fn kth_smallest(&self, k: usize) -> Option<&T> {
        self.iter().nth(k)
    }

    /// Kiểm chứng bất biến toàn cục của BST (lan truyền cận `(min, max)` xuống từng nhánh)
    /// đồng thời đối chiếu số lượng nút thực tế với trường `size`.
    pub fn is_valid_bst(&self) -> bool {
        let Some(root) = self.root.as_deref() else {
            return self.size == 0;
        };
        let mut stack: Vec<(&TreeNode<T>, Option<&T>, Option<&T>)> = vec![(root, None, None)];
        let mut counted = 0usize;

        while let Some((node, min_bound, max_bound)) = stack.pop() {
            if let Some(min) = min_bound
                && &node.value <= min
            {
                return false;
            }
            if let Some(max) = max_bound
                && &node.value >= max
            {
                return false;
            }
            counted += 1;
            if let Some(left) = node.left.as_deref() {
                stack.push((left, min_bound, Some(&node.value)));
            }
            if let Some(right) = node.right.as_deref() {
                stack.push((right, Some(&node.value), max_bound));
            }
        }
        counted == self.size
    }
}

impl<T> Default for BinarySearchTree<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Ord> FromIterator<T> for BinarySearchTree<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut tree = Self::new();
        for item in iter {
            tree.insert(item);
        }
        tree
    }
}

// ============================================================================
// 2. CÂY CÚ PHÁP TRỪU TƯỢNG BIỂU THỨC (AST): PRE / IN / POST-ORDER & AN TOÀN ĐỘ SÂU
// ============================================================================

/// Phép toán hai ngôi trong cây cú pháp biểu thức số học.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExprOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl ExprOp {
    fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
        }
    }
}

/// Lỗi khi định giá cây biểu thức đệ quy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprError {
    DepthExceeded { max_depth: usize },
    DivisionByZero,
    ArithmeticOverflow { op: ExprOp },
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DepthExceeded { max_depth } => write!(
                f,
                "độ sâu cây biểu thức vượt ngưỡng an toàn {max_depth} (chặn tràn ngăn xếp)"
            ),
            Self::DivisionByZero => write!(f, "lỗi chia cho 0 khi định giá nút AST"),
            Self::ArithmeticOverflow { op } => {
                write!(f, "tràn số nguyên 64-bit tại toán tử '{}'", op.symbol())
            }
        }
    }
}

impl std::error::Error for ExprError {}

/// Cây cú pháp trừu tượng (Abstract Syntax Tree) minh họa ba phép duyệt ngoài ngữ cảnh BST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprNode {
    Literal(i64),
    Binary {
        op: ExprOp,
        left: Box<ExprNode>,
        right: Box<ExprNode>,
    },
}

impl ExprNode {
    pub fn lit(value: i64) -> Self {
        Self::Literal(value)
    }

    pub fn binary(op: ExprOp, left: ExprNode, right: ExprNode) -> Self {
        Self::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    /// Định giá đệ quy có kiểm soát độ sâu tối đa để không bao giờ gây Stack Overflow.
    pub fn eval(&self, max_depth: usize) -> Result<i64, ExprError> {
        self.eval_at(1, max_depth)
    }

    fn eval_at(&self, depth: usize, max_depth: usize) -> Result<i64, ExprError> {
        if depth > max_depth {
            return Err(ExprError::DepthExceeded { max_depth });
        }
        match self {
            Self::Literal(v) => Ok(*v),
            Self::Binary { op, left, right } => {
                let lhs = left.eval_at(depth + 1, max_depth)?;
                let rhs = right.eval_at(depth + 1, max_depth)?;
                let res = match op {
                    ExprOp::Add => lhs.checked_add(rhs),
                    ExprOp::Sub => lhs.checked_sub(rhs),
                    ExprOp::Mul => lhs.checked_mul(rhs),
                    ExprOp::Div => {
                        if rhs == 0 {
                            return Err(ExprError::DivisionByZero);
                        }
                        lhs.checked_div(rhs)
                    }
                };
                res.ok_or(ExprError::ArithmeticOverflow { op: *op })
            }
        }
    }

    /// Tiền thứ tự (Pre-order): xuất ký pháp Ba Lan tiền tố (S-expression).
    pub fn to_prefix(&self) -> String {
        match self {
            Self::Literal(v) => v.to_string(),
            Self::Binary { op, left, right } => {
                format!(
                    "({} {} {})",
                    op.symbol(),
                    left.to_prefix(),
                    right.to_prefix()
                )
            }
        }
    }

    /// Trung thứ tự (In-order): xuất biểu thức trung tố quen thuộc.
    pub fn to_infix(&self) -> String {
        match self {
            Self::Literal(v) => v.to_string(),
            Self::Binary { op, left, right } => {
                format!("({} {} {})", left.to_infix(), op.symbol(), right.to_infix())
            }
        }
    }

    /// Hậu thứ tự (Post-order): sinh chuỗi token RPN cho máy ảo ngăn xếp (Chương 28).
    pub fn to_rpn(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_rpn(&mut out);
        out
    }

    fn collect_rpn(&self, out: &mut Vec<String>) {
        match self {
            Self::Literal(v) => out.push(v.to_string()),
            Self::Binary { op, left, right } => {
                left.collect_rpn(out);
                right.collect_rpn(out);
                out.push(op.symbol().to_string());
            }
        }
    }

    /// Đếm tổng số nút trong cây cú pháp.
    pub fn node_count(&self) -> usize {
        match self {
            Self::Literal(_) => 1,
            Self::Binary { left, right, .. } => 1 + left.node_count() + right.node_count(),
        }
    }
}

// ============================================================================
// 3. CÂY PHÂN CẤP THƯ MỤC: DUYỆT HẬU THỨ TỰ & TIỀN THỨ TỰ TRONG HỆ THỐNG TỆP
// ============================================================================

/// Mô hình cây thư mục đơn giản minh họa phép duyệt hậu thứ tự (tính dung lượng)
/// và tiền thứ tự (xây đường dẫn từ gốc xuống lá).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsEntry {
    File {
        name: String,
        bytes: u64,
    },
    Dir {
        name: String,
        children: Vec<FsEntry>,
    },
}

impl FsEntry {
    pub fn file(name: &str, bytes: u64) -> Self {
        Self::File {
            name: name.to_string(),
            bytes,
        }
    }

    pub fn dir(name: &str, children: Vec<FsEntry>) -> Self {
        Self::Dir {
            name: name.to_string(),
            children,
        }
    }

    /// Duyệt hậu thứ tự (Post-order): tổng hợp dung lượng các nút con trước khi cộng cho thư mục cha.
    pub fn total_bytes(&self) -> u64 {
        match self {
            Self::File { bytes, .. } => *bytes,
            Self::Dir { children, .. } => children.iter().map(Self::total_bytes).sum(),
        }
    }

    /// Duyệt tiền thứ tự (Pre-order): thu thập đường dẫn đầy đủ của các tệp khớp phần mở rộng.
    pub fn find_by_extension(&self, ext: &str) -> Vec<String> {
        let mut results = Vec::new();
        self.collect_by_ext("", ext, &mut results);
        results
    }

    fn collect_by_ext(&self, prefix: &str, ext: &str, out: &mut Vec<String>) {
        match self {
            Self::File { name, .. } => {
                let path = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}/{name}")
                };
                if name.ends_with(ext) {
                    out.push(path);
                }
            }
            Self::Dir { name, children } => {
                let next_prefix = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}/{name}")
                };
                for child in children {
                    child.collect_by_ext(&next_prefix, ext, out);
                }
            }
        }
    }
}

// ============================================================================
// CHƯƠNG TRÌNH MINH HỌA CHÍNH
// ============================================================================

fn main() {
    println!("==================================================================");
    println!("  CHƯƠNG 29: CÂY, BST & DUYỆT ĐỆ QUY AN TOÀN TRONG RUST 2024");
    println!("==================================================================");

    // 1. Kiểm chứng kích thước con trỏ NPO
    println!(
        "[1] Kích thước Option<Box<TreeNode<i32>>> trên Stack = {} bytes (NPO!)",
        mem::size_of::<Option<Box<TreeNode<i32>>>>()
    );
    assert_eq!(
        mem::size_of::<Option<Box<TreeNode<i32>>>>(),
        mem::size_of::<usize>()
    );

    // 2. Nạp cây BST cân đối mẫu [50, 30, 70, 20, 40, 60, 80]
    let mut bst: BinarySearchTree<i32> = [50, 30, 70, 20, 40, 60, 80].into_iter().collect();
    assert_eq!(bst.len(), 7);
    assert!(!bst.is_empty());
    assert_eq!(bst.root_value(), Some(&50));
    assert_eq!(bst.height(), 3);
    assert_eq!(bst.first(), Some(&20));
    assert_eq!(bst.last(), Some(&80));
    assert_eq!(bst.kth_smallest(3), Some(&50));
    assert!(bst.is_valid_bst());

    println!(
        "[2] BST mẫu: len={}, height={}, root={:?}, min={:?}, max={:?}",
        bst.len(),
        bst.height(),
        bst.root_value(),
        bst.first(),
        bst.last()
    );

    // 3. Bốn phép duyệt + fold + bộ lặp lười
    let in_order = bst.in_order_walk();
    let in_iter = bst.in_order_iterative();
    let pre_order = bst.pre_order_walk();
    let post_order = bst.post_order_walk();
    let level_order = bst.level_order_walk();
    let lazy_top3: Vec<i32> = (&bst).into_iter().take(3).copied().collect();
    let sum_in = bst.fold_in_order(0, |acc, &x| acc + x);
    let sum_post = bst.fold_post_order(0, |acc, &x| acc + x);

    assert_eq!(in_order, in_iter);
    assert_eq!(in_order, vec![&20, &30, &40, &50, &60, &70, &80]);
    assert_eq!(pre_order, vec![&50, &30, &20, &40, &70, &60, &80]);
    assert_eq!(post_order, vec![&20, &40, &30, &60, &80, &70, &50]);
    assert_eq!(level_order, vec![&50, &30, &70, &20, &40, &60, &80]);
    assert_eq!(lazy_top3, vec![20, 30, 40]);
    assert_eq!(sum_in, 350);
    assert_eq!(sum_post, 350);

    println!("[3] In-order={in_order:?} | BFS={level_order:?} | sum={sum_in}");

    // 4. Tìm kiếm, truy vấn khoảng và xóa 3 trường hợp (Hibbard Deletion)
    assert!(bst.contains_key(&40));
    assert_eq!(bst.get(&60), Some(&60));
    assert_eq!(bst.range(&25, &65), vec![&30, &40, &50, &60]);

    assert_eq!(bst.remove(&20), Some(20)); // Xóa nút lá
    assert_eq!(bst.remove(&30), Some(30)); // Xóa nút 1 con (40 lên thay)
    assert_eq!(bst.remove(&50), Some(50)); // Xóa gốc 2 con (60 lên thay)
    assert!(bst.is_valid_bst());
    assert_eq!(bst.in_order_walk(), vec![&40, &60, &70, &80]);
    bst.clear();
    assert!(bst.is_empty());

    // 5. Cây suy biến vs Dựng cân bằng từ lát cắt đã sắp
    let sorted = [10, 20, 30, 40, 50, 60, 70];
    let mut skewed = BinarySearchTree::new();
    for x in sorted {
        assert!(skewed.insert(x));
    }
    let balanced = BinarySearchTree::from_sorted_slice(&sorted).expect("dãy đã sắp ngặt");
    assert_eq!(skewed.height(), 7);
    assert_eq!(balanced.height(), 3);
    println!(
        "[4] Cây suy biến height={} vs Cây cân bằng từ lát cắt height={}",
        skewed.height(),
        balanced.height()
    );

    // 6. Cây cú pháp biểu thức (AST) & Duyệt hệ thống tệp
    let ast = ExprNode::binary(
        ExprOp::Mul,
        ExprNode::binary(ExprOp::Add, ExprNode::lit(10), ExprNode::lit(5)),
        ExprNode::binary(ExprOp::Sub, ExprNode::lit(8), ExprNode::lit(2)),
    );
    assert_eq!(ast.node_count(), 7);
    assert_eq!(ast.eval(8), Ok(90));
    assert_eq!(ast.to_infix(), "((10 + 5) * (8 - 2))");
    assert_eq!(ast.to_prefix(), "(* (+ 10 5) (- 8 2))");
    assert_eq!(ast.to_rpn(), vec!["10", "5", "+", "8", "2", "-", "*"]);
    println!(
        "[5] AST: infix={} => {}",
        ast.to_infix(),
        ast.eval(8).unwrap_or(0)
    );

    let workspace = FsEntry::dir(
        "learn-rs",
        vec![
            FsEntry::dir(
                "src",
                vec![
                    FsEntry::file("main.rs", 2400),
                    FsEntry::file("tree.rs", 5100),
                ],
            ),
            FsEntry::file("Cargo.toml", 320),
        ],
    );
    assert_eq!(workspace.total_bytes(), 7820);
    assert_eq!(
        workspace.find_by_extension(".rs"),
        vec!["learn-rs/src/main.rs", "learn-rs/src/tree.rs"]
    );
    println!(
        "[6] Tổng dung lượng workspace = {} bytes",
        workspace.total_bytes()
    );
}

// ============================================================================
// BỘ KIỂM THỬ ĐƠN VỊ (UNIT TESTS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn sample_tree() -> BinarySearchTree<i32> {
        [50, 30, 70, 20, 40, 60, 80].into_iter().collect()
    }

    /// Cảm biến kiểm chứng mọi nút đều được giải phóng đúng 1 lần khi xóa hoặc Drop.
    #[derive(Debug, Eq)]
    struct TrackedKey {
        key: i32,
        live: Rc<Cell<usize>>,
    }

    impl TrackedKey {
        fn new(key: i32, live: &Rc<Cell<usize>>) -> Self {
            live.set(live.get() + 1);
            Self {
                key,
                live: Rc::clone(live),
            }
        }
    }

    impl Drop for TrackedKey {
        fn drop(&mut self) {
            self.live.set(self.live.get() - 1);
        }
    }

    impl PartialEq for TrackedKey {
        fn eq(&self, other: &Self) -> bool {
            self.key == other.key
        }
    }

    impl PartialOrd for TrackedKey {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl Ord for TrackedKey {
        fn cmp(&self, other: &Self) -> Ordering {
            self.key.cmp(&other.key)
        }
    }

    #[test]
    fn niche_optimization_keeps_option_box_at_pointer_size() {
        assert_eq!(
            mem::size_of::<Option<Box<TreeNode<i32>>>>(),
            mem::size_of::<usize>()
        );
        assert_eq!(
            mem::size_of::<BinarySearchTree<i32>>(),
            2 * mem::size_of::<usize>()
        );
    }

    #[test]
    fn empty_tree_boundary_invariants() {
        let tree: BinarySearchTree<i32> = BinarySearchTree::default();
        assert!(tree.is_empty());
        assert_eq!(tree.len(), 0);
        assert_eq!(tree.height(), 0);
        assert_eq!(tree.root_value(), None);
        assert_eq!(tree.first(), None);
        assert_eq!(tree.last(), None);
        assert_eq!(tree.get(&10), None);
        assert!(!tree.contains_key(&10));
        assert!(tree.in_order_walk().is_empty());
        assert!(tree.pre_order_walk().is_empty());
        assert!(tree.post_order_walk().is_empty());
        assert!(tree.level_order_walk().is_empty());
        assert!(tree.is_valid_bst());
    }

    #[test]
    fn single_node_tree_invariants() {
        let mut tree = BinarySearchTree::new();
        assert!(tree.insert(42));
        assert_eq!(tree.len(), 1);
        assert_eq!(tree.height(), 1);
        assert_eq!(tree.first(), Some(&42));
        assert_eq!(tree.last(), Some(&42));
        assert_eq!(tree.kth_smallest(0), Some(&42));
        assert_eq!(tree.kth_smallest(1), None);
        assert_eq!(tree.remove(&42), Some(42));
        assert!(tree.is_empty());
        assert_eq!(tree.height(), 0);
    }

    #[test]
    fn no_duplicate_inserts_preserves_size() {
        let mut tree = BinarySearchTree::new();
        assert!(tree.insert(5));
        assert!(!tree.insert(5));
        assert!(!tree.insert(5));
        assert_eq!(tree.len(), 1);
        assert!(tree.is_valid_bst());
    }

    #[test]
    fn four_traversals_match_canonical_orders() {
        let tree = sample_tree();
        assert_eq!(
            tree.in_order_walk(),
            vec![&20, &30, &40, &50, &60, &70, &80]
        );
        assert_eq!(tree.in_order_iterative(), tree.in_order_walk());
        assert_eq!(
            tree.pre_order_walk(),
            vec![&50, &30, &20, &40, &70, &60, &80]
        );
        assert_eq!(
            tree.post_order_walk(),
            vec![&20, &40, &30, &60, &80, &70, &50]
        );
        assert_eq!(
            tree.level_order_walk(),
            vec![&50, &30, &70, &20, &40, &60, &80]
        );
    }

    #[test]
    fn lazy_iterator_yields_sorted_sequence_without_materializing_vec() {
        let tree = sample_tree();
        let first_four: Vec<i32> = tree.iter().take(4).copied().collect();
        assert_eq!(first_four, vec![20, 30, 40, 50]);
        let all: Vec<i32> = (&tree).into_iter().copied().collect();
        assert_eq!(all, vec![20, 30, 40, 50, 60, 70, 80]);
    }

    #[test]
    fn fold_in_order_and_post_order_compute_aggregates_on_strings() {
        let tree: BinarySearchTree<String> = ["delta", "beta", "alpha", "gamma"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let joined = tree.fold_in_order(String::new(), |mut acc, s| {
            if !acc.is_empty() {
                acc.push(',');
            }
            acc.push_str(s);
            acc
        });
        assert_eq!(joined, "alpha,beta,delta,gamma");

        let count = tree.fold_post_order(0usize, |acc, _| acc + 1);
        assert_eq!(count, 4);
    }

    #[test]
    fn range_query_prunes_and_returns_closed_interval() {
        let tree = sample_tree();
        assert_eq!(
            tree.range(&20, &80),
            vec![&20, &30, &40, &50, &60, &70, &80]
        );
        assert_eq!(tree.range(&31, &69), vec![&40, &50, &60]);
        assert_eq!(tree.range(&40, &40), vec![&40]);
        assert!(tree.range(&70, &20).is_empty());
        assert!(tree.range(&85, &100).is_empty());
    }

    #[test]
    fn remove_leaf_and_missing_key() {
        let mut tree = sample_tree();
        assert_eq!(tree.remove(&999), None);
        assert_eq!(tree.len(), 7);

        assert_eq!(tree.remove(&20), Some(20));
        assert_eq!(tree.len(), 6);
        assert!(!tree.contains_key(&20));
        assert!(tree.is_valid_bst());
        assert_eq!(tree.in_order_walk(), vec![&30, &40, &50, &60, &70, &80]);
    }

    #[test]
    fn remove_node_with_single_left_or_right_child() {
        let mut tree = BinarySearchTree::new();
        for x in [50, 30, 70, 20, 80] {
            tree.insert(x);
        }
        // 30 chỉ có con trái (20); 70 chỉ có con phải (80)
        assert_eq!(tree.remove(&30), Some(30));
        assert_eq!(tree.remove(&70), Some(70));
        assert!(tree.is_valid_bst());
        assert_eq!(tree.in_order_walk(), vec![&20, &50, &80]);
        assert_eq!(tree.height(), 2);
    }

    #[test]
    fn remove_two_child_node_when_right_child_is_immediate_successor() {
        let mut tree = sample_tree();
        // Xóa 30: con phải của 30 là 40 (không có con trái) và có thể mang con phải riêng
        tree.insert(45);
        assert_eq!(tree.remove(&30), Some(30));
        assert!(tree.is_valid_bst());
        assert_eq!(
            tree.in_order_walk(),
            vec![&20, &40, &45, &50, &60, &70, &80]
        );
    }

    #[test]
    fn remove_two_child_root_when_successor_lies_deep_with_right_subtree() {
        let mut tree = BinarySearchTree::new();
        for x in [50, 20, 80, 60, 90, 65] {
            tree.insert(x);
        }
        // Kế nhiệm của 50 là 60 (sâu hơn trong nhánh phải, có con phải 65)
        assert_eq!(tree.remove(&50), Some(50));
        assert_eq!(tree.root_value(), Some(&60));
        assert!(tree.is_valid_bst());
        assert_eq!(tree.in_order_walk(), vec![&20, &60, &65, &80, &90]);
    }

    #[test]
    fn remove_all_elements_without_clone_on_non_copy_strings() {
        let mut tree = BinarySearchTree::new();
        let keys = ["m", "d", "t", "a", "f", "p", "z"];
        for k in keys {
            tree.insert(k.to_string());
        }
        for k in ["m", "d", "p", "a", "z", "t", "f"] {
            assert_eq!(tree.remove(&k.to_string()).as_deref(), Some(k));
            assert!(tree.is_valid_bst());
        }
        assert!(tree.is_empty());
        assert_eq!(tree.height(), 0);
    }

    #[test]
    fn tracked_keys_prove_zero_leaks_across_insert_remove_and_drop() {
        let live = Rc::new(Cell::new(0));
        {
            let mut tree = BinarySearchTree::new();
            for k in [50, 30, 70, 20, 40, 60, 80] {
                assert!(tree.insert(TrackedKey::new(k, &live)));
            }
            assert_eq!(live.get(), 7);
            // Trùng khóa: đối tượng truyền vào bị thả ngay, bộ đếm giữ nguyên 7
            assert!(!tree.insert(TrackedKey::new(50, &live)));
            assert_eq!(live.get(), 7);

            // Xóa nút 2 con
            let removed = tree.remove(&TrackedKey::new(50, &live));
            assert!(removed.is_some());
            drop(removed);
            assert_eq!(live.get(), 6);
        }
        // Toàn bộ cây đã Drop sạch sẽ
        assert_eq!(live.get(), 0);
    }

    #[test]
    fn is_valid_bst_catches_subtle_global_ancestor_violation() {
        // Cây sai kinh điển: cục bộ 10 < 25 nhưng 25 nằm ở nhánh trái của gốc 20!
        let mut bad = BinarySearchTree::new();
        let mut root = TreeNode::new(20);
        let mut left = TreeNode::new(10);
        left.right = Some(Box::new(TreeNode::new(25)));
        root.left = Some(Box::new(left));
        bad.root = Some(Box::new(root));
        bad.size = 3;

        assert!(!bad.is_valid_bst());
    }

    #[test]
    fn balanced_build_from_sorted_slice_and_error_cases() {
        let data: Vec<i32> = (1..=15).collect();
        let balanced = BinarySearchTree::from_sorted_slice(&data).expect("dãy tăng ngặt");
        assert_eq!(balanced.len(), 15);
        assert_eq!(balanced.height(), 4);
        assert!(balanced.is_valid_bst());

        let empty = BinarySearchTree::<i32>::from_sorted_slice(&[]).expect("lát cắt rỗng");
        assert!(empty.is_empty());

        assert_eq!(
            BinarySearchTree::from_sorted_slice(&[1, 3, 3, 5]),
            Err(BstError::NotStrictlySorted { index: 2 })
        );
        assert_eq!(
            BinarySearchTree::from_sorted_slice(&[1, 5, 4]),
            Err(BstError::NotStrictlySorted { index: 2 })
        );
    }

    #[test]
    fn asymmetric_tree_traversals_and_kth_smallest() {
        let mut tree = BinarySearchTree::new();
        for x in [40, 20, 60, 10, 35, 70, 30] {
            tree.insert(x);
        }
        assert_eq!(tree.height(), 4);
        assert_eq!(
            tree.in_order_walk(),
            vec![&10, &20, &30, &35, &40, &60, &70]
        );
        assert_eq!(
            tree.pre_order_walk(),
            vec![&40, &20, &10, &35, &30, &60, &70]
        );
        assert_eq!(
            tree.post_order_walk(),
            vec![&10, &30, &35, &20, &70, &60, &40]
        );
        assert_eq!(
            tree.level_order_walk(),
            vec![&40, &20, &60, &10, &35, &70, &30]
        );
        for (idx, val) in [10, 20, 30, 35, 40, 60, 70].iter().enumerate() {
            assert_eq!(tree.kth_smallest(idx), Some(val));
        }
        assert_eq!(tree.kth_smallest(7), None);
    }

    #[test]
    fn sorted_insert_degenerates_and_deep_chain_drop_never_overflows_stack() {
        // 1. Kiểm chứng chèn tuần tự tạo cây suy biến (O(N) chiều cao)
        let mut sorted_insert = BinarySearchTree::new();
        for x in 0..2_000 {
            assert!(sorted_insert.insert(x));
        }
        assert_eq!(sorted_insert.height(), 2_000);
        assert!(sorted_insert.is_valid_bst());

        // 2. Dựng chuỗi lệch phải 100.000 tầng trong O(N) để kiểm chứng Drop & duyệt lặp
        const N: i32 = 100_000;
        let mut chain = None;
        for x in (0..N).rev() {
            let mut node = TreeNode::new(x);
            node.right = chain;
            chain = Some(Box::new(node));
        }
        let degenerate = BinarySearchTree {
            root: chain,
            size: N as usize,
        };
        assert_eq!(degenerate.len(), N as usize);
        assert_eq!(degenerate.height(), N as usize);
        assert!(degenerate.is_valid_bst());
        assert_eq!(degenerate.first(), Some(&0));
        assert_eq!(degenerate.last(), Some(&(N - 1)));
        assert_eq!(degenerate.kth_smallest(99_999), Some(&(N - 1)));

        let walked = degenerate.in_order_iterative();
        assert_eq!(walked.len(), N as usize);
        assert_eq!(walked[0], &0);
        assert_eq!(walked[N as usize - 1], &(N - 1));
        drop(degenerate); // Hàm Drop lặp giải phóng 100.000 nút với O(1) Call Stack!
    }

    #[test]
    fn clear_releases_all_tracked_nodes_and_resets_size() {
        let live = Rc::new(Cell::new(0));
        let mut tree = BinarySearchTree::new();
        for k in [10, 5, 15, 2, 7] {
            tree.insert(TrackedKey::new(k, &live));
        }
        assert_eq!(live.get(), 5);
        tree.clear();
        assert_eq!(live.get(), 0);
        assert!(tree.is_empty());
        assert_eq!(tree.height(), 0);
        assert!(tree.is_valid_bst());
    }

    #[test]
    fn expr_ast_traversals_and_safe_evaluation() {
        let ast = ExprNode::binary(
            ExprOp::Div,
            ExprNode::binary(ExprOp::Mul, ExprNode::lit(6), ExprNode::lit(7)),
            ExprNode::binary(ExprOp::Sub, ExprNode::lit(10), ExprNode::lit(8)),
        );
        assert_eq!(ast.node_count(), 7);
        assert_eq!(ast.eval(5), Ok(21));
        assert_eq!(ast.to_prefix(), "(/ (* 6 7) (- 10 8))");
        assert_eq!(ast.to_infix(), "((6 * 7) / (10 - 8))");
        assert_eq!(ast.to_rpn(), vec!["6", "7", "*", "10", "8", "-", "/"]);
    }

    #[test]
    fn expr_ast_blocks_depth_overflow_division_by_zero_and_int_overflow() {
        // 1. Vượt độ sâu an toàn
        let deep = ExprNode::binary(
            ExprOp::Add,
            ExprNode::lit(1),
            ExprNode::binary(ExprOp::Add, ExprNode::lit(2), ExprNode::lit(3)),
        );
        assert_eq!(deep.eval(2), Err(ExprError::DepthExceeded { max_depth: 2 }));

        // 2. Chia cho 0
        let div_zero = ExprNode::binary(ExprOp::Div, ExprNode::lit(10), ExprNode::lit(0));
        assert_eq!(div_zero.eval(4), Err(ExprError::DivisionByZero));

        // 3. Tràn số nguyên 64-bit
        let overflow = ExprNode::binary(ExprOp::Add, ExprNode::lit(i64::MAX), ExprNode::lit(1));
        assert_eq!(
            overflow.eval(4),
            Err(ExprError::ArithmeticOverflow { op: ExprOp::Add })
        );
    }

    #[test]
    fn fs_entry_post_order_bytes_and_pre_order_extension_search() {
        let empty_dir = FsEntry::dir("empty", vec![]);
        assert_eq!(empty_dir.total_bytes(), 0);
        assert!(empty_dir.find_by_extension(".rs").is_empty());

        let root = FsEntry::dir(
            "repo",
            vec![
                FsEntry::dir(
                    "code",
                    vec![
                        FsEntry::file("main.rs", 1200),
                        FsEntry::file("lib.rs", 800),
                        FsEntry::file("notes.md", 300),
                    ],
                ),
                FsEntry::file("README.md", 500),
            ],
        );
        assert_eq!(root.total_bytes(), 2800);
        assert_eq!(
            root.find_by_extension(".rs"),
            vec!["repo/code/main.rs", "repo/code/lib.rs"]
        );
    }

    #[test]
    fn bst_error_and_expr_error_display_messages_are_meaningful() {
        let bst_err = BstError::NotStrictlySorted { index: 3 }.to_string();
        assert!(bst_err.contains("3"));

        let depth_err = ExprError::DepthExceeded { max_depth: 64 }.to_string();
        assert!(depth_err.contains("64"));
        assert!(!ExprError::DivisionByZero.to_string().is_empty());
        assert!(
            ExprError::ArithmeticOverflow { op: ExprOp::Mul }
                .to_string()
                .contains('*')
        );
    }
}
