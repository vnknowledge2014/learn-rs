#![forbid(unsafe_code)]

//! # Chương 115 — Xây Dựng OpenCode Rune Từ Đầu (`mini-rune-shell`)
//!
//! Mô hình kiến trúc clean-room chưng cất từ `anomalyco/opencode-rune`
//! (xây trên `anomalyco/rune`, phân biệt rõ với `Rune-kit/rune`) bằng
//! Rust 2024 thuần `std` theo mô hình Lõi Thuần Hàm / Vỏ Mệnh Lệnh:
//! - Bước 1: Kho trạng thái phản ứng không `unsafe` (`Slot<T>`, `StateSlots`, `Tracked<T>`, `Memo<T>`).
//! - Bước 2: `topo_sort_graph` (Kahn + `BTreeSet`) & Typestate `KernelBuilder<S, Unbuilt>` -> `Kernel<S>`
//!   với 4 pha (`Ingest`, `Derive`, `React`, `Persist`) bọc trong `Arc<Schedule<S>>`.
//! - Bước 3: Máy trạng thái `OverlayStack` (`Empty | Active`) & `OverlayDispatcher` sắp xếp Kahn
//!   trên 10 tầng hiển thị, 4 dải phím và 4 dải Escape.
//! - Bước 4: Bộ đếm đơn điệu `Seq`/`Attempt` chống phản hồi quá hạn & máy 4 trạng thái `PromptQueue`.
//! - Bước 5: Máy bền vững `WriteBehind<K, V>` với luật `Drop` không hồi sinh và lùi lũy thừa trần `64x`.
//! - Bước 6: DSL UI sinh `mini-rune-parts` 18 thành phần, `BudgetProfile`, và catamorphism `fold_outline`.
//! - Bước 7: Hợp đồng plugin `ContractSpec`, `CommandRegistry<S>` Monoid và `&dyn *Host` object-safe.
//! - Bước 8: Bộ mô phỏng headless `DriveRunner` trên đồng hồ ảo (`ui.state` / `ui.snapshot`).

use std::any::{Any, type_name};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

// ============================================================================
// BƯỚC 1: KHO TRẠNG THÁI PHẢN ỨNG KHÔNG UNSAFE (SLOT<T>, TRACKED<T>, MEMO<T>)
// ============================================================================

const UNASSIGNED_SLOT: usize = usize::MAX;
static NEXT_SLOT_INDEX: AtomicUsize = AtomicUsize::new(0);
static NEXT_CELL_ID: AtomicU32 = AtomicU32::new(1);

/// Lỗi khi truy cập hoặc mượn đồng thời các khe trong [`StateSlots`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotError {
    /// Khe chưa được đăng ký trong [`StateSlots`].
    MissingSlot {
        type_name: &'static str,
        index: usize,
    },
    /// Hai khe truyền vào [`StateSlots::get_two_mut`] trỏ cùng một chỉ số.
    DuplicateTwoMut { index: usize },
}

impl fmt::Display for SlotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingSlot { type_name, index } => {
                write!(
                    f,
                    "StateSlots: khe `{type_name}` (chỉ số {index}) chưa được đăng ký"
                )
            }
            Self::DuplicateTwoMut { index } => {
                write!(
                    f,
                    "StateSlots::get_two_mut được gọi với hai khe trùng chỉ số {index}"
                )
            }
        }
    }
}

impl Error for SlotError {}

/// Ô nhớ theo dõi phiên bản ghi mà không cần `unsafe` nhờ `Cell<u64>`.
#[derive(Debug)]
pub struct Tracked<T> {
    id: u32,
    version: Cell<u64>,
    value: T,
}

impl<T> Tracked<T> {
    /// Tạo một ô [`Tracked`] mới với định danh duy nhất và phiên bản khởi đầu `0`.
    pub fn new(value: T) -> Self {
        let id = NEXT_CELL_ID.fetch_add(1, Ordering::Relaxed);
        Self {
            id,
            version: Cell::new(0),
            value,
        }
    }

    /// Trả về mã định danh duy nhất của ô nhớ.
    pub fn id(cell: &Self) -> u32 {
        cell.id
    }

    /// Trả về bộ đếm phiên bản ghi hiện tại của ô nhớ.
    pub fn version(cell: &Self) -> u64 {
        cell.version.get()
    }

    /// Đánh dấu ô đã thay đổi dù chỉ đang giữ tham chiếu bất biến `&Self`.
    pub fn touch(cell: &Self) -> u64 {
        let next = cell.version.get().saturating_add(1);
        cell.version.set(next);
        next
    }

    /// Đọc tham chiếu giá trị mà không ghi nhận vào [`ReadTracker`].
    pub fn untracked(cell: &Self) -> &T {
        &cell.value
    }

    /// Đọc giá trị đồng thời ghi nhận cặp `(id, version)` vào [`ReadTracker`].
    pub fn read<'a>(&'a self, tracker: &mut ReadTracker) -> &'a T {
        tracker.record(self);
        &self.value
    }
}

impl<T> Deref for Tracked<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

impl<T> DerefMut for Tracked<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        let next = self.version.get().saturating_add(1);
        self.version.set(next);
        &mut self.value
    }
}

/// Tập các ô [`Tracked`] đã được một vùng phản ứng đọc qua kèm phiên bản tại thời điểm đọc.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadTracker {
    reads: BTreeMap<u32, u64>,
}

impl ReadTracker {
    /// Khởi tạo bộ theo dõi đọc rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ghi nhận một lần đọc ô [`Tracked`].
    pub fn record<T>(&mut self, cell: &Tracked<T>) {
        self.reads.insert(cell.id, cell.version.get());
    }

    /// Số lượng ô nhớ duy nhất đã được đọc.
    pub fn observed_count(&self) -> usize {
        self.reads.len()
    }

    /// Danh sách định danh các ô đã đọc theo thứ tự tăng dần tất định.
    pub fn cell_ids(&self) -> Vec<u32> {
        self.reads.keys().copied().collect()
    }

    /// Kiểm tra xem có ô nào đã đổi phiên bản kể từ lúc đọc trong [`StateSlots`] hay không.
    pub fn is_stale(&self, slots: &StateSlots) -> bool {
        slots.is_read_set_stale(self)
    }
}

/// Tay cầm định danh tĩnh chỉ tới một khe [`Tracked`] dày đặc trong [`StateSlots`].
///
/// Dùng `PhantomData<fn(T) -> T>` để bất biến theo `T` và luôn `Send + Sync`
/// ngay cả khi `T` là kiểu đơn luồng như `Rc<RefCell<_>>`.
pub struct Slot<T: 'static> {
    index: AtomicUsize,
    _marker: PhantomData<fn(T) -> T>,
}

impl<T: 'static> Slot<T> {
    /// Khai báo một tay cầm `static` mới chưa gán chỉ số.
    pub const fn new() -> Self {
        Self {
            index: AtomicUsize::new(UNASSIGNED_SLOT),
            _marker: PhantomData,
        }
    }

    /// Trả về chỉ số khe dày đặc, tự cấp phát nguyên tử một lần khi dùng lần đầu.
    pub fn index(&self) -> usize {
        let idx = self.index.load(Ordering::Relaxed);
        if idx != UNASSIGNED_SLOT {
            return idx;
        }
        self.assign()
    }

    /// Trả về `Some(index)` nếu khe đã được cấp chỉ số, ngược lại `None`.
    pub fn assigned_index(&self) -> Option<usize> {
        let idx = self.index.load(Ordering::Relaxed);
        (idx != UNASSIGNED_SLOT).then_some(idx)
    }

    #[cold]
    fn assign(&self) -> usize {
        let candidate = NEXT_SLOT_INDEX.fetch_add(1, Ordering::Relaxed);
        match self.index.compare_exchange(
            UNASSIGNED_SLOT,
            candidate,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => candidate,
            Err(existing) => existing,
        }
    }
}

impl<T: 'static> Default for Slot<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: 'static> fmt::Debug for Slot<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Slot")
            .field("type", &type_name::<T>())
            .field("index", &self.assigned_index())
            .finish()
    }
}

struct SlotEntry {
    cell: Box<dyn Any>,
    cell_id: u32,
    version_fn: fn(&dyn Any) -> u64,
}

impl SlotEntry {
    fn from_value<T: 'static>(value: T) -> Self {
        let tracked = Tracked::new(value);
        let cell_id = Tracked::id(&tracked);
        Self {
            cell: Box::new(tracked),
            cell_id,
            version_fn: |any| any.downcast_ref::<Tracked<T>>().map_or(0, Tracked::version),
        }
    }

    fn current_version(&self) -> u64 {
        (self.version_fn)(&*self.cell)
    }
}

fn downcast_tracked<T: 'static>(entry: &SlotEntry) -> &Tracked<T> {
    entry
        .cell
        .downcast_ref::<Tracked<T>>()
        .expect("chỉ số Slot<T> luôn ánh xạ đúng kiểu Tracked<T>")
}

fn downcast_tracked_mut<T: 'static>(entry: &mut SlotEntry) -> &mut Tracked<T> {
    entry
        .cell
        .downcast_mut::<Tracked<T>>()
        .expect("chỉ số Slot<T> luôn ánh xạ đúng kiểu Tracked<T>")
}

/// Kho lưu trữ trạng thái đa kiểu theo từng cửa sổ, định chỉ số trực tiếp qua [`Slot`].
pub struct StateSlots {
    entries: Vec<Option<SlotEntry>>,
    count: usize,
    /// Theo dõi sự xuất hiện của khe mới để `try_get_tracked` trên khe vắng mặt vẫn nhận invalidation.
    presence: Tracked<()>,
}

impl Default for StateSlots {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for StateSlots {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StateSlots")
            .field("count", &self.count)
            .field("capacity", &self.entries.len())
            .field("presence_version", &Tracked::version(&self.presence))
            .finish()
    }
}

impl StateSlots {
    /// Tạo kho trạng thái rỗng.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            count: 0,
            presence: Tracked::new(()),
        }
    }

    /// Chèn hoặc thay thế giá trị trong khe `slot`.
    ///
    /// Nếu khe đã tồn tại, giá trị được ghi đè tại chỗ (giữ nguyên `cell_id` và tăng `version`).
    /// Nếu khe còn trống, cấp phát [`Tracked`] mới và kích hoạt [`Self::presence`].
    pub fn insert<T: 'static>(&mut self, slot: &'static Slot<T>, value: T) {
        let idx = slot.index();
        if idx >= self.entries.len() {
            self.entries.resize_with(idx + 1, || None);
        }
        if let Some(existing) = self.entries[idx].as_mut() {
            **downcast_tracked_mut::<T>(existing) = value;
        } else {
            self.entries[idx] = Some(SlotEntry::from_value(value));
            self.count += 1;
            Tracked::touch(&self.presence);
        }
    }

    /// Trả về tham chiếu bất biến tới khe đã đăng ký, hoặc lỗi [`SlotError::MissingSlot`].
    pub fn get_checked<T: 'static>(&self, slot: &'static Slot<T>) -> Result<&T, SlotError> {
        let idx = slot.index();
        match self.entries.get(idx).and_then(Option::as_ref) {
            Some(entry) => Ok(downcast_tracked::<T>(entry)),
            None => Err(SlotError::MissingSlot {
                type_name: type_name::<T>(),
                index: idx,
            }),
        }
    }

    /// Trả về tham chiếu bất biến tới khe và ghi nhận đọc vào [`ReadTracker`].
    pub fn get_tracked<T: 'static>(
        &self,
        slot: &'static Slot<T>,
        tracker: &mut ReadTracker,
    ) -> Result<&T, SlotError> {
        let idx = slot.index();
        match self.entries.get(idx).and_then(Option::as_ref) {
            Some(entry) => Ok(downcast_tracked::<T>(entry).read(tracker)),
            None => Err(SlotError::MissingSlot {
                type_name: type_name::<T>(),
                index: idx,
            }),
        }
    }

    /// Trả về tham chiếu khả biến tới khe và tăng bộ đếm phiên bản.
    pub fn get_mut_checked<T: 'static>(
        &mut self,
        slot: &'static Slot<T>,
    ) -> Result<&mut T, SlotError> {
        let idx = slot.index();
        match self.entries.get_mut(idx).and_then(Option::as_mut) {
            Some(entry) => Ok(&mut **downcast_tracked_mut::<T>(entry)),
            None => Err(SlotError::MissingSlot {
                type_name: type_name::<T>(),
                index: idx,
            }),
        }
    }

    /// Đọc nhanh khe đã đăng ký (panic nếu thiếu khe).
    pub fn get<T: 'static>(&self, slot: &'static Slot<T>) -> &T {
        self.get_checked(slot).unwrap_or_else(|e| panic!("{e}"))
    }

    /// Mượn khả biến khe đã đăng ký (panic nếu thiếu khe).
    pub fn get_mut<T: 'static>(&mut self, slot: &'static Slot<T>) -> &mut T {
        self.get_mut_checked(slot).unwrap_or_else(|e| panic!("{e}"))
    }

    /// Thử đọc khe; trả `None` nếu khe chưa tồn tại.
    pub fn try_get<T: 'static>(&self, slot: &'static Slot<T>) -> Option<&T> {
        let idx = slot.index();
        self.entries
            .get(idx)
            .and_then(Option::as_ref)
            .map(|e| &**downcast_tracked::<T>(e))
    }

    /// Thử đọc khe kèm theo dõi phản ứng: nếu vắng mặt sẽ đăng ký theo dõi `presence`.
    pub fn try_get_tracked<T: 'static>(
        &self,
        slot: &'static Slot<T>,
        tracker: &mut ReadTracker,
    ) -> Option<&T> {
        let idx = slot.index();
        match self.entries.get(idx).and_then(Option::as_ref) {
            Some(entry) => Some(downcast_tracked::<T>(entry).read(tracker)),
            None => {
                let _ = self.presence.read(tracker);
                None
            }
        }
    }

    /// Thử mượn khả biến khe nếu đã tồn tại.
    pub fn try_get_mut<T: 'static>(&mut self, slot: &'static Slot<T>) -> Option<&mut T> {
        let idx = slot.index();
        self.entries
            .get_mut(idx)
            .and_then(Option::as_mut)
            .map(|e| &mut **downcast_tracked_mut::<T>(e))
    }

    /// Trả về tham chiếu khả biến tới khe, tự khởi tạo `T::default()` nếu chưa tồn tại.
    pub fn get_or_default<T: Default + 'static>(&mut self, slot: &'static Slot<T>) -> &mut T {
        let idx = slot.index();
        if idx >= self.entries.len() {
            self.entries.resize_with(idx + 1, || None);
        }
        if self.entries[idx].is_none() {
            self.entries[idx] = Some(SlotEntry::from_value(T::default()));
            self.count += 1;
            Tracked::touch(&self.presence);
        }
        let entry = self.entries[idx]
            .as_mut()
            .expect("khe vừa được cấp phát ở trên");
        downcast_tracked_mut::<T>(entry)
    }

    /// Đọc khe không kích hoạt theo dõi phản ứng.
    pub fn untracked<T: 'static>(&self, slot: &'static Slot<T>) -> Option<&T> {
        let idx = slot.index();
        self.entries
            .get(idx)
            .and_then(Option::as_ref)
            .map(|entry| Tracked::untracked(downcast_tracked::<T>(entry)))
    }

    /// Tăng phiên bản của khe mà không cần `&mut self`.
    pub fn touch<T: 'static>(&self, slot: &'static Slot<T>) -> Option<u64> {
        let idx = slot.index();
        self.entries
            .get(idx)
            .and_then(Option::as_ref)
            .map(|entry| Tracked::touch(downcast_tracked::<T>(entry)))
    }

    /// Trả về phiên bản hiện tại của khe nếu có.
    pub fn version<T: 'static>(&self, slot: &'static Slot<T>) -> Option<u64> {
        let idx = slot.index();
        self.entries
            .get(idx)
            .and_then(Option::as_ref)
            .map(SlotEntry::current_version)
    }

    /// Trả về mã định danh `cell_id` của khe nếu đã tồn tại.
    pub fn cell_id<T: 'static>(&self, slot: &'static Slot<T>) -> Option<u32> {
        let idx = slot.index();
        self.entries
            .get(idx)
            .and_then(Option::as_ref)
            .map(|entry| entry.cell_id)
    }

    /// Phiên bản của ô `presence` dùng cho các khe khởi tạo trễ.
    pub fn presence_version(&self) -> u64 {
        Tracked::version(&self.presence)
    }

    /// Mã `cell_id` của ô `presence`.
    pub fn presence_id(&self) -> u32 {
        Tracked::id(&self.presence)
    }

    /// Kiểm tra xem tập [`ReadTracker`] có bị lỗi thời trước trạng thái hiện tại không.
    pub fn is_read_set_stale(&self, tracker: &ReadTracker) -> bool {
        let pres_id = Tracked::id(&self.presence);
        for (&cid, &recorded_ver) in &tracker.reads {
            if cid == pres_id {
                if Tracked::version(&self.presence) != recorded_ver {
                    return true;
                }
                continue;
            }
            if let Some(entry) = self
                .entries
                .iter()
                .flatten()
                .find(|entry| entry.cell_id == cid)
            {
                if entry.current_version() != recorded_ver {
                    return true;
                }
            } else {
                return true;
            }
        }
        false
    }

    /// Mượn khả biến đồng thời hai khe phân biệt bằng `split_at_mut`, hoàn toàn không `unsafe`.
    pub fn get_two_mut<A: 'static, B: 'static>(
        &mut self,
        a: &'static Slot<A>,
        b: &'static Slot<B>,
    ) -> Result<(&mut A, &mut B), SlotError> {
        let ia = a.index();
        let ib = b.index();
        if ia == ib {
            return Err(SlotError::DuplicateTwoMut { index: ia });
        }
        if ia < ib {
            if ib >= self.entries.len() {
                return Err(SlotError::MissingSlot {
                    type_name: type_name::<B>(),
                    index: ib,
                });
            }
            let (left, right) = self.entries.split_at_mut(ib);
            let ra = left
                .get_mut(ia)
                .and_then(Option::as_mut)
                .map(|e| &mut **downcast_tracked_mut::<A>(e))
                .ok_or(SlotError::MissingSlot {
                    type_name: type_name::<A>(),
                    index: ia,
                })?;
            let rb = right[0]
                .as_mut()
                .map(|e| &mut **downcast_tracked_mut::<B>(e))
                .ok_or(SlotError::MissingSlot {
                    type_name: type_name::<B>(),
                    index: ib,
                })?;
            Ok((ra, rb))
        } else {
            if ia >= self.entries.len() {
                return Err(SlotError::MissingSlot {
                    type_name: type_name::<A>(),
                    index: ia,
                });
            }
            let (left, right) = self.entries.split_at_mut(ia);
            let rb = left
                .get_mut(ib)
                .and_then(Option::as_mut)
                .map(|e| &mut **downcast_tracked_mut::<B>(e))
                .ok_or(SlotError::MissingSlot {
                    type_name: type_name::<B>(),
                    index: ib,
                })?;
            let ra = right[0]
                .as_mut()
                .map(|e| &mut **downcast_tracked_mut::<A>(e))
                .ok_or(SlotError::MissingSlot {
                    type_name: type_name::<A>(),
                    index: ia,
                })?;
            Ok((ra, rb))
        }
    }

    /// Số khe đã khởi tạo trong kho.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Trả về `true` nếu chưa có khe nào được chèn.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Bộ nhớ đệm suy diễn gắn khóa `transcript_version: u64`, tránh tính lại thừa giữa các khung hình.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memo<T> {
    cached_version: Option<u64>,
    value: Option<T>,
    computations: u64,
    hits: u64,
}

impl<T> Default for Memo<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Memo<T> {
    /// Tạo `Memo` rỗng chưa có bản chiếu nào được lưu.
    pub const fn new() -> Self {
        Self {
            cached_version: None,
            value: None,
            computations: 0,
            hits: 0,
        }
    }

    /// Trả về bản chiếu đã đệm nếu `transcript_version` chưa đổi, hoặc chạy `compute` đúng một lần.
    pub fn get_or_compute(&mut self, transcript_version: u64, compute: impl FnOnce() -> T) -> &T {
        if self.cached_version == Some(transcript_version) && self.value.is_some() {
            self.hits += 1;
        } else {
            self.value = Some(compute());
            self.cached_version = Some(transcript_version);
            self.computations += 1;
        }
        self.value
            .as_ref()
            .expect("giá trị Memo luôn tồn tại ngay sau nhánh tính toán")
    }

    /// Xóa bộ nhớ đệm hiện tại để ép tính lại ở lần truy vấn kế tiếp.
    pub fn invalidate(&mut self) {
        self.cached_version = None;
        self.value = None;
    }

    /// Phiên bản `transcript_version` đang được lưu đệm.
    pub const fn cached_version(&self) -> Option<u64> {
        self.cached_version
    }

    /// Tổng số lần `compute` đã thực sự chạy.
    pub const fn computations(&self) -> u64 {
        self.computations
    }

    /// Số lần trúng đệm (cache hit) không cần chạy `compute`.
    pub const fn hits(&self) -> u64 {
        self.hits
    }
}

// ============================================================================
// BƯỚC 2: TOPO_SORT_GRAPH & TYPESTATE KERNELBUILDER<UNBUILT> -> KERNEL<S>
// ============================================================================

/// Một nút đầu vào cho bộ sắp xếp tô-pô [`topo_sort_graph`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopoNode {
    pub id: &'static str,
    pub group_rank: usize,
    pub tie_priority: usize,
    pub after: Vec<&'static str>,
}

/// Lỗi phát sinh khi kiểm chứng đồ thị phụ thuộc lúc dựng lịch trình hoặc bộ điều phối lớp phủ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TopoError {
    /// Trùng tên nút trong cùng đồ thị.
    DuplicateNode(&'static str),
    /// Nút tự phụ thuộc chính mình.
    SelfDependency(&'static str),
    /// Cạnh `.after(...)` trỏ tới nút chưa đăng ký.
    MissingDependency {
        node: &'static str,
        dep: &'static str,
    },
    /// Cạnh `.after(...)` trỏ ngược sang pha hoặc tầng sau.
    BackwardDependency {
        node: &'static str,
        node_rank: usize,
        dep: &'static str,
        dep_rank: usize,
    },
    /// Phát hiện chu trình phụ thuộc trong cùng một nhóm `rank`.
    Cycle {
        rank: usize,
        nodes: Vec<&'static str>,
    },
}

impl fmt::Display for TopoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateNode(id) => write!(f, "trùng định danh nút '{id}'"),
            Self::SelfDependency(id) => write!(f, "chu trình tự phụ thuộc tại nút '{id}'"),
            Self::MissingDependency { node, dep } => {
                write!(f, "nút '{node}' phụ thuộc vào nút thiếu '{dep}'")
            }
            Self::BackwardDependency {
                node,
                node_rank,
                dep,
                dep_rank,
            } => write!(
                f,
                "nút '{node}' (nhóm {node_rank}) không thể chạy sau '{dep}' ở nhóm sau ({dep_rank})"
            ),
            Self::Cycle { rank, nodes } => {
                write!(
                    f,
                    "phát hiện chu trình ở nhóm {rank} liên quan tới: {}",
                    nodes.join(", ")
                )
            }
        }
    }
}

impl Error for TopoError {}

/// Sắp xếp tô-pô Kahn tất định dùng [`BTreeSet`] (phá hòa theo `(tie_priority, id)`).
///
/// Độc lập hoàn toàn với thứ tự đăng ký đầu vào; từ chối trùng tên, tự phụ thuộc,
/// phụ thuộc thiếu, cạnh đi ngược nhóm và mọi chu trình ngay tại thời điểm build.
pub fn topo_sort_graph(
    nodes: &[TopoNode],
    num_groups: usize,
) -> Result<Vec<Vec<&'static str>>, TopoError> {
    let n = nodes.len();
    let mut by_id: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (idx, node) in nodes.iter().enumerate() {
        if by_id.insert(node.id, idx).is_some() {
            return Err(TopoError::DuplicateNode(node.id));
        }
    }

    let mut in_degree = vec![0usize; n];
    let mut outgoing: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (idx, node) in nodes.iter().enumerate() {
        let mut seen_deps: BTreeSet<&'static str> = BTreeSet::new();
        for &dep in &node.after {
            if dep == node.id {
                return Err(TopoError::SelfDependency(node.id));
            }
            let Some(&dep_idx) = by_id.get(dep) else {
                return Err(TopoError::MissingDependency { node: node.id, dep });
            };
            let dep_rank = nodes[dep_idx].group_rank;
            if dep_rank > node.group_rank {
                return Err(TopoError::BackwardDependency {
                    node: node.id,
                    node_rank: node.group_rank,
                    dep,
                    dep_rank,
                });
            }
            if dep_rank == node.group_rank && seen_deps.insert(dep) {
                outgoing[dep_idx].push(idx);
                in_degree[idx] += 1;
            }
        }
    }

    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); num_groups];
    for (idx, node) in nodes.iter().enumerate() {
        if node.group_rank < num_groups {
            buckets[node.group_rank].push(idx);
        }
    }

    let mut out = vec![Vec::new(); num_groups];
    for (rank, bucket) in buckets.iter().enumerate() {
        let mut ready: BTreeSet<(usize, &'static str)> = BTreeSet::new();
        for &idx in bucket {
            if in_degree[idx] == 0 {
                ready.insert((nodes[idx].tie_priority, nodes[idx].id));
            }
        }
        let mut emitted = 0usize;
        while let Some((_, id)) = ready.pop_first() {
            let idx = by_id[id];
            out[rank].push(id);
            emitted += 1;
            for &next_idx in &outgoing[idx] {
                in_degree[next_idx] -= 1;
                if in_degree[next_idx] == 0 {
                    ready.insert((nodes[next_idx].tie_priority, nodes[next_idx].id));
                }
            }
        }
        if emitted < bucket.len() {
            let mut stuck: Vec<&'static str> = bucket
                .iter()
                .copied()
                .filter(|&idx| in_degree[idx] > 0)
                .map(|idx| nodes[idx].id)
                .collect();
            stuck.sort_unstable();
            return Err(TopoError::Cycle { rank, nodes: stuck });
        }
    }

    Ok(out)
}

/// Bốn pha thực thi cố định trong mỗi nhịp (tick) của hạt nhân OpenCode Rune.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Phase {
    /// Nạp sự kiện ngoài, kết quả worker và bộ đếm giờ vào trạng thái.
    Ingest = 0,
    /// Suy diễn danh sách, chỉ mục và hình chiếu từ trạng thái mới nạp.
    Derive = 1,
    /// Phản ứng giao diện, chuyển tiêu điểm và hiệu ứng phụ.
    React = 2,
    /// Xả bộ nhớ đệm bẩn và cấu hình xuống tầng bền vững.
    Persist = 3,
}

impl Phase {
    /// Tất cả 4 pha theo đúng thứ tự thực thi.
    pub const ALL: [Phase; 4] = [Phase::Ingest, Phase::Derive, Phase::React, Phase::Persist];

    /// Chỉ số mảng `0..4`.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Tên ngắn phục vụ chẩn đoán và nhật ký.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ingest => "Ingest",
            Self::Derive => "Derive",
            Self::React => "React",
            Self::Persist => "Persist",
        }
    }
}

/// Một công đoạn có tên nằm trong một [`Phase`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stage {
    pub phase: Phase,
    pub name: &'static str,
}

impl Stage {
    /// Tạo mô tả công đoạn thuộc `phase`.
    pub const fn new(phase: Phase, name: &'static str) -> Self {
        Self { phase, name }
    }
}

/// Con trỏ hàm hệ thống chạy theo từng tick: trả `true` nếu có thay đổi trạng thái.
pub type SystemFn<S> = fn(&mut S, u64) -> bool;
/// Hook khởi tạo cửa sổ chạy một lần.
pub type SetupFn<S> = fn(&mut S);
/// Hook thu hồi bộ nhớ khi cửa sổ nhàn rỗi, nhận vị từ giữ phiên.
pub type RestFn<S> = fn(&mut S, &dyn Fn(&str) -> bool);
/// Hook thay đổi khả năng hiển thị (`shown == true` khi hiện).
pub type VisibilityFn<S> = fn(&mut S, bool);
/// Hook đóng cửa sổ.
pub type CloseFn<S> = fn(&mut S);

/// Khai báo một hệ thống gắn với [`Stage`], tên duy nhất và danh sách cạnh `.after(...)`.
pub struct System<S> {
    pub stage: Stage,
    pub name: &'static str,
    pub after: Vec<&'static str>,
    pub run: SystemFn<S>,
    pub per_server: Option<SystemFn<S>>,
}

impl<S> Clone for System<S> {
    fn clone(&self) -> Self {
        Self {
            stage: self.stage,
            name: self.name,
            after: self.after.clone(),
            run: self.run,
            per_server: self.per_server,
        }
    }
}

impl<S> System<S> {
    /// Khởi tạo một [`System`] mới trên `stage`.
    pub fn new(stage: Stage, name: &'static str, run: SystemFn<S>) -> Self {
        Self {
            stage,
            name,
            after: Vec::new(),
            run,
            per_server: None,
        }
    }

    /// Khai báo hệ thống này phải chạy sau `dep`.
    pub fn after(mut self, dep: &'static str) -> Self {
        self.after.push(dep);
        self
    }

    /// Khai báo hệ thống này phải chạy sau toàn bộ `deps`.
    pub fn after_all(mut self, deps: &[&'static str]) -> Self {
        self.after.extend_from_slice(deps);
        self
    }

    /// Đánh dấu callback nền chạy theo từng máy chủ trong đúng thứ tự toàn cục đã giải.
    pub fn per_server(mut self, bg_run: SystemFn<S>) -> Self {
        self.per_server = Some(bg_run);
        self
    }
}

/// Tay cầm tạm thời để nối chuỗi `.after(...)` ngay sau `builder.schedule(...)`.
pub struct Scheduled<'a, S> {
    system: &'a mut System<S>,
}

impl<S> Scheduled<'_, S> {
    /// Ràng buộc hệ thống vừa đăng ký chạy sau `dep`.
    pub fn after(self, dep: &'static str) -> Self {
        self.system.after.push(dep);
        self
    }

    /// Ràng buộc hệ thống vừa đăng ký chạy sau toàn bộ `deps`.
    pub fn after_all(self, deps: &[&'static str]) -> Self {
        self.system.after.extend_from_slice(deps);
        self
    }

    /// Gắn callback nền `per_server` theo thứ tự lịch đã kiểm chứng.
    pub fn per_server(self, bg_run: SystemFn<S>) -> Self {
        self.system.per_server = Some(bg_run);
        self
    }
}

/// Một mục hệ thống đã giải thứ tự trong [`Schedule`].
pub struct SystemEntry<S> {
    pub stage: &'static str,
    pub name: &'static str,
    pub run: SystemFn<S>,
}

