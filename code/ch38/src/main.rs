#![forbid(unsafe_code)]

//! Chương 38 — Tam đại hiểm họa tham nhũng bộ nhớ:
//! Buffer Overflow, Use-After-Free & Format Strings.
//!
//! Crate này cài đặt hoàn toàn bằng Safe Rust 2024 thuần `std`:
//! 1. Mô phỏng tất định Stack Frame (`SimulatedStackFrame`), Buffer Overflow,
//!    Stack Canary, cùng lớp phòng thủ `SafeBufferManager`, `take_bounded_utf8`,
//!    và `checked_alloc_bytes`.
//! 2. Mô phỏng Heap cấp phát LIFO kiểu `tcache` (`SimulatedHeap`), Use-After-Free,
//!    Heap Spraying và Double Free; đối chiếu với `ActiveSessionToken` (affine type)
//!    và `GenerationalArena<T>` miễn dịch hoàn toàn trước UAF/ABA.
//! 3. Mô phỏng `printf` duyệt `va_list` (`SimulatedPrintfEnv`) với `%x`, `%s`, `%n`
//!    và định dạng tham số hóa an toàn `SafeMessageFormatter`.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Write as _};

/// Kích thước bộ đệm cố định dùng cho mô phỏng Stack Frame và `SafeBufferManager`.
pub const STACK_BUF_SIZE: usize = 16;
/// Giá trị token Stack Canary mẫu (byte thấp nhất là `0x00` kiểu terminator canary).
pub const DEFAULT_STACK_CANARY: u64 = 0xDEAD_BEEF_CAFE_BA00;
/// Địa chỉ khung cơ sở giả lập lưu trên ngăn xếp (`Saved RBP`).
pub const DEFAULT_SAVED_RBP: u64 = 0x0000_7FFF_FFFF_E200;
/// Địa chỉ trả về hợp lệ giả lập lưu trên ngăn xếp (`Saved RIP`).
pub const DEFAULT_SAVED_RIP: u64 = 0x0000_5555_5555_1240;
/// Địa chỉ nền ảo của vùng Heap giả lập.
pub const HEAP_BASE_ADDR: u64 = 0x0000_6000_0000_1000;
/// Kích thước mỗi khe cấp phát cố định trên Heap giả lập.
pub const HEAP_SLOT_STRIDE: usize = 64;
/// Địa chỉ hàm xác thực hợp lệ mặc định trong đối tượng phiên.
pub const LEGIT_AUTH_FN_ADDR: u64 = 0x0000_5555_5555_2080;
/// Địa chỉ biến `is_admin` nằm trong vùng ghi được của bộ mô phỏng `printf`.
pub const WRITABLE_ADMIN_FLAG_ADDR: u64 = 0x0000_7FFF_FFE0_1004;

/// Trạng thái sống của một khe nhớ trên Heap giả lập hoặc `GenerationalArena`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotState {
    Empty,
    Live,
    Freed,
}

impl fmt::Display for SlotState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("Empty"),
            Self::Live => f.write_str("Live"),
            Self::Freed => f.write_str("Freed"),
        }
    }
}

/// Tập lỗi tường minh cho toàn bộ lớp mô phỏng và phòng thủ an toàn bộ nhớ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemorySafetyError {
    BufferOverflowBlocked {
        attempted: usize,
        capacity: usize,
        offset: usize,
    },
    InvalidSliceBounds {
        index: usize,
        len: usize,
        total: usize,
    },
    InvalidUtf8Boundary {
        index: usize,
        end: usize,
    },
    UseAfterFreeDetected {
        slot_index: usize,
        pointer_gen: u64,
        slot_gen: u64,
        state: SlotState,
    },
    DoubleFreeDetected {
        slot_index: usize,
        pointer_gen: u64,
    },
    InvalidSlotIndex {
        slot_index: usize,
        total_slots: usize,
    },
    FormatAttackBlocked {
        specifiers: Vec<String>,
    },
    MissingFormatParam {
        name: String,
    },
    InvalidFormatSyntax {
        detail: String,
    },
    ArithmeticOverflow,
}

impl fmt::Display for MemorySafetyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferOverflowBlocked {
                attempted,
                capacity,
                offset,
            } => write!(
                f,
                "Đã chặn tràn bộ đệm: ghi {attempted} byte tại offset {offset} vượt sức chứa {capacity} byte"
            ),
            Self::InvalidSliceBounds { index, len, total } => write!(
                f,
                "Chỉ số lát cắt ngoài phạm vi: [{index}..+{len}] trên tổng {total} byte"
            ),
            Self::InvalidUtf8Boundary { index, end } => write!(
                f,
                "Ranh giới UTF-8 không hợp lệ tại khoảng byte [{index}..{end}]"
            ),
            Self::UseAfterFreeDetected {
                slot_index,
                pointer_gen,
                slot_gen,
                state,
            } => write!(
                f,
                "Phát hiện Use-After-Free tại khe #{slot_index}: thế hệ con trỏ {pointer_gen}, thế hệ khe {slot_gen} (trạng thái {state})"
            ),
            Self::DoubleFreeDetected {
                slot_index,
                pointer_gen,
            } => write!(
                f,
                "Phát hiện Double Free tại khe #{slot_index} (thế hệ {pointer_gen})"
            ),
            Self::InvalidSlotIndex {
                slot_index,
                total_slots,
            } => write!(
                f,
                "Chỉ số khe #{slot_index} không tồn tại (tổng số khe: {total_slots})"
            ),
            Self::FormatAttackBlocked { specifiers } => write!(
                f,
                "Phát hiện chỉ thị chuỗi định dạng nguy hiểm: {}",
                specifiers.join(", ")
            ),
            Self::MissingFormatParam { name } => {
                write!(f, "Thiếu tham số định dạng cho khóa '{name}'")
            }
            Self::InvalidFormatSyntax { detail } => {
                write!(f, "Cú pháp mẫu định dạng không hợp lệ: {detail}")
            }
            Self::ArithmeticOverflow => {
                f.write_str("Tràn số học khi tính toán chỉ số hoặc kích thước cấp phát")
            }
        }
    }
}

impl Error for MemorySafetyError {}

// ============================================================================
// PHẦN 1: MÔ PHỎNG STACK BUFFER OVERFLOW & CÁC LỚP PHÒNG THỦ BIÊN RUST
// ============================================================================

/// Cách trình biên dịch C sắp xếp biến cục bộ trong khung ngăn xếp 44 byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackLayoutOrder {
    /// Mô phỏng `-O0 -fno-stack-protector`: `password[16]` nằm dưới `is_admin` và `canary`.
    BufferThenLocals,
    /// Mô phỏng `-fstack-protector`: sắp `password[16]` sát ngay dưới `canary`, đẩy `is_admin` xuống dưới.
    LocalsThenBuffer,
}

/// Chế độ kiểm soát ghi vào bộ đệm `password[16]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackWriteMode {
    /// Giống `gets(password)` trong C không bảo vệ: ghi đè tuần tự qua mọi ranh giới.
    UncheckedC,
    /// Giống C biên dịch với `-fstack-protector`: ghi tràn vẫn xảy ra, chỉ kiểm tra `canary` lúc `ret`.
    StackCanaryC,
    /// Giống Rust an toàn: kiểm tra biên trước khi sao chép, từ chối mọi byte vượt `STACK_BUF_SIZE`.
    RustBoundsChecked,
}

/// Kết quả thực thi khi hàm mô phỏng chuẩn bị trở về (`ret`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackExecOutcome {
    NormalReturn,
    AuthBypassed,
    CanaryAbortedSigabrt,
    ControlFlowHijacked { target_rip: u64 },
}

/// Báo cáo chi tiết trạng thái các vùng nhớ liền kề sau khi ghi vào `password`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackCorruptionReport {
    pub bytes_written: usize,
    pub is_admin_value: u32,
    pub privilege_escalated: bool,
    pub canary_corrupted: bool,
    pub saved_rbp_corrupted: bool,
    pub saved_rip: u64,
    pub rip_hijacked: bool,
    pub outcome: StackExecOutcome,
}

/// Mô phỏng khung ngăn xếp 44 byte liền kề để quan sát cơ chế Stack Buffer Overflow.
///
/// Bố cục `BufferThenLocals`:
/// `[0..16] password | [16..20] is_admin | [20..28] canary | [28..36] saved_rbp | [36..44] saved_rip`
///
/// Bố cục `LocalsThenBuffer` (`-fstack-protector`):
/// `[0..4] is_admin | [4..20] password | [20..28] canary | [28..36] saved_rbp | [36..44] saved_rip`
#[derive(Debug, Clone)]
pub struct SimulatedStackFrame {
    raw: [u8; 44],
    layout: StackLayoutOrder,
}

impl SimulatedStackFrame {
    /// Khởi tạo một khung ngăn xếp sạch với giá trị ban đầu hợp lệ.
    pub fn new(layout: StackLayoutOrder) -> Self {
        let mut raw = [0u8; 44];
        raw[20..28].copy_from_slice(&DEFAULT_STACK_CANARY.to_le_bytes());
        raw[28..36].copy_from_slice(&DEFAULT_SAVED_RBP.to_le_bytes());
        raw[36..44].copy_from_slice(&DEFAULT_SAVED_RIP.to_le_bytes());
        Self { raw, layout }
    }

