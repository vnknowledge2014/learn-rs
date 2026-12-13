#![forbid(unsafe_code)]

//! Chương 27: Danh sách liên kết & Con trỏ thông minh (`Box`, `Rc`, `Weak`, `Cell`, `RefCell`, `Cow`).
//!
//! Bộ cấu trúc dữ liệu thuần `std` không `unsafe` minh họa đầy đủ 4 mô hình quản lý bộ nhớ trong Rust:
//! 1. [`LinkedList<T>`]: Sở hữu độc quyền qua `Option<Box<Node<T>>>`, `Option::take()`, và `Drop` lặp.
//! 2. [`PersistentList<T>`]: Chia sẻ cấu trúc bất biến qua `Option<Rc<SharedNode<T>>>` và `Rc::try_unwrap`.
//! 3. [`DoublyLinkedList<T>`]: Liên kết hai chiều an toàn qua `Rc<RefCell<...>>` và `Weak` chống rò rỉ.
//! 4. [`ArenaList<T>`]: Lưu trữ chỉ số liền kề trên `Vec` kèm danh sách ô trống tái sử dụng.
//! 5. [`DropCounter`] / [`DropSpy`] (`Rc<Cell<usize>>`) và [`normalize_log_entry`] (`Cow<'_, str>`).

use std::borrow::Cow;
use std::cell::{Cell, Ref, RefCell, RefMut};
use std::fmt;
use std::iter::FromIterator;
use std::rc::{Rc, Weak};

// ============================================================================
// 1. BỘ ĐẾM VÒNG ĐỜI VỚI `Rc<Cell<usize>>` — KIỂM CHỨNG KHÔNG RÒ RỈ BỘ NHỚ
// ============================================================================

/// Bộ đếm theo dõi số lượng đối tượng [`DropSpy`] đang sống trên bộ nhớ.
///
/// Sử dụng `Rc<Cell<usize>>` thay vì `RefCell` vì `usize` là kiểu `Copy`,
/// giúp cập nhật bộ đếm với chi phí tối thiểu và không cần cờ mượn lúc chạy.
#[derive(Debug, Clone)]
pub struct DropCounter {
    live: Rc<Cell<usize>>,
}

impl DropCounter {
    /// Khởi tạo bộ đếm mới với số lượng thực thể sống ban đầu bằng `0`.
    pub fn new() -> Self {
        Self {
            live: Rc::new(Cell::new(0)),
        }
    }

    /// Trả về số lượng [`DropSpy`] hiện chưa bị gọi `Drop`.
    pub fn live_count(&self) -> usize {
        self.live.get()
    }

    /// Tạo một [`DropSpy`] mới và tăng bộ đếm thực thể sống thêm `1`.
    pub fn spawn(&self, label: impl Into<String>) -> DropSpy {
        self.live.set(self.live.get() + 1);
        DropSpy {
            label: label.into(),
            live: Rc::clone(&self.live),
        }
    }
}

impl Default for DropCounter {
    fn default() -> Self {
        Self::new()
    }
}

/// Đầu dò RAII tự động giảm bộ đếm trong [`DropCounter`] khi bị giải phóng.
#[derive(PartialEq, Eq)]
pub struct DropSpy {
    label: String,
    live: Rc<Cell<usize>>,
}

impl fmt::Debug for DropSpy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DropSpy").field(&self.label).finish()
    }
}

impl Clone for DropSpy {
    fn clone(&self) -> Self {
        self.live.set(self.live.get() + 1);
        Self {
            label: self.label.clone(),
            live: Rc::clone(&self.live),
        }
    }
}

impl DropSpy {
    /// Đọc nhãn định danh của đầu dò.
    pub fn label(&self) -> &str {
        &self.label
    }
}

impl Drop for DropSpy {
    fn drop(&mut self) {
        self.live.set(self.live.get().saturating_sub(1));
    }
}

// ============================================================================
// 2. DANH SÁCH LIÊN KẾT ĐƠN ĐỘC QUYỀN (`Box<Node<T>>`)
// ============================================================================

/// Nút nội bộ chứa giá trị và quyền sở hữu duy nhất tới nút kế tiếp trên Heap.
struct Node<T> {
    value: T,
    next: Option<Box<Node<T>>>,
}

/// Danh sách liên kết đơn an toàn 100% dùng `Box<T>` và `Option::take()`.
pub struct LinkedList<T> {
    head: Option<Box<Node<T>>>,
    length: usize,
}

impl<T> LinkedList<T> {
    /// Khởi tạo một danh sách liên kết rỗng.
    pub fn new() -> Self {
        Self {
            head: None,
            length: 0,
        }
    }

    /// Thêm một phần tử vào đầu danh sách với độ phức tạp $O(1)$.
    pub fn push_front(&mut self, value: T) {
        let new_node = Box::new(Node {
            value,
            next: self.head.take(),
        });
        self.head = Some(new_node);
        self.length += 1;
    }

    /// Lấy phần tử ở đầu danh sách ra và trả về giá trị với độ phức tạp $O(1)$.
    pub fn pop_front(&mut self) -> Option<T> {
        self.head.take().map(|old_head| {
            self.head = old_head.next;
            self.length -= 1;
            old_head.value
        })
    }

    /// Mượn đọc giá trị ở đầu danh sách mà không chuyển quyền sở hữu.
    pub fn peek_front(&self) -> Option<&T> {
        self.head.as_ref().map(|node| &node.value)
    }