impl<S> Clone for SystemEntry<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for SystemEntry<S> {}

/// Bản lịch trình bất biến đã được kiểm chứng xong bởi [`KernelBuilder`].
pub struct Schedule<S> {
    pub phases: [Vec<SystemEntry<S>>; 4],
    pub per_server: Vec<SystemEntry<S>>,
    pub setup: Vec<(&'static str, SetupFn<S>)>,
    pub rest: Vec<(&'static str, RestFn<S>)>,
    pub visibility: Vec<(&'static str, VisibilityFn<S>)>,
    pub close: Vec<(&'static str, CloseFn<S>)>,
}

impl<S> Default for Schedule<S> {
    fn default() -> Self {
        Self {
            phases: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            per_server: Vec::new(),
            setup: Vec::new(),
            rest: Vec::new(),
            visibility: Vec::new(),
            close: Vec::new(),
        }
    }
}

/// Bộ điều phối vòng đời bọc `Option<Arc<Schedule<S>>>` cho phép `clone()` chi phí O(1).
///
/// Nhờ nhân bản `Arc` trước khi gọi `run_all(&mut app, now_ms)`, vỏ máy chủ có thể nhúng
/// ngay bộ lịch bên trong `S` mà không vướng lỗi tách mượn (split-borrow) `&mut S`.
pub struct LifecycleScheduler<S> {
    inner: Option<Arc<Schedule<S>>>,
}

impl<S> Clone for LifecycleScheduler<S> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<S> Default for LifecycleScheduler<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> fmt::Debug for LifecycleScheduler<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let counts = self.inner.as_deref().map_or([0, 0, 0, 0], |s| {
            [
                s.phases[0].len(),
                s.phases[1].len(),
                s.phases[2].len(),
                s.phases[3].len(),
            ]
        });
        f.debug_struct("LifecycleScheduler")
            .field("phase_counts", &counts)
            .finish()
    }
}

impl<S> LifecycleScheduler<S> {
    /// Tạo bộ điều phối trống.
    pub const fn new() -> Self {
        Self { inner: None }
    }

    /// Tạo bộ điều phối từ một `Arc<Schedule<S>>` đã giải.
    pub fn from_arc(schedule: Arc<Schedule<S>>) -> Self {
        Self {
            inner: Some(schedule),
        }
    }

    /// Truy cập trực tiếp `Arc<Schedule<S>>` bên trong nếu đã dựng xong.
    pub fn schedule_arc(&self) -> Option<Arc<Schedule<S>>> {
        self.inner.clone()
    }

    /// Chạy tất cả hệ thống trong `phase`, trả `true` nếu có ít nhất một hệ thống đổi trạng thái.
    pub fn run_phase(&self, phase: Phase, state: &mut S, now_ms: u64) -> bool {
        let Some(sched) = self.inner.as_deref() else {
            return false;
        };
        let mut changed = false;
        for sys in &sched.phases[phase.index()] {
            if (sys.run)(state, now_ms) {
                changed = true;
            }
        }
        changed
    }

    /// Chạy tuần tự cả 4 pha: `Ingest -> Derive -> React -> Persist`.
    pub fn run_all(&self, state: &mut S, now_ms: u64) -> bool {
        let mut changed = false;
        for phase in Phase::ALL {
            changed |= self.run_phase(phase, state, now_ms);
        }
        changed
    }

    /// Chạy các hệ thống nền `per_server` theo đúng thứ tự toàn cục.
    pub fn run_per_server(&self, state: &mut S, now_ms: u64) -> bool {
        let Some(sched) = self.inner.as_deref() else {
            return false;
        };
        let mut changed = false;
        for sys in &sched.per_server {
            if (sys.run)(state, now_ms) {
                changed = true;
            }
        }
        changed
    }

    /// Chạy các hook `setup`.
    pub fn run_setup(&self, state: &mut S) {
        let Some(sched) = self.inner.as_deref() else {
            return;
        };
        for (_, hook) in &sched.setup {
            hook(state);
        }
    }

    /// Chạy các hook `rest` khi cửa sổ rảnh.
    pub fn run_rest(&self, state: &mut S, keep_session: &dyn Fn(&str) -> bool) {
        let Some(sched) = self.inner.as_deref() else {
            return;
        };
        for (_, hook) in &sched.rest {
            hook(state, keep_session);
        }
    }

    /// Chạy các hook `visibility`.
    pub fn run_visibility(&self, state: &mut S, shown: bool) {
        let Some(sched) = self.inner.as_deref() else {
            return;
        };
        for (_, hook) in &sched.visibility {
            hook(state, shown);
        }
    }

    /// Chạy các hook `close`.
    pub fn run_close(&self, state: &mut S) {
        let Some(sched) = self.inner.as_deref() else {
            return;
        };
        for (_, hook) in &sched.close {
            hook(state);
        }
    }

    /// Tên các hệ thống thuộc `phase` theo thứ tự thực thi đã giải.
    pub fn system_names(&self, phase: Phase) -> Vec<&'static str> {
        self.inner.as_deref().map_or_else(Vec::new, |s| {
            s.phases[phase.index()].iter().map(|e| e.name).collect()
        })
    }

    /// Các cặp `(stage, system_name)` đã giải trong `phase`.
    pub fn resolved_systems(&self, phase: Phase) -> Vec<(&'static str, &'static str)> {
        self.inner.as_deref().map_or_else(Vec::new, |s| {
            s.phases[phase.index()]
                .iter()
                .map(|e| (e.stage, e.name))
                .collect()
        })
    }

    /// Tên các hệ thống `per_server` theo thứ tự thực thi.
    pub fn per_server_names(&self) -> Vec<&'static str> {
        self.inner
            .as_deref()
            .map_or_else(Vec::new, |s| s.per_server.iter().map(|e| e.name).collect())
    }

    /// Tổng số hệ thống tick đã đăng ký trên 4 pha.
    pub fn system_count(&self) -> usize {
        self.inner
            .as_deref()
            .map_or(0, |s| s.phases.iter().map(Vec::len).sum())
    }
}

/// Lỗi có thể xảy ra khi dựng [`Kernel<S>`] từ [`KernelBuilder<S, Unbuilt>`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KernelBuildError {
    /// Một `Stage` bị khai báo trùng tên.
    DuplicateStage(&'static str),
    /// Một hệ thống nhắm tới công đoạn chưa được khai báo.
    UndeclaredStage {
        system: &'static str,
        stage: &'static str,
        phase: Phase,
    },
    /// Lỗi sắp xếp tô-pô ở lịch trình hệ thống.
    Topo(TopoError),
    /// Lỗi sắp xếp tô-pô ở bộ điều phối lớp phủ.
    Overlay(OverlayResolveError),
}

impl fmt::Display for KernelBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateStage(s) => write!(f, "KernelBuilder: trùng tên công đoạn '{s}'"),
            Self::UndeclaredStage {
                system,
                stage,
                phase,
            } => write!(
                f,
                "KernelBuilder: hệ thống '{system}' trỏ công đoạn chưa khai báo '{stage}' ở pha {phase:?}"
            ),
            Self::Topo(e) => write!(f, "KernelBuilder (lịch trình): {e}"),
            Self::Overlay(e) => write!(f, "KernelBuilder (lớp phủ): {e}"),
        }
    }
}

impl Error for KernelBuildError {}

impl From<TopoError> for KernelBuildError {
    fn from(value: TopoError) -> Self {
        Self::Topo(value)
    }
}

impl From<OverlayResolveError> for KernelBuildError {
    fn from(value: OverlayResolveError) -> Self {
        Self::Overlay(value)
    }
}

/// Nhãn kiểu trạng thái (Typestate) cho trình dựng chưa biên dịch lịch trình.
#[derive(Debug)]
pub struct Unbuilt;

/// Hợp đồng tính năng tự trị đăng ký khe, hệ thống, lớp phủ và lệnh vào [`KernelBuilder`].
pub trait Feature<S> {
    /// Định danh duy nhất của tính năng để chống đăng ký lặp.
    fn id(&self) -> &'static str;

    /// Đăng ký toàn bộ thành phần của tính năng vào builder.
    fn register(&self, builder: &mut KernelBuilder<S, Unbuilt>);
}

/// Hạt nhân shell hợp nhất bốn cơ chế tách rời: `StateSlots`, `OverlayStack`/`OverlayDispatcher`,
/// `LifecycleScheduler` (`Arc<Schedule<S>>`) và `CommandRegistry<S>`.
pub struct Kernel<S> {
    pub slots: StateSlots,
    pub overlays: OverlayStack,
    pub overlay_dispatcher: OverlayDispatcher<S>,
    pub scheduler: LifecycleScheduler<S>,
    pub commands: CommandRegistry<S>,
    features: Vec<&'static str>,
}

impl<S> fmt::Debug for Kernel<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Kernel")
            .field("features", &self.features)
            .field("slots", &self.slots)
            .field("overlays", &self.overlays)
            .field("scheduler", &self.scheduler)
            .field("commands_len", &self.commands.len())
            .finish()
    }
}

impl<S> Kernel<S> {
    /// Khởi tạo trình dựng [`KernelBuilder<S, Unbuilt>`].
    pub fn builder() -> KernelBuilder<S, Unbuilt> {
        KernelBuilder::new()
    }

    /// Danh sách định danh các tính năng đã đăng ký theo thứ tự nạp.
    pub fn features(&self) -> &[&'static str] {
        &self.features
    }

    /// Kiểm tra một tính năng đã được đăng ký chưa.
    pub fn has_feature(&self, id: &str) -> bool {
        self.features.contains(&id)
    }

    /// Đưa sự kiện vào [`OverlayStack`] và trả danh sách hiệu ứng cho vỏ thực thi.
    pub fn step_overlay(&mut self, event: OverlayEvent) -> Vec<OverlayEffect> {
        self.overlays.step(event)
    }

    /// Sao chép O(1) bộ điều phối vòng đời (`Arc<Schedule<S>>`) để tránh xung đột mượn `&mut S`.
    pub fn scheduler(&self) -> LifecycleScheduler<S> {
        self.scheduler.clone()
    }
}

/// Trình dựng Typestate: chỉ ở trạng thái `Unbuilt` mới có thể gọi `.build()`.
pub struct KernelBuilder<S, State = Unbuilt> {
    slots: StateSlots,
    overlays: OverlayStack,
    overlay_dispatcher: OverlayDispatcher<S>,
    commands: CommandRegistry<S>,
    features: Vec<&'static str>,
    stages: [Vec<&'static str>; 4],
    systems: Vec<System<S>>,
    setup: Vec<(&'static str, SetupFn<S>)>,
    rest: Vec<(&'static str, RestFn<S>)>,
    visibility: Vec<(&'static str, VisibilityFn<S>)>,
    close: Vec<(&'static str, CloseFn<S>)>,
    _state: PhantomData<State>,
}

impl<S> Default for KernelBuilder<S, Unbuilt> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> KernelBuilder<S, Unbuilt> {
    /// Tạo trình dựng hạt nhân trống ở pha `Unbuilt`.
    pub fn new() -> Self {
        Self {
            slots: StateSlots::new(),
            overlays: OverlayStack::new(),
            overlay_dispatcher: OverlayDispatcher::new(),
            commands: CommandRegistry::empty(),
            features: Vec::new(),
            stages: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            systems: Vec::new(),
            setup: Vec::new(),
            rest: Vec::new(),
            visibility: Vec::new(),
            close: Vec::new(),
            _state: PhantomData,
        }
    }

    /// Nạp một [`Feature`] một lần duy nhất (trùng ID sẽ bị bỏ qua).
    pub fn with_feature(&mut self, feature: &dyn Feature<S>) -> &mut Self {
        let id = feature.id();
        if self.features.contains(&id) {
            return self;
        }
        self.features.push(id);
        feature.register(self);
        self
    }

    /// Đăng ký một khe trạng thái phản ứng với giá trị mặc định `T::default()`.
    pub fn register_slot<T: Default + 'static>(&mut self, slot: &'static Slot<T>) -> &mut Self {
        self.slots.insert(slot, T::default());
        self
    }

    /// Đăng ký một khe trạng thái phản ứng với giá trị khởi đầu `val`.
    pub fn register_slot_with<T: 'static>(&mut self, slot: &'static Slot<T>, val: T) -> &mut Self {
        self.slots.insert(slot, val);
        self
    }

    /// Khai báo một công đoạn thực thi thuộc `stage.phase`.
    pub fn add_stage(&mut self, stage: Stage) -> &mut Self {
        self.stages[stage.phase.index()].push(stage.name);
        self
    }

    /// Khai báo hàng loạt công đoạn thực thi theo thứ tự.
    pub fn add_stages(&mut self, stages: &[Stage]) -> &mut Self {
        for &stage in stages {
            self.add_stage(stage);
        }
        self
    }

    /// Đăng ký một hệ thống chạy mỗi khung hình và trả tay cầm [`Scheduled`] để nối `.after(...)`.
    pub fn schedule(
        &mut self,
        stage: Stage,
        name: &'static str,
        run: SystemFn<S>,
    ) -> Scheduled<'_, S> {
        let idx = self.systems.len();
        self.systems.push(System::new(stage, name, run));
        Scheduled {
            system: &mut self.systems[idx],
        }
    }

    /// Đăng ký trực tiếp một [`System`] đã cấu hình sẵn.
    pub fn schedule_system(&mut self, system: System<S>) -> &mut Self {
        self.systems.push(system);
        self
    }

    /// Đăng ký hook `setup`.
    pub fn add_setup(&mut self, name: &'static str, f: SetupFn<S>) -> &mut Self {
        self.setup.push((name, f));
        self
    }

    /// Đăng ký hook `rest`.
    pub fn add_rest(&mut self, name: &'static str, f: RestFn<S>) -> &mut Self {
        self.rest.push((name, f));
        self
    }

    /// Đăng ký hook `visibility`.
    pub fn add_visibility(&mut self, name: &'static str, f: VisibilityFn<S>) -> &mut Self {
        self.visibility.push((name, f));
        self
    }

    /// Đăng ký hook `close`.
    pub fn add_close(&mut self, name: &'static str, f: CloseFn<S>) -> &mut Self {
        self.close.push((name, f));
        self
    }

    /// Khai báo các tầng hiển thị lớp phủ theo thứ tự dưới-lên-trên.
    pub fn add_overlay_layers(&mut self, layers: &[OverlayLayer]) -> &mut Self {
        self.overlay_dispatcher.add_layers(layers);
        self
    }

    /// Khai báo các dải ưu tiên xử lý phím cho lớp phủ.
    pub fn add_overlay_key_bands(&mut self, bands: &[KeyBand]) -> &mut Self {
        self.overlay_dispatcher.add_key_bands(bands);
        self
    }

    /// Khai báo các dải đóng bằng phím Escape.
    pub fn add_escape_bands(&mut self, bands: &[EscapeBand]) -> &mut Self {
        self.overlay_dispatcher.add_escape_bands(bands);
        self
    }

    /// Đăng ký mô tả lớp phủ vào [`OverlayDispatcher`].
    pub fn register_overlay(&mut self, reg: OverlayRegistration<S>) -> &mut Self {
        self.overlay_dispatcher.register_overlay(reg);
        self
    }

    /// Đăng ký tầng Escape theo trang vào [`OverlayDispatcher`].
    pub fn register_escape_layer(&mut self, layer: EscapeLayer<S>) -> &mut Self {
        self.overlay_dispatcher.register_escape_layer(layer);
        self
    }

    /// Đăng ký một lệnh vào bảng lệnh hợp nhất.
    pub fn add_command(
        &mut self,
        entry: CommandEntry<S>,
    ) -> Result<&mut Self, CommandRegistryError> {
        self.commands.register(entry)?;
        Ok(self)
    }

    /// Kiểm chứng toàn bộ đồ thị phụ thuộc (4 pha + lớp phủ) và đóng gói [`Kernel<S>`].
    pub fn build(mut self) -> Result<Kernel<S>, KernelBuildError> {
        let mut seen_stages: BTreeSet<&'static str> = BTreeSet::new();
        let mut stage_rank: BTreeMap<(Phase, &'static str), usize> = BTreeMap::new();
        let mut stage_meta: Vec<(Phase, &'static str)> = Vec::new();
        let mut next_rank = 0usize;
        for phase in Phase::ALL {
            for &stage_name in &self.stages[phase.index()] {
                if !seen_stages.insert(stage_name) {
                    return Err(KernelBuildError::DuplicateStage(stage_name));
                }
                stage_rank.insert((phase, stage_name), next_rank);
                stage_meta.push((phase, stage_name));
                next_rank += 1;
            }
        }

        let mut topo_nodes = Vec::with_capacity(self.systems.len());
        let mut sys_by_name: BTreeMap<&'static str, usize> = BTreeMap::new();
        for (idx, sys) in self.systems.iter().enumerate() {
            let Some(&rank) = stage_rank.get(&(sys.stage.phase, sys.stage.name)) else {
                return Err(KernelBuildError::UndeclaredStage {
                    system: sys.name,
                    stage: sys.stage.name,
                    phase: sys.stage.phase,
                });
            };
            if sys_by_name.insert(sys.name, idx).is_some() {
                return Err(KernelBuildError::Topo(TopoError::DuplicateNode(sys.name)));
            }
            topo_nodes.push(TopoNode {
                id: sys.name,
                group_rank: rank,
                tie_priority: 0,
                after: sys.after.clone(),
            });
        }

        let sorted_groups = topo_sort_graph(&topo_nodes, next_rank)?;
        let mut schedule = Schedule {
            setup: self.setup,
            rest: self.rest,
            visibility: self.visibility,
            close: self.close,
            ..Schedule::default()
        };
        for (rank, group_ids) in sorted_groups.into_iter().enumerate() {
            let (phase, stage_name) = stage_meta[rank];
            for name in group_ids {
                let sys = &self.systems[sys_by_name[name]];
                schedule.phases[phase.index()].push(SystemEntry {
                    stage: stage_name,
                    name: sys.name,
                    run: sys.run,
                });
                if let Some(bg_run) = sys.per_server {
                    schedule.per_server.push(SystemEntry {
                        stage: stage_name,
                        name: sys.name,
                        run: bg_run,
                    });
                }
            }
        }

        self.overlay_dispatcher.resolve()?;

        Ok(Kernel {
            slots: self.slots,
            overlays: self.overlays,
            overlay_dispatcher: self.overlay_dispatcher,
            scheduler: LifecycleScheduler::from_arc(Arc::new(schedule)),
            commands: self.commands,
            features: self.features,
        })
    }
}

// ============================================================================
// BƯỚC 3: OVERLAYSTACK & KAHN-SORTED OVERLAYDISPATCHER
// ============================================================================

/// Phân loại thị giác và tương tác của một lớp phủ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OverlayKind {
    Dialog,
    Popover,
    Sheet,
    Menu,
    Toast,
    Inline,
}

/// Một lớp phủ đang hoạt động trên ngăn xếp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayEntry {
    pub id: &'static str,
    pub kind: OverlayKind,
    pub return_focus: Option<String>,
    pub dismiss_on_escape: bool,
}

impl OverlayEntry {
    /// Tạo lớp phủ mặc định cho phép đóng bằng phím Escape và chưa lưu mục tiêu trả tiêu điểm.
    pub const fn new(id: &'static str, kind: OverlayKind) -> Self {
        Self {
            id,
            kind,
            return_focus: None,
            dismiss_on_escape: true,
        }
    }

    /// Gắn ID phần tử giao diện sẽ được trả tiêu điểm khi lớp phủ này đóng.
    pub fn with_return_focus(mut self, focus: impl Into<String>) -> Self {
        self.return_focus = Some(focus.into());
        self
    }

    /// Cấu hình xem phím Escape có được phép đóng lớp phủ này khi đang ở đỉnh hay không.
    pub const fn with_dismiss_on_escape(mut self, dismiss: bool) -> Self {
        self.dismiss_on_escape = dismiss;
        self
    }
}

/// Trạng thái tường minh ngăn không cho tồn tại `Active(vec![])` rỗng không hợp lệ.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum OverlayState {
    #[default]
    Empty,
    /// Ngăn xếp khác rỗng từ đáy (index 0) lên đỉnh (phần tử cuối).
    Active(Vec<OverlayEntry>),
}

/// Sự kiện đầu vào của máy trạng thái [`OverlayStack`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverlayEvent {
    /// Đẩy lớp phủ lên đỉnh (nếu `id` đã tồn tại thì nhấc lên đỉnh).
    Push(OverlayEntry),
    /// Đóng đích danh một lớp phủ theo `id`.
    Close(&'static str),
    /// Nhấn phím Escape lên lớp trên cùng.
    Escape,
    /// Đóng mọi lớp cùng `OverlayKind` theo thứ tự từ đỉnh xuống đáy.
    ClearKind(OverlayKind),
}

/// Hiệu ứng phụ phát ra bởi [`OverlayStack::step`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverlayEffect {
    /// Lớp phủ `id` vừa đóng kèm mục tiêu trả tiêu điểm (nếu có).
    Dismissed {
        id: &'static str,
        restore_focus: Option<String>,
    },
    /// Phím Escape bị chặn bởi rào cản `dismiss_on_escape == false` tại lớp đỉnh `id`.
    Blocked { id: &'static str },
}

/// Máy trạng thái thuần hàm quản lý ngăn xếp lớp phủ.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverlayStack {
    state: OverlayState,
}

impl OverlayStack {
    /// Tạo ngăn xếp rỗng.
    pub const fn new() -> Self {
        Self {
            state: OverlayState::Empty,
        }
    }

    /// Trạng thái [`OverlayState`] hiện hành.
    pub fn state(&self) -> &OverlayState {
        &self.state
    }

    /// Lát cắt các lớp đang mở từ đáy lên đỉnh.
    pub fn entries(&self) -> &[OverlayEntry] {
        match &self.state {
            OverlayState::Empty => &[],
            OverlayState::Active(entries) => entries.as_slice(),
        }
    }

    /// Lớp phủ nằm trên đỉnh ngăn xếp.
    pub fn top(&self) -> Option<&OverlayEntry> {
        self.entries().last()
    }

    /// Số lượng lớp phủ đang mở.
    pub fn len(&self) -> usize {
        self.entries().len()
    }

    /// Trả `true` khi ngăn xếp rỗng.
    pub fn is_empty(&self) -> bool {
        matches!(self.state, OverlayState::Empty)
    }

    /// Kiểm tra xem `id` có đang mở trong ngăn xếp không.
    pub fn contains(&self, id: &str) -> bool {
        self.entries().iter().any(|e| e.id == id)
    }

    /// Chuyển trạng thái thuần túy qua [`OverlayEvent`] và phát `Vec<OverlayEffect>`.
    pub fn step(&mut self, event: OverlayEvent) -> Vec<OverlayEffect> {
        match event {
            OverlayEvent::Push(entry) => {
                match &mut self.state {
                    OverlayState::Empty => {
                        self.state = OverlayState::Active(vec![entry]);
                    }
                    OverlayState::Active(entries) => {
                        entries.retain(|existing| existing.id != entry.id);
                        entries.push(entry);
                    }
                }
                Vec::new()
            }
            OverlayEvent::Close(id) => {
                let OverlayState::Active(entries) = &mut self.state else {
                    return Vec::new();
                };
                let Some(pos) = entries.iter().rposition(|e| e.id == id) else {
                    return Vec::new();
                };
                let removed = entries.remove(pos);
                if entries.is_empty() {
                    self.state = OverlayState::Empty;
                }
                vec![OverlayEffect::Dismissed {
                    id: removed.id,
                    restore_focus: removed.return_focus,
                }]
            }
            OverlayEvent::Escape => {
                let OverlayState::Active(entries) = &mut self.state else {
                    return Vec::new();
                };
                if let Some(top) = entries.last()
                    && !top.dismiss_on_escape
                {
                    return vec![OverlayEffect::Blocked { id: top.id }];
                }
                let Some(removed) = entries.pop() else {
                    self.state = OverlayState::Empty;
                    return Vec::new();
                };
                if entries.is_empty() {
                    self.state = OverlayState::Empty;
                }
                vec![OverlayEffect::Dismissed {
                    id: removed.id,
                    restore_focus: removed.return_focus,
                }]
            }
            OverlayEvent::ClearKind(kind) => {
                let OverlayState::Active(entries) = &mut self.state else {
                    return Vec::new();
                };
                let mut effects = Vec::new();
                let mut kept = Vec::with_capacity(entries.len());
                for entry in entries.drain(..) {
                    if entry.kind == kind {
                        effects.push(OverlayEffect::Dismissed {
                            id: entry.id,
                            restore_focus: entry.return_focus,
                        });
                    } else {
                        kept.push(entry);
                    }
                }
                // Đảo chiều để lớp ở đỉnh trả tiêu điểm trước các lớp nằm dưới.
                effects.reverse();
                if kept.is_empty() {
                    self.state = OverlayState::Empty;
                } else {
                    *entries = kept;
                }
                effects
            }
        }
    }
}

/// Callback đóng lớp phủ khi được điều phối qua [`OverlayDispatcher`].
pub type OverlayDismissFn<S> = fn(&mut S);
/// Callback xử lý phím của lớp phủ; trả `true` nếu phím đã được tiêu thụ.
pub type OverlayKeyFn<S> = fn(&mut S, &str) -> bool;
/// Callback vẽ mô tả tượng trưng của lớp phủ.
pub type OverlayRenderFn<S> = fn(&S) -> String;
/// Vị từ kiểm tra lớp Escape có đang mở không.
pub type EscapePredicateFn<S> = fn(&S) -> bool;
/// Callback thực thi khi phím Escape đóng tầng trang này.
pub type EscapeActionFn<S> = fn(&mut S);

/// Dải ưu tiên nhận phím (chạy từ dải đầu tới dải cuối).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyBand {
    pub name: &'static str,
}

impl KeyBand {
    pub const fn new(name: &'static str) -> Self {
        Self { name }
    }
}

/// Tầng xếp chồng thị giác (vẽ từ dưới lên trên) kèm dải phím mặc định.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OverlayLayer {
    pub name: &'static str,
    pub default_key_band: KeyBand,
}

impl OverlayLayer {
    pub const fn new(name: &'static str, default_key_band: KeyBand) -> Self {
        Self {
            name,
            default_key_band,
        }
    }
}

/// Dải xử lý phím Escape theo thứ tự từ đầu tới cuối.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EscapeBand {
    pub name: &'static str,
}

impl EscapeBand {
    pub const fn new(name: &'static str) -> Self {
        Self { name }
    }
}

/// Đăng ký tầng Escape theo trang.
pub struct EscapeLayer<S> {
    pub id: &'static str,
    pub band: EscapeBand,
    pub after: Vec<&'static str>,
    pub is_open: EscapePredicateFn<S>,
    pub on_escape: EscapeActionFn<S>,
}

impl<S> Clone for EscapeLayer<S> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            band: self.band,
            after: self.after.clone(),
            is_open: self.is_open,
            on_escape: self.on_escape,
        }
    }
}

impl<S> EscapeLayer<S> {
    pub fn new(
        id: &'static str,
        band: EscapeBand,
        is_open: EscapePredicateFn<S>,
        on_escape: EscapeActionFn<S>,
    ) -> Self {
        Self {
            id,
            band,
            after: Vec::new(),
            is_open,
            on_escape,
        }
    }

    pub fn after(mut self, dep: &'static str) -> Self {
        self.after.push(dep);
        self
    }
}

/// Bản đăng ký đầy đủ của một lớp phủ trong [`OverlayDispatcher`].
pub struct OverlayRegistration<S> {
    pub id: &'static str,
    pub layer: Option<OverlayLayer>,
    pub above: Vec<&'static str>,
    pub key_band: Option<KeyBand>,
    pub after_key: Vec<&'static str>,
    pub on_dismiss: Option<OverlayDismissFn<S>>,
    pub on_key: Option<OverlayKeyFn<S>>,
    pub render: Option<OverlayRenderFn<S>>,
}

impl<S> Clone for OverlayRegistration<S> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            layer: self.layer,
            above: self.above.clone(),
            key_band: self.key_band,
            after_key: self.after_key.clone(),
            on_dismiss: self.on_dismiss,
            on_key: self.on_key,
            render: self.render,
        }
    }
}

impl<S> OverlayRegistration<S> {
    pub fn new(id: &'static str) -> Self {
        Self {
            id,
            layer: None,
            above: Vec::new(),
            key_band: None,
            after_key: Vec::new(),
            on_dismiss: None,
            on_key: None,
            render: None,
        }
    }

    pub fn with_render(mut self, layer: OverlayLayer, render: OverlayRenderFn<S>) -> Self {
        self.layer = Some(layer);
        self.render = Some(render);
        self
    }

    pub fn above(mut self, below_id: &'static str) -> Self {
        self.above.push(below_id);
        self
    }

    pub fn with_key(mut self, on_key: OverlayKeyFn<S>) -> Self {
        self.on_key = Some(on_key);
        self
    }

    pub fn with_key_in(mut self, band: KeyBand, on_key: OverlayKeyFn<S>) -> Self {
        self.key_band = Some(band);
        self.on_key = Some(on_key);
        self
    }

    pub fn after_key(mut self, earlier_id: &'static str) -> Self {
        self.after_key.push(earlier_id);
        self
    }

    pub fn with_dismiss(mut self, on_dismiss: OverlayDismissFn<S>) -> Self {
        self.on_dismiss = Some(on_dismiss);
        self
    }
}

