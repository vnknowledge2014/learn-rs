//! Chương 39: Kiểm chứng An toàn Bộ nhớ Rust vs Unsafe Rust & FFI.
//!
//! Crate minh họa trọn vẹn ranh giới giữa kiểm chứng tĩnh của Safe Rust và nghĩa vụ
//! chứng minh thủ công trong Unsafe Rust (Rust 2024):
//! - Tầng 1: Trạng thái FFI (`FfiStatus`), lỗi an toàn (`SafetyError`), kiểm toán
//!   bố cục `#[repr(C)]` (`NativePoint`, `PaddedHeader`, `CompactHeader`) và
//!   `union` có gắn thẻ phân biệt (`TaggedFfiWord`).
//! - Tầng 2: Vỏ bọc an toàn `SafeRawBuffer` trên `NonNull<u8>` + `Layout`, `Drop`,
//!   `Send`/`Sync`, `raw_swap`/`safe_swap` và chia lát cắt khả biến rời nhau.
//! - Tầng 3: Cầu nối C ABI (`unsafe extern "C"` `strlen`, `CString`/`CStr`,
//!   `OpaqueFfiBuffer`, callback `Option<extern "C" fn>`, rào chắn `catch_unwind`,
//!   và truy cập `static mut` đồng bộ qua `&raw mut` + `Mutex`).
//! - Tầng 4: Bộ mô phỏng kiểm chứng quyền mượn kiểu Stacked Borrows (`BorrowStackVerifier`).

#![deny(unsafe_op_in_unsafe_fn)]

use std::alloc::{Layout, alloc, dealloc, realloc};
use std::ffi::{CStr, CString};
use std::fmt;
use std::mem::{align_of, offset_of, size_of};
use std::os::raw::{c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use std::slice;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

// ============================================================================
// TẦNG 1: TRẠNG THÁI FFI, LỖI AN TOÀN, BỐ CỤC #[repr(C)] & UNION CÓ NHÃN
// ============================================================================

/// Mã trạng thái chuẩn C ABI trả về qua biên giới FFI (không bao giờ ném panic).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfiStatus {
    Ok = 0,
    NullPointer = -1,
    OutOfBounds = -2,
    ZeroCapacity = -3,
    InvalidAlignment = -4,
    CapacityOverflow = -5,
    InteriorNul = -6,
    InvalidUtf8 = -7,
    OverlapDetected = -8,
    AllocationFailed = -9,
    TagMismatch = -10,
    Panicked = -11,
}

impl FfiStatus {
    /// Trả về mã số nguyên `i32` chuẩn C ABI.
    pub const fn code(self) -> i32 {
        self as i32
    }

    /// Kiểm tra xem thao tác FFI có thành công hay không.
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::Ok)
    }

    /// Giải mã số nguyên thô từ C sang `FfiStatus` an toàn (tránh UB khi nhận giá trị lạ).
    pub const fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self::Ok),
            -1 => Some(Self::NullPointer),
            -2 => Some(Self::OutOfBounds),
            -3 => Some(Self::ZeroCapacity),
            -4 => Some(Self::InvalidAlignment),
            -5 => Some(Self::CapacityOverflow),
            -6 => Some(Self::InteriorNul),
            -7 => Some(Self::InvalidUtf8),
            -8 => Some(Self::OverlapDetected),
            -9 => Some(Self::AllocationFailed),
            -10 => Some(Self::TagMismatch),
            -11 => Some(Self::Panicked),
            _ => None,
        }
    }
}

/// Nhãn kiểu dữ liệu đang hoạt động trong `TaggedFfiWord`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordKind {
    Unsigned = 0,
    Signed = 1,
    Float = 2,
    Bytes = 3,
}

/// Lỗi an toàn bộ nhớ và FFI trong crate `ch39`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafetyError {
    ZeroCapacity,
    InvalidAlignment {
        align: usize,
    },
    CapacityOverflow,
    AllocationFailed,
    OutOfBounds {
        index: usize,
        capacity: usize,
    },
    NullPointer {
        param: &'static str,
    },
    InteriorNul,
    InvalidUtf8,
    MissingNulTerminator {
        max_bytes: usize,
    },
    BufferTooSmall {
        required: usize,
        available: usize,
    },
    TagMismatch {
        expected: WordKind,
        actual: WordKind,
    },
    AliasViolation {
        detail: String,
    },
}

impl SafetyError {
    /// Ánh xạ lỗi Rust sang mã trạng thái FFI tương ứng.
    pub const fn status(&self) -> FfiStatus {
        match self {
            Self::ZeroCapacity => FfiStatus::ZeroCapacity,
            Self::InvalidAlignment { .. } => FfiStatus::InvalidAlignment,
            Self::CapacityOverflow => FfiStatus::CapacityOverflow,
            Self::AllocationFailed => FfiStatus::AllocationFailed,
            Self::OutOfBounds { .. } | Self::BufferTooSmall { .. } => FfiStatus::OutOfBounds,
            Self::NullPointer { .. } => FfiStatus::NullPointer,
            Self::InteriorNul | Self::MissingNulTerminator { .. } => FfiStatus::InteriorNul,
            Self::InvalidUtf8 => FfiStatus::InvalidUtf8,
            Self::TagMismatch { .. } => FfiStatus::TagMismatch,
            Self::AliasViolation { .. } => FfiStatus::OverlapDetected,
        }
    }
}

impl fmt::Display for SafetyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroCapacity => write!(f, "dung lượng bộ đệm phải lớn hơn 0"),
            Self::InvalidAlignment { align } => {
                write!(f, "căn lề {align} không phải lũy thừa của 2")
            }
            Self::CapacityOverflow => write!(f, "tràn kích thước bố cục bộ nhớ (Layout overflow)"),
            Self::AllocationFailed => write!(f, "cấp phát vùng nhớ thô trên Heap thất bại"),
            Self::OutOfBounds { index, capacity } => {
                write!(f, "truy cập vị trí {index} vượt dung lượng {capacity}")
            }
            Self::NullPointer { param } => write!(f, "con trỏ null tại tham số `{param}`"),
            Self::InteriorNul => write!(f, "chuỗi chứa byte `\\0` nằm giữa nội dung"),
            Self::InvalidUtf8 => write!(f, "chuỗi C không phải UTF-8 hợp lệ"),
            Self::MissingNulTerminator { max_bytes } => {
                write!(f, "không thấy byte kết thúc `\\0` trong {max_bytes} byte")
            }
            Self::BufferTooSmall {
                required,
                available,
            } => write!(
                f,
                "bộ đệm đích quá nhỏ: cần {required} byte nhưng chỉ có {available} byte"
            ),
            Self::TagMismatch { expected, actual } => write!(
                f,
                "sai nhãn kiểu union: kỳ vọng {expected:?}, thực tế đang giữ {actual:?}"
            ),
            Self::AliasViolation { detail } => write!(f, "vi phạm quy tắc mượn/bí danh: {detail}"),
        }
    }
}

impl std::error::Error for SafetyError {}

/// Cấu trúc tọa độ tương thích 100% với bố cục bộ nhớ C ABI (8 byte, không padding).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativePoint {
    pub x: i32,
    pub y: i32,
}

/// Cấu trúc `#[repr(C)]` có các trường đặt chưa tối ưu, phát sinh 5 byte đệm (padding).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaddedHeader {
    pub tag: u8,
    pub payload_len: u32,
    pub flags: u16,
}

/// Cấu trúc `#[repr(C)]` đã sắp xếp lại trường từ lớn đến nhỏ, thu gọn còn 8 byte.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactHeader {
    pub payload_len: u32,
    pub flags: u16,
    pub tag: u8,
}

/// Kết quả kiểm toán bố cục nhị phân của một cấu trúc `#[repr(C)]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbiLayout {
    pub size: usize,
    pub align: usize,
    pub payload_bytes: usize,
    pub padding_bytes: usize,
}

/// Kiểm toán kích thước, căn lề và số byte đệm của `PaddedHeader`.
pub const fn inspect_padded_header_layout() -> AbiLayout {
    let size = size_of::<PaddedHeader>();
    let payload_bytes = size_of::<u8>() + size_of::<u32>() + size_of::<u16>();
    AbiLayout {
        size,
        align: align_of::<PaddedHeader>(),
        payload_bytes,
        padding_bytes: size - payload_bytes,
    }
}

/// Kiểm toán kích thước, căn lề và số byte đệm của `CompactHeader`.
pub const fn inspect_compact_header_layout() -> AbiLayout {
    let size = size_of::<CompactHeader>();
    let payload_bytes = size_of::<u32>() + size_of::<u16>() + size_of::<u8>();
    AbiLayout {
        size,
        align: align_of::<CompactHeader>(),
        payload_bytes,
        padding_bytes: size - payload_bytes,
    }
}

/// Trả về độ lệch byte từng trường của `PaddedHeader` bằng macro chuẩn `offset_of!`.
pub const fn padded_header_offsets() -> (usize, usize, usize) {
    (
        offset_of!(PaddedHeader, tag),
        offset_of!(PaddedHeader, payload_len),
        offset_of!(PaddedHeader, flags),
    )
}