    fn password_range(&self) -> (usize, usize) {
        match self.layout {
            StackLayoutOrder::BufferThenLocals => (0, STACK_BUF_SIZE),
            StackLayoutOrder::LocalsThenBuffer => (4, 4 + STACK_BUF_SIZE),
        }
    }

    fn is_admin_offset(&self) -> usize {
        match self.layout {
            StackLayoutOrder::BufferThenLocals => 16,
            StackLayoutOrder::LocalsThenBuffer => 0,
        }
    }

    /// Đọc 16 byte hiện tại của vùng đệm `password`.
    pub fn password_bytes(&self) -> [u8; STACK_BUF_SIZE] {
        let (start, end) = self.password_range();
        let mut out = [0u8; STACK_BUF_SIZE];
        out.copy_from_slice(&self.raw[start..end]);
        out
    }

    /// Đọc giá trị `is_admin` (4 byte Little-Endian) trên khung ngăn xếp.
    pub fn is_admin_u32(&self) -> u32 {
        let off = self.is_admin_offset();
        u32::from_le_bytes(self.raw[off..off + 4].try_into().unwrap())
    }

    /// Đọc giá trị `Stack Canary` (8 byte Little-Endian).
    pub fn canary_u64(&self) -> u64 {
        u64::from_le_bytes(self.raw[20..28].try_into().unwrap())
    }

    /// Đọc giá trị `Saved RBP` (8 byte Little-Endian).
    pub fn saved_rbp_u64(&self) -> u64 {
        u64::from_le_bytes(self.raw[28..36].try_into().unwrap())
    }

    /// Đọc giá trị `Saved RIP` (8 byte Little-Endian).
    pub fn saved_rip_u64(&self) -> u64 {
        u64::from_le_bytes(self.raw[36..44].try_into().unwrap())
    }

    /// Trả về toàn bộ mảng 44 byte thô của khung ngăn xếp.
    pub fn raw_frame(&self) -> &[u8; 44] {
        &self.raw
    }

    /// Mô phỏng thao tác ghi đầu vào vào `password` theo chế độ kiểm soát biên `mode`.
    pub fn write_password(
        &mut self,
        input: &[u8],
        mode: StackWriteMode,
    ) -> Result<StackCorruptionReport, MemorySafetyError> {
        let (buf_start, _) = self.password_range();

        if mode == StackWriteMode::RustBoundsChecked && input.len() > STACK_BUF_SIZE {
            return Err(MemorySafetyError::BufferOverflowBlocked {
                attempted: input.len(),
                capacity: STACK_BUF_SIZE,
                offset: 0,
            });
        }

        let writable = self.raw.len() - buf_start;
        let to_copy = input.len().min(writable);
        self.raw[buf_start..buf_start + to_copy].copy_from_slice(&input[..to_copy]);

        let is_admin_value = self.is_admin_u32();
        let privilege_escalated = is_admin_value != 0;
        let canary_corrupted = self.canary_u64() != DEFAULT_STACK_CANARY;
        let saved_rbp_corrupted = self.saved_rbp_u64() != DEFAULT_SAVED_RBP;
        let saved_rip = self.saved_rip_u64();
        let rip_hijacked = saved_rip != DEFAULT_SAVED_RIP;

        let outcome = if mode == StackWriteMode::StackCanaryC && canary_corrupted {
            StackExecOutcome::CanaryAbortedSigabrt
        } else if rip_hijacked {
            StackExecOutcome::ControlFlowHijacked {
                target_rip: saved_rip,
            }
        } else if privilege_escalated {
            StackExecOutcome::AuthBypassed
        } else {
            StackExecOutcome::NormalReturn
        };

        Ok(StackCorruptionReport {
            bytes_written: to_copy,
            is_admin_value,
            privilege_escalated,
            canary_corrupted,
            saved_rbp_corrupted,
            saved_rip,
            rip_hijacked,
            outcome,
        })
    }
}

/// Trình xử lý bộ đệm an toàn tuyệt đối chống Buffer Overflow và Over-read.
#[derive(Debug, Clone)]
pub struct SafeBufferManager {
    buffer: [u8; STACK_BUF_SIZE],
    written_len: usize,
}

impl Default for SafeBufferManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SafeBufferManager {
    /// Khởi tạo bộ đệm 16 byte đã xóa sạch về 0.
    pub fn new() -> Self {
        Self {
            buffer: [0u8; STACK_BUF_SIZE],
            written_len: 0,
        }
    }

    /// Trả về sức chứa cố định của bộ đệm (16 byte).
    pub fn capacity(&self) -> usize {
        self.buffer.len()
    }

    /// Trả về độ dài logic đã ghi gần nhất.
    pub fn len(&self) -> usize {
        self.written_len
    }

    /// Kiểm tra xem bộ đệm có đang rỗng hay không.
    pub fn is_empty(&self) -> bool {
        self.written_len == 0
    }

    /// Trả về lát cắt dữ liệu hợp lệ hiện đang chứa trong bộ đệm.
    pub fn as_slice(&self) -> &[u8] {
        &self.buffer[..self.written_len]
    }

    /// Ghi dữ liệu từ offset `0` với kiểm tra biên chặt chẽ (không làm hỏng dữ liệu cũ nếu lỗi).
    pub fn safe_write(&mut self, input_data: &[u8]) -> Result<usize, MemorySafetyError> {
        if input_data.len() > self.buffer.len() {
            return Err(MemorySafetyError::BufferOverflowBlocked {
                attempted: input_data.len(),
                capacity: self.buffer.len(),
                offset: 0,
            });
        }
        self.buffer.fill(0);
        self.buffer[..input_data.len()].copy_from_slice(input_data);
        self.written_len = input_data.len();
        Ok(input_data.len())
    }

    /// Ghi dữ liệu tại `offset` bất kỳ, dùng `checked_add` để chặn tràn số nguyên ẩn.
    pub fn safe_write_at(
        &mut self,
        offset: usize,
        input_data: &[u8],
    ) -> Result<usize, MemorySafetyError> {
        let end = offset
            .checked_add(input_data.len())
            .ok_or(MemorySafetyError::ArithmeticOverflow)?;
        if end > self.buffer.len() {
            return Err(MemorySafetyError::BufferOverflowBlocked {
                attempted: input_data.len(),
                capacity: self.buffer.len(),
                offset,
            });
        }
        self.buffer[offset..end].copy_from_slice(input_data);
        if end > self.written_len {
            self.written_len = end;
        }
        Ok(input_data.len())
    }

    /// Đọc một byte tại chỉ số xác định mà không bao giờ gây panic.
    pub fn safe_read(&self, index: usize) -> Option<u8> {
        self.buffer.get(index).copied()
    }

    /// Đọc một lát cắt con có chặn cả `checked_add` lẫn giới hạn sức chứa (chống Over-read kiểu Heartbleed).
    pub fn safe_read_slice(&self, offset: usize, len: usize) -> Result<&[u8], MemorySafetyError> {
        let end = offset
            .checked_add(len)
            .ok_or(MemorySafetyError::ArithmeticOverflow)?;
        self.buffer
            .get(offset..end)
            .ok_or(MemorySafetyError::InvalidSliceBounds {
                index: offset,
                len,
                total: self.written_len,
            })
            .and_then(|slice| {
                if end > self.written_len {
                    Err(MemorySafetyError::InvalidSliceBounds {
                        index: offset,
                        len,
                        total: self.written_len,
                    })
                } else {
                    Ok(slice)
                }
            })
    }
}

/// Trích xuất tối đa `byte_len` byte từ chuỗi UTF-8 tại `index` mà không bao giờ panic
/// (chống cả tràn số `index + byte_len` lẫn cắt đôi ký tự nhiều byte).
pub fn take_bounded_utf8(
    text: &str,
    index: usize,
    byte_len: usize,
) -> Result<&str, MemorySafetyError> {
    let end = index
        .checked_add(byte_len)
        .ok_or(MemorySafetyError::ArithmeticOverflow)?;
    if end > text.len() || index > text.len() {
        return Err(MemorySafetyError::InvalidSliceBounds {
            index,
            len: byte_len,
            total: text.len(),
        });
    }
    text.get(index..end)
        .ok_or(MemorySafetyError::InvalidUtf8Boundary { index, end })
}

/// Tính kích thước bộ đệm cấp phát an toàn chống bẫy tràn số nguyên trước khi gọi `alloc`/`malloc`.
pub fn checked_alloc_bytes(
    item_count: usize,
    item_size: usize,
    header_bytes: usize,
    max_budget: usize,
) -> Result<usize, MemorySafetyError> {
    let payload = item_count
        .checked_mul(item_size)
        .ok_or(MemorySafetyError::ArithmeticOverflow)?;
    let total = payload
        .checked_add(header_bytes)
        .ok_or(MemorySafetyError::ArithmeticOverflow)?;
    if total > max_budget {
        return Err(MemorySafetyError::BufferOverflowBlocked {
            attempted: total,
            capacity: max_budget,
            offset: 0,
        });
    }
    Ok(total)
}