/// Lỗi phát sinh khi giải đồ thị lớp phủ, dải phím hoặc dải Escape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverlayResolveError {
    DuplicateBandOrLayer(&'static str),
    UndeclaredLayer {
        overlay: &'static str,
        layer: &'static str,
    },
    UndeclaredKeyBand {
        overlay: &'static str,
        band: &'static str,
    },
    MissingRenderLayer(&'static str),
    MissingKeyBand(&'static str),
    UndeclaredEscapeBand {
        layer: &'static str,
        band: &'static str,
    },
    InvalidRenderDependency(&'static str),
    InvalidKeyDependency(&'static str),
    Topo(TopoError),
}

impl fmt::Display for OverlayResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateBandOrLayer(n) => write!(f, "trùng tầng/dải lớp phủ '{n}'"),
            Self::UndeclaredLayer { overlay, layer } => {
                write!(f, "lớp phủ '{overlay}' trỏ tầng chưa khai báo '{layer}'")
            }
            Self::UndeclaredKeyBand { overlay, band } => {
                write!(f, "lớp phủ '{overlay}' trỏ dải phím chưa khai báo '{band}'")
            }
            Self::MissingRenderLayer(id) => {
                write!(f, "lớp phủ render '{id}' thiếu OverlayLayer")
            }
            Self::MissingKeyBand(id) => {
                write!(f, "lớp phủ bắt phím '{id}' thiếu KeyBand")
            }
            Self::UndeclaredEscapeBand { layer, band } => {
                write!(f, "tầng Escape '{layer}' trỏ dải chưa khai báo '{band}'")
            }
            Self::InvalidRenderDependency(msg) => write!(f, "cạnh `above` không hợp lệ: {msg}"),
            Self::InvalidKeyDependency(msg) => write!(f, "cạnh `after_key` không hợp lệ: {msg}"),
            Self::Topo(e) => write!(f, "lỗi tô-pô lớp phủ: {e}"),
        }
    }
}

impl Error for OverlayResolveError {}

impl From<TopoError> for OverlayResolveError {
    fn from(value: TopoError) -> Self {
        Self::Topo(value)
    }
}

struct ResolvedRender<S> {
    id: &'static str,
    render: OverlayRenderFn<S>,
}

impl<S> Clone for ResolvedRender<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for ResolvedRender<S> {}

struct ResolvedKey<S> {
    id: &'static str,
    on_key: OverlayKeyFn<S>,
}

impl<S> Clone for ResolvedKey<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for ResolvedKey<S> {}

struct ResolvedEscape<S> {
    id: &'static str,
    is_open: EscapePredicateFn<S>,
    on_escape: EscapeActionFn<S>,
}

impl<S> Clone for ResolvedEscape<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for ResolvedEscape<S> {}

struct DispatchTable<S> {
    layers: Vec<OverlayLayer>,
    key_bands: Vec<KeyBand>,
    escape_bands: Vec<EscapeBand>,
    pending_overlays: Vec<OverlayRegistration<S>>,
    pending_escape: Vec<EscapeLayer<S>>,
    rendered: Vec<ResolvedRender<S>>,
    keyed: Vec<ResolvedKey<S>>,
    escape_resolved: Vec<ResolvedEscape<S>>,
    dismiss: BTreeMap<&'static str, OverlayDismissFn<S>>,
    resolved: bool,
}

impl<S> Default for DispatchTable<S> {
    fn default() -> Self {
        Self {
            layers: Vec::new(),
            key_bands: Vec::new(),
            escape_bands: Vec::new(),
            pending_overlays: Vec::new(),
            pending_escape: Vec::new(),
            rendered: Vec::new(),
            keyed: Vec::new(),
            escape_resolved: Vec::new(),
            dismiss: BTreeMap::new(),
            resolved: true,
        }
    }
}

impl<S> Clone for DispatchTable<S> {
    fn clone(&self) -> Self {
        Self {
            layers: self.layers.clone(),
            key_bands: self.key_bands.clone(),
            escape_bands: self.escape_bands.clone(),
            pending_overlays: self.pending_overlays.clone(),
            pending_escape: self.pending_escape.clone(),
            rendered: self.rendered.clone(),
            keyed: self.keyed.clone(),
            escape_resolved: self.escape_resolved.clone(),
            dismiss: self.dismiss.clone(),
            resolved: self.resolved,
        }
    }
}

/// Bộ điều phối lớp phủ được sắp xếp Kahn trên 10 tầng hiển thị, 4 dải phím và 4 dải Escape.
pub struct OverlayDispatcher<S> {
    inner: Option<Arc<DispatchTable<S>>>,
}

impl<S> Clone for OverlayDispatcher<S> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<S> Default for OverlayDispatcher<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> fmt::Debug for OverlayDispatcher<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OverlayDispatcher")
            .field("rendered", &self.render_order().len())
            .field("keyed", &self.key_order().len())
            .field("escape", &self.escape_order().len())
            .finish()
    }
}

impl<S> OverlayDispatcher<S> {
    /// Tạo bộ điều phối trống.
    pub const fn new() -> Self {
        Self { inner: None }
    }

    fn table_mut(&mut self) -> &mut DispatchTable<S> {
        Arc::make_mut(
            self.inner
                .get_or_insert_with(|| Arc::new(DispatchTable::default())),
        )
    }

    /// Khai báo danh sách các [`OverlayLayer`] từ dưới lên trên.
    pub fn add_layers(&mut self, layers: &[OverlayLayer]) {
        let t = self.table_mut();
        t.layers.extend_from_slice(layers);
        t.resolved = false;
    }

    /// Khai báo danh sách [`KeyBand`] theo thứ tự ưu tiên.
    pub fn add_key_bands(&mut self, bands: &[KeyBand]) {
        let t = self.table_mut();
        t.key_bands.extend_from_slice(bands);
        t.resolved = false;
    }

    /// Khai báo danh sách [`EscapeBand`] theo thứ tự đóng.
    pub fn add_escape_bands(&mut self, bands: &[EscapeBand]) {
        let t = self.table_mut();
        t.escape_bands.extend_from_slice(bands);
        t.resolved = false;
    }

    /// Đăng ký một lớp phủ.
    pub fn register_overlay(&mut self, reg: OverlayRegistration<S>) {
        let t = self.table_mut();
        t.pending_overlays.push(reg);
        t.resolved = false;
    }

    /// Đăng ký một tầng Escape theo trang.
    pub fn register_escape_layer(&mut self, layer: EscapeLayer<S>) {
        let t = self.table_mut();
        t.pending_escape.push(layer);
        t.resolved = false;
    }

    /// Kiểm chứng toàn bộ đồ thị render, phím và Escape qua [`topo_sort_graph`].
    pub fn resolve(&mut self) -> Result<(), OverlayResolveError> {
        let Some(inner) = self.inner.as_mut() else {
            return Ok(());
        };
        let t = Arc::make_mut(inner);
        if t.resolved {
            return Ok(());
        }

        let key_band_rank = index_unique_names(t.key_bands.iter().map(|b| b.name))?;
        let layer_rank = index_unique_names(t.layers.iter().map(|l| l.name))?;
        let escape_band_rank = index_unique_names(t.escape_bands.iter().map(|b| b.name))?;

        for layer in &t.layers {
            if !key_band_rank.contains_key(layer.default_key_band.name) {
                return Err(OverlayResolveError::UndeclaredKeyBand {
                    overlay: layer.name,
                    band: layer.default_key_band.name,
                });
            }
        }

        let mut overlay_by_id: BTreeMap<&'static str, usize> = BTreeMap::new();
        for (idx, reg) in t.pending_overlays.iter().enumerate() {
            if overlay_by_id.insert(reg.id, idx).is_some() {
                return Err(OverlayResolveError::Topo(TopoError::DuplicateNode(reg.id)));
            }
        }

        // 1. Giải thứ tự vẽ (render layers)
        let mut render_nodes = Vec::new();
        for reg in &t.pending_overlays {
            if reg.render.is_some() {
                let layer = reg
                    .layer
                    .ok_or(OverlayResolveError::MissingRenderLayer(reg.id))?;
                let &rank =
                    layer_rank
                        .get(layer.name)
                        .ok_or(OverlayResolveError::UndeclaredLayer {
                            overlay: reg.id,
                            layer: layer.name,
                        })?;
                for &dep in &reg.above {
                    if let Some(&dep_idx) = overlay_by_id.get(dep)
                        && t.pending_overlays[dep_idx].render.is_none()
                    {
                        return Err(OverlayResolveError::InvalidRenderDependency(dep));
                    }
                }
                render_nodes.push(TopoNode {
                    id: reg.id,
                    group_rank: rank,
                    tie_priority: 0,
                    after: reg.above.clone(),
                });
            } else if !reg.above.is_empty() {
                return Err(OverlayResolveError::InvalidRenderDependency(reg.id));
            }
        }
        let sorted_render = topo_sort_graph(&render_nodes, t.layers.len())?;
        t.rendered.clear();
        for group in sorted_render {
            for id in group {
                if let Some(render) = t.pending_overlays[overlay_by_id[id]].render {
                    t.rendered.push(ResolvedRender { id, render });
                }
            }
        }

        // 2. Giải thứ tự bắt phím (key bands: tầng hiển thị cao hơn được ưu tiên trước!)
        let mut key_nodes = Vec::new();
        for reg in &t.pending_overlays {
            if reg.on_key.is_some() {
                let band = reg
                    .key_band
                    .or_else(|| reg.layer.map(|l| l.default_key_band))
                    .ok_or(OverlayResolveError::MissingKeyBand(reg.id))?;
                let &rank =
                    key_band_rank
                        .get(band.name)
                        .ok_or(OverlayResolveError::UndeclaredKeyBand {
                            overlay: reg.id,
                            band: band.name,
                        })?;
                let visual_rank = reg
                    .layer
                    .and_then(|l| layer_rank.get(l.name).copied())
                    .map_or(usize::MAX, |r| usize::MAX - 1 - r);
                for &dep in &reg.after_key {
                    if let Some(&dep_idx) = overlay_by_id.get(dep)
                        && t.pending_overlays[dep_idx].on_key.is_none()
                    {
                        return Err(OverlayResolveError::InvalidKeyDependency(dep));
                    }
                }
                key_nodes.push(TopoNode {
                    id: reg.id,
                    group_rank: rank,
                    tie_priority: visual_rank,
                    after: reg.after_key.clone(),
                });
            } else if reg.key_band.is_some() || !reg.after_key.is_empty() {
                return Err(OverlayResolveError::InvalidKeyDependency(reg.id));
            }
        }
        let sorted_keys = topo_sort_graph(&key_nodes, t.key_bands.len())?;
        t.keyed.clear();
        for group in sorted_keys {
            for id in group {
                if let Some(on_key) = t.pending_overlays[overlay_by_id[id]].on_key {
                    t.keyed.push(ResolvedKey { id, on_key });
                }
            }
        }

        // 3. Giải thứ tự đóng bằng Escape (escape bands)
        let mut esc_by_id: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut esc_nodes = Vec::with_capacity(t.pending_escape.len());
        for (idx, layer) in t.pending_escape.iter().enumerate() {
            if esc_by_id.insert(layer.id, idx).is_some() {
                return Err(OverlayResolveError::Topo(TopoError::DuplicateNode(
                    layer.id,
                )));
            }
            let &rank = escape_band_rank.get(layer.band.name).ok_or(
                OverlayResolveError::UndeclaredEscapeBand {
                    layer: layer.id,
                    band: layer.band.name,
                },
            )?;
            esc_nodes.push(TopoNode {
                id: layer.id,
                group_rank: rank,
                tie_priority: 0,
                after: layer.after.clone(),
            });
        }
        let sorted_esc = topo_sort_graph(&esc_nodes, t.escape_bands.len())?;
        t.escape_resolved.clear();
        for group in sorted_esc {
            for id in group {
                let layer = &t.pending_escape[esc_by_id[id]];
                t.escape_resolved.push(ResolvedEscape {
                    id,
                    is_open: layer.is_open,
                    on_escape: layer.on_escape,
                });
            }
        }

        t.dismiss.clear();
        for reg in &t.pending_overlays {
            if let Some(on_dismiss) = reg.on_dismiss {
                t.dismiss.insert(reg.id, on_dismiss);
            }
        }
        t.resolved = true;
        Ok(())
    }

    /// Trả về danh sách ID các lớp phủ theo thứ tự render từ dưới lên trên.
    pub fn render_order(&self) -> Vec<&'static str> {
        self.inner
            .as_deref()
            .map_or_else(Vec::new, |t| t.rendered.iter().map(|e| e.id).collect())
    }

    /// Trả về danh sách ID các lớp phủ theo thứ tự nhận phím.
    pub fn key_order(&self) -> Vec<&'static str> {
        self.inner
            .as_deref()
            .map_or_else(Vec::new, |t| t.keyed.iter().map(|e| e.id).collect())
    }

    /// Trả về danh sách ID các tầng Escape theo thứ tự kiểm tra.
    pub fn escape_order(&self) -> Vec<&'static str> {
        self.inner.as_deref().map_or_else(Vec::new, |t| {
            t.escape_resolved.iter().map(|e| e.id).collect()
        })
    }

    /// Kết xuất tất cả lớp phủ theo thứ tự dưới-lên-trên.
    pub fn render_all(&self, state: &S) -> Vec<(&'static str, String)> {
        let Some(t) = self.inner.as_deref() else {
            return Vec::new();
        };
        t.rendered
            .iter()
            .map(|entry| (entry.id, (entry.render)(state)))
            .collect()
    }

    /// Định tuyến phím bấm tới lớp phủ đầu tiên tiêu thụ được sự kiện.
    pub fn dispatch_key(&self, state: &mut S, key: &str) -> Option<&'static str> {
        let t = self.inner.as_deref()?;
        for entry in &t.keyed {
            if (entry.on_key)(state, key) {
                return Some(entry.id);
            }
        }
        None
    }

    /// Kích hoạt tầng Escape đầu tiên đang mở.
    pub fn dispatch_escape(&self, state: &mut S) -> Option<&'static str> {
        let t = self.inner.as_deref()?;
        for entry in &t.escape_resolved {
            if (entry.is_open)(state) {
                (entry.on_escape)(state);
                return Some(entry.id);
            }
        }
        None
    }

    /// Áp dụng các callback `on_dismiss` tương ứng với các [`OverlayEffect::Dismissed`].
    pub fn apply_effects(&self, effects: &[OverlayEffect], state: &mut S) -> usize {
        let Some(t) = self.inner.as_deref() else {
            return 0;
        };
        let mut count = 0;
        for effect in effects {
            if let OverlayEffect::Dismissed { id, .. } = effect
                && let Some(cb) = t.dismiss.get(id)
            {
                cb(state);
                count += 1;
            }
        }
        count
    }
}

fn index_unique_names(
    names: impl Iterator<Item = &'static str>,
) -> Result<BTreeMap<&'static str, usize>, OverlayResolveError> {
    let mut map = BTreeMap::new();
    for (idx, name) in names.enumerate() {
        if map.insert(name, idx).is_some() {
            return Err(OverlayResolveError::DuplicateBandOrLayer(name));
        }
    }
    Ok(map)
}

// ============================================================================
// BƯỚC 4: SEQ / ATTEMPT CHỐNG PHẢN HỒI CŨ & MÁY 4 TRẠNG THÁI PROMPTQUEUE
// ============================================================================

/// Thời hạn tối đa giữ hàng đã xác nhận xóa ẩn trong UI (`queue.ts`).
pub const GONE_SECS: f64 = 30.0;
/// Thời hạn chờ xác nhận cho một lượt hủy (`Undo`) bị nghi ngờ mất đồng bộ.
pub const UNDO_DOUBT_SECS: f64 = 60.0;
/// Thời gian chờ tối đa cho một đột biến hàng đợi có hồi đáp mạng.
pub const MUTATION_TIMEOUT_SECS: f64 = 60.0;

/// Bộ đếm đơn điệu phát sinh thẻ [`Attempt`] duy nhất cho mỗi lượt thao tác bất đồng bộ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Seq(u64);

impl Seq {
    /// Tạo bộ phát [`Seq`] khởi điểm bằng `0`.
    pub const fn new() -> Self {
        Self(0)
    }

    /// Sinh thẻ [`Attempt`] tiếp theo lớn hơn mọi thẻ trước đó.
    pub fn next_attempt(&mut self) -> Attempt {
        self.0 = self.0.saturating_add(1);
        Attempt(self.0)
    }

    /// Đọc số thứ tự mới nhất đã cấp.
    pub const fn current(self) -> u64 {
        self.0
    }
}

/// Thẻ định danh đơn điệu của một nỗ lực gửi/điều phối nhằm loại bỏ phản hồi quá hạn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Attempt(pub u64);

/// Phương thức gửi lời nhắc sau khi sửa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Queue,
    Steer,
}

/// Bản nháp đang nằm trong khung soạn thảo (composer).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub text: String,
    pub caret: usize,
    pub files: Vec<String>,
    pub shell: bool,
}

impl Draft {
    /// Trả `true` nếu người dùng chưa nhập nội dung hoặc đính kèm tệp nào.
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.files.is_empty()
    }
}

/// Bản ghi một lời nhắc hàng đợi đang mở để sửa trong khung soạn thảo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub id: String,
    pub loaded: Draft,
    /// Bản nháp cũ của khung soạn thảo được cất giữ an toàn để hoàn trả sau khi sửa xong/hủy.
    pub stash: Draft,
}

/// Dữ liệu cho thao tác sửa đổi một lời nhắc đang nằm trong hàng đợi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditOp {
    pub original: String,
    pub delivery: Delivery,
    pub prompt: Draft,
    pub text: String,
    pub files: usize,
    pub moved: Vec<(String, String)>,
    pub admitted: bool,
}

/// Cách sắp xếp lại thứ tự hàng đợi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReorderKind {
    Exact(Vec<String>),
    First { id: String, after: Vec<String> },
}

/// Thao tác đột biến đang chạy hoặc đang xếp hàng chờ chạy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueOperation {
    Steer {
        id: String,
    },
    Remove {
        id: String,
    },
    Undo {
        id: String,
        text: String,
        files: Vec<String>,
    },
    Requeue {
        id: String,
    },
    Delete {
        id: String,
    },
    Edit(Box<EditOp>),
    First {
        id: String,
        after: Vec<String>,
    },
    Reorder {
        kind: ReorderKind,
        rows: Vec<QueueRow>,
        moved: Vec<(String, String)>,
    },
}

impl QueueOperation {
    /// ID đích mà thao tác nhắm tới.
    pub fn id(&self) -> &str {
        match self {
            Self::Steer { id }
            | Self::Remove { id }
            | Self::Undo { id, .. }
            | Self::Requeue { id }
            | Self::Delete { id }
            | Self::First { id, .. } => id,
            Self::Edit(e) => &e.original,
            Self::Reorder { .. } => "",
        }
    }

    /// Các thao tác lạc quan ẩn ngay dòng tương ứng khỏi dải hàng đợi trong lúc chờ máy chủ.
    pub fn hides(&self) -> bool {
        matches!(self, Self::Steer { .. } | Self::Remove { .. })
    }

    /// Cho phép người dùng tiếp tục mở khung soạn thảo sửa hàng khác trong khi đang chạy.
    pub fn concurrent(&self) -> bool {
        !matches!(
            self,
            Self::Undo { .. } | Self::First { .. } | Self::Reorder { .. }
        )
    }

    fn moved(&self) -> &[(String, String)] {
        match self {
            Self::Edit(e) => &e.moved,
            Self::Reorder { moved, .. } => moved,
            _ => &[],
        }
    }
}

/// Thao tác đang bay kèm thẻ [`Attempt`] và mốc hết hạn `due`.
#[derive(Clone, Debug, PartialEq)]
pub struct QueueActive {
    pub attempt: Attempt,
    pub operation: QueueOperation,
    pub due: Option<f64>,
}

/// Một dòng hiển thị trên dải hàng đợi của phiên.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueRow {
    pub id: String,
    pub text: String,
    pub files: usize,
    pub pending: bool,
}

/// Máy 4 trạng thái tường minh của [`PromptQueue`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum QueueState {
    #[default]
    Idle,
    Editing {
        edit: Edit,
    },
    Mutating {
        active: QueueActive,
        pending: Vec<QueueOperation>,
    },
    EditingWhileMutating {
        edit: Edit,
        active: QueueActive,
        pending: Vec<QueueOperation>,
    },
}

/// Tiến trình của thao tác khi chạm hạn thời gian `Tick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueStage {
    Running,
    Committed,
    Settled,
}

#[derive(Clone, Debug, PartialEq)]
struct Undone {
    id: String,
    text: String,
    files: Vec<String>,
    expiry: f64,
}

/// Sự kiện đầu vào của [`PromptQueue`].
#[derive(Clone, Debug, PartialEq)]
pub enum QueueEvent {
    Synced {
        ids: Vec<String>,
        delivered: bool,
        show: Option<String>,
    },
    EditStart {
        id: String,
        reverted: bool,
        draft: Draft,
        loaded: Draft,
    },
    EditCancel,
    EditConfirm {
        delivery: Delivery,
        reverted: bool,
        prompt: Draft,
        ids: Vec<String>,
        now: f64,
    },
    ReorderRequested {
        ids: Vec<String>,
        reverted: bool,
        rows: Vec<QueueRow>,
        now: f64,
    },
    FirstRequested {
        id: String,
        after: Vec<String>,
        reverted: bool,
        force: bool,
        now: f64,
    },
    Requested {
        operation: QueueOperation,
        now: f64,
    },
    UndoRequested {
        id: String,
        text: String,
        files: Vec<String>,
        shell: bool,
        now: f64,
    },
    Moved {
        attempt: Attempt,
        moved: Vec<(String, String)>,
    },
    Admitted {
        attempt: Attempt,
    },
    Succeeded {
        attempt: Attempt,
        now: f64,
    },
    Failed {
        attempt: Attempt,
        hidden: Vec<String>,
        why: Option<String>,
        now: f64,
    },
    Tick {
        now: f64,
        stage: QueueStage,
        hidden: Vec<String>,
    },
    Leave,
}

/// Hiệu ứng phụ phát ra bởi [`PromptQueue::step`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueEffect {
    Load(Draft),
    Restore {
        stash: Draft,
        focus: bool,
        keep: Option<Draft>,
    },
    Merge {
        text: String,
        files: Vec<String>,
    },
    Run {
        attempt: Attempt,
        operation: QueueOperation,
    },
    Abort {
        attempt: Attempt,
    },
    Failed(Option<String>),
    Reverted,
    UndoShell,
}

/// Máy trạng thái hàng đợi lời nhắc chuẩn xác định theo `opencode-runtime/src/machines/queue.rs`.
#[derive(Clone, Debug, Default)]
pub struct PromptQueue {
    pub state: QueueState,
    gone: Vec<(String, f64)>,
    moved: Vec<(String, String)>,
    doubt: Option<Undone>,
    seq: Seq,
}

impl PromptQueue {
    /// Khởi tạo hàng đợi rỗng ở trạng thái [`QueueState::Idle`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Trả `true` nếu đang có đột biến chạy.
    pub fn busy(&self) -> bool {
        self.active().is_some()
    }

    /// Trả về ID lời nhắc đang bị nghi ngờ sau khi `Undo` thất bại.
    pub fn doubted(&self) -> Option<&str> {
        self.doubt.as_ref().map(|d| d.id.as_str())
    }

    /// Trả về ID dòng đang mở sửa trong khung soạn thảo.
    pub fn editing(&self) -> Option<&str> {
        self.edit().map(|e| e.id.as_str())
    }

    /// Tham chiếu tới phiên bản [`Edit`] đang mở.
    pub fn edit(&self) -> Option<&Edit> {
        match &self.state {
            QueueState::Editing { edit } | QueueState::EditingWhileMutating { edit, .. } => {
                Some(edit)
            }
            _ => None,
        }
    }

    /// Trả `true` nếu `id` đang chạy hoặc đang nằm chờ trong danh sách đột biến.
    pub fn acting(&self, id: &str) -> bool {
        self.operations().any(|o| o.id() == id)
    }

    /// Trả về `(attempt, &operation)` của đột biến hiện tại.
    pub fn running(&self) -> Option<(Attempt, &QueueOperation)> {
        self.active().map(|a| (a.attempt, &a.operation))
    }

    /// Mốc thời gian nhỏ nhất cần đánh thức tiếp theo (hết hạn `gone`, `active.due`, hoặc `doubt`).
    pub fn due(&self) -> Option<f64> {
        self.gone
            .iter()
            .map(|(_, e)| *e)
            .chain(self.active().and_then(|a| a.due))
            .chain(self.doubt.as_ref().map(|d| d.expiry))
            .reduce(f64::min)
    }

    fn active(&self) -> Option<&QueueActive> {
        match &self.state {
            QueueState::Mutating { active, .. }
            | QueueState::EditingWhileMutating { active, .. } => Some(active),
            _ => None,
        }
    }

    fn operations(&self) -> impl Iterator<Item = &QueueOperation> {
        let (active, pending) = match &self.state {
            QueueState::Mutating { active, pending }
            | QueueState::EditingWhileMutating {
                active, pending, ..
            } => (Some(&active.operation), pending.as_slice()),
            _ => (None, &[][..]),
        };
        active.into_iter().chain(pending)
    }

    /// Tập các cặp thay thế `(old_id, new_id)` đã hoàn tất hoặc đang bay.
    pub fn moved(&self) -> Vec<(String, String)> {
        let mut out = self.moved.clone();
        if let Some(a) = self.active() {
            out.extend(a.operation.moved().iter().cloned());
        }
        out
    }

    /// Truy ngược ID gốc ban đầu qua chuỗi các lần sửa/sắp xếp lại.
    pub fn origin(&self, id: &str) -> String {
        let moved = self.moved();
        let mut at = id.to_owned();
        for _ in 0..moved.len() {
            match moved.iter().find(|(_, next)| *next == at) {
                Some((old, _)) => at.clone_from(old),
                None => break,
            }
        }
        at
    }

    /// Chiếu ra danh sách [`QueueRow`] đang hiển thị (ẩn các bia mộ `gone` và thao tác lạc quan).
    pub fn rows(&self, items: &[QueueRow]) -> Vec<QueueRow> {
        let ops: Vec<&QueueOperation> = self.operations().collect();
        let hidden: Vec<&str> = self
            .gone
            .iter()
            .map(|(g, _)| g.as_str())
            .chain(ops.iter().filter(|o| o.hides()).map(|o| o.id()))
            .collect();
        let edits: Vec<&EditOp> = ops
            .iter()
            .filter_map(|o| {
                if let QueueOperation::Edit(e) = o {
                    Some(&**e)
                } else {
                    None
                }
            })
            .collect();
        let queued: Vec<&QueueRow> = items
            .iter()
            .filter(|i| !hidden.contains(&i.id.as_str()))
            .collect();
        let listed = |id: &str| queued.iter().any(|i| i.id == id);
        let moves: Vec<&(String, String)> = edits.iter().flat_map(|e| e.moved.iter()).collect();
        let rows: Vec<QueueRow> = queued
            .iter()
            .filter_map(|item| {
                let id = item.id.as_str();
                if moves.iter().any(|(old, next)| next == id && listed(old)) {
                    return None;
                }
                if edits
                    .iter()
                    .any(|e| e.original == id && e.admitted && e.delivery == Delivery::Steer)
                {
                    return None;
                }
                let edit = edits.iter().rev().find(|e| {
                    e.original == id || e.moved.iter().any(|(o, n)| *o == e.original && n == id)
                });
                let (text, files) = edit.map_or_else(
                    || (item.text.clone(), item.files),
                    |e| (e.text.clone(), e.files),
                );
                let pending = moves.iter().any(|(old, next)| old == id || next == id);
                Some(QueueRow {
                    id: id.to_owned(),
                    text,
                    files,
                    pending,
                })
            })
            .collect();
        match self.active().map(|a| &a.operation) {
            Some(QueueOperation::Undo { id, .. }) => rows
                .into_iter()
                .map(|r| QueueRow {
                    pending: r.pending || r.id == *id,
                    ..r
                })
                .collect(),
            Some(QueueOperation::Reorder {
                rows: kept, moved, ..
            }) => {
                let covered = |id: &str| {
                    kept.iter().any(|r| r.id == id) || moved.iter().any(|(_, n)| n == id)
                };
                kept.iter()
                    .filter(|r| !hidden.contains(&r.id.as_str()))
                    .cloned()
                    .chain(rows.into_iter().filter(|r| !covered(&r.id)))
                    .collect()
            }
            _ => rows,
        }
    }

    /// Danh sách dòng gốc chỉ loại bỏ các bia mộ `gone`.
    pub fn base_rows(&self, items: &[QueueRow]) -> Vec<QueueRow> {
        items
            .iter()
            .filter(|i| !self.gone.iter().any(|(g, _)| g == &i.id))
            .map(|r| QueueRow {
                pending: false,
                ..r.clone()
            })
            .collect()
    }

    /// Hàm chuyển trạng thái thuần túy của [`PromptQueue`].
    pub fn step(
        &mut self,
        event: QueueEvent,
        rows: &[QueueRow],
        base_rows: &[QueueRow],
    ) -> Vec<QueueEffect> {
        match event {
            QueueEvent::Synced {
                ids,
                delivered,
                show,
            } => {
                let mut effects = self.synced(&ids, show.as_deref());
                // Nếu dòng bị nghi ngờ mất khỏi hàng đợi mà KHÔNG tới transcript:
                // nghĩa là hủy đã thành công ở máy chủ, khôi phục chữ về khung soạn thảo!
                if let Some(d) = self.doubt.take_if(|d| !ids.contains(&d.id))
                    && !delivered
                {
                    effects.push(QueueEffect::Merge {
                        text: d.text,
                        files: d.files,
                    });
                }
                effects
            }
            QueueEvent::EditStart {
                id,
                reverted,
                draft,
                loaded,
            } => self.start_edit(id, reverted, draft, loaded, rows),
            QueueEvent::EditCancel => match self.close_edit() {
                Some(edit) => vec![QueueEffect::Restore {
                    stash: edit.stash,
                    focus: true,
                    keep: None,
                }],
                None => Vec::new(),
            },
            QueueEvent::Leave => match self.close_edit() {
                Some(edit) => vec![QueueEffect::Restore {
                    stash: edit.stash,
                    focus: false,
                    keep: None,
                }],
                None => Vec::new(),
            },
            QueueEvent::EditConfirm {
                delivery,
                reverted,
                prompt,
                ids,
                now,
            } => self.confirm(delivery, reverted, prompt, ids, rows, base_rows, now),
            QueueEvent::ReorderRequested {
                ids,
                reverted,
                rows: current,
                now,
            } => self.reorder(ids, reverted, current, base_rows, now),
            QueueEvent::FirstRequested {
                id,
                after,
                reverted,
                force,
                now,
            } => self.first(id, after, reverted, force, rows, base_rows, now),
            QueueEvent::Requested { operation, now } => {
                self.request(operation, rows, base_rows, now)
            }
            QueueEvent::UndoRequested {
                id,
                text,
                files,
                shell,
                now,
            } => {
                if !matches!(self.state, QueueState::Idle)
                    || !rows.iter().any(|r| r.id == id && !r.pending)
                {
                    return Vec::new();
                }
                if shell {
                    return vec![QueueEffect::UndoShell];
                }
                self.enqueue(QueueOperation::Undo { id, text, files }, base_rows, now)
            }
            QueueEvent::Moved { attempt, moved } => {
                if let Some(QueueOperation::Edit(e)) = self.current_mut(attempt) {
                    e.moved = moved;
                } else if let Some(QueueOperation::Reorder { moved: m, .. }) =
                    self.current_mut(attempt)
                {
                    *m = moved;
                }
                Vec::new()
            }
            QueueEvent::Admitted { attempt } => {
                if let Some(QueueOperation::Edit(e)) = self.current_mut(attempt) {
                    e.admitted = true;
                }
                Vec::new()
            }
            QueueEvent::Succeeded { attempt, now } => self.succeeded(attempt, base_rows, now),
            QueueEvent::Failed {
                attempt,
                hidden,
                why,
                now,
            } => self.failed(attempt, hidden, why, base_rows, now),
            QueueEvent::Tick { now, stage, hidden } => {
                self.gone.retain(|(_, expiry)| *expiry > now);
                self.doubt.take_if(|d| d.expiry <= now);
                let Some(attempt) = self
                    .active()
                    .filter(|a| a.due.is_some_and(|d| now + 1e-9 >= d))
                    .map(|a| a.attempt)
                else {
                    return Vec::new();
                };
                if stage == QueueStage::Committed {
                    if let QueueState::Mutating { active, .. }
                    | QueueState::EditingWhileMutating { active, .. } = &mut self.state
                    {
                        active.due = None;
                    }
                    return Vec::new();
                }
                let mut effects = vec![QueueEffect::Abort { attempt }];
                effects.extend(if stage == QueueStage::Settled {
                    self.succeeded(attempt, base_rows, now)
                } else {
                    self.failed(attempt, hidden, Some("TimedOut".into()), base_rows, now)
                });
                effects
            }
        }
    }

