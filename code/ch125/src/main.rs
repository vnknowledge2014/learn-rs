//! Chương 125: Đồng thời Tầng thấp — Atomics, Thứ tự Bộ nhớ, Pin & Cấu trúc Không Khóa.
//! Low-level concurrency primitives built cleanly on `std`:
//! - `SpinLock<T>` + `SpinLockGuard<'a, T>` (`Acquire`/`Release`, backoff via `spin_loop`)
//! - `OneShotChannel<T>` (4-state atomic FSM with panic-safe / leak-free `Drop`)
//! - `MiniArc<T>` (`fetch_sub(Release)` + `fence(Acquire)` before `Box::from_raw`)
//! - `TaggedTreiberStack<T>` (ABA-safe packed `(gen: u32, idx: u32)` arena stack)
//! - `SeqSnapshot<T>` (lock-free optimistic reader with `Acquire`/`Release` fences)
//! - `SelfRefBuffer` (`Pin<Box<T>>` + `PhantomPinned` self-referential invariant)

use std::cell::UnsafeCell;
use std::marker::PhantomData;
use std::marker::PhantomPinned;
use std::mem::MaybeUninit;
use std::ops::{Deref, DerefMut};
use std::pin::Pin;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering, fence};

// ============================================================================
// 1. SpinLock<T> — Acquire / Release mutual exclusion + RAII Guard
// ============================================================================

/// Spinlock nhỏ gọn bảo vệ dữ liệu `T` bằng cờ nguyên tử `AtomicBool`.
///
/// Bất biến an toàn: tại mọi thời điểm chỉ có tối đa một `SpinLockGuard`
/// tồn tại, được bảo đảm bởi quan hệ happens-before: `Drop` phát hành `Release`
/// trên `locked` tới `compare_exchange_weak(..., Acquire, Relaxed)` tiếp theo.
pub struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: `SpinLock<T>` bảo vệ độc quyền truy cập tới `T`, nên nếu `T: Send`
// thì nhiều luồng có thể giữ `&SpinLock<T>` cùng lúc một cách an toàn.
unsafe impl<T: Send> Sync for SpinLock<T> {}
// SAFETY: Khi sở hữu `SpinLock<T>` duy nhất, việc chuyển `T` sang luồng khác an toàn nếu `T: Send`.
unsafe impl<T: Send> Send for SpinLock<T> {}

/// Guard RAII giữ khóa độc quyền của `SpinLock<T>`; tự động mở khóa khi rơi ra khỏi tầm vực.
pub struct SpinLockGuard<'a, T> {
    lock: &'a SpinLock<T>,
    // Ngăn Guard tự động cài `Send` nếu `T` không `Sync`, đồng thời khóa lifetime `'a`.
    _not_send: PhantomData<*const ()>,
}

impl<T> SpinLock<T> {
    /// Tạo `SpinLock` mới ở trạng thái mở khóa.
    pub const fn new(value: T) -> Self {
        Self {
            locked: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    /// Chiếm khóa bằng vòng lặp TTAS (Test-and-Test-and-Set) để giảm tranh chấp cache line.
    pub fn lock(&self) -> SpinLockGuard<'_, T> {
        loop {
            if self
                .locked
                .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                return SpinLockGuard {
                    lock: self,
                    _not_send: PhantomData,
                };
            }
            // Chỉ đọc cục bộ trên cache L1 (MESI Shared) trong khi đợi chủ khóa hiện tại nhả.
            while self.locked.load(Ordering::Relaxed) {
                std::hint::spin_loop();
            }
        }
    }

    /// Thử chiếm khóa đúng một lần; trả về `None` ngay nếu khóa đang bận.
    pub fn try_lock(&self) -> Option<SpinLockGuard<'_, T>> {
        if self
            .locked
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            Some(SpinLockGuard {
                lock: self,
                _not_send: PhantomData,
            })
        } else {
            None
        }
    }

    /// Lấy tham chiếu khả biến trực tiếp mà không tốn lệnh nguyên tử khi đã có `&mut self`.
    pub fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }

    /// Tiêu thụ `SpinLock` và trích xuất giá trị bên trong.
    pub fn into_inner(self) -> T {
        self.value.into_inner()
    }
}

impl<T> Deref for SpinLockGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        // SAFETY: `SpinLockGuard` chứng minh quyền độc quyền nhờ CAS `Acquire`
        // sau mọi lần `Release` trước đó; không tồn tại `&mut T` nào khác cùng lúc.
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> DerefMut for SpinLockGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        // SAFETY: `&mut self` đảm bảo độc quyền trên cả Guard lẫn `UnsafeCell<T>`.
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for SpinLockGuard<'_, T> {
    fn drop(&mut self) {
        // Mọi ghi vào `value` trước dòng này đều visible với luồng giành được khóa tiếp theo.
        self.lock.locked.store(false, Ordering::Release);
    }
}

// ============================================================================
// 2. OneShotChannel<T> — Kênh truyền một lần với máy trạng thái 4 trạng thái
// ============================================================================

const OS_EMPTY: u8 = 0;
const OS_WRITING: u8 = 1;
const OS_READY: u8 = 2;
const OS_CONSUMED: u8 = 3;

/// Lỗi khi gửi hoặc nhận trên `OneShotChannel`.
#[derive(Debug, PartialEq, Eq)]
pub enum OneShotError<T> {
    /// Kênh đã nhận dữ liệu hoặc đã đóng trước đó; trả lại giá trị gốc `T`.
    AlreadyUsed(T),
}

/// Khe nhớ truyền thông điệp đúng một lần không dùng Mutex.
///
/// Chuyển trạng thái nguyên tử:
/// `OS_EMPTY -> OS_WRITING -> OS_READY -> OS_CONSUMED`.
pub struct OneShotSlot<T> {
    state: AtomicU8,
    message: UnsafeCell<MaybeUninit<T>>,
}