// ============================================================================
// PHẦN 2: MÔ PHỎNG USE-AFTER-FREE / DOUBLE FREE & GENERATIONAL ARENA + AFFINE
// ============================================================================

/// Cấu trúc mô phỏng một phiên đăng nhập người dùng an toàn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeUserSession {
    pub username: String,
    pub is_admin: bool,
}

impl SafeUserSession {
    /// Khởi tạo phiên đăng nhập mới.
    pub fn new(username: &str, is_admin: bool) -> Self {
        Self {
            username: username.to_string(),
            is_admin,
        }
    }
}

/// Thẻ phiên tuyến tính (không `Clone`, không `Copy`): hàm `logout(self)` nuốt trọn quyền sở hữu
/// để biến Use-After-Free / Double-Free ở tầng phiên thành lỗi biên dịch `E0382`.
#[derive(Debug, PartialEq, Eq)]
pub struct ActiveSessionToken {
    session_id: u64,
    session: SafeUserSession,
}

impl ActiveSessionToken {
    /// Cấp thẻ phiên hoạt động mới.
    pub fn new(session_id: u64, username: &str, is_admin: bool) -> Self {
        Self {
            session_id,
            session: SafeUserSession::new(username, is_admin),
        }
    }

    /// Đọc mã định danh phiên.
    pub fn session_id(&self) -> u64 {
        self.session_id
    }

    /// Mượn bất biến thông tin người dùng khi thẻ còn sống.
    pub fn profile(&self) -> &SafeUserSession {
        &self.session
    }

    /// Kết thúc phiên bằng Move Semantics: mọi lần dùng lại sau đây đều bị `rustc` từ chối!
    pub fn logout(self) -> u64 {
        self.session_id
    }
}

/// Con trỏ Heap thô mô phỏng kiểu con trỏ không an toàn của C (`Copy`, không kiểm tra vòng đời).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawHeapPtr {
    pub slot_index: usize,
    pub address: u64,
    pub alloc_gen: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum HeapObjectKind {
    Empty,
    Session { is_admin: bool, auth_fn_addr: u64 },
    UploadBlob,
}

#[derive(Debug, Clone)]
struct HeapSlot {
    address: u64,
    generation: u64,
    state: SlotState,
    kind: HeapObjectKind,
    payload: [u8; HEAP_SLOT_STRIDE],
}

/// Kết quả giải tham chiếu một con trỏ `RawHeapPtr` theo kiểu C không kiểm tra vòng đời.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UncheckedDerefOutcome {
    LiveSession {
        is_admin: bool,
        auth_fn_addr: u64,
    },
    StaleFreedRead {
        stale_is_admin: bool,
        stale_fn_addr: u64,
    },
    TypeConfusionHijack {
        forged_is_admin: bool,
        forged_fn_addr: u64,
    },
}

/// Trình mô phỏng bộ cấp phát Heap có hàng đợi LIFO giống `tcache` của `glibc ptmalloc2`.
#[derive(Debug, Clone)]
pub struct SimulatedHeap {
    slots: Vec<HeapSlot>,
    tcache_freelist: Vec<usize>,
    double_free_events: usize,
}

impl SimulatedHeap {
    /// Khởi tạo Heap giả lập với `initial_slots` khe trống ban đầu.
    pub fn new(initial_slots: usize) -> Self {
        let mut slots = Vec::with_capacity(initial_slots);
        for idx in 0..initial_slots {
            slots.push(HeapSlot {
                address: HEAP_BASE_ADDR + (idx * HEAP_SLOT_STRIDE) as u64,
                generation: 0,
                state: SlotState::Empty,
                kind: HeapObjectKind::Empty,
                payload: [0u8; HEAP_SLOT_STRIDE],
            });
        }
        Self {
            slots,
            tcache_freelist: Vec::new(),
            double_free_events: 0,
        }
    }

    fn acquire_slot_index(&mut self) -> usize {
        if let Some(recycled_idx) = self.tcache_freelist.pop() {
            return recycled_idx;
        }
        if let Some(empty_idx) = self.slots.iter().position(|s| s.state == SlotState::Empty) {
            return empty_idx;
        }
        let idx = self.slots.len();
        self.slots.push(HeapSlot {
            address: HEAP_BASE_ADDR + (idx * HEAP_SLOT_STRIDE) as u64,
            generation: 0,
            state: SlotState::Empty,
            kind: HeapObjectKind::Empty,
            payload: [0u8; HEAP_SLOT_STRIDE],
        });
        idx
    }

    /// Cấp phát một đối tượng `UserSession` giả lập trên Heap (trả về con trỏ thô `Copy`).
    pub fn alloc_session(
        &mut self,
        username: &str,
        is_admin: bool,
        auth_fn_addr: u64,
    ) -> RawHeapPtr {
        let idx = self.acquire_slot_index();
        let slot = &mut self.slots[idx];
        slot.generation += 1;
        slot.state = SlotState::Live;
        slot.kind = HeapObjectKind::Session {
            is_admin,
            auth_fn_addr,
        };
        slot.payload.fill(0);
        slot.payload[0..8].copy_from_slice(&auth_fn_addr.to_le_bytes());
        slot.payload[8] = u8::from(is_admin);
        let name_bytes = username.as_bytes();
        let copy_len = name_bytes.len().min(HEAP_SLOT_STRIDE - 9);
        slot.payload[9..9 + copy_len].copy_from_slice(&name_bytes[..copy_len]);

        RawHeapPtr {
            slot_index: idx,
            address: slot.address,
            alloc_gen: slot.generation,
        }
    }

    /// Giải phóng một `RawHeapPtr` và đưa khe vào hàng đợi LIFO `tcache` mà không xóa bản sao con trỏ cũ.
    pub fn free_raw(&mut self, ptr: RawHeapPtr) -> Result<(), MemorySafetyError> {
        let total = self.slots.len();
        let slot =
            self.slots
                .get_mut(ptr.slot_index)
                .ok_or(MemorySafetyError::InvalidSlotIndex {
                    slot_index: ptr.slot_index,
                    total_slots: total,
                })?;

        if slot.state != SlotState::Live || slot.generation != ptr.alloc_gen {
            self.double_free_events += 1;
            return Err(MemorySafetyError::DoubleFreeDetected {
                slot_index: ptr.slot_index,
                pointer_gen: ptr.alloc_gen,
            });
        }

        slot.state = SlotState::Freed;
        self.tcache_freelist.push(ptr.slot_index);
        Ok(())
    }

    /// Mô phỏng Heap Spraying: cấp phát dữ liệu thô do kẻ tấn công gửi lên, tái sử dụng đúng khe vừa free!
    pub fn alloc_spray_blob(&mut self, attacker_bytes: &[u8]) -> RawHeapPtr {
        let idx = self.acquire_slot_index();
        let slot = &mut self.slots[idx];
        slot.generation += 1;
        slot.state = SlotState::Live;
        slot.kind = HeapObjectKind::UploadBlob;
        slot.payload.fill(0);
        let copy_len = attacker_bytes.len().min(HEAP_SLOT_STRIDE);
        slot.payload[..copy_len].copy_from_slice(&attacker_bytes[..copy_len]);

        RawHeapPtr {
            slot_index: idx,
            address: slot.address,
            alloc_gen: slot.generation,
        }
    }

    /// Mô phỏng hành vi giải tham chiếu mù quáng của C/C++: ép kiểu payload hiện tại thành `UserSession`.
    pub fn deref_session_unchecked(
        &self,
        ptr: RawHeapPtr,
    ) -> Result<UncheckedDerefOutcome, MemorySafetyError> {
        let slot = self
            .slots
            .get(ptr.slot_index)
            .ok_or(MemorySafetyError::InvalidSlotIndex {
                slot_index: ptr.slot_index,
                total_slots: self.slots.len(),
            })?;

        let fn_addr = u64::from_le_bytes(slot.payload[0..8].try_into().unwrap());
        let is_admin = slot.payload[8] != 0;

        if slot.state == SlotState::Freed {
            return Ok(UncheckedDerefOutcome::StaleFreedRead {
                stale_is_admin: is_admin,
                stale_fn_addr: fn_addr,
            });
        }
        if slot.generation != ptr.alloc_gen || matches!(slot.kind, HeapObjectKind::UploadBlob) {
            return Ok(UncheckedDerefOutcome::TypeConfusionHijack {
                forged_is_admin: is_admin,
                forged_fn_addr: fn_addr,
            });
        }
        Ok(UncheckedDerefOutcome::LiveSession {
            is_admin,
            auth_fn_addr: fn_addr,
        })
    }