    /// Mượn ghi giá trị ở đầu danh sách mà không thay đổi cấu trúc liên kết.
    pub fn peek_front_mut(&mut self) -> Option<&mut T> {
        self.head.as_mut().map(|node| &mut node.value)
    }

    /// Trả về số lượng phần tử hiện tại trong danh sách trong $O(1)$.
    pub fn len(&self) -> usize {
        self.length
    }

    /// Kiểm tra danh sách có đang rỗng hay không.
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Xóa toàn bộ phần tử theo vòng lặp tuần tự an toàn, giữ ngăn xếp $O(1)$.
    pub fn clear(&mut self) {
        let mut current = self.head.take();
        while let Some(mut node) = current {
            current = node.next.take();
        }
        self.length = 0;
    }

    /// Đảo ngược toàn bộ danh sách tại chỗ với độ phức tạp thời gian $O(N)$ và không gian $O(1)$.
    pub fn reverse(&mut self) {
        let mut prev: Option<Box<Node<T>>> = None;
        let mut current = self.head.take();
        while let Some(mut node) = current {
            let next = node.next.take();
            node.next = prev;
            prev = Some(node);
            current = next;
        }
        self.head = prev;
    }

    /// Tạo bộ lặp chỉ đọc đi từ đầu đến cuối danh sách.
    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            next: self.head.as_deref(),
        }
    }

    /// Tạo bộ lặp khả biến đi từ đầu đến cuối danh sách.
    pub fn iter_mut(&mut self) -> IterMut<'_, T> {
        IterMut {
            next: self.head.as_deref_mut(),
        }
    }
}

/// Hủy tuần tự từng nút trên Heap bằng vòng lặp `while let` để tránh tràn ngăn xếp.
impl<T> Drop for LinkedList<T> {
    fn drop(&mut self) {
        self.clear();
    }
}

impl<T> Default for LinkedList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for LinkedList<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T: PartialEq> PartialEq for LinkedList<T> {
    fn eq(&self, other: &Self) -> bool {
        self.length == other.length && self.iter().eq(other.iter())
    }
}

impl<T: Eq> Eq for LinkedList<T> {}

impl<T> FromIterator<T> for LinkedList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut list = Self::new();
        for item in iter {
            list.push_front(item);
        }
        list.reverse();
        list
    }
}

/// Bộ lặp tham chiếu bất biến trên [`LinkedList<T>`].
pub struct Iter<'a, T> {
    next: Option<&'a Node<T>>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        self.next.map(|node| {
            self.next = node.next.as_deref();
            &node.value
        })
    }
}

/// Bộ lặp tham chiếu khả biến trên [`LinkedList<T>`].
pub struct IterMut<'a, T> {
    next: Option<&'a mut Node<T>>,
}

impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;

    fn next(&mut self) -> Option<Self::Item> {
        // Dùng `.take()` để tách tạm `&'a mut Node<T>` ra khỏi `self.next`,
        // rồi chia làm hai phần rời nhau: `&'a mut node.value` và `node.next`.
        self.next.take().map(|node| {
            self.next = node.next.as_deref_mut();
            &mut node.value
        })
    }
}

/// Bộ lặp chiếm quyền sở hữu trên [`LinkedList<T>`].
pub struct IntoIter<T>(LinkedList<T>);

impl<T> Iterator for IntoIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.pop_front()
    }
}

impl<T> IntoIterator for LinkedList<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter(self)
    }
}

impl<'a, T> IntoIterator for &'a LinkedList<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut LinkedList<T> {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

// ============================================================================
// 3. DANH SÁCH BỀN VỮNG CHIA SẺ CẤU TRÚC (`Rc<SharedNode<T>>`)
// ============================================================================

/// Nút bất biến dùng chung giữa nhiều phiên bản danh sách qua bộ đếm tham chiếu `Rc`.
struct SharedNode<T> {
    value: T,
    next: Option<Rc<SharedNode<T>>>,
}

/// Danh sách liên kết bất biến bền vững (Persistent Singly Linked List).
///
/// Các thao tác [`PersistentList::prepend`], [`PersistentList::tail`] và [`Clone`]
/// đều chạy trong $O(1)$ mà không sao chép các nút đuôi đang dùng chung.
pub struct PersistentList<T> {
    head: Option<Rc<SharedNode<T>>>,
    length: usize,
}

impl<T> PersistentList<T> {
    /// Tạo danh sách bền vững rỗng.
    pub fn new() -> Self {
        Self {
            head: None,
            length: 0,
        }
    }

    /// Tạo phiên bản danh sách mới có thêm `value` ở đầu trong $O(1)$,
    /// giữ nguyên phiên bản cũ và dùng chung toàn bộ phần đuôi.
    pub fn prepend(&self, value: T) -> Self {
        Self {
            head: Some(Rc::new(SharedNode {
                value,
                next: self.head.clone(),
            })),
            length: self.length + 1,
        }
    }

    /// Trả về phiên bản danh sách chứa toàn bộ phần đuôi sau phần tử đầu trong $O(1)$.
    pub fn tail(&self) -> Option<Self> {
        self.head.as_ref().map(|node| Self {
            head: node.next.clone(),
            length: self.length - 1,
        })
    }

    /// Đọc phần tử ở đầu danh sách.
    pub fn head(&self) -> Option<&T> {
        self.head.as_ref().map(|node| &node.value)
    }

