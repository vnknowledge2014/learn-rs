#![forbid(unsafe_code)]

//! Chương 28: Ngăn xếp (`Vec`), Hàng đợi (`VecDeque`), Vòng đệm tròn an toàn,
//! Cửa sổ trượt đơn điệu và Hàng đợi ưu tiên (`BinaryHeap`).

use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};
use std::fmt;

// ============================================================================
// 1. NGĂN XẾP (STACK): CHẨN ĐOÁN DẤU NGOẶC & ĐÁNH GIÁ BIỂU THỨC RPN
// ============================================================================

/// Phân loại lỗi cú pháp khi kiểm tra cân bằng dấu ngoặc bằng Ngăn xếp LIFO.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BracketErrorKind {
    Mismatched { expected: char, found: char },
    UnexpectedClosing { found: char },
    UnclosedOpening { open: char },
}

/// Lỗi chi tiết kèm chỉ số ký tự (`char_index`) và độ dời byte UTF-8 (`byte_offset`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BracketError {
    pub kind: BracketErrorKind,
    pub char_index: usize,
    pub byte_offset: usize,
}

impl fmt::Display for BracketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            BracketErrorKind::Mismatched { expected, found } => write!(
                f,
                "dấu ngoặc không khớp tại ký tự #{}, byte {}: kỳ vọng '{}', gặp '{}'",
                self.char_index, self.byte_offset, expected, found
            ),
            BracketErrorKind::UnexpectedClosing { found } => write!(
                f,
                "gặp dấu đóng '{}' dư thừa tại ký tự #{}, byte {} khi ngăn xếp đang rỗng",
                found, self.char_index, self.byte_offset
            ),
            BracketErrorKind::UnclosedOpening { open } => write!(
                f,
                "dấu mở '{}' tại ký tự #{}, byte {} chưa được đóng khi kết thúc chuỗi",
                open, self.char_index, self.byte_offset
            ),
        }
    }
}

impl std::error::Error for BracketError {}

fn expected_open_for(close: char) -> char {
    match close {
        ')' => '(',
        ']' => '[',
        '}' => '{',
        _ => unreachable!("chỉ gọi với dấu đóng hợp lệ"),
    }
}

fn expected_close_for(open: char) -> char {
    match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => unreachable!("chỉ gọi với dấu mở hợp lệ"),
    }
}

/// Kiểm tra cân bằng dấu ngoặc và trả về vị trí lỗi chính xác nếu sai cú pháp.
/// Độ phức tạp: thời gian O(N), không gian O(N) trong trường hợp mọi ký tự đều là dấu mở.
pub fn validate_brackets(expr: &str) -> Result<(), BracketError> {
    let mut stack: Vec<(char, usize, usize)> = Vec::new();

    for (char_index, (byte_offset, ch)) in expr.char_indices().enumerate() {
        match ch {
            '(' | '[' | '{' => stack.push((ch, char_index, byte_offset)),
            ')' | ']' | '}' => {
                let want_open = expected_open_for(ch);
                match stack.pop() {
                    None => {
                        return Err(BracketError {
                            kind: BracketErrorKind::UnexpectedClosing { found: ch },
                            char_index,
                            byte_offset,
                        });
                    }
                    Some((open, _, _)) if open != want_open => {
                        return Err(BracketError {
                            kind: BracketErrorKind::Mismatched {
                                expected: expected_close_for(open),
                                found: ch,
                            },
                            char_index,
                            byte_offset,
                        });
                    }
                    Some(_) => {}
                }
            }
            _ => {}
        }
    }

    if let Some((open, char_index, byte_offset)) = stack.pop() {
        return Err(BracketError {
            kind: BracketErrorKind::UnclosedOpening { open },
            char_index,
            byte_offset,
        });
    }

    Ok(())
}

/// Kiểm tra nhanh tính hợp lệ của các dấu ngoặc `()`, `[]`, `{}` bằng Ngăn xếp LIFO.
pub fn is_balanced_brackets(expr: &str) -> bool {
    validate_brackets(expr).is_ok()
}

/// Lỗi khi thực thi biểu thức Ký pháp nghịch đảo Ba Lan (Reverse Polish Notation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpnError {
    EmptyExpression,
    StackUnderflow { operator: String },
    DivisionByZero,
    ArithmeticOverflow { operator: String },
    InvalidToken { token: String },
    TrailingOperands { remaining: usize },
}

impl fmt::Display for RpnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyExpression => write!(f, "biểu thức RPN rỗng"),
            Self::StackUnderflow { operator } => {
                write!(f, "thiếu toán hạng trên ngăn xếp cho toán tử '{operator}'")
            }
            Self::DivisionByZero => write!(f, "lỗi chia cho 0 trong biểu thức RPN"),
            Self::ArithmeticOverflow { operator } => {
                write!(f, "tràn số nguyên có dấu 64-bit tại toán tử '{operator}'")
            }
            Self::InvalidToken { token } => write!(f, "token không hợp lệ: '{token}'"),
            Self::TrailingOperands { remaining } => {
                write!(
                    f,
                    "biểu thức kết thúc nhưng còn dư {remaining} toán hạng trên ngăn xếp"
                )
            }
        }
    }
}

impl std::error::Error for RpnError {}