    /// Giải tham chiếu có kiểm chứng thế hệ và trạng thái khe (chặn đứng UAF & Type Confusion).
    pub fn deref_session_checked(&self, ptr: RawHeapPtr) -> Result<(bool, u64), MemorySafetyError> {
        let slot = self
            .slots
            .get(ptr.slot_index)
            .ok_or(MemorySafetyError::InvalidSlotIndex {
                slot_index: ptr.slot_index,
                total_slots: self.slots.len(),
            })?;

        if slot.state != SlotState::Live || slot.generation != ptr.alloc_gen {
            return Err(MemorySafetyError::UseAfterFreeDetected {
                slot_index: ptr.slot_index,
                pointer_gen: ptr.alloc_gen,
                slot_gen: slot.generation,
                state: slot.state,
            });
        }

        match slot.kind {
            HeapObjectKind::Session {
                is_admin,
                auth_fn_addr,
            } => Ok((is_admin, auth_fn_addr)),
            HeapObjectKind::Empty | HeapObjectKind::UploadBlob => {
                Err(MemorySafetyError::UseAfterFreeDetected {
                    slot_index: ptr.slot_index,
                    pointer_gen: ptr.alloc_gen,
                    slot_gen: slot.generation,
                    state: slot.state,
                })
            }
        }
    }

    /// Trả về tổng số sự cố Double Free đã bị phát hiện.
    pub fn double_free_count(&self) -> usize {
        self.double_free_events
    }

    /// Trả về số khe đang ở trạng thái cấp phát sống.
    pub fn live_slot_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.state == SlotState::Live)
            .count()
    }
}

/// Tay cầm gắn bộ đếm thế hệ (`generation`) của `GenerationalArena<T>` — an toàn dù cài `Copy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArenaHandle {
    index: usize,
    generation: u64,
}

impl ArenaHandle {
    /// Chỉ số khe bên trong arena.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Dấu mốc thế hệ tại thời điểm cấp phát.
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

#[derive(Debug, Clone)]
struct ArenaSlot<T> {
    generation: u64,
    value: Option<T>,
}

/// Kho cấp phát theo thế hệ bằng Safe Rust thuần túy: tái sử dụng khe trống mà miễn dịch UAF/ABA.
#[derive(Debug, Clone)]
pub struct GenerationalArena<T> {
    slots: Vec<ArenaSlot<T>>,
    free_indices: Vec<usize>,
    live_len: usize,
}

impl<T> Default for GenerationalArena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> GenerationalArena<T> {
    /// Khởi tạo kho `GenerationalArena` rỗng.
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            free_indices: Vec::new(),
            live_len: 0,
        }
    }

    /// Chèn phần tử mới (tái sử dụng khe đã giải phóng nếu có) và trả về `ArenaHandle`.
    pub fn insert(&mut self, value: T) -> ArenaHandle {
        self.live_len += 1;
        if let Some(idx) = self.free_indices.pop() {
            let slot = &mut self.slots[idx];
            slot.generation += 1;
            slot.value = Some(value);
            return ArenaHandle {
                index: idx,
                generation: slot.generation,
            };
        }
        let idx = self.slots.len();
        self.slots.push(ArenaSlot {
            generation: 1,
            value: Some(value),
        });
        ArenaHandle {
            index: idx,
            generation: 1,
        }
    }

    /// Mượn bất biến phần tử qua `ArenaHandle`, từ chối mọi tay cầm cũ hoặc sai thế hệ.
    pub fn get(&self, handle: ArenaHandle) -> Result<&T, MemorySafetyError> {
        let total = self.slots.len();
        let slot = self
            .slots
            .get(handle.index)
            .ok_or(MemorySafetyError::InvalidSlotIndex {
                slot_index: handle.index,
                total_slots: total,
            })?;
        if slot.generation != handle.generation {
            return Err(MemorySafetyError::UseAfterFreeDetected {
                slot_index: handle.index,
                pointer_gen: handle.generation,
                slot_gen: slot.generation,
                state: if slot.value.is_some() {
                    SlotState::Live
                } else {
                    SlotState::Freed
                },
            });
        }
        slot.value
            .as_ref()
            .ok_or(MemorySafetyError::UseAfterFreeDetected {
                slot_index: handle.index,
                pointer_gen: handle.generation,
                slot_gen: slot.generation,
                state: SlotState::Freed,
            })
    }

    /// Mượn khả biến phần tử qua `ArenaHandle`.
    pub fn get_mut(&mut self, handle: ArenaHandle) -> Result<&mut T, MemorySafetyError> {
        let total = self.slots.len();
        let slot = self
            .slots
            .get_mut(handle.index)
            .ok_or(MemorySafetyError::InvalidSlotIndex {
                slot_index: handle.index,
                total_slots: total,
            })?;
        if slot.generation != handle.generation {
            return Err(MemorySafetyError::UseAfterFreeDetected {
                slot_index: handle.index,
                pointer_gen: handle.generation,
                slot_gen: slot.generation,
                state: if slot.value.is_some() {
                    SlotState::Live
                } else {
                    SlotState::Freed
                },
            });
        }
        let slot_gen = slot.generation;
        slot.value
            .as_mut()
            .ok_or(MemorySafetyError::UseAfterFreeDetected {
                slot_index: handle.index,
                pointer_gen: handle.generation,
                slot_gen,
                state: SlotState::Freed,
            })
    }

    /// Thu hồi phần tử và tăng bộ đếm thế hệ để vô hiệu hóa vĩnh viễn mọi `ArenaHandle` cũ.
    pub fn remove(&mut self, handle: ArenaHandle) -> Result<T, MemorySafetyError> {
        let total = self.slots.len();
        let slot = self
            .slots
            .get_mut(handle.index)
            .ok_or(MemorySafetyError::InvalidSlotIndex {
                slot_index: handle.index,
                total_slots: total,
            })?;
        if slot.generation != handle.generation {
            return Err(MemorySafetyError::DoubleFreeDetected {
                slot_index: handle.index,
                pointer_gen: handle.generation,
            });
        }
        let val = slot
            .value
            .take()
            .ok_or(MemorySafetyError::DoubleFreeDetected {
                slot_index: handle.index,
                pointer_gen: handle.generation,
            })?;
        slot.generation += 1;
        self.free_indices.push(handle.index);
        self.live_len -= 1;
        Ok(val)
    }

    /// Số phần tử đang sống trong arena.
    pub fn live_len(&self) -> usize {
        self.live_len
    }

    /// Tổng số khe bộ nhớ đã cấp phát bên trong arena.
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }
}

// ============================================================================
// PHẦN 3: MÔ PHỎNG LỖ HỔNG FORMAT STRING & BỘ ĐỊNH DẠNG THAM SỐ HÓA AN TOÀN
// ============================================================================

/// Một từ máy giả lập nằm trên ngăn xếp hoặc thanh ghi truyền cho `printf`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackWord {
    pub label: String,
    pub value: u64,
    pub string_target: Option<String>,
}

/// Dấu vết thực thi của một lần gọi `printf(user_input)` thiếu chuỗi mẫu cố định.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintfTrace {
    pub rendered: String,
    pub leaked_stack_indices: Vec<usize>,
    pub leaked_secrets: Vec<String>,
    pub arbitrary_writes: Vec<(u64, u64)>,
    pub chars_written: usize,
}

/// Môi trường ngăn xếp giả lập để tái hiện cơ chế `%x`, `%p`, `%s`, `%n` của `printf` trong C.
#[derive(Debug, Clone)]
pub struct SimulatedPrintfEnv {
    stack_words: Vec<StackWord>,
    writable_mem: BTreeMap<u64, u64>,
}

impl SimulatedPrintfEnv {
    /// Khởi tạo khung ngăn xếp chứa tham số giả, bí mật Heap, Stack Canary, Saved RIP và con trỏ ghi.
    pub fn with_default_secret_frame() -> Self {
        let mut writable_mem = BTreeMap::new();
        writable_mem.insert(WRITABLE_ADMIN_FLAG_ADDR, 0);

        let stack_words = vec![
            StackWord {
                label: "arg0_public_id".to_string(),
                value: 42,
                string_target: None,
            },
            StackWord {
                label: "local_pin".to_string(),
                value: 0x0000_0000_CAFE_BABE,
                string_target: None,
            },
            StackWord {
                label: "secret_ptr".to_string(),
                value: 0x0000_6000_0000_8800,
                string_target: Some("JWT_SECRET_KEY=9941".to_string()),
            },
            StackWord {
                label: "stack_canary".to_string(),
                value: DEFAULT_STACK_CANARY,
                string_target: None,
            },
            StackWord {
                label: "saved_rip".to_string(),
                value: DEFAULT_SAVED_RIP,
                string_target: None,
            },
            StackWord {
                label: "is_admin_ptr".to_string(),
                value: WRITABLE_ADMIN_FLAG_ADDR,
                string_target: None,
            },
        ];

        Self {
            stack_words,
            writable_mem,
        }
    }

    /// Đọc giá trị hiện tại tại một địa chỉ ghi được trong mô phỏng.
    pub fn read_writable_word(&self, addr: u64) -> Option<u64> {
        self.writable_mem.get(&addr).copied()
    }

    fn record_stack_read(
        &self,
        idx: usize,
        args_provided: usize,
        leaked_indices: &mut Vec<usize>,
    ) -> Option<&StackWord> {
        let word = self.stack_words.get(idx)?;
        if idx >= args_provided && !leaked_indices.contains(&idx) {
            leaked_indices.push(idx);
        }
        Some(word)
    }