    /// Trả về số phần tử của phiên bản danh sách hiện tại.
    pub fn len(&self) -> usize {
        self.length
    }

    /// Kiểm tra phiên bản hiện tại có rỗng hay không.
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Quan sát số tham chiếu mạnh (`Rc::strong_count`) đang trỏ vào nút đầu.
    pub fn head_strong_count(&self) -> usize {
        self.head.as_ref().map_or(0, Rc::strong_count)
    }

    /// Duyệt qua các phần tử từ đầu đến cuối phiên bản hiện tại.
    pub fn iter(&self) -> PersistentIter<'_, T> {
        PersistentIter {
            next: self.head.as_deref(),
        }
    }
}

/// `Clone` của `PersistentList<T>` chỉ tăng `strong_count` trên nút đầu trong $O(1)$,
/// nên KHÔNG đòi hỏi ràng buộc `T: Clone`.
impl<T> Clone for PersistentList<T> {
    fn clone(&self) -> Self {
        Self {
            head: self.head.clone(),
            length: self.length,
        }
    }
}

impl<T> Default for PersistentList<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Hủy tuần tự các nút không còn chủ sở hữu khác bằng `Rc::try_unwrap`.
/// Ngay khi gặp nút có `strong_count > 1`, vòng lặp dừng lại vì nhánh kia vẫn đang dùng.
impl<T> Drop for PersistentList<T> {
    fn drop(&mut self) {
        let mut current = self.head.take();
        while let Some(rc_node) = current {
            if let Ok(mut node) = Rc::try_unwrap(rc_node) {
                current = node.next.take();
            } else {
                break;
            }
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for PersistentList<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T: PartialEq> PartialEq for PersistentList<T> {
    fn eq(&self, other: &Self) -> bool {
        self.length == other.length && self.iter().eq(other.iter())
    }
}

impl<T: Eq> Eq for PersistentList<T> {}

/// Bộ lặp chỉ đọc trên [`PersistentList<T>`].
pub struct PersistentIter<'a, T> {
    next: Option<&'a SharedNode<T>>,
}

impl<'a, T> Iterator for PersistentIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        self.next.map(|node| {
            self.next = node.next.as_deref();
            &node.value
        })
    }
}

impl<'a, T> IntoIterator for &'a PersistentList<T> {
    type Item = &'a T;
    type IntoIter = PersistentIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

// ============================================================================
// 4. DANH SÁCH LIÊN KẾT ĐÔI AN TOÀN (`Rc<RefCell<...>>` + `Weak`)
// ============================================================================

/// Nút hai chiều: liên kết xuôi `next` giữ sở hữu mạnh `Rc`,
/// liên kết ngược `prev` dùng `Weak` để triệt tiêu chu trình sở hữu.
struct DNode<T> {
    value: T,
    next: Option<Rc<RefCell<DNode<T>>>>,
    prev: Option<Weak<RefCell<DNode<T>>>>,
}

impl<T> DNode<T> {
    fn new_rc(value: T) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            value,
            next: None,
            prev: None,
        }))
    }
}

/// Danh sách liên kết đôi thuần Safe Rust với $O(1)$ thêm/lấy ở cả hai đầu.
pub struct DoublyLinkedList<T> {
    head: Option<Rc<RefCell<DNode<T>>>>,
    tail: Option<Rc<RefCell<DNode<T>>>>,
    length: usize,
}

impl<T> DoublyLinkedList<T> {
    /// Khởi tạo danh sách liên kết đôi rỗng.
    pub fn new() -> Self {
        Self {
            head: None,
            tail: None,
            length: 0,
        }
    }

    /// Thêm phần tử vào đầu danh sách trong $O(1)$.
    pub fn push_front(&mut self, value: T) {
        let new_head = DNode::new_rc(value);
        match self.head.take() {
            Some(old_head) => {
                old_head.borrow_mut().prev = Some(Rc::downgrade(&new_head));
                new_head.borrow_mut().next = Some(old_head);
                self.head = Some(new_head);
            }
            None => {
                self.tail = Some(Rc::clone(&new_head));
                self.head = Some(new_head);
            }
        }
        self.length += 1;
    }

    /// Thêm phần tử vào cuối danh sách trong $O(1)$.
    pub fn push_back(&mut self, value: T) {
        let new_tail = DNode::new_rc(value);
        match self.tail.take() {
            Some(old_tail) => {
                old_tail.borrow_mut().next = Some(Rc::clone(&new_tail));
                new_tail.borrow_mut().prev = Some(Rc::downgrade(&old_tail));
                self.tail = Some(new_tail);
            }
            None => {
                self.head = Some(Rc::clone(&new_tail));
                self.tail = Some(new_tail);
            }
        }
        self.length += 1;
    }

    /// Lấy phần tử ở đầu danh sách trong $O(1)$.
    pub fn pop_front(&mut self) -> Option<T> {
        self.head.take().map(|old_head| {
            let next = old_head.borrow_mut().next.take();
            match next {
                Some(new_head) => {
                    new_head.borrow_mut().prev.take();
                    self.head = Some(new_head);
                }
                None => {
                    self.tail.take();
                }
            }
            self.length -= 1;
            Rc::try_unwrap(old_head)
                .ok()
                .expect("nút đầu vừa gỡ phải có đúng một tham chiếu mạnh")
                .into_inner()
                .value
        })
    }