// SAFETY: `T` được gửi từ luồng sản xuất sang đúng một luồng tiêu thụ thông qua
// cạnh `Release` -> `Acquire` trên `state`, nên chỉ cần `T: Send`.
unsafe impl<T: Send> Sync for OneShotSlot<T> {}
// SAFETY: Tương tự, sở hữu `OneShotSlot<T>` có thể chuyển luồng nếu `T: Send`.
unsafe impl<T: Send> Send for OneShotSlot<T> {}

impl<T> OneShotSlot<T> {
    /// Khởi tạo khe nhớ rỗng chưa mang giá trị nào.
    pub const fn new() -> Self {
        Self {
            state: AtomicU8::new(OS_EMPTY),
            message: UnsafeCell::new(MaybeUninit::uninit()),
        }
    }

    /// Gửi giá trị `value` vào khe nhớ; mỗi khe chỉ gửi thành công tối đa một lần.
    pub fn send(&self, value: T) -> Result<(), OneShotError<T>> {
        if self
            .state
            .compare_exchange(OS_EMPTY, OS_WRITING, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
        {
            return Err(OneShotError::AlreadyUsed(value));
        }
        // SAFETY: CAS chuyển `OS_EMPTY -> OS_WRITING` chỉ thành công đúng một lần,
        // nên đây là quyền ghi duy nhất vào `MaybeUninit<T>`.
        unsafe {
            (*self.message.get()).write(value);
        }
        self.state.store(OS_READY, Ordering::Release);
        Ok(())
    }

    /// Thử nhận giá trị nếu bên gửi đã hoàn tất ghi (`OS_READY`).
    pub fn try_recv(&self) -> Option<T> {
        if self
            .state
            .compare_exchange(OS_READY, OS_CONSUMED, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            // SAFETY: CAS `Acquire` đồng bộ với `store(OS_READY, Release)` của bên gửi,
            // đảm bảo `MaybeUninit<T>` đã khởi tạo đầy đủ và trạng thái `OS_CONSUMED`
            // ngăn mọi lần đọc hoặc `Drop` thứ hai.
            let val = unsafe { (*self.message.get()).assume_init_read() };
            Some(val)
        } else {
            None
        }
    }

    /// Trả về trạng thái hiện tại phục vụ quan sát / kiểm thử.
    pub fn is_ready(&self) -> bool {
        self.state.load(Ordering::Acquire) == OS_READY
    }
}

impl<T> Default for OneShotSlot<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for OneShotSlot<T> {
    fn drop(&mut self) {
        // `get_mut()` chứng minh không còn luồng nào khác truy cập đồng thời.
        // Chỉ cần dọn `T` khi bên gửi đã hoàn tất ghi (`OS_READY`) nhưng chưa ai đọc.
        if *self.state.get_mut() == OS_READY {
            // SAFETY: Trạng thái là `OS_READY` và chưa chuyển sang `OS_CONSUMED`,
            // do đó `MaybeUninit<T>` chứa đúng một giá trị `T` hợp lệ chưa được drop.
            unsafe {
                self.message.get_mut().assume_init_drop();
            }
            *self.state.get_mut() = OS_CONSUMED;
        }
    }
}

/// Đầu gửi dùng đúng một lần tiêu thụ chính mình khi gửi.
pub struct OneShotSender<T> {
    slot: Arc<OneShotSlot<T>>,
}

/// Đầu nhận dùng đúng một lần tiêu thụ chính mình khi nhận xong.
pub struct OneShotReceiver<T> {
    slot: Arc<OneShotSlot<T>>,
}

/// Tạo cặp `(OneShotSender<T>, OneShotReceiver<T>)`.
pub fn oneshot_channel<T>() -> (OneShotSender<T>, OneShotReceiver<T>) {
    let slot = Arc::new(OneShotSlot::new());
    (
        OneShotSender {
            slot: Arc::clone(&slot),
        },
        OneShotReceiver { slot },
    )
}

impl<T> OneShotSender<T> {
    /// Gửi giá trị rồi giải phóng đầu gửi.
    pub fn send(self, value: T) -> Result<(), OneShotError<T>> {
        self.slot.send(value)
    }
}

impl<T> OneShotReceiver<T> {
    /// Kiểm tra nhanh xem dữ liệu đã sẵn sàng mà chưa tiêu thụ.
    pub fn try_recv(&self) -> Option<T> {
        self.slot.try_recv()
    }

    /// Chờ bận có yield tới khi nhận được giá trị, hoặc `None` nếu `Sender` bị drop mà chưa gửi.
    pub fn recv_blocking(self) -> Option<T> {
        loop {
            if let Some(v) = self.slot.try_recv() {
                return Some(v);
            }
            // Nếu chỉ còn 1 Arc tức đầu gửi đã bị drop; kiểm lại lần cuối tránh cửa sổ đua (lost signal).
            if Arc::strong_count(&self.slot) == 1 {
                return self.slot.try_recv();
            }
            std::thread::yield_now();
        }
    }
}

// ============================================================================
// 3. MiniArc<T> — Bộ đếm tham chiếu nguyên tử với hàng rào Acquire khi Drop
// ============================================================================

struct MiniArcInner<T> {
    ref_count: AtomicUsize,
    data: T,
}

/// Con trỏ thông minh chia sẻ sở hữu tương tự `std::sync::Arc<T>`.
pub struct MiniArc<T> {
    ptr: NonNull<MiniArcInner<T>>,
    _marker: PhantomData<MiniArcInner<T>>,
}

// SAFETY: `MiniArc<T>` cho phép nhiều luồng đọc `&T` đồng thời và giải phóng `T`
// trên luồng cuối cùng, nên đòi hỏi cả `T: Send + Sync`.
unsafe impl<T: Send + Sync> Send for MiniArc<T> {}
// SAFETY: Chia sẻ `&MiniArc<T>` giữa các luồng đồng nghĩa chia sẻ `&T`.
unsafe impl<T: Send + Sync> Sync for MiniArc<T> {}

impl<T> MiniArc<T> {
    /// Cấp phát `MiniArc<T>` mới với bộ đếm khởi tạo bằng 1.
    pub fn new(data: T) -> Self {
        let boxed = Box::new(MiniArcInner {
            ref_count: AtomicUsize::new(1),
            data,
        });
        Self {
            ptr: NonNull::from(Box::leak(boxed)),
            _marker: PhantomData,
        }
    }