/// Đánh giá biểu thức hậu tố (RPN) bằng ngăn xếp toán hạng `Vec<i64>` với kiểm tra tràn số.
/// Lưu ý thứ tự LIFO: toán hạng lấy ra trước là `rhs`, lấy ra sau là `lhs` (`lhs op rhs`).
pub fn eval_rpn(tokens: &[&str]) -> Result<i64, RpnError> {
    if tokens.is_empty() {
        return Err(RpnError::EmptyExpression);
    }

    let mut stack: Vec<i64> = Vec::with_capacity(tokens.len());

    for &token in tokens {
        match token {
            "+" | "-" | "*" | "/" => {
                let rhs = stack.pop().ok_or_else(|| RpnError::StackUnderflow {
                    operator: token.to_string(),
                })?;
                let lhs = stack.pop().ok_or_else(|| RpnError::StackUnderflow {
                    operator: token.to_string(),
                })?;

                let result = match token {
                    "+" => lhs.checked_add(rhs),
                    "-" => lhs.checked_sub(rhs),
                    "*" => lhs.checked_mul(rhs),
                    "/" => {
                        if rhs == 0 {
                            return Err(RpnError::DivisionByZero);
                        }
                        lhs.checked_div(rhs)
                    }
                    _ => unreachable!(),
                }
                .ok_or_else(|| RpnError::ArithmeticOverflow {
                    operator: token.to_string(),
                })?;

                stack.push(result);
            }
            _ => {
                let value = token.parse::<i64>().map_err(|_| RpnError::InvalidToken {
                    token: token.to_string(),
                })?;
                stack.push(value);
            }
        }
    }

    if stack.len() != 1 {
        return Err(RpnError::TrailingOperands {
            remaining: stack.len(),
        });
    }

    Ok(stack[0])
}

// ============================================================================
// 2. VÒNG ĐỆM TRÒN HỮU HẠN 100% SAFE RUST (BOUNDED RING BUFFER)
// ============================================================================

/// Lỗi vận hành của vòng đệm tròn sức chứa cố định.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RingError {
    ZeroCapacity,
    QueueFull { capacity: usize },
}

impl fmt::Display for RingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroCapacity => write!(f, "sức chứa vòng đệm tròn phải lớn hơn 0"),
            Self::QueueFull { capacity } => {
                write!(f, "vòng đệm tròn đã đầy (sức chứa tối đa: {capacity})")
            }
        }
    }
}

impl std::error::Error for RingError {}

/// Hàng đợi hai đầu sức chứa cố định cài đặt bằng Safe Rust (`Box<[Option<T>]>`)
/// với cặp chỉ số `(head, len)` mô phỏng chính xác cơ chế xoay vòng không dời mảng.
#[derive(Debug)]
pub struct BoundedRingQueue<T> {
    slots: Box<[Option<T>]>,
    head: usize,
    len: usize,
}

impl<T> BoundedRingQueue<T> {
    /// Khởi tạo vòng đệm tròn với `capacity` ô nhớ cấp phát một lần duy nhất trên Heap.
    pub fn new(capacity: usize) -> Result<Self, RingError> {
        if capacity == 0 {
            return Err(RingError::ZeroCapacity);
        }
        let mut buf = Vec::with_capacity(capacity);
        buf.resize_with(capacity, || None);
        Ok(Self {
            slots: buf.into_boxed_slice(),
            head: 0,
            len: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_full(&self) -> bool {
        self.len == self.slots.len()
    }

    /// Trả về `true` khi vùng dữ liệu hợp lệ đang vắt ngang qua điểm cuối và đầu mảng vật lý.
    pub fn is_wrapped(&self) -> bool {
        self.len > 0 && self.head + self.len > self.slots.len()
    }

    /// Trả về độ dài hai đoạn vật lý `(đoạn_trước, đoạn_sau_quấn_vòng)` trong bộ đệm.
    pub fn slice_lengths(&self) -> (usize, usize) {
        let cap = self.capacity();
        if self.head + self.len <= cap {
            (self.len, 0)
        } else {
            let first = cap - self.head;
            let second = self.len - first;
            (first, second)
        }
    }

    /// Đẩy phần tử vào cuối vòng đệm trong O(1); từ chối khi đầy để bảo toàn áp lực ngược.
    pub fn push_back(&mut self, item: T) -> Result<(), RingError> {
        if self.is_full() {
            return Err(RingError::QueueFull {
                capacity: self.capacity(),
            });
        }
        let tail = (self.head + self.len) % self.capacity();
        self.slots[tail] = Some(item);
        self.len += 1;
        Ok(())
    }

    /// Đẩy vào cuối vòng đệm; nếu đầy thì loại bỏ và trả về phần tử cũ nhất ở đầu hàng.
    pub fn push_back_overwrite(&mut self, item: T) -> Option<T> {
        let evicted = if self.is_full() {
            self.pop_front()
        } else {
            None
        };
        let tail = (self.head + self.len) % self.capacity();
        self.slots[tail] = Some(item);
        self.len += 1;
        evicted
    }

    /// Đẩy phần tử vào đầu vòng đệm trong O(1) bằng cách lùi `head` theo modulo.
    pub fn push_front(&mut self, item: T) -> Result<(), RingError> {
        if self.is_full() {
            return Err(RingError::QueueFull {
                capacity: self.capacity(),
            });
        }
        let cap = self.capacity();
        self.head = (self.head + cap - 1) % cap;
        self.slots[self.head] = Some(item);
        self.len += 1;
        Ok(())
    }

    /// Rút phần tử đầu hàng trong O(1) bằng `Option::take()` mà không dời bất kỳ ô nhớ nào.
    pub fn pop_front(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        let item = self.slots[self.head].take();
        self.head = (self.head + 1) % self.capacity();
        self.len -= 1;
        item
    }

    /// Rút phần tử cuối hàng trong O(1).
    pub fn pop_back(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        let back_idx = (self.head + self.len - 1) % self.capacity();
        let item = self.slots[back_idx].take();
        self.len -= 1;
        item
    }

    pub fn peek_front(&self) -> Option<&T> {
        if self.is_empty() {
            None
        } else {
            self.slots[self.head].as_ref()
        }
    }

    pub fn peek_back(&self) -> Option<&T> {
        if self.is_empty() {
            None
        } else {
            let back_idx = (self.head + self.len - 1) % self.capacity();
            self.slots[back_idx].as_ref()
        }
    }
}

// ============================================================================
// 3. HÀNG ĐỢI ĐƠN HÀNG TRÊN `VecDeque<Order>` VỚI CHỐNG QUÁ TẢI
// ============================================================================

/// Lỗi nghiệp vụ hoặc giới hạn hàng đợi khi tiếp nhận đơn hàng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueError {
    InvalidCapacity,
    InvalidOrder { reason: &'static str },
    QueueFull { max_pending: usize },
}

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCapacity => write!(f, "ngưỡng sức chứa hàng đợi phải lớn hơn 0"),
            Self::InvalidOrder { reason } => write!(f, "đơn hàng không hợp lệ: {reason}"),
            Self::QueueFull { max_pending } => {
                write!(
                    f,
                    "hàng đợi đã đạt trần {max_pending} đơn chờ (áp lực ngược)"
                )
            }
        }
    }
}