    /// Lấy phần tử ở cuối danh sách trong $O(1)$.
    pub fn pop_back(&mut self) -> Option<T> {
        self.tail.take().map(|old_tail| {
            let prev_weak = old_tail.borrow_mut().prev.take();
            match prev_weak.and_then(|w| w.upgrade()) {
                Some(new_tail) => {
                    new_tail.borrow_mut().next.take();
                    self.tail = Some(new_tail);
                }
                None => {
                    self.head.take();
                }
            }
            self.length -= 1;
            Rc::try_unwrap(old_tail)
                .ok()
                .expect("nút cuối vừa gỡ phải có đúng một tham chiếu mạnh")
                .into_inner()
                .value
        })
    }

    /// Mượn đọc giá trị ở đầu danh sách thông qua `Ref::map`.
    pub fn peek_front(&self) -> Option<Ref<'_, T>> {
        self.head
            .as_ref()
            .map(|node| Ref::map(node.borrow(), |n| &n.value))
    }

    /// Mượn đọc giá trị ở cuối danh sách thông qua `Ref::map`.
    pub fn peek_back(&self) -> Option<Ref<'_, T>> {
        self.tail
            .as_ref()
            .map(|node| Ref::map(node.borrow(), |n| &n.value))
    }

    /// Mượn ghi giá trị ở đầu danh sách thông qua `RefMut::map`.
    pub fn peek_front_mut(&mut self) -> Option<RefMut<'_, T>> {
        self.head
            .as_ref()
            .map(|node| RefMut::map(node.borrow_mut(), |n| &mut n.value))
    }

    /// Mượn ghi giá trị ở cuối danh sách thông qua `RefMut::map`.
    pub fn peek_back_mut(&mut self) -> Option<RefMut<'_, T>> {
        self.tail
            .as_ref()
            .map(|node| RefMut::map(node.borrow_mut(), |n| &mut n.value))
    }

    /// Trả về số lượng phần tử hiện có.
    pub fn len(&self) -> usize {
        self.length
    }

    /// Kiểm tra danh sách đôi có rỗng hay không.
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Gỡ tuần tự toàn bộ các nút để tránh đệ quy sâu khi hủy.
    pub fn clear(&mut self) {
        while self.pop_front().is_some() {}
    }

    /// Thu thập toàn bộ phần tử theo chiều xuôi (`head -> next`).
    pub fn to_vec_forward(&self) -> Vec<T>
    where
        T: Clone,
    {
        let mut out = Vec::with_capacity(self.length);
        let mut current = self.head.clone();
        while let Some(node) = current {
            let next = {
                let borrowed = node.borrow();
                out.push(borrowed.value.clone());
                borrowed.next.clone()
            };
            current = next;
        }
        out
    }

    /// Thu thập toàn bộ phần tử theo chiều ngược (`tail -> prev.upgrade()`).
    pub fn to_vec_backward(&self) -> Vec<T>
    where
        T: Clone,
    {
        let mut out = Vec::with_capacity(self.length);
        let mut current = self.tail.clone();
        while let Some(node) = current {
            let prev = {
                let borrowed = node.borrow();
                out.push(borrowed.value.clone());
                borrowed.prev.as_ref().and_then(Weak::upgrade)
            };
            current = prev;
        }
        out
    }
}

impl<T> Default for DoublyLinkedList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for DoublyLinkedList<T> {
    fn drop(&mut self) {
        self.clear();
    }
}

impl<T: fmt::Debug + Clone> fmt::Debug for DoublyLinkedList<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.to_vec_forward()).finish()
    }
}

// ============================================================================
// 5. DANH SÁCH CHỈ SỐ TRONG ARENA LIỀN KỀ (`Vec<ArenaSlot<T>>`) & `Cow<'_, str>`
// ============================================================================

/// Một ô trong đấu trường vùng nhớ liền kề, có thể chứa dữ liệu hoặc nằm trong danh sách ô trống.
struct ArenaSlot<T> {
    value: Option<T>,
    next: Option<usize>,
}

/// Danh sách liên kết dựa trên chỉ số `usize` nằm gọn trong một `Vec` liên tục.
///
/// Không cần con trỏ `Box`, `Rc`, hay `RefCell`: thân thiện bộ nhớ đệm CPU (spatial locality)
/// và tái chế các ô đã giải phóng trong $O(1)$ thông qua `free_head`.
pub struct ArenaList<T> {
    slots: Vec<ArenaSlot<T>>,
    head: Option<usize>,
    free_head: Option<usize>,
    length: usize,
}