    /// Trả về số lượng bản sao tham chiếu hiện tại (`Relaxed`).
    pub fn strong_count(this: &Self) -> usize {
        // SAFETY: `self.ptr` còn sống tối thiểu tới khi `self` được drop.
        unsafe { this.ptr.as_ref().ref_count.load(Ordering::Relaxed) }
    }

    /// Trả về `&mut T` nếu đây là tham chiếu duy nhất còn sống.
    pub fn get_mut(this: &mut Self) -> Option<&mut T> {
        // Cần `Acquire` để đồng bộ với mọi `fetch_sub(..., Release)` của các luồng khác đã drop.
        // SAFETY: `this.ptr` hợp lệ trong suốt `&mut Self`.
        let inner = unsafe { this.ptr.as_ref() };
        if inner.ref_count.load(Ordering::Acquire) == 1 {
            // SAFETY: Không còn bất kỳ bản sao `MiniArc` nào khác đang tồn tại (`ref_count == 1`),
            // và chúng ta đang giữ `&mut Self` độc quyền.
            Some(unsafe { &mut this.ptr.as_mut().data })
        } else {
            None
        }
    }
}

impl<T> Clone for MiniArc<T> {
    fn clone(&self) -> Self {
        // SAFETY: `self.ptr` hợp lệ vì `self` vẫn giữ ít nhất 1 ref.
        let prev = unsafe { self.ptr.as_ref().ref_count.fetch_add(1, Ordering::Relaxed) };
        // Chống tràn bộ đếm có thể gây giải phóng sớm (tương tự `std::sync::Arc`).
        if prev > usize::MAX / 2 {
            std::process::abort();
        }
        Self {
            ptr: self.ptr,
            _marker: PhantomData,
        }
    }
}

impl<T> Deref for MiniArc<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        // SAFETY: `self` giữ 1 ref nên vùng nhớ `MiniArcInner<T>` không thể bị giải phóng.
        unsafe { &self.ptr.as_ref().data }
    }
}

impl<T> Drop for MiniArc<T> {
    fn drop(&mut self) {
        // Mọi đọc `&T` trên luồng hiện tại phải xảy ra trước khi luồng cuối cùng `drop(data)`.
        // SAFETY: `self.ptr` hợp lệ trước khi decrement xuống 0.
        if unsafe { self.ptr.as_ref().ref_count.fetch_sub(1, Ordering::Release) } != 1 {
            return;
        }
        // Hàng rào `Acquire` chỉ trả phí khi ref cuối cùng bị hủy, đồng bộ với mọi `Release` ở trên.
        fence(Ordering::Acquire);
        // SAFETY: Không còn bất kỳ `MiniArc` nào trỏ tới `self.ptr`; con trỏ gốc xuất phát từ `Box`.
        unsafe {
            drop(Box::from_raw(self.ptr.as_ptr()));
        }
    }
}

// ============================================================================
// 4. TaggedTreiberStack<T> — Ngăn xếp Treiber chống ABA bằng thẻ thế hệ
// ============================================================================

const EMPTY_IDX: u32 = u32::MAX;

#[inline]
fn pack_head(gen_tag: u32, idx: u32) -> u64 {
    ((gen_tag as u64) << 32) | (idx as u64)
}

#[inline]
fn unpack_head(head: u64) -> (u32, u32) {
    ((head >> 32) as u32, head as u32)
}

struct StackSlot<T> {
    next: AtomicU32,
    value: UnsafeCell<MaybeUninit<T>>,
}

/// Ngăn xếp không khóa (Lock-Free Treiber Stack) đặt trên arena tĩnh theo dung lượng.
///
/// Đóng gói `(gen_tag: u32, idx: u32)` vào `AtomicU64` nhằm hóa giải bài toán **ABA**:
/// ngay cả khi một chỉ số `idx` được pop rồi tái sử dụng và push lại đúng vị trí đỉnh,
/// bộ đếm thế hệ `gen_tag` tăng đơn điệu buộc CAS cũ phải thất bại.
/// Khác với bản con trỏ thô tự `Box::into_raw`, cách thiết kế hai danh sách liên kết trên arena
/// (`data_head` và `free_head`) giải phóng 100% phần tử còn lại trong `Drop` không rò rỉ bộ nhớ.
pub struct TaggedTreiberStack<T> {
    data_head: AtomicU64,
    free_head: AtomicU64,
    slots: Box<[StackSlot<T>]>,
}

// SAFETY: Mỗi `StackSlot` chỉ được ghi `value` bởi đúng một luồng vừa pop nó khỏi `free_head`
// hoặc đọc `value` bởi đúng một luồng vừa pop nó khỏi `data_head`, ngăn cách bằng cạnh `Release` -> `Acquire`.
unsafe impl<T: Send> Sync for TaggedTreiberStack<T> {}
// SAFETY: Đưa toàn bộ stack sang luồng khác an toàn khi `T: Send`.
unsafe impl<T: Send> Send for TaggedTreiberStack<T> {}