/// Đóng gói tường minh `PaddedHeader` thành 7 byte little-endian, KHÔNG chạm byte đệm chưa khởi tạo.
pub fn pack_padded_header_le(header: &PaddedHeader) -> [u8; 7] {
    let len_bytes = header.payload_len.to_le_bytes();
    let flag_bytes = header.flags.to_le_bytes();
    [
        header.tag,
        len_bytes[0],
        len_bytes[1],
        len_bytes[2],
        len_bytes[3],
        flag_bytes[0],
        flag_bytes[1],
    ]
}

/// Siêu năng lực `unsafe` #5: `union` chia sẻ chung một vùng nhớ 8 byte cho nhiều kiểu C ABI.
#[repr(C)]
#[derive(Clone, Copy)]
pub union FfiWordUnion {
    pub as_u64: u64,
    pub as_i64: i64,
    pub as_f64: f64,
    pub as_bytes: [u8; 8],
}

/// Vỏ bọc an toàn cho `FfiWordUnion`: luôn lưu kèm nhãn phân biệt `WordKind`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TaggedFfiWord {
    tag: WordKind,
    data: FfiWordUnion,
}

impl TaggedFfiWord {
    /// Khởi tạo giá trị không dấu 64-bit.
    pub const fn from_u64(v: u64) -> Self {
        Self {
            tag: WordKind::Unsigned,
            data: FfiWordUnion { as_u64: v },
        }
    }

    /// Khởi tạo giá trị có dấu 64-bit.
    pub const fn from_i64(v: i64) -> Self {
        Self {
            tag: WordKind::Signed,
            data: FfiWordUnion { as_i64: v },
        }
    }

    /// Khởi tạo giá trị số thực 64-bit.
    pub const fn from_f64(v: f64) -> Self {
        Self {
            tag: WordKind::Float,
            data: FfiWordUnion { as_f64: v },
        }
    }

    /// Khởi tạo mảng 8 byte thô.
    pub const fn from_bytes(v: [u8; 8]) -> Self {
        Self {
            tag: WordKind::Bytes,
            data: FfiWordUnion { as_bytes: v },
        }
    }

    /// Trả về nhãn kiểu hiện đang hoạt động trong `union`.
    pub const fn kind(&self) -> WordKind {
        self.tag
    }

    /// Đọc an toàn dưới dạng `u64` (chỉ thành công khi `tag == WordKind::Unsigned`).
    pub const fn as_u64(&self) -> Result<u64, SafetyError> {
        if !matches!(self.tag, WordKind::Unsigned) {
            return Err(SafetyError::TagMismatch {
                expected: WordKind::Unsigned,
                actual: self.tag,
            });
        }
        // SAFETY: Đã kiểm tra `self.tag == WordKind::Unsigned`, trường `as_u64` đã được khởi tạo.
        Ok(unsafe { self.data.as_u64 })
    }

    /// Đọc an toàn dưới dạng `i64`.
    pub const fn as_i64(&self) -> Result<i64, SafetyError> {
        if !matches!(self.tag, WordKind::Signed) {
            return Err(SafetyError::TagMismatch {
                expected: WordKind::Signed,
                actual: self.tag,
            });
        }
        // SAFETY: Đã kiểm tra `self.tag == WordKind::Signed`, trường `as_i64` đã được khởi tạo.
        Ok(unsafe { self.data.as_i64 })
    }

    /// Đọc an toàn dưới dạng `f64`.
    pub const fn as_f64(&self) -> Result<f64, SafetyError> {
        if !matches!(self.tag, WordKind::Float) {
            return Err(SafetyError::TagMismatch {
                expected: WordKind::Float,
                actual: self.tag,
            });
        }
        // SAFETY: Đã kiểm tra `self.tag == WordKind::Float`, trường `as_f64` đã được khởi tạo.
        Ok(unsafe { self.data.as_f64 })
    }

    /// Đọc an toàn dưới dạng mảng `[u8; 8]`.
    pub const fn as_bytes(&self) -> Result<[u8; 8], SafetyError> {
        if !matches!(self.tag, WordKind::Bytes) {
            return Err(SafetyError::TagMismatch {
                expected: WordKind::Bytes,
                actual: self.tag,
            });
        }
        // SAFETY: Đã kiểm tra `self.tag == WordKind::Bytes`, trường `as_bytes` đã được khởi tạo.
        Ok(unsafe { self.data.as_bytes })
    }

    /// Trích xuất biểu diễn 64-bit thô (hợp lệ cho mọi biến thể vì cả 4 đều chiếm trọn 8 byte khởi tạo).
    pub const fn raw_bits(&self) -> u64 {
        // SAFETY: Mọi constructor đều ghi đủ 64 bit hợp lệ không chứa padding; `u64` không có trap bit pattern.
        unsafe { self.data.as_u64 }
    }
}

// ============================================================================
// TẦNG 2: VỎ BỌC AN TOÀN TRÊN CON TRỎ THÔ HEAP (`SafeRawBuffer` & `raw_swap`)
// ============================================================================

/// Vỏ bọc an toàn (`Safe Abstraction Wrapper`) quản lý khối cấp phát Heap thô qua `NonNull<u8>`.
///
/// Bất biến mô-đun:
/// 1. `ptr` luôn trỏ tới vùng nhớ do trình cấp phát toàn cục cấp với đúng `self.layout`.
/// 2. `self.layout.size() == self.capacity > 0`.
/// 3. Toàn bộ `0..self.capacity` byte đều đã được khởi tạo hợp lệ (không có byte chưa khởi tạo).
/// 4. Nhờ `NonNull<u8>`, `Option<SafeRawBuffer>` kích hoạt tối ưu hóa khe trống (NPO).
pub struct SafeRawBuffer {
    ptr: NonNull<u8>,
    capacity: usize,
    layout: Layout,
}

impl SafeRawBuffer {
    /// Khởi tạo bộ đệm trên Heap với căn lề mặc định 1 byte và toàn bộ byte đặt về `0`.
    pub fn with_capacity(capacity: usize) -> Result<Self, SafetyError> {
        Self::with_aligned_capacity(capacity, 1)
    }

    /// Khởi tạo bộ đệm với căn lề tùy chỉnh (`align` phải là lũy thừa của 2).
    pub fn with_aligned_capacity(capacity: usize, align: usize) -> Result<Self, SafetyError> {
        if capacity == 0 {
            return Err(SafetyError::ZeroCapacity);
        }
        if !align.is_power_of_two() {
            return Err(SafetyError::InvalidAlignment { align });
        }

        let layout =
            Layout::from_size_align(capacity, align).map_err(|_| SafetyError::CapacityOverflow)?;

        // SAFETY: `layout.size() == capacity > 0` đã được kiểm tra ở trên.
        let raw_ptr = unsafe { alloc(layout) };
        let Some(ptr) = NonNull::new(raw_ptr) else {
            return Err(SafetyError::AllocationFailed);
        };

        // SAFETY: `ptr` không null và trỏ tới đúng `capacity` byte vừa cấp phát bởi `alloc(layout)`.
        unsafe {
            std::ptr::write_bytes(ptr.as_ptr(), 0, capacity);
        }

        Ok(Self {
            ptr,
            capacity,
            layout,
        })
    }

    /// Ghi 1 byte tại `offset` sau khi kiểm tra biên.
    pub fn write_byte(&mut self, offset: usize, value: u8) -> Result<(), SafetyError> {
        if offset >= self.capacity {
            return Err(SafetyError::OutOfBounds {
                index: offset,
                capacity: self.capacity,
            });
        }

        // SAFETY: `offset < self.capacity` nên `ptr.add(offset)` nằm trọn trong vùng đã cấp phát;
        // `&mut self` bảo đảm độc quyền ghi.
        unsafe {
            *self.ptr.as_ptr().add(offset) = value;
        }
        Ok(())
    }

    /// Đọc 1 byte tại `offset` an toàn (`None` nếu vượt biên).
    pub fn read_byte(&self, offset: usize) -> Option<u8> {
        if offset >= self.capacity {
            return None;
        }

        // SAFETY: `offset < self.capacity` và toàn bộ byte đã khởi tạo từ lúc tạo/mở rộng.
        unsafe { Some(*self.ptr.as_ptr().add(offset)) }
    }

