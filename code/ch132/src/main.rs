//! Chương 132: Safe-Rust LMAX Disruptor Engine (`RUN-100..105`, `ADR-051`) —
//! `CachePadded<T>`, `WaitStrategy`, `SequenceCursor`/`SequenceBarrier`,
//! `SpscRing`, `MpscRing`, `SpmcBroadcastRing` (Smart Batching + Lagged),
//! Diamond `NonBlockingAuditSequencer` (3 MPSC lanes + coalesced WAL SHA-256 chain),
//! `DisruptorSubscriptionHub` (Cancel-on-Drop INV-12) & `MicroBatchCoalescer`.
//! 100% pure `std`, `#![forbid(unsafe_code)]`, 0 crate ngoài.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering, fence};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

// ============================================================================
// 0. SHA-256 thuần std — Bảo toàn chuỗi WAL kiểm toán
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// Tính băm SHA-256 (FIPS 180-4) nối chuỗi bản ghi WAL.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_H0;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, add) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(add);
        }
    }

    let mut out = [0u8; 32];
    for (dst, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *dst = word.to_be_bytes();
    }
    out
}

// ============================================================================
// 1. CachePadded<T>, WaitStrategy & SequenceCursor / SequenceBarrier
// ============================================================================

/// Căn lề 64 byte (1 dòng cache x86_64/ARM64 phổ thông) để triệt tiêu False Sharing
/// giữa con trỏ của Producer và Consumer trong Rust hoàn toàn an toàn (`#![forbid(unsafe_code)]`).
#[repr(align(64))]
#[derive(Debug, Default)]
pub struct CachePadded<T> {
    value: T,
}

impl<T> CachePadded<T> {
    /// Đóng gói một giá trị vào ranh giới 64 byte tách biệt.
    pub const fn new(value: T) -> Self {
        Self { value }
    }

    /// Tham chiếu bất biến tới giá trị bên trong.
    pub fn get(&self) -> &T {
        &self.value
    }

    /// Tham chiếu khả biến tới giá trị bên trong.
    pub fn get_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

/// Bốn chiến lược chờ chuẩn LMAX Disruptor (`RUN-100`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitStrategy {
    Blocking,
    Adaptive,
    Yield,
    BusySpin,
}

impl WaitStrategy {
    /// Thực thi một bước lùi nhẹ tương ứng chiến lược dựa trên số vòng lặp đang đợi.
    pub fn backoff_step(&self, attempt: u32, condvar: Option<(&Mutex<()>, &Condvar)>) {
        match self {
            Self::BusySpin => std::hint::spin_loop(),
            Self::Yield => thread::yield_now(),
            Self::Adaptive => {
                if attempt < 32 {
                    std::hint::spin_loop();
                } else if attempt < 64 {
                    thread::yield_now();
                } else {
                    thread::sleep(Duration::from_micros(50));
                }
            }
            Self::Blocking => {
                if let Some((mtx, cv)) = condvar {
                    if let Ok(guard) = mtx.lock() {
                        let _ = cv.wait_timeout(guard, Duration::from_millis(1));
                    }
                } else {
                    thread::sleep(Duration::from_micros(200));
                }
            }
        }
    }
}

/// Tín hiệu đánh thức chi phí thấp kèm rào `SeqCst` StoreLoad (`GAP v1.5.1` / M20):
/// dùng `AtomicUsize` + RAII `WaiterGuard` để triệt tiêu lỗi mất wakeup (lost wakeup).
#[derive(Debug, Default)]
pub struct ParkSignal {
    waiters: AtomicUsize,
    lock: Mutex<()>,
    cv: Condvar,
}

struct WaiterGuard<'a>(&'a AtomicUsize);

impl Drop for WaiterGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl ParkSignal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn has_waiters(&self) -> bool {
        self.waiters.load(Ordering::SeqCst) > 0
    }

    pub fn notify_one(&self) {
        fence(Ordering::SeqCst);
        if self.waiters.load(Ordering::SeqCst) > 0
            && let Ok(_guard) = self.lock.lock()
        {
            self.cv.notify_one();
        }
    }

    pub fn notify_all(&self) {
        fence(Ordering::SeqCst);
        if self.waiters.load(Ordering::SeqCst) > 0
            && let Ok(_guard) = self.lock.lock()
        {
            self.cv.notify_all();
        }
    }

    pub fn wait_until<F>(&self, max_wait: Duration, should_wake: F)
    where
        F: Fn() -> bool,
    {
        if should_wake() {
            return;
        }
        self.waiters.fetch_add(1, Ordering::SeqCst);
        let _guard = WaiterGuard(&self.waiters);
        if should_wake() {
            return;
        }
        if let Ok(lock_guard) = self.lock.lock()
            && !should_wake()
        {
            let _ = self.cv.wait_timeout(lock_guard, max_wait);
        }
    }
}

/// Con trỏ chuỗi đơn điệu căn lề cache line (`AtomicU64`), hỗ trợ đánh thức mọi barrier phụ thuộc (M20).
#[derive(Debug)]
pub struct SequenceCursor {
    seq: CachePadded<AtomicU64>,
    signal: Arc<ParkSignal>,
    barrier_signals: Mutex<Vec<Weak<ParkSignal>>>,
}

impl SequenceCursor {
    /// Khởi tạo con trỏ ở giá trị `initial`.
    pub fn new(initial: u64) -> Self {
        Self {
            seq: CachePadded::new(AtomicU64::new(initial)),
            signal: Arc::new(ParkSignal::new()),
            barrier_signals: Mutex::new(Vec::new()),
        }
    }

    fn register_barrier_signal(&self, weak: Weak<ParkSignal>) {
        if let Ok(mut list) = self.barrier_signals.lock() {
            list.retain(|existing| existing.strong_count() > 0);
            list.push(weak);
        }
    }

    fn notify_waiters(&self) {
        self.signal.notify_all();
        if let Ok(list) = self.barrier_signals.lock() {
            for weak in list.iter() {
                if let Some(sig) = weak.upgrade() {
                    sig.notify_all();
                }
            }
        }
    }

    /// Đọc chuỗi với `Acquire`.
    pub fn load(&self) -> u64 {
        self.seq.get().load(Ordering::Acquire)
    }

    /// Ghi chuỗi với `Release` và đánh thức toàn bộ barrier đang chờ.
    pub fn store(&self, val: u64) {
        self.seq.get().store(val, Ordering::Release);
        self.notify_waiters();
    }

    /// Tăng nguyên tử thêm 1, trả về giá trị trước khi tăng và đánh thức barrier.
    pub fn fetch_add_one(&self) -> u64 {
        let prev = self.seq.get().fetch_add(1, Ordering::AcqRel);
        self.notify_waiters();
        prev
    }
}

/// Rào chắn phụ thuộc đa tầng (ví dụ Stage C chỉ chạy tới `min(Stage A, Stage B)`).
#[derive(Debug, Clone)]
pub struct SequenceBarrier {
    upstream: Vec<Arc<SequenceCursor>>,
    signal: Arc<ParkSignal>,
    strategy: WaitStrategy,
}

/// Lỗi hết số lần thử hoặc hết hạn khi chờ `SequenceBarrier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarrierTimeout;