    /// Mô phỏng hành vi `printf(fmt)` khi số đối số truyền vào thực tế chỉ là `args_provided`.
    pub fn unsafe_printf(&mut self, fmt: &str, args_provided: usize) -> PrintfTrace {
        let bytes = fmt.as_bytes();
        let mut i = 0usize;
        let mut cursor = 0usize;
        let mut rendered = String::new();
        let mut leaked_stack_indices = Vec::new();
        let mut leaked_secrets = Vec::new();
        let mut arbitrary_writes = Vec::new();

        while i < bytes.len() {
            if bytes[i] != b'%' {
                let ch = fmt[i..].chars().next().unwrap();
                rendered.push(ch);
                i += ch.len_utf8();
                continue;
            }
            if i + 1 >= bytes.len() {
                rendered.push('%');
                break;
            }
            if bytes[i + 1] == b'%' {
                rendered.push('%');
                i += 2;
                continue;
            }

            let mut j = i + 1;
            let mut explicit_pos: Option<usize> = None;
            let mut width: usize = 0;

            // Thử đọc số thứ tự vị trí dạng `%3$x` hoặc độ rộng `%64c`.
            let num_start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > num_start {
                let parsed = fmt[num_start..j].parse::<usize>().unwrap_or(0);
                if j < bytes.len() && bytes[j] == b'$' {
                    explicit_pos = parsed.checked_sub(1);
                    j += 1;
                    // Đọc thêm độ rộng tùy chọn ngay sau dấu `$`.
                    let w_start = j;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                    if j > w_start {
                        width = fmt[w_start..j].parse::<usize>().unwrap_or(0);
                    }
                } else {
                    width = parsed;
                }
            }

            if j >= bytes.len() {
                rendered.push_str(&fmt[i..]);
                break;
            }

            let spec = bytes[j];
            let slot_idx = match explicit_pos {
                Some(pos) => pos,
                None => {
                    let current = cursor;
                    cursor += 1;
                    current
                }
            };

            match spec {
                b'x' | b'p' => {
                    if let Some(word) =
                        self.record_stack_read(slot_idx, args_provided, &mut leaked_stack_indices)
                    {
                        let raw = if spec == b'p' {
                            format!("0x{:016x}", word.value)
                        } else {
                            format!("{:x}", word.value)
                        };
                        if width > raw.len() {
                            for _ in 0..(width - raw.len()) {
                                rendered.push(' ');
                            }
                        }
                        rendered.push_str(&raw);
                    } else {
                        rendered.push_str("<OOB>");
                    }
                }
                b'd' => {
                    if let Some(word) =
                        self.record_stack_read(slot_idx, args_provided, &mut leaked_stack_indices)
                    {
                        let raw = format!("{}", word.value as i64);
                        if width > raw.len() {
                            for _ in 0..(width - raw.len()) {
                                rendered.push(' ');
                            }
                        }
                        rendered.push_str(&raw);
                    } else {
                        rendered.push_str("<OOB>");
                    }
                }
                b'c' => {
                    if let Some(word) =
                        self.record_stack_read(slot_idx, args_provided, &mut leaked_stack_indices)
                    {
                        let ch = char::from((word.value & 0x7F) as u8);
                        let pad = width.saturating_sub(1);
                        for _ in 0..pad {
                            rendered.push(' ');
                        }
                        rendered.push(if ch.is_control() { 'A' } else { ch });
                    } else {
                        rendered.push_str("<OOB>");
                    }
                }
                b's' => {
                    if let Some(word) = self
                        .record_stack_read(slot_idx, args_provided, &mut leaked_stack_indices)
                        .cloned()
                    {
                        if let Some(secret) = word.string_target {
                            if slot_idx >= args_provided {
                                leaked_secrets.push(secret.clone());
                            }
                            rendered.push_str(&secret);
                        } else {
                            rendered.push_str("<SEGFAULT_INVALID_STR_PTR>");
                        }
                    } else {
                        rendered.push_str("<OOB>");
                    }
                }
                b'n' => {
                    if let Some(word) = self
                        .record_stack_read(slot_idx, args_provided, &mut leaked_stack_indices)
                        .cloned()
                    {
                        let written = rendered.len() as u64;
                        if let Some(target_cell) = self.writable_mem.get_mut(&word.value) {
                            *target_cell = written;
                            arbitrary_writes.push((word.value, written));
                        }
                    }
                }
                _ => {
                    rendered.push_str(&fmt[i..=j]);
                }
            }

            i = j + 1;
        }

        let chars_written = rendered.len();
        PrintfTrace {
            rendered,
            leaked_stack_indices,
            leaked_secrets,
            arbitrary_writes,
            chars_written,
        }
    }
}

/// Kiểu tham số an toàn cho bộ định dạng mẫu động (tách biệt hoàn toàn dữ liệu khỏi mẫu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatArg<'a> {
    Str(&'a str),
    Int(i64),
    Hex(u64),
    Bool(bool),
}

/// Bộ định dạng thông điệp an toàn tuyệt đối bằng Rust 2024:
/// không bao giờ diễn giải `%x`, `%s`, `%n` từ dữ liệu người dùng.
pub struct SafeMessageFormatter;

impl SafeMessageFormatter {
    /// Mô phỏng kết xuất an toàn `Display::fmt` trong Rust: mọi `%` được xem là ký tự văn bản thuần túy.
    pub fn safe_literal_render(user_input: &str) -> String {
        user_input.to_string()
    }

    /// Chặn cứng chuỗi đầu vào nếu phát hiện các chỉ thị định dạng C tiềm ẩn tấn công.
    pub fn reject_if_format_attack(input: &str) -> Result<&str, MemorySafetyError> {
        let specifiers = Self::audit_untrusted_format_input(input);
        if specifiers.is_empty() {
            Ok(input)
        } else {
            Err(MemorySafetyError::FormatAttackBlocked { specifiers })
        }
    }