    /// Ghi lát byte `src` bắt đầu từ `offset`, chặn tràn biên trước khi sao chép.
    pub fn write_slice(&mut self, offset: usize, src: &[u8]) -> Result<(), SafetyError> {
        let end = offset
            .checked_add(src.len())
            .ok_or(SafetyError::CapacityOverflow)?;
        if end > self.capacity {
            return Err(SafetyError::OutOfBounds {
                index: end.saturating_sub(1),
                capacity: self.capacity,
            });
        }

        if !src.is_empty() {
            // SAFETY: `src` và vùng nhớ nội bộ của `self` không chồng lấn nhờ `&mut self`,
            // và `offset + src.len() <= self.capacity`.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    src.as_ptr(),
                    self.ptr.as_ptr().add(offset),
                    src.len(),
                );
            }
        }
        Ok(())
    }

    /// Đọc lát byte `[offset .. offset + len]` dưới dạng tham chiếu mượn an toàn.
    pub fn read_slice(&self, offset: usize, len: usize) -> Result<&[u8], SafetyError> {
        let end = offset
            .checked_add(len)
            .ok_or(SafetyError::CapacityOverflow)?;
        if end > self.capacity {
            return Err(SafetyError::OutOfBounds {
                index: end.saturating_sub(1),
                capacity: self.capacity,
            });
        }

        // SAFETY: `[offset .. end]` nằm trọn trong khối đã cấp phát và khởi tạo, gắn với vòng đời `&self`.
        Ok(unsafe { slice::from_raw_parts(self.ptr.as_ptr().add(offset), len) })
    }

    /// Trả về góc nhìn bất biến toàn bộ bộ đệm.
    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: `self.ptr` hợp lệ, đã khởi tạo đủ `self.capacity` byte, gắn với vòng đời `&self`.
        unsafe { slice::from_raw_parts(self.ptr.as_ptr(), self.capacity) }
    }

    /// Trả về góc nhìn khả biến toàn bộ bộ đệm.
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: `&mut self` bảo đảm độc quyền truy cập toàn bộ `self.capacity` byte đã khởi tạo.
        unsafe { slice::from_raw_parts_mut(self.ptr.as_ptr(), self.capacity) }
    }

    /// Chia bộ đệm thành hai lát cắt khả biến rời nhau tại vị trí `mid`.
    pub fn split_at_mut_checked(
        &mut self,
        mid: usize,
    ) -> Result<(&mut [u8], &mut [u8]), SafetyError> {
        split_slice_mut_checked(self.as_mut_slice(), mid)
    }

    /// Thay đổi dung lượng bộ đệm qua `realloc`, giữ nguyên tiền tố chung và điền `0` phần mở rộng.
    pub fn resize(&mut self, new_capacity: usize) -> Result<(), SafetyError> {
        if new_capacity == 0 {
            return Err(SafetyError::ZeroCapacity);
        }
        let new_layout = Layout::from_size_align(new_capacity, self.layout.align())
            .map_err(|_| SafetyError::CapacityOverflow)?;

        // SAFETY: `self.ptr` được cấp phát bằng `self.layout` và `new_layout.size() > 0`.
        let resized = unsafe { realloc(self.ptr.as_ptr(), self.layout, new_capacity) };
        let Some(new_ptr) = NonNull::new(resized) else {
            // `realloc` thất bại giữ nguyên khối cũ trong `self.ptr` — không làm hỏng bất biến!
            return Err(SafetyError::AllocationFailed);
        };

        if new_capacity > self.capacity {
            let extra = new_capacity - self.capacity;
            // SAFETY: `[self.capacity .. new_capacity]` vừa được `realloc` mở rộng hợp lệ, cần khởi tạo 0.
            unsafe {
                std::ptr::write_bytes(new_ptr.as_ptr().add(self.capacity), 0, extra);
            }
        }

        self.ptr = new_ptr;
        self.capacity = new_capacity;
        self.layout = new_layout;
        Ok(())
    }

    /// Đặt toàn bộ bộ đệm về byte `0`.
    pub fn clear(&mut self) {
        // SAFETY: `self.ptr` trỏ tới `self.capacity` byte thuộc sở hữu độc quyền của `&mut self`.
        unsafe {
            std::ptr::write_bytes(self.ptr.as_ptr(), 0, self.capacity);
        }
    }

    /// Dung lượng hiện tại (tính bằng byte).
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Căn lề byte của bộ đệm.
    pub const fn alignment(&self) -> usize {
        self.layout.align()
    }

    /// Địa chỉ nguyên (`Strict Provenance`) của khối nhớ trên Heap (chỉ để quan sát).
    pub fn raw_addr(&self) -> usize {
        self.ptr.as_ptr().addr()
    }
}

impl Drop for SafeRawBuffer {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` được cấp phát bởi trình cấp phát toàn cục với đúng `self.layout`,
        // chưa từng bị giải phóng vì `Drop` chỉ chạy một lần duy nhất khi hết vòng đời.
        unsafe {
            dealloc(self.ptr.as_ptr(), self.layout);
        }
    }
}

// Siêu năng lực `unsafe` #3: Tự cài trait đánh dấu `Send` và `Sync`.
// SAFETY: `SafeRawBuffer` nắm giữ độc quyền vùng cấp phát Heap gồm các byte `u8` (`Send + Sync`);
// mọi thao tác đọc chỉ cần `&self`, mọi thao tác ghi hay `Drop` đều đòi `&mut self` (không có
// khả biến nội tại không đồng bộ), nên chuyển hay chia sẻ tham chiếu qua nhiều luồng là an toàn.
unsafe impl Send for SafeRawBuffer {}
// SAFETY: Xem lập luận ở `unsafe impl Send for SafeRawBuffer` ở trên.
unsafe impl Sync for SafeRawBuffer {}

/// Chia một lát cắt khả biến thành hai lát cắt khả biến rời nhau tại chỉ số `mid`.
pub fn split_slice_mut_checked<T>(
    slice: &mut [T],
    mid: usize,
) -> Result<(&mut [T], &mut [T]), SafetyError> {
    let len = slice.len();
    if mid > len {
        return Err(SafetyError::OutOfBounds {
            index: mid,
            capacity: len,
        });
    }
    let ptr = slice.as_mut_ptr();
    // SAFETY: `0..mid` và `mid..len` hoàn toàn không giao nhau, cùng nằm trong phạm vi
    // đã khởi tạo của `slice`, và nhận toàn quyền mượn độc quyền từ `slice`.
    unsafe {
        let left = slice::from_raw_parts_mut(ptr, mid);
        let right = slice::from_raw_parts_mut(ptr.add(mid), len - mid);
        Ok((left, right))
    }
}

/// Siêu năng lực `unsafe` #1 & #2: Hoán đổi hai ô nhớ qua con trỏ thô bất kể kiểu `T`.
///
/// # Safety
/// Người gọi phải bảo đảm `a` và `b` không null, căn chỉnh đúng chuẩn `align_of::<T>()`,
/// trỏ tới giá trị `T` đã khởi tạo hợp lệ và không bị tham chiếu đồng thời từ nơi khác.
pub unsafe fn raw_swap<T>(a: *mut T, b: *mut T) {
    if a == b {
        return;
    }
    // SAFETY: Trong Rust 2024, thân `unsafe fn` vẫn cần khối `unsafe` tường minh;
    // `a != b` và tiền điều kiện của người gọi bảo đảm không chồng lấn, `read`/`write`
    // chuyển quyền sở hữu bit mà không kích hoạt `Drop` trung gian.
    unsafe {
        let tmp = std::ptr::read(a);
        std::ptr::write(a, std::ptr::read(b));
        std::ptr::write(b, tmp);
    }
}

/// Vỏ bọc an toàn cho `raw_swap`: trình kiểm tra mượn bảo đảm hai `&mut T` không thể trùng nhau.
pub fn safe_swap<T>(a: &mut T, b: &mut T) {
    // SAFETY: Hai tham chiếu `&mut T` chắc chắn hợp lệ, căn chỉnh đúng, đã khởi tạo
    // và không bao giờ trỏ vào cùng một vùng nhớ.
    unsafe {
        raw_swap(a as *mut T, b as *mut T);
    }
}

// ============================================================================
// TẦNG 3: CẦU NỐI FFI C ABI, CHUỖI C, CON TRỎ ĐỤC & RÀO CHẮN `catch_unwind`
// ============================================================================

// Rust 2024 bắt buộc viết `unsafe extern "C" { ... }` cho mọi khai báo hàm ngoại lai.
unsafe extern "C" {
    fn strlen(s: *const c_char) -> usize;
}

#[cfg(unix)]
unsafe extern "C" {
    fn getpid() -> i32;
}

/// Gọi `strlen` từ thư viện C chuẩn qua vỏ bọc an toàn nhận `&CStr` (luôn có byte `\0`).
pub fn c_str_len_via_libc(cstr: &CStr) -> usize {
    // SAFETY: `CStr::as_ptr()` bảo đảm trỏ tới chuỗi kết thúc bằng `\0` hợp lệ.
    unsafe { strlen(cstr.as_ptr()) }
}

/// Chuyển `&str` thành `CString` kết thúc `\0`, từ chối chuỗi có `\0` nằm giữa.
pub fn make_c_string(s: &str) -> Result<CString, SafetyError> {
    CString::new(s).map_err(|_| SafetyError::InteriorNul)
}

/// Đọc chuỗi UTF-8 từ con trỏ thô C với giới hạn tối đa `max_bytes` để tránh quét vượt biên.
///
/// # Safety
/// Nếu `ptr` khác null, vùng nhớ `[ptr .. ptr + max_bytes)` (hoặc tới byte `\0` đầu tiên)
/// phải hợp lệ để đọc trong suốt thời gian sống `'a`.
pub unsafe fn read_c_str_bounded<'a>(
    ptr: *const c_char,
    max_bytes: usize,
) -> Result<&'a str, SafetyError> {
    if ptr.is_null() {
        return Err(SafetyError::NullPointer { param: "ptr" });
    }
    if max_bytes == 0 {
        return Err(SafetyError::MissingNulTerminator { max_bytes });
    }

    // SAFETY: Người gọi bảo đảm vùng nhớ tối đa `max_bytes` từ `ptr` đọc được hợp lệ.
    let raw_bytes = unsafe { slice::from_raw_parts(ptr.cast::<u8>(), max_bytes) };
    let cstr = CStr::from_bytes_until_nul(raw_bytes)
        .map_err(|_| SafetyError::MissingNulTerminator { max_bytes })?;
    cstr.to_str().map_err(|_| SafetyError::InvalidUtf8)
}