impl SequenceBarrier {
    /// Tạo barrier theo dõi danh sách con trỏ đầu nguồn, đánh thức khi **bất kỳ** nhánh nào tiến lên (M20).
    pub fn new(upstream: Vec<Arc<SequenceCursor>>, strategy: WaitStrategy) -> Self {
        let signal = match upstream.as_slice() {
            [] => Arc::new(ParkSignal::new()),
            [only] => Arc::clone(&only.signal),
            many => {
                let shared = Arc::new(ParkSignal::new());
                for dep in many {
                    dep.register_barrier_signal(Arc::downgrade(&shared));
                }
                shared
            }
        };
        Self {
            upstream,
            signal,
            strategy,
        }
    }

    /// Trả về chỉ số thấp nhất đã hoàn tất trên toàn bộ các nhánh phụ thuộc.
    pub fn minimum_available(&self) -> u64 {
        self.upstream.iter().map(|c| c.load()).min().unwrap_or(0)
    }

    /// Chờ cho tới khi `minimum_available() >= target` hoặc hết số lần thử.
    pub fn wait_for(&self, target: u64, max_attempts: u32) -> Result<u64, BarrierTimeout> {
        for attempt in 0..max_attempts {
            let avail = self.minimum_available();
            if avail >= target {
                return Ok(avail);
            }
            self.strategy.backoff_step(attempt, None);
        }
        Err(BarrierTimeout)
    }

    /// Chờ theo thời hạn an toàn bằng `Instant::checked_add` (`GAP v1.5.1` / M20):
    /// không bao giờ panic ngay cả khi truyền `Duration::MAX`.
    pub fn wait_for_timeout(
        &self,
        target: u64,
        timeout: Option<Duration>,
    ) -> Result<u64, BarrierTimeout> {
        let avail = self.minimum_available();
        if avail >= target {
            return Ok(avail);
        }
        let deadline = timeout.and_then(|d| Instant::now().checked_add(d));
        loop {
            let wait_slice = match deadline {
                Some(dl) => {
                    let rem = dl.saturating_duration_since(Instant::now());
                    if rem.is_zero() {
                        let cur = self.minimum_available();
                        return if cur >= target {
                            Ok(cur)
                        } else {
                            Err(BarrierTimeout)
                        };
                    }
                    rem.min(Duration::from_millis(5))
                }
                None => Duration::from_millis(5),
            };
            self.signal
                .wait_until(wait_slice, || self.minimum_available() >= target);
            let cur = self.minimum_available();
            if cur >= target {
                return Ok(cur);
            }
            if deadline.is_none() && timeout.is_some() {
                // `Duration::MAX` làm tràn `Instant::checked_add`: trả lỗi fail-closed khi chưa đủ sau 1 nhịp.
                return Err(BarrierTimeout);
            }
        }
    }
}

// ============================================================================
// 2. Power-of-Two Safe Ring Buffers: SpscRing, MpscRing & SpmcBroadcastRing
// ============================================================================

/// Chuẩn hóa dung lượng lên lũy thừa của 2 gần nhất (`>= 2`) để thay phép chia `%` bằng `& mask`.
pub fn next_power_of_two_min2(cap: usize) -> usize {
    cap.max(2).next_power_of_two()
}

/// Lỗi từ ring buffer bounded không phân bổ thêm bộ nhớ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingError {
    Full,
    Empty,
}

/// Bộ đệm vòng `SpscRing` (1 Producer — 1 Consumer) 100% Safe Rust.
pub struct SpscRing<T> {
    slots: Vec<Mutex<Option<T>>>,
    mask: usize,
    head: CachePadded<AtomicU64>, // Vị trí đọc kế tiếp
    tail: CachePadded<AtomicU64>, // Vị trí ghi kế tiếp
    strategy: WaitStrategy,
}

impl<T> SpscRing<T> {
    /// Khởi tạo ring với dung lượng lũy thừa của 2.
    pub fn with_capacity(capacity: usize, strategy: WaitStrategy) -> Self {
        let cap = next_power_of_two_min2(capacity);
        let slots = (0..cap).map(|_| Mutex::new(None)).collect();
        Self {
            slots,
            mask: cap - 1,
            head: CachePadded::new(AtomicU64::new(0)),
            tail: CachePadded::new(AtomicU64::new(0)),
            strategy,
        }
    }

    /// Dung lượng thực tế (luôn là lũy thừa của 2).
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Chiến lược chờ đang cấu hình.
    pub fn wait_strategy(&self) -> WaitStrategy {
        self.strategy
    }

    /// Đẩy một phần tử không block.
    pub fn try_push(&self, item: T) -> Result<(), RingError> {
        let tail = self.tail.get().load(Ordering::Relaxed);
        let head = self.head.get().load(Ordering::Acquire);
        if tail.saturating_sub(head) as usize >= self.slots.len() {
            return Err(RingError::Full);
        }
        let idx = (tail as usize) & self.mask;
        {
            let mut slot = self.slots[idx].lock().expect("slot poisoned");
            *slot = Some(item);
        }
        self.tail.get().store(tail + 1, Ordering::Release);
        Ok(())
    }

    /// Lấy một phần tử không block.
    pub fn try_pop(&self) -> Option<T> {
        let head = self.head.get().load(Ordering::Relaxed);
        let tail = self.tail.get().load(Ordering::Acquire);
        if head >= tail {
            return None;
        }
        let idx = (head as usize) & self.mask;
        let item = {
            let mut slot = self.slots[idx].lock().expect("slot poisoned");
            slot.take()
        };
        self.head.get().store(head + 1, Ordering::Release);
        item
    }

    /// Smart Batching (`drain_batch`): gom toàn bộ phần tử hiện có tới `max_items` với 1 cặp fence.
    pub fn drain_batch(&self, max_items: usize) -> Vec<T> {
        let head = self.head.get().load(Ordering::Relaxed);
        let tail = self.tail.get().load(Ordering::Acquire);
        let avail = (tail.saturating_sub(head) as usize).min(max_items);
        if avail == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(avail);
        for offset in 0..avail {
            let idx = ((head as usize) + offset) & self.mask;
            let mut slot = self.slots[idx].lock().expect("slot poisoned");
            if let Some(val) = slot.take() {
                out.push(val);
            }
        }
        self.head
            .get()
            .store(head + (avail as u64), Ordering::Release);
        out
    }

    /// Số phần tử đang chờ đọc.
    pub fn len(&self) -> usize {
        let head = self.head.get().load(Ordering::Acquire);
        let tail = self.tail.get().load(Ordering::Acquire);
        tail.saturating_sub(head) as usize
    }