impl std::error::Error for QueueError {}

/// Mô hình Đơn hàng trong hệ thống thương mại điện tử.
#[derive(Debug, PartialEq, Clone)]
pub struct Order {
    pub order_code: u32,
    pub customer_name: String,
    pub total_amount: f64,
}

impl Order {
    /// Khởi tạo đơn hàng kèm kiểm tra bất biến đầu vào.
    pub fn validated(
        order_code: u32,
        customer_name: impl Into<String>,
        total_amount: f64,
    ) -> Result<Self, QueueError> {
        let name = customer_name.into();
        if name.trim().is_empty() {
            return Err(QueueError::InvalidOrder {
                reason: "tên khách hàng không được rỗng",
            });
        }
        if !total_amount.is_finite() || total_amount < 0.0 {
            return Err(QueueError::InvalidOrder {
                reason: "tổng tiền phải hữu hạn và không âm",
            });
        }
        Ok(Self {
            order_code,
            customer_name: name,
            total_amount,
        })
    }

    fn validate_existing(&self) -> Result<(), QueueError> {
        if self.customer_name.trim().is_empty() {
            return Err(QueueError::InvalidOrder {
                reason: "tên khách hàng không được rỗng",
            });
        }
        if !self.total_amount.is_finite() || self.total_amount < 0.0 {
            return Err(QueueError::InvalidOrder {
                reason: "tổng tiền phải hữu hạn và không âm",
            });
        }
        Ok(())
    }
}

/// Hệ thống quản lý hàng đợi đơn hàng chuẩn FIFO kết hợp chèn VIP ở đầu trong O(1).
pub struct OrderQueue {
    list: VecDeque<Order>,
    max_pending: Option<usize>,
}

impl OrderQueue {
    pub fn new() -> Self {
        Self {
            list: VecDeque::new(),
            max_pending: None,
        }
    }

    /// Khởi tạo hàng đợi có giới hạn trần để ngăn phình RAM vô hạn khi chậm tiêu thụ.
    pub fn with_capacity_limit(max_pending: usize) -> Result<Self, QueueError> {
        if max_pending == 0 {
            return Err(QueueError::InvalidCapacity);
        }
        Ok(Self {
            list: VecDeque::with_capacity(max_pending),
            max_pending: Some(max_pending),
        })
    }

    /// Khách đặt hàng: xếp vào cuối hàng đợi trong thời gian khấu hao O(1).
    pub fn add_order(&mut self, order: Order) {
        self.list.push_back(order);
    }

    /// Xếp đơn thường có kiểm tra dữ liệu và ngưỡng sức chứa tối đa.
    pub fn try_add_order(&mut self, order: Order) -> Result<(), QueueError> {
        order.validate_existing()?;
        if let Some(limit) = self.max_pending
            && self.list.len() >= limit
        {
            return Err(QueueError::QueueFull { max_pending: limit });
        }
        self.list.push_back(order);
        Ok(())
    }

    /// Đơn hàng VIP (ưu tiên khẩn cấp): chèn thẳng vào đầu hàng đợi trong O(1).
    pub fn add_vip_order(&mut self, order: Order) {
        self.list.push_front(order);
    }

    /// Chèn đơn VIP có kiểm tra dữ liệu và ngưỡng sức chứa tối đa.
    pub fn try_add_vip_order(&mut self, order: Order) -> Result<(), QueueError> {
        order.validate_existing()?;
        if let Some(limit) = self.max_pending
            && self.list.len() >= limit
        {
            return Err(QueueError::QueueFull { max_pending: limit });
        }
        self.list.push_front(order);
        Ok(())
    }