#[cfg(unix)]
/// Trả về mã tiến trình POSIX hiện hành thông qua `getpid` của libc.
pub fn current_unix_pid() -> i32 {
    // SAFETY: `getpid` là lời gọi POSIX không nhận con trỏ và không thể hỏng bộ nhớ.
    unsafe { getpid() }
}

// Siêu năng lực `unsafe` #4: Truy cập biến tĩnh khả biến `static mut` có khóa bảo vệ.
static FFI_AUDIT_LOCK: Mutex<()> = Mutex::new(());
static mut FFI_AUDIT_CALL_COUNT: u64 = 0;

/// Tăng bộ đếm kiểm toán FFI (`static mut`) an toàn đa luồng bằng `Mutex` và `&raw mut`.
pub fn increment_ffi_audit_count() -> u64 {
    let _guard = FFI_AUDIT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let ptr = &raw mut FFI_AUDIT_CALL_COUNT;
    // SAFETY: Đã giữ khóa độc quyền `FFI_AUDIT_LOCK`, không có luồng nào khác đọc/ghi `FFI_AUDIT_CALL_COUNT`,
    // và dùng `&raw mut` để không tạo tham chiếu Rust vi phạm `static_mut_refs` của Rust 2024.
    unsafe {
        let next = (*ptr).wrapping_add(1);
        *ptr = next;
        next
    }
}

/// Đọc giá trị bộ đếm kiểm toán FFI hiện tại.
pub fn current_ffi_audit_count() -> u64 {
    let _guard = FFI_AUDIT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let ptr = &raw const FFI_AUDIT_CALL_COUNT;
    // SAFETY: Đã giữ `FFI_AUDIT_LOCK`, đọc nguyên giá trị `u64` không có tranh chấp dữ liệu.
    unsafe { *ptr }
}

/// Bộ đếm toàn cục dùng cho bài kiểm thử chứng minh `FfiOwnedHandle` tự giải phóng đúng số lần.
static OPAQUE_ALLOC_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Số lượng `OpaqueFfiBuffer` hiện đang sống trên Heap.
pub fn active_opaque_handle_count() -> usize {
    OPAQUE_ALLOC_COUNTER.load(Ordering::SeqCst)
}

/// Kiểu con trỏ đục (*Opaque Handle*) xuất qua ranh giới C ABI.
pub struct OpaqueFfiBuffer {
    inner: SafeRawBuffer,
}

/// Rào chắn `catch_unwind` ngăn tuyệt đối panic thoát ra ranh giới `extern "C"`.
pub fn ffi_guard<F>(operation: F) -> FfiStatus
where
    F: FnOnce() -> FfiStatus,
{
    match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(status) => status,
        Err(_) => FfiStatus::Panicked,
    }
}

fn ranges_overlap(a_start: usize, a_len: usize, b_start: usize, b_len: usize) -> bool {
    if a_len == 0 || b_len == 0 {
        return false;
    }
    let a_end = a_start.saturating_add(a_len);
    let b_end = b_start.saturating_add(b_len);
    a_start < b_end && b_start < a_end
}

/// Hàm C ABI tạo một `OpaqueFfiBuffer` trên Heap và ghi con trỏ vào `out_handle`.
///
/// # Safety
/// `out_handle` phải khác null, căn chỉnh cho `*mut OpaqueFfiBuffer`, và có thể ghi được.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ch39_buf_new(
    capacity: usize,
    out_handle: *mut *mut OpaqueFfiBuffer,
) -> FfiStatus {
    ffi_guard(|| {
        increment_ffi_audit_count();
        if out_handle.is_null() {
            return FfiStatus::NullPointer;
        }
        match SafeRawBuffer::with_capacity(capacity) {
            Ok(inner) => {
                let boxed = Box::new(OpaqueFfiBuffer { inner });
                let raw = Box::into_raw(boxed);
                OPAQUE_ALLOC_COUNTER.fetch_add(1, Ordering::SeqCst);
                // SAFETY: `out_handle` được người gọi bảo đảm hợp lệ và đã kiểm tra khác null.
                unsafe {
                    *out_handle = raw;
                }
                FfiStatus::Ok
            }
            Err(err) => err.status(),
        }
    })
}

/// Hàm C ABI ghi `len` byte từ `data` vào `handle` tại vị trí `offset`.
///
/// # Safety
/// `handle` phải trỏ tới `OpaqueFfiBuffer` đang sống hợp lệ; nếu `len > 0`, `data` phải đọc được `len` byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ch39_buf_write(
    handle: *mut OpaqueFfiBuffer,
    data: *const u8,
    len: usize,
    offset: usize,
) -> FfiStatus {
    ffi_guard(|| {
        increment_ffi_audit_count();
        if handle.is_null() {
            return FfiStatus::NullPointer;
        }
        if len > 0 && data.is_null() {
            return FfiStatus::NullPointer;
        }

        // SAFETY: Kiểm tra chồng lấn địa chỉ trước khi tạo `&mut OpaqueFfiBuffer` và `&[u8]`
        // để tránh tạo đồng thời bí danh đọc-ghi.
        unsafe {
            let buf_ref = &mut *handle;
            if ranges_overlap(
                buf_ref.inner.raw_addr(),
                buf_ref.inner.capacity(),
                data.addr(),
                len,
            ) {
                return FfiStatus::OverlapDetected;
            }
            let src = if len == 0 {
                &[][..]
            } else {
                slice::from_raw_parts(data, len)
            };
            match buf_ref.inner.write_slice(offset, src) {
                Ok(()) => FfiStatus::Ok,
                Err(err) => err.status(),
            }
        }
    })
}

/// Hàm C ABI đọc `out_len` byte từ `handle` tại `offset` vào `out_buf`.
///
/// # Safety
/// `handle` phải trỏ tới `OpaqueFfiBuffer` hợp lệ; nếu `out_len > 0`, `out_buf` phải ghi được `out_len` byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ch39_buf_read(
    handle: *const OpaqueFfiBuffer,
    offset: usize,
    out_buf: *mut u8,
    out_len: usize,
) -> FfiStatus {
    ffi_guard(|| {
        increment_ffi_audit_count();
        if handle.is_null() {
            return FfiStatus::NullPointer;
        }
        if out_len > 0 && out_buf.is_null() {
            return FfiStatus::NullPointer;
        }

        // SAFETY: Kiểm tra `out_buf` không chồng lấn vùng nhớ của `handle` trước khi tạo `&mut [u8]`.
        unsafe {
            let buf_ref = &*handle;
            if ranges_overlap(
                buf_ref.inner.raw_addr(),
                buf_ref.inner.capacity(),
                out_buf.addr(),
                out_len,
            ) {
                return FfiStatus::OverlapDetected;
            }
            match buf_ref.inner.read_slice(offset, out_len) {
                Ok(src) => {
                    if !src.is_empty() {
                        std::ptr::copy_nonoverlapping(src.as_ptr(), out_buf, out_len);
                    }
                    FfiStatus::Ok
                }
                Err(err) => err.status(),
            }
        }
    })
}

/// Hàm C ABI truy vấn dung lượng của `handle`.
///
/// # Safety
/// `handle` và `out_len` phải khác null và trỏ tới vùng nhớ hợp lệ.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ch39_buf_len(
    handle: *const OpaqueFfiBuffer,
    out_len: *mut usize,
) -> FfiStatus {
    ffi_guard(|| {
        increment_ffi_audit_count();
        if handle.is_null() || out_len.is_null() {
            return FfiStatus::NullPointer;
        }
        // SAFETY: Cả hai con trỏ đã được kiểm tra khác null và hợp lệ theo hợp đồng gọi.
        unsafe {
            *out_len = (*handle).inner.capacity();
        }
        FfiStatus::Ok
    })
}