    fn current_mut(&mut self, attempt: Attempt) -> Option<&mut QueueOperation> {
        match &mut self.state {
            QueueState::Mutating { active, .. }
            | QueueState::EditingWhileMutating { active, .. }
                if active.attempt == attempt =>
            {
                Some(&mut active.operation)
            }
            _ => None,
        }
    }

    fn synced(&mut self, ids: &[String], show: Option<&str>) -> Vec<QueueEffect> {
        self.gone
            .retain(|(g, _)| ids.contains(g) && show != Some(g.as_str()));
        let chains = self.moved();
        let reaches = |start: &str| {
            let mut at = start;
            for _ in 0..chains.len() {
                match chains.iter().find(|(o, _)| o == at) {
                    Some((_, next)) if ids.contains(next) => return true,
                    Some((_, next)) => at = next,
                    None => return false,
                }
            }
            false
        };
        let kept: Vec<(String, String)> = self
            .moved
            .iter()
            .filter(|(_, next)| ids.contains(next) || reaches(next))
            .cloned()
            .collect();
        self.moved = kept;
        let Some(edit) = self.edit().filter(|e| !ids.contains(&e.id)) else {
            return Vec::new();
        };
        let keep = Some(edit.loaded.clone());
        let Some(edit) = self.close_edit() else {
            return Vec::new();
        };
        vec![QueueEffect::Restore {
            stash: edit.stash,
            focus: true,
            keep,
        }]
    }

    fn start_edit(
        &mut self,
        id: String,
        reverted: bool,
        draft: Draft,
        loaded: Draft,
        rows: &[QueueRow],
    ) -> Vec<QueueEffect> {
        if self.active().is_some_and(|a| !a.operation.concurrent())
            || !rows.iter().any(|r| r.id == id && !r.pending)
        {
            return Vec::new();
        }
        if reverted {
            return vec![QueueEffect::Reverted];
        }
        if self.editing() == Some(id.as_str()) {
            return Vec::new();
        }
        let stash = self.edit().map_or(draft, |e| e.stash.clone());
        let edit = Edit {
            id,
            loaded: loaded.clone(),
            stash,
        };
        self.state = match std::mem::take(&mut self.state) {
            QueueState::Idle | QueueState::Editing { .. } => QueueState::Editing { edit },
            QueueState::Mutating { active, pending }
            | QueueState::EditingWhileMutating {
                active, pending, ..
            } => QueueState::EditingWhileMutating {
                edit,
                active,
                pending,
            },
        };
        vec![QueueEffect::Load(loaded)]
    }

    fn close_edit(&mut self) -> Option<Edit> {
        let (edit, next) = match std::mem::take(&mut self.state) {
            QueueState::Editing { edit } => (edit, QueueState::Idle),
            QueueState::EditingWhileMutating {
                edit,
                active,
                pending,
            } => (edit, QueueState::Mutating { active, pending }),
            other => {
                self.state = other;
                return None;
            }
        };
        self.state = next;
        Some(edit)
    }

    #[allow(clippy::too_many_arguments)]
    fn confirm(
        &mut self,
        delivery: Delivery,
        reverted: bool,
        prompt: Draft,
        ids: Vec<String>,
        rows: &[QueueRow],
        base_rows: &[QueueRow],
        now: f64,
    ) -> Vec<QueueEffect> {
        let Some(edit) = self.edit().cloned() else {
            return Vec::new();
        };
        if reverted {
            return vec![QueueEffect::Reverted];
        }
        self.close_edit();
        let mut effects = vec![QueueEffect::Restore {
            stash: edit.stash.clone(),
            focus: true,
            keep: None,
        }];
        if prompt.is_empty() {
            return effects;
        }
        let pristine =
            prompt.text.trim() == edit.loaded.text.trim() && prompt.files == edit.loaded.files;
        if pristine && delivery == Delivery::Queue {
            return effects;
        }
        if pristine {
            effects.extend(self.enqueue(QueueOperation::Steer { id: edit.id }, base_rows, now));
            return effects;
        }
        let position = rows.iter().position(|r| r.id == edit.id);
        let after: Vec<&QueueRow> = match (delivery, position) {
            (Delivery::Queue, Some(at)) => rows[at + 1..].iter().collect(),
            _ => Vec::new(),
        };
        let moved = std::iter::once(edit.id.clone())
            .chain(after.iter().map(|r| r.id.clone()))
            .zip(ids)
            .collect();
        let text = prompt.text.trim().to_owned();
        let files = prompt.files.len();
        let op = EditOp {
            original: edit.id,
            delivery,
            prompt,
            text,
            files,
            moved,
            admitted: false,
        };
        effects.extend(self.enqueue(QueueOperation::Edit(Box::new(op)), base_rows, now));
        effects
    }

    fn reorder(
        &mut self,
        ids: Vec<String>,
        reverted: bool,
        current: Vec<QueueRow>,
        base_rows: &[QueueRow],
        now: f64,
    ) -> Vec<QueueEffect> {
        if !matches!(self.state, QueueState::Idle | QueueState::Editing { .. }) {
            return Vec::new();
        }
        if reverted {
            return vec![QueueEffect::Reverted];
        }
        let rows: Vec<QueueRow> = ids
            .iter()
            .filter_map(|id| current.iter().find(|r| r.id == *id).cloned())
            .collect();
        if rows.is_empty() {
            return Vec::new();
        }
        self.enqueue(
            QueueOperation::Reorder {
                kind: ReorderKind::Exact(ids),
                rows,
                moved: Vec::new(),
            },
            base_rows,
            now,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn first(
        &mut self,
        id: String,
        after: Vec<String>,
        reverted: bool,
        force: bool,
        rows: &[QueueRow],
        base_rows: &[QueueRow],
        now: f64,
    ) -> Vec<QueueEffect> {
        if reverted {
            return vec![QueueEffect::Reverted];
        }
        if !force
            && rows
                .iter()
                .position(|r| r.id == id)
                .is_none_or(|pos| pos == after_index(rows, &id, &after))
        {
            return Vec::new();
        }
        self.enqueue(QueueOperation::First { id, after }, base_rows, now)
    }

    fn request(
        &mut self,
        operation: QueueOperation,
        rows: &[QueueRow],
        base_rows: &[QueueRow],
        now: f64,
    ) -> Vec<QueueEffect> {
        let strip = matches!(
            operation,
            QueueOperation::Steer { .. } | QueueOperation::Remove { .. }
        );
        if (strip
            && (!rows.iter().any(|r| r.id == operation.id() && !r.pending)
                || self.gone.iter().any(|(g, _)| g == operation.id())))
            || self.acting(operation.id())
        {
            return Vec::new();
        }
        let mut effects = Vec::new();
        if self.editing() == Some(operation.id())
            && let Some(edit) = self.close_edit()
        {
            effects.push(QueueEffect::Restore {
                stash: edit.stash,
                focus: true,
                keep: None,
            });
        }
        effects.extend(self.enqueue(operation, base_rows, now));
        effects
    }

    fn enqueue(
        &mut self,
        operation: QueueOperation,
        base_rows: &[QueueRow],
        now: f64,
    ) -> Vec<QueueEffect> {
        match &mut self.state {
            QueueState::Mutating { pending, .. }
            | QueueState::EditingWhileMutating { pending, .. } => {
                pending.push(operation);
                Vec::new()
            }
            QueueState::Idle | QueueState::Editing { .. } => {
                self.start(operation, Vec::new(), base_rows, now)
            }
        }
    }

    fn start(
        &mut self,
        operation: QueueOperation,
        pending: Vec<QueueOperation>,
        base_rows: &[QueueRow],
        now: f64,
    ) -> Vec<QueueEffect> {
        let operation = activate_first(operation, base_rows);
        self.doubt.take_if(|d| d.id == operation.id());
        let attempt = self.seq.next_attempt();
        let due = Some(now + MUTATION_TIMEOUT_SECS);
        let concurrent = operation.concurrent();
        let active = QueueActive {
            attempt,
            operation: operation.clone(),
            due,
        };
        let mut effects = Vec::new();
        self.state = match std::mem::take(&mut self.state) {
            QueueState::Editing { edit } | QueueState::EditingWhileMutating { edit, .. }
                if concurrent =>
            {
                QueueState::EditingWhileMutating {
                    edit,
                    active,
                    pending,
                }
            }
            QueueState::Editing { edit } | QueueState::EditingWhileMutating { edit, .. } => {
                effects.push(QueueEffect::Restore {
                    stash: edit.stash,
                    focus: true,
                    keep: Some(edit.loaded),
                });
                QueueState::Mutating { active, pending }
            }
            QueueState::Idle | QueueState::Mutating { .. } => {
                QueueState::Mutating { active, pending }
            }
        };
        effects.push(QueueEffect::Run { attempt, operation });
        effects
    }

    fn succeeded(
        &mut self,
        attempt: Attempt,
        base_rows: &[QueueRow],
        now: f64,
    ) -> Vec<QueueEffect> {
        let Some(active) = self.active().filter(|a| a.attempt == attempt).cloned() else {
            return Vec::new();
        };
        let confirmed: Vec<String> = match &active.operation {
            QueueOperation::Steer { id }
            | QueueOperation::Remove { id }
            | QueueOperation::Undo { id, .. } => vec![id.clone()],
            QueueOperation::Edit(e) => e.moved.iter().map(|(o, _)| o.clone()).collect(),
            QueueOperation::Reorder { moved, .. } => moved.iter().map(|(o, _)| o.clone()).collect(),
            QueueOperation::Requeue { id } => {
                self.gone.retain(|(g, _)| g != id);
                Vec::new()
            }
            QueueOperation::Delete { .. } | QueueOperation::First { .. } => Vec::new(),
        };
        self.hide(confirmed, now);
        let moved = active.operation.moved().to_vec();
        self.moved.extend(moved.iter().cloned());
        let mut effects = self.advance(&moved, base_rows, now);
        if let QueueOperation::Undo { text, files, .. } = active.operation {
            effects.push(QueueEffect::Merge { text, files });
        }
        effects
    }

    fn failed(
        &mut self,
        attempt: Attempt,
        hidden: Vec<String>,
        why: Option<String>,
        base_rows: &[QueueRow],
        now: f64,
    ) -> Vec<QueueEffect> {
        let Some(active) = self.active().filter(|a| a.attempt == attempt).cloned() else {
            return Vec::new();
        };
        self.hide(hidden, now);
        let mut effects = vec![QueueEffect::Failed(why)];
        let returned = match active.operation {
            QueueOperation::Edit(e) if !e.admitted => Some(e.prompt),
            QueueOperation::Undo { id, text, files } => {
                self.doubt = Some(Undone {
                    id,
                    text,
                    files,
                    expiry: now + UNDO_DOUBT_SECS,
                });
                None
            }
            _ => None,
        };
        match (returned, &mut self.state) {
            (Some(prompt), QueueState::EditingWhileMutating { edit, .. }) => {
                merge_draft(&mut edit.stash, prompt);
            }
            (Some(prompt), _) => {
                effects.push(QueueEffect::Merge {
                    text: prompt.text,
                    files: prompt.files,
                });
            }
            (None, _) => {}
        }
        effects.extend(self.advance(&[], base_rows, now));
        effects
    }

    fn hide(&mut self, ids: Vec<String>, now: f64) {
        self.gone
            .extend(ids.into_iter().map(|id| (id, now + GONE_SECS)));
    }

    fn advance(
        &mut self,
        moved: &[(String, String)],
        base_rows: &[QueueRow],
        now: f64,
    ) -> Vec<QueueEffect> {
        let remap = |id: &mut String| {
            if let Some((_, next)) = moved.iter().find(|(o, _)| o == id) {
                id.clone_from(next);
            }
        };
        let (edit, pending) = match std::mem::take(&mut self.state) {
            QueueState::Mutating { pending, .. } => (None, pending),
            QueueState::EditingWhileMutating { edit, pending, .. } => (Some(edit), pending),
            other => {
                self.state = other;
                return Vec::new();
            }
        };
        let mut rest = pending.into_iter().map(|mut op| {
            match &mut op {
                QueueOperation::Steer { id }
                | QueueOperation::Remove { id }
                | QueueOperation::Requeue { id }
                | QueueOperation::Delete { id }
                | QueueOperation::Undo { id, .. } => remap(id),
                QueueOperation::First { id, after } => {
                    remap(id);
                    for a in after {
                        remap(a);
                    }
                }
                QueueOperation::Edit(e) => {
                    remap(&mut e.original);
                    for (old, _) in &mut e.moved {
                        remap(old);
                    }
                }
                QueueOperation::Reorder { .. } => {}
            }
            op
        });
        self.state = match &edit {
            Some(edit) => QueueState::Editing { edit: edit.clone() },
            None => QueueState::Idle,
        };
        match rest.next() {
            None => Vec::new(),
            Some(next) => self.start(next, rest.collect(), base_rows, now),
        }
    }
}

fn after_index(rows: &[QueueRow], id: &str, after: &[String]) -> usize {
    let mut at = 0;
    let mut k = 0;
    for r in rows {
        if r.id == id {
            continue;
        }
        k += 1;
        if after.iter().any(|a| a == &r.id) {
            at = k;
        }
    }
    at
}

fn activate_first(operation: QueueOperation, base_rows: &[QueueRow]) -> QueueOperation {
    let QueueOperation::First { id, after } = operation else {
        return operation;
    };
    let mut rows: Vec<QueueRow> = base_rows.iter().filter(|r| r.id != id).cloned().collect();
    if let Some(first) = base_rows.iter().find(|r| r.id == id).cloned() {
        let at = after_index(base_rows, &id, &after).min(rows.len());
        rows.insert(at, first);
    }
    QueueOperation::Reorder {
        kind: ReorderKind::First { id, after },
        rows,
        moved: Vec::new(),
    }
}

fn merge_draft(into: &mut Draft, prompt: Draft) {
    into.text = merged_text(&into.text, &prompt.text);
    into.caret = into.text.len();
    into.files.extend(prompt.files);
}

/// Ghép nội dung nháp bằng ngắt đoạn đôi nếu cả hai vế đều có chữ.
pub fn merged_text(draft: &str, prompt: &str) -> String {
    match (draft.trim_end().is_empty(), prompt.trim().is_empty()) {
        (true, _) => prompt.to_owned(),
        (false, true) => draft.to_owned(),
        (false, false) => format!("{}\n\n{prompt}", draft.trim_end()),
    }
}

// ============================================================================
// BƯỚC 5: WRITEBEHIND<K, V> PERSISTENCE (LUẬT DROP KHÔNG HỒI SINH & BACKOFF 64X)
// ============================================================================

/// Số mũ tối đa cho lùi lũy thừa (`2^6 = 64x` độ trễ cơ sở).
pub const MAX_RETRY_EXPONENT: u32 = 6;

/// Bản đồ giữ nguyên thứ tự chèn tất định thuần `std`, thay thế hoàn toàn `HashMap`/`IndexMap`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderedMap<K, V> {
    entries: Vec<(K, V)>,
}

impl<K, V> Default for OrderedMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> OrderedMap<K, V> {
    /// Tạo bản đồ rỗng.
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Số cặp khóa-giá trị hiện có.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Trả `true` khi rỗng.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Duyệt theo thứ tự chèn.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }

    /// Xóa mọi phần tử không thỏa mãn vị từ `keep`.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, &V) -> bool) {
        self.entries.retain(|(k, v)| keep(k, v));
    }
}

impl<K: Eq, V> OrderedMap<K, V> {
    /// Chèn hoặc cập nhật giá trị tại chỗ giữ nguyên vị trí khóa đã tồn tại.
    pub fn insert(&mut self, key: K, value: V) {
        if let Some((_, slot)) = self.entries.iter_mut().find(|(k, _)| *k == key) {
            *slot = value;
        } else {
            self.entries.push((key, value));
        }
    }

    /// Tra cứu theo khóa.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Gộp `other` vào `self`; các khóa trùng bên `other` sẽ ghi đè.
    pub fn extend_from(&mut self, other: Self) {
        for (k, v) in other.entries {
            self.insert(k, v);
        }
    }
}

/// Vị từ quyết định khóa/giá trị nào bị loại bỏ bởi [`WriteBehindEvent::Drop`].
pub type DropPredicate<K, V> = Box<dyn Fn(&K, &V) -> bool>;

/// Bốn trạng thái tường minh của bộ đệm ghi trễ [`WriteBehind`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum WriteBehindState<K, V> {
    #[default]
    Idle,
    Scheduled {
        pending: OrderedMap<K, V>,
        attempt: Attempt,
        failures: u32,
    },
    Flushing {
        in_flight: OrderedMap<K, V>,
        /// Dữ liệu ghi mới trong lúc đang xả đĩa; luôn thắng `in_flight` nếu có lỗi ghi.
        queued: OrderedMap<K, V>,
        attempt: Attempt,
        failures: u32,
        closing: bool,
    },
    Closed,
}

/// Sự kiện đầu vào của máy bền vững [`WriteBehind`].
pub enum WriteBehindEvent<K, V> {
    Set {
        key: K,
        value: V,
    },
    /// Quét sạch cả bộ đệm đang chờ lẫn đang xả đĩa để khóa đã xóa không bao giờ hồi sinh.
    Drop(DropPredicate<K, V>),
    TimerFired {
        attempt: Attempt,
    },
    FlushRequested,
    CloseRequested,
    WriteSucceeded {
        attempt: Attempt,
    },
    WriteFailed {
        attempt: Attempt,
        error: String,
    },
}

/// Hiệu ứng phụ phát ra bởi [`step_write_behind`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteBehindEffect<K, V> {
    ArmTimer {
        attempt: Attempt,
        delay_ms: u64,
    },
    CancelTimer,
    WriteBatch {
        attempt: Attempt,
        batch: OrderedMap<K, V>,
    },
    ReportError(String),
    RejectClosed,
}

/// Bộ máy bền vững `WriteBehind<K, V>` đóng gói trạng thái cùng đồng hồ phát thẻ [`Seq`].
#[derive(Clone, Debug)]
pub struct WriteBehind<K, V> {
    seq: Seq,
    state: WriteBehindState<K, V>,
    base_delay_ms: u64,
}

impl<K: Eq + Clone, V: Clone> WriteBehind<K, V> {
    /// Tạo máy ghi trễ mới với độ trễ cơ sở `base_delay_ms`.
    pub const fn new(base_delay_ms: u64) -> Self {
        Self {
            seq: Seq::new(),
            state: WriteBehindState::Idle,
            base_delay_ms,
        }
    }

    /// Tham chiếu trạng thái hiện tại.
    pub fn state(&self) -> &WriteBehindState<K, V> {
        &self.state
    }

    /// Trả `true` nếu bộ đệm đã đóng hoặc đang chờ đóng sau lượt xả cuối.
    pub fn is_closed(&self) -> bool {
        matches!(
            self.state,
            WriteBehindState::Closed | WriteBehindState::Flushing { closing: true, .. }
        )
    }

    /// Trả `true` nếu còn dữ liệu chưa xả xong.
    pub fn has_pending(&self) -> bool {
        match &self.state {
            WriteBehindState::Scheduled { pending, .. } => !pending.is_empty(),
            WriteBehindState::Flushing {
                in_flight, queued, ..
            } => !in_flight.is_empty() || !queued.is_empty(),
            WriteBehindState::Idle | WriteBehindState::Closed => false,
        }
    }

    /// Chuyển trạng thái qua [`step_write_behind`].
    pub fn step(&mut self, event: WriteBehindEvent<K, V>) -> Vec<WriteBehindEffect<K, V>> {
        step_write_behind(&mut self.seq, &mut self.state, event, self.base_delay_ms)
    }
}

/// Hàm chuyển trạng thái thuần túy cho [`WriteBehindState`].
pub fn step_write_behind<K: Eq + Clone, V: Clone>(
    seq: &mut Seq,
    state: &mut WriteBehindState<K, V>,
    event: WriteBehindEvent<K, V>,
    delay_ms: u64,
) -> Vec<WriteBehindEffect<K, V>> {
    match std::mem::take(state) {
        WriteBehindState::Closed => {
            *state = WriteBehindState::Closed;
            match event {
                WriteBehindEvent::Set { .. } => vec![WriteBehindEffect::RejectClosed],
                _ => Vec::new(),
            }
        }
        WriteBehindState::Idle => match event {
            WriteBehindEvent::CloseRequested => {
                *state = WriteBehindState::Closed;
                Vec::new()
            }
            WriteBehindEvent::Set { key, value } => {
                let attempt = seq.next_attempt();
                let mut pending = OrderedMap::new();
                pending.insert(key, value);
                *state = WriteBehindState::Scheduled {
                    pending,
                    attempt,
                    failures: 0,
                };
                vec![WriteBehindEffect::ArmTimer { attempt, delay_ms }]
            }
            _ => Vec::new(),
        },
        WriteBehindState::Scheduled {
            pending,
            attempt,
            failures,
        } => step_scheduled(seq, state, pending, attempt, failures, event),
        WriteBehindState::Flushing {
            in_flight,
            queued,
            attempt,
            failures,
            closing,
        } => step_flushing(
            seq,
            state,
            FlushingCtx {
                in_flight,
                queued,
                attempt,
                failures,
                closing,
            },
            event,
            delay_ms,
        ),
    }
}

fn step_scheduled<K: Eq + Clone, V: Clone>(
    seq: &mut Seq,
    state: &mut WriteBehindState<K, V>,
    mut pending: OrderedMap<K, V>,
    attempt: Attempt,
    failures: u32,
    event: WriteBehindEvent<K, V>,
) -> Vec<WriteBehindEffect<K, V>> {
    match event {
        WriteBehindEvent::Set { key, value } => {
            pending.insert(key, value);
            *state = WriteBehindState::Scheduled {
                pending,
                attempt,
                failures,
            };
            Vec::new()
        }
        WriteBehindEvent::Drop(pred) => {
            pending.retain(|k, v| !pred(k, v));
            if pending.is_empty() {
                *state = WriteBehindState::Idle;
                return vec![WriteBehindEffect::CancelTimer];
            }
            *state = WriteBehindState::Scheduled {
                pending,
                attempt,
                failures,
            };
            Vec::new()
        }
        WriteBehindEvent::TimerFired { attempt: fired } if fired != attempt => {
            *state = WriteBehindState::Scheduled {
                pending,
                attempt,
                failures,
            };
            Vec::new()
        }
        e @ (WriteBehindEvent::TimerFired { .. }
        | WriteBehindEvent::FlushRequested
        | WriteBehindEvent::CloseRequested) => {
            let next_attempt = seq.next_attempt();
            let batch = pending.clone();
            let closing = matches!(e, WriteBehindEvent::CloseRequested);
            *state = WriteBehindState::Flushing {
                in_flight: pending,
                queued: OrderedMap::new(),
                attempt: next_attempt,
                failures,
                closing,
            };
            vec![
                WriteBehindEffect::CancelTimer,
                WriteBehindEffect::WriteBatch {
                    attempt: next_attempt,
                    batch,
                },
            ]
        }
        _ => {
            *state = WriteBehindState::Scheduled {
                pending,
                attempt,
                failures,
            };
            Vec::new()
        }
    }
}

struct FlushingCtx<K, V> {
    in_flight: OrderedMap<K, V>,
    queued: OrderedMap<K, V>,
    attempt: Attempt,
    failures: u32,
    closing: bool,
}

impl<K, V> FlushingCtx<K, V> {
    fn into_state(self) -> WriteBehindState<K, V> {
        WriteBehindState::Flushing {
            in_flight: self.in_flight,
            queued: self.queued,
            attempt: self.attempt,
            failures: self.failures,
            closing: self.closing,
        }
    }
}

fn step_flushing<K: Eq + Clone, V: Clone>(
    seq: &mut Seq,
    state: &mut WriteBehindState<K, V>,
    mut ctx: FlushingCtx<K, V>,
    event: WriteBehindEvent<K, V>,
    delay_ms: u64,
) -> Vec<WriteBehindEffect<K, V>> {
    match event {
        WriteBehindEvent::Set { key, value } => {
            if ctx.closing {
                *state = ctx.into_state();
                return vec![WriteBehindEffect::RejectClosed];
            }
            ctx.queued.insert(key, value);
            *state = ctx.into_state();
            Vec::new()
        }
        WriteBehindEvent::Drop(pred) => {
            ctx.in_flight.retain(|k, v| !pred(k, v));
            ctx.queued.retain(|k, v| !pred(k, v));
            *state = ctx.into_state();
            Vec::new()
        }
        WriteBehindEvent::CloseRequested => {
            ctx.closing = true;
            *state = ctx.into_state();
            Vec::new()
        }
        WriteBehindEvent::WriteSucceeded { attempt } if attempt == ctx.attempt => {
            if ctx.closing {
                *state = WriteBehindState::Closed;
                return Vec::new();
            }
            if ctx.queued.is_empty() {
                *state = WriteBehindState::Idle;
                return Vec::new();
            }
            let next_attempt = seq.next_attempt();
            *state = WriteBehindState::Scheduled {
                pending: ctx.queued,
                attempt: next_attempt,
                failures: 0,
            };
            vec![WriteBehindEffect::ArmTimer {
                attempt: next_attempt,
                delay_ms,
            }]
        }
        WriteBehindEvent::WriteFailed { attempt, error } if attempt == ctx.attempt => {
            let report = WriteBehindEffect::ReportError(error);
            if ctx.closing {
                *state = WriteBehindState::Closed;
                return vec![report];
            }
            let mut pending = ctx.in_flight;
            pending.extend_from(ctx.queued);
            if pending.is_empty() {
                *state = WriteBehindState::Idle;
                return vec![report];
            }
            let next_attempt = seq.next_attempt();
            let backoff = delay_ms.saturating_mul(1u64 << ctx.failures.min(MAX_RETRY_EXPONENT));
            *state = WriteBehindState::Scheduled {
                pending,
                attempt: next_attempt,
                failures: ctx.failures + 1,
            };
            vec![
                WriteBehindEffect::ArmTimer {
                    attempt: next_attempt,
                    delay_ms: backoff,
                },
                report,
            ]
        }
        _ => {
            *state = ctx.into_state();
            Vec::new()
        }
    }
}

// ============================================================================
// BƯỚC 6: MINI-RUNE-PARTS — DSL UI SINH, BUDGETPROFILE & CATAMORPHISM FOLD
// ============================================================================

/// Quy tắc con hợp lệ của một thành phần trong [`CATALOG`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kids {
    /// Thành phần lá: không được phép chứa con thụt lề bên dưới.
    None,
    /// Vùng chứa tổng quát: chấp nhận mọi thành phần khác.
    Any,
    /// Chỉ chấp nhận danh sách tên thành phần được liệt kê tường minh.
    Only(&'static [&'static str]),
}

/// Đặc tả một thành phần khai báo trong `mini-rune-parts`.
#[derive(Debug)]
pub struct PartSpec {
    pub name: &'static str,
    pub syntax: &'static str,
    pub about: &'static str,
    pub kids: Kids,
    pub example: &'static str,
}

impl PartSpec {
    /// Trả `true` nếu thành phần là vùng chứa tổng quát tính vào độ sâu khung.
    pub fn is_container(&self) -> bool {
        self.kids == Kids::Any
    }
}