    /// Nhà bếp / Kho xuất hàng: phục vụ đơn đầu hàng trong O(1).
    pub fn process_next_order(&mut self) -> Option<Order> {
        self.list.pop_front()
    }

    /// Rút một lô tối đa `max_items` đơn từ đầu hàng mà không cấp phát lại nhiều lần.
    pub fn drain_batch(&mut self, max_items: usize) -> Vec<Order> {
        let count = max_items.min(self.list.len());
        self.list.drain(..count).collect()
    }

    /// Xem trước đơn sắp được phục vụ mà không xóa khỏi hàng đợi.
    pub fn peek_next_order(&self) -> Option<&Order> {
        self.list.front()
    }

    /// Xem đơn mới nhất đang nằm cuối hàng đợi.
    pub fn peek_last_order(&self) -> Option<&Order> {
        self.list.back()
    }

    pub fn pending_count(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Kiểm tra bộ đệm `VecDeque` bên dưới có đang quấn vòng qua hai đoạn `as_slices()` hay không.
    pub fn is_wrapped_in_memory(&self) -> bool {
        let (_, back) = self.list.as_slices();
        !back.is_empty()
    }
}

impl Default for OrderQueue {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 4. HÀNG ĐỢI HAI ĐẦU ĐƠN ĐIỆU: CỬA SỔ TRƯỢT CỰC ĐẠI O(N)
// ============================================================================

/// Lỗi đầu vào cho thuật toán cửa sổ trượt đơn điệu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowError {
    ZeroWindowSize,
    WindowExceedsInput { window: usize, input_len: usize },
}

impl fmt::Display for WindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroWindowSize => write!(f, "kích thước cửa sổ trượt phải lớn hơn 0"),
            Self::WindowExceedsInput { window, input_len } => write!(
                f,
                "kích thước cửa sổ ({window}) lớn hơn số phần tử đầu vào ({input_len})"
            ),
        }
    }
}

impl std::error::Error for WindowError {}

/// Tìm giá trị lớn nhất trong mỗi cửa sổ trượt độ dài `window` bằng Hàng đợi hai đầu đơn điệu.
/// Mỗi chỉ số vào và ra khỏi `VecDeque` tối đa 1 lần -> tổng thời gian O(N), không gian O(window).
pub fn sliding_window_max(values: &[i64], window: usize) -> Result<Vec<i64>, WindowError> {
    if window == 0 {
        return Err(WindowError::ZeroWindowSize);
    }
    if window > values.len() {
        return Err(WindowError::WindowExceedsInput {
            window,
            input_len: values.len(),
        });
    }

    let mut deque: VecDeque<usize> = VecDeque::with_capacity(window);
    let mut result = Vec::with_capacity(values.len() - window + 1);

    for (idx, &val) in values.iter().enumerate() {
        // Loại bỏ chỉ số đã trượt ra khỏi rìa trái của cửa sổ hiện tại
        while let Some(&front_idx) = deque.front() {
            if front_idx + window <= idx {
                deque.pop_front();
            } else {
                break;
            }
        }

        // Duy trì bất biến giảm dần nghiêm ngặt từ đầu đến đuôi deque
        while let Some(&back_idx) = deque.back() {
            if values[back_idx] <= val {
                deque.pop_back();
            } else {
                break;
            }
        }

        deque.push_back(idx);

        if idx + 1 >= window {
            let max_idx = *deque
                .front()
                .expect("deque luôn chứa ít nhất chỉ số hiện tại khi đủ cửa sổ");
            result.push(values[max_idx]);
        }
    }

    Ok(result)
}

// ============================================================================
// 5. HÀNG ĐỢI ƯU TIÊN (`BinaryHeap`) KÈM GIỮ THỨ TỰ FIFO KHI ĐỒNG HẠNG
// ============================================================================

/// Tác vụ trong hàng đợi ưu tiên: `priority` cao hơn chạy trước;
/// nếu bằng `priority`, tác vụ đến sớm hơn (`sequence` nhỏ hơn) chạy trước theo FIFO.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchJob {
    pub priority: u8,
    pub sequence: u64,
    pub title: String,
}

impl Ord for DispatchJob {
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.sequence.cmp(&self.sequence))
    }
}

impl PartialOrd for DispatchJob {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Bộ điều phối dùng `BinaryHeap` đạt O(log N) cho `enqueue` và `next_job`.
pub struct DispatchScheduler {
    heap: BinaryHeap<DispatchJob>,
    next_seq: u64,
}

impl DispatchScheduler {
    pub fn new() -> Self {
        Self {
            heap: BinaryHeap::new(),
            next_seq: 0,
        }
    }

    /// Đưa tác vụ mới vào hàng đợi ưu tiên và trả về số thứ tự đến `sequence`.
    pub fn enqueue(&mut self, priority: u8, title: impl Into<String>) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.heap.push(DispatchJob {
            priority,
            sequence: seq,
            title: title.into(),
        });
        seq
    }

    pub fn next_job(&mut self) -> Option<DispatchJob> {
        self.heap.pop()
    }

    pub fn peek_next(&self) -> Option<&DispatchJob> {
        self.heap.peek()
    }