/// Hàm C ABI duyệt từng byte của `handle` qua con trỏ hàm callback `Option<extern "C" fn(...)>` và `userdata`.
///
/// # Safety
/// `handle` phải hợp lệ; `cb` (nếu `Some`) phải an toàn khi nhận từng byte kèm `userdata`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ch39_buf_visit(
    handle: *const OpaqueFfiBuffer,
    cb: Option<extern "C" fn(u8, *mut c_void) -> bool>,
    userdata: *mut c_void,
) -> FfiStatus {
    ffi_guard(|| {
        increment_ffi_audit_count();
        if handle.is_null() {
            return FfiStatus::NullPointer;
        }
        let Some(callback) = cb else {
            return FfiStatus::NullPointer;
        };

        // SAFETY: `handle` trỏ tới `OpaqueFfiBuffer` hợp lệ không có luồng ghi đồng thời.
        let bytes = unsafe { (*handle).inner.as_slice() };
        for &byte in bytes {
            if !callback(byte, userdata) {
                break;
            }
        }
        FfiStatus::Ok
    })
}

/// Hàm C ABI giải phóng `OpaqueFfiBuffer` được tạo bởi `ch39_buf_new`.
///
/// # Safety
/// `handle` phải là con trỏ trả về từ `ch39_buf_new` và chưa từng bị giải phóng trước đó (hoặc là null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ch39_buf_destroy(handle: *mut OpaqueFfiBuffer) -> FfiStatus {
    ffi_guard(|| {
        increment_ffi_audit_count();
        if handle.is_null() {
            return FfiStatus::Ok;
        }
        // SAFETY: `handle` được cấp phát qua `Box::into_raw` trong `ch39_buf_new` và thu hồi đúng 1 lần.
        let boxed = unsafe { Box::from_raw(handle) };
        drop(boxed);
        OPAQUE_ALLOC_COUNTER.fetch_sub(1, Ordering::SeqCst);
        FfiStatus::Ok
    })
}

/// Vỏ bọc RAII phía Rust quản lý tự động con trỏ đục `OpaqueFfiBuffer` chuẩn C ABI.
pub struct FfiOwnedHandle {
    raw: NonNull<OpaqueFfiBuffer>,
}

impl FfiOwnedHandle {
    /// Tạo mới một handle qua `ch39_buf_new` và đóng gói bằng `NonNull`.
    pub fn new(capacity: usize) -> Result<Self, FfiStatus> {
        let mut raw_ptr: *mut OpaqueFfiBuffer = std::ptr::null_mut();
        // SAFETY: `&raw mut raw_ptr` trỏ tới biến cục bộ hợp lệ trên Stack.
        let status = unsafe { ch39_buf_new(capacity, &raw mut raw_ptr) };
        if !status.is_ok() {
            return Err(status);
        }
        let raw = NonNull::new(raw_ptr).ok_or(FfiStatus::NullPointer)?;
        Ok(Self { raw })
    }

    /// Ghi dữ liệu qua ranh giới C ABI `ch39_buf_write`.
    pub fn write_at(&mut self, offset: usize, data: &[u8]) -> Result<(), FfiStatus> {
        // SAFETY: `self.raw` còn sống và thuộc sở hữu độc quyền của `&mut self`; `data` hợp lệ dài `data.len()`.
        let status =
            unsafe { ch39_buf_write(self.raw.as_ptr(), data.as_ptr(), data.len(), offset) };
        if status.is_ok() { Ok(()) } else { Err(status) }
    }

    /// Đọc dữ liệu qua ranh giới C ABI `ch39_buf_read`.
    pub fn read_into(&self, offset: usize, dst: &mut [u8]) -> Result<(), FfiStatus> {
        // SAFETY: `self.raw` hợp lệ và `dst` thuộc sở hữu độc quyền của nơi gọi.
        let status =
            unsafe { ch39_buf_read(self.raw.as_ptr(), offset, dst.as_mut_ptr(), dst.len()) };
        if status.is_ok() { Ok(()) } else { Err(status) }
    }

    /// Truy vấn dung lượng qua `ch39_buf_len`.
    pub fn len(&self) -> Result<usize, FfiStatus> {
        let mut out_len = 0usize;
        // SAFETY: `self.raw` hợp lệ và `&raw mut out_len` trỏ tới biến cục bộ trên Stack.
        let status = unsafe { ch39_buf_len(self.raw.as_ptr(), &raw mut out_len) };
        if status.is_ok() {
            Ok(out_len)
        } else {
            Err(status)
        }
    }

    /// Kiểm tra rỗng (theo dung lượng).
    pub fn is_empty(&self) -> bool {
        self.len().map(|n| n == 0).unwrap_or(true)
    }

    /// Trả về con trỏ thô bất biến để truyền vào các hàm quan sát C ABI (`ch39_buf_visit`).
    pub const fn as_raw(&self) -> *const OpaqueFfiBuffer {
        self.raw.as_ptr()
    }
}

impl Drop for FfiOwnedHandle {
    fn drop(&mut self) {
        // SAFETY: `self.raw` luôn là handle còn sống duy nhất của `FfiOwnedHandle`.
        let _ = unsafe { ch39_buf_destroy(self.raw.as_ptr()) };
    }
}

// ============================================================================
// TẦNG 4: MÔ HÌNH KIỂM CHỨNG QUYỀN MƯỢN KIỂU STACKED BORROWS (`BorrowStackVerifier`)
// ============================================================================

/// Nhãn định danh duy nhất cho mỗi tham chiếu hoặc con trỏ thô phái sinh.
pub type PtrTag = u64;

/// Quyền truy cập trên ngăn xếp mượn (mô hình Stacked Borrows rút gọn kiểu Miri).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowPermission {
    /// Quyền độc quyền `&mut T`: đọc & ghi, nhưng bất kỳ thao tác ghi nào sẽ thu hồi các mượn con phía trên.
    Unique,
    /// Quyền chia sẻ chỉ đọc `&T`: đọc được, cấm ghi hoàn toàn; nhiều bản sao có thể cùng sống.
    SharedReadOnly,
    /// Quyền con trỏ thô `*mut T`: đọc & ghi được, các con trỏ thô cùng tầng có thể tồn tại song song.
    SharedReadWrite,
}

/// Một mục trên ngăn xếp mượn của một ô nhớ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorrowItem {
    pub tag: PtrTag,
    pub perm: BorrowPermission,
}

/// Bộ mô phỏng kiểm chứng Stacked Borrows nhằm minh họa khi nào Miri phát hiện UB trên con trỏ.
#[derive(Debug, Clone)]
pub struct BorrowStackVerifier {
    stack: Vec<BorrowItem>,
    next_tag: PtrTag,
}

impl BorrowStackVerifier {
    /// Khởi tạo vùng nhớ mới với chủ sở hữu gốc mang quyền `Unique` (trả về `(verifier, root_tag)`).
    pub fn new_owned() -> (Self, PtrTag) {
        let root_tag = 1;
        let verifier = Self {
            stack: vec![BorrowItem {
                tag: root_tag,
                perm: BorrowPermission::Unique,
            }],
            next_tag: 2,
        };
        (verifier, root_tag)
    }

    fn find_tag(&self, tag: PtrTag) -> Result<usize, SafetyError> {
        self.stack
            .iter()
            .position(|item| item.tag == tag)
            .ok_or_else(|| SafetyError::AliasViolation {
                detail: format!(
                    "thẻ con trỏ #{tag} đã bị vô hiệu hóa hoặc không tồn tại trên borrow stack"
                ),
            })
    }

    fn truncate_above_first_unique(&mut self, parent_idx: usize) {
        if let Some(rel_unique) = self.stack[parent_idx + 1..]
            .iter()
            .position(|item| item.perm == BorrowPermission::Unique)
        {
            self.stack.truncate(parent_idx + 1 + rel_unique);
        }
    }

    /// Tạo tái mượn độc quyền (`&mut`) từ thẻ `parent`.
    pub fn derive_unique(&mut self, parent: PtrTag) -> Result<PtrTag, SafetyError> {
        let idx = self.find_tag(parent)?;
        if self.stack[idx].perm == BorrowPermission::SharedReadOnly {
            return Err(SafetyError::AliasViolation {
                detail: format!("không thể tạo tham chiếu `&mut` từ thẻ chỉ đọc #{parent}"),
            });
        }
        self.stack.truncate(idx + 1);
        let tag = self.next_tag;
        self.next_tag += 1;
        self.stack.push(BorrowItem {
            tag,
            perm: BorrowPermission::Unique,
        });
        Ok(tag)
    }

    /// Tạo mượn chia sẻ chỉ đọc (`&`) từ thẻ `parent`.
    pub fn derive_shared(&mut self, parent: PtrTag) -> Result<PtrTag, SafetyError> {
        let idx = self.find_tag(parent)?;
        self.truncate_above_first_unique(idx);
        let tag = self.next_tag;
        self.next_tag += 1;
        self.stack.push(BorrowItem {
            tag,
            perm: BorrowPermission::SharedReadOnly,
        });
        Ok(tag)
    }