/// Danh mục 18 thành phần chuẩn khớp `crates/rune-parts/src/catalog.rs`.
pub static CATALOG: &[PartSpec] = &[
    PartSpec {
        name: "row",
        syntax: "row",
        about: "các con xếp ngang; tự xếp dọc trên màn hình hẹp",
        kids: Kids::Any,
        example: "row\n  box Trước\n    text Một ngữ pháp\n  arrow\n  box Sau\n    text Một outline",
    },
    PartSpec {
        name: "col",
        syntax: "col",
        about: "các con xếp dọc như một cột của hàng",
        kids: Kids::Any,
        example: "row\n  col\n    title Trái\n    text Nội dung trái\n  col\n    title Phải\n    text Nội dung phải",
    },
    PartSpec {
        name: "box",
        syntax: "box [Tiêu đề]",
        about: "khung nền nhẹ kèm nhãn tiêu đề",
        kids: Kids::Any,
        example: "box Trạng thái\n  item {done} Parser · đã xong\n  item {working} Views · đang dựng",
    },
    PartSpec {
        name: "screen",
        syntax: "screen [Tiêu đề]",
        about: "khung cửa sổ desktop bao quanh các con",
        kids: Kids::Any,
        example: "screen Cài đặt\n  title Micro\n  toggle {on} Bỏ qua micro khi gập máy",
    },
    PartSpec {
        name: "phone",
        syntax: "phone [Tiêu đề]",
        about: "khung hình điện thoại bao quanh hội thoại",
        kids: Kids::Any,
        example: "phone Điện thoại\n  from Trạm\n  say Minh {voice}: lọc danh sách\n  field Tin nhắn",
    },
    PartSpec {
        name: "arrow",
        syntax: "arrow",
        about: "mũi tên nối từ phần tử trước tới phần tử sau",
        kids: Kids::None,
        example: "row\n  box Tác tử\n  arrow\n  box Hạt nhân",
    },
    PartSpec {
        name: "title",
        syntax: "title Nội dung",
        about: "tiêu đề ngắn bên trong một khung",
        kids: Kids::None,
        example: "box\n  title Phiên làm việc",
    },
    PartSpec {
        name: "text",
        syntax: "text Nội dung",
        about: "một câu văn bản mô tả",
        kids: Kids::None,
        example: "box\n  text Máy chủ cục bộ đang phản hồi bình thường.",
    },
    PartSpec {
        name: "item",
        syntax: "item [{tone}] Nhãn [· chi tiết]",
        about: "một dòng kèm dấu sắc thái và chi tiết phụ",
        kids: Kids::None,
        example: "box\n  item {done} Kernel · sẵn sàng\n  item {risk} Kết nối · chậm",
    },
    PartSpec {
        name: "kv",
        syntax: "kv Nhãn: [{tone}] giá trị [· chi tiết]",
        about: "cặp khóa và giá trị căn thẳng hàng",
        kids: Kids::None,
        example: "box\n  kv Trạng thái: {proposal} Đang chờ duyệt · v1\n  kv Chủ sở hữu: #115",
    },
    PartSpec {
        name: "say",
        syntax: "say Ai [{cách}]: lời thoại",
        about: "một lượt hội thoại; chỉ nhận con `tools`",
        kids: Kids::Only(&["tools"]),
        example: "screen Hội thoại\n  say Người dùng: kiểm tra trạng thái\n  say build {rune}: Đã xong.\n    tools kernel, drive",
    },
    PartSpec {
        name: "tools",
        syntax: "tools a, b",
        about: "danh sách công cụ được lượt hội thoại phía trên gọi",
        kids: Kids::None,
        example: "screen\n  say build: Xong.\n    tools kernel, drive",
    },
    PartSpec {
        name: "from",
        syntax: "from Tên",
        about: "tiêu đề người gửi của luồng tin trên khung phone",
        kids: Kids::None,
        example: "phone\n  from Điều phối",
    },
    PartSpec {
        name: "toggle",
        syntax: "toggle {on|off} Nhãn",
        about: "công tắc bật/tắt kèm nhãn mô tả",
        kids: Kids::None,
        example: "screen Cài đặt\n  toggle {on} Bật kiểm tra trước\n  toggle {off} Tự động gập thanh bên",
    },
    PartSpec {
        name: "button",
        syntax: "button [{primary}] Nhãn",
        about: "nút bấm dạng viên thuốc",
        kids: Kids::None,
        example: "box\n  button {primary} Xuất bản\n  button Hủy",
    },
    PartSpec {
        name: "field",
        syntax: "field [Gợi ý nhập]",
        about: "ô nhập liệu kèm chữ gợi ý",
        kids: Kids::None,
        example: "phone\n  field Nhập lệnh...",
    },
    PartSpec {
        name: "chips",
        syntax: "chips a, b, c",
        about: "các thẻ nhãn nhỏ xếp thành hàng",
        kids: Kids::None,
        example: "box\n  chips rust, kahn, fp",
    },
    PartSpec {
        name: "rule",
        syntax: "rule",
        about: "đường kẻ mảnh phân tách các thành phần con",
        kids: Kids::None,
        example: "box\n  text Phần trên\n  rule\n  text Phần dưới",
    },
];

/// Tra cứu đặc tả phần tử theo tên trong [`CATALOG`].
pub fn part_spec(name: &str) -> Option<&'static PartSpec> {
    CATALOG.iter().find(|s| s.name == name)
}

/// Tạo tài liệu hướng dẫn cú pháp DSL UI cho tác tử (toàn bộ hoặc một thành phần).
pub fn catalog_docs(part: Option<&str>) -> Result<String, String> {
    let list: Vec<&PartSpec> =
        match part {
            Some(name) => vec![part_spec(name).ok_or_else(|| {
                format!("không có thành phần `{name}`; hợp lệ: {}", catalog_names())
            })?],
            None => CATALOG.iter().collect(),
        };
    let mut out = String::new();
    if part.is_none() {
        out.push_str("Mỗi dòng bắt đầu bằng tên thành phần; con thụt lề 2 dấu cách.\n");
    }
    let width = list.iter().map(|s| s.syntax.len()).max().unwrap_or(0);
    for spec in &list {
        out.push_str(&format!("{:<width$}  {}\n", spec.syntax, spec.about));
    }
    Ok(out)
}