    /// Quét phát hiện các chỉ thị định dạng C tiềm ẩn nguy cơ trong dữ liệu đầu vào chưa tin cậy.
    pub fn audit_untrusted_format_input(input: &str) -> Vec<String> {
        let bytes = input.as_bytes();
        let mut found = Vec::new();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] != b'%' {
                i += 1;
                continue;
            }
            if i + 1 < bytes.len() && bytes[i + 1] == b'%' {
                i += 2;
                continue;
            }
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'$' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
            }
            if j < bytes.len()
                && matches!(
                    bytes[j],
                    b'x' | b'X' | b'p' | b's' | b'n' | b'd' | b'u' | b'c'
                )
            {
                found.push(input[i..=j].to_string());
                i = j + 1;
            } else {
                i += 1;
            }
        }
        found
    }

    /// Kết xuất mẫu chuỗi có tên tham số `{key}` ở thời điểm chạy mà không bao giờ duyệt Stack
    /// hay ghi vào bộ nhớ (hỗ trợ thoát ngoặc `{{` và `}}`).
    pub fn safe_template_render(
        template: &str,
        params: &[(&str, FormatArg<'_>)],
    ) -> Result<String, MemorySafetyError> {
        let mut out = String::with_capacity(template.len());
        let mut chars = template.char_indices().peekable();

        while let Some((idx, ch)) = chars.next() {
            match ch {
                '{' => {
                    if let Some(&(_, '{')) = chars.peek() {
                        chars.next();
                        out.push('{');
                        continue;
                    }
                    let start = idx + 1;
                    let mut end = None;
                    for (inner_idx, inner_ch) in chars.by_ref() {
                        if inner_ch == '}' {
                            end = Some(inner_idx);
                            break;
                        }
                        if inner_ch == '{' {
                            return Err(MemorySafetyError::InvalidFormatSyntax {
                                detail: "Dấu '{' lồng nhau không hợp lệ trong khóa".to_string(),
                            });
                        }
                    }
                    let close_idx = end.ok_or_else(|| MemorySafetyError::InvalidFormatSyntax {
                        detail: "Thiếu dấu '}' đóng thẻ tham số".to_string(),
                    })?;
                    let key = &template[start..close_idx];
                    if key.is_empty() {
                        return Err(MemorySafetyError::InvalidFormatSyntax {
                            detail: "Tên tham số rỗng '{}' không được phép trong mẫu động"
                                .to_string(),
                        });
                    }
                    let (_, val) = params.iter().find(|(k, _)| *k == key).ok_or_else(|| {
                        MemorySafetyError::MissingFormatParam {
                            name: key.to_string(),
                        }
                    })?;
                    match val {
                        FormatArg::Str(s) => out.push_str(s),
                        FormatArg::Int(n) => {
                            let _ = write!(out, "{n}");
                        }
                        FormatArg::Hex(h) => {
                            let _ = write!(out, "0x{h:x}");
                        }
                        FormatArg::Bool(b) => {
                            let _ = write!(out, "{b}");
                        }
                    }
                }
                '}' => {
                    if let Some(&(_, '}')) = chars.peek() {
                        chars.next();
                        out.push('}');
                    } else {
                        return Err(MemorySafetyError::InvalidFormatSyntax {
                            detail: "Dấu '}' đơn lẻ chưa được thoát".to_string(),
                        });
                    }
                }
                other => out.push(other),
            }
        }
        Ok(out)
    }
}

/// Chạy kịch bản kiểm chứng tổng hợp cả 3 hiểm họa và lớp phòng thủ Rust 2024.
pub fn run_security_audit_demo() -> String {
    let mut log = String::new();
    let _ = writeln!(
        log,
        "=================================================================="
    );
    let _ = writeln!(
        log,
        "   KIỂM CHỨNG AN TOÀN BỘ NHỚ RUST: TRIỆT TIÊU MEMORY CORRUPTION   "
    );
    let _ = writeln!(
        log,
        "=================================================================="
    );

    // 1. Buffer Overflow vs Rust Bounds Checking
    let mut c_frame = SimulatedStackFrame::new(StackLayoutOrder::BufferThenLocals);
    let exploit_20 = [b'A'; 20];
    let c_report = c_frame
        .write_password(&exploit_20, StackWriteMode::UncheckedC)
        .expect("UncheckedC luôn ghi đè không báo lỗi");
    let mut safe_frame = SimulatedStackFrame::new(StackLayoutOrder::BufferThenLocals);
    let rust_blocked = safe_frame.write_password(&exploit_20, StackWriteMode::RustBoundsChecked);

    let mut manager = SafeBufferManager::new();
    let ok_written = manager
        .safe_write(b"MatKhauAnToan")
        .expect("13 byte nằm gọn trong bộ đệm 16 byte");
    let blocked_overflow = manager.safe_write(b"PayloadTranBoDem57ByteDeChiemThanhGhiRIP");
    let safe_sub = take_bounded_utf8("Việt", 1, 4).expect("Biên UTF-8 hợp lệ tại 1..5");
    let alloc_ok = checked_alloc_bytes(4, 16, 8, 1024).expect("Phép tính kích thước an toàn");

    let _ = writeln!(log, "\n[1] Buffer Overflow (Stack & Bộ đệm):");
    let _ = writeln!(
        log,
        "    - C Unchecked ghi 20B -> is_admin = 0x{:08X}, kết quả: {:?}",
        c_report.is_admin_value, c_report.outcome
    );
    let _ = writeln!(
        log,
        "    - Rust StackFrame từ chối tràn: {:?}",
        rust_blocked.unwrap_err().to_string()
    );
    let _ = writeln!(
        log,
        "    - SafeBufferManager (sức chứa {}B): ghi {}B, đọc mẫu = {:?}, chặn tràn: {:?}",
        manager.capacity(),
        ok_written,
        manager.safe_read(0),
        blocked_overflow.unwrap_err().to_string()
    );
    let _ = writeln!(
        log,
        "    - UTF-8 an toàn = '{}', kích thước cấp phát kiểm chứng = {}B",
        safe_sub, alloc_ok
    );

    // 2. Use-After-Free & Heap Spraying vs Affine Token & GenerationalArena
    let mut heap = SimulatedHeap::new(2);
    let old_ptr = heap.alloc_session("nguoidung", false, LEGIT_AUTH_FN_ADDR);
    heap.free_raw(old_ptr).expect("Giải phóng hợp lệ lần 1");
    let mut forged_blob = [0u8; 16];
    let attacker_fn = 0x0000_DEAD_C0DE_1337u64;
    forged_blob[0..8].copy_from_slice(&attacker_fn.to_le_bytes());
    forged_blob[8] = 1;
    let _spray = heap.alloc_spray_blob(&forged_blob);
    let c_uaf = heap
        .deref_session_unchecked(old_ptr)
        .expect("Con trỏ hợp lệ về chỉ số");
    let rust_uaf = heap.deref_session_checked(old_ptr);

    let mut arena = GenerationalArena::new();
    let h1 = arena.insert(SafeUserSession::new("alice", false));
    let removed = arena.remove(h1).expect("Thu hồi hợp lệ");
    let h2 = arena.insert(SafeUserSession::new("bob_vip", true));
    let stale_check = arena.get(h1);
    let token = ActiveSessionToken::new(7, "chuyen_gia", false);
    let closed_id = token.logout();

    let _ = writeln!(
        log,
        "\n[2] Use-After-Free & Heap Spraying (tcache LIFO reuse):"
    );
    let _ = writeln!(
        log,
        "    - C giải tham chiếu con trỏ cũ tại 0x{:x} -> {:?}",
        old_ptr.address, c_uaf
    );
    let _ = writeln!(
        log,
        "    - Kiểm tra thế hệ Rust -> {}",
        rust_uaf.unwrap_err()
    );
    let _ = writeln!(
        log,
        "    - GenerationalArena (thu hồi '{}', cấp lại khe #{} gen {}): chặn tay cầm cũ -> {}",
        removed.username,
        h2.index(),
        h2.generation(),
        stale_check.unwrap_err()
    );
    let _ = writeln!(
        log,
        "    - Affine ActiveSessionToken đã tiêu thụ khi logout (id = {})",
        closed_id
    );

    // 3. Format String vs Safe Compile-time / Parameterized Formatting
    let mut printf_env = SimulatedPrintfEnv::with_default_secret_frame();
    let malicious_fmt = "%x|%x|%s|%x|%x|%64c%6$n";
    let trace = printf_env.unsafe_printf(malicious_fmt, 0);
    let audited = SafeMessageFormatter::audit_untrusted_format_input(malicious_fmt);
    let rejected = SafeMessageFormatter::reject_if_format_attack(malicious_fmt).unwrap_err();
    let safe_rendered = SafeMessageFormatter::safe_literal_render(malicious_fmt);
    let templated = SafeMessageFormatter::safe_template_render(
        "Người dùng {user} (admin={admin})",
        &[
            ("user", FormatArg::Str("%x %s %n")),
            ("admin", FormatArg::Bool(false)),
        ],
    )
    .expect("Mẫu tham số hợp lệ");

    let _ = writeln!(log, "\n[3] Format String (printf va_list vs Safe Rust):");
    let _ = writeln!(
        log,
        "    - C printf(user_input) rò rỉ bí mật {:?}, ghi tùy ý {:?}, is_admin mới = {:?}",
        trace.leaked_secrets,
        trace.arbitrary_writes,
        printf_env.read_writable_word(WRITABLE_ADMIN_FLAG_ADDR)
    );
    let _ = writeln!(
        log,
        "    - Safe Rust phát hiện {} chỉ thị nguy hiểm {:?} ({}), in nguyên văn: \"{}\"",
        audited.len(),
        audited,
        rejected,
        safe_rendered
    );
    let _ = writeln!(log, "    - Mẫu tham số động an toàn: \"{}\"", templated);

    log
}

fn main() {
    let report = run_security_audit_demo();
    println!("{report}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_safe_buffer_manager_valid_and_exact_boundary() {
        let mut mgr = SafeBufferManager::new();
        assert!(mgr.is_empty());
        assert_eq!(mgr.capacity(), 16);

        let n = mgr.safe_write(b"MatKhauAnToan").unwrap();
        assert_eq!(n, 13);
        assert_eq!(mgr.len(), 13);
        assert_eq!(mgr.safe_read(0), Some(b'M'));
        assert_eq!(mgr.safe_read_slice(0, 7).unwrap(), b"MatKhau");

        // Ghi đúng bằng sức chứa 16 byte tại ranh giới.
        let exact = mgr.safe_write(b"0123456789ABCDEF").unwrap();
        assert_eq!(exact, 16);
        assert_eq!(mgr.as_slice(), b"0123456789ABCDEF");
    }

    #[test]
    fn test_02_safe_buffer_manager_blocks_overflow_without_partial_corruption() {
        let mut mgr = SafeBufferManager::new();
        mgr.safe_write(b"SAFE").unwrap();

        let err = mgr.safe_write(&[b'X'; 17]).unwrap_err();
        assert_eq!(
            err,
            MemorySafetyError::BufferOverflowBlocked {
                attempted: 17,
                capacity: 16,
                offset: 0,
            }
        );
        // Dữ liệu cũ phải còn nguyên vẹn sau khi từ chối tràn.
        assert_eq!(mgr.as_slice(), b"SAFE");
    }

    #[test]
    fn test_03_safe_buffer_manager_blocks_overread_and_integer_overflow() {
        let mut mgr = SafeBufferManager::new();
        mgr.safe_write(b"SECRET").unwrap();

        // Giống Heartbleed: yêu cầu đọc vượt độ dài thực tế -> InvalidSliceBounds.
        assert_eq!(
            mgr.safe_read_slice(0, 16).unwrap_err(),
            MemorySafetyError::InvalidSliceBounds {
                index: 0,
                len: 16,
                total: 6,
            }
        );
        assert_eq!(mgr.safe_read(99), None);
        assert_eq!(
            mgr.safe_write_at(usize::MAX, b"a").unwrap_err(),
            MemorySafetyError::ArithmeticOverflow
        );
        assert_eq!(
            mgr.safe_read_slice(usize::MAX - 2, 10).unwrap_err(),
            MemorySafetyError::ArithmeticOverflow
        );
    }

    #[test]
    fn test_04_stack_frame_unchecked_c_normal_return() {
        let mut frame = SimulatedStackFrame::new(StackLayoutOrder::BufferThenLocals);
        let rep = frame
            .write_password(b"hello_rust", StackWriteMode::UncheckedC)
            .unwrap();
        assert_eq!(rep.bytes_written, 10);
        assert_eq!(rep.outcome, StackExecOutcome::NormalReturn);
        assert!(!rep.privilege_escalated);
        assert!(!rep.canary_corrupted);
        assert_eq!(frame.saved_rip_u64(), DEFAULT_SAVED_RIP);
        assert_eq!(&frame.password_bytes()[..10], b"hello_rust");
    }

    #[test]
    fn test_05_stack_frame_unchecked_c_overwrites_is_admin() {
        let mut frame = SimulatedStackFrame::new(StackLayoutOrder::BufferThenLocals);
        let rep = frame
            .write_password(&[b'A'; 20], StackWriteMode::UncheckedC)
            .unwrap();
        assert_eq!(rep.is_admin_value, 0x4141_4141);
        assert!(rep.privilege_escalated);
        assert!(!rep.canary_corrupted);
        assert!(!rep.rip_hijacked);
        assert_eq!(rep.outcome, StackExecOutcome::AuthBypassed);
    }

    #[test]
    fn test_06_stack_frame_unchecked_c_hijacks_saved_rip() {
        let mut frame = SimulatedStackFrame::new(StackLayoutOrder::BufferThenLocals);
        let mut payload = vec![b'B'; 36];
        let target_rip = 0x0000_0000_0040_1196u64;
        payload.extend_from_slice(&target_rip.to_le_bytes());

        let rep = frame
            .write_password(&payload, StackWriteMode::UncheckedC)
            .unwrap();
        assert!(rep.canary_corrupted);
        assert!(rep.saved_rbp_corrupted);
        assert!(rep.rip_hijacked);
        assert_eq!(rep.saved_rip, target_rip);
        assert_eq!(
            rep.outcome,
            StackExecOutcome::ControlFlowHijacked { target_rip }
        );
    }

    #[test]
    fn test_07_stack_canary_catches_overflow_before_ret_when_reordered() {
        // Với `-fstack-protector`, mảng ký tự được xếp ngay sát canary.
        let mut frame = SimulatedStackFrame::new(StackLayoutOrder::LocalsThenBuffer);
        let mut payload = vec![b'C'; 32];
        payload.extend_from_slice(&0x0000_DEAD_C0DE_0001u64.to_le_bytes());

        let rep = frame
            .write_password(&payload, StackWriteMode::StackCanaryC)
            .unwrap();
        assert!(rep.canary_corrupted);
        assert!(rep.rip_hijacked);
        // Dù saved_rip đã bị ghi đè, canary ngắt trước khi lệnh `ret` nhảy đi!
        assert_eq!(rep.outcome, StackExecOutcome::CanaryAbortedSigabrt);
        assert_eq!(frame.is_admin_u32(), 0);
    }

    #[test]
    fn test_08_stack_canary_limitation_on_unreordered_locals() {
        // Nếu biến cục bộ nằm giữa buffer và canary, ghi tràn đúng 4 byte làm hỏng is_admin mà không chạm canary!
        let mut frame = SimulatedStackFrame::new(StackLayoutOrder::BufferThenLocals);
        let rep = frame
            .write_password(&[b'Z'; 20], StackWriteMode::StackCanaryC)
            .unwrap();
        assert!(!rep.canary_corrupted);
        assert_eq!(rep.outcome, StackExecOutcome::AuthBypassed);
    }

    #[test]
    fn test_09_rust_bounds_checked_blocks_all_stack_corruption() {
        let mut frame = SimulatedStackFrame::new(StackLayoutOrder::BufferThenLocals);
        let before = *frame.raw_frame();

        let err = frame
            .write_password(&[b'A'; 44], StackWriteMode::RustBoundsChecked)
            .unwrap_err();
        assert_eq!(
            err,
            MemorySafetyError::BufferOverflowBlocked {
                attempted: 44,
                capacity: 16,
                offset: 0,
            }
        );
        // Toàn bộ 44 byte ngăn xếp hoàn toàn bất biến!
        assert_eq!(frame.raw_frame(), &before);
        assert_eq!(frame.canary_u64(), DEFAULT_STACK_CANARY);
        assert_eq!(frame.saved_rbp_u64(), DEFAULT_SAVED_RBP);
        assert_eq!(frame.saved_rip_u64(), DEFAULT_SAVED_RIP);
    }

    #[test]
    fn test_10_checked_alloc_bytes_catches_c_integer_wraparound() {
        // Trường hợp kinh điển: `count * size` tràn `usize::MAX` -> không được cấp phát nhỏ giả!
        let err = checked_alloc_bytes(usize::MAX / 2 + 1, 2, 16, 4096).unwrap_err();
        assert_eq!(err, MemorySafetyError::ArithmeticOverflow);

        let too_big = checked_alloc_bytes(100, 64, 16, 4096).unwrap_err();
        assert_eq!(
            too_big,
            MemorySafetyError::BufferOverflowBlocked {
                attempted: 6416,
                capacity: 4096,
                offset: 0,
            }
        );

        assert_eq!(checked_alloc_bytes(10, 32, 16, 4096), Ok(336));
    }

    #[test]
    fn test_11_take_bounded_utf8_handles_multibyte_and_overflow() {
        let s = "Việt"; // 'V'(1) + 'i'(1) + 'ệ'(3) + 't'(1) = 6 bytes
        assert_eq!(take_bounded_utf8(s, 1, 4), Ok("iệ"));
        assert!(matches!(
            take_bounded_utf8(s, 0, 4),
            Err(MemorySafetyError::InvalidUtf8Boundary { index: 0, end: 4 })
        ));
        assert!(matches!(
            take_bounded_utf8(s, 0, 10),
            Err(MemorySafetyError::InvalidSliceBounds { .. })
        ));
        assert_eq!(
            take_bounded_utf8(s, usize::MAX, 4),
            Err(MemorySafetyError::ArithmeticOverflow)
        );
    }

    #[test]
    fn test_12_simulated_heap_uaf_stale_read_and_checked_block() {
        let mut heap = SimulatedHeap::new(2);
        let ptr = heap.alloc_session("alice", true, LEGIT_AUTH_FN_ADDR);
        assert_eq!(heap.live_slot_count(), 1);
        assert_eq!(
            heap.deref_session_checked(ptr),
            Ok((true, LEGIT_AUTH_FN_ADDR))
        );

        heap.free_raw(ptr).unwrap();
        assert_eq!(heap.live_slot_count(), 0);

        // C vẫn giữ bản sao con trỏ `ptr` và đọc được dữ liệu cũ sau giải phóng!
        assert_eq!(
            heap.deref_session_unchecked(ptr).unwrap(),
            UncheckedDerefOutcome::StaleFreedRead {
                stale_is_admin: true,
                stale_fn_addr: LEGIT_AUTH_FN_ADDR,
            }
        );

        // Kiểm chứng thế hệ từ chối tức thì!
        assert_eq!(
            heap.deref_session_checked(ptr).unwrap_err(),
            MemorySafetyError::UseAfterFreeDetected {
                slot_index: ptr.slot_index,
                pointer_gen: 1,
                slot_gen: 1,
                state: SlotState::Freed,
            }
        );
    }

    #[test]
    fn test_13_simulated_heap_tcache_lifo_reuse_and_type_confusion_hijack() {
        let mut heap = SimulatedHeap::new(4);
        let dangling_ptr = heap.alloc_session("guest", false, LEGIT_AUTH_FN_ADDR);
        heap.free_raw(dangling_ptr).unwrap();

        // Kẻ tấn công nạp blob có cùng kích thước khe -> tcache LIFO trả lại ĐÚNG địa chỉ vừa free!
        let forged_target = 0x0000_4141_4141_4141u64;
        let mut blob = [0u8; 16];
        blob[0..8].copy_from_slice(&forged_target.to_le_bytes());
        blob[8] = 1;
        let spray_ptr = heap.alloc_spray_blob(&blob);

        assert_eq!(spray_ptr.slot_index, dangling_ptr.slot_index);
        assert_eq!(spray_ptr.address, dangling_ptr.address);

        // C ép kiểu nhầm blob thành UserSession -> nhảy tới địa chỉ giả mạo!
        assert_eq!(
            heap.deref_session_unchecked(dangling_ptr).unwrap(),
            UncheckedDerefOutcome::TypeConfusionHijack {
                forged_is_admin: true,
                forged_fn_addr: forged_target,
            }
        );

        // Kiểm chứng thế hệ nhận ra slot_gen=2 != pointer_gen=1!
        assert_eq!(
            heap.deref_session_checked(dangling_ptr).unwrap_err(),
            MemorySafetyError::UseAfterFreeDetected {
                slot_index: dangling_ptr.slot_index,
                pointer_gen: 1,
                slot_gen: 2,
                state: SlotState::Live,
            }
        );
    }

    #[test]
    fn test_14_simulated_heap_detects_double_free() {
        let mut heap = SimulatedHeap::new(1);
        let ptr = heap.alloc_session("bob", false, LEGIT_AUTH_FN_ADDR);
        heap.free_raw(ptr).unwrap();

        let err = heap.free_raw(ptr).unwrap_err();
        assert_eq!(
            err,
            MemorySafetyError::DoubleFreeDetected {
                slot_index: ptr.slot_index,
                pointer_gen: ptr.alloc_gen,
            }
        );
        assert_eq!(heap.double_free_count(), 1);
    }

    #[test]
    fn test_15_generational_arena_blocks_uaf_aba_and_double_remove() {
        let mut arena = GenerationalArena::new();
        let h1 = arena.insert(SafeUserSession::new("user1", false));
        assert_eq!(arena.live_len(), 1);
        assert_eq!(arena.get(h1).unwrap().username, "user1");

        arena.get_mut(h1).unwrap().is_admin = true;
        assert!(arena.get(h1).unwrap().is_admin);

        let popped = arena.remove(h1).unwrap();
        assert_eq!(popped.username, "user1");
        assert_eq!(arena.live_len(), 0);

        // Giải phóng lại h1 -> DoubleFreeDetected.
        assert_eq!(
            arena.remove(h1).unwrap_err(),
            MemorySafetyError::DoubleFreeDetected {
                slot_index: h1.index(),
                pointer_gen: 1,
            }
        );

        // Cấp phát mới tái sử dụng đúng khe 0 nhưng tăng generation!
        let h2 = arena.insert(SafeUserSession::new("user2", false));
        assert_eq!(h2.index(), h1.index());
        assert_eq!(h2.generation(), 3);
        assert_eq!(arena.slot_count(), 1);
        assert_eq!(arena.get(h2).unwrap().username, "user2");

        // Tay cầm cũ h1 vẫn bị chặn đứng dù khe 0 đang Live!
        assert_eq!(
            arena.get(h1).unwrap_err(),
            MemorySafetyError::UseAfterFreeDetected {
                slot_index: 0,
                pointer_gen: 1,
                slot_gen: 3,
                state: SlotState::Live,
            }
        );
    }

    #[test]
    fn test_16_generational_arena_invalid_index_and_affine_session_token() {
        let arena: GenerationalArena<SafeUserSession> = GenerationalArena::new();
        assert_eq!(
            arena
                .get(ArenaHandle {
                    index: 5,
                    generation: 1,
                })
                .unwrap_err(),
            MemorySafetyError::InvalidSlotIndex {
                slot_index: 5,
                total_slots: 0,
            }
        );

        let token = ActiveSessionToken::new(42, "admin", true);
        assert_eq!(token.session_id(), 42);
        assert_eq!(token.profile().username, "admin");
        assert!(token.profile().is_admin);
        assert_eq!(token.logout(), 42);
    }

    #[test]
    fn test_17_printf_leak_stack_words_defeats_aslr_and_canary() {
        let mut env = SimulatedPrintfEnv::with_default_secret_frame();
        // Kẻ tấn công chỉ truyền 0 đối số nhưng định dạng đọc 5 từ trên ngăn xếp!
        let trace = env.unsafe_printf("%p|%x|%s|%p|%p", 0);
        assert_eq!(trace.leaked_stack_indices, vec![0, 1, 2, 3, 4]);
        assert_eq!(
            trace.leaked_secrets,
            vec!["JWT_SECRET_KEY=9941".to_string()]
        );
        assert!(trace.rendered.contains("cafebabe"));
        assert!(trace.rendered.contains("deadbeefcafeba00"));
        assert!(trace.rendered.contains("555555551240"));
    }

    #[test]
    fn test_18_printf_percent_n_positional_arbitrary_write() {
        let mut env = SimulatedPrintfEnv::with_default_secret_frame();
        assert_eq!(env.read_writable_word(WRITABLE_ADMIN_FLAG_ADDR), Some(0));

        // In 64 ký tự rồi dùng `%6$n` ghi số `64` vào địa chỉ trỏ bởi từ thứ 6 (`is_admin_ptr`).
        let trace = env.unsafe_printf("%64c%6$n", 0);
        assert_eq!(trace.chars_written, 64);
        assert_eq!(trace.arbitrary_writes, vec![(WRITABLE_ADMIN_FLAG_ADDR, 64)]);
        assert_eq!(env.read_writable_word(WRITABLE_ADMIN_FLAG_ADDR), Some(64));
    }

    #[test]
    fn test_19_printf_escaped_percent_and_provided_args_no_false_leak() {
        let mut env = SimulatedPrintfEnv::with_default_secret_frame();
        // Nếu chuỗi định dạng đúng có 1 `%d` khớp với `args_provided = 1` và `%%` thoát nghĩa đen:
        let trace = env.unsafe_printf("Tiến độ: 100%%, id=%d", 1);
        assert_eq!(trace.rendered, "Tiến độ: 100%, id=42");
        assert!(trace.leaked_stack_indices.is_empty());
        assert!(trace.leaked_secrets.is_empty());
        assert!(trace.arbitrary_writes.is_empty());
    }

    #[test]
    fn test_20_safe_message_formatter_neutralizes_c_specifiers() {
        let payload = "%x %x %s %p %n %6$n";
        let out = SafeMessageFormatter::safe_literal_render(payload);
        assert_eq!(out, payload);

        let detected = SafeMessageFormatter::audit_untrusted_format_input(
            "Xin chào 100% %% và payload %x %s %6$n",
        );
        assert_eq!(detected, vec!["%x", "%s", "%6$n"]);
    }

    #[test]
    fn test_21_safe_template_render_happy_path_and_escaping() {
        let rendered = SafeMessageFormatter::safe_template_render(
            "{{log}} user={user}, code={code}, hex={addr}, ok={ok}",
            &[
                ("user", FormatArg::Str("%x %s %n")),
                ("code", FormatArg::Int(-7)),
                ("addr", FormatArg::Hex(0xBEEF)),
                ("ok", FormatArg::Bool(true)),
            ],
        )
        .unwrap();
        assert_eq!(
            rendered,
            "{log} user=%x %s %n, code=-7, hex=0xbeef, ok=true"
        );
    }

    #[test]
    fn test_22_safe_template_render_rejects_missing_or_malformed_syntax() {
        assert_eq!(
            SafeMessageFormatter::safe_template_render("{missing}", &[]).unwrap_err(),
            MemorySafetyError::MissingFormatParam {
                name: "missing".to_string(),
            }
        );
        assert!(matches!(
            SafeMessageFormatter::safe_template_render("bad {unclosed", &[]),
            Err(MemorySafetyError::InvalidFormatSyntax { .. })
        ));
        assert!(matches!(
            SafeMessageFormatter::safe_template_render("bad {}", &[]),
            Err(MemorySafetyError::InvalidFormatSyntax { .. })
        ));
        assert!(matches!(
            SafeMessageFormatter::safe_template_render("bad }", &[]),
            Err(MemorySafetyError::InvalidFormatSyntax { .. })
        ));
    }

    #[test]
    fn test_23_memory_safety_error_display_messages_are_nonempty() {
        let errs = [
            MemorySafetyError::BufferOverflowBlocked {
                attempted: 32,
                capacity: 16,
                offset: 0,
            },
            MemorySafetyError::InvalidSliceBounds {
                index: 1,
                len: 8,
                total: 4,
            },
            MemorySafetyError::InvalidUtf8Boundary { index: 0, end: 3 },
            MemorySafetyError::UseAfterFreeDetected {
                slot_index: 0,
                pointer_gen: 1,
                slot_gen: 2,
                state: SlotState::Freed,
            },
            MemorySafetyError::DoubleFreeDetected {
                slot_index: 0,
                pointer_gen: 1,
            },
            MemorySafetyError::InvalidSlotIndex {
                slot_index: 9,
                total_slots: 2,
            },
            MemorySafetyError::FormatAttackBlocked {
                specifiers: vec!["%n".to_string()],
            },
            MemorySafetyError::MissingFormatParam {
                name: "x".to_string(),
            },
            MemorySafetyError::InvalidFormatSyntax {
                detail: "test".to_string(),
            },
            MemorySafetyError::ArithmeticOverflow,
        ];
        for e in errs {
            assert!(!e.to_string().is_empty());
        }
    }

    #[test]
    fn test_24_end_to_end_demo_is_deterministic_and_complete() {
        let r1 = run_security_audit_demo();
        let r2 = run_security_audit_demo();
        assert_eq!(r1, r2);
        assert!(r1.contains("AuthBypassed"));
        assert!(r1.contains("TypeConfusionHijack"));
        assert!(r1.contains("JWT_SECRET_KEY=9941"));
        assert!(r1.contains("Phát hiện Use-After-Free"));
    }

    #[test]
    fn test_25_reject_if_format_attack_and_safe_write_at() {
        assert_eq!(
            SafeMessageFormatter::reject_if_format_attack("Tải hoàn tất 100%"),
            Ok("Tải hoàn tất 100%")
        );
        assert_eq!(
            SafeMessageFormatter::reject_if_format_attack("user=%x %2$n").unwrap_err(),
            MemorySafetyError::FormatAttackBlocked {
                specifiers: vec!["%x".to_string(), "%2$n".to_string()],
            }
        );

        let mut mgr = SafeBufferManager::new();
        assert_eq!(mgr.safe_write_at(12, b"ABCD"), Ok(4));
        assert_eq!(mgr.len(), 16);
        assert_eq!(
            mgr.safe_write_at(13, b"ABCD").unwrap_err(),
            MemorySafetyError::BufferOverflowBlocked {
                attempted: 4,
                capacity: 16,
                offset: 13,
            }
        );
    }
}