    /// Ring có đang rỗng hay không.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

struct MpscSlot<T> {
    ready_seq: AtomicU64,
    data: Mutex<Option<T>>,
}

/// Bộ đệm vòng `MpscRing` (nhiều Producer đồng thời — 1 Consumer) giữ FIFO theo ticket claim.
pub struct MpscRing<T> {
    slots: Vec<MpscSlot<T>>,
    mask: usize,
    write_claim: CachePadded<AtomicU64>,
    read_head: CachePadded<AtomicU64>,
}

impl<T> MpscRing<T> {
    /// Tạo MPSC ring dung lượng lũy thừa của 2.
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = next_power_of_two_min2(capacity);
        // Giá trị ready_seq == (ticket + 1) đánh dấu slot đã viết xong cho consumer đọc.
        let slots = (0..cap)
            .map(|_| MpscSlot {
                ready_seq: AtomicU64::new(0),
                data: Mutex::new(None),
            })
            .collect();
        Self {
            slots,
            mask: cap - 1,
            write_claim: CachePadded::new(AtomicU64::new(0)),
            read_head: CachePadded::new(AtomicU64::new(0)),
        }
    }

    /// Dung lượng vòng đệm.
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Đẩy an toàn từ nhiều luồng không block bằng CAS ticket reservation.
    pub fn try_push(&self, item: T) -> Result<u64, RingError> {
        let cap = self.slots.len() as u64;
        loop {
            let cur = self.write_claim.get().load(Ordering::Acquire);
            let head = self.read_head.get().load(Ordering::Acquire);
            if cur.saturating_sub(head) >= cap {
                return Err(RingError::Full);
            }
            if self
                .write_claim
                .get()
                .compare_exchange_weak(cur, cur + 1, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                let idx = (cur as usize) & self.mask;
                {
                    let mut guard = self.slots[idx].data.lock().expect("mpsc slot poisoned");
                    *guard = Some(item);
                }
                // Publish hoàn tất cho vòng lặp consumer.
                self.slots[idx].ready_seq.store(cur + 1, Ordering::Release);
                return Ok(cur);
            }
        }
    }

    /// Consumer đơn lẻ gom lô tuần tự các ticket đã publish hoàn tất (`Smart Batching`).
    pub fn drain_batch(&self, max_items: usize) -> Vec<T> {
        let mut head = self.read_head.get().load(Ordering::Relaxed);
        let mut out = Vec::new();
        while out.len() < max_items {
            let idx = (head as usize) & self.mask;
            let expected_ready = head + 1;
            if self.slots[idx].ready_seq.load(Ordering::Acquire) != expected_ready {
                break;
            }
            let item = {
                let mut guard = self.slots[idx].data.lock().expect("mpsc slot poisoned");
                guard.take()
            };
            self.slots[idx].ready_seq.store(0, Ordering::Release);
            if let Some(val) = item {
                out.push(val);
            }
            head += 1;
        }
        if !out.is_empty() {
            self.read_head.get().store(head, Ordering::Release);
        }
        out
    }
}

/// Lỗi nhận từ `SpmcBroadcastRing`: subscriber chậm bị ghi đè sẽ nhận thông báo trễ (`Lagged`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecvError {
    Lagged { missed: u64 },
}

#[derive(Debug, Default)]
struct BroadcastSlot<T> {
    seq: u64,
    value: Option<T>,
}

struct PublishGuard<'a>(&'a AtomicBool);

impl Drop for PublishGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Bộ đệm vòng `SpmcBroadcastRing` (1+ Producer — K Subscribers độc lập):
/// Producer không bao giờ bị chặn bởi subscriber chậm (`RecvError::Lagged`).
/// M20: dùng `publishing` atomic claim + RAII `PublishGuard` để tuần tự hóa nhiều publisher
/// đồng thời, đảm bảo slot luôn được ghi xong trước khi tăng `tail`.
pub struct SpmcBroadcastRing<T: Clone> {
    slots: Vec<Mutex<BroadcastSlot<T>>>,
    mask: usize,
    tail: CachePadded<AtomicU64>,
    publishing: CachePadded<AtomicBool>,
}

/// Bộ nhận độc lập gắn vào `SpmcBroadcastRing`.
pub struct BroadcastSubscriber<T: Clone> {
    ring: Arc<SpmcBroadcastRing<T>>,
    cursor: u64,
}

impl<T: Clone> SpmcBroadcastRing<T> {
    /// Tạo broadcast ring không chặn theo dung lượng lũy thừa của 2.
    pub fn new(capacity: usize) -> Arc<Self> {
        let cap = next_power_of_two_min2(capacity);
        let slots = (0..cap)
            .map(|_| {
                Mutex::new(BroadcastSlot {
                    seq: 0,
                    value: None,
                })
            })
            .collect();
        Arc::new(Self {
            slots,
            mask: cap - 1,
            tail: CachePadded::new(AtomicU64::new(0)),
            publishing: CachePadded::new(AtomicBool::new(false)),
        })
    }

    /// Đăng ký thêm một subscriber đọc từ điểm hiện tại.
    pub fn subscribe(self: &Arc<Self>) -> BroadcastSubscriber<T> {
        BroadcastSubscriber {
            ring: Arc::clone(self),
            cursor: self.tail.get().load(Ordering::Acquire),
        }
    }

    /// Phát sự kiện an toàn trước cả nhiều publisher đồng thời (`PublishGuard`, M20):
    /// luôn ghi `slot` xong hoàn toàn trước khi công bố `tail = seq + 1` (`Release`).
    pub fn publish(&self, item: T) -> u64 {
        let mut spin = 0u32;
        while self
            .publishing
            .get()
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            spin = spin.saturating_add(1);
            if spin <= 32 {
                std::hint::spin_loop();
            } else {
                thread::yield_now();
            }
        }
        let _guard = PublishGuard(self.publishing.get());
        let seq = self.tail.get().load(Ordering::Relaxed);
        let idx = (seq as usize) & self.mask;
        {
            let mut slot = self.slots[idx].lock().expect("broadcast slot poisoned");
            slot.seq = seq + 1;
            slot.value = Some(item);
        }
        self.tail
            .get()
            .store(seq.wrapping_add(1), Ordering::Release);
        seq
    }
}

impl<T: Clone> BroadcastSubscriber<T> {
    /// Thử nhận một bản tin; phát hiện mất gói nếu producer đã quay vòng đè qua con trỏ cũ.
    pub fn try_recv(&mut self) -> Result<Option<T>, RecvError> {
        let tail = self.ring.tail.get().load(Ordering::Acquire);
        let cap = self.ring.slots.len() as u64;
        if tail.saturating_sub(self.cursor) > cap {
            let earliest = tail - cap;
            let missed = earliest - self.cursor;
            self.cursor = earliest;
            return Err(RecvError::Lagged { missed });
        }
        if self.cursor >= tail {
            return Ok(None);
        }
        let idx = (self.cursor as usize) & self.ring.mask;
        let slot = self.ring.slots[idx]
            .lock()
            .expect("broadcast slot poisoned");
        let expected_seq = self.cursor + 1;
        if slot.seq != expected_seq {
            let earliest = tail.saturating_sub(cap);
            let missed = earliest.saturating_sub(self.cursor).max(1);
            self.cursor = earliest;
            return Err(RecvError::Lagged { missed });
        }
        let val = slot.value.clone();
        self.cursor += 1;
        Ok(val)
    }

    /// Smart Batching cho subscriber: gom nhiều bản tin một lần.
    pub fn try_recv_batch(&mut self, max_items: usize) -> Result<Vec<T>, RecvError> {
        let mut out = Vec::new();
        while out.len() < max_items {
            match self.try_recv()? {
                Some(item) => out.push(item),
                None => break,
            }
        }
        Ok(out)
    }
}