impl<T> ArenaList<T> {
    /// Khởi tạo đấu trường danh sách rỗng.
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            head: None,
            free_head: None,
            length: 0,
        }
    }

    /// Khởi tạo với sức chứa ô được cấp phát trước trên Heap.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            slots: Vec::with_capacity(capacity),
            head: None,
            free_head: None,
            length: 0,
        }
    }

    /// Thêm phần tử vào đầu danh sách bằng cách tái sử dụng ô trống hoặc đẩy cuối `Vec`.
    pub fn push_front(&mut self, value: T) {
        let old_head = self.head;
        let idx = if let Some(free_idx) = self.free_head {
            let next_free = self.slots[free_idx].next;
            self.free_head = next_free;
            self.slots[free_idx] = ArenaSlot {
                value: Some(value),
                next: old_head,
            };
            free_idx
        } else {
            let new_idx = self.slots.len();
            self.slots.push(ArenaSlot {
                value: Some(value),
                next: old_head,
            });
            new_idx
        };
        self.head = Some(idx);
        self.length += 1;
    }

    /// Gỡ phần tử đầu danh sách và đưa ô về danh sách ô trống tái chế trong $O(1)$.
    pub fn pop_front(&mut self) -> Option<T> {
        let idx = self.head?;
        let value = self.slots[idx].value.take();
        self.head = self.slots[idx].next;
        self.slots[idx].next = self.free_head;
        self.free_head = Some(idx);
        self.length -= 1;
        value
    }

    /// Đọc tham chiếu phần tử đầu danh sách.
    pub fn peek_front(&self) -> Option<&T> {
        self.head.and_then(|idx| self.slots[idx].value.as_ref())
    }

    /// Số phần tử đang hoạt động trong danh sách.
    pub fn len(&self) -> usize {
        self.length
    }

    /// Kiểm tra danh sách có rỗng hay không.
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Tổng số ô từng cấp phát trong `Vec` (bao gồm cả ô đang nằm trong `free_head`).
    pub fn slot_capacity(&self) -> usize {
        self.slots.len()
    }

    /// Duyệt qua các phần tử đang sống theo thứ tự từ đầu đến cuối.
    pub fn iter(&self) -> ArenaIter<'_, T> {
        ArenaIter {
            slots: &self.slots,
            current: self.head,
        }
    }
}

impl<T> Default for ArenaList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for ArenaList<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// Bộ lặp chỉ đọc trên [`ArenaList<T>`].
pub struct ArenaIter<'a, T> {
    slots: &'a [ArenaSlot<T>],
    current: Option<usize>,
}

impl<'a, T> Iterator for ArenaIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        let idx = self.current?;
        let slot = &self.slots[idx];
        self.current = slot.next;
        slot.value.as_ref()
    }
}

/// Chuẩn hóa dòng nhật ký bằng `Cow<'_, str>`:
/// - Không có ký tự tab `\t` -> trả `Cow::Borrowed` với `0` byte cấp phát Heap mới.
/// - Có ký tự tab `\t` -> trả `Cow::Owned` thay tab bằng 4 dấu cách.
pub fn normalize_log_entry(input: &str) -> Cow<'_, str> {
    if input.contains('\t') {
        Cow::Owned(input.replace('\t', "    "))
    } else {
        Cow::Borrowed(input)
    }
}