impl<T> TaggedTreiberStack<T> {
    /// Tạo ngăn xếp với tối đa `capacity` phần tử.
    pub fn with_capacity(capacity: usize) -> Self {
        assert!(
            capacity < EMPTY_IDX as usize,
            "capacity must fit within u32 slot indices"
        );
        let mut slots = Vec::with_capacity(capacity);
        for i in 0..capacity {
            let next_free = if i + 1 < capacity {
                (i + 1) as u32
            } else {
                EMPTY_IDX
            };
            slots.push(StackSlot {
                next: AtomicU32::new(next_free),
                value: UnsafeCell::new(MaybeUninit::uninit()),
            });
        }
        let initial_free = if capacity == 0 {
            pack_head(0, EMPTY_IDX)
        } else {
            pack_head(0, 0)
        };
        Self {
            data_head: AtomicU64::new(pack_head(0, EMPTY_IDX)),
            free_head: AtomicU64::new(initial_free),
            slots: slots.into_boxed_slice(),
        }
    }

    /// Số phần tử tối đa chứa được cùng lúc.
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Kiểm tra nhanh đỉnh `data_head` có rỗng hay không tại thời điểm đọc.
    pub fn is_empty(&self) -> bool {
        unpack_head(self.data_head.load(Ordering::Acquire)).1 == EMPTY_IDX
    }

    fn pop_slot(head_atom: &AtomicU64, slots: &[StackSlot<T>]) -> Option<(u32, T)> {
        let mut head = head_atom.load(Ordering::Acquire);
        loop {
            let (gen_tag, idx) = unpack_head(head);
            if idx == EMPTY_IDX {
                return None;
            }
            // `next` là `AtomicU32`, đọc song song trước CAS không gây data race UB;
            // nếu `idx` bị tái chế xen ngang thì `gen_tag` đổi khiến CAS bên dưới tự động thất bại.
            let next = slots[idx as usize].next.load(Ordering::Relaxed);
            let next_head = pack_head(gen_tag.wrapping_add(1), next);
            match head_atom.compare_exchange_weak(
                head,
                next_head,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    // SAFETY: CAS `AcqRel` thành công trao quyền sở hữu duy nhất khe `idx`
                    // cho luồng hiện tại; không ai khác đụng tới `value` trước khi `push_slot` lại.
                    let val = unsafe { (*slots[idx as usize].value.get()).assume_init_read() };
                    return Some((idx, val));
                }
                Err(observed) => head = observed,
            }
        }
    }

    fn pop_free_idx(&self) -> Option<u32> {
        let mut head = self.free_head.load(Ordering::Acquire);
        loop {
            let (gen_tag, idx) = unpack_head(head);
            if idx == EMPTY_IDX {
                return None;
            }
            let next = self.slots[idx as usize].next.load(Ordering::Relaxed);
            let next_head = pack_head(gen_tag.wrapping_add(1), next);
            match self.free_head.compare_exchange_weak(
                head,
                next_head,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Some(idx),
                Err(observed) => head = observed,
            }
        }
    }

    fn push_slot(head_atom: &AtomicU64, slots: &[StackSlot<T>], idx: u32) {
        let mut head = head_atom.load(Ordering::Relaxed);
        loop {
            let (gen_tag, top_idx) = unpack_head(head);
            slots[idx as usize].next.store(top_idx, Ordering::Relaxed);
            let next_head = pack_head(gen_tag.wrapping_add(1), idx);
            match head_atom.compare_exchange_weak(
                head,
                next_head,
                Ordering::Release,
                Ordering::Relaxed,
            ) {
                Ok(_) => return,
                Err(observed) => head = observed,
            }
        }
    }

    /// Đẩy phần tử vào đỉnh ngăn xếp không khóa. Trả về `Err(value)` nếu arena đã đầy.
    pub fn push(&self, value: T) -> Result<(), T> {
        let Some(idx) = self.pop_free_idx() else {
            return Err(value);
        };
        // SAFETY: Khe `idx` vừa tách thành công khỏi `free_head` thuộc quyền ghi độc lập của ta.
        unsafe {
            (*self.slots[idx as usize].value.get()).write(value);
        }
        Self::push_slot(&self.data_head, &self.slots, idx);
        Ok(())
    }

    /// Lấy phần tử từ đỉnh ngăn xếp không khóa.
    pub fn pop(&self) -> Option<T> {
        let (idx, val) = Self::pop_slot(&self.data_head, &self.slots)?;
        Self::push_slot(&self.free_head, &self.slots, idx);
        Some(val)
    }
}

impl<T> Drop for TaggedTreiberStack<T> {
    fn drop(&mut self) {
        let mut idx = unpack_head(*self.data_head.get_mut()).1;
        while idx != EMPTY_IDX {
            let next = *self.slots[idx as usize].next.get_mut();
            // SAFETY: `&mut self` đảm bảo không còn luồng nào đang hoạt động; mọi nút nằm trên
            // chuỗi `data_head` đều đang giữ `MaybeUninit<T>` đã khởi tạo.
            unsafe {
                self.slots[idx as usize].value.get_mut().assume_init_drop();
            }
            idx = next;
        }
    }
}

// ============================================================================
// 5. SeqSnapshot — Bộ đọc lạc quan UB-free theo Boehm (2012) (SeqLock nguyên tử)
// ============================================================================

/// Bảng chụp cặp từ 64-bit `(a, b)` cho phép nhiều luồng đọc đồng thời không khóa
/// và một/nhiều luồng ghi tuần tự qua `write_lock`.
///
/// Tuân thủ phân tích của Hans Boehm (2012): dùng các thanh ghi `AtomicU64` (với `Relaxed`)
/// thay cho truy cập non-atomic bên trong `UnsafeCell` để loại bỏ hoàn toàn data race
/// theo mô hình bộ nhớ Rust/C++20 khi đọc trùng lúc ghi, đồng bộ bằng `seq` và `fence`.
pub struct SeqSnapshot {
    seq: AtomicUsize,
    write_lock: AtomicBool,
    a: AtomicU64,
    b: AtomicU64,
}