    pub fn len(&self) -> usize {
        self.heap.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}

impl Default for DispatchScheduler {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 6. CHƯƠNG TRÌNH MINH HỌA CHỦ ĐẠO
// ============================================================================

fn main() {
    println!("===================================================================");
    println!(" CHƯƠNG 28: STACK, QUEUE, SAFE RING BUFFER, VECDEQUE & BINARYHEAP");
    println!("===================================================================");

    // 1. Ngăn xếp: Chẩn đoán dấu ngoặc và đánh giá RPN
    println!("[1] Ngăn xếp (Stack): Kiểm tra dấu ngoặc & máy tính RPN");
    let valid_expr = "{ a + [ b * ( c + d ) ] }";
    let bad_expr = "{ [ ( ] ) }";
    println!(
        "    - '{valid_expr}' hợp lệ? {}",
        is_balanced_brackets(valid_expr)
    );
    if let Err(err) = validate_brackets(bad_expr) {
        println!("    - '{bad_expr}' bị từ chối: {err}");
    }

    let rpn_tokens = [
        "10", "6", "9", "3", "+", "-11", "*", "/", "*", "17", "+", "5", "+",
    ];
    let rpn_value = eval_rpn(&rpn_tokens).expect("biểu thức RPN mẫu hợp lệ");
    println!("    - Kết quả RPN mẫu: {rpn_value}");
    assert_eq!(rpn_value, 22);

    // 2. Vòng đệm tròn an toàn sức chứa cố định
    println!("\n[2] Vòng đệm tròn an toàn (BoundedRingQueue) với thao tác quấn vòng:");
    let mut ring: BoundedRingQueue<&str> = BoundedRingQueue::new(4).expect("capacity > 0");
    ring.push_back("frame-1").unwrap();
    ring.push_back("frame-2").unwrap();
    ring.push_back("frame-3").unwrap();
    let popped = ring.pop_front();
    ring.push_back("frame-4").unwrap();
    ring.push_back("frame-5").unwrap();
    println!(
        "    - Đã rút {popped:?}; len={}/{}; wrapped={}; slice_lengths={:?}",
        ring.len(),
        ring.capacity(),
        ring.is_wrapped(),
        ring.slice_lengths()
    );
    let evicted = ring.push_back_overwrite("frame-6");
    println!(
        "    - Ghi đè vòng đệm đầy loại {evicted:?}; đầu={:?}, đuôi={:?}",
        ring.peek_front(),
        ring.peek_back()
    );
    ring.pop_back();
    ring.push_front("urgent-0").unwrap();
    println!(
        "    - Sau pop_back + push_front: đầu={:?}",
        ring.peek_front()
    );

    // 3. Hàng đợi đơn hàng FIFO + VIP với chống quá tải trên VecDeque
    println!("\n[3] Hàng đợi đơn hàng OrderQueue trên VecDeque:");
    let mut queue = OrderQueue::with_capacity_limit(4).expect("ngưỡng > 0");
    let o1 = Order::validated(101, "Nguyễn Văn A", 150.0).expect("đơn 101 hợp lệ");
    let o2 = Order::validated(102, "Trần Thị B", 80.0).expect("đơn 102 hợp lệ");
    queue.try_add_order(o1).unwrap();
    queue.try_add_order(o2).unwrap();
    queue.add_vip_order(Order {
        order_code: 999,
        customer_name: String::from("Khách VIP Kim Cương"),
        total_amount: 500.0,
    });
    if let Err(err) = queue.try_add_vip_order(Order {
        order_code: 1000,
        customer_name: String::from("Khách VIP Bạch Kim"),
        total_amount: 720.0,
    }) {
        println!("    - Không thể xảy ra ở sức chứa 4: {err}");
    }
    println!(
        "    - Đang chờ: {}, đơn đầu: {:?}, đơn cuối: {:?}, wrapped={}",
        queue.pending_count(),
        queue.peek_next_order().map(|o| o.order_code),
        queue.peek_last_order().map(|o| o.order_code),
        queue.is_wrapped_in_memory()
    );
    let first_batch = queue.drain_batch(2);
    let batch_ids: Vec<u32> = first_batch.into_iter().map(|o| o.order_code).collect();
    println!(
        "    - Xuất lô 2 đơn đầu: {batch_ids:?}, còn lại: {}",
        queue.pending_count()
    );
    while let Some(order) = queue.process_next_order() {
        println!(
            "    - Xuất nốt đơn #{}: {}",
            order.order_code, order.customer_name
        );
    }
    assert!(queue.is_empty());

    // 4. Cửa sổ trượt đơn điệu O(N)
    println!("\n[4] Cửa sổ trượt cực đại O(N) với VecDeque đơn điệu:");
    let latencies = [12, 5, 18, 9, 4, 25, 19, 30];
    let peaks = sliding_window_max(&latencies, 3).expect("cửa sổ hợp lệ");
    println!("    - Độ trễ={latencies:?}, window=3 -> đỉnh={peaks:?}");
    assert_eq!(peaks, vec![18, 18, 18, 25, 25, 30]);

    // 5. Hàng đợi ưu tiên BinaryHeap kèm phá vỡ thế cân bằng bằng FIFO
    println!("\n[5] Bộ điều phối BinaryHeap (ưu tiên cao trước, đồng hạng theo FIFO):");
    let mut scheduler = DispatchScheduler::new();
    scheduler.enqueue(2, "Cập nhật chỉ số");
    scheduler.enqueue(9, "Cảnh báo mất kết nối DB");
    scheduler.enqueue(9, "Cảnh báo lỗi thanh toán");
    scheduler.enqueue(5, "Xuất báo cáo cuối ngày");
    println!(
        "    - Hàng chờ={} tác vụ; tác vụ kế tiếp={:?}",
        scheduler.len(),
        scheduler
            .peek_next()
            .map(|j| (&j.title, j.priority, j.sequence))
    );
    while let Some(job) = scheduler.next_job() {
        println!(
            "    -> Thực thi [p={}, seq={}]: {}",
            job.priority, job.sequence, job.title
        );
    }
    assert!(scheduler.is_empty());
}

// ============================================================================
// 7. BỘ KIỂM THỬ ĐƠN VỊ TẤT ĐỊNH (26 UNIT TESTS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_order(id: u32, name: &str) -> Order {
        Order {
            order_code: id,
            customer_name: name.to_string(),
            total_amount: 100.0,
        }
    }