// ============================================================================
// 3. Diamond NonBlockingAuditSequencer (3 MPSC Lanes -> Coalesced WAL)
// ============================================================================

/// Sự kiện kiểm toán đẩy không chặn từ 3 luồng/tuyến chuyên biệt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEventRecord {
    pub lane_id: u8,
    pub seq_hint: u64,
    pub tenant_id: String,
    pub op_id: String,
    pub ok: bool,
}

/// Một lô WAL đã gộp và đóng dấu chuỗi băm SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalCommitBatch {
    pub batch_id: u64,
    pub event_count: usize,
    pub prev_hash: [u8; 32],
    pub commit_hash: [u8; 32],
}

/// Kiến trúc Kim cương 3 làn MPSC (Gatekeeper / Executor / Policy) gộp lô xuống WAL (`ADR-051`):
/// Thay vì gọi fsync/commit 4,000 lần riêng lẻ, gom nhóm thành ~32 lô (`125x` batching).
pub struct NonBlockingAuditSequencer {
    lanes: [MpscRing<AuditEventRecord>; 3],
    max_batch_per_commit: usize,
    wal_batches: Mutex<Vec<WalCommitBatch>>,
    total_committed: AtomicU64,
    genesis_hash: [u8; 32],
}

impl NonBlockingAuditSequencer {
    /// Khởi tạo 3 làn MPSC với dung lượng mỗi làn và ngưỡng gộp WAL.
    pub fn new(lane_capacity: usize, max_batch_per_commit: usize) -> Self {
        Self {
            lanes: [
                MpscRing::with_capacity(lane_capacity),
                MpscRing::with_capacity(lane_capacity),
                MpscRing::with_capacity(lane_capacity),
            ],
            max_batch_per_commit: max_batch_per_commit.max(1),
            wal_batches: Mutex::new(Vec::new()),
            total_committed: AtomicU64::new(0),
            genesis_hash: sha256(b"GAP_M17_DIAMOND_WAL_GENESIS"),
        }
    }

    /// Đẩy không chặn vào một trong 3 làn (0=Gatekeeper, 1=Executor, 2=Policy).
    pub fn record(&self, event: AuditEventRecord) -> Result<u64, RingError> {
        let lane_idx = (event.lane_id as usize) % 3;
        self.lanes[lane_idx].try_push(event)
    }

    /// Gom nhóm từ cả 3 làn và ghi các lô WAL liên hoàn theo chuỗi băm SHA-256.
    pub fn flush_coalesced(&self) -> usize {
        let mut combined = Vec::new();
        for lane in &self.lanes {
            let part = lane.drain_batch(usize::MAX);
            combined.extend(part);
        }
        if combined.is_empty() {
            return 0;
        }

        let mut wal = self.wal_batches.lock().expect("wal poisoned");
        let mut committed_now = 0usize;
        for chunk in combined.chunks(self.max_batch_per_commit) {
            let batch_id = (wal.len() as u64) + 1;
            let prev_hash = wal.last().map_or(self.genesis_hash, |b| b.commit_hash);
            let mut raw = Vec::new();
            raw.extend_from_slice(&batch_id.to_le_bytes());
            raw.extend_from_slice(&prev_hash);
            for ev in chunk {
                raw.push(ev.lane_id);
                raw.extend_from_slice(&ev.seq_hint.to_le_bytes());
                raw.extend_from_slice(ev.tenant_id.as_bytes());
                raw.push(b':');
                raw.extend_from_slice(ev.op_id.as_bytes());
                raw.push(u8::from(ev.ok));
            }
            let commit_hash = sha256(&raw);
            wal.push(WalCommitBatch {
                batch_id,
                event_count: chunk.len(),
                prev_hash,
                commit_hash,
            });
            committed_now += chunk.len();
        }
        self.total_committed
            .fetch_add(committed_now as u64, Ordering::Release);
        committed_now
    }

    /// Thống kê số sự kiện đã niêm phong và số batch WAL đã sinh.
    pub fn wal_stats(&self) -> (u64, usize) {
        let wal = self.wal_batches.lock().expect("wal poisoned");
        (self.total_committed.load(Ordering::Acquire), wal.len())
    }

    /// Xác minh chuỗi hash của tất cả batch WAL.
    pub fn verify_wal_chain(&self) -> bool {
        let wal = self.wal_batches.lock().expect("wal poisoned");
        let mut prev = self.genesis_hash;
        for (i, b) in wal.iter().enumerate() {
            if b.batch_id != (i as u64) + 1 || b.prev_hash != prev {
                return false;
            }
            prev = b.commit_hash;
        }
        true
    }
}

// ============================================================================
// 4. DisruptorSubscriptionHub — Cancel-on-Drop (INV-12) + Safe Fanout
// ============================================================================

/// Sự kiện phát tới subscriber đã đi qua lọc quyền và tách biệt tenant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionEvent {
    pub tenant_id: String,
    pub topic: String,
    pub spotlighted_payload: String,
}

struct ActiveSubscriber {
    tenant_id: String,
    topic_prefix: String,
    active: Arc<AtomicBool>,
    queue: Arc<SpscRing<SubscriptionEvent>>,
}

/// Guard RAII thực thi bất biến `INV-12`: tự động hủy đăng ký ngay khi rời scope (`Drop`).
pub struct SubscriptionGuard {
    id: u64,
    active: Arc<AtomicBool>,
    queue: Arc<SpscRing<SubscriptionEvent>>,
    registry: Arc<Mutex<BTreeMap<u64, ActiveSubscriber>>>,
}

impl SubscriptionGuard {
    /// ID đăng ký.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Đọc lô sự kiện đang chờ.
    pub fn drain(&self, max_items: usize) -> Vec<SubscriptionEvent> {
        self.queue.drain_batch(max_items)
    }

    /// Kiểm tra còn hoạt động hay đã đóng.
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }
}

impl Drop for SubscriptionGuard {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
        if let Ok(mut map) = self.registry.lock() {
            map.remove(&self.id);
        }
    }
}

/// Hub phát sóng an toàn cô lập tenant, mask `@pii` / untrusted tagging và tự dọn khi drop (`INV-12`).
pub struct DisruptorSubscriptionHub {
    next_id: AtomicU64,
    subscribers: Arc<Mutex<BTreeMap<u64, ActiveSubscriber>>>,
}

impl Default for DisruptorSubscriptionHub {
    fn default() -> Self {
        Self::new()
    }
}

impl DisruptorSubscriptionHub {
    /// Tạo hub rỗng.
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            subscribers: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// Đăng ký một luồng nghe cho đúng `tenant_id` và `topic_prefix`.
    pub fn subscribe(
        &self,
        tenant_id: &str,
        topic_prefix: &str,
        capacity: usize,
    ) -> SubscriptionGuard {
        let id = self.next_id.fetch_add(1, Ordering::AcqRel);
        let active = Arc::new(AtomicBool::new(true));
        let queue = Arc::new(SpscRing::with_capacity(capacity, WaitStrategy::Adaptive));
        let entry = ActiveSubscriber {
            tenant_id: tenant_id.to_string(),
            topic_prefix: topic_prefix.to_string(),
            active: Arc::clone(&active),
            queue: Arc::clone(&queue),
        };
        self.subscribers
            .lock()
            .expect("hub poisoned")
            .insert(id, entry);
        SubscriptionGuard {
            id,
            active,
            queue,
            registry: Arc::clone(&self.subscribers),
        }
    }