    /// Tạo con trỏ thô khả biến (`*mut`) từ thẻ `parent` (giữ quyền `SharedReadWrite`).
    pub fn derive_raw_mut(&mut self, parent: PtrTag) -> Result<PtrTag, SafetyError> {
        let idx = self.find_tag(parent)?;
        if self.stack[idx].perm == BorrowPermission::SharedReadOnly {
            return Err(SafetyError::AliasViolation {
                detail: format!("không thể tạo `*mut` ghi được từ thẻ chỉ đọc #{parent}"),
            });
        }
        self.truncate_above_first_unique(idx);
        let tag = self.next_tag;
        self.next_tag += 1;
        self.stack.push(BorrowItem {
            tag,
            perm: BorrowPermission::SharedReadWrite,
        });
        Ok(tag)
    }

    /// Kiểm chứng thao tác ĐỌC qua thẻ `tag`: xóa mọi mượn `Unique` nằm phía trên `tag`.
    pub fn access_read(&mut self, tag: PtrTag) -> Result<(), SafetyError> {
        let idx = self.find_tag(tag)?;
        self.truncate_above_first_unique(idx);
        Ok(())
    }

    /// Kiểm chứng thao tác GHI qua thẻ `tag`: từ chối `SharedReadOnly`, xóa các mượn bị vô hiệu phía trên.
    pub fn access_write(&mut self, tag: PtrTag) -> Result<(), SafetyError> {
        let idx = self.find_tag(tag)?;
        match self.stack[idx].perm {
            BorrowPermission::SharedReadOnly => Err(SafetyError::AliasViolation {
                detail: format!("ghi qua thẻ SharedReadOnly #{tag} gây Undefined Behavior"),
            }),
            BorrowPermission::Unique => {
                self.stack.truncate(idx + 1);
                Ok(())
            }
            BorrowPermission::SharedReadWrite => {
                if let Some(rel) = self.stack[idx + 1..].iter().position(|item| {
                    matches!(
                        item.perm,
                        BorrowPermission::Unique | BorrowPermission::SharedReadOnly
                    )
                }) {
                    self.stack.truncate(idx + 1 + rel);
                }
                Ok(())
            }
        }
    }

    /// Ảnh chụp hiện tại của borrow stack (từ đáy lên đỉnh).
    pub fn stack_snapshot(&self) -> &[BorrowItem] {
        &self.stack
    }
}

// ============================================================================
// CHƯƠNG TRÌNH MINH HỌA CHÍNH (`main`)
// ============================================================================

extern "C" fn collect_byte_callback(byte: u8, userdata: *mut c_void) -> bool {
    if userdata.is_null() {
        return false;
    }
    // SAFETY: Caller truyền `&raw mut sum` hợp lệ tới `u64` trên Stack và chạy đồng bộ trong `ch39_buf_visit`.
    unsafe {
        let acc = &mut *userdata.cast::<u64>();
        *acc = acc.wrapping_add(u64::from(byte));
    }
    true
}

fn main() {
    println!("==================================================================");
    println!("   KIỂM CHỨNG AN TOÀN BỘ NHỚ: UNSAFE RUST 2024 & C ABI FFI      ");
    println!("==================================================================");

    // 1. SafeRawBuffer với NonNull + NPO + Resize
    println!("\n[1] SafeRawBuffer (NonNull + Layout + Send/Sync + NPO):");
    let mut buf = SafeRawBuffer::with_aligned_capacity(8, 8).expect("khởi tạo thành công");
    buf.write_slice(0, &[0xDE, 0xAD, 0xBE, 0xEF]).unwrap();
    buf.resize(16).unwrap();
    assert_eq!(buf.read_byte(0), Some(0xDE));
    assert_eq!(buf.read_byte(15), Some(0x00));
    println!(
        "    - Dung lượng: {} B, căn lề: {} B, size_of::<Option<SafeRawBuffer>>() = {} B (NPO)",
        buf.capacity(),
        buf.alignment(),
        size_of::<Option<SafeRawBuffer>>()
    );

    // 2. Bố cục #[repr(C)] và TaggedFfiWord (union)
    println!("\n[2] Kiểm toán bố cục #[repr(C)] & union có nhãn:");
    let padded = inspect_padded_header_layout();
    let compact = inspect_compact_header_layout();
    println!(
        "    - PaddedHeader : {} B (padding {} B, offsets {:?})",
        padded.size,
        padded.padding_bytes,
        padded_header_offsets()
    );
    println!(
        "    - CompactHeader: {} B (padding {} B)",
        compact.size, compact.padding_bytes
    );
    let word = TaggedFfiWord::from_u64(0xCAFE_BABE_2026);
    println!(
        "    - TaggedFfiWord: kind={:?}, value=0x{:X}",
        word.kind(),
        word.as_u64().unwrap()
    );

    // 3. FFI với libc strlen + OpaqueFfiBuffer + callback
    println!("\n[3] Cầu nối FFI chuẩn C (strlen, OpaqueFfiBuffer, callback):");
    let c_greeting = make_c_string("Hello from Rust 2024 FFI!").unwrap();
    let len_c = c_str_len_via_libc(&c_greeting);
    assert_eq!(len_c, 25);
    println!("    - libc strlen đo được: {len_c} bytes");

    let mut handle = FfiOwnedHandle::new(4).expect("tạo handle C ABI");
    handle.write_at(0, &[10, 20, 30, 40]).unwrap();
    let mut checksum: u64 = 0;
    // SAFETY: `handle.as_raw()` hợp lệ và `&raw mut checksum` trỏ tới `u64` cục bộ.
    let visit_status = unsafe {
        ch39_buf_visit(
            handle.as_raw(),
            Some(collect_byte_callback),
            (&raw mut checksum).cast::<c_void>(),
        )
    };
    assert!(visit_status.is_ok());
    assert_eq!(checksum, 100);
    println!("    - Callback FFI cộng tổng 4 byte = {checksum}");

    // 4. Stacked Borrows Verifier
    println!("\n[4] Mô phỏng Stacked Borrows (kiểu Miri):");
    let (mut sb, root) = BorrowStackVerifier::new_owned();
    let shared = sb.derive_shared(root).unwrap();
    sb.access_read(shared).unwrap();
    sb.access_write(root).unwrap();
    let ub_err = sb.access_read(shared).unwrap_err();
    println!("    - Bắt được lỗi UB sau khi ghi vào gốc: {ub_err}");

    println!("\n==================================================================");
    println!("   HOÀN TẤT KIỂM CHỨNG: AN TOÀN TĨNH & UNSAFE ĐÓNG GÓI CHUẨN!   ");
    println!("==================================================================");
}