    #[test]
    fn test_01_balanced_brackets_valid_cases() {
        assert!(is_balanced_brackets(""));
        assert!(is_balanced_brackets("plain text without delimiters"));
        assert!(is_balanced_brackets("()[]{}"));
        assert!(is_balanced_brackets("{ a + [ b * ( c + d ) ] }"));
    }

    #[test]
    fn test_02_validate_brackets_reports_mismatched_closing() {
        let err = validate_brackets("(a[b})").unwrap_err();
        assert_eq!(
            err.kind,
            BracketErrorKind::Mismatched {
                expected: ']',
                found: '}'
            }
        );
        assert_eq!(err.char_index, 4);
    }

    #[test]
    fn test_03_validate_brackets_reports_unexpected_closing_on_empty_stack() {
        let err = validate_brackets("abc]").unwrap_err();
        assert_eq!(err.kind, BracketErrorKind::UnexpectedClosing { found: ']' });
        assert_eq!(err.char_index, 3);
    }

    #[test]
    fn test_04_validate_brackets_reports_unclosed_opening_with_utf8_offsets() {
        // "Đoạn (" -> 'Đ' (2B), 'o' (1B), 'ạ' (3B), 'n' (1B), ' ' (1B), '(' tại byte 8, char 5
        let err = validate_brackets("Đoạn (chưa đóng").unwrap_err();
        assert_eq!(err.kind, BracketErrorKind::UnclosedOpening { open: '(' });
        assert_eq!(err.char_index, 5);
        assert_eq!(err.byte_offset, 8);
    }

    #[test]
    fn test_05_rpn_respects_lifo_subtraction_and_division_order() {
        // (10 - 3) / 2 -> 3 (nếu đảo nhầm rhs - lhs sẽ ra sai!)
        assert_eq!(eval_rpn(&["10", "3", "-"]).unwrap(), 7);
        assert_eq!(eval_rpn(&["10", "3", "-", "2", "/"]).unwrap(), 3);
        assert_eq!(
            eval_rpn(&[
                "10", "6", "9", "3", "+", "-11", "*", "/", "*", "17", "+", "5", "+"
            ])
            .unwrap(),
            22
        );
    }

    #[test]
    fn test_06_rpn_rejects_errors_without_panicking() {
        assert_eq!(eval_rpn(&[]).unwrap_err(), RpnError::EmptyExpression);
        assert_eq!(
            eval_rpn(&["5", "+"]).unwrap_err(),
            RpnError::StackUnderflow {
                operator: "+".to_string()
            }
        );
        assert_eq!(
            eval_rpn(&["7", "0", "/"]).unwrap_err(),
            RpnError::DivisionByZero
        );
        assert_eq!(
            eval_rpn(&["1", "2", "3", "+"]).unwrap_err(),
            RpnError::TrailingOperands { remaining: 2 }
        );
        assert_eq!(
            eval_rpn(&["foo"]).unwrap_err(),
            RpnError::InvalidToken {
                token: "foo".to_string()
            }
        );
    }

    #[test]
    fn test_07_rpn_catches_integer_overflow() {
        let max = i64::MAX.to_string();
        assert_eq!(
            eval_rpn(&[&max, "1", "+"]).unwrap_err(),
            RpnError::ArithmeticOverflow {
                operator: "+".to_string()
            }
        );
    }

    #[test]
    fn test_08_ring_buffer_rejects_zero_capacity() {
        let res: Result<BoundedRingQueue<i32>, _> = BoundedRingQueue::new(0);
        assert_eq!(res.unwrap_err(), RingError::ZeroCapacity);
    }

    #[test]
    fn test_09_ring_buffer_fifo_and_wrap_around_slices() {
        let mut ring = BoundedRingQueue::new(4).unwrap();
        assert!(!ring.is_wrapped());
        ring.push_back(10).unwrap();
        ring.push_back(20).unwrap();
        ring.push_back(30).unwrap();
        assert_eq!(ring.pop_front(), Some(10)); // head dịch sang 1
        ring.push_back(40).unwrap();
        ring.push_back(50).unwrap(); // tail quấn vòng sang 0!

        assert!(ring.is_full());
        assert!(ring.is_wrapped());
        assert_eq!(ring.slice_lengths(), (3, 1));
        assert_eq!(ring.peek_front(), Some(&20));
        assert_eq!(ring.peek_back(), Some(&50));

        assert_eq!(ring.pop_front(), Some(20));
        assert_eq!(ring.pop_front(), Some(30));
        assert_eq!(ring.pop_front(), Some(40));
        assert_eq!(ring.pop_front(), Some(50));
        assert_eq!(ring.pop_front(), None);
        assert!(ring.is_empty());
    }