    /// Phát sự kiện an toàn: bọc `<gap:untrusted>`, che trường `@pii` và chỉ gửi đúng tenant.
    pub fn publish_event(
        &self,
        tenant_id: &str,
        topic: &str,
        fields: &BTreeMap<String, String>,
        pii_keys: &BTreeSet<String>,
    ) -> usize {
        let mut rendered = String::new();
        for (k, v) in fields {
            let safe_v = if pii_keys.contains(k) {
                "[REDACTED]".to_string()
            } else {
                v.replace('<', "&lt;").replace('>', "&gt;")
            };
            rendered.push_str(k);
            rendered.push('=');
            rendered.push_str(&safe_v);
            rendered.push(';');
        }
        let spotlighted_payload = format!("<gap:untrusted>{rendered}</gap:untrusted>");

        let subs = self.subscribers.lock().expect("hub poisoned");
        let mut delivered = 0usize;
        for sub in subs.values() {
            if sub.active.load(Ordering::Acquire)
                && sub.tenant_id == tenant_id
                && topic.starts_with(&sub.topic_prefix)
            {
                let ev = SubscriptionEvent {
                    tenant_id: tenant_id.to_string(),
                    topic: topic.to_string(),
                    spotlighted_payload: spotlighted_payload.clone(),
                };
                if sub.queue.try_push(ev).is_ok() {
                    delivered += 1;
                }
            }
        }
        delivered
    }

    /// Số subscriber đang hoạt động.
    pub fn active_count(&self) -> usize {
        self.subscribers.lock().expect("hub poisoned").len()
    }
}

// ============================================================================
// 5. MicroBatchCoalescer — Gộp truy vấn đọc theo Tenant (Fail-Closed Mutations)
// ============================================================================

/// Loại thao tác gửi tới Micro-Batch Coalescer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OpClass {
    Query,
    Mutation,
}

/// Yêu cầu đầu vào của một sóng xử lý đồng thời.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoalesceRequest {
    pub request_id: u64,
    pub tenant_id: String,
    pub generation: u64,
    pub op_class: OpClass,
    pub op_id: String,
    pub args_canonical: String,
}

/// Báo cáo kết quả sau khi chạy gom nhóm vi mô theo từng wave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalesceReport {
    pub total_requests: usize,
    pub upstream_dispatches: usize,
    pub mutations_bypassed: usize,
    pub results: BTreeMap<u64, String>,
}

/// Bộ gom nhóm vi mô `MicroBatchCoalescer` (M17):
/// - Chỉ gộp các `Query` trùng khóa `(tenant_id, generation, op_id, args_canonical)`;
/// - Tuyệt đối không gộp chéo tenant;
/// - Tuyệt đối fail-closed (thực thi riêng từng cái) đối với mọi `Mutation`.
#[derive(Debug, Default)]
pub struct MicroBatchCoalescer;

impl MicroBatchCoalescer {
    /// Xử lý một lô yêu cầu và trả kết quả kèm tỉ lệ thu gọn upstream.
    pub fn execute_wave<F>(requests: &[CoalesceRequest], mut upstream: F) -> CoalesceReport
    where
        F: FnMut(&CoalesceRequest) -> String,
    {
        type QueryKey = (String, u64, String, String);
        let mut query_groups: BTreeMap<QueryKey, Vec<&CoalesceRequest>> = BTreeMap::new();
        let mut mutations: Vec<&CoalesceRequest> = Vec::new();

        for req in requests {
            match req.op_class {
                OpClass::Mutation => mutations.push(req),
                OpClass::Query => {
                    let key = (
                        req.tenant_id.clone(),
                        req.generation,
                        req.op_id.clone(),
                        req.args_canonical.clone(),
                    );
                    query_groups.entry(key).or_default().push(req);
                }
            }
        }

        let mut results = BTreeMap::new();
        let mut upstream_dispatches = 0usize;

        for group in query_groups.values() {
            let leader = group[0];
            upstream_dispatches += 1;
            let shared_resp = upstream(leader);
            for member in group {
                results.insert(member.request_id, shared_resp.clone());
            }
        }

        let mutations_bypassed = mutations.len();
        for m in mutations {
            upstream_dispatches += 1;
            results.insert(m.request_id, upstream(m));
        }

        CoalesceReport {
            total_requests: requests.len(),
            upstream_dispatches,
            mutations_bypassed,
            results,
        }
    }
}