impl SeqSnapshot {
    /// Tạo snapshot với cặp giá trị khởi tạo `(a, b)` và `seq = 0` (chẵn).
    pub const fn new(a: u64, b: u64) -> Self {
        Self {
            seq: AtomicUsize::new(0),
            write_lock: AtomicBool::new(false),
            a: AtomicU64::new(a),
            b: AtomicU64::new(b),
        }
    }

    /// Cập nhật nguyên tử theo nghĩa logic cặp `(a, b)` dưới bảo vệ `write_lock`.
    pub fn write(&self, a: u64, b: u64) {
        while self
            .write_lock
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            while self.write_lock.load(Ordering::Relaxed) {
                std::hint::spin_loop();
            }
        }
        let s = self.seq.load(Ordering::Relaxed);
        self.seq.store(s.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        self.a.store(a, Ordering::Relaxed);
        self.b.store(b, Ordering::Relaxed);
        self.seq.store(s.wrapping_add(2), Ordering::Release);
        self.write_lock.store(false, Ordering::Release);
    }

    /// Đọc nhất quán cặp `(a, b)`: tự động đọc lại nếu gặp cập nhật đang diễn ra hoặc xen ngang.
    pub fn read_consistent(&self) -> (u64, u64) {
        loop {
            let s1 = self.seq.load(Ordering::Acquire);
            if s1 & 1 == 1 {
                std::hint::spin_loop();
                continue;
            }
            let va = self.a.load(Ordering::Relaxed);
            let vb = self.b.load(Ordering::Relaxed);
            fence(Ordering::Acquire);
            let s2 = self.seq.load(Ordering::Relaxed);
            if s1 == s2 {
                return (va, vb);
            }
        }
    }

    /// Đọc số phiên bản hiện tại (số chẵn tức trạng thái ổn định).
    pub fn version(&self) -> usize {
        self.seq.load(Ordering::Acquire)
    }
}

// ============================================================================
// 6. SelfRefBuffer — Cấu trúc tự tham chiếu nội tuyến bất động hóa bằng Pin<Box<T>>
// ============================================================================

const INLINE_BUF_CAP: usize = 64;

fn floor_char_boundary(s: &str, max_bytes: usize) -> usize {
    let mut end = max_bytes.min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    end
}

/// Cấu trúc chứa bộ đệm nội tuyến `buf: [u8; 64]` và con trỏ `slice_ptr` trỏ thẳng
/// vào vùng byte nội bộ của chính struct đó (true inline self-referential struct).
///
/// Khác với `String` (dữ liệu nằm trên heap rời), `buf` nằm trực tiếp bên trong
/// khối nhớ của `SelfRefBuffer`, nên mọi phép di chuyển struct sẽ làm gãy `slice_ptr`
/// nếu không được ghim cố định bằng `Pin<Box<Self>>` + `_pin: PhantomPinned`.
pub struct SelfRefBuffer {
    buf: [u8; INLINE_BUF_CAP],
    len: usize,
    slice_ptr: NonNull<str>,
    _pin: PhantomPinned,
}

impl SelfRefBuffer {
    /// Khởi tạo `SelfRefBuffer` cố định trên heap (cắt an toàn theo ranh giới UTF-8 tối đa 64 byte)
    /// và giữ con trỏ tự tham chiếu tới phần hậu tố từ `split_at`.
    pub fn new(text: &str, split_at: usize) -> Pin<Box<Self>> {
        let len = floor_char_boundary(text, INLINE_BUF_CAP);
        let prefix = &text[..len];
        let clamped_split = floor_char_boundary(prefix, split_at);
        let mut buf = [0u8; INLINE_BUF_CAP];
        buf[..len].copy_from_slice(prefix.as_bytes());

        let boxed = Box::new(Self {
            buf,
            len,
            slice_ptr: NonNull::from(""),
            _pin: PhantomPinned,
        });
        let mut pinned = Box::into_pin(boxed);
        // SAFETY: `SelfRefBuffer` nằm cố định trên heap bên trong `Box`; ta chỉ gán
        // con trỏ nội bộ `slice_ptr` trỏ vào `&mut_ref.buf[clamped_split..len]` là UTF-8 hợp lệ,
        // tuyệt đối không di chuyển `SelfRefBuffer` ra ngoài.
        unsafe {
            let mut_ref = Pin::as_mut(&mut pinned).get_unchecked_mut();
            let tail = std::str::from_utf8_unchecked(&mut_ref.buf[clamped_split..mut_ref.len]);
            mut_ref.slice_ptr = NonNull::from(tail);
        }
        pinned
    }

    /// Toàn bộ chuỗi UTF-8 lưu nội tuyến trong `buf[..len]`.
    pub fn full_text(self: Pin<&Self>) -> &str {
        let me = self.get_ref();
        // SAFETY: `new` chỉ ghi `prefix.as_bytes()` (UTF-8 hợp lệ) với độ dài `self.len <= 64`.
        unsafe { std::str::from_utf8_unchecked(&me.buf[..me.len]) }
    }

    /// Lát cắt tự tham chiếu trỏ thẳng vào mảng nội tuyến `self.buf`.
    pub fn tail_slice(self: Pin<&Self>) -> &str {
        // SAFETY: Vì `SelfRefBuffer: !Unpin` và được ghim qua `Pin`, `self.buf` chưa từng bị
        // di chuyển kể từ lúc `slice_ptr` được khởi tạo; lát cắt sống cùng vòng đời `Pin<&Self>`.
        unsafe { self.get_ref().slice_ptr.as_ref() }
    }