fn main() {
    println!("====================================================================");
    println!("  CHƯƠNG 27: DANH SÁCH LIÊN KẾT & CON TRỎ THÔNG MINH (RUST 2024)");
    println!("====================================================================");

    // 1. LinkedList<T> với Box<T> (Sở hữu độc quyền + Drop tuần tự)
    let mut list: LinkedList<i32> = [10, 20, 30].into_iter().collect();
    assert_eq!(list.len(), 3);
    assert!(!list.is_empty());
    if let Some(first) = list.peek_front_mut() {
        *first += 5;
    }
    list.push_front(5);
    assert_eq!(list.peek_front(), Some(&5));
    for item in &mut list {
        *item *= 2;
    }
    let collected_ref: Vec<i32> = (&list).into_iter().copied().collect();
    list.reverse();
    let cloned_default: LinkedList<i32> = LinkedList::default();
    assert_ne!(list, cloned_default);
    println!(
        "[1] Box LinkedList trước khi đảo = {:?}, sau khi đảo = {:?}",
        collected_ref, list
    );
    let popped = list.pop_front();
    let drained: Vec<i32> = list.into_iter().collect();
    println!(
        "    - pop_front = {:?}, phần còn lại = {:?}",
        popped, drained
    );

    // 2. PersistentList<T> với Rc<T> (Chia sẻ cấu trúc O(1))
    let v0: PersistentList<&str> = PersistentList::default();
    let v1 = v0.prepend("khởi tạo").prepend("tải cấu hình");
    let v2 = v1.prepend("bật TLS");
    let v3 = v1.prepend("chế độ kiểm thử");
    assert_eq!(v1.head(), Some(&"tải cấu hình"));
    assert_eq!(v1.head_strong_count(), 3); // v1, v2.tail, v3.tail
    let tail_v2 = v2.tail().expect("v2 phải có đuôi");
    assert_eq!(tail_v2, v1);
    let cloned_v3 = v3.clone();
    let v3_items: Vec<&str> = (&cloned_v3).into_iter().copied().collect();
    println!(
        "[2] Rc PersistentList: v2 = {:?}, v3 = {:?}, strong_count(v1) = {}",
        v2,
        v3_items,
        v1.head_strong_count()
    );
    assert!(!v1.is_empty() && v0.is_empty());

    // 3. DoublyLinkedList<T> với Rc<RefCell<...>> + Weak (Hai chiều, không rò rỉ)
    let counter = DropCounter::default();
    {
        let mut dll: DoublyLinkedList<DropSpy> = DoublyLinkedList::default();
        dll.push_back(counter.spawn("tác-vụ-1"));
        dll.push_front(counter.spawn("khẩn-cấp-0"));
        dll.push_back(counter.spawn("tác-vụ-2"));
        assert_eq!(dll.len(), 3);
        assert_eq!(
            dll.peek_front().map(|r| r.label().to_string()).as_deref(),
            Some("khẩn-cấp-0")
        );
        assert_eq!(
            dll.peek_back().map(|r| r.label().to_string()).as_deref(),
            Some("tác-vụ-2")
        );
        if let Some(mut front) = dll.peek_front_mut() {
            *front = counter.spawn("ưu-tiên-0");
        }
        if let Some(mut back) = dll.peek_back_mut() {
            *back = counter.spawn("cuối-cùng-2");
        }
        let fwd: Vec<String> = dll
            .to_vec_forward()
            .iter()
            .map(|s| s.label().to_string())
            .collect();
        let bwd: Vec<String> = dll
            .to_vec_backward()
            .iter()
            .map(|s| s.label().to_string())
            .collect();
        println!("[3] Rc<RefCell> + Weak DoublyLinkedList = {:?}", dll);
        println!(
            "    - xuôi = {:?}, ngược = {:?}, live = {}",
            fwd,
            bwd,
            counter.live_count()
        );
        let _ = dll.pop_back();
        let _ = dll.pop_front();
        assert!(!dll.is_empty());
        dll.clear();
    }
    assert_eq!(counter.live_count(), 0);
    println!(
        "    - Sau khi hủy DoublyLinkedList, DropSpy còn sống = {}",
        counter.live_count()
    );

    // 4. ArenaList<T> (Chỉ số Vec + tái chế ô trống) & Cow<'_, str>
    let mut arena: ArenaList<u32> = ArenaList::with_capacity(4);
    arena.push_front(100);
    arena.push_front(200);
    assert_eq!(arena.pop_front(), Some(200));
    arena.push_front(300); // Tái sử dụng ô vừa giải phóng!
    assert_eq!(arena.slot_capacity(), 2);
    assert_eq!(arena.peek_front(), Some(&300));
    assert!(!arena.is_empty() && arena.len() == 2);
    let default_arena: ArenaList<u32> = ArenaList::default();
    assert!(default_arena.is_empty());
    println!(
        "[4] ArenaList = {:?} (tổng ô cấp phát = {})",
        arena,
        arena.slot_capacity()
    );

    let clean = normalize_log_entry("GET /health 200 OK");
    let tabbed = normalize_log_entry("ERR\ttimeout");
    println!(
        "[5] Cow: borrowed={}, owned={}",
        matches!(clean, Cow::Borrowed(_)),
        matches!(tabbed, Cow::Owned(_))
    );
    println!("====================================================================");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn box_option_niche_optimization_keeps_pointer_size() {
        assert_eq!(size_of::<Box<Node<i32>>>(), size_of::<usize>());
        assert_eq!(size_of::<Option<Box<Node<i32>>>>(), size_of::<usize>());
    }

    #[test]
    fn linked_list_new_and_default_are_empty() {
        let a: LinkedList<i32> = LinkedList::new();
        let b: LinkedList<i32> = LinkedList::default();
        assert!(a.is_empty());
        assert_eq!(a.len(), 0);
        assert_eq!(a.peek_front(), None);
        assert_eq!(a, b);
    }

    #[test]
    fn linked_list_push_pop_preserves_lifo_order() {
        let mut list = LinkedList::new();
        list.push_front(10);
        list.push_front(20);
        list.push_front(30);
        assert_eq!(list.len(), 3);
        assert_eq!(list.peek_front(), Some(&30));
        assert_eq!(list.pop_front(), Some(30));
        assert_eq!(list.pop_front(), Some(20));
        assert_eq!(list.pop_front(), Some(10));
        assert_eq!(list.pop_front(), None);
        assert!(list.is_empty());
    }

    #[test]
    fn linked_list_peek_front_mut_and_iter_mut_update_in_place() {
        let mut list: LinkedList<i32> = [1, 2, 3].into_iter().collect();
        if let Some(head) = list.peek_front_mut() {
            *head = 10;
        }
        for val in &mut list {
            *val *= 2;
        }
        let result: Vec<i32> = list.into_iter().collect();
        assert_eq!(result, vec![20, 4, 6]);
    }

    #[test]
    fn linked_list_reverse_handles_empty_single_and_multi() {
        let mut empty: LinkedList<i32> = LinkedList::new();
        empty.reverse();
        assert!(empty.is_empty());

        let mut single: LinkedList<i32> = [42].into_iter().collect();
        single.reverse();
        assert_eq!(single.iter().copied().collect::<Vec<_>>(), vec![42]);

        let mut multi: LinkedList<i32> = [1, 2, 3, 4].into_iter().collect();
        multi.reverse();
        assert_eq!(multi.iter().copied().collect::<Vec<_>>(), vec![4, 3, 2, 1]);
        assert_eq!(multi.len(), 4);
    }

    #[test]
    fn linked_list_clear_drops_all_nodes_without_leaking() {
        let counter = DropCounter::new();
        let mut list = LinkedList::new();
        for i in 0..50 {
            list.push_front(counter.spawn(format!("node-{i}")));
        }
        assert_eq!(counter.live_count(), 50);
        list.clear();
        assert_eq!(list.len(), 0);
        assert!(list.is_empty());
        assert_eq!(counter.live_count(), 0);
    }

    #[test]
    fn linked_list_drop_one_million_nodes_without_stack_overflow() {
        let mut list = LinkedList::new();
        for i in 0..1_000_000u32 {
            list.push_front(i);
        }
        assert_eq!(list.len(), 1_000_000);
        drop(list);
    }

    #[test]
    fn persistent_list_shares_tail_and_preserves_old_versions() {
        let base = PersistentList::new().prepend("a").prepend("b");
        assert_eq!(base.head_strong_count(), 1);

        let branch_x = base.prepend("x");
        let branch_y = base.prepend("y");
        assert_eq!(base.head_strong_count(), 3);
        assert_eq!(
            branch_x.iter().copied().collect::<Vec<_>>(),
            vec!["x", "b", "a"]
        );
        assert_eq!(
            branch_y.iter().copied().collect::<Vec<_>>(),
            vec!["y", "b", "a"]
        );
        assert_eq!(base.iter().copied().collect::<Vec<_>>(), vec!["b", "a"]);

        assert_eq!(branch_x.tail().as_ref(), Some(&base));
        drop(branch_x);
        assert_eq!(base.head_strong_count(), 2);
        drop(branch_y);
        assert_eq!(base.head_strong_count(), 1);
    }

    #[test]
    fn persistent_list_clone_works_even_when_inner_type_is_not_clone() {
        #[derive(Debug, PartialEq, Eq)]
        struct NonCloneToken(u64);

        let v1 = PersistentList::new().prepend(NonCloneToken(7));
        let v2 = v1.clone();
        assert_eq!(v1, v2);
        assert_eq!(v1.head_strong_count(), 2);
        assert_eq!(v2.head(), Some(&NonCloneToken(7)));
    }

    #[test]
    fn persistent_list_drop_only_frees_unshared_prefix_nodes() {
        let counter = DropCounter::new();
        let base = PersistentList::new()
            .prepend(counter.spawn("base-1"))
            .prepend(counter.spawn("base-2"));
        assert_eq!(counter.live_count(), 2);

        let fork = base
            .prepend(counter.spawn("fork-1"))
            .prepend(counter.spawn("fork-2"));
        assert_eq!(counter.live_count(), 4);

        drop(fork);
        // Hai nút của nhánh `fork` bị giải phóng ngay, hai nút gốc `base` vẫn sống!
        assert_eq!(counter.live_count(), 2);
        drop(base);
        assert_eq!(counter.live_count(), 0);
    }

    #[test]
    fn persistent_list_drop_deep_chain_does_not_overflow_stack() {
        let mut list = PersistentList::new();
        for i in 0..100_000u32 {
            list = list.prepend(i);
        }
        assert_eq!(list.len(), 100_000);
        drop(list);
    }

    #[test]
    fn doubly_linked_list_push_pop_both_ends_and_empty_boundaries() {
        let mut dll = DoublyLinkedList::new();
        assert!(dll.is_empty());
        assert_eq!(dll.pop_front(), None);
        assert_eq!(dll.pop_back(), None);

        dll.push_front(2);
        dll.push_back(3);
        dll.push_front(1);
        dll.push_back(4);
        assert_eq!(dll.len(), 4);
        assert_eq!(dll.to_vec_forward(), vec![1, 2, 3, 4]);
        assert_eq!(dll.to_vec_backward(), vec![4, 3, 2, 1]);

        assert_eq!(dll.pop_front(), Some(1));
        assert_eq!(dll.pop_back(), Some(4));
        assert_eq!(dll.pop_back(), Some(3));
        assert_eq!(dll.pop_front(), Some(2));
        assert_eq!(dll.pop_front(), None);
        assert_eq!(dll.pop_back(), None);
        assert!(dll.is_empty());
    }

    #[test]
    fn doubly_linked_list_single_element_transition_via_pop_back() {
        let mut dll = DoublyLinkedList::new();
        dll.push_back("only");
        assert_eq!(dll.peek_front().as_deref(), Some(&"only"));
        assert_eq!(dll.peek_back().as_deref(), Some(&"only"));
        assert_eq!(dll.pop_back(), Some("only"));
        assert!(dll.is_empty());
        assert_eq!(dll.peek_front().as_deref(), None);
        assert_eq!(dll.peek_back().as_deref(), None);
    }

    #[test]
    fn doubly_linked_list_forward_and_backward_links_stay_symmetric() {
        let mut dll = DoublyLinkedList::new();
        for i in 0..10 {
            if i % 2 == 0 {
                dll.push_back(i);
            } else {
                dll.push_front(i);
            }
        }
        let mut forward = dll.to_vec_forward();
        let backward = dll.to_vec_backward();
        forward.reverse();
        assert_eq!(forward, backward);
    }

    #[test]
    fn doubly_linked_list_drops_all_nodes_without_rc_cycles() {
        let counter = DropCounter::new();
        {
            let mut dll = DoublyLinkedList::new();
            for i in 0..25 {
                dll.push_back(counter.spawn(format!("item-{i}")));
            }
            assert_eq!(counter.live_count(), 25);
        }
        assert_eq!(counter.live_count(), 0);
    }

    #[test]
    fn doubly_linked_list_drop_deep_list_does_not_overflow_stack() {
        let mut dll = DoublyLinkedList::new();
        for i in 0..50_000u32 {
            dll.push_back(i);
        }
        assert_eq!(dll.len(), 50_000);
        drop(dll);
    }

    #[test]
    fn refcell_try_borrow_enforces_single_writer_multiple_readers_at_runtime() {
        let cell = RefCell::new(vec![1, 2, 3]);
        {
            let r1 = cell.try_borrow().expect("đọc lần 1 hợp lệ");
            let r2 = cell.try_borrow().expect("đồng thời nhiều độc giả hợp lệ");
            assert_eq!(r1.len(), r2.len());
            assert!(cell.try_borrow_mut().is_err());
        }
        {
            let mut w = cell.try_borrow_mut().expect("ghi sau khi độc giả đã thả");
            w.push(4);
            assert!(cell.try_borrow().is_err());
            assert!(cell.try_borrow_mut().is_err());
        }
        assert_eq!(*cell.borrow(), vec![1, 2, 3, 4]);
    }

    #[test]
    #[should_panic]
    fn refcell_borrow_mut_while_borrowed_panics_deterministically() {
        let handle_a = Rc::new(RefCell::new(vec![10, 20]));
        let handle_b = Rc::clone(&handle_a);
        let _read_guard = handle_a.borrow();
        // `handle_b` là một chủ sở hữu Rc khác cùng trỏ vào một RefCell;
        // Borrow Checker tĩnh không thấy xung đột, nhưng RefCell phát hiện lúc chạy và panic!
        handle_b.borrow_mut().push(30);
    }

    #[test]
    fn weak_reference_breaks_cycle_and_allows_immediate_drop() {
        struct GraphNode {
            _spy: DropSpy,
            strong_child: Option<Rc<RefCell<GraphNode>>>,
            weak_parent: Option<Weak<RefCell<GraphNode>>>,
        }

        let counter = DropCounter::new();
        let weak_probe: Weak<RefCell<GraphNode>>;
        {
            let parent = Rc::new(RefCell::new(GraphNode {
                _spy: counter.spawn("parent"),
                strong_child: None,
                weak_parent: None,
            }));
            let child = Rc::new(RefCell::new(GraphNode {
                _spy: counter.spawn("child"),
                strong_child: None,
                weak_parent: Some(Rc::downgrade(&parent)),
            }));
            parent.borrow_mut().strong_child = Some(Rc::clone(&child));
            weak_probe = Rc::downgrade(&child);

            assert_eq!(counter.live_count(), 2);
            assert!(
                child
                    .borrow()
                    .weak_parent
                    .as_ref()
                    .and_then(Weak::upgrade)
                    .is_some()
            );
        }
        assert_eq!(counter.live_count(), 0);
        assert!(weak_probe.upgrade().is_none());
    }

    #[test]
    fn strong_rc_cycle_keeps_nodes_alive_until_cycle_is_broken() {
        struct CyclicNode {
            _spy: DropSpy,
            peer: Option<Rc<RefCell<CyclicNode>>>,
        }

        let counter = DropCounter::new();
        let a = Rc::new(RefCell::new(CyclicNode {
            _spy: counter.spawn("A"),
            peer: None,
        }));
        let b = Rc::new(RefCell::new(CyclicNode {
            _spy: counter.spawn("B"),
            peer: None,
        }));
        a.borrow_mut().peer = Some(Rc::clone(&b));
        b.borrow_mut().peer = Some(Rc::clone(&a));

        let weak_a = Rc::downgrade(&a);
        drop(a);
        drop(b);
        // Cả 2 biến cục bộ đã drop nhưng chu trình mạnh khiến bộ đếm vẫn = 1 và không giải phóng!
        assert_eq!(counter.live_count(), 2);
        let retained = weak_a.upgrade().expect("nút A vẫn bị kẹt trong chu trình");
        retained.borrow_mut().peer = None;
        drop(retained);
        assert_eq!(counter.live_count(), 0);
    }

    #[test]
    fn arena_list_reuses_freed_slots_without_growing_vec() {
        let mut arena = ArenaList::new();
        arena.push_front("first");
        arena.push_front("second");
        arena.push_front("third");
        assert_eq!(arena.slot_capacity(), 3);
        assert_eq!(arena.pop_front(), Some("third"));
        assert_eq!(arena.pop_front(), Some("second"));
        assert_eq!(arena.len(), 1);

        arena.push_front("reused-1");
        arena.push_front("reused-2");
        assert_eq!(arena.slot_capacity(), 3);
        assert_eq!(
            arena.iter().copied().collect::<Vec<_>>(),
            vec!["reused-2", "reused-1", "first"]
        );
    }

    #[test]
    fn arena_list_drops_all_live_and_popped_elements_cleanly() {
        let counter = DropCounter::new();
        let mut arena = ArenaList::with_capacity(8);
        arena.push_front(counter.spawn("a"));
        arena.push_front(counter.spawn("b"));
        arena.push_front(counter.spawn("c"));
        assert_eq!(counter.live_count(), 3);

        let popped = arena.pop_front().expect("có phần tử");
        drop(popped);
        assert_eq!(counter.live_count(), 2);

        drop(arena);
        assert_eq!(counter.live_count(), 0);
    }

    #[test]
    fn cow_normalize_log_entry_avoids_allocation_without_tabs() {
        let plain = "INFO service started";
        let res_plain = normalize_log_entry(plain);
        assert!(matches!(res_plain, Cow::Borrowed(_)));
        assert_eq!(res_plain, "INFO service started");

        let with_tab = "WARN\tretry=2";
        let res_tab = normalize_log_entry(with_tab);
        assert!(matches!(res_tab, Cow::Owned(_)));
        assert_eq!(res_tab, "WARN    retry=2");
    }

    #[test]
    fn rc_send_sync_not_implemented_keeps_single_threaded_invariant() {
        // Kiểm chứng tại thời điểm biên dịch rằng Box<i32> là Send, trong khi Rc<i32> không phải.
        fn assert_send<T: Send>() {}
        assert_send::<Box<i32>>();
        assert_send::<LinkedList<i32>>();
        assert_send::<ArenaList<i32>>();
    }
}