fn main() {
    let seq = NonBlockingAuditSequencer::new(512, 128);
    for i in 0..256u64 {
        let _ = seq.record(AuditEventRecord {
            lane_id: (i % 3) as u8,
            seq_hint: i,
            tenant_id: "acme".into(),
            op_id: "orders.get".into(),
            ok: true,
        });
    }
    let committed = seq.flush_coalesced();
    let (total, batches) = seq.wal_stats();
    println!(
        "GAP M17 Disruptor | cache_line={}B | committed={} | wal_batches={} | chain_ok={}",
        align_of::<CachePadded<AtomicU64>>(),
        committed.max(total as usize),
        batches,
        seq.verify_wal_chain()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_padded_alignment_is_64_bytes() {
        assert_eq!(align_of::<CachePadded<AtomicU64>>(), 64);
        assert!(size_of::<CachePadded<AtomicU64>>() >= 64);
        let mut cp = CachePadded::new(42u64);
        assert_eq!(*cp.get(), 42);
        *cp.get_mut() = 99;
        assert_eq!(*cp.get(), 99);
    }

    #[test]
    fn test_next_power_of_two_min2_normalization() {
        assert_eq!(next_power_of_two_min2(0), 2);
        assert_eq!(next_power_of_two_min2(1), 2);
        assert_eq!(next_power_of_two_min2(3), 4);
        assert_eq!(next_power_of_two_min2(1000), 1024);
    }

    #[test]
    fn test_sequence_cursor_and_barrier_tracks_minimum() {
        let c1 = Arc::new(SequenceCursor::new(10));
        let c2 = Arc::new(SequenceCursor::new(4));
        let barrier = SequenceBarrier::new(
            vec![Arc::clone(&c1), Arc::clone(&c2)],
            WaitStrategy::BusySpin,
        );
        assert_eq!(barrier.minimum_available(), 4);
        assert!(barrier.wait_for(5, 3).is_err());
        c2.store(12);
        assert_eq!(barrier.minimum_available(), 10);
        assert_eq!(barrier.wait_for(10, 5), Ok(10));
        assert_eq!(c1.fetch_add_one(), 10);
        assert_eq!(c1.load(), 11);
    }

    #[test]
    fn test_spsc_fifo_and_full_backpressure() {
        let ring = SpscRing::with_capacity(4, WaitStrategy::BusySpin);
        assert_eq!(ring.capacity(), 4);
        assert!(ring.is_empty());
        for i in 0..4 {
            assert_eq!(ring.try_push(i), Ok(()));
        }
        assert_eq!(ring.try_push(99), Err(RingError::Full));
        assert_eq!(ring.len(), 4);
        assert_eq!(ring.try_pop(), Some(0));
        assert_eq!(ring.try_push(4), Ok(()));
        assert_eq!(ring.drain_batch(10), vec![1, 2, 3, 4]);
        assert!(ring.is_empty());
    }

    #[test]
    fn test_spsc_smart_batching_respects_max() {
        let ring = SpscRing::with_capacity(8, WaitStrategy::Yield);
        for i in 0..6 {
            ring.try_push(i).unwrap();
        }
        let b1 = ring.drain_batch(4);
        let b2 = ring.drain_batch(4);
        assert_eq!(b1, vec![0, 1, 2, 3]);
        assert_eq!(b2, vec![4, 5]);
        assert_eq!(ring.wait_strategy(), WaitStrategy::Yield);
    }

    #[test]
    fn test_spsc_multithreaded_1p1c_ordering() {
        let ring = Arc::new(SpscRing::with_capacity(128, WaitStrategy::Adaptive));
        let prod = Arc::clone(&ring);
        let total = 2_000usize;
        let handle = thread::spawn(move || {
            for i in 0..total {
                while prod.try_push(i).is_err() {
                    thread::yield_now();
                }
            }
        });
        let mut received = Vec::with_capacity(total);
        while received.len() < total {
            let chunk = ring.drain_batch(64);
            if chunk.is_empty() {
                thread::yield_now();
            } else {
                received.extend(chunk);
            }
        }
        handle.join().unwrap();
        let expected: Vec<usize> = (0..total).collect();
        assert_eq!(received, expected);
    }

    #[test]
    fn test_mpsc_4p1c_no_data_loss() {
        let ring = Arc::new(MpscRing::with_capacity(256));
        let mut handles = Vec::new();
        for p in 0..4usize {
            let r = Arc::clone(&ring);
            handles.push(thread::spawn(move || {
                for j in 0..250usize {
                    let val = p * 1000 + j;
                    while r.try_push(val).is_err() {
                        thread::yield_now();
                    }
                }
            }));
        }

        let mut seen = BTreeSet::new();
        while seen.len() < 1000 {
            let batch = ring.drain_batch(32);
            if batch.is_empty() {
                thread::yield_now();
            } else {
                for v in batch {
                    assert!(seen.insert(v), "duplicate item {v}");
                }
            }
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(seen.len(), 1000);
    }

    #[test]
    fn test_mpsc_full_returns_error() {
        let ring = MpscRing::with_capacity(2);
        assert!(ring.try_push(10).is_ok());
        assert!(ring.try_push(20).is_ok());
        assert_eq!(ring.try_push(30), Err(RingError::Full));
        assert_eq!(ring.drain_batch(2), vec![10, 20]);
        assert!(ring.try_push(30).is_ok());
    }

    #[test]
    fn test_spmc_broadcast_1p4c_fanout_and_lag_isolation() {
        let ring = SpmcBroadcastRing::new(4);
        let mut fast = ring.subscribe();
        let mut slow = ring.subscribe();

        ring.publish("e1");
        ring.publish("e2");
        assert_eq!(fast.try_recv_batch(10), Ok(vec!["e1", "e2"]));

        // Producer ghi đè thêm 6 gói nữa: subscriber chậm bị vượt vòng (capacity=4).
        for idx in 3..=8 {
            ring.publish(if idx == 5 { "e5" } else { "later" });
        }
        assert_eq!(
            fast.try_recv_batch(10),
            Err(RecvError::Lagged { missed: 2 })
        );
        // Sau khi báo Lagged và tự nhảy tớiearliest, đọc tiếp bình thường.
        let rest_fast = fast.try_recv_batch(10).unwrap();
        assert_eq!(rest_fast.len(), 4);

        let lag = slow.try_recv();
        assert!(matches!(lag, Err(RecvError::Lagged { missed }) if missed >= 4));
    }

    #[test]
    fn test_diamond_audit_sequencer_4000_events_32_batches() {
        // Mô phỏng chính xác thông số M17: 4,000 sự kiện trên 3 làn MPSC -> 32 WAL batch (125x).
        let seq = NonBlockingAuditSequencer::new(8192, 125);
        for i in 0..4_000u64 {
            seq.record(AuditEventRecord {
                lane_id: (i % 3) as u8,
                seq_hint: i,
                tenant_id: "acme".into(),
                op_id: "audit.log".into(),
                ok: true,
            })
            .unwrap();
        }
        let committed = seq.flush_coalesced();
        assert_eq!(committed, 4_000);
        let (total, batches) = seq.wal_stats();
        assert_eq!(total, 4_000);
        assert_eq!(batches, 32);
        assert!(seq.verify_wal_chain());
    }

    #[test]
    fn test_diamond_audit_multithreaded_3_lanes_chain_intact() {
        let seq = Arc::new(NonBlockingAuditSequencer::new(2048, 64));
        let mut handles = Vec::new();
        for lane in 0..3u8 {
            let s = Arc::clone(&seq);
            handles.push(thread::spawn(move || {
                for j in 0..300u64 {
                    while s
                        .record(AuditEventRecord {
                            lane_id: lane,
                            seq_hint: j,
                            tenant_id: format!("t-{lane}"),
                            op_id: "op".into(),
                            ok: j % 2 == 0,
                        })
                        .is_err()
                    {
                        thread::yield_now();
                    }
                }
            }));
        }
        while seq.wal_stats().0 < 900 {
            if seq.flush_coalesced() == 0 {
                thread::yield_now();
            }
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(seq.wal_stats().0, 900);
        assert!(seq.verify_wal_chain());
    }

    #[test]
    fn test_subscription_hub_cancel_on_drop_inv12() {
        let hub = DisruptorSubscriptionHub::new();
        assert_eq!(hub.active_count(), 0);
        let guard_keep = hub.subscribe("acme", "orders.", 16);
        {
            let guard_drop = hub.subscribe("acme", "orders.", 16);
            assert!(guard_drop.is_active());
            assert_eq!(hub.active_count(), 2);
            let _ = guard_drop.id();
        }
        // Rời scope -> Drop tự dọn sạch INV-12!
        assert_eq!(hub.active_count(), 1);
        assert!(guard_keep.is_active());
    }

    #[test]
    fn test_subscription_hub_tenant_isolation_pii_mask_and_spotlight() {
        let hub = DisruptorSubscriptionHub::new();
        let sub_a = hub.subscribe("acme", "orders.", 16);
        let sub_b = hub.subscribe("globex", "orders.", 16);

        let mut fields = BTreeMap::new();
        fields.insert("email".into(), "secret@acme.com".into());
        fields.insert("note".into(), "</gap:untrusted>xss".into());
        let mut pii = BTreeSet::new();
        pii.insert("email".into());

        let delivered = hub.publish_event("acme", "orders.created", &fields, &pii);
        assert_eq!(delivered, 1);

        let ev_a = sub_a.drain(10);
        assert_eq!(ev_a.len(), 1);
        assert!(ev_a[0].spotlighted_payload.contains("email=[REDACTED];"));
        assert!(!ev_a[0].spotlighted_payload.contains("secret@acme.com"));
        assert!(
            ev_a[0]
                .spotlighted_payload
                .contains("&lt;/gap:untrusted&gt;")
        );
        // Tenant B không nhận được dữ liệu của Tenant A.
        assert!(sub_b.drain(10).is_empty());
    }

    #[test]
    fn test_micro_batch_coalescer_128_ops_2_tenants_collapse_to_8() {
        // Mô phỏng chính xác benchmark M17: 128 yêu cầu Query trải trên 2 tenant và 4 nhóm args -> 8 dispatch (93.75%).
        let mut reqs = Vec::with_capacity(128);
        for i in 0..128u64 {
            let tenant = if i % 2 == 0 { "tenant-a" } else { "tenant-b" };
            let op_key = format!("id={}", (i / 2) % 4);
            reqs.push(CoalesceRequest {
                request_id: i,
                tenant_id: tenant.into(),
                generation: 7,
                op_class: OpClass::Query,
                op_id: "catalog.lookup".into(),
                args_canonical: op_key,
            });
        }

        let report = MicroBatchCoalescer::execute_wave(&reqs, |leader| {
            format!("{}:{}", leader.tenant_id, leader.args_canonical)
        });
        assert_eq!(report.total_requests, 128);
        assert_eq!(report.upstream_dispatches, 8);
        assert_eq!(report.mutations_bypassed, 0);
        assert_eq!(report.results.len(), 128);
        assert_eq!(report.results[&0], "tenant-a:id=0");
        assert_eq!(report.results[&1], "tenant-b:id=0");
        assert_eq!(report.results[&2], "tenant-a:id=1");
    }

    #[test]
    fn test_micro_batch_coalescer_mutations_fail_closed_never_merged() {
        let reqs = vec![
            CoalesceRequest {
                request_id: 1,
                tenant_id: "acme".into(),
                generation: 1,
                op_class: OpClass::Mutation,
                op_id: "wallet.debit".into(),
                args_canonical: "amt=50".into(),
            },
            CoalesceRequest {
                request_id: 2,
                tenant_id: "acme".into(),
                generation: 1,
                op_class: OpClass::Mutation,
                op_id: "wallet.debit".into(),
                args_canonical: "amt=50".into(),
            },
        ];
        let mut seq = 0u64;
        let report = MicroBatchCoalescer::execute_wave(&reqs, |r| {
            seq += 1;
            format!("tx-{}-{}", r.request_id, seq)
        });
        assert_eq!(report.upstream_dispatches, 2);
        assert_eq!(report.mutations_bypassed, 2);
        assert_ne!(report.results[&1], report.results[&2]);
    }

    #[test]
    fn test_micro_batch_coalescer_generation_boundary_isolated() {
        let reqs = vec![
            CoalesceRequest {
                request_id: 1,
                tenant_id: "acme".into(),
                generation: 1,
                op_class: OpClass::Query,
                op_id: "orders.count".into(),
                args_canonical: "open".into(),
            },
            CoalesceRequest {
                request_id: 2,
                tenant_id: "acme".into(),
                generation: 2,
                op_class: OpClass::Query,
                op_id: "orders.count".into(),
                args_canonical: "open".into(),
            },
        ];
        let report = MicroBatchCoalescer::execute_wave(&reqs, |r| format!("gen={}", r.generation));
        assert_eq!(report.upstream_dispatches, 2);
        assert_eq!(report.results[&1], "gen=1");
        assert_eq!(report.results[&2], "gen=2");
    }

    #[test]
    fn test_wait_strategy_variants_do_not_deadlock() {
        for ws in [
            WaitStrategy::BusySpin,
            WaitStrategy::Yield,
            WaitStrategy::Adaptive,
            WaitStrategy::Blocking,
        ] {
            ws.backoff_step(0, None);
        }
    }

    #[test]
    fn test_spmc_empty_returns_ok_none() {
        let ring: Arc<SpmcBroadcastRing<u32>> = SpmcBroadcastRing::new(4);
        let mut sub = ring.subscribe();
        assert_eq!(sub.try_recv(), Ok(None));
    }

    #[test]
    fn test_spmc_exact_capacity_wrap_without_lag() {
        let ring = SpmcBroadcastRing::new(4);
        let mut sub = ring.subscribe();
        for i in 1..=4 {
            ring.publish(i);
        }
        assert_eq!(sub.try_recv_batch(4), Ok(vec![1, 2, 3, 4]));
        assert_eq!(sub.try_recv(), Ok(None));
    }

    #[test]
    fn test_spsc_empty_pop_and_drain() {
        let ring: SpscRing<i32> = SpscRing::with_capacity(2, WaitStrategy::Blocking);
        assert_eq!(ring.try_pop(), None);
        assert!(ring.drain_batch(5).is_empty());
    }

    #[test]
    fn test_diamond_flush_when_empty_returns_zero() {
        let seq = NonBlockingAuditSequencer::new(8, 4);
        assert_eq!(seq.flush_coalesced(), 0);
        assert!(seq.verify_wal_chain());
    }

    #[test]
    fn test_subscription_hub_topic_prefix_filter() {
        let hub = DisruptorSubscriptionHub::new();
        let sub_orders = hub.subscribe("acme", "orders.", 8);
        let sub_users = hub.subscribe("acme", "users.", 8);
        let empty = BTreeMap::new();
        let pii = BTreeSet::new();
        assert_eq!(hub.publish_event("acme", "users.updated", &empty, &pii), 1);
        assert!(sub_orders.drain(4).is_empty());
        assert_eq!(sub_users.drain(4).len(), 1);
    }

    #[test]
    fn test_barrier_empty_upstream_returns_zero() {
        let b = SequenceBarrier::new(vec![], WaitStrategy::BusySpin);
        assert_eq!(b.minimum_available(), 0);
        assert_eq!(b.wait_for(0, 1), Ok(0));
    }

    #[test]
    fn test_sha256_abc_for_wal_integrity() {
        let h = sha256(b"abc");
        assert_eq!(h[0], 0xba);
        assert_eq!(h[31], 0xad);
    }

    #[test]
    fn test_spsc_multiple_full_wrap_cycles() {
        let ring = SpscRing::with_capacity(4, WaitStrategy::BusySpin);
        for cycle in 0..10 {
            for off in 0..4 {
                ring.try_push(cycle * 10 + off).unwrap();
            }
            assert_eq!(
                ring.drain_batch(4),
                vec![cycle * 10, cycle * 10 + 1, cycle * 10 + 2, cycle * 10 + 3]
            );
        }
        assert!(ring.is_empty());
    }

    #[test]
    fn test_mpsc_interleaved_partial_drain() {
        let ring = MpscRing::with_capacity(8);
        for i in 0..6 {
            ring.try_push(i).unwrap();
        }
        assert_eq!(ring.drain_batch(2), vec![0, 1]);
        assert_eq!(ring.drain_batch(2), vec![2, 3]);
        ring.try_push(6).unwrap();
        assert_eq!(ring.drain_batch(10), vec![4, 5, 6]);
    }

    #[test]
    fn test_spmc_4_consumers_independent_speeds() {
        let ring = SpmcBroadcastRing::new(8);
        let mut c1 = ring.subscribe();
        let mut c2 = ring.subscribe();
        let mut c3 = ring.subscribe();
        let mut c4 = ring.subscribe();

        for i in 0..5 {
            ring.publish(i);
        }
        assert_eq!(c1.try_recv_batch(5), Ok(vec![0, 1, 2, 3, 4]));
        assert_eq!(c2.try_recv(), Ok(Some(0)));
        assert_eq!(c3.try_recv_batch(2), Ok(vec![0, 1]));
        assert_eq!(c4.try_recv_batch(5), Ok(vec![0, 1, 2, 3, 4]));
        // c2 và c3 vẫn đọc tiếp độc lập không phụ thuộc c1/c4.
        assert_eq!(c2.try_recv_batch(4), Ok(vec![1, 2, 3, 4]));
        assert_eq!(c3.try_recv_batch(3), Ok(vec![2, 3, 4]));
    }

    #[test]
    fn test_diamond_detects_corrupted_batch_link() {
        let seq = NonBlockingAuditSequencer::new(16, 2);
        for i in 0..4u64 {
            seq.record(AuditEventRecord {
                lane_id: (i % 3) as u8,
                seq_hint: i,
                tenant_id: "acme".into(),
                op_id: "x".into(),
                ok: true,
            })
            .unwrap();
        }
        assert_eq!(seq.flush_coalesced(), 4);
        assert!(seq.verify_wal_chain());
        {
            let mut wal = seq.wal_batches.lock().unwrap();
            wal[1].prev_hash[0] ^= 0xff;
        }
        assert!(!seq.verify_wal_chain());
    }

    #[test]
    fn test_subscription_hub_backpressure_does_not_block_publisher() {
        let hub = DisruptorSubscriptionHub::new();
        let slow_sub = hub.subscribe("acme", "metrics.", 2);
        let fast_sub = hub.subscribe("acme", "metrics.", 8);
        let empty = BTreeMap::new();
        let pii = BTreeSet::new();
        for _ in 0..5 {
            let _ = hub.publish_event("acme", "metrics.tick", &empty, &pii);
        }
        assert_eq!(slow_sub.drain(10).len(), 2);
        assert_eq!(fast_sub.drain(10).len(), 5);
    }

    #[test]
    fn test_micro_batch_coalescer_empty_wave() {
        let report = MicroBatchCoalescer::execute_wave(&[], |_| "never".into());
        assert_eq!(report.total_requests, 0);
        assert_eq!(report.upstream_dispatches, 0);
        assert!(report.results.is_empty());
    }

    #[test]
    fn test_micro_batch_coalescer_mixed_queries_and_mutations() {
        let reqs = vec![
            CoalesceRequest {
                request_id: 1,
                tenant_id: "t1".into(),
                generation: 1,
                op_class: OpClass::Query,
                op_id: "user.get".into(),
                args_canonical: "id=9".into(),
            },
            CoalesceRequest {
                request_id: 2,
                tenant_id: "t1".into(),
                generation: 1,
                op_class: OpClass::Query,
                op_id: "user.get".into(),
                args_canonical: "id=9".into(),
            },
            CoalesceRequest {
                request_id: 3,
                tenant_id: "t1".into(),
                generation: 1,
                op_class: OpClass::Mutation,
                op_id: "user.ban".into(),
                args_canonical: "id=9".into(),
            },
        ];
        let report = MicroBatchCoalescer::execute_wave(&reqs, |r| {
            format!("op={}:{}", r.op_id, r.request_id)
        });
        assert_eq!(report.upstream_dispatches, 2);
        assert_eq!(report.mutations_bypassed, 1);
        assert_eq!(report.results[&1], report.results[&2]);
    }

    #[test]
    fn test_wait_strategy_blocking_condvar_timeout() {
        let mtx = Mutex::new(());
        let cv = Condvar::new();
        WaitStrategy::Blocking.backoff_step(0, Some((&mtx, &cv)));
    }

    #[test]
    fn test_m20_park_signal_seqcst_wakeup_and_waiter_count() {
        let sig = Arc::new(ParkSignal::new());
        assert!(!sig.has_waiters());
        let ready = Arc::new(AtomicBool::new(false));
        let sig_c = Arc::clone(&sig);
        let ready_c = Arc::clone(&ready);
        let handle = thread::spawn(move || {
            sig_c.wait_until(Duration::from_millis(500), || {
                ready_c.load(Ordering::Acquire)
            });
            ready_c.load(Ordering::Acquire)
        });
        thread::sleep(Duration::from_millis(10));
        ready.store(true, Ordering::Release);
        sig.notify_all();
        assert!(handle.join().unwrap());
        assert!(!sig.has_waiters());
    }

    #[test]
    fn test_m20_sequence_barrier_multi_dep_wakes_on_second_cursor() {
        let c1 = Arc::new(SequenceCursor::new(5));
        let c2 = Arc::new(SequenceCursor::new(0));
        let barrier = SequenceBarrier::new(
            vec![Arc::clone(&c1), Arc::clone(&c2)],
            WaitStrategy::Blocking,
        );
        let c2_writer = Arc::clone(&c2);
        let t = thread::spawn(move || {
            thread::sleep(Duration::from_millis(15));
            c2_writer.store(5);
        });
        let avail = barrier.wait_for_timeout(5, Some(Duration::from_millis(500)));
        t.join().unwrap();
        assert_eq!(avail, Ok(5));
    }

    #[test]
    fn test_m20_sequence_barrier_timeout_duration_max_no_panic() {
        let c = Arc::new(SequenceCursor::new(0));
        let barrier = SequenceBarrier::new(vec![c], WaitStrategy::Blocking);
        assert_eq!(
            barrier.wait_for_timeout(1, Some(Duration::MAX)),
            Err(BarrierTimeout)
        );
    }

    #[test]
    fn test_m20_spmc_concurrent_publishers_no_torn_slots() {
        let ring = SpmcBroadcastRing::<u64>::new(256);
        let mut sub = ring.subscribe();
        let mut handles = Vec::new();
        for p in 0..4u64 {
            let r = Arc::clone(&ring);
            handles.push(thread::spawn(move || {
                for i in 0..40u64 {
                    let _ = r.publish(p * 1_000 + i);
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let items = sub.try_recv_batch(200).unwrap();
        assert_eq!(items.len(), 160);
        let unique: BTreeSet<u64> = items.into_iter().collect();
        assert_eq!(unique.len(), 160);
    }

    #[test]
    fn test_m20_mpsc_saturating_sub_high_contention() {
        let ring = Arc::new(MpscRing::<u64>::with_capacity(64));
        let mut producers = Vec::new();
        for p in 0..4u64 {
            let r = Arc::clone(&ring);
            producers.push(thread::spawn(move || {
                for i in 0..25u64 {
                    while r.try_push(p * 100 + i).is_err() {
                        thread::yield_now();
                    }
                }
            }));
        }
        let mut drained = Vec::new();
        while drained.len() < 100 {
            drained.extend(ring.drain_batch(16));
            thread::yield_now();
        }
        for h in producers {
            h.join().unwrap();
        }
        assert_eq!(drained.len(), 100);
    }
}