    /// Địa chỉ cơ sở của mảng nội tuyến `self.buf` ngay bên trong `Box<SelfRefBuffer>`.
    pub fn buf_addr(self: Pin<&Self>) -> usize {
        self.get_ref().buf.as_ptr() as usize
    }
}

fn main() {
    let lock = SpinLock::new(10u64);
    {
        let mut g = lock.lock();
        *g += 32;
    }
    println!("SpinLock value = {}", *lock.lock());

    let stack = TaggedTreiberStack::with_capacity(8);
    stack.push("alpha").expect("stack has capacity");
    stack.push("beta").expect("stack has capacity");
    println!("Treiber pop = {:?}", stack.pop());

    let pinned = SelfRefBuffer::new("rust-atomics-2024", 5);
    println!("Pinned tail = {}", pinned.as_ref().tail_slice());
}

// ============================================================================
// Kiểm thử đơn vị — >= 28 test xác minh ordering, ABA, Pin, Drop & đa luồng
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::atomic::AtomicUsize;
    use std::thread;

    #[derive(Debug)]
    struct DropTracker {
        id: usize,
        drops: Arc<AtomicUsize>,
    }

    impl Drop for DropTracker {
        fn drop(&mut self) {
            self.drops.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn spinlock_single_thread_read_write() {
        let lock = SpinLock::new(Vec::<i32>::new());
        {
            let mut guard = lock.lock();
            guard.push(1);
            guard.push(2);
        }
        assert_eq!(*lock.lock(), vec![1, 2]);
    }

    #[test]
    fn spinlock_try_lock_fails_while_held() {
        let lock = SpinLock::new(99);
        let guard = lock.lock();
        assert!(lock.try_lock().is_none());
        drop(guard);
        assert!(lock.try_lock().is_some());
    }

    #[test]
    fn spinlock_get_mut_and_into_inner() {
        let mut lock = SpinLock::new(5);
        *lock.get_mut() = 77;
        assert_eq!(lock.into_inner(), 77);
    }

    #[test]
    fn spinlock_multi_thread_no_lost_updates() {
        let lock = Arc::new(SpinLock::new(0usize));
        let threads: Vec<_> = (0..6)
            .map(|_| {
                let l = Arc::clone(&lock);
                thread::spawn(move || {
                    for _ in 0..2_000 {
                        let mut g = l.lock();
                        *g += 1;
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().expect("worker join");
        }
        assert_eq!(*lock.lock(), 12_000);
    }

    #[test]
    fn oneshot_slot_send_and_recv() {
        let slot = OneShotSlot::new();
        assert!(!slot.is_ready());
        assert_eq!(slot.try_recv(), None);
        assert_eq!(slot.send("hello".to_string()), Ok(()));
        assert!(slot.is_ready());
        assert_eq!(slot.try_recv(), Some("hello".to_string()));
        assert_eq!(slot.try_recv(), None);
    }

    #[test]
    fn oneshot_slot_rejects_second_send_and_returns_payload() {
        let slot = OneShotSlot::new();
        assert_eq!(slot.send(10), Ok(()));
        assert_eq!(slot.send(20), Err(OneShotError::AlreadyUsed(20)));
        assert_eq!(slot.try_recv(), Some(10));
    }

    #[test]
    fn oneshot_slot_drops_unconsumed_value_on_drop() {
        let drops = Arc::new(AtomicUsize::new(0));
        {
            let slot = OneShotSlot::new();
            slot.send(DropTracker {
                id: 7,
                drops: Arc::clone(&drops),
            })
            .expect("send once");
            assert_eq!(drops.load(Ordering::SeqCst), 0);
        }
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn oneshot_slot_does_not_double_drop_after_recv() {
        let drops = Arc::new(AtomicUsize::new(0));
        {
            let slot = OneShotSlot::new();
            slot.send(DropTracker {
                id: 9,
                drops: Arc::clone(&drops),
            })
            .expect("send once");
            let item = slot.try_recv().expect("received item");
            assert_eq!(item.id, 9);
            drop(item);
            assert_eq!(drops.load(Ordering::SeqCst), 1);
        }
        // Dropping `slot` must not drop a second time.
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn oneshot_channel_cross_thread_handoff() {
        let (tx, rx) = oneshot_channel();
        let handle = thread::spawn(move || {
            let payload = vec![1, 2, 3, 4, 5];
            tx.send(payload).expect("send succeeds");
        });
        assert_eq!(rx.recv_blocking(), Some(vec![1, 2, 3, 4, 5]));
        handle.join().expect("sender join");
    }

    #[test]
    fn oneshot_channel_returns_none_when_sender_dropped_without_sending() {
        let (tx, rx) = oneshot_channel::<u64>();
        thread::spawn(move || {
            drop(tx);
        });
        assert_eq!(rx.recv_blocking(), None);
    }

    #[test]
    fn mini_arc_strong_count_and_clone() {
        let a = MiniArc::new(42);
        assert_eq!(MiniArc::strong_count(&a), 1);
        let b = MiniArc::clone(&a);
        assert_eq!(MiniArc::strong_count(&a), 2);
        assert_eq!(*b, 42);
        drop(b);
        assert_eq!(MiniArc::strong_count(&a), 1);
    }

    #[test]
    fn mini_arc_get_mut_only_when_unique() {
        let mut a = MiniArc::new(100);
        assert_eq!(MiniArc::get_mut(&mut a), Some(&mut 100));
        let b = MiniArc::clone(&a);
        assert!(MiniArc::get_mut(&mut a).is_none());
        drop(b);
        *MiniArc::get_mut(&mut a).expect("now unique") = 250;
        assert_eq!(*a, 250);
    }

    #[test]
    fn mini_arc_drops_inner_exactly_once_across_threads() {
        let drops = Arc::new(AtomicUsize::new(0));
        let arc = MiniArc::new(DropTracker {
            id: 1,
            drops: Arc::clone(&drops),
        });
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let c = MiniArc::clone(&arc);
                thread::spawn(move || {
                    assert_eq!(c.id, 1);
                    drop(c);
                })
            })
            .collect();
        drop(arc);
        for h in handles {
            h.join().expect("thread join");
        }
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn mini_arc_release_acquire_visibility() {
        for _ in 0..100 {
            let shared = MiniArc::new(vec![10u64, 20, 30, 40]);
            let c1 = MiniArc::clone(&shared);
            let h = thread::spawn(move || c1.iter().sum::<u64>());
            assert_eq!(shared.iter().sum::<u64>(), 100);
            drop(shared);
            assert_eq!(h.join().expect("join"), 100);
        }
    }

    #[test]
    fn treiber_stack_lifo_order() {
        let stack = TaggedTreiberStack::with_capacity(4);
        assert!(stack.is_empty());
        assert_eq!(stack.push(1), Ok(()));
        assert_eq!(stack.push(2), Ok(()));
        assert_eq!(stack.push(3), Ok(()));
        assert!(!stack.is_empty());
        assert_eq!(stack.pop(), Some(3));
        assert_eq!(stack.pop(), Some(2));
        assert_eq!(stack.pop(), Some(1));
        assert_eq!(stack.pop(), None);
        assert!(stack.is_empty());
    }

    #[test]
    fn treiber_stack_capacity_overflow_returns_value() {
        let stack = TaggedTreiberStack::with_capacity(2);
        assert_eq!(stack.capacity(), 2);
        assert_eq!(stack.push("a"), Ok(()));
        assert_eq!(stack.push("b"), Ok(()));
        assert_eq!(stack.push("c"), Err("c"));
        assert_eq!(stack.pop(), Some("b"));
        assert_eq!(stack.push("d"), Ok(()));
        assert_eq!(stack.pop(), Some("d"));
        assert_eq!(stack.pop(), Some("a"));
        assert_eq!(stack.pop(), None);
    }

    #[test]
    fn treiber_stack_zero_capacity_behaves_safely() {
        let stack = TaggedTreiberStack::with_capacity(0);
        assert!(stack.is_empty());
        assert_eq!(stack.push(9), Err(9));
        assert_eq!(stack.pop(), None);
    }

    #[test]
    fn treiber_stack_drops_remaining_elements_without_leaks() {
        let drops = Arc::new(AtomicUsize::new(0));
        {
            let stack = TaggedTreiberStack::with_capacity(6);
            for i in 0..5 {
                stack
                    .push(DropTracker {
                        id: i,
                        drops: Arc::clone(&drops),
                    })
                    .expect("fits");
            }
            // Pop 2 of them and drop them early
            let a = stack.pop().expect("item");
            let b = stack.pop().expect("item");
            drop(a);
            drop(b);
            assert_eq!(drops.load(Ordering::SeqCst), 2);
        }
        // Remaining 3 must be dropped by TaggedTreiberStack::drop.
        assert_eq!(drops.load(Ordering::SeqCst), 5);
    }

    #[test]
    fn treiber_stack_slot_recycling_updates_generation_tag() {
        let stack = TaggedTreiberStack::with_capacity(2);
        let gen0 = unpack_head(stack.data_head.load(Ordering::Relaxed)).0;
        stack.push(11).unwrap();
        let gen1 = unpack_head(stack.data_head.load(Ordering::Relaxed)).0;
        assert_eq!(gen1, gen0 + 1);
        assert_eq!(stack.pop(), Some(11));
        let gen2 = unpack_head(stack.data_head.load(Ordering::Relaxed)).0;
        assert_eq!(gen2, gen1 + 1);
        stack.push(22).unwrap();
        let (gen3, idx) = unpack_head(stack.data_head.load(Ordering::Relaxed));
        // Even though slot index might repeat, generation tag strictly advances.
        assert_eq!(gen3, gen2 + 1);
        assert!(idx < 2);
    }

    #[test]
    fn treiber_stack_concurrent_producers_and_consumers() {
        const THREADS: usize = 4;
        const PER_THREAD: usize = 500;
        let stack = Arc::new(TaggedTreiberStack::with_capacity(THREADS * PER_THREAD));

        let producers: Vec<_> = (0..THREADS)
            .map(|tid| {
                let s = Arc::clone(&stack);
                thread::spawn(move || {
                    for i in 0..PER_THREAD {
                        let val = tid * PER_THREAD + i;
                        while s.push(val).is_err() {
                            thread::yield_now();
                        }
                    }
                })
            })
            .collect();
        for p in producers {
            p.join().expect("producer");
        }

        let collected = Arc::new(SpinLock::new(Vec::with_capacity(THREADS * PER_THREAD)));
        let consumers: Vec<_> = (0..THREADS)
            .map(|_| {
                let s = Arc::clone(&stack);
                let out = Arc::clone(&collected);
                thread::spawn(move || {
                    let mut local = Vec::new();
                    while let Some(v) = s.pop() {
                        local.push(v);
                    }
                    out.lock().extend(local);
                })
            })
            .collect();
        for c in consumers {
            c.join().expect("consumer");
        }

        let vals = collected.lock();
        let unique: BTreeSet<usize> = vals.iter().copied().collect();
        assert_eq!(vals.len(), THREADS * PER_THREAD);
        assert_eq!(unique.len(), THREADS * PER_THREAD);
        assert!(stack.is_empty());
    }

    #[test]
    fn seq_snapshot_consistent_reads_after_writes() {
        let snap = SeqSnapshot::new(0, 0);
        assert_eq!(snap.version(), 0);
        snap.write(42, 84);
        assert_eq!(snap.version(), 2);
        assert_eq!(snap.read_consistent(), (42, 84));
    }

    #[test]
    fn seq_snapshot_concurrent_stress_no_torn_reads() {
        let snap = Arc::new(SeqSnapshot::new(0, 7));
        let done = Arc::new(AtomicBool::new(false));
        let w_snap = Arc::clone(&snap);
        let w_done = Arc::clone(&done);
        let writer = thread::spawn(move || {
            for i in 1u64..=20_000 {
                w_snap.write(i, i * 3 + 7);
            }
            w_done.store(true, Ordering::Release);
        });
        let readers: Vec<_> = (0..3)
            .map(|_| {
                let r_snap = Arc::clone(&snap);
                let r_done = Arc::clone(&done);
                thread::spawn(move || {
                    while !r_done.load(Ordering::Acquire) {
                        let (a, b) = r_snap.read_consistent();
                        assert_eq!(b, a * 3 + 7, "observed torn snapshot: ({a}, {b})");
                    }
                    let (a, b) = r_snap.read_consistent();
                    assert_eq!(b, a * 3 + 7);
                })
            })
            .collect();
        writer.join().expect("writer join");
        for r in readers {
            r.join().expect("reader join");
        }
        assert_eq!(snap.read_consistent(), (20_000, 60_007));
    }

    #[test]
    fn self_ref_buffer_tail_slice_matches_inline_buffer() {
        let pinned = SelfRefBuffer::new("cargo-pin-invariant", 6);
        assert_eq!(pinned.as_ref().full_text(), "cargo-pin-invariant");
        assert_eq!(pinned.as_ref().tail_slice(), "pin-invariant");
        let base = pinned.as_ref().buf_addr();
        let tail_ptr = pinned.as_ref().tail_slice().as_ptr() as usize;
        assert_eq!(tail_ptr, base + 6);
    }

    #[test]
    fn self_ref_buffer_remains_valid_when_pin_box_moved_in_vec() {
        let mut vec: Vec<Pin<Box<SelfRefBuffer>>> = Vec::new();
        for i in 0..32 {
            vec.push(SelfRefBuffer::new("0123456789abcdef", i % 10));
        }
        // Di chuyển `Pin<Box<_>>` khi `Vec` tái cấp phát chỉ dời con trỏ 8-byte, không dời `[u8; 64]`.
        for (i, item) in vec.iter().enumerate() {
            let offset = i % 10;
            assert_eq!(
                item.as_ref().tail_slice().as_ptr() as usize,
                item.as_ref().buf_addr() + offset
            );
        }
        assert_eq!(vec[0].as_ref().tail_slice(), "0123456789abcdef");
        assert_eq!(vec[5].as_ref().tail_slice(), "56789abcdef");
        assert_eq!(vec[15].as_ref().tail_slice(), "56789abcdef");
    }

    #[test]
    fn self_ref_buffer_clamps_utf8_boundaries_safely() {
        let pinned = SelfRefBuffer::new("abc", 999);
        assert_eq!(pinned.as_ref().tail_slice(), "");
        let vn = SelfRefBuffer::new("Đồng thời tầng thấp Rust", 4);
        assert!(vn.as_ref().full_text().starts_with("Đồng"));
        assert!(!vn.as_ref().tail_slice().is_empty());
    }

    #[test]
    fn fence_release_acquire_orders_non_atomic_flag_pattern() {
        let flag = Arc::new(AtomicBool::new(false));
        let payload = Arc::new(AtomicUsize::new(0));
        let f2 = Arc::clone(&flag);
        let p2 = Arc::clone(&payload);
        let writer = thread::spawn(move || {
            p2.store(1337, Ordering::Relaxed);
            fence(Ordering::Release);
            f2.store(true, Ordering::Relaxed);
        });
        while !flag.load(Ordering::Relaxed) {
            thread::yield_now();
        }
        fence(Ordering::Acquire);
        assert_eq!(payload.load(Ordering::Relaxed), 1337);
        writer.join().expect("writer");
    }

    #[test]
    fn pack_unpack_head_roundtrip_extremes() {
        for &(g, i) in &[(0, 0), (1, EMPTY_IDX), (u32::MAX, 42), (0xDEAD_BEEF, 1023)] {
            assert_eq!(unpack_head(pack_head(g, i)), (g, i));
        }
    }

    #[test]
    fn spinlock_reentrant_after_explicit_drop() {
        let lock = SpinLock::new(String::from("init"));
        {
            let mut g = lock.lock();
            g.push_str("-v1");
            drop(g);
            let g2 = lock.lock();
            assert_eq!(&*g2, "init-v1");
        }
    }

    #[test]
    fn treiber_stack_interleaved_drop_trackers_no_leak_under_stress() {
        let drops = Arc::new(AtomicUsize::new(0));
        {
            let stack = Arc::new(TaggedTreiberStack::with_capacity(128));
            let workers: Vec<_> = (0..4)
                .map(|t| {
                    let s = Arc::clone(&stack);
                    let d = Arc::clone(&drops);
                    thread::spawn(move || {
                        for i in 0..100 {
                            let _ = s.push(DropTracker {
                                id: t * 100 + i,
                                drops: Arc::clone(&d),
                            });
                            if i % 2 == 0 {
                                let _ = s.pop();
                            }
                        }
                    })
                })
                .collect();
            for w in workers {
                w.join().expect("worker");
            }
        }
        // Every created DropTracker (4 * 100 = 400) was either popped & dropped or dropped on stack drop.
        assert_eq!(drops.load(Ordering::SeqCst), 400);
    }
}