    #[test]
    fn test_10_ring_buffer_full_preserves_existing_items() {
        let mut ring = BoundedRingQueue::new(2).unwrap();
        ring.push_back("a".to_string()).unwrap();
        ring.push_back("b".to_string()).unwrap();
        assert_eq!(
            ring.push_back("c".to_string()).unwrap_err(),
            RingError::QueueFull { capacity: 2 }
        );
        assert_eq!(ring.pop_front().as_deref(), Some("a"));
        assert_eq!(ring.pop_front().as_deref(), Some("b"));
    }

    #[test]
    fn test_11_ring_buffer_overwrite_evicts_oldest_on_full() {
        let mut ring = BoundedRingQueue::new(3).unwrap();
        assert_eq!(ring.push_back_overwrite('a'), None);
        assert_eq!(ring.push_back_overwrite('b'), None);
        assert_eq!(ring.push_back_overwrite('c'), None);
        assert_eq!(ring.push_back_overwrite('d'), Some('a'));
        assert_eq!(ring.push_back_overwrite('e'), Some('b'));

        let mut drained = Vec::new();
        while let Some(ch) = ring.pop_front() {
            drained.push(ch);
        }
        assert_eq!(drained, vec!['c', 'd', 'e']);
    }

    #[test]
    fn test_12_ring_buffer_push_front_and_pop_back_deque_symmetry() {
        let mut ring = BoundedRingQueue::new(3).unwrap();
        // head == 0 -> push_front phải lùi modulo về chỉ số 2
        ring.push_front(100).unwrap();
        ring.push_front(200).unwrap();
        ring.push_back(300).unwrap();
        assert!(ring.is_full());
        assert_eq!(ring.pop_back(), Some(300));
        assert_eq!(ring.pop_front(), Some(200));
        assert_eq!(ring.pop_front(), Some(100));
        assert_eq!(ring.pop_back(), None);
    }

    #[test]
    fn test_13_order_queue_fifo_and_vip_priority() {
        let mut queue = OrderQueue::default();
        queue.add_order(sample_order(1, "A"));
        queue.add_order(sample_order(2, "B"));
        queue.add_vip_order(sample_order(9, "VIP"));
        assert_eq!(queue.pending_count(), 3);
        assert_eq!(queue.peek_next_order().map(|d| d.order_code), Some(9));
        assert_eq!(queue.peek_last_order().map(|d| d.order_code), Some(2));

        assert_eq!(queue.process_next_order().map(|d| d.order_code), Some(9));
        assert_eq!(queue.process_next_order().map(|d| d.order_code), Some(1));
        assert_eq!(queue.process_next_order().map(|d| d.order_code), Some(2));
        assert_eq!(queue.process_next_order(), None);
        assert!(queue.is_empty());
    }

    #[test]
    fn test_14_order_queue_capacity_backpressure_and_validation() {
        assert_eq!(
            OrderQueue::with_capacity_limit(0).err(),
            Some(QueueError::InvalidCapacity)
        );

        let bad_name = Order::validated(1, "   ", 50.0);
        assert!(matches!(bad_name, Err(QueueError::InvalidOrder { .. })));

        let bad_amt = Order::validated(2, "An", f64::NAN);
        assert!(matches!(bad_amt, Err(QueueError::InvalidOrder { .. })));

        let mut q = OrderQueue::with_capacity_limit(2).unwrap();
        q.try_add_order(sample_order(1, "An")).unwrap();
        q.try_add_vip_order(sample_order(2, "Bình")).unwrap();
        assert_eq!(
            q.try_add_order(sample_order(3, "Chi")).unwrap_err(),
            QueueError::QueueFull { max_pending: 2 }
        );
        assert_eq!(q.pending_count(), 2);
    }

    #[test]
    fn test_15_order_queue_drain_batch_and_memory_wrap() {
        let mut q = OrderQueue::with_capacity_limit(4).unwrap();
        for id in 1..=4 {
            q.try_add_order(sample_order(id, "Khách")).unwrap();
        }
        assert_eq!(q.process_next_order().map(|o| o.order_code), Some(1));
        q.try_add_order(sample_order(5, "Khách")).unwrap();
        assert!(q.is_wrapped_in_memory());

        let batch = q.drain_batch(10); // yêu cầu nhiều hơn hiện có vẫn an toàn
        let ids: Vec<u32> = batch.into_iter().map(|o| o.order_code).collect();
        assert_eq!(ids, vec![2, 3, 4, 5]);
        assert!(q.is_empty());
    }

    #[test]
    fn test_16_sliding_window_max_classic_and_monotonic_cases() {
        let data = [1, 3, -1, -3, 5, 3, 6, 7];
        assert_eq!(
            sliding_window_max(&data, 3).unwrap(),
            vec![3, 3, 5, 5, 6, 7]
        );

        // Dãy giảm dần nghiêm ngặt: deque không bao giờ pop_back, chỉ pop_front khi hết hạn
        let dec = [9, 7, 5, 3, 1];
        assert_eq!(sliding_window_max(&dec, 3).unwrap(), vec![9, 7, 5]);

        // Dãy toàn giá trị bằng nhau
        let eq = [4, 4, 4, 4];
        assert_eq!(sliding_window_max(&eq, 2).unwrap(), vec![4, 4, 4]);
    }