// ============================================================================
// BỘ KIỂM THỬ ĐƠN VỊ (26 UNIT TESTS TẤT ĐỊNH, NGOẠI TUYẾN)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    extern "C" fn sum_until_zero(byte: u8, userdata: *mut c_void) -> bool {
        if byte == 0 || userdata.is_null() {
            return false;
        }
        // SAFETY: `userdata` trong bài test là con trỏ hợp lệ tới `u64` cục bộ.
        unsafe {
            let sum = &mut *userdata.cast::<u64>();
            *sum += u64::from(byte);
        }
        true
    }

    #[test]
    fn test_01_safe_raw_buffer_zero_init_and_rw() {
        let mut buf = SafeRawBuffer::with_capacity(16).unwrap();
        assert_eq!(buf.capacity(), 16);
        assert_eq!(buf.alignment(), 1);
        assert!(buf.as_slice().iter().all(|&b| b == 0));

        buf.write_byte(0, 0xDE).unwrap();
        buf.write_byte(15, 0xEF).unwrap();
        assert_eq!(buf.read_byte(0), Some(0xDE));
        assert_eq!(buf.read_byte(15), Some(0xEF));
        assert_eq!(buf.read_byte(16), None);
    }

    #[test]
    fn test_02_safe_raw_buffer_rejects_invalid_capacity_and_alignment() {
        assert_eq!(
            SafeRawBuffer::with_capacity(0).err(),
            Some(SafetyError::ZeroCapacity)
        );
        assert_eq!(
            SafeRawBuffer::with_aligned_capacity(16, 3).err(),
            Some(SafetyError::InvalidAlignment { align: 3 })
        );
        assert_eq!(
            SafeRawBuffer::with_aligned_capacity(usize::MAX, 16).err(),
            Some(SafetyError::CapacityOverflow)
        );
    }

    #[test]
    fn test_03_safe_raw_buffer_out_of_bounds_and_slice_ops() {
        let mut buf = SafeRawBuffer::with_capacity(6).unwrap();
        assert_eq!(
            buf.write_byte(6, 1),
            Err(SafetyError::OutOfBounds {
                index: 6,
                capacity: 6
            })
        );
        assert_eq!(
            buf.write_slice(4, &[1, 2, 3]),
            Err(SafetyError::OutOfBounds {
                index: 6,
                capacity: 6
            })
        );
        buf.write_slice(1, b"Rust").unwrap();
        assert_eq!(buf.read_slice(1, 4).unwrap(), b"Rust");
        assert!(buf.read_slice(3, 5).is_err());
    }

    #[test]
    fn test_04_safe_raw_buffer_aligned_and_npo_size() {
        let buf = SafeRawBuffer::with_aligned_capacity(32, 64).unwrap();
        assert_eq!(buf.alignment(), 64);
        assert_eq!(buf.raw_addr() % 64, 0);
        // Nhờ `NonNull<u8>`, `Option<SafeRawBuffer>` tái sử dụng khe trống con trỏ 0x0.
        assert_eq!(
            size_of::<Option<SafeRawBuffer>>(),
            size_of::<SafeRawBuffer>()
        );
    }

    #[test]
    fn test_05_safe_raw_buffer_resize_grow_shrink_and_clear() {
        let mut buf = SafeRawBuffer::with_capacity(4).unwrap();
        buf.write_slice(0, &[10, 20, 30, 40]).unwrap();

        buf.resize(8).unwrap();
        assert_eq!(buf.capacity(), 8);
        assert_eq!(buf.as_slice(), &[10, 20, 30, 40, 0, 0, 0, 0]);

        buf.resize(2).unwrap();
        assert_eq!(buf.as_slice(), &[10, 20]);

        assert_eq!(buf.resize(0), Err(SafetyError::ZeroCapacity));
        buf.clear();
        assert_eq!(buf.as_slice(), &[0, 0]);
    }

    #[test]
    fn test_06_split_at_mut_disjoint_slices() {
        let mut buf = SafeRawBuffer::with_capacity(6).unwrap();
        buf.write_slice(0, &[1, 2, 3, 4, 5, 6]).unwrap();

        let (left, right) = buf.split_at_mut_checked(2).unwrap();
        left[0] = 99;
        right[3] = 88;
        assert_eq!(buf.as_slice(), &[99, 2, 3, 4, 5, 88]);

        assert!(buf.split_at_mut_checked(7).is_err());
    }

    #[test]
    fn test_07_safe_raw_buffer_send_and_sync_across_threads() {
        let mut buf = SafeRawBuffer::with_capacity(4).unwrap();
        buf.write_slice(0, b"SYNC").unwrap();

        // Chuyển sở hữu qua luồng khác (`Send`) và kiểm chứng kết quả.
        let moved_buf = thread::spawn(move || {
            assert_eq!(buf.as_slice(), b"SYNC");
            buf
        })
        .join()
        .unwrap();

        // Chia sẻ tham chiếu bất biến qua `Arc` (`Sync`).
        let shared = Arc::new(moved_buf);
        let cloned = Arc::clone(&shared);
        let sum =
            thread::spawn(move || cloned.as_slice().iter().map(|&b| u32::from(b)).sum::<u32>())
                .join()
                .unwrap();
        assert_eq!(sum, b"SYNC".iter().map(|&b| u32::from(b)).sum::<u32>());
    }

    #[test]
    fn test_08_raw_swap_and_safe_swap_with_drop_strings() {
        let mut a = String::from("alpha");
        let mut b = String::from("beta");
        safe_swap(&mut a, &mut b);
        assert_eq!(a, "beta");
        assert_eq!(b, "alpha");

        // Kiểm chứng tự tráo chính mình không gây double-free hoặc mất dữ liệu.
        let ptr: *mut String = &raw mut a;
        // SAFETY: `ptr` trỏ tới `a` hợp lệ, đã khởi tạo và không bị mượn từ nơi khác.
        unsafe {
            raw_swap(ptr, ptr);
        }
        assert_eq!(a, "beta");
    }

    #[test]
    fn test_09_repr_c_layouts_offsets_and_explicit_packing() {
        assert_eq!(size_of::<NativePoint>(), 8);
        assert_eq!(align_of::<NativePoint>(), 4);

        let padded = inspect_padded_header_layout();
        assert_eq!(padded.size, 12);
        assert_eq!(padded.align, 4);
        assert_eq!(padded.payload_bytes, 7);
        assert_eq!(padded.padding_bytes, 5);
        assert_eq!(padded_header_offsets(), (0, 4, 8));

        let compact = inspect_compact_header_layout();
        assert_eq!(compact.size, 8);
        assert_eq!(compact.align, 4);
        assert_eq!(compact.padding_bytes, 1);

        let hdr = PaddedHeader {
            tag: 0xAA,
            payload_len: 0x1122_3344,
            flags: 0x5566,
        };
        assert_eq!(
            pack_padded_header_le(&hdr),
            [0xAA, 0x44, 0x33, 0x22, 0x11, 0x66, 0x55]
        );
    }

    #[test]
    fn test_10_tagged_ffi_word_union_safety() {
        let w_u = TaggedFfiWord::from_u64(42);
        assert_eq!(w_u.as_u64(), Ok(42));
        assert_eq!(
            w_u.as_i64(),
            Err(SafetyError::TagMismatch {
                expected: WordKind::Signed,
                actual: WordKind::Unsigned
            })
        );

        let w_i = TaggedFfiWord::from_i64(-99);
        assert_eq!(w_i.as_i64(), Ok(-99));

        let w_f = TaggedFfiWord::from_f64(3.25);
        assert_eq!(w_f.as_f64(), Ok(3.25));
        assert_eq!(w_f.raw_bits(), 3.25f64.to_bits());

        let w_b = TaggedFfiWord::from_bytes([1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(w_b.as_bytes(), Ok([1, 2, 3, 4, 5, 6, 7, 8]));
    }

    #[test]
    fn test_11_ffi_status_roundtrip_and_unknown_code() {
        assert_eq!(FfiStatus::from_code(0), Some(FfiStatus::Ok));
        assert_eq!(FfiStatus::from_code(-11), Some(FfiStatus::Panicked));
        assert_eq!(FfiStatus::from_code(-999), None);
        assert!(FfiStatus::Ok.is_ok());
        assert!(!FfiStatus::NullPointer.is_ok());
    }

    #[test]
    fn test_12_c_string_and_libc_strlen() {
        let cs = make_c_string("Kiểm chứng FFI").unwrap();
        assert_eq!(c_str_len_via_libc(&cs), "Kiểm chứng FFI".len());

        let empty = make_c_string("").unwrap();
        assert_eq!(c_str_len_via_libc(&empty), 0);

        assert_eq!(make_c_string("bad\0mid"), Err(SafetyError::InteriorNul));
    }

    #[test]
    fn test_13_read_c_str_bounded_checks_null_truncation_and_utf8() {
        // SAFETY: Truyền null cố ý để kiểm chứng rẽ nhánh lỗi an toàn.
        assert_eq!(
            unsafe { read_c_str_bounded(std::ptr::null(), 16) },
            Err(SafetyError::NullPointer { param: "ptr" })
        );

        let unterminated = b"ABCDEF";
        // SAFETY: `unterminated` có đúng 6 byte đọc hợp lệ.
        assert_eq!(
            unsafe { read_c_str_bounded(unterminated.as_ptr().cast::<c_char>(), 6) },
            Err(SafetyError::MissingNulTerminator { max_bytes: 6 })
        );

        let invalid_utf8 = [0xFFu8, 0xFE, 0x00];
        // SAFETY: `invalid_utf8` có 3 byte hợp lệ kết thúc bằng `\0`.
        assert_eq!(
            unsafe { read_c_str_bounded(invalid_utf8.as_ptr().cast::<c_char>(), 3) },
            Err(SafetyError::InvalidUtf8)
        );

        let valid = b"Rust\0garbage";
        // SAFETY: `valid` đọc được đủ 12 byte và chứa `\0` ở vị trí 4.
        assert_eq!(
            unsafe { read_c_str_bounded(valid.as_ptr().cast::<c_char>(), valid.len()) },
            Ok("Rust")
        );
    }

    #[test]
    fn test_14_synchronized_static_mut_audit_counter() {
        let before = current_ffi_audit_count();
        let handles: Vec<_> = (0..4)
            .map(|_| {
                thread::spawn(|| {
                    for _ in 0..25 {
                        increment_ffi_audit_count();
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        let after = current_ffi_audit_count();
        assert!(after >= before + 100);
    }

    #[test]
    fn test_15_opaque_ffi_handle_lifecycle_and_null_guards() {
        // SAFETY: Kiểm tra truyền null cho `out_handle`.
        assert_eq!(
            unsafe { ch39_buf_new(8, std::ptr::null_mut()) },
            FfiStatus::NullPointer
        );

        let mut handle: *mut OpaqueFfiBuffer = std::ptr::null_mut();
        // SAFETY: `&raw mut handle` trỏ tới biến Stack hợp lệ.
        assert_eq!(unsafe { ch39_buf_new(8, &raw mut handle) }, FfiStatus::Ok);
        assert!(!handle.is_null());

        let mut reported_len = 0usize;
        // SAFETY: `handle` và `&raw mut reported_len` đều hợp lệ.
        assert_eq!(
            unsafe { ch39_buf_len(handle, &raw mut reported_len) },
            FfiStatus::Ok
        );
        assert_eq!(reported_len, 8);

        let payload = b"ABCD";
        // SAFETY: `handle` còn sống, `payload` có 4 byte hợp lệ.
        assert_eq!(
            unsafe { ch39_buf_write(handle, payload.as_ptr(), payload.len(), 2) },
            FfiStatus::Ok
        );

        let mut out = [0u8; 4];
        // SAFETY: `out` có 4 byte tách biệt hoàn toàn với `handle`.
        assert_eq!(
            unsafe { ch39_buf_read(handle, 2, out.as_mut_ptr(), out.len()) },
            FfiStatus::Ok
        );
        assert_eq!(&out, b"ABCD");

        // SAFETY: `handle` được giải phóng đúng một lần; gọi hủy với null cũng an toàn.
        assert_eq!(unsafe { ch39_buf_destroy(handle) }, FfiStatus::Ok);
        assert_eq!(
            unsafe { ch39_buf_destroy(std::ptr::null_mut()) },
            FfiStatus::Ok
        );
    }

    #[test]
    fn test_16_opaque_ffi_rejects_overlap_and_bounds_errors() {
        let mut handle: *mut OpaqueFfiBuffer = std::ptr::null_mut();
        // SAFETY: Tạo handle hợp lệ cho bài kiểm tra.
        assert_eq!(unsafe { ch39_buf_new(8, &raw mut handle) }, FfiStatus::Ok);

        // SAFETY: Cố tình lấy con trỏ trỏ vào bên trong chính `OpaqueFfiBuffer` để test chống bí danh.
        let self_ptr = unsafe { (*handle).inner.as_slice().as_ptr() };
        // SAFETY: `handle` và `self_ptr` hợp lệ về địa chỉ nhưng chồng lấn -> phải trả `OverlapDetected`.
        assert_eq!(
            unsafe { ch39_buf_write(handle, self_ptr, 4, 0) },
            FfiStatus::OverlapDetected
        );

        let too_big = [1u8; 10];
        // SAFETY: Ghi vượt dung lượng 8 -> `OutOfBounds`.
        assert_eq!(
            unsafe { ch39_buf_write(handle, too_big.as_ptr(), too_big.len(), 0) },
            FfiStatus::OutOfBounds
        );

        // SAFETY: Giải phóng handle kết thúc test.
        assert_eq!(unsafe { ch39_buf_destroy(handle) }, FfiStatus::Ok);
    }

    #[test]
    fn test_17_opaque_ffi_callback_and_early_stop() {
        let mut owned = FfiOwnedHandle::new(5).unwrap();
        owned.write_at(0, &[5, 7, 9, 0, 99]).unwrap();

        let mut acc: u64 = 0;
        // SAFETY: Callback `sum_until_zero` dừng khi gặp `0` nên chỉ cộng 5 + 7 + 9 = 21.
        let status = unsafe {
            ch39_buf_visit(
                owned.as_raw(),
                Some(sum_until_zero),
                (&raw mut acc).cast::<c_void>(),
            )
        };
        assert_eq!(status, FfiStatus::Ok);
        assert_eq!(acc, 21);

        // Callback `None` tương ứng truyền `NULL` từ C -> trả `NullPointer`.
        // SAFETY: Truyền `None` có chủ đích để test kiểm tra null.
        assert_eq!(
            unsafe { ch39_buf_visit(owned.as_raw(), None, std::ptr::null_mut()) },
            FfiStatus::NullPointer
        );
    }

    #[test]
    fn test_18_ffi_owned_handle_raii_drop() {
        let mut h = FfiOwnedHandle::new(6).unwrap();
        assert_eq!(h.len(), Ok(6));
        assert!(!h.is_empty());
        assert!(active_opaque_handle_count() >= 1);

        h.write_at(1, b"OK").unwrap();
        let mut read_back = [0u8; 2];
        h.read_into(1, &mut read_back).unwrap();
        assert_eq!(&read_back, b"OK");
    }

    #[test]
    fn test_19_ffi_guard_catches_panic_without_unwinding() {
        let status = ffi_guard(|| -> FfiStatus {
            panic!("mô phỏng panic trong callback/FFI");
        });
        assert_eq!(status, FfiStatus::Panicked);

        let ok_status = ffi_guard(|| FfiStatus::Ok);
        assert_eq!(ok_status, FfiStatus::Ok);
    }

    #[test]
    fn test_20_borrow_verifier_valid_shared_and_unique_reborrows() {
        let (mut sb, root) = BorrowStackVerifier::new_owned();
        let s1 = sb.derive_shared(root).unwrap();
        let s2 = sb.derive_shared(root).unwrap();
        sb.access_read(s1).unwrap();
        sb.access_read(s2).unwrap();
        sb.access_read(root).unwrap();
        assert_eq!(sb.stack_snapshot().len(), 3);

        let u1 = sb.derive_unique(root).unwrap();
        sb.access_write(u1).unwrap();
        // Mượn chia sẻ cũ `s1` đã bị thu hồi sau khi ghi qua `u1`.
        assert!(sb.access_read(s1).is_err());
    }

    #[test]
    fn test_21_borrow_verifier_catches_write_through_shared_and_stale_reborrow() {
        let (mut sb, root) = BorrowStackVerifier::new_owned();
        let shared = sb.derive_shared(root).unwrap();
        assert!(sb.access_write(shared).is_err());
        assert!(sb.derive_unique(shared).is_err());
        assert!(sb.derive_raw_mut(shared).is_err());

        let mut1 = sb.derive_unique(root).unwrap();
        let mut2 = sb.derive_unique(mut1).unwrap();
        sb.access_write(mut1).unwrap();
        assert!(sb.access_read(mut2).is_err());
    }

    #[test]
    fn test_22_borrow_verifier_raw_mut_siblings_vs_unique_invalidation() {
        let (mut sb, root) = BorrowStackVerifier::new_owned();
        let raw_parent = sb.derive_raw_mut(root).unwrap();
        let p1 = sb.derive_raw_mut(raw_parent).unwrap();
        let p2 = sb.derive_raw_mut(raw_parent).unwrap();

        // Hai con trỏ thô cùng tầng `SharedReadWrite` có thể đọc/ghi đan xen hợp lệ.
        sb.access_write(p1).unwrap();
        sb.access_write(p2).unwrap();
        sb.access_read(p1).unwrap();

        // Nếu tạo `&mut` từ `p2` rồi lại ghi thẳng qua `p1` ở dưới, `&mut` bị vô hiệu hóa!
        let mut_on_p2 = sb.derive_unique(p2).unwrap();
        sb.access_write(p1).unwrap();
        assert!(sb.access_read(mut_on_p2).is_err());
        // `p2` vẫn nằm ở tầng SharedReadWrite dưới vị trí bị cắt nên vẫn đọc được,
        // nhưng nếu tạo `&mut` từ `p1`, nó sẽ thu hồi `p2` ở phía trên.
        let _mut_on_p1 = sb.derive_unique(p1).unwrap();
        assert!(sb.access_write(p2).is_err());
    }

    #[test]
    fn test_26_ffi_handle_write_read_slice_boundaries() {
        let mut handle = FfiOwnedHandle::new(8).unwrap();
        handle.write_at(0, b"Rust2024").unwrap();
        let mut part = [0u8; 4];
        handle.read_into(4, &mut part).unwrap();
        assert_eq!(&part, b"2024");
        assert_eq!(handle.read_into(6, &mut part), Err(FfiStatus::OutOfBounds));
    }

    #[test]
    fn test_23_safety_error_display_and_status_mapping() {
        let err = SafetyError::BufferTooSmall {
            required: 16,
            available: 4,
        };
        assert_eq!(err.status(), FfiStatus::OutOfBounds);
        assert!(err.to_string().contains("16"));

        let alias_err = SafetyError::AliasViolation {
            detail: "trùng vùng nhớ".to_string(),
        };
        assert_eq!(alias_err.status(), FfiStatus::OverlapDetected);
    }

    #[test]
    fn test_24_zero_length_ffi_write_and_read_are_safe_noops() {
        let mut handle = FfiOwnedHandle::new(4).unwrap();
        // Ghi/đọc 0 byte ngay cả khi con trỏ rỗng hoặc biên cuối hợp lệ đều không gây UB.
        // SAFETY: `len == 0` nên hàm kiểm tra không giải tham chiếu `null()`.
        assert_eq!(
            unsafe { ch39_buf_write(handle.as_raw().cast_mut(), std::ptr::null(), 0, 4) },
            FfiStatus::Ok
        );
        assert_eq!(handle.write_at(4, &[]), Ok(()));
        assert_eq!(handle.read_into(4, &mut []), Ok(()));
    }

    #[cfg(all(test, unix))]
    #[test]
    fn test_25_unix_posix_getpid_ffi() {
        let pid = current_unix_pid();
        assert!(pid > 0);
    }
}