fn catalog_names() -> String {
    CATALOG
        .iter()
        .map(|s| s.name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Sắc thái ngữ nghĩa suy ra từ thẻ `{word}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Done,
    Risk,
    Proposal,
    Working,
    Accent,
    Quiet,
}

impl Tone {
    /// Ánh xạ từ khóa `{tone}` sang nhóm màu ngữ nghĩa chuẩn.
    pub fn of(word: &str) -> Self {
        let w = word.trim().to_lowercase();
        let any = |xs: &[&str]| {
            xs.iter().any(|x| {
                if x.len() < 4 {
                    w == *x
                } else {
                    w.starts_with(x)
                }
            })
        };
        if any(&[
            "done", "ship", "merged", "after", "works", "pass", "fixed", "live", "landed", "built",
            "ok", "yes", "on",
        ]) {
            Self::Done
        } else if any(&[
            "risk", "blocked", "broken", "bug", "bugs", "fail", "error", "warning", "danger",
            "revert", "no",
        ]) {
            Self::Risk
        } else if any(&[
            "proposal", "proposed", "hold", "draft", "plan", "next", "pending", "waiting", "todo",
            "review", "decide",
        ]) {
            Self::Proposal
        } else if any(&["working", "running", "in progress", "building"]) {
            Self::Working
        } else if any(&["accent", "primary", "pick", "recommended"]) {
            Self::Accent
        } else {
            Self::Quiet
        }
    }

    fn as_slug(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Risk => "risk",
            Self::Proposal => "proposal",
            Self::Working => "working",
            Self::Accent => "accent",
            Self::Quiet => "quiet",
        }
    }

    fn ansi_prefix(self) -> &'static str {
        match self {
            Self::Done => "\x1b[32m",
            Self::Risk => "\x1b[31m",
            Self::Proposal => "\x1b[33m",
            Self::Working => "\x1b[36m",
            Self::Accent => "\x1b[35m",
            Self::Quiet => "\x1b[90m",
        }
    }
}

/// Dữ liệu đã phân tích của một dòng thành phần trong outline UI.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UiPart {
    pub name: String,
    pub tone: Option<String>,
    pub key: String,
    pub text: String,
    pub detail: String,
}

/// Một nút trên cây AST của DSL `mini-rune-parts`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiNode {
    pub part: UiPart,
    pub line: usize,
    pub indent: usize,
    pub hash: u64,
    pub kids: Vec<UiNode>,
}

impl UiNode {
    /// Tra đặc tả tương ứng trong [`CATALOG`].
    pub fn spec(&self) -> Option<&'static PartSpec> {
        part_spec(&self.part.name)
    }

    /// Khóa ổn định theo số dòng nguồn `L{line}`.
    pub fn key(&self) -> String {
        format!("L{}", self.line)
    }

    /// Toàn bộ từ ngữ hiển thị của dòng (dùng để đếm ngân sách và xuất văn bản thuần).
    pub fn words(&self) -> String {
        let p = &self.part;
        let mut out = match (p.key.is_empty(), p.text.is_empty()) {
            (false, false) => format!("{}: {}", p.key, p.text),
            (false, true) => p.key.clone(),
            _ => p.text.clone(),
        };
        if !p.detail.is_empty() {
            out.push_str(" · ");
            out.push_str(&p.detail);
        }
        out
    }
}

/// Một khối nội dung tách được từ ghi chú hoặc phản hồi chat có chứa fence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteBlock {
    Prose {
        line: usize,
        text: String,
    },
    Ui {
        line: usize,
        src: String,
        nodes: Vec<UiNode>,
        open: bool,
    },
    Fence {
        line: usize,
        lang: String,
        body: String,
        open: bool,
    },
}

fn tone_prefix(s: &str) -> (Option<String>, &str) {
    let Some(rest) = s.strip_prefix('{') else {
        return (None, s);
    };
    match rest.split_once('}') {
        Some((w, after)) if !w.trim().is_empty() && w.len() <= 32 && !w.contains('{') => {
            (Some(w.trim().to_owned()), after.trim_start())
        }
        _ => (None, s),
    }
}

fn split_detail(s: &str) -> (String, String) {
    match s.split_once(" · ") {
        Some((t, d)) => (t.trim().to_owned(), d.trim().to_owned()),
        None => (s.trim().to_owned(), String::new()),
    }
}

fn parse_part(line: &str) -> UiPart {
    let line = line.trim();
    let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    let mut p = UiPart {
        name: name.to_owned(),
        ..UiPart::default()
    };
    match name {
        "say" => {
            let (head, words) = match rest.split_once(": ") {
                Some((h, w)) => (h, w),
                None => match rest.strip_suffix(':') {
                    Some(h) => (h, ""),
                    None => ("", rest),
                },
            };
            let (who, how) = match head.split_once('{') {
                Some((who, how)) => (
                    who.trim(),
                    Some(how.trim_end().trim_end_matches('}').trim().to_owned()),
                ),
                None => (head.trim(), None),
            };
            p.key = who.to_owned();
            p.tone = how.filter(|h| !h.is_empty());
            p.text = words.trim().to_owned();
        }
        "kv" => {
            let (label, value) = rest.split_once(':').unwrap_or((rest, ""));
            let (tone, value) = tone_prefix(value.trim());
            p.key = label.trim().to_owned();
            p.tone = tone;
            (p.text, p.detail) = split_detail(value);
        }
        "chips" | "tools" => p.text = rest.to_owned(),
        _ => {
            let (tone, rest) = tone_prefix(rest);
            p.tone = tone;
            (p.text, p.detail) = split_detail(rest);
        }
    }
    p
}

fn fnv1a_hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn indent_of(line: &str) -> usize {
    line.chars()
        .take_while(|c| c.is_whitespace())
        .map(|c| if c == '\t' { 2 } else { 1 })
        .sum()
}

/// Phân tích chuỗi outline thụt lề 2 dấu cách thành cây `Vec<UiNode>` (không bao giờ panic).
pub fn parse_outline(src: &str) -> Vec<UiNode> {
    let lines: Vec<(usize, usize, &str)> = src
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| (i + 1, indent_of(l), l))
        .collect();
    fn take(lines: &[(usize, usize, &str)], at: &mut usize, depth: usize) -> Vec<UiNode> {
        let mut out = Vec::new();
        while let Some(&(line, indent, raw)) = lines.get(*at).filter(|l| l.1 >= depth) {
            *at += 1;
            let kids = match lines.get(*at) {
                Some(&(_, next, _)) if next > indent => take(lines, at, next),
                _ => Vec::new(),
            };
            out.push(UiNode {
                part: parse_part(raw),
                line,
                indent,
                hash: fnv1a_hash(raw),
                kids,
            });
        }
        out
    }
    take(&lines, &mut 0, 0)
}

fn fence_open(line: &str) -> Option<(char, usize, &str)> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let c = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let n = t.chars().take_while(|&x| x == c).count();
    let info = t[n..].trim();
    (n >= 3 && !(c == '`' && info.contains('`'))).then_some((c, n, info))
}

fn fence_close(line: &str, c: char, n: usize) -> bool {
    let t = line.trim();
    line.len() - line.trim_start_matches(' ').len() <= 3
        && t.len() >= n
        && t.chars().all(|x| x == c)
}

/// Tách văn bản hỗn hợp thành các khối `Prose`, `Ui` và `Fence`.
pub fn parse_note(src: &str, streaming: bool) -> Vec<NoteBlock> {
    let mut lines: Vec<&str> = src.split_inclusive('\n').collect();
    let partial = streaming && lines.last().is_some_and(|l| !l.ends_with('\n'));
    let tail = if partial { lines.pop() } else { None };

    let mut out = Vec::new();
    let mut prose = String::new();
    let mut prose_line = 1;
    let mut i = 0;
    while i < lines.len() {
        let Some((c, n, info)) = fence_open(lines[i].trim_end_matches(['\n', '\r'])) else {
            if prose.is_empty() {
                prose_line = i + 1;
            }
            prose.push_str(lines[i]);
            i += 1;
            continue;
        };
        if !prose.trim().is_empty() {
            out.push(NoteBlock::Prose {
                line: prose_line,
                text: std::mem::take(&mut prose),
            });
        }
        let start = i + 1;
        let lang = info.split_whitespace().next().unwrap_or("").to_owned();
        let mut body = String::new();
        i += 1;
        let mut open = true;
        while i < lines.len() {
            if fence_close(lines[i].trim_end_matches(['\n', '\r']), c, n) {
                open = false;
                i += 1;
                break;
            }
            body.push_str(lines[i]);
            i += 1;
        }
        out.push(if lang == "ui" {
            NoteBlock::Ui {
                line: start,
                nodes: parse_outline(&body),
                src: body,
                open,
            }
        } else {
            NoteBlock::Fence {
                line: start,
                lang,
                body,
                open,
            }
        });
    }
    let in_fence = matches!(
        out.last(),
        Some(NoteBlock::Ui { open: true, .. } | NoteBlock::Fence { open: true, .. })
    ) && prose.is_empty();
    if let Some(t) = tail.filter(|_| !in_fence && fence_open(tail.unwrap_or("")).is_none()) {
        if prose.is_empty() {
            prose_line = lines.len() + 1;
        }
        prose.push_str(t);
    }
    if !prose.trim().is_empty() {
        out.push(NoteBlock::Prose {
            line: prose_line,
            text: prose,
        });
    }
    out
}

/// Hồ sơ giới hạn ngân sách hiển thị dành cho LLM trước khi xuất UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetProfile {
    pub words: Option<usize>,
    pub leaf_words: usize,
    pub depth: usize,
    pub nodes: usize,
}

impl BudgetProfile {
    /// Thẻ tóm tắt gọn (150 từ toàn ghi chú, tối đa lồng 3 khung, 60 dòng).
    pub const CARD: Self = Self {
        words: Some(150),
        leaf_words: 22,
        depth: 3,
        nodes: 60,
    };
    /// Khung chat đầy đủ hơn nhưng vẫn vừa một màn hình.
    pub const CHAT: Self = Self {
        words: None,
        leaf_words: 32,
        depth: 4,
        nodes: 120,
    };
}

/// Một lỗi hoặc cảnh báo hành động được dành cho tác tử sinh UI sửa ngay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub line: usize,
    pub msg: String,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.msg)
    }
}

/// Xuất danh sách dòng văn bản thuần thụt lề (dùng đếm từ và hỗ trợ đọc màn hình).
pub fn to_plain(nodes: &[UiNode]) -> String {
    fn walk(out: &mut String, nodes: &[UiNode], depth: usize) {
        for n in nodes {
            let w = n.words();
            if !w.is_empty() {
                out.push_str(&"  ".repeat(depth));
                out.push_str(&w);
                out.push('\n');
            }
            walk(out, &n.kids, depth + usize::from(!w.is_empty()));
        }
    }
    let mut out = String::new();
    walk(&mut out, nodes, 0);
    out
}

/// Kiểm tra toàn bộ ghi chú lẫn mọi khối UI theo [`BudgetProfile`].
pub fn check_note(note: &str, profile: &BudgetProfile) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut words = 0usize;
    for b in parse_note(note, false) {
        match b {
            NoteBlock::Prose { text, .. } => words += text.split_whitespace().count(),
            NoteBlock::Ui {
                line,
                src,
                nodes,
                open,
            } => {
                if open {
                    out.push(Issue {
                        line,
                        msg: "the ui fence is never closed".into(),
                    });
                }
                words += to_plain(&nodes).split_whitespace().count();
                out.extend(check_outline(&src, profile).into_iter().map(|i| Issue {
                    line: i.line + line,
                    ..i
                }));
            }
            NoteBlock::Fence { .. } => {}
        }
    }
    if let Some(max) = profile.words.filter(|&m| words > m) {
        out.push(Issue {
            line: 1,
            msg: format!("{words} words; a card holds {max}. Cut prose or outline lines"),
        });
    }
    out
}

/// Kiểm tra một đoạn outline UI theo quy tắc thụt lề, [`CATALOG`] và [`BudgetProfile`].
pub fn check_outline(src: &str, profile: &BudgetProfile) -> Vec<Issue> {
    let mut out = Vec::new();
    for (i, l) in src
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        if l.starts_with('\t') {
            out.push(Issue {
                line: i + 1,
                msg: "indent with spaces, not tabs".into(),
            });
        } else if indent_of(l) % 2 == 1 {
            out.push(Issue {
                line: i + 1,
                msg: "indent by two spaces a level".into(),
            });
        }
    }
    let nodes = parse_outline(src);
    if nodes.is_empty() {
        out.push(Issue {
            line: 1,
            msg: "the ui fence is empty".into(),
        });
    }
    let mut count = 0;
    check_walk(&nodes, None, 0, profile, &mut count, &mut out);
    if count > profile.nodes {
        out.push(Issue {
            line: 1,
            msg: format!(
                "{count} lines; the most is {}. Split it or show less",
                profile.nodes
            ),
        });
    }
    out.sort_by_key(|i| i.line);
    out
}

fn check_walk(
    nodes: &[UiNode],
    parent: Option<&UiNode>,
    depth: usize,
    profile: &BudgetProfile,
    count: &mut usize,
    out: &mut Vec<Issue>,
) {
    for n in nodes {
        *count += 1;
        let issue = |msg: String| Issue { line: n.line, msg };
        let want = parent.map_or(0, |p| p.indent + 2);
        if n.indent != want && n.indent % 2 == 0 {
            out.push(issue(match parent {
                Some(p) => format!(
                    "indent two spaces under `{}` (line {})",
                    p.part.name, p.line
                ),
                None => "the first line of an outline isn't indented".into(),
            }));
        }
        let Some(spec) = n.spec() else {
            out.push(issue(unknown_part_msg(&n.part.name)));
            check_walk(&n.kids, Some(n), depth, profile, count, out);
            continue;
        };
        if let Some(p) = parent.and_then(UiNode::spec)
            && let Kids::Only(allowed) = p.kids
            && !allowed.contains(&spec.name)
        {
            let list = allowed
                .iter()
                .map(|x| format!("`{x}`"))
                .collect::<Vec<_>>()
                .join(", ");
            out.push(issue(format!("`{}` takes only {list} under it", p.name)));
        }
        if spec.kids == Kids::None && !n.kids.is_empty() {
            out.push(issue(format!(
                "`{}` takes nothing under it; put the indented lines in a `box`",
                spec.name
            )));
        }
        let next_depth = depth + usize::from(spec.is_container());
        if spec.is_container() && next_depth == profile.depth + 1 {
            out.push(issue(format!(
                "frames nested {next_depth} deep; the most is {}",
                profile.depth
            )));
        }
        let words = n.words().split_whitespace().count();
        if words > profile.leaf_words {
            out.push(issue(format!(
                "{words} words on one line; the most is {}",
                profile.leaf_words
            )));
        }
        let p = &n.part;
        match spec.name {
            "toggle" if !matches!(p.tone.as_deref(), Some("on" | "off")) => {
                out.push(issue(
                    "`toggle` needs {on} or {off} before its label".into(),
                ));
            }
            "say" if p.key.is_empty() => {
                out.push(issue("`say` needs a speaker: `say Kit: words`".into()));
            }
            "kv" if p.key.is_empty() || p.text.is_empty() => {
                out.push(issue("`kv` is written `kv Label: value`".into()));
            }
            "item" | "title" | "text" | "from" | "tools" | "chips" if p.text.is_empty() => {
                out.push(issue(format!("`{}` needs words after it", spec.name)));
            }
            _ => {}
        }
        check_walk(&n.kids, Some(n), next_depth, profile, count, out);
    }
}

fn unknown_part_msg(name: &str) -> String {
    let alias = match name {
        "said" | "chat" | "msg" => Some("say"),
        "chip" | "tag" | "tags" => Some("chips"),
        "frame" | "card" | "panel" | "group" => Some("box"),
        "window" => Some("screen"),
        "column" | "stack" => Some("col"),
        "heading" | "h" | "label" => Some("title"),
        "input" => Some("field"),
        "switch" => Some("toggle"),
        "divider" | "hr" | "line" => Some("rule"),
        "p" | "para" => Some("text"),
        _ => None,
    };
    let near = alias.or_else(|| {
        CATALOG
            .iter()
            .map(|s| (levenshtein(name, s.name), s.name))
            .filter(|&(d, s)| d <= 2.min(s.len() / 2))
            .min()
            .map(|(_, s)| s)
    });
    match near {
        Some(s) => format!("unknown part `{name}`; did you mean `{s}`?"),
        None => format!("unknown part `{name}`; parts: {}", catalog_names()),
    }
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, &cb) in b.iter().enumerate() {
            cur.push(
                (prev[j] + usize::from(ca != cb))
                    .min(prev[j + 1] + 1)
                    .min(cur[j] + 1),
            );
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Giao ước F-Algebra cho phép gấp (Catamorphism) cây [`UiNode`] về bất kỳ đích `A` nào.
pub trait OutlineAlgebra<A> {
    /// Gấp một nút cùng kết quả đã gấp từ các nút con trực tiếp.
    fn fold_node(&self, node: &UiNode, children: Vec<A>) -> A;
    /// Hợp nhất danh sách kết quả ở tầng gốc thành kết quả cuối cùng.
    fn combine_roots(&self, roots: Vec<A>) -> A;
}

/// Phép gấp tổng quát `fold_outline<A>`: tách biệt duyệt đệ quy AST khỏi đích kết xuất.
pub fn fold_outline<A>(nodes: &[UiNode], algebra: &impl OutlineAlgebra<A>) -> A {
    fn visit<A>(node: &UiNode, algebra: &impl OutlineAlgebra<A>) -> A {
        let children = node.kids.iter().map(|k| visit(k, algebra)).collect();
        algebra.fold_node(node, children)
    }
    let roots = nodes.iter().map(|n| visit(n, algebra)).collect();
    algebra.combine_roots(roots)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Đại số gấp AST sang HTML ngữ nghĩa (`<div class="rp-ui">...</div>`).
#[derive(Clone, Copy, Debug, Default)]
pub struct SemanticHtmlAlgebra;

impl OutlineAlgebra<String> for SemanticHtmlAlgebra {
    fn fold_node(&self, n: &UiNode, children: Vec<String>) -> String {
        let p = &n.part;
        let class = if n.spec().is_some() {
            html_escape(&p.name)
        } else if n.kids.is_empty() {
            "unknown".into()
        } else {
            "box".into()
        };
        let mut out = format!("<div class=\"rp-{class}\"");
        if let Some(t) = &p.tone {
            let tone = Tone::of(t).as_slug();
            out.push_str(&format!(
                " data-tone=\"{tone}\" data-word=\"{}\"",
                html_escape(t)
            ));
        }
        out.push('>');
        if !p.key.is_empty() {
            out.push_str(&format!("<b>{}</b> ", html_escape(&p.key)));
        }
        if n.spec().is_none() && n.kids.is_empty() {
            out.push_str(&html_escape(&format!("{} {}", p.name, n.words())));
        } else if !p.text.is_empty() {
            out.push_str(&format!("<span>{}</span>", html_escape(&p.text)));
        }
        if !p.detail.is_empty() {
            out.push_str(&format!(" <small>{}</small>", html_escape(&p.detail)));
        }
        for child_html in children {
            out.push_str(&child_html);
        }
        out.push_str("</div>");
        out
    }

    fn combine_roots(&self, roots: Vec<String>) -> String {
        let mut out = String::from("<div class=\"rp-ui\">");
        for r in roots {
            out.push_str(&r);
        }
        out.push_str("</div>");
        out
    }
}

/// Kết xuất HTML ngữ nghĩa trực tiếp (tương đương với `fold_outline(..., &SemanticHtmlAlgebra)`).
pub fn to_html(nodes: &[UiNode]) -> String {
    fold_outline(nodes, &SemanticHtmlAlgebra)
}

/// Đại số gấp AST sang khung hộp Unicode (có hoặc không kèm mã màu ANSI).
#[derive(Clone, Copy, Debug, Default)]
pub struct AnsiBoxAlgebra {
    pub styled_ansi: bool,
}

impl OutlineAlgebra<Vec<String>> for AnsiBoxAlgebra {
    fn fold_node(&self, n: &UiNode, children: Vec<Vec<String>>) -> Vec<String> {
        let p = &n.part;
        let tone_tag = p.tone.as_deref().map(|t| {
            let tone = Tone::of(t);
            if self.styled_ansi {
                format!("{}[{t}]\x1b[0m", tone.ansi_prefix())
            } else {
                format!("[{t}]")
            }
        });

        let is_frame = matches!(p.name.as_str(), "box" | "screen" | "phone" | "row" | "col");
        if is_frame {
            let heading = match (p.text.is_empty(), tone_tag) {
                (false, Some(tag)) => format!("{} {} {tag}", p.name, p.text),
                (false, None) => format!("{} {}", p.name, p.text),
                (true, Some(tag)) => format!("{} {tag}", p.name),
                (true, None) => p.name.clone(),
            };
            let inner: Vec<String> = children.into_iter().flatten().collect();
            let content_width = inner
                .iter()
                .map(|l| strip_ansi_len(l))
                .chain(std::iter::once(heading.chars().count() + 2))
                .max()
                .unwrap_or(10)
                .max(12);
            let top_dashes = content_width.saturating_sub(heading.chars().count() + 1);
            let mut lines = Vec::new();
            lines.push(format!("┌─ {heading} {}┐", "─".repeat(top_dashes)));
            if inner.is_empty() {
                lines.push(format!("│ {:width$} │", "(trống)", width = content_width));
            } else {
                for line in inner {
                    let pad = content_width.saturating_sub(strip_ansi_len(&line));
                    lines.push(format!("│ {line}{} │", " ".repeat(pad)));
                }
            }
            lines.push(format!("└{}┘", "─".repeat(content_width + 2)));
            return lines;
        }

        let mut row = match p.name.as_str() {
            "rule" => "────────────────".to_owned(),
            "arrow" => "───▶".to_owned(),
            "kv" => {
                let mut s = format!("{}:", p.key);
                if let Some(tag) = tone_tag {
                    s.push_str(&format!(" {tag}"));
                }
                if !p.text.is_empty() {
                    s.push_str(&format!(" {}", p.text));
                }
                s
            }
            "say" => {
                let how = tone_tag.map_or_else(String::new, |t| format!(" {t}"));
                format!("{}{how}: {}", p.key, p.text)
            }
            "toggle" => {
                let state = if p.tone.as_deref() == Some("on") {
                    "[ON]"
                } else {
                    "[OFF]"
                };
                format!("{state} {}", p.text)
            }
            _ => {
                let mut parts = Vec::new();
                if let Some(tag) = tone_tag {
                    parts.push(tag);
                }
                if !p.text.is_empty() {
                    parts.push(p.text.clone());
                } else if parts.is_empty() {
                    parts.push(p.name.clone());
                }
                parts.join(" ")
            }
        };
        if !p.detail.is_empty() {
            row.push_str(&format!(" · {}", p.detail));
        }

        let mut lines = vec![row];
        for child_lines in children {
            for c in child_lines {
                lines.push(format!("  {c}"));
            }
        }
        lines
    }

    fn combine_roots(&self, roots: Vec<Vec<String>>) -> Vec<String> {
        roots.into_iter().flatten().collect()
    }
}

fn strip_ansi_len(s: &str) -> usize {
    let mut len = 0usize;
    let mut in_esc = false;
    for ch in s.chars() {
        if in_esc {
            if ch == 'm' {
                in_esc = false;
            }
        } else if ch == '\x1b' {
            in_esc = true;
        } else {
            len += 1;
        }
    }
    len
}

// ============================================================================
// BƯỚC 7: HỢP ĐỒNG CONTRACTSPEC, COMMANDREGISTRY<S> MONOID & *HOST OBJECT-SAFE
// ============================================================================

/// Phiên bản hợp đồng `MAJOR.MINOR` giữa máy chủ và plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContractVersion {
    pub major: u16,
    pub minor: u16,
}

impl ContractVersion {
    /// Tạo trực tiếp phiên bản `major.minor`.
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    /// Phân tích chuỗi `"1.19"` thành [`ContractVersion`]; từ chối `"1"` hay `"1.0.0"`.
    pub fn parse(s: &str) -> Option<Self> {
        let (maj, min) = s.trim().split_once('.')?;
        let is_digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
        if !is_digits(maj) || !is_digits(min) {
            return None;
        }
        Some(Self {
            major: maj.parse().ok()?,
            minor: min.parse().ok()?,
        })
    }
}

impl fmt::Display for ContractVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// Kết quả kiểm tra tương thích phiên bản hợp đồng.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compat {
    /// Plugin nằm trong dải được máy chủ hỗ trợ đầy đủ.
    Compatible,
    /// Phiên bản hợp đồng của plugin quá cũ (khác major nhỏ hơn mức hỗ trợ).
    TooOld,
    /// Plugin yêu cầu phiên bản major/minor mới hơn máy chủ hiện tại.
    TooNew,
}

/// Đặc tả một token ngữ nghĩa (màu/bề mặt) kèm phiên bản ra mắt và fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenSpec {
    pub name: &'static str,
    pub group: &'static str,
    pub since: ContractVersion,
    pub fallback: Option<&'static str>,
}

/// Đặc tả một dịch vụ máy chủ cấp cho plugin (`Sessions`, `Models`, ...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceSpec {
    pub name: &'static str,
    pub since: ContractVersion,
}

/// Loại điểm mở rộng (contribution point) mà plugin có thể đóng góp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContributionKind {
    Command,
    Panel,
    MenuItem,
    Keybind,
    UiNode,
}

/// Lỗi thẩm định bản kê plugin trước khi nạp vào runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContractError {
    IncompatibleVersion {
        plugin: String,
        compat: Compat,
        target: ContractVersion,
    },
    UnknownToken {
        plugin: String,
        token: String,
    },
    UnknownService {
        plugin: String,
        service: String,
    },
    UnsupportedContribution {
        plugin: String,
        kind: ContributionKind,
    },
}

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompatibleVersion {
                plugin,
                compat,
                target,
            } => {
                write!(
                    f,
                    "plugin '{plugin}' không tương thích hợp đồng {target} ({compat:?})"
                )
            }
            Self::UnknownToken { plugin, token } => {
                write!(f, "plugin '{plugin}' đòi token không tồn tại '{token}'")
            }
            Self::UnknownService { plugin, service } => {
                write!(f, "plugin '{plugin}' đòi dịch vụ chưa khai báo '{service}'")
            }
            Self::UnsupportedContribution { plugin, kind } => {
                write!(f, "plugin '{plugin}' đóng góp loại không hợp lệ {kind:?}")
            }
        }
    }
}

impl Error for ContractError {}

/// Bản kê khai báo năng lực mà một script plugin yêu cầu từ hợp đồng máy chủ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub contract: ContractVersion,
    pub requested_tokens: Vec<String>,
    pub requested_services: Vec<String>,
    pub contributions: Vec<ContributionKind>,
}

/// Nguồn chân lý hợp đồng giao tiếp (`opencode-plugin-spec` v1.19).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractSpec {
    pub version: ContractVersion,
    pub min_supported: ContractVersion,
    pub tokens: Vec<TokenSpec>,
    pub services: Vec<ServiceSpec>,
    pub contributions: BTreeSet<ContributionKind>,
}

impl ContractSpec {
    /// Hợp đồng chuẩn OpenCode Rune `1.19` rút gọn phục vụ kiểm chứng tĩnh.
    pub fn opencode_v1_19() -> Self {
        let v1_0 = ContractVersion::new(1, 0);
        let v1_5 = ContractVersion::new(1, 5);
        let v1_15 = ContractVersion::new(1, 15);
        Self {
            version: ContractVersion::new(1, 19),
            min_supported: v1_0,
            tokens: vec![
                TokenSpec {
                    name: "bg-base",
                    group: "background",
                    since: v1_0,
                    fallback: None,
                },
                TokenSpec {
                    name: "surface-1",
                    group: "surface",
                    since: v1_0,
                    fallback: None,
                },
                TokenSpec {
                    name: "surface-inverse",
                    group: "surface",
                    since: v1_5,
                    fallback: Some("text-strong"),
                },
                TokenSpec {
                    name: "text-strong",
                    group: "text",
                    since: v1_0,
                    fallback: None,
                },
                TokenSpec {
                    name: "text-base",
                    group: "text",
                    since: v1_0,
                    fallback: None,
                },
                TokenSpec {
                    name: "accent",
                    group: "accent",
                    since: v1_0,
                    fallback: None,
                },
                TokenSpec {
                    name: "status-success",
                    group: "status",
                    since: v1_0,
                    fallback: None,
                },
                TokenSpec {
                    name: "status-danger",
                    group: "status",
                    since: v1_0,
                    fallback: None,
                },
                TokenSpec {
                    name: "markdown-code",
                    group: "markdown",
                    since: v1_15,
                    fallback: Some("text-interactive"),
                },
            ],
            services: vec![
                ServiceSpec {
                    name: "Sessions",
                    since: v1_0,
                },
                ServiceSpec {
                    name: "Models",
                    since: v1_0,
                },
                ServiceSpec {
                    name: "Server",
                    since: v1_0,
                },
                ServiceSpec {
                    name: "Store",
                    since: v1_0,
                },
                ServiceSpec {
                    name: "Toast",
                    since: v1_0,
                },
                ServiceSpec {
                    name: "Commands",
                    since: v1_0,
                },
                ServiceSpec {
                    name: "Theme",
                    since: v1_0,
                },
                ServiceSpec {
                    name: "Workspace",
                    since: v1_5,
                },
            ],
            contributions: [
                ContributionKind::Command,
                ContributionKind::Panel,
                ContributionKind::MenuItem,
                ContributionKind::Keybind,
                ContributionKind::UiNode,
            ]
            .into_iter()
            .collect(),
        }
    }

    /// Đánh giá mức độ tương thích [`Compat`] đối với phiên bản plugin yêu cầu.
    pub fn check_compat(&self, target: ContractVersion) -> Compat {
        if target.major < self.min_supported.major {
            Compat::TooOld
        } else if target.major > self.version.major || target.minor > self.version.minor {
            Compat::TooNew
        } else {
            Compat::Compatible
        }
    }

    /// Thẩm định toàn bộ [`PluginManifest`] trước khi nạp plugin.
    pub fn validate_manifest(&self, manifest: &PluginManifest) -> Result<(), ContractError> {
        let compat = self.check_compat(manifest.contract);
        if compat != Compat::Compatible {
            return Err(ContractError::IncompatibleVersion {
                plugin: manifest.id.clone(),
                compat,
                target: manifest.contract,
            });
        }
        for token in &manifest.requested_tokens {
            let valid = self
                .tokens
                .iter()
                .any(|t| t.name == token && t.since <= manifest.contract);
            if !valid {
                return Err(ContractError::UnknownToken {
                    plugin: manifest.id.clone(),
                    token: token.clone(),
                });
            }
        }
        for service in &manifest.requested_services {
            let valid = self
                .services
                .iter()
                .any(|s| s.name == service && s.since <= manifest.contract);
            if !valid {
                return Err(ContractError::UnknownService {
                    plugin: manifest.id.clone(),
                    service: service.clone(),
                });
            }
        }
        for &kind in &manifest.contributions {
            if !self.contributions.contains(&kind) {
                return Err(ContractError::UnsupportedContribution {
                    plugin: manifest.id.clone(),
                    kind,
                });
            }
        }
        Ok(())
    }
}

/// Nguồn gốc của một lệnh trong bảng lệnh hợp nhất.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandSource {
    RustFeature(&'static str),
    ScriptPlugin(String),
}

/// Khe thứ tự tường minh giúp hợp nhất lệnh Rust và script plugin tất định.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderSlot {
    pub order: u16,
    pub source: CommandSource,
    pub id: String,
}

impl OrderSlot {
    /// Tạo khe thứ tự cho lệnh tính năng Rust hoặc script plugin.
    pub fn new(order: u16, source: CommandSource, id: impl Into<String>) -> Self {
        Self {
            order,
            source,
            id: id.into(),
        }
    }
}

impl Ord for OrderSlot {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.order
            .cmp(&other.order)
            .then_with(|| self.id.cmp(&other.id))
            .then_with(|| self.source.cmp(&other.source))
    }
}

impl PartialOrd for OrderSlot {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Một mục lệnh hợp nhất (bảng lệnh, `/slash`, phím tắt) nhắm tới trạng thái `S`.
pub struct CommandEntry<S> {
    pub slot: OrderSlot,
    pub title: String,
    pub slash: Option<String>,
    pub keybind: Option<String>,
    pub enabled: fn(&S) -> bool,
    pub run: fn(&mut S),
}

impl<S> Clone for CommandEntry<S> {
    fn clone(&self) -> Self {
        Self {
            slot: self.slot.clone(),
            title: self.title.clone(),
            slash: self.slash.clone(),
            keybind: self.keybind.clone(),
            enabled: self.enabled,
            run: self.run,
        }
    }
}

impl<S> fmt::Debug for CommandEntry<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandEntry")
            .field("slot", &self.slot)
            .field("title", &self.title)
            .field("slash", &self.slash)
            .field("keybind", &self.keybind)
            .finish()
    }
}

fn always_enabled_cmd<S>(_: &S) -> bool {
    true
}

impl<S> CommandEntry<S> {
    /// Tạo mục lệnh mới với `OrderSlot` tường minh.
    pub fn new(slot: OrderSlot, title: impl Into<String>, run: fn(&mut S)) -> Self {
        Self {
            slot,
            title: title.into(),
            slash: None,
            keybind: None,
            enabled: always_enabled_cmd,
            run,
        }
    }

    /// Gắn tên kích hoạt `/slash` (không gồm dấu `/`).
    pub fn with_slash(mut self, slash: impl Into<String>) -> Self {
        self.slash = Some(slash.into());
        self
    }

    /// Gắn phím tắt mặc định.
    pub fn with_keybind(mut self, keybind: impl Into<String>) -> Self {
        self.keybind = Some(keybind.into());
        self
    }

    /// Gắn điều kiện cho phép chạy theo trạng thái `S`.
    pub fn with_enabled(mut self, enabled: fn(&S) -> bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Lỗi xung đột định danh hoặc khe thứ tự trong [`CommandRegistry`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandRegistryError {
    DuplicateId(String),
    DuplicateOrderSlot(u16, String),
}

impl fmt::Display for CommandRegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId(id) => write!(f, "CommandRegistry: trùng mã lệnh '{id}'"),
            Self::DuplicateOrderSlot(order, id) => {
                write!(f, "CommandRegistry: trùng khe thứ tự {order} ở lệnh '{id}'")
            }
        }
    }
}

impl Error for CommandRegistryError {}

/// Vị nhóm (Monoid) có thứ tự hợp nhất lệnh từ các feature Rust và script plugin.
///
/// Phần tử đơn vị: [`CommandRegistry::empty()`]; phép kết hợp tất định: [`CommandRegistry::merge`].
pub struct CommandRegistry<S> {
    entries: Vec<CommandEntry<S>>,
}

impl<S> Clone for CommandRegistry<S> {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
        }
    }
}

impl<S> Default for CommandRegistry<S> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<S> fmt::Debug for CommandRegistry<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandRegistry")
            .field("entries", &self.entries)
            .finish()
    }
}

impl<S> CommandRegistry<S> {
    /// Phần tử đơn vị của Monoid: bảng lệnh rỗng.
    pub const fn empty() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Đăng ký một lệnh theo thứ tự `(slot.order, slot.id)`, từ chối trùng ID hoặc trùng slot.
    pub fn register(&mut self, entry: CommandEntry<S>) -> Result<(), CommandRegistryError> {
        if self.entries.iter().any(|e| e.slot.id == entry.slot.id) {
            return Err(CommandRegistryError::DuplicateId(entry.slot.id));
        }
        if self
            .entries
            .iter()
            .any(|e| e.slot.order == entry.slot.order)
        {
            return Err(CommandRegistryError::DuplicateOrderSlot(
                entry.slot.order,
                entry.slot.id,
            ));
        }
        let pos = self
            .entries
            .partition_point(|existing| existing.slot < entry.slot);
        self.entries.insert(pos, entry);
        Ok(())
    }

    /// Phép toán Monoid kết hợp hai bảng lệnh thành một bảng tổng hợp sắp xếp tất định.
    pub fn merge(&self, other: &Self) -> Result<Self, CommandRegistryError> {
        let mut out = self.clone();
        for entry in &other.entries {
            out.register(entry.clone())?;
        }
        Ok(out)
    }

    /// Danh sách lệnh đã sắp xếp theo `OrderSlot`.
    pub fn entries(&self) -> &[CommandEntry<S>] {
        &self.entries
    }

    /// Danh sách ID lệnh theo thứ tự bảng lệnh.
    pub fn ordered_ids(&self) -> Vec<&str> {
        self.entries.iter().map(|e| e.slot.id.as_str()).collect()
    }

    /// Tra lệnh theo ID.
    pub fn get(&self, id: &str) -> Option<&CommandEntry<S>> {
        self.entries.iter().find(|e| e.slot.id == id)
    }

    /// Tra lệnh theo `/slash`.
    pub fn by_slash(&self, slash: &str) -> Option<&CommandEntry<S>> {
        let needle = slash.strip_prefix('/').unwrap_or(slash);
        self.entries
            .iter()
            .find(|e| e.slash.as_deref() == Some(needle))
    }

    /// Thực thi lệnh theo ID nếu tồn tại và thỏa điều kiện `enabled`.
    pub fn execute(&self, id: &str, state: &mut S) -> bool {
        let Some(entry) = self.get(id).cloned() else {
            return false;
        };
        if !(entry.enabled)(state) {
            return false;
        }
        (entry.run)(state);
        true
    }

    /// Số lệnh đã đăng ký.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Trả `true` khi bảng lệnh rỗng.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Giao ước đọc môi trường bất biến chung, an toàn đối tượng (`&dyn AppEnv`).
pub trait AppEnv {
    fn now_ms(&self) -> u64;
    fn active_session_id(&self) -> Option<&str>;
    fn is_headless(&self) -> bool;
}

/// Giao ước phát thông báo toast, an toàn đối tượng (`&mut dyn AppFeedback`).
pub trait AppFeedback {
    fn toast_say(&mut self, title: &str, description: &str);
    fn toast_fail(&mut self, title: &str, description: &str);
}

/// Giao ước thông báo đóng/mở lớp phủ, an toàn đối tượng (`&mut dyn AppOverlays`).
pub trait AppOverlays {
    fn overlay_opened(&mut self, id: &str);
    fn overlay_closed(&mut self, id: &str);
}

/// Giao ước của tính năng MCP kế thừa từ ba trait cơ sở (tránh phình đơn hình hóa ở shell).
pub trait McpHost: AppEnv + AppFeedback + AppOverlays {
    fn mcp_server_count(&self) -> usize;
}

/// Hàm tiện ích nhận `&dyn McpHost` để chứng minh phân phối động object-safe.
pub fn summarize_mcp_host(host: &dyn McpHost) -> String {
    let sid = host.active_session_id().unwrap_or("<none>");
    format!(
        "session={sid} servers={} headless={} now_ms={}",
        host.mcp_server_count(),
        host.is_headless(),
        host.now_ms()
    )
}

/// Hàm tiện ích nhận `&mut dyn AppFeedback` để phát thông báo không cần generic `<H>`.
pub fn notify_host(feedback: &mut dyn AppFeedback, ok: bool, title: &str, detail: &str) {
    if ok {
        feedback.toast_say(title, detail);
    } else {
        feedback.toast_fail(title, detail);
    }
}

// ============================================================================
// BƯỚC 8: MÔ PHỎNG HEADLESS DRIVE (ĐỒNG HỒ ẢO, UI.STATE / UI.SNAPSHOT & MAIN)
// ============================================================================

/// Đồng hồ ảo tất định thay thế hoàn toàn đồng hồ tường của hệ điều hành.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VirtualClock {
    now_ms: u64,
}

impl VirtualClock {
    /// Tạo đồng hồ ảo tại mốc `0 ms`.
    pub const fn new() -> Self {
        Self { now_ms: 0 }
    }

    /// Tiến đồng hồ thêm `dt_ms` mili-giây.
    pub fn advance(&mut self, dt_ms: u64) -> u64 {
        self.now_ms = self.now_ms.saturating_add(dt_ms);
        self.now_ms
    }

    /// Mốc thời gian hiện tại theo mili-giây.
    pub const fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// Mốc thời gian hiện tại theo giây.
    pub fn now_secs(&self) -> f64 {
        self.now_ms as f64 / 1000.0
    }
}

/// Trạng thái của tính năng dòng thời gian lưu trong khe [`TIMELINE_SLOT`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineSlotState {
    pub messages: Vec<String>,
    pub rendered_rows: Vec<String>,
}

/// Trạng thái của tính năng khung soạn thảo lưu trong khe [`COMPOSER_SLOT`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ComposerSlotState {
    pub draft_text: String,
    pub submitted_count: u64,
}

/// Trạng thái tính năng MCP lưu trong khe [`MCP_SLOT`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct McpSlotState {
    pub servers: Vec<String>,
    pub refreshed_ticks: u64,
}

/// Ba khe tĩnh minh họa hoàn chỉnh không có trường tương ứng trực tiếp trên `AppState`.
pub static TIMELINE_SLOT: Slot<TimelineSlotState> = Slot::new();
pub static COMPOSER_SLOT: Slot<ComposerSlotState> = Slot::new();
pub static MCP_SLOT: Slot<McpSlotState> = Slot::new();

/// Các công đoạn chuẩn theo đúng 4 pha `Ingest -> Derive -> React -> Persist`.
pub const STAGE_INGEST_HYDRATE: Stage = Stage::new(Phase::Ingest, "ingest.hydrate");
pub const STAGE_INGEST_STREAM: Stage = Stage::new(Phase::Ingest, "ingest.stream");
pub const STAGE_DERIVE_TIMELINE: Stage = Stage::new(Phase::Derive, "derive.timeline");
pub const STAGE_REACT_SHELL: Stage = Stage::new(Phase::React, "react.shell");
pub const STAGE_PERSIST_FLUSH: Stage = Stage::new(Phase::Persist, "persist.flush");

pub const ALL_STAGES: &[Stage] = &[
    STAGE_INGEST_HYDRATE,
    STAGE_INGEST_STREAM,
    STAGE_DERIVE_TIMELINE,
    STAGE_REACT_SHELL,
    STAGE_PERSIST_FLUSH,
];

/// Dải phím và tầng hiển thị chuẩn của shell mô phỏng.
pub const BAND_POPUP: KeyBand = KeyBand::new("POPUP");
pub const BAND_MODAL: KeyBand = KeyBand::new("MODAL");
pub const BAND_MID: KeyBand = KeyBand::new("MID");
pub const BAND_LOW: KeyBand = KeyBand::new("LOW");

pub const LAYER_SURFACE_POPOVER: OverlayLayer = OverlayLayer::new("SURFACE_POPOVER", BAND_POPUP);
pub const LAYER_INLINE_MENU: OverlayLayer = OverlayLayer::new("INLINE_MENU", BAND_POPUP);
pub const LAYER_PAGE_POPOVER: OverlayLayer = OverlayLayer::new("PAGE_POPOVER", BAND_MID);
pub const LAYER_SHEET: OverlayLayer = OverlayLayer::new("SHEET", BAND_MID);
pub const LAYER_DROPDOWN: OverlayLayer = OverlayLayer::new("DROPDOWN", BAND_POPUP);
pub const LAYER_MODAL: OverlayLayer = OverlayLayer::new("MODAL", BAND_MODAL);
pub const LAYER_LIGHTBOX: OverlayLayer = OverlayLayer::new("LIGHTBOX", BAND_MODAL);
pub const LAYER_PALETTE: OverlayLayer = OverlayLayer::new("PALETTE", BAND_MODAL);
pub const LAYER_CONTEXT_MENU: OverlayLayer = OverlayLayer::new("CONTEXT_MENU", BAND_POPUP);
pub const LAYER_TOAST: OverlayLayer = OverlayLayer::new("TOAST", BAND_LOW);

pub const ALL_KEY_BANDS: &[KeyBand] = &[BAND_POPUP, BAND_MODAL, BAND_MID, BAND_LOW];
pub const ALL_OVERLAY_LAYERS: &[OverlayLayer] = &[
    LAYER_SURFACE_POPOVER,
    LAYER_INLINE_MENU,
    LAYER_PAGE_POPOVER,
    LAYER_SHEET,
    LAYER_DROPDOWN,
    LAYER_MODAL,
    LAYER_LIGHTBOX,
    LAYER_PALETTE,
    LAYER_CONTEXT_MENU,
    LAYER_TOAST,
];

pub const ESC_CHROME: EscapeBand = EscapeBand::new("CHROME");
pub const ESC_SESSION_ACTION: EscapeBand = EscapeBand::new("SESSION_ACTION");
pub const ESC_PAGE_POPOVER: EscapeBand = EscapeBand::new("PAGE_POPOVER");
pub const ESC_FALLBACK: EscapeBand = EscapeBand::new("FALLBACK");
pub const ALL_ESCAPE_BANDS: &[EscapeBand] = &[
    ESC_CHROME,
    ESC_SESSION_ACTION,
    ESC_PAGE_POPOVER,
    ESC_FALLBACK,
];

/// Trạng thái lõi gọn nhẹ của shell mô phỏng (không chứa hàng trăm trường của các feature).
#[derive(Debug)]
pub struct AppState {
    pub clock: VirtualClock,
    pub session_id: Option<String>,
    pub features: Vec<&'static str>,
    pub slots: StateSlots,
    pub overlays: OverlayStack,
    pub overlay_dispatcher: OverlayDispatcher<AppState>,
    pub scheduler: LifecycleScheduler<AppState>,
    pub queue: PromptQueue,
    pub queue_items: Vec<QueueRow>,
    pub storage: WriteBehind<String, String>,
    pub disk_store: BTreeMap<String, String>,
    pub transcript_version: u64,
    pub timeline_memo: Memo<Vec<String>>,
    pub toasts: Vec<String>,
    pub trace: Vec<String>,
    pub active_focus: Option<String>,
    pub palette_open: bool,
    pub latest_ui_html: String,
    pub latest_ui_box: String,
    pub latest_ui_issues: Vec<Issue>,
}

impl AppState {
    /// Tạo trạng thái shell gắn kết từ [`Kernel<AppState>`] đã dựng.
    pub fn from_kernel(kernel: Kernel<AppState>, session_id: &str) -> Self {
        Self {
            clock: VirtualClock::new(),
            session_id: Some(session_id.to_owned()),
            features: kernel.features,
            slots: kernel.slots,
            overlays: kernel.overlays,
            overlay_dispatcher: kernel.overlay_dispatcher,
            scheduler: kernel.scheduler,
            queue: PromptQueue::new(),
            queue_items: Vec::new(),
            storage: WriteBehind::new(250),
            disk_store: BTreeMap::new(),
            transcript_version: 1,
            timeline_memo: Memo::new(),
            toasts: Vec::new(),
            trace: Vec::new(),
            active_focus: Some("composer.input".into()),
            palette_open: false,
            latest_ui_html: String::new(),
            latest_ui_box: String::new(),
            latest_ui_issues: Vec::new(),
        }
    }

    /// Chạy một frame tick đầy đủ bằng cách nhân bản `Arc<Schedule<AppState>>` trong O(1)
    /// để truyền `&mut self` an toàn vào từng hệ thống mà không đụng lỗi tách mượn.
    pub fn tick(&mut self, dt_ms: u64) -> bool {
        let now_ms = self.clock.advance(dt_ms);
        let sched = self.scheduler.clone();
        sched.run_all(self, now_ms)
    }
}

impl AppEnv for AppState {
    fn now_ms(&self) -> u64 {
        self.clock.now_ms()
    }

    fn active_session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }

    fn is_headless(&self) -> bool {
        true
    }
}

impl AppFeedback for AppState {
    fn toast_say(&mut self, title: &str, description: &str) {
        self.toasts.push(format!("SAY {title}: {description}"));
    }

    fn toast_fail(&mut self, title: &str, description: &str) {
        self.toasts.push(format!("FAIL {title}: {description}"));
    }
}

impl AppOverlays for AppState {
    fn overlay_opened(&mut self, id: &str) {
        self.trace.push(format!("overlay.opened:{id}"));
    }

    fn overlay_closed(&mut self, id: &str) {
        self.trace.push(format!("overlay.closed:{id}"));
    }
}

impl McpHost for AppState {
    fn mcp_server_count(&self) -> usize {
        self.slots.try_get(&MCP_SLOT).map_or(0, |s| s.servers.len())
    }
}

fn sys_hydrate_mcp(app: &mut AppState, now_ms: u64) -> bool {
    let state = app.slots.get_or_default(&MCP_SLOT);
    state.refreshed_ticks += 1;
    app.trace.push(format!("ingest.mcp@{now_ms}"));
    true
}

fn sys_ingest_stream(app: &mut AppState, now_ms: u64) -> bool {
    app.trace.push(format!("ingest.stream@{now_ms}"));
    false
}

fn sys_derive_timeline(app: &mut AppState, _now_ms: u64) -> bool {
    let msgs = app
        .slots
        .try_get(&TIMELINE_SLOT)
        .map_or_else(Vec::new, |t| t.messages.clone());
    let projected = app
        .timeline_memo
        .get_or_compute(app.transcript_version, || {
            msgs.iter()
                .enumerate()
                .map(|(i, m)| format!("[#{}] {m}", i + 1))
                .collect()
        })
        .clone();
    let slot = app.slots.get_mut(&TIMELINE_SLOT);
    if slot.rendered_rows != projected {
        slot.rendered_rows = projected;
        return true;
    }
    false
}

fn sys_react_shell(app: &mut AppState, now_ms: u64) -> bool {
    app.trace.push(format!("react.shell@{now_ms}"));
    false
}

fn sys_persist_flush(app: &mut AppState, _now_ms: u64) -> bool {
    if app.storage.has_pending() {
        app.trace.push("persist.pending".into());
        return true;
    }
    false
}

/// Tính năng 1: Dòng thời gian phiên trò chuyện (`timeline`).
pub struct TimelineFeature;

impl Feature<AppState> for TimelineFeature {
    fn id(&self) -> &'static str {
        "feature.timeline"
    }

    fn register(&self, b: &mut KernelBuilder<AppState, Unbuilt>) {
        b.register_slot_with(
            &TIMELINE_SLOT,
            TimelineSlotState {
                messages: vec!["Xin chào OpenCode Rune".into()],
                rendered_rows: Vec::new(),
            },
        );
        b.schedule(STAGE_INGEST_STREAM, "timeline.stream", sys_ingest_stream)
            .after("mcp.hydrate")
            .per_server(sys_ingest_stream);
        b.schedule(
            STAGE_DERIVE_TIMELINE,
            "timeline.project",
            sys_derive_timeline,
        )
        .after("timeline.stream");
    }
}

/// Tính năng 2: Khung soạn thảo và lệnh (`composer`).
pub struct ComposerFeature;

impl Feature<AppState> for ComposerFeature {
    fn id(&self) -> &'static str {
        "feature.composer"
    }

    fn register(&self, b: &mut KernelBuilder<AppState, Unbuilt>) {
        b.register_slot(&COMPOSER_SLOT);
        b.schedule(STAGE_REACT_SHELL, "composer.react", sys_react_shell);
        b.schedule(STAGE_PERSIST_FLUSH, "composer.persist", sys_persist_flush);
        let _ = b.add_command(
            CommandEntry::new(
                OrderSlot::new(
                    10,
                    CommandSource::RustFeature("composer"),
                    "cmd.new_session",
                ),
                "New Session",
                |app: &mut AppState| {
                    app.transcript_version += 1;
                    app.trace.push("cmd:new_session".into());
                },
            )
            .with_slash("new")
            .with_keybind("mod+n"),
        );
        let _ = b.add_command(
            CommandEntry::new(
                OrderSlot::new(
                    20,
                    CommandSource::RustFeature("composer"),
                    "cmd.open_palette",
                ),
                "Command Palette",
                |app: &mut AppState| {
                    app.palette_open = true;
                    app.overlays.step(OverlayEvent::Push(
                        OverlayEntry::new("overlay.palette", OverlayKind::Dialog)
                            .with_return_focus("composer.input"),
                    ));
                },
            )
            .with_slash("commands")
            .with_keybind("mod+k"),
        );
    }
}

/// Tính năng 3: Bảng quản lý máy chủ MCP (`mcp`).
pub struct McpPanelFeature;

impl Feature<AppState> for McpPanelFeature {
    fn id(&self) -> &'static str {
        "feature.mcp"
    }

    fn register(&self, b: &mut KernelBuilder<AppState, Unbuilt>) {
        b.register_slot_with(
            &MCP_SLOT,
            McpSlotState {
                servers: vec!["local-mcp".into()],
                refreshed_ticks: 0,
            },
        );
        b.schedule(STAGE_INGEST_HYDRATE, "mcp.hydrate", sys_hydrate_mcp)
            .per_server(sys_hydrate_mcp);
        b.register_overlay(
            OverlayRegistration::<AppState>::new("overlay.palette")
                .with_render(LAYER_PALETTE, |s| {
                    format!("Palette(open={})", s.palette_open)
                })
                .with_key(|app, key| {
                    if key == "Enter" && app.palette_open {
                        app.trace.push("palette.enter".into());
                        return true;
                    }
                    false
                })
                .with_dismiss(|app| {
                    app.palette_open = false;
                }),
        );
        b.register_escape_layer(EscapeLayer::new(
            "esc.palette",
            ESC_CHROME,
            |s| s.palette_open,
            |app| {
                app.palette_open = false;
            },
        ));
    }
}

/// Dựng [`Kernel<AppState>`] hoàn chỉnh cho shell mô phỏng.
pub fn build_app_kernel() -> Result<Kernel<AppState>, KernelBuildError> {
    let mut b = KernelBuilder::<AppState, Unbuilt>::new();
    b.add_stages(ALL_STAGES);
    b.add_overlay_key_bands(ALL_KEY_BANDS);
    b.add_overlay_layers(ALL_OVERLAY_LAYERS);
    b.add_escape_bands(ALL_ESCAPE_BANDS);
    b.add_setup("shell.setup", |app| {
        app.trace.push("hook:setup".into());
    });
    b.add_rest("shell.rest", |app, keep| {
        let kept = app.session_id.as_deref().is_some_and(keep);
        app.trace.push(format!("hook:rest(kept={kept})"));
    });
    b.add_visibility("shell.visibility", |app, shown| {
        app.trace.push(format!("hook:visibility({shown})"));
    });
    b.add_close("shell.close", |app| {
        app.trace.push("hook:close".into());
    });
    b.with_feature(&TimelineFeature);
    b.with_feature(&ComposerFeature);
    b.with_feature(&McpPanelFeature);
    b.build()
}

/// Tập lệnh điều khiển trình giả lập headless `DriveRunner` (theo `OPENCODE_DRIVE`).
#[derive(Clone, Debug)]
pub enum DriveCommand {
    UiState,
    UiSnapshot,
    Tick(u64),
    PushOverlay(OverlayEntry),
    PressEscape,
    CloseOverlay(&'static str),
    ClearOverlayKind(OverlayKind),
    QueueStep(QueueEvent),
    StorageSet {
        key: String,
        value: String,
    },
    StorageFlush {
        succeed: bool,
        err: String,
    },
    StorageDropKey(String),
    RenderUi {
        outline: String,
        profile: BudgetProfile,
    },
    RunCommand(String),
}

/// Một phần tử tương tác trong phản hồi `ui.state`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveUiElement {
    pub num: u64,
    pub id: String,
    pub role: &'static str,
    pub label: String,
    pub interactive: bool,
}

/// Một nút ngữ nghĩa trong phản hồi `ui.snapshot`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveSnapshotNode {
    pub num: u64,
    pub id: String,
    pub parent: Option<String>,
    pub role: &'static str,
    pub label: String,
    pub children: Vec<String>,
}

/// Ảnh chụp trạng thái giao diện từ `ui.state`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveStateReport {
    pub now_ms: u64,
    pub session_id: Option<String>,
    pub active_focus: Option<String>,
    pub overlay_count: usize,
    pub queue_busy: bool,
    pub storage_pending: bool,
    pub transcript_version: u64,
    pub memo_computations: u64,
    pub memo_hits: u64,
    pub interactive_elements: Vec<DriveUiElement>,
}

/// Kết quả trả về của [`DriveRunner::execute`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DriveResponse {
    State(DriveStateReport),
    Snapshot(Vec<DriveSnapshotNode>),
    UiRendered {
        issues: Vec<Issue>,
        html: String,
        box_preview: String,
    },
    Effects(Vec<String>),
}

/// Trình điều khiển mô phỏng headless (tương đương `crates/rune-drive`) thực thi `Vec<Effect>`.
pub struct DriveRunner {
    pub app: AppState,
    pub commands: CommandRegistry<AppState>,
    pub contract: ContractSpec,
}

impl DriveRunner {
    /// Tạo `DriveRunner` sạch từ kernel đã kiểm chứng và hợp nhất lệnh plugin mẫu.
    pub fn new(session_id: &str) -> Result<Self, String> {
        let mut kernel = build_app_kernel().map_err(|e| e.to_string())?;
        let plugin_manifest = PluginManifest {
            id: "plugin.usage".into(),
            contract: ContractVersion::new(1, 15),
            requested_tokens: vec!["bg-base".into(), "accent".into(), "markdown-code".into()],
            requested_services: vec!["Sessions".into(), "Commands".into(), "Toast".into()],
            contributions: vec![ContributionKind::Command, ContributionKind::UiNode],
        };
        let contract = ContractSpec::opencode_v1_19();
        contract
            .validate_manifest(&plugin_manifest)
            .map_err(|e| e.to_string())?;

        let mut plugin_cmds = CommandRegistry::empty();
        plugin_cmds
            .register(
                CommandEntry::new(
                    OrderSlot::new(
                        15,
                        CommandSource::ScriptPlugin("usage".into()),
                        "plugin.usage.summary",
                    ),
                    "Usage Summary",
                    |app: &mut AppState| {
                        app.toasts.push("plugin.usage: 12.4k tokens".into());
                    },
                )
                .with_slash("usage"),
            )
            .map_err(|e| e.to_string())?;

        let commands = kernel
            .commands
            .merge(&plugin_cmds)
            .map_err(|e| e.to_string())?;
        kernel.commands = CommandRegistry::empty();
        let mut app = AppState::from_kernel(kernel, session_id);
        let sched = app.scheduler.clone();
        sched.run_setup(&mut app);

        Ok(Self {
            app,
            commands,
            contract,
        })
    }

    /// Thực thi một [`DriveCommand`] trên đồng hồ ảo và trả [`DriveResponse`].
    pub fn execute(&mut self, cmd: DriveCommand) -> DriveResponse {
        match cmd {
            DriveCommand::Tick(dt) => {
                let changed = self.app.tick(dt);
                DriveResponse::Effects(vec![format!(
                    "tick(now={}ms, changed={changed})",
                    self.app.clock.now_ms()
                )])
            }
            DriveCommand::PushOverlay(entry) => {
                let id = entry.id;
                let effects = self.app.overlays.step(OverlayEvent::Push(entry));
                self.app.overlay_opened(id);
                DriveResponse::Effects(effects.into_iter().map(|e| format!("{e:?}")).collect())
            }
            DriveCommand::PressEscape => {
                let effects = self.app.overlays.step(OverlayEvent::Escape);
                let disp = self.app.overlay_dispatcher.clone();
                disp.apply_effects(&effects, &mut self.app);
                let mut log = Vec::new();
                for eff in effects {
                    match eff {
                        OverlayEffect::Dismissed { id, restore_focus } => {
                            if let Some(focus) = restore_focus {
                                self.app.active_focus = Some(focus);
                            }
                            self.app.overlay_closed(id);
                            log.push(format!("dismissed:{id}"));
                        }
                        OverlayEffect::Blocked { id } => {
                            log.push(format!("blocked:{id}"));
                        }
                    }
                }
                DriveResponse::Effects(log)
            }
            DriveCommand::CloseOverlay(id) => {
                let effects = self.app.overlays.step(OverlayEvent::Close(id));
                let disp = self.app.overlay_dispatcher.clone();
                disp.apply_effects(&effects, &mut self.app);
                let mut log = Vec::new();
                for eff in effects {
                    if let OverlayEffect::Dismissed { id, restore_focus } = eff {
                        if let Some(focus) = restore_focus {
                            self.app.active_focus = Some(focus);
                        }
                        self.app.overlay_closed(id);
                        log.push(format!("closed:{id}"));
                    }
                }
                DriveResponse::Effects(log)
            }
            DriveCommand::ClearOverlayKind(kind) => {
                let effects = self.app.overlays.step(OverlayEvent::ClearKind(kind));
                let mut log = Vec::new();
                for eff in effects {
                    if let OverlayEffect::Dismissed { id, restore_focus } = eff {
                        if let Some(focus) = restore_focus {
                            self.app.active_focus = Some(focus);
                        }
                        self.app.overlay_closed(id);
                        log.push(format!("cleared:{id}"));
                    }
                }
                DriveResponse::Effects(log)
            }
            DriveCommand::QueueStep(ev) => {
                let rows = self.app.queue.rows(&self.app.queue_items);
                let base = self.app.queue.base_rows(&self.app.queue_items);
                let effects = self.app.queue.step(ev, &rows, &base);
                let mut out = Vec::new();
                for eff in effects {
                    match eff {
                        QueueEffect::Load(draft) => {
                            self.app.slots.get_mut(&COMPOSER_SLOT).draft_text = draft.text.clone();
                            out.push(format!("queue.load:{}", draft.text));
                        }
                        QueueEffect::Restore { stash, keep, .. } => {
                            let merged = keep.map_or_else(
                                || stash.text.clone(),
                                |k| merged_text(&stash.text, &k.text),
                            );
                            self.app.slots.get_mut(&COMPOSER_SLOT).draft_text = merged;
                            out.push("queue.restore".into());
                        }
                        QueueEffect::Merge { text, .. } => {
                            let slot = self.app.slots.get_mut(&COMPOSER_SLOT);
                            slot.draft_text = merged_text(&slot.draft_text, &text);
                            out.push(format!("queue.merge:{text}"));
                        }
                        QueueEffect::Run { attempt, operation } => {
                            out.push(format!("queue.run:{}({})", attempt.0, operation.id()));
                        }
                        QueueEffect::Abort { attempt } => {
                            out.push(format!("queue.abort:{}", attempt.0));
                        }
                        QueueEffect::Failed(why) => {
                            out.push(format!("queue.failed:{}", why.unwrap_or_default()));
                        }
                        QueueEffect::Reverted => out.push("queue.reverted".into()),
                        QueueEffect::UndoShell => out.push("queue.undo_shell".into()),
                    }
                }
                DriveResponse::Effects(out)
            }
            DriveCommand::StorageSet { key, value } => {
                let effects = self.app.storage.step(WriteBehindEvent::Set { key, value });
                DriveResponse::Effects(effects.into_iter().map(|e| format!("{e:?}")).collect())
            }
            DriveCommand::StorageDropKey(drop_key) => {
                let effects = self
                    .app
                    .storage
                    .step(WriteBehindEvent::Drop(Box::new(move |k, _| *k == drop_key)));
                DriveResponse::Effects(effects.into_iter().map(|e| format!("{e:?}")).collect())
            }
            DriveCommand::StorageFlush { succeed, err } => {
                let flush_effs = self.app.storage.step(WriteBehindEvent::FlushRequested);
                let mut log = Vec::new();
                for eff in flush_effs {
                    if let WriteBehindEffect::WriteBatch { attempt, batch } = eff {
                        if succeed {
                            for (k, v) in batch.iter() {
                                self.app.disk_store.insert(k.clone(), v.clone());
                            }
                            let ack = self
                                .app
                                .storage
                                .step(WriteBehindEvent::WriteSucceeded { attempt });
                            log.push(format!(
                                "write.ok(attempt={}, keys={}, next_effects={})",
                                attempt.0,
                                batch.len(),
                                ack.len()
                            ));
                        } else {
                            let fail = self.app.storage.step(WriteBehindEvent::WriteFailed {
                                attempt,
                                error: err.clone(),
                            });
                            log.push(format!(
                                "write.fail(attempt={}, next_effects={})",
                                attempt.0,
                                fail.len()
                            ));
                        }
                    }
                }
                DriveResponse::Effects(log)
            }
            DriveCommand::RenderUi { outline, profile } => {
                let issues = check_outline(&outline, &profile);
                let nodes = parse_outline(&outline);
                let html = fold_outline(&nodes, &SemanticHtmlAlgebra);
                let box_preview =
                    fold_outline(&nodes, &AnsiBoxAlgebra { styled_ansi: false }).join("\n");
                self.app.latest_ui_issues = issues.clone();
                self.app.latest_ui_html = html.clone();
                self.app.latest_ui_box = box_preview.clone();
                DriveResponse::UiRendered {
                    issues,
                    html,
                    box_preview,
                }
            }
            DriveCommand::RunCommand(id) => {
                let ran = self.commands.execute(&id, &mut self.app);
                DriveResponse::Effects(vec![format!("cmd({id}) -> {ran}")])
            }
            DriveCommand::UiState => DriveResponse::State(self.collect_ui_state()),
            DriveCommand::UiSnapshot => DriveResponse::Snapshot(self.collect_ui_snapshot()),
        }
    }

    fn collect_ui_state(&self) -> DriveStateReport {
        let mut elems = Vec::new();
        let mut num = 1u64;
        elems.push(DriveUiElement {
            num,
            id: "composer.input".into(),
            role: "textbox",
            label: self
                .app
                .slots
                .try_get(&COMPOSER_SLOT)
                .map_or_else(String::new, |c| c.draft_text.clone()),
            interactive: true,
        });
        num += 1;
        for row in self.app.queue.rows(&self.app.queue_items) {
            elems.push(DriveUiElement {
                num,
                id: format!("queue/{}", row.id),
                role: "button",
                label: row.text,
                interactive: !row.pending,
            });
            num += 1;
        }
        for overlay in self.app.overlays.entries() {
            elems.push(DriveUiElement {
                num,
                id: overlay.id.to_owned(),
                role: "dialog",
                label: format!("{:?}", overlay.kind),
                interactive: true,
            });
            num += 1;
        }
        DriveStateReport {
            now_ms: self.app.clock.now_ms(),
            session_id: self.app.session_id.clone(),
            active_focus: self.app.active_focus.clone(),
            overlay_count: self.app.overlays.len(),
            queue_busy: self.app.queue.busy(),
            storage_pending: self.app.storage.has_pending(),
            transcript_version: self.app.transcript_version,
            memo_computations: self.app.timeline_memo.computations(),
            memo_hits: self.app.timeline_memo.hits(),
            interactive_elements: elems,
        }
    }

    fn collect_ui_snapshot(&self) -> Vec<DriveSnapshotNode> {
        let mut nodes = Vec::new();
        let mut num = 1u64;
        let mut root_children = vec!["timeline".to_owned(), "composer.input".to_owned()];
        for overlay in self.app.overlays.entries() {
            root_children.push(overlay.id.to_owned());
        }
        nodes.push(DriveSnapshotNode {
            num,
            id: "shell.root".into(),
            parent: None,
            role: "window",
            label: "OpenCode Rune".into(),
            children: root_children,
        });
        num += 1;

        let timeline_rows = self
            .app
            .slots
            .try_get(&TIMELINE_SLOT)
            .map_or_else(Vec::new, |t| t.rendered_rows.clone());
        nodes.push(DriveSnapshotNode {
            num,
            id: "timeline".into(),
            parent: Some("shell.root".into()),
            role: "region",
            label: format!("Timeline ({} rows)", timeline_rows.len()),
            children: Vec::new(),
        });
        num += 1;

        let draft = self
            .app
            .slots
            .try_get(&COMPOSER_SLOT)
            .map_or_else(String::new, |c| c.draft_text.clone());
        nodes.push(DriveSnapshotNode {
            num,
            id: "composer.input".into(),
            parent: Some("shell.root".into()),
            role: "textbox",
            label: draft,
            children: Vec::new(),
        });
        num += 1;

        for overlay in self.app.overlays.entries() {
            nodes.push(DriveSnapshotNode {
                num,
                id: overlay.id.to_owned(),
                parent: Some("shell.root".into()),
                role: "dialog",
                label: overlay.id.to_owned(),
                children: Vec::new(),
            });
            num += 1;
        }
        nodes
    }
}

/// Chạy kịch bản mô phỏng end-to-end tất định kết nối đầy đủ 8 bước kiến trúc.
pub fn run_demo_scenario() -> Result<String, String> {
    let mut drive = DriveRunner::new("sess-115")?;

    // Bước 1 & 2: Chạy tick (tính memo 1 lần) rồi tick lại cùng version (trúng đệm)
    let _ = drive.execute(DriveCommand::Tick(16));
    let _ = drive.execute(DriveCommand::Tick(16));

    // Bước 7: Chạy lệnh từ feature Rust và script plugin + kiểm tra &dyn McpHost
    let _ = drive.execute(DriveCommand::RunCommand("plugin.usage.summary".into()));
    let host_summary = summarize_mcp_host(&drive.app);
    notify_host(&mut drive.app, true, "Kernel", &host_summary);

    // Bước 4: Kịch bản PromptQueue với Undo doubt recovery
    drive.app.queue_items = vec![
        QueueRow {
            id: "q1".into(),
            text: "refactor scheduler".into(),
            files: 0,
            pending: false,
        },
        QueueRow {
            id: "q2".into(),
            text: "add drive tests".into(),
            files: 1,
            pending: false,
        },
    ];
    let _ = drive.execute(DriveCommand::QueueStep(QueueEvent::EditStart {
        id: "q1".into(),
        reverted: false,
        draft: Draft {
            text: "nháp đang gõ".into(),
            caret: 12,
            files: Vec::new(),
            shell: false,
        },
        loaded: Draft {
            text: "refactor scheduler".into(),
            caret: 18,
            files: Vec::new(),
            shell: false,
        },
    }));
    let _ = drive.execute(DriveCommand::QueueStep(QueueEvent::Requested {
        operation: QueueOperation::Steer { id: "q2".into() },
        now: 1.0,
    }));
    let running_attempt = drive
        .app
        .queue
        .running()
        .map(|(a, _)| a)
        .unwrap_or(Attempt(1));
    let _ = drive.execute(DriveCommand::QueueStep(QueueEvent::Succeeded {
        attempt: running_attempt,
        now: 1.5,
    }));
    let _ = drive.execute(DriveCommand::QueueStep(QueueEvent::EditCancel));

    // Bước 5: WriteBehind với mid-flush write + Drop không hồi sinh + retry
    let _ = drive.execute(DriveCommand::StorageSet {
        key: "draft:q1".into(),
        value: "v1".into(),
    });
    let _ = drive.execute(DriveCommand::StorageSet {
        key: "draft:q2".into(),
        value: "v1".into(),
    });
    let _ = drive.execute(DriveCommand::StorageDropKey("draft:q2".into()));
    let _ = drive.execute(DriveCommand::StorageFlush {
        succeed: true,
        err: String::new(),
    });

    // Bước 6: DSL UI sinh + BudgetProfile::CARD + fold_outline (ANSI + HTML)
    let outline = "\
box Trạng thái Kernel
  kv Pha: {done} 4 pha Kahn
  say agent {rune}: Đã xác minh xong.
    tools kernel, drive";
    let ui_res = drive.execute(DriveCommand::RenderUi {
        outline: outline.into(),
        profile: BudgetProfile::CARD,
    });
    let ui_issues = match ui_res {
        DriveResponse::UiRendered { issues, .. } => issues.len(),
        _ => 0,
    };

    // Bước 3: OverlayStack với lớp barrier không cho phép Escape
    let _ = drive.execute(DriveCommand::PushOverlay(
        OverlayEntry::new("popover.menu", OverlayKind::Popover).with_return_focus("composer.input"),
    ));
    let _ = drive.execute(DriveCommand::PushOverlay(
        OverlayEntry::new("modal.confirm", OverlayKind::Dialog)
            .with_dismiss_on_escape(false)
            .with_return_focus("popover.menu"),
    ));
    let blocked = drive.execute(DriveCommand::PressEscape);
    let _ = drive.execute(DriveCommand::CloseOverlay("modal.confirm"));
    let escaped = drive.execute(DriveCommand::PressEscape);

    let state = match drive.execute(DriveCommand::UiState) {
        DriveResponse::State(s) => s,
        _ => return Err("không lấy được UiState".into()),
    };
    let snap = match drive.execute(DriveCommand::UiSnapshot) {
        DriveResponse::Snapshot(s) => s,
        _ => return Err("không lấy được UiSnapshot".into()),
    };

    // Chạy kiểm chứng các hàm phụ trợ còn lại để báo cáo tổng quan gọn gàng
    let docs_ok = catalog_docs(Some("say")).is_ok();
    let sched_count = drive.app.scheduler.system_count();
    let per_server_count = drive.app.scheduler.per_server_names().len();
    let order_ids = drive.commands.ordered_ids();

    Ok(format!(
        "OpenCode Rune (`mini-rune-shell`) — 100% pure std Rust 2024\n\
         Kernel: features={}, systems={sched_count}, per_server={per_server_count}, commands={order_ids:?}\n\
         Slots & Memo: version={}, computations={}, hits={}\n\
         Overlays: blocked={blocked:?}, escaped={escaped:?}, focus={:?}\n\
         WriteBehind disk keys: {:?}\n\
         Generative UI (`mini-rune-parts`): issues={ui_issues}, docs_ok={docs_ok}\n\
         Drive: now={}ms, snapshot_nodes={}",
        drive.app.features.len(),
        state.transcript_version,
        state.memo_computations,
        state.memo_hits,
        state.active_focus,
        drive.app.disk_store.keys().collect::<Vec<_>>(),
        state.now_ms,
        snap.len()
    ))
}

fn main() {
    match run_demo_scenario() {
        Ok(summary) => println!("{summary}"),
        Err(err) => {
            eprintln!("Lỗi chạy kịch bản: {err}");
            std::process::exit(1);
        }
    }
}

// ============================================================================
// KIỂM THỬ ĐƠN VỊ & LUẬT ĐẠI SỐ (46 UNIT TESTS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn test_01_slot_assigns_stable_dense_index_and_supports_non_send_types() {
        static LOCAL_RC_SLOT: Slot<Rc<RefCell<u32>>> = Slot::new();
        fn assert_sync<T: Sync>(_: &T) {}
        assert_sync(&LOCAL_RC_SLOT);

        let i1 = LOCAL_RC_SLOT.index();
        let i2 = LOCAL_RC_SLOT.index();
        assert_eq!(i1, i2);
        assert_eq!(LOCAL_RC_SLOT.assigned_index(), Some(i1));

        let mut slots = StateSlots::new();
        let rc = Rc::new(RefCell::new(7));
        slots.insert(&LOCAL_RC_SLOT, Rc::clone(&rc));
        *slots.get(&LOCAL_RC_SLOT).borrow_mut() += 5;
        assert_eq!(*rc.borrow(), 12);
    }

    #[test]
    fn test_02_tracked_versions_and_presence_invalidation_without_unsafe() {
        static LAZY_SLOT: Slot<String> = Slot::new();
        let mut slots = StateSlots::new();
        let mut tracker = ReadTracker::new();

        assert_eq!(slots.try_get_tracked(&LAZY_SLOT, &mut tracker), None);
        assert!(!tracker.is_stale(&slots));

        slots.insert(&LAZY_SLOT, "khởi tạo".into());
        assert!(tracker.is_stale(&slots));

        let mut tracker2 = ReadTracker::new();
        assert_eq!(
            slots.get_tracked(&LAZY_SLOT, &mut tracker2).unwrap(),
            "khởi tạo"
        );
        assert!(!tracker2.is_stale(&slots));

        let _ = slots.touch(&LAZY_SLOT);
        assert!(tracker2.is_stale(&slots));
        assert_eq!(slots.version(&LAZY_SLOT), Some(1));
    }

    #[test]
    fn test_03_state_slots_get_two_mut_and_duplicate_rejection() {
        static SLOT_A: Slot<u32> = Slot::new();
        static SLOT_B: Slot<u32> = Slot::new();
        let mut slots = StateSlots::new();
        slots.insert(&SLOT_A, 10);
        slots.insert(&SLOT_B, 20);

        {
            let (a, b) = slots.get_two_mut(&SLOT_A, &SLOT_B).unwrap();
            *a += *b;
            *b += 5;
        }
        assert_eq!(*slots.get(&SLOT_A), 30);
        assert_eq!(*slots.get(&SLOT_B), 25);
        assert!(matches!(
            slots.get_two_mut(&SLOT_A, &SLOT_A),
            Err(SlotError::DuplicateTwoMut { .. })
        ));
    }

    #[test]
    fn test_04_memo_recomputes_only_when_transcript_version_advances() {
        let mut memo = Memo::new();
        let r1 = memo.get_or_compute(1, || vec!["a".to_string()]).clone();
        let r2 = memo
            .get_or_compute(1, || vec!["should-not-run".to_string()])
            .clone();
        assert_eq!(r1, r2);
        assert_eq!(memo.computations(), 1);
        assert_eq!(memo.hits(), 1);

        let r3 = memo.get_or_compute(2, || vec!["b".to_string()]).clone();
        assert_eq!(r3, vec!["b".to_string()]);
        assert_eq!(memo.computations(), 2);
        memo.invalidate();
        assert_eq!(memo.cached_version(), None);
    }

    #[test]
    fn test_05_topo_sort_graph_is_registration_order_independent() {
        let a = TopoNode {
            id: "alpha",
            group_rank: 0,
            tie_priority: 0,
            after: vec![],
        };
        let b = TopoNode {
            id: "beta",
            group_rank: 0,
            tie_priority: 0,
            after: vec!["alpha"],
        };
        let c = TopoNode {
            id: "gamma",
            group_rank: 0,
            tie_priority: 0,
            after: vec![],
        };
        let d = TopoNode {
            id: "delta",
            group_rank: 0,
            tie_priority: 0,
            after: vec!["beta", "gamma"],
        };

        let r1 = topo_sort_graph(&[a.clone(), b.clone(), c.clone(), d.clone()], 1).unwrap();
        let r2 = topo_sort_graph(&[d.clone(), c.clone(), b.clone(), a.clone()], 1).unwrap();
        let r3 = topo_sort_graph(&[c, a, d, b], 1).unwrap();

        assert_eq!(r1, r2);
        assert_eq!(r2, r3);
        assert_eq!(r1[0], vec!["alpha", "beta", "gamma", "delta"]);
    }

    #[test]
    fn test_06_topo_sort_rejects_self_cycle_and_multi_node_cycle() {
        let self_cycle = vec![TopoNode {
            id: "loop",
            group_rank: 0,
            tie_priority: 0,
            after: vec!["loop"],
        }];
        assert_eq!(
            topo_sort_graph(&self_cycle, 1),
            Err(TopoError::SelfDependency("loop"))
        );

        let cycle = vec![
            TopoNode {
                id: "a",
                group_rank: 0,
                tie_priority: 0,
                after: vec!["c"],
            },
            TopoNode {
                id: "b",
                group_rank: 0,
                tie_priority: 0,
                after: vec!["a"],
            },
            TopoNode {
                id: "c",
                group_rank: 0,
                tie_priority: 0,
                after: vec!["b"],
            },
        ];
        assert!(matches!(
            topo_sort_graph(&cycle, 1),
            Err(TopoError::Cycle { rank: 0, .. })
        ));
    }

    #[test]
    fn test_07_kernel_builder_rejects_backward_cross_phase_and_missing_dep() {
        fn noop(_: &mut (), _: u64) -> bool {
            false
        }
        let s_in = Stage::new(Phase::Ingest, "ingest.a");
        let s_react = Stage::new(Phase::React, "react.a");

        let mut b1 = KernelBuilder::<(), Unbuilt>::new();
        b1.add_stages(&[s_in, s_react]);
        b1.schedule(s_in, "early", noop).after("late");
        b1.schedule(s_react, "late", noop);
        assert!(matches!(
            b1.build(),
            Err(KernelBuildError::Topo(TopoError::BackwardDependency { .. }))
        ));

        let mut b2 = KernelBuilder::<(), Unbuilt>::new();
        b2.add_stage(s_in);
        b2.schedule(s_in, "sys", noop).after("ghost");
        assert!(matches!(
            b2.build(),
            Err(KernelBuildError::Topo(TopoError::MissingDependency { .. }))
        ));
    }

    #[test]
    fn test_08_kernel_builder_rejects_duplicate_stage_and_undeclared_stage() {
        fn noop(_: &mut (), _: u64) -> bool {
            false
        }
        let s1 = Stage::new(Phase::Ingest, "dup");
        let s2 = Stage::new(Phase::Derive, "dup");
        let mut b1 = KernelBuilder::<(), Unbuilt>::new();
        b1.add_stages(&[s1, s2]);
        assert_eq!(
            b1.build().unwrap_err(),
            KernelBuildError::DuplicateStage("dup")
        );

        let s_missing = Stage::new(Phase::Persist, "missing");
        let mut b2 = KernelBuilder::<(), Unbuilt>::new();
        b2.schedule(s_missing, "sys", noop);
        assert!(matches!(
            b2.build(),
            Err(KernelBuildError::UndeclaredStage {
                system: "sys",
                stage: "missing",
                phase: Phase::Persist
            })
        ));
    }

    #[test]
    fn test_09_kernel_arc_schedule_avoids_split_borrow_conflict() {
        let kernel = build_app_kernel().unwrap();
        let mut app = AppState::from_kernel(kernel, "s-arc");
        let arc1 = app.scheduler.schedule_arc().unwrap();
        let arc2 = app.scheduler.schedule_arc().unwrap();
        assert!(Arc::ptr_eq(&arc1, &arc2));
        assert!(app.tick(16));
        assert_eq!(app.slots.get(&MCP_SLOT).refreshed_ticks, 1);
    }

    #[test]
    fn test_10_kernel_feature_deduplication_and_lifecycle_hooks() {
        let mut b = KernelBuilder::<AppState, Unbuilt>::new();
        b.add_stages(ALL_STAGES);
        b.add_overlay_key_bands(ALL_KEY_BANDS);
        b.add_overlay_layers(ALL_OVERLAY_LAYERS);
        b.add_escape_bands(ALL_ESCAPE_BANDS);
        b.with_feature(&McpPanelFeature);
        b.with_feature(&TimelineFeature);
        b.with_feature(&TimelineFeature);
        b.add_visibility("vis", |app, shown| app.trace.push(format!("v:{shown}")));
        b.add_close("cls", |app| app.trace.push("closed".into()));
        let k = b.build().unwrap();
        assert_eq!(k.features(), &["feature.mcp", "feature.timeline"]);
        assert!(k.has_feature("feature.timeline"));
        let mut app = AppState::from_kernel(k, "s1");
        let sched = app.scheduler.clone();
        sched.run_visibility(&mut app, true);
        sched.run_close(&mut app);
        assert_eq!(app.trace, vec!["v:true", "closed"]);
    }

    #[test]
    fn test_11_overlay_stack_empty_invariant_and_push_dedup() {
        let mut stack = OverlayStack::new();
        assert!(matches!(stack.state(), OverlayState::Empty));
        assert!(stack.is_empty());

        stack.step(OverlayEvent::Push(OverlayEntry::new(
            "a",
            OverlayKind::Menu,
        )));
        stack.step(OverlayEvent::Push(OverlayEntry::new(
            "b",
            OverlayKind::Popover,
        )));
        stack.step(OverlayEvent::Push(OverlayEntry::new(
            "a",
            OverlayKind::Menu,
        )));
        assert_eq!(stack.len(), 2);
        assert_eq!(stack.top().map(|e| e.id), Some("a"));

        let _ = stack.step(OverlayEvent::Close("a"));
        let _ = stack.step(OverlayEvent::Close("b"));
        assert!(matches!(stack.state(), OverlayState::Empty));
    }

    #[test]
    fn test_12_overlay_escape_blocked_by_non_dismissible_barrier() {
        let mut stack = OverlayStack::new();
        stack.step(OverlayEvent::Push(
            OverlayEntry::new("popover", OverlayKind::Popover).with_return_focus("btn.open"),
        ));
        stack.step(OverlayEvent::Push(
            OverlayEntry::new("confirm", OverlayKind::Dialog)
                .with_dismiss_on_escape(false)
                .with_return_focus("popover"),
        ));

        let blocked = stack.step(OverlayEvent::Escape);
        assert_eq!(blocked, vec![OverlayEffect::Blocked { id: "confirm" }]);
        assert_eq!(stack.len(), 2);
        assert_eq!(stack.top().map(|t| t.id), Some("confirm"));

        let closed = stack.step(OverlayEvent::Close("confirm"));
        assert_eq!(
            closed,
            vec![OverlayEffect::Dismissed {
                id: "confirm",
                restore_focus: Some("popover".into())
            }]
        );
        let escaped = stack.step(OverlayEvent::Escape);
        assert_eq!(
            escaped,
            vec![OverlayEffect::Dismissed {
                id: "popover",
                restore_focus: Some("btn.open".into())
            }]
        );
        assert!(stack.is_empty());
    }

    #[test]
    fn test_13_overlay_clear_kind_dismisses_top_to_bottom_and_restores_focus() {
        let mut stack = OverlayStack::new();
        stack.step(OverlayEvent::Push(
            OverlayEntry::new("pop1", OverlayKind::Popover).with_return_focus("root"),
        ));
        stack.step(OverlayEvent::Push(
            OverlayEntry::new("dlg", OverlayKind::Dialog).with_return_focus("pop1"),
        ));
        stack.step(OverlayEvent::Push(
            OverlayEntry::new("pop2", OverlayKind::Popover).with_return_focus("dlg"),
        ));

        let effects = stack.step(OverlayEvent::ClearKind(OverlayKind::Popover));
        assert_eq!(
            effects,
            vec![
                OverlayEffect::Dismissed {
                    id: "pop2",
                    restore_focus: Some("dlg".into())
                },
                OverlayEffect::Dismissed {
                    id: "pop1",
                    restore_focus: Some("root".into())
                },
            ]
        );
        assert_eq!(stack.entries().len(), 1);
        assert_eq!(stack.top().map(|e| e.id), Some("dlg"));
    }

    #[test]
    fn test_14_overlay_dispatcher_kahn_sorts_layers_and_higher_layer_key_priority() {
        fn render_stub(_: &()) -> String {
            "ok".into()
        }
        fn key_stub(_: &mut (), _: &str) -> bool {
            false
        }
        let mut d = OverlayDispatcher::<()>::new();
        d.add_key_bands(ALL_KEY_BANDS);
        d.add_layers(ALL_OVERLAY_LAYERS);
        d.add_escape_bands(ALL_ESCAPE_BANDS);

        // Đăng ký ngược thứ tự: MODAL > SHEET về tầng hiển thị cùng dải hoặc gần nhau
        d.register_overlay(
            OverlayRegistration::new("top.modal")
                .with_render(LAYER_MODAL, render_stub)
                .with_key_in(BAND_MID, key_stub),
        );
        d.register_overlay(
            OverlayRegistration::new("mid.sheet")
                .with_render(LAYER_SHEET, render_stub)
                .with_key_in(BAND_MID, key_stub),
        );
        d.register_overlay(
            OverlayRegistration::new("sub.sheet")
                .with_render(LAYER_SHEET, render_stub)
                .above("mid.sheet"),
        );
        d.resolve().unwrap();

        assert_eq!(
            d.render_order(),
            vec!["mid.sheet", "sub.sheet", "top.modal"]
        );
        // Cùng key_band MID: tầng thị giác cao hơn (LAYER_MODAL) bắt phím trước LAYER_SHEET
        assert_eq!(d.key_order(), vec!["top.modal", "mid.sheet"]);
    }

    #[test]
    fn test_15_overlay_dispatcher_rejects_above_cycle_and_backward_band() {
        fn render_stub(_: &()) -> String {
            "ok".into()
        }
        let mut d = OverlayDispatcher::<()>::new();
        d.add_key_bands(ALL_KEY_BANDS);
        d.add_layers(ALL_OVERLAY_LAYERS);
        d.register_overlay(
            OverlayRegistration::new("a")
                .with_render(LAYER_SHEET, render_stub)
                .above("b"),
        );
        d.register_overlay(
            OverlayRegistration::new("b")
                .with_render(LAYER_SHEET, render_stub)
                .above("a"),
        );
        assert!(matches!(
            d.resolve(),
            Err(OverlayResolveError::Topo(TopoError::Cycle { .. }))
        ));

        let mut d2 = OverlayDispatcher::<()>::new();
        d2.add_key_bands(ALL_KEY_BANDS);
        d2.add_layers(ALL_OVERLAY_LAYERS);
        d2.register_overlay(
            OverlayRegistration::new("lower")
                .with_render(LAYER_SHEET, render_stub)
                .above("higher"),
        );
        d2.register_overlay(
            OverlayRegistration::new("higher").with_render(LAYER_MODAL, render_stub),
        );
        assert!(matches!(
            d2.resolve(),
            Err(OverlayResolveError::Topo(
                TopoError::BackwardDependency { .. }
            ))
        ));
    }

    #[test]
    fn test_16_seq_attempt_monotonic_and_stale_reply_discarded() {
        let mut seq = Seq::new();
        let a1 = seq.next_attempt();
        let a2 = seq.next_attempt();
        assert!(a1 < a2);
        assert_eq!(a1, Attempt(1));
        assert_eq!(a2, Attempt(2));

        let mut q = PromptQueue::new();
        let items = vec![QueueRow {
            id: "r1".into(),
            text: "first".into(),
            files: 0,
            pending: false,
        }];
        let eff = q.step(
            QueueEvent::Requested {
                operation: QueueOperation::Steer { id: "r1".into() },
                now: 1.0,
            },
            &items,
            &items,
        );
        let active_attempt = match &eff[0] {
            QueueEffect::Run { attempt, .. } => *attempt,
            other => panic!("kỳ vọng Run, nhận {other:?}"),
        };
        let stale = Attempt(active_attempt.0 + 99);
        assert!(
            q.step(
                QueueEvent::Succeeded {
                    attempt: stale,
                    now: 2.0,
                },
                &items,
                &items
            )
            .is_empty()
        );
        assert!(
            q.step(
                QueueEvent::Failed {
                    attempt: stale,
                    hidden: vec!["r1".into()],
                    why: Some("stale err".into()),
                    now: 2.0,
                },
                &items,
                &items
            )
            .is_empty()
        );
        assert!(q.busy());
    }

    #[test]
    fn test_17_prompt_queue_editing_while_mutating_and_optimistic_hiding() {
        let mut q = PromptQueue::new();
        let items = vec![
            QueueRow {
                id: "q1".into(),
                text: "one".into(),
                files: 0,
                pending: false,
            },
            QueueRow {
                id: "q2".into(),
                text: "two".into(),
                files: 0,
                pending: false,
            },
        ];
        let base = q.base_rows(&items);
        let load = q.step(
            QueueEvent::EditStart {
                id: "q1".into(),
                reverted: false,
                draft: Draft {
                    text: "stash".into(),
                    caret: 5,
                    files: vec![],
                    shell: false,
                },
                loaded: Draft {
                    text: "one".into(),
                    caret: 3,
                    files: vec![],
                    shell: false,
                },
            },
            &items,
            &base,
        );
        assert!(matches!(load.as_slice(), [QueueEffect::Load(_)]));
        assert!(matches!(q.state, QueueState::Editing { .. }));

        let run = q.step(
            QueueEvent::Requested {
                operation: QueueOperation::Remove { id: "q2".into() },
                now: 1.0,
            },
            &items,
            &base,
        );
        assert!(matches!(q.state, QueueState::EditingWhileMutating { .. }));
        assert!(matches!(run.as_slice(), [QueueEffect::Run { .. }]));
        // q2 bị ẩn lạc quan ngay lập tức trong khi đang chạy Remove
        let visible = q.rows(&items);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, "q1");
        assert_eq!(q.edit().map(|e| e.stash.text.as_str()), Some("stash"));
    }

    #[test]
    fn test_18_prompt_queue_undo_doubt_recovery_and_gone_expiry() {
        let mut q = PromptQueue::new();
        let items = vec![QueueRow {
            id: "u1".into(),
            text: "restore me".into(),
            files: 0,
            pending: false,
        }];
        let eff = q.step(
            QueueEvent::UndoRequested {
                id: "u1".into(),
                text: "restore me".into(),
                files: vec!["a.rs".into()],
                shell: false,
                now: 10.0,
            },
            &items,
            &items,
        );
        let attempt = match &eff[0] {
            QueueEffect::Run { attempt, .. } => *attempt,
            _ => panic!("phải phát Run"),
        };
        let _ = q.step(
            QueueEvent::Failed {
                attempt,
                hidden: vec![],
                why: Some("network lost".into()),
                now: 12.0,
            },
            &items,
            &items,
        );
        assert_eq!(q.doubted(), Some("u1"));

        // Synced báo u1 đã biến mất khỏi hàng đợi mà chưa tới transcript => gộp lại!
        let sync_eff = q.step(
            QueueEvent::Synced {
                ids: vec![],
                delivered: false,
                show: None,
            },
            &[],
            &[],
        );
        assert_eq!(
            sync_eff,
            vec![QueueEffect::Merge {
                text: "restore me".into(),
                files: vec!["a.rs".into()]
            }]
        );
        assert_eq!(q.doubted(), None);
    }

    #[test]
    fn test_19_prompt_queue_edit_remap_updates_pending_operations() {
        let mut q = PromptQueue::new();
        let items = vec![
            QueueRow {
                id: "a".into(),
                text: "A".into(),
                files: 0,
                pending: false,
            },
            QueueRow {
                id: "b".into(),
                text: "B".into(),
                files: 0,
                pending: false,
            },
        ];
        let _ = q.step(
            QueueEvent::EditStart {
                id: "a".into(),
                reverted: false,
                draft: Draft::default(),
                loaded: Draft {
                    text: "A".into(),
                    caret: 1,
                    files: vec![],
                    shell: false,
                },
            },
            &items,
            &items,
        );
        let confirm = q.step(
            QueueEvent::EditConfirm {
                delivery: Delivery::Queue,
                reverted: false,
                prompt: Draft {
                    text: "A2".into(),
                    caret: 2,
                    files: vec![],
                    shell: false,
                },
                ids: vec!["a_new".into(), "b_new".into()],
                now: 1.0,
            },
            &items,
            &items,
        );
        let attempt = confirm
            .iter()
            .find_map(|e| match e {
                QueueEffect::Run { attempt, .. } => Some(*attempt),
                _ => None,
            })
            .unwrap();
        let _ = q.step(
            QueueEvent::Requested {
                operation: QueueOperation::Remove { id: "b".into() },
                now: 2.0,
            },
            &items,
            &items,
        );
        let next = q.step(QueueEvent::Succeeded { attempt, now: 3.0 }, &items, &items);
        match next.as_slice() {
            [QueueEffect::Run { operation, .. }] => assert_eq!(operation.id(), "b_new"),
            other => panic!("kỳ vọng remap b -> b_new, nhận {other:?}"),
        }
        assert_eq!(q.origin("b_new"), "b");
    }

    #[test]
    fn test_20_prompt_queue_undo_shell_and_reverted_guards() {
        let mut q = PromptQueue::new();
        let items = vec![QueueRow {
            id: "x".into(),
            text: "cmd".into(),
            files: 0,
            pending: false,
        }];
        let eff1 = q.step(
            QueueEvent::UndoRequested {
                id: "x".into(),
                text: "cmd".into(),
                files: vec![],
                shell: true,
                now: 1.0,
            },
            &items,
            &items,
        );
        assert_eq!(eff1, vec![QueueEffect::UndoShell]);

        let eff2 = q.step(
            QueueEvent::EditStart {
                id: "x".into(),
                reverted: true,
                draft: Draft::default(),
                loaded: Draft::default(),
            },
            &items,
            &items,
        );
        assert_eq!(eff2, vec![QueueEffect::Reverted]);
    }

    #[test]
    fn test_21_write_behind_mid_flush_queued_overrides_in_flight_on_failure() {
        let mut wb = WriteBehind::new(100);
        let e1 = wb.step(WriteBehindEvent::Set {
            key: "k1".to_string(),
            value: "v1".to_string(),
        });
        assert!(matches!(
            e1.as_slice(),
            [WriteBehindEffect::ArmTimer { .. }]
        ));

        let e2 = wb.step(WriteBehindEvent::FlushRequested);
        let a_flush = match &e2[1] {
            WriteBehindEffect::WriteBatch { attempt, batch } => {
                assert_eq!(batch.get(&"k1".to_string()).map(String::as_str), Some("v1"));
                *attempt
            }
            _ => panic!("kỳ vọng WriteBatch"),
        };

        // Ghi đè k1 thành v2 trong lúc đang flushing
        assert!(
            wb.step(WriteBehindEvent::Set {
                key: "k1".to_string(),
                value: "v2".to_string()
            })
            .is_empty()
        );
        let fail = wb.step(WriteBehindEvent::WriteFailed {
            attempt: a_flush,
            error: "disk busy".into(),
        });
        assert!(matches!(
            fail.as_slice(),
            [
                WriteBehindEffect::ArmTimer { delay_ms: 100, .. },
                WriteBehindEffect::ReportError(_)
            ]
        ));
        match wb.state() {
            WriteBehindState::Scheduled { pending, .. } => {
                assert_eq!(
                    pending.get(&"k1".to_string()).map(String::as_str),
                    Some("v2")
                );
            }
            other => panic!("kỳ vọng Scheduled, nhận {other:?}"),
        }
    }

    #[test]
    fn test_22_write_behind_drop_no_resurrection_law() {
        let mut wb = WriteBehind::new(50);
        wb.step(WriteBehindEvent::Set {
            key: "dead".to_string(),
            value: "1".to_string(),
        });
        wb.step(WriteBehindEvent::Set {
            key: "alive".to_string(),
            value: "1".to_string(),
        });
        let flush = wb.step(WriteBehindEvent::FlushRequested);
        let attempt = match &flush[1] {
            WriteBehindEffect::WriteBatch { attempt, .. } => *attempt,
            _ => panic!("kỳ vọng WriteBatch"),
        };

        // Ghi thêm bản mới cho cả khóa sắp bị drop
        wb.step(WriteBehindEvent::Set {
            key: "dead".to_string(),
            value: "2".to_string(),
        });
        // Drop quét cả in_flight và queued!
        wb.step(WriteBehindEvent::Drop(Box::new(|k, _| k == "dead")));

        // Lỗi ghi xảy ra => khóa đã Drop TUYỆT ĐỐI không được hồi sinh vào pending
        let _ = wb.step(WriteBehindEvent::WriteFailed {
            attempt,
            error: "io err".into(),
        });
        match wb.state() {
            WriteBehindState::Scheduled { pending, .. } => {
                assert_eq!(pending.get(&"dead".to_string()), None);
                assert_eq!(
                    pending.get(&"alive".to_string()).map(String::as_str),
                    Some("1")
                );
            }
            other => panic!("kỳ vọng Scheduled chỉ còn alive, nhận {other:?}"),
        }
    }

    #[test]
    fn test_23_write_behind_backoff_doubles_and_caps_at_64x() {
        let mut wb = WriteBehind::new(10);
        wb.step(WriteBehindEvent::Set {
            key: "k".to_string(),
            value: "v".to_string(),
        });

        let expected_delays = [10, 20, 40, 80, 160, 320, 640, 640, 640];
        for expected in expected_delays {
            let flush = wb.step(WriteBehindEvent::FlushRequested);
            let attempt = match &flush[1] {
                WriteBehindEffect::WriteBatch { attempt, .. } => *attempt,
                _ => panic!("kỳ vọng WriteBatch"),
            };
            let fail = wb.step(WriteBehindEvent::WriteFailed {
                attempt,
                error: "retry".into(),
            });
            match &fail[0] {
                WriteBehindEffect::ArmTimer { delay_ms, .. } => assert_eq!(*delay_ms, expected),
                other => panic!("kỳ vọng ArmTimer, nhận {other:?}"),
            }
        }
    }

    #[test]
    fn test_24_write_behind_stale_attempt_and_close_semantics() {
        let mut wb = WriteBehind::new(100);
        let e1 = wb.step(WriteBehindEvent::Set {
            key: "a".to_string(),
            value: "1".to_string(),
        });
        let t_attempt = match e1[0] {
            WriteBehindEffect::ArmTimer { attempt, .. } => attempt,
            _ => panic!("kỳ vọng ArmTimer"),
        };
        // TimerFired sai attempt bị bỏ qua
        assert!(
            wb.step(WriteBehindEvent::TimerFired {
                attempt: Attempt(t_attempt.0 + 42)
            })
            .is_empty()
        );
        // CloseRequested khi đang Scheduled sẽ xả batch cuối và đặt closing = true
        let close = wb.step(WriteBehindEvent::CloseRequested);
        let w_attempt = match close[1] {
            WriteBehindEffect::WriteBatch { attempt, .. } => attempt,
            _ => panic!("kỳ vọng WriteBatch"),
        };
        assert!(wb.is_closed());
        assert_eq!(
            wb.step(WriteBehindEvent::Set {
                key: "b".to_string(),
                value: "2".to_string()
            }),
            vec![WriteBehindEffect::RejectClosed]
        );
        let _ = wb.step(WriteBehindEvent::WriteSucceeded { attempt: w_attempt });
        assert!(matches!(wb.state(), WriteBehindState::Closed));
    }

    #[test]
    fn test_25_write_behind_drop_empties_scheduled_cancels_timer() {
        let mut wb = WriteBehind::new(100);
        wb.step(WriteBehindEvent::Set {
            key: "tmp".to_string(),
            value: "1".to_string(),
        });
        let eff = wb.step(WriteBehindEvent::Drop(Box::new(|k, _| k == "tmp")));
        assert_eq!(eff, vec![WriteBehindEffect::CancelTimer]);
        assert!(matches!(wb.state(), WriteBehindState::Idle));
    }

    #[test]
    fn test_26_rune_parts_catalog_examples_all_parse_and_pass_chat_check() {
        assert_eq!(CATALOG.len(), 18);
        for spec in CATALOG {
            let issues = check_outline(spec.example, &BudgetProfile::CHAT);
            assert!(
                issues.is_empty(),
                "ví dụ của `{}` gặp lỗi: {issues:?}",
                spec.name
            );
        }
    }

    #[test]
    fn test_27_rune_parts_say_allows_only_tools_and_leaf_rejects_kids() {
        let bad_say = "\
say build: hoàn tất
  tools shell
  text không được phép nằm dưới say";
        let issues = check_outline(bad_say, &BudgetProfile::CHAT);
        assert!(
            issues
                .iter()
                .any(|i| i.msg.contains("`say` takes only `tools` under it"))
        );

        let bad_leaf = "\
box Khung
  text Dòng lá
    item Con trái phép";
        let leaf_issues = check_outline(bad_leaf, &BudgetProfile::CHAT);
        assert!(
            leaf_issues
                .iter()
                .any(|i| i.msg.contains("`text` takes nothing under it"))
        );
    }

    #[test]
    fn test_28_rune_parts_unknown_part_suggestion_and_budget_limits() {
        let typo = "box\n  buton Gửi";
        let issues = check_outline(typo, &BudgetProfile::CARD);
        assert!(
            issues
                .iter()
                .any(|i| i.msg.contains("did you mean `button`?"))
        );

        let too_deep = "\
box 1
  box 2
    box 3
      box 4
        text Quá sâu";
        let deep_issues = check_outline(too_deep, &BudgetProfile::CARD);
        assert!(
            deep_issues
                .iter()
                .any(|i| i.msg.contains("frames nested 4 deep"))
        );
    }

    #[test]
    fn test_29_rune_parts_catamorphism_equivalence_ansi_and_html() {
        let src = "\
box Tổng quan
  kv Trạng thái: {done} Đạt · 4 pha
  say Minh {voice}: chạy kiểm thử";
        let nodes = parse_outline(src);
        let html_via_fold = fold_outline(&nodes, &SemanticHtmlAlgebra);
        let html_direct = to_html(&nodes);
        assert_eq!(html_via_fold, html_direct);
        assert!(html_via_fold.contains("data-tone=\"done\""));
        assert!(html_via_fold.contains("class=\"rp-say\""));

        let box_plain = fold_outline(&nodes, &AnsiBoxAlgebra { styled_ansi: false }).join("\n");
        let box_ansi = fold_outline(&nodes, &AnsiBoxAlgebra { styled_ansi: true }).join("\n");
        assert!(box_plain.contains("┌─ box Tổng quan"));
        assert!(box_plain.contains("[done] Đạt · 4 pha"));
        assert!(box_ansi.contains("\x1b[32m[done]\x1b[0m"));
    }

    #[test]
    fn test_30_rune_parts_note_fence_streaming_and_unclosed_detection() {
        let note = "Mở đầu\n```ui\nbox Đang truyền\n  text dòng 1\n  dòng đang gõ";
        let blocks = parse_note(note, true);
        assert!(matches!(blocks[1], NoteBlock::Ui { open: true, .. }));
        let issues = check_note(note, &BudgetProfile::CARD);
        assert!(issues.iter().any(|i| i.msg.contains("never closed")));
    }

    #[test]
    fn test_31_contract_spec_compat_too_old_compatible_too_new() {
        let spec = ContractSpec::opencode_v1_19();
        assert_eq!(
            spec.check_compat(ContractVersion::new(0, 9)),
            Compat::TooOld
        );
        assert_eq!(
            spec.check_compat(ContractVersion::new(1, 0)),
            Compat::Compatible
        );
        assert_eq!(
            spec.check_compat(ContractVersion::new(1, 19)),
            Compat::Compatible
        );
        assert_eq!(
            spec.check_compat(ContractVersion::new(1, 20)),
            Compat::TooNew
        );
        assert_eq!(
            spec.check_compat(ContractVersion::new(2, 0)),
            Compat::TooNew
        );
        assert_eq!(
            ContractVersion::parse("1.19"),
            Some(ContractVersion::new(1, 19))
        );
        assert_eq!(ContractVersion::parse("1.0.0"), None);
    }

    #[test]
    fn test_32_contract_spec_validates_since_tokens_and_services() {
        let spec = ContractSpec::opencode_v1_19();
        let bad_since = PluginManifest {
            id: "old-target".into(),
            contract: ContractVersion::new(1, 0),
            requested_tokens: vec!["markdown-code".into()],
            requested_services: vec![],
            contributions: vec![],
        };
        assert!(matches!(
            spec.validate_manifest(&bad_since),
            Err(ContractError::UnknownToken { .. })
        ));

        let bad_svc = PluginManifest {
            id: "unknown-svc".into(),
            contract: ContractVersion::new(1, 19),
            requested_tokens: vec!["bg-base".into()],
            requested_services: vec!["MagicRpc".into()],
            contributions: vec![],
        };
        assert!(matches!(
            spec.validate_manifest(&bad_svc),
            Err(ContractError::UnknownService { .. })
        ));
    }

    #[test]
    fn test_33_command_registry_monoid_laws_and_deterministic_order() {
        fn noop(_: &mut ()) {}
        let mut a = CommandRegistry::<()>::empty();
        a.register(CommandEntry::new(
            OrderSlot::new(30, CommandSource::RustFeature("f"), "c.thirty"),
            "30",
            noop,
        ))
        .unwrap();
        let mut b = CommandRegistry::<()>::empty();
        b.register(CommandEntry::new(
            OrderSlot::new(10, CommandSource::ScriptPlugin("p".into()), "p.ten"),
            "10",
            noop,
        ))
        .unwrap();
        let mut c = CommandRegistry::<()>::empty();
        c.register(CommandEntry::new(
            OrderSlot::new(20, CommandSource::RustFeature("g"), "c.twenty"),
            "20",
            noop,
        ))
        .unwrap();

        let e = CommandRegistry::empty();
        assert_eq!(e.merge(&a).unwrap().ordered_ids(), a.ordered_ids());
        assert_eq!(a.merge(&e).unwrap().ordered_ids(), a.ordered_ids());

        let left = a.merge(&b).unwrap().merge(&c).unwrap();
        let right = a.merge(&b.merge(&c).unwrap()).unwrap();
        assert_eq!(left.ordered_ids(), right.ordered_ids());
        assert_eq!(left.ordered_ids(), vec!["p.ten", "c.twenty", "c.thirty"]);
    }

    #[test]
    fn test_34_command_registry_rejects_duplicates_and_supports_slash_exec() {
        fn inc(x: &mut u32) {
            *x += 1;
        }
        let mut reg = CommandRegistry::<u32>::empty();
        reg.register(
            CommandEntry::new(
                OrderSlot::new(10, CommandSource::RustFeature("core"), "core.inc"),
                "Inc",
                inc,
            )
            .with_slash("inc"),
        )
        .unwrap();
        assert!(matches!(
            reg.register(CommandEntry::new(
                OrderSlot::new(20, CommandSource::RustFeature("core"), "core.inc"),
                "DupId",
                inc
            )),
            Err(CommandRegistryError::DuplicateId(_))
        ));
        assert!(matches!(
            reg.register(CommandEntry::new(
                OrderSlot::new(10, CommandSource::RustFeature("core"), "core.other"),
                "DupSlot",
                inc
            )),
            Err(CommandRegistryError::DuplicateOrderSlot(10, _))
        ));

        let mut val = 5u32;
        assert!(reg.by_slash("/inc").is_some());
        assert!(reg.execute("core.inc", &mut val));
        assert_eq!(val, 6);
    }

    #[test]
    fn test_35_object_safe_host_traits_work_through_dyn() {
        let kernel = build_app_kernel().unwrap();
        let mut app = AppState::from_kernel(kernel, "dyn-sess");
        let summary = summarize_mcp_host(&app);
        assert!(summary.contains("session=dyn-sess"));
        assert!(summary.contains("servers=1"));
        notify_host(&mut app, false, "MCP", "timeout");
        assert_eq!(app.toasts, vec!["FAIL MCP: timeout"]);
    }

    #[test]
    fn test_36_drive_simulation_replay_determinism() {
        let r1 = run_demo_scenario().unwrap();
        let r2 = run_demo_scenario().unwrap();
        assert_eq!(r1, r2);
        assert!(r1.contains("draft:q1"));
        assert!(!r1.contains("draft:q2"));
        assert!(r1.contains("computations=1, hits=1"));
    }

    #[test]
    fn test_37_drive_ui_state_and_snapshot_track_overlays_and_queue() {
        let mut drive = DriveRunner::new("s-ui").unwrap();
        drive.app.queue_items = vec![QueueRow {
            id: "r1".into(),
            text: "build".into(),
            files: 0,
            pending: false,
        }];
        let _ = drive.execute(DriveCommand::Tick(10));
        let _ = drive.execute(DriveCommand::PushOverlay(
            OverlayEntry::new("overlay.palette", OverlayKind::Dialog)
                .with_return_focus("composer.input"),
        ));
        match drive.execute(DriveCommand::UiState) {
            DriveResponse::State(st) => {
                assert_eq!(st.overlay_count, 1);
                assert_eq!(st.now_ms, 10);
                assert_eq!(st.memo_computations, 1);
                assert!(
                    st.interactive_elements
                        .iter()
                        .any(|e| e.id == "queue/r1" && e.interactive)
                );
            }
            other => panic!("kỳ vọng State, nhận {other:?}"),
        }
        match drive.execute(DriveCommand::UiSnapshot) {
            DriveResponse::Snapshot(nodes) => {
                assert_eq!(nodes[0].id, "shell.root");
                assert!(nodes.iter().any(|n| n.id == "overlay.palette"));
            }
            other => panic!("kỳ vọng Snapshot, nhận {other:?}"),
        }
    }

    #[test]
    fn test_38_scheduler_per_server_follows_global_kahn_order() {
        let kernel = build_app_kernel().unwrap();
        assert_eq!(
            kernel.scheduler.per_server_names(),
            vec!["mcp.hydrate", "timeline.stream"]
        );
        let mut app = AppState::from_kernel(kernel, "bg");
        let sched = app.scheduler.clone();
        assert!(sched.run_per_server(&mut app, 42));
        assert!(app.trace.contains(&"ingest.mcp@42".to_string()));
        assert!(app.trace.contains(&"ingest.stream@42".to_string()));
    }

    #[test]
    fn test_39_overlay_dispatcher_key_and_escape_dispatch_hooks() {
        let kernel = build_app_kernel().unwrap();
        let mut app = AppState::from_kernel(kernel, "disp");
        app.palette_open = true;
        let disp = app.overlay_dispatcher.clone();
        assert_eq!(
            disp.dispatch_key(&mut app, "Enter"),
            Some("overlay.palette")
        );
        assert!(app.trace.contains(&"palette.enter".to_string()));
        assert_eq!(disp.dispatch_escape(&mut app), Some("esc.palette"));
        assert!(!app.palette_open);
    }

    #[test]
    fn test_40_rune_parts_kv_and_toggle_validation_errors() {
        let bad = "box\n  kv ThiếuGiáTrị:\n  toggle LabelThiếuState";
        let issues = check_outline(bad, &BudgetProfile::CHAT);
        assert!(issues.iter().any(|i| i.msg.contains("`kv` is written")));
        assert!(
            issues
                .iter()
                .any(|i| i.msg.contains("`toggle` needs {on} or {off}"))
        );
    }

    #[test]
    fn test_41_prompt_queue_timeout_committed_vs_running() {
        let mut q = PromptQueue::new();
        let items = vec![QueueRow {
            id: "t1".into(),
            text: "timeout test".into(),
            files: 0,
            pending: false,
        }];
        let eff = q.step(
            QueueEvent::Requested {
                operation: QueueOperation::Steer { id: "t1".into() },
                now: 0.0,
            },
            &items,
            &items,
        );
        let a = match eff[0] {
            QueueEffect::Run { attempt, .. } => attempt,
            _ => panic!("kỳ vọng Run"),
        };
        // Khi Stage::Committed quá hạn: không Abort, mà gỡ timer `due` chờ máy chủ
        let committed_eff = q.step(
            QueueEvent::Tick {
                now: 65.0,
                stage: QueueStage::Committed,
                hidden: vec![],
            },
            &items,
            &items,
        );
        assert!(committed_eff.is_empty());
        assert!(q.busy());

        // Khi Stage::Settled quá hạn trên cùng PromptQueue: giải phóng và cấp Attempt mới lớn hơn
        assert_eq!(a, Attempt(1));
        assert!(
            q.step(
                QueueEvent::Succeeded {
                    attempt: a,
                    now: 66.0
                },
                &items,
                &items
            )
            .is_empty()
        );
        assert!(!q.busy());

        // Thử một thao tác khác quá hạn ở Stage::Running -> phát Abort + Failed
        let mut q2 = PromptQueue::new();
        let eff2 = q2.step(
            QueueEvent::Requested {
                operation: QueueOperation::Remove { id: "t1".into() },
                now: 0.0,
            },
            &items,
            &items,
        );
        let a2 = match eff2[0] {
            QueueEffect::Run { attempt, .. } => attempt,
            _ => panic!("kỳ vọng Run"),
        };
        let abort_eff = q2.step(
            QueueEvent::Tick {
                now: 61.0,
                stage: QueueStage::Running,
                hidden: vec![],
            },
            &items,
            &items,
        );
        assert_eq!(
            abort_eff,
            vec![
                QueueEffect::Abort { attempt: a2 },
                QueueEffect::Failed(Some("TimedOut".into())),
            ]
        );
        assert!(!q2.busy());
    }

    #[test]
    fn test_42_write_behind_closing_failure_does_not_rearm_retry() {
        let mut wb = WriteBehind::new(100);
        wb.step(WriteBehindEvent::Set {
            key: "k".to_string(),
            value: "v".to_string(),
        });
        let close = wb.step(WriteBehindEvent::CloseRequested);
        let attempt = match close[1] {
            WriteBehindEffect::WriteBatch { attempt, .. } => attempt,
            _ => panic!("kỳ vọng WriteBatch"),
        };
        let fail = wb.step(WriteBehindEvent::WriteFailed {
            attempt,
            error: "shutdown io error".into(),
        });
        assert_eq!(
            fail,
            vec![WriteBehindEffect::ReportError("shutdown io error".into())]
        );
        assert!(matches!(wb.state(), WriteBehindState::Closed));
    }

    #[test]
    fn test_43_slots_untracked_and_get_or_default() {
        static COUNTER: Slot<u64> = Slot::new();
        let mut slots = StateSlots::new();
        assert_eq!(slots.untracked(&COUNTER), None);
        *slots.get_or_default(&COUNTER) += 3;
        assert_eq!(slots.untracked(&COUNTER), Some(&3));
        assert_eq!(slots.len(), 1);
        assert!(!slots.is_empty());
    }

    #[test]
    fn test_44_topo_sort_respects_tie_priority_before_lexicographical() {
        let nodes = vec![
            TopoNode {
                id: "alpha",
                group_rank: 0,
                tie_priority: 10,
                after: vec![],
            },
            TopoNode {
                id: "zeta",
                group_rank: 0,
                tie_priority: 1,
                after: vec![],
            },
        ];
        let sorted = topo_sort_graph(&nodes, 1).unwrap();
        assert_eq!(sorted[0], vec!["zeta", "alpha"]);
    }

    #[test]
    fn test_45_drive_clear_kind_and_rest_hook_execution() {
        let mut drive = DriveRunner::new("s-rest").unwrap();
        let _ = drive.execute(DriveCommand::PushOverlay(
            OverlayEntry::new("t1", OverlayKind::Toast).with_return_focus("composer.input"),
        ));
        let cleared = drive.execute(DriveCommand::ClearOverlayKind(OverlayKind::Toast));
        assert_eq!(cleared, DriveResponse::Effects(vec!["cleared:t1".into()]));

        let sched = drive.app.scheduler.clone();
        sched.run_rest(&mut drive.app, &|sid| sid == "s-rest");
        assert!(
            drive
                .app
                .trace
                .contains(&"hook:rest(kept=true)".to_string())
        );
    }

    #[test]
    fn test_46_contract_rejects_incompatible_versions_and_overlay_close_noop() {
        let spec = ContractSpec::opencode_v1_19();
        let too_old = PluginManifest {
            id: "legacy".into(),
            contract: ContractVersion::new(0, 8),
            requested_tokens: vec![],
            requested_services: vec![],
            contributions: vec![],
        };
        assert!(matches!(
            spec.validate_manifest(&too_old),
            Err(ContractError::IncompatibleVersion {
                compat: Compat::TooOld,
                ..
            })
        ));

        let mut stack = OverlayStack::new();
        assert!(stack.step(OverlayEvent::Close("missing")).is_empty());
        assert!(stack.step(OverlayEvent::Escape).is_empty());
    }
}