    #[test]
    fn test_17_sliding_window_boundaries_and_errors() {
        assert_eq!(
            sliding_window_max(&[10, 20], 0).unwrap_err(),
            WindowError::ZeroWindowSize
        );
        assert_eq!(
            sliding_window_max(&[10, 20], 3).unwrap_err(),
            WindowError::WindowExceedsInput {
                window: 3,
                input_len: 2
            }
        );
        assert_eq!(sliding_window_max(&[5, 2, 8], 1).unwrap(), vec![5, 2, 8]);
        assert_eq!(sliding_window_max(&[5, 2, 8], 3).unwrap(), vec![8]);
    }

    #[test]
    fn test_18_dispatch_scheduler_priority_and_fifo_tie_breaking() {
        let mut sched = DispatchScheduler::default();
        sched.enqueue(1, "low-first");
        sched.enqueue(5, "med-first");
        sched.enqueue(5, "med-second");
        sched.enqueue(10, "high-only");
        sched.enqueue(5, "med-third");

        assert_eq!(sched.len(), 5);
        assert_eq!(sched.next_job().unwrap().title, "high-only");
        // Ba tác vụ cùng mức ưu tiên 5 phải ra đúng thứ tự FIFO đã nạp
        assert_eq!(sched.next_job().unwrap().title, "med-first");
        assert_eq!(sched.next_job().unwrap().title, "med-second");
        assert_eq!(sched.next_job().unwrap().title, "med-third");
        assert_eq!(sched.next_job().unwrap().title, "low-first");
        assert_eq!(sched.next_job(), None);
        assert!(sched.is_empty());
    }

    #[test]
    fn test_19_ring_buffer_handles_single_slot_capacity() {
        let mut ring = BoundedRingQueue::new(1).unwrap();
        ring.push_back(42).unwrap();
        assert!(ring.is_full());
        assert!(!ring.is_wrapped());
        assert_eq!(ring.slice_lengths(), (1, 0));
        assert_eq!(ring.push_back_overwrite(99), Some(42));
        assert_eq!(ring.pop_front(), Some(99));
        assert!(ring.is_empty());
    }

    #[test]
    fn test_20_ring_buffer_repeated_wrap_cycles_preserve_order() {
        let mut ring = BoundedRingQueue::new(5).unwrap();
        for round in 0..25 {
            ring.push_back(round).unwrap();
            if ring.len() == 4 {
                let first = ring.pop_front().unwrap();
                assert_eq!(first, round - 3);
            }
        }
        let rest: Vec<i32> = std::iter::from_fn(|| ring.pop_front()).collect();
        assert_eq!(rest, vec![22, 23, 24]);
    }

    #[test]
    fn test_21_rpn_negative_numbers_and_single_literal() {
        assert_eq!(eval_rpn(&["-42"]).unwrap(), -42);
        assert_eq!(eval_rpn(&["-10", "-5", "/"]).unwrap(), 2);
        assert_eq!(eval_rpn(&["-3", "4", "*"]).unwrap(), -12);
    }

    #[test]
    fn test_22_bracket_error_display_messages_are_informative() {
        let e1 = validate_brackets("}").unwrap_err().to_string();
        assert!(e1.contains("ngăn xếp đang rỗng"));
        let e2 = validate_brackets("(]").unwrap_err().to_string();
        assert!(e2.contains("kỳ vọng ')'"));
        let e3 = validate_brackets("{").unwrap_err().to_string();
        assert!(e3.contains("chưa được đóng"));
    }

    #[test]
    fn test_23_order_queue_rejects_negative_and_infinite_amounts() {
        assert!(matches!(
            Order::validated(10, "Lan", -0.01),
            Err(QueueError::InvalidOrder { .. })
        ));
        assert!(matches!(
            Order::validated(11, "Lan", f64::INFINITY),
            Err(QueueError::InvalidOrder { .. })
        ));
        let invalid_direct = Order {
            order_code: 12,
            customer_name: "   ".to_string(),
            total_amount: 10.0,
        };
        let mut q = OrderQueue::new();
        assert!(matches!(
            q.try_add_vip_order(invalid_direct),
            Err(QueueError::InvalidOrder { .. })
        ));
    }

    #[test]
    fn test_24_ring_buffer_error_and_window_error_display() {
        let r_err = RingError::QueueFull { capacity: 4 }.to_string();
        assert!(r_err.contains('4'));
        let w_err = WindowError::ZeroWindowSize.to_string();
        assert!(w_err.contains("lớn hơn 0"));
    }

    #[test]
    fn test_25_order_queue_drain_batch_zero_does_not_remove() {
        let mut q = OrderQueue::new();
        q.add_order(sample_order(1, "A"));
        let batch = q.drain_batch(0);
        assert!(batch.is_empty());
        assert_eq!(q.pending_count(), 1);
    }

    #[test]
    fn test_26_dispatch_scheduler_peek_does_not_pop() {
        let mut sched = DispatchScheduler::new();
        assert!(sched.peek_next().is_none());
        sched.enqueue(4, "task-a");
        sched.enqueue(8, "task-b");
        assert_eq!(sched.peek_next().map(|j| j.title.as_str()), Some("task-b"));
        assert_eq!(sched.len(), 2);
        assert_eq!(
            sched.next_job().map(|j| j.title),
            Some("task-b".to_string())
        );
        assert_eq!(sched.len(), 1);
    }
}
