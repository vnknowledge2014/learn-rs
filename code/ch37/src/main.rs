#![forbid(unsafe_code)]

//! Chương 37: Bản đồ bộ nhớ & Không gian địa chỉ ảo (Virtual Address Space & Memory Layout).
//!
//! Crate thực hành hai lớp kiến thức song hành trên Rust 2024 thuần `std`:
//! 1. Đo đạc thực nghiệm tiến trình đang chạy (`.text`, `.rodata`, `.data`, `.bss`, `Heap`, `Stack`,
//!    căn lề struct `#[repr(C)]` vs `#[repr(Rust)]`) bằng Strict Provenance (`.addr()`, 0 `unsafe`).
//! 2. Mô phỏng Phần cứng MMU & Kiểm toán Bảo mật Địa chỉ ảo:
//!    - Địa chỉ 48-bit chuẩn tắc (Canonical Virtual Address) và lỗ hổng phi chuẩn tắc.
//!    - Cây bảng trang 4 cấp (`PML4 -> PDPT -> PD -> PT -> Page Offset 4 KiB`).
//!    - Quyền hạn trang (`R/W/X`, `User/Kernel`, `Guard Page`) & chính sách `W ^ X` (DEP/NX).
//!    - Bộ mô phỏng khung ngăn xếp (`RIP`, `RSP`, `RBP`) phát hiện tràn chạm trang bảo vệ.
//!    - Bộ kiểm toán ASLR & bố cục phân vùng tiến trình.

use std::collections::BTreeMap;
use std::fmt;
use std::hint::black_box;
use std::mem::{align_of, size_of};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

/// Kích thước chuẩn của một trang bộ nhớ ảo trên x86-64 / hệ thống 4 KiB.
pub const PAGE_SIZE: u64 = 4096;
/// Số bit dịch tương ứng với 4 KiB (`2^12 = 4096`).
pub const PAGE_SHIFT: u32 = 12;
/// Ngưỡng trên của không gian địa chỉ người dùng chuẩn tắc 48-bit (128 TiB).
pub const USER_CANONICAL_MAX: u64 = 0x0000_7FFF_FFFF_FFFF;
/// Ngưỡng dưới của không gian địa chỉ nhân hệ điều hành chuẩn tắc 48-bit (128 TiB).
pub const KERNEL_CANONICAL_MIN: u64 = 0xFFFF_8000_0000_0000;
/// Căn chỉnh bắt buộc của thanh ghi `RSP` theo System V AMD64 ABI.
pub const DEFAULT_STACK_ALIGN: u64 = 16;

// Các biến tĩnh minh họa phân vùng thực của tiến trình:
// `.data` (có thể ghi, khởi tạo khác 0), `.bss` (có thể ghi, khởi tạo = 0), `.rodata` (chỉ đọc).
static GLOBAL_DATA_VAR: AtomicI32 = AtomicI32::new(2026);
static GLOBAL_BSS_VAR: AtomicU64 = AtomicU64::new(0);
static READ_ONLY_BANNER: &str = "Bản đồ bộ nhớ ảo & An toàn Hệ thống Rust 2024";

/// Phân nửa không gian địa chỉ chuẩn tắc 48-bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AddressHalf {
    User,
    Kernel,
}

/// Bốn thành phần chỉ mục 9-bit và phần bù 12-bit trong bảng trang 4 cấp x86-64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageIndices {
    pub pml4: u16,
    pub pdpt: u16,
    pub pd: u16,
    pub pt: u16,
    pub offset: u16,
}

/// Địa chỉ ảo 64-bit đã được kiểm chứng tính chuẩn tắc (canonical bits 47..64).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VirtualAddress(u64);

impl VirtualAddress {
    /// Kiểm tra bit 47 có được mở rộng dấu đúng tới bit 63 hay không.
    pub const fn new(raw: u64) -> Result<Self, MemoryFault> {
        if raw <= USER_CANONICAL_MAX || raw >= KERNEL_CANONICAL_MIN {
            Ok(Self(raw))
        } else {
            Err(MemoryFault::NonCanonicalAddress { addr: raw })
        }
    }

    /// Tái dựng địa chỉ ảo chuẩn tắc từ bộ chỉ mục 4 cấp và phần bù trang 12-bit.
    pub const fn from_indices(idx: PageIndices) -> Result<Self, MemoryFault> {
        if idx.pml4 >= 512
            || idx.pdpt >= 512
            || idx.pd >= 512
            || idx.pt >= 512
            || idx.offset as u64 >= PAGE_SIZE
        {
            return Err(MemoryFault::InvalidPageIndices);
        }
        let lower48 = ((idx.pml4 as u64) << 39)
            | ((idx.pdpt as u64) << 30)
            | ((idx.pd as u64) << 21)
            | ((idx.pt as u64) << 12)
            | (idx.offset as u64);
        // Nếu bit 47 bằng 1 (pml4 >= 256), mở rộng dấu lên 16 bit cao.
        let canonical = if idx.pml4 >= 256 {
            0xFFFF_0000_0000_0000 | lower48
        } else {
            lower48
        };
        Ok(Self(canonical))
    }

    /// Giá trị số nguyên 64-bit gốc.
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Xác định địa chỉ thuộc nửa Người dùng hay nửa Nhân.
    pub const fn half(self) -> AddressHalf {
        if self.0 <= USER_CANONICAL_MAX {
            AddressHalf::User
        } else {
            AddressHalf::Kernel
        }
    }

    /// Địa chỉ có nằm đúng ranh giới trang 4 KiB hay không.
    pub const fn is_page_aligned(self) -> bool {
        (self.0 & (PAGE_SIZE - 1)) == 0
    }

    /// Trả về địa chỉ đầu trang chứa `self`.
    pub const fn page_base(self) -> Self {
        Self(self.0 & !(PAGE_SIZE - 1))
    }

    /// Tách 5 thành phần bảng trang `9 + 9 + 9 + 9 + 12` bit.
    pub const fn indices(self) -> PageIndices {
        PageIndices {
            pml4: ((self.0 >> 39) & 0x1FF) as u16,
            pdpt: ((self.0 >> 30) & 0x1FF) as u16,
            pd: ((self.0 >> 21) & 0x1FF) as u16,
            pt: ((self.0 >> 12) & 0x1FF) as u16,
            offset: (self.0 & 0xFFF) as u16,
        }
    }
}

impl fmt::Display for VirtualAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:016x}", self.0)
    }
}

/// Địa chỉ vật lý trên RAM sau khi MMU hoàn tất phép dịch trang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhysicalAddress(u64);

impl PhysicalAddress {
    pub const fn from_frame_and_offset(frame: u64, offset: u16) -> Self {
        Self((frame << PAGE_SHIFT) | ((offset as u64) & (PAGE_SIZE - 1)))
    }

    pub const fn raw(self) -> u64 {
        self.0
    }

    pub const fn frame(self) -> u64 {
        self.0 >> PAGE_SHIFT
    }

    pub const fn offset(self) -> u16 {
        (self.0 & (PAGE_SIZE - 1)) as u16
    }
}

impl fmt::Display for PhysicalAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:012x}", self.0)
    }
}

/// Cờ quyền hạn phần cứng của một trang trong bảng trang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageFlags {
    pub present: bool,
    pub read: bool,
    pub write: bool,
    pub execute: bool,
    pub user_accessible: bool,
    pub guard: bool,
}

impl PageFlags {
    pub const fn text_rx() -> Self {
        Self {
            present: true,
            read: true,
            write: false,
            execute: true,
            user_accessible: true,
            guard: false,
        }
    }

    pub const fn rodata_r() -> Self {
        Self {
            present: true,
            read: true,
            write: false,
            execute: false,
            user_accessible: true,
            guard: false,
        }
    }

    pub const fn data_rw() -> Self {
        Self {
            present: true,
            read: true,
            write: true,
            execute: false,
            user_accessible: true,
            guard: false,
        }
    }

    pub const fn kernel_rx() -> Self {
        Self {
            present: true,
            read: true,
            write: false,
            execute: true,
            user_accessible: false,
            guard: false,
        }
    }

    pub const fn kernel_rw() -> Self {
        Self {
            present: true,
            read: true,
            write: true,
            execute: false,
            user_accessible: false,
            guard: false,
        }
    }

    pub const fn guard_page() -> Self {
        Self {
            present: false,
            read: false,
            write: false,
            execute: false,
            user_accessible: false,
            guard: true,
        }
    }

    pub const fn insecure_rwx() -> Self {
        Self {
            present: true,
            read: true,
            write: true,
            execute: true,
            user_accessible: true,
            guard: false,
        }
    }

    /// Kiểm tra vi phạm chính sách `W ^ X` (trang vừa cho ghi vừa cho thực thi).
    pub const fn is_wx_violation(self) -> bool {
        self.write && self.execute
    }

    /// Chuỗi quyền hạn chuẩn 3 ký tự kiểu `R-X` / `RW-` / `---`.
    pub fn rwx_notation(self) -> String {
        let r = if self.read { 'R' } else { '-' };
        let w = if self.write { 'W' } else { '-' };
        let x = if self.execute { 'X' } else { '-' };
        format!("{r}{w}{x}")
    }
}

/// Loại thao tác CPU phát sinh tới bộ nhớ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryAccess {
    Read,
    Write,
    Execute,
}

/// Mức đặc quyền CPU tại thời điểm truy cập bộ nhớ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivilegeRing {
    Ring0Kernel,
    Ring3User,
}

/// Tập lỗi phần cứng/kiến trúc khi thao tác không gian địa chỉ ảo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryFault {
    NonCanonicalAddress {
        addr: u64,
    },
    InvalidPageIndices,
    PageNotPresent {
        addr: u64,
        access: MemoryAccess,
    },
    GuardPageTriggered {
        addr: u64,
        access: MemoryAccess,
    },
    PrivilegeViolation {
        addr: u64,
        ring: PrivilegeRing,
    },
    WriteProtectionViolation {
        addr: u64,
    },
    NxViolation {
        addr: u64,
    },
    UnalignedAddress {
        addr: u64,
    },
    InvalidRange {
        start: u64,
        end: u64,
    },
    OverlappingRegion {
        existing: &'static str,
        candidate: &'static str,
    },
    WxPolicyViolation {
        region: &'static str,
    },
    EmptyStackFrame,
}

impl fmt::Display for MemoryFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonCanonicalAddress { addr } => {
                write!(f, "địa chỉ phi chuẩn tắc 0x{addr:016x} gây ngoại lệ #GP")
            }
            Self::InvalidPageIndices => {
                write!(f, "chỉ mục bảng trang hoặc phần bù vượt ngưỡng 9/12 bit")
            }
            Self::PageNotPresent { addr, access } => {
                write!(f, "lỗi trang (Page Fault) tại 0x{addr:016x} khi {access:?}")
            }
            Self::GuardPageTriggered { addr, access } => {
                write!(
                    f,
                    "chạm trang bảo vệ (Guard Page) tại 0x{addr:016x} khi {access:?}"
                )
            }
            Self::PrivilegeViolation { addr, ring } => {
                write!(f, "vi phạm đặc quyền {ring:?} khi truy cập 0x{addr:016x}")
            }
            Self::WriteProtectionViolation { addr } => {
                write!(f, "cố ghi vào trang chỉ đọc/mã lệnh tại 0x{addr:016x}")
            }
            Self::NxViolation { addr } => {
                write!(
                    f,
                    "vi phạm DEP/NX: cố thực thi vùng dữ liệu tại 0x{addr:016x}"
                )
            }
            Self::UnalignedAddress { addr } => {
                write!(f, "địa chỉ 0x{addr:016x} không căn lề trang 4 KiB")
            }
            Self::InvalidRange { start, end } => {
                write!(
                    f,
                    "khoảng phân vùng không hợp lệ [0x{start:016x}..0x{end:016x})"
                )
            }
            Self::OverlappingRegion {
                existing,
                candidate,
            } => {
                write!(f, "phân vùng '{candidate}' chồng lấn lên '{existing}'")
            }
            Self::WxPolicyViolation { region } => {
                write!(
                    f,
                    "phân vùng '{region}' vi phạm chính sách W^X (cấp cả Write lẫn Execute)"
                )
            }
            Self::EmptyStackFrame => {
                write!(f, "ngăn xếp rỗng, không thể pop thêm khung")
            }
        }
    }
}

impl std::error::Error for MemoryFault {}

/// Mục ghi trong bảng trang cấp cuối (PT entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageTableEntry {
    pub frame: u64,
    pub flags: PageFlags,
}

/// Kết quả dịch địa chỉ ảo thành công của MMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslationOutcome {
    pub physical: PhysicalAddress,
    pub indices: PageIndices,
    pub flags: PageFlags,
    pub levels_walked: u8,
}

type PtTable = BTreeMap<u16, PageTableEntry>;
type PdTable = BTreeMap<u16, PtTable>;
type PdptTable = BTreeMap<u16, PdTable>;
type Pml4Table = BTreeMap<u16, PdptTable>;

/// Bộ mô phỏng MMU với cây bảng trang 4 cấp thưa (`PML4 -> PDPT -> PD -> PT`).
#[derive(Debug, Clone, Default)]
pub struct MmuSimulator {
    pml4: Pml4Table,
    enforce_wx: bool,
}

impl MmuSimulator {
    /// Khởi tạo bảng trang rỗng; `enforce_wx = true` từ chối ánh xạ trang mang cả W và X.
    pub fn new(enforce_wx: bool) -> Self {
        Self {
            pml4: BTreeMap::new(),
            enforce_wx,
        }
    }

    /// Ánh xạ một trang ảo 4 KiB tới khung vật lý `frame` với bộ cờ `flags`.
    pub fn map_page(
        &mut self,
        vpage: VirtualAddress,
        frame: u64,
        flags: PageFlags,
    ) -> Result<(), MemoryFault> {
        if !vpage.is_page_aligned() {
            return Err(MemoryFault::UnalignedAddress { addr: vpage.raw() });
        }
        if self.enforce_wx && flags.is_wx_violation() {
            return Err(MemoryFault::WxPolicyViolation { region: "page" });
        }
        let idx = vpage.indices();
        let pdpt = self.pml4.entry(idx.pml4).or_default();
        let pd = pdpt.entry(idx.pdpt).or_default();
        let pt = pd.entry(idx.pd).or_default();
        pt.insert(idx.pt, PageTableEntry { frame, flags });
        Ok(())
    }

    /// Ánh xạ toàn bộ các trang của một `MemoryRegion` liên tiếp từ `start_frame`.
    pub fn map_region(
        &mut self,
        region: &MemoryRegion,
        start_frame: u64,
    ) -> Result<usize, MemoryFault> {
        if self.enforce_wx && region.flags.is_wx_violation() {
            return Err(MemoryFault::WxPolicyViolation {
                region: region.name,
            });
        }
        let pages = region.page_count();
        for i in 0..pages {
            let vaddr = VirtualAddress::new(region.start.raw() + i * PAGE_SIZE)?;
            self.map_page(vaddr, start_frame + i, region.flags)?;
        }
        Ok(pages as usize)
    }

    /// Thực hiện phép duyệt 4 cấp bảng trang kèm kiểm tra đặc quyền và quyền truy cập `R/W/X`.
    pub fn translate(
        &self,
        vaddr: VirtualAddress,
        access: MemoryAccess,
        ring: PrivilegeRing,
    ) -> Result<TranslationOutcome, MemoryFault> {
        let idx = vaddr.indices();
        let entry = self
            .pml4
            .get(&idx.pml4)
            .and_then(|pdpt| pdpt.get(&idx.pdpt))
            .and_then(|pd| pd.get(&idx.pd))
            .and_then(|pt| pt.get(&idx.pt))
            .ok_or(MemoryFault::PageNotPresent {
                addr: vaddr.raw(),
                access,
            })?;

        if entry.flags.guard {
            return Err(MemoryFault::GuardPageTriggered {
                addr: vaddr.raw(),
                access,
            });
        }
        if !entry.flags.present {
            return Err(MemoryFault::PageNotPresent {
                addr: vaddr.raw(),
                access,
            });
        }
        if ring == PrivilegeRing::Ring3User && !entry.flags.user_accessible {
            return Err(MemoryFault::PrivilegeViolation {
                addr: vaddr.raw(),
                ring,
            });
        }

        match access {
            MemoryAccess::Read => {
                if !entry.flags.read {
                    return Err(MemoryFault::PageNotPresent {
                        addr: vaddr.raw(),
                        access,
                    });
                }
            }
            MemoryAccess::Write => {
                if !entry.flags.write {
                    return Err(MemoryFault::WriteProtectionViolation { addr: vaddr.raw() });
                }
            }
            MemoryAccess::Execute => {
                if !entry.flags.execute {
                    return Err(MemoryFault::NxViolation { addr: vaddr.raw() });
                }
            }
        }

        Ok(TranslationOutcome {
            physical: PhysicalAddress::from_frame_and_offset(entry.frame, idx.offset),
            indices: idx,
            flags: entry.flags,
            levels_walked: 4,
        })
    }

    /// Tổng số trang ảo 4 KiB đã được ánh xạ.
    pub fn mapped_page_count(&self) -> usize {
        self.pml4
            .values()
            .flat_map(|pdpt| pdpt.values())
            .flat_map(|pd| pd.values())
            .map(BTreeMap::len)
            .sum()
    }

    /// Tổng số bảng 4 KiB thực tế đã cấp phát ở cả 4 cấp (tính luôn 1 bảng gốc PML4).
    pub fn allocated_table_count(&self) -> usize {
        let pdpt_count = self.pml4.len();
        let pd_count: usize = self.pml4.values().map(BTreeMap::len).sum();
        let pt_count: usize = self
            .pml4
            .values()
            .flat_map(|pdpt| pdpt.values())
            .map(BTreeMap::len)
            .sum();
        1 + pdpt_count + pd_count + pt_count
    }
}

/// Phân loại phân vùng chuẩn trong không gian địa chỉ ảo tiến trình.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentKind {
    Text,
    Rodata,
    Data,
    Bss,
    Heap,
    Mmap,
    StackGuard,
    Stack,
    Kernel,
}

/// Một phân vùng liên tiếp theo trang 4 KiB trong bản đồ bộ nhớ tiến trình.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryRegion {
    pub name: &'static str,
    pub kind: SegmentKind,
    pub start: VirtualAddress,
    pub end_exclusive: u64,
    pub flags: PageFlags,
}

impl MemoryRegion {
    /// Khởi tạo phân vùng với kiểm tra căn chỉnh 4 KiB, biên hợp lệ và cùng nửa canonical.
    pub fn new(
        name: &'static str,
        kind: SegmentKind,
        start: VirtualAddress,
        end_exclusive: u64,
        flags: PageFlags,
    ) -> Result<Self, MemoryFault> {
        if !start.is_page_aligned() {
            return Err(MemoryFault::UnalignedAddress { addr: start.raw() });
        }
        if end_exclusive <= start.raw() || (end_exclusive & (PAGE_SIZE - 1)) != 0 {
            return Err(MemoryFault::InvalidRange {
                start: start.raw(),
                end: end_exclusive,
            });
        }
        let last_byte = VirtualAddress::new(end_exclusive - 1)?;
        if last_byte.half() != start.half() {
            return Err(MemoryFault::InvalidRange {
                start: start.raw(),
                end: end_exclusive,
            });
        }
        Ok(Self {
            name,
            kind,
            start,
            end_exclusive,
            flags,
        })
    }

    pub const fn page_count(&self) -> u64 {
        (self.end_exclusive - self.start.raw()) / PAGE_SIZE
    }

    pub const fn size_bytes(&self) -> u64 {
        self.end_exclusive - self.start.raw()
    }

    pub const fn contains(&self, addr: VirtualAddress) -> bool {
        addr.raw() >= self.start.raw() && addr.raw() < self.end_exclusive
    }
}

/// Bộ tạo giả ngẫu nhiên SplitMix64 tất định cho mô phỏng trượt ASLR ngoại tuyến.
const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Bản đồ không gian địa chỉ ảo đầy đủ của một tiến trình 64-bit, đảm bảo bất biến không chồng lấn.
#[derive(Debug, Clone)]
pub struct AddressSpaceMap {
    regions: Vec<MemoryRegion>,
    aslr_seed: u64,
}

impl AddressSpaceMap {
    pub fn empty(aslr_seed: u64) -> Self {
        Self {
            regions: Vec::new(),
            aslr_seed,
        }
    }

    /// Chèn phân vùng mới và bảo toàn thứ tự tăng dần không chồng lấn.
    pub fn add_region(&mut self, region: MemoryRegion) -> Result<(), MemoryFault> {
        for existing in &self.regions {
            let overlaps = region.start.raw() < existing.end_exclusive
                && existing.start.raw() < region.end_exclusive;
            if overlaps {
                return Err(MemoryFault::OverlappingRegion {
                    existing: existing.name,
                    candidate: region.name,
                });
            }
        }
        self.regions.push(region);
        self.regions.sort_by_key(|r| r.start);
        Ok(())
    }

    /// Tạo bản đồ tiến trình 64-bit gia cố đầy đủ (`.text`, `.rodata`, `.data`, `.bss`, `Heap`, `mmap`,
    /// `Guard Page`, `Stack`, `Kernel`) với độ trượt ASLR tất định theo `aslr_seed`.
    pub fn new_canonical_layout(aslr_seed: u64, stack_pages: usize) -> Result<Self, MemoryFault> {
        let pages = stack_pages.max(1) as u64;
        let (pie_slide, heap_slide, mmap_slide, stack_slide) = if aslr_seed == 0 {
            (0, 0, 0, 0)
        } else {
            let s1 = splitmix64(aslr_seed);
            let s2 = splitmix64(s1);
            let s3 = splitmix64(s2);
            let s4 = splitmix64(s3);
            (
                (s1 & 0x0FFF) * PAGE_SIZE,
                ((s2 & 0x0FFF) + 8) * PAGE_SIZE,
                (s3 & 0xFFFF) * PAGE_SIZE,
                (s4 & 0x0FFF) * PAGE_SIZE,
            )
        };

        let mut map = Self::empty(aslr_seed);
        let text_start = 0x0000_5555_5554_0000 + pie_slide;
        let rodata_start = text_start + 4 * PAGE_SIZE;
        let data_start = rodata_start + 2 * PAGE_SIZE;
        let bss_start = data_start + 2 * PAGE_SIZE;
        let heap_start = bss_start + 2 * PAGE_SIZE + heap_slide;
        let mmap_start = 0x0000_7F00_0000_0000 + mmap_slide;
        let stack_guard_start = 0x0000_7FFF_F000_0000 - stack_slide;
        let stack_start = stack_guard_start + PAGE_SIZE;
        let kernel_start = 0xFFFF_8800_0000_0000;

        let specs = [
            (
                ".text",
                SegmentKind::Text,
                text_start,
                4,
                PageFlags::text_rx(),
            ),
            (
                ".rodata",
                SegmentKind::Rodata,
                rodata_start,
                2,
                PageFlags::rodata_r(),
            ),
            (
                ".data",
                SegmentKind::Data,
                data_start,
                2,
                PageFlags::data_rw(),
            ),
            (".bss", SegmentKind::Bss, bss_start, 2, PageFlags::data_rw()),
            (
                "heap",
                SegmentKind::Heap,
                heap_start,
                8,
                PageFlags::data_rw(),
            ),
            (
                "mmap:libc",
                SegmentKind::Mmap,
                mmap_start,
                6,
                PageFlags::text_rx(),
            ),
            (
                "stack_guard",
                SegmentKind::StackGuard,
                stack_guard_start,
                1,
                PageFlags::guard_page(),
            ),
            (
                "stack",
                SegmentKind::Stack,
                stack_start,
                pages,
                PageFlags::data_rw(),
            ),
            (
                "kernel:text",
                SegmentKind::Kernel,
                kernel_start,
                8,
                PageFlags::kernel_rx(),
            ),
        ];

        for (name, kind, start, n_pages, flags) in specs {
            let vstart = VirtualAddress::new(start)?;
            let region = MemoryRegion::new(name, kind, vstart, start + n_pages * PAGE_SIZE, flags)?;
            map.add_region(region)?;
        }

        Ok(map)
    }

    pub fn regions(&self) -> &[MemoryRegion] {
        &self.regions
    }

    pub fn aslr_seed(&self) -> u64 {
        self.aslr_seed
    }

    pub fn find_region(&self, addr: VirtualAddress) -> Option<&MemoryRegion> {
        self.regions.iter().find(|r| r.contains(addr))
    }

    pub fn find_by_kind(&self, kind: SegmentKind) -> Option<&MemoryRegion> {
        self.regions.iter().find(|r| r.kind == kind)
    }

    /// Nạp toàn bộ phân vùng của bản đồ vào `MmuSimulator`.
    pub fn into_mmu(&self, enforce_wx: bool) -> Result<MmuSimulator, MemoryFault> {
        let mut mmu = MmuSimulator::new(enforce_wx);
        let mut next_frame = 0x100u64;
        for region in &self.regions {
            let count = mmu.map_region(region, next_frame)?;
            next_frame += count as u64;
        }
        Ok(mmu)
    }
}

/// Mức độ nghiêm trọng của phát hiện kiểm toán bảo mật bộ nhớ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Critical,
    High,
    Medium,
}

/// Một phát hiện đơn lẻ trong báo cáo kiểm toán không gian địa chỉ ảo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub rule: &'static str,
    pub detail: String,
}

/// Kết quả kiểm toán toàn diện bản đồ bộ nhớ ảo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityAuditReport {
    pub findings: Vec<AuditFinding>,
    pub wx_violations: usize,
    pub has_guard_page: bool,
    pub rodata_protected: bool,
}

impl SecurityAuditReport {
    pub fn is_hardened(&self) -> bool {
        self.findings.is_empty()
    }
}

/// Kiểm toán các lớp bảo vệ phần cứng (`W^X`, `.text` chỉ đọc, `.rodata`, `NX`, `Guard Page`, `Ring 0`, `ASLR`).
pub fn audit_address_space(map: &AddressSpaceMap) -> SecurityAuditReport {
    let mut findings = Vec::new();
    let mut wx_violations = 0usize;

    for r in map.regions() {
        if r.flags.is_wx_violation() {
            wx_violations += 1;
            findings.push(AuditFinding {
                severity: AuditSeverity::Critical,
                rule: "WX_POLICY",
                detail: format!(
                    "phân vùng '{}' có cả quyền Write và Execute ({})",
                    r.name,
                    r.flags.rwx_notation()
                ),
            });
        }
        match r.kind {
            SegmentKind::Text if r.flags.write => {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Critical,
                    rule: "TEXT_WRITABLE",
                    detail: format!("phân vùng mã máy '{}' cho phép ghi đè", r.name),
                });
            }
            SegmentKind::Rodata if r.flags.write || r.flags.execute => {
                findings.push(AuditFinding {
                    severity: AuditSeverity::High,
                    rule: "RODATA_UNPROTECTED",
                    detail: format!("phân vùng '{}' không giữ quyền R-- thuần", r.name),
                });
            }
            SegmentKind::Data | SegmentKind::Bss | SegmentKind::Heap | SegmentKind::Stack
                if r.flags.execute =>
            {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Critical,
                    rule: "EXECUTABLE_DATA_OR_STACK",
                    detail: format!(
                        "phân vùng dữ liệu '{}' cho phép thực thi (thiếu DEP/NX)",
                        r.name
                    ),
                });
            }
            SegmentKind::Kernel if r.flags.user_accessible => {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Critical,
                    rule: "KERNEL_USER_ACCESSIBLE",
                    detail: format!(
                        "phân vùng nhân '{}' mở cờ user_accessible cho Ring 3",
                        r.name
                    ),
                });
            }
            _ => {}
        }
    }

    let rodata_protected = map
        .find_by_kind(SegmentKind::Rodata)
        .is_some_and(|r| r.flags.read && !r.flags.write && !r.flags.execute);

    let has_guard_page = match (
        map.find_by_kind(SegmentKind::StackGuard),
        map.find_by_kind(SegmentKind::Stack),
    ) {
        (Some(g), Some(s)) => {
            g.end_exclusive == s.start.raw()
                && g.flags.guard
                && !g.flags.read
                && !g.flags.write
                && !g.flags.execute
        }
        _ => false,
    };

    if !has_guard_page {
        findings.push(AuditFinding {
            severity: AuditSeverity::High,
            rule: "MISSING_STACK_GUARD",
            detail: String::from("thiếu trang bảo vệ vô quyền ngay dưới đáy Stack"),
        });
    }

    if map.aslr_seed() == 0 {
        findings.push(AuditFinding {
            severity: AuditSeverity::Medium,
            rule: "STATIC_ASLR_SEED",
            detail: String::from("ASLR tắt (aslr_seed == 0), địa chỉ nền cố định dễ bị ROP"),
        });
    }

    SecurityAuditReport {
        findings,
        wx_violations,
        has_guard_page,
        rodata_protected,
    }
}

/// Bản ghi một khung ngăn xếp với các giá trị thanh ghi `RIP`, `RBP`, `RSP`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFrameRecord {
    pub function_name: &'static str,
    pub return_rip: VirtualAddress,
    pub saved_rbp: u64,
    pub frame_base_rbp: u64,
    pub frame_top_rsp: u64,
    pub frame_bytes: u64,
}

/// Mô phỏng thanh ghi `RIP`/`RSP`/`RBP` khi ngăn xếp phát triển đi xuống và chạm Guard Page.
#[derive(Debug, Clone)]
pub struct StackFrameSimulator {
    stack_top: u64,
    stack_limit: u64,
    guard_page_addr: VirtualAddress,
    rsp: u64,
    rbp: u64,
    rip: VirtualAddress,
    frames: Vec<StackFrameRecord>,
}

const fn align_up(value: u64, align: u64) -> u64 {
    let rem = value % align;
    if rem == 0 {
        value
    } else {
        value + (align - rem)
    }
}

impl StackFrameSimulator {
    /// Gắn bộ mô phỏng vào vùng `Stack` và `StackGuard` trong `AddressSpaceMap`.
    pub fn new(
        stack_region: &MemoryRegion,
        guard_region: &MemoryRegion,
        entry_rip: VirtualAddress,
    ) -> Result<Self, MemoryFault> {
        if guard_region.end_exclusive != stack_region.start.raw() {
            return Err(MemoryFault::InvalidRange {
                start: guard_region.start.raw(),
                end: stack_region.end_exclusive,
            });
        }
        let top = stack_region.end_exclusive;
        Ok(Self {
            stack_top: top,
            stack_limit: stack_region.start.raw(),
            guard_page_addr: guard_region.start,
            rsp: top,
            rbp: top,
            rip: entry_rip,
            frames: Vec::new(),
        })
    }

    /// Đẩy một khung hàm mới xuống địa chỉ thấp hơn (căn chỉnh 16 byte theo System V ABI).
    pub fn push_frame(
        &mut self,
        function_name: &'static str,
        callee_rip: VirtualAddress,
        raw_locals_bytes: u64,
    ) -> Result<&StackFrameRecord, MemoryFault> {
        // 8 byte Saved RIP + 8 byte Saved RBP + phần biến cục bộ làm tròn lên bội 16 byte.
        let frame_bytes = 16 + align_up(raw_locals_bytes, DEFAULT_STACK_ALIGN);
        let new_rsp = self.rsp.saturating_sub(frame_bytes);
        if new_rsp < self.stack_limit {
            return Err(MemoryFault::GuardPageTriggered {
                addr: self.guard_page_addr.raw(),
                access: MemoryAccess::Write,
            });
        }
        let new_rbp = self.rsp - 16;
        let record = StackFrameRecord {
            function_name,
            return_rip: self.rip,
            saved_rbp: self.rbp,
            frame_base_rbp: new_rbp,
            frame_top_rsp: new_rsp,
            frame_bytes,
        };
        self.rsp = new_rsp;
        self.rbp = new_rbp;
        self.rip = callee_rip;
        self.frames.push(record);
        Ok(self.frames.last().expect("vừa push một khung ngăn xếp"))
    }

    /// Khôi phục khung ngăn xếp trên cùng (`leave` + `ret`).
    pub fn pop_frame(&mut self) -> Result<StackFrameRecord, MemoryFault> {
        let rec = self.frames.pop().ok_or(MemoryFault::EmptyStackFrame)?;
        self.rsp = rec.frame_top_rsp + rec.frame_bytes;
        self.rbp = rec.saved_rbp;
        self.rip = rec.return_rip;
        Ok(rec)
    }

    pub const fn current_rsp(&self) -> u64 {
        self.rsp
    }

    pub const fn current_rbp(&self) -> u64 {
        self.rbp
    }

    pub const fn current_rip(&self) -> VirtualAddress {
        self.rip
    }

    pub const fn stack_top(&self) -> u64 {
        self.stack_top
    }

    pub fn depth(&self) -> usize {
        self.frames.len()
    }

    pub fn frames(&self) -> &[StackFrameRecord] {
        &self.frames
    }
}

/// Một bước đo đạc địa chỉ Stack khi đệ quy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackStep {
    pub depth: usize,
    pub local_addr: usize,
    pub delta_from_prev: isize,
}

/// Ảnh chụp tọa độ thực của tiến trình đang chạy (thu thập bằng Strict Provenance).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveProcessSnapshot {
    pub text_addr: usize,
    pub rodata_addr: usize,
    pub data_addr: usize,
    pub bss_addr: usize,
    pub heap_addrs: Vec<usize>,
    pub stack_steps: Vec<StackStep>,
    pub stack_grows_downward: bool,
}

/// Hàm mục tiêu đặt trong phân vùng `.text` để đọc tọa độ thực.
#[inline(never)]
pub fn sample_text_target(seed: u64) -> u64 {
    black_box(seed.wrapping_mul(6364136223846793005).wrapping_add(1))
}

#[inline(never)]
fn record_stack_frames(depth: usize, max_depth: usize, prev_addr: usize, out: &mut Vec<StackStep>) {
    let probe_slot: [u64; 4] = black_box([0xDEAD_BEEF, depth as u64, 0xCAFE_BABE, 42]);
    let current_addr = probe_slot.as_ptr().addr();
    let delta_from_prev = if prev_addr == 0 {
        0
    } else {
        current_addr as isize - prev_addr as isize
    };
    out.push(StackStep {
        depth,
        local_addr: current_addr,
        delta_from_prev,
    });
    if depth < max_depth {
        record_stack_frames(depth + 1, max_depth, current_addr, out);
    }
    black_box(probe_slot);
}

/// Đo tọa độ thực của `.text`, `.rodata`, `.data`, `.bss`, `Heap` và `Stack` trong tiến trình hiện tại.
pub fn probe_live_process_layout(stack_depth: usize) -> LiveProcessSnapshot {
    let text_fn: fn(u64) -> u64 = sample_text_target;
    let text_addr = (text_fn as *const ()).addr();
    let rodata_addr = READ_ONLY_BANNER.as_ptr().addr();
    let data_addr = (&GLOBAL_DATA_VAR as *const AtomicI32).addr();
    let bss_addr = (&GLOBAL_BSS_VAR as *const AtomicU64).addr();

    // Đọc giá trị nguyên tử để minh họa trạng thái thực của `.data` và `.bss`.
    let _ = black_box(GLOBAL_DATA_VAR.load(Ordering::Relaxed));
    let _ = black_box(GLOBAL_BSS_VAR.load(Ordering::Relaxed));
    let _ = sample_text_target(1);

    let box_a = Box::new(1000u64);
    let box_b = Box::new(2000u64);
    let vec_c = Vec::<u8>::with_capacity(4096);
    let heap_addrs = vec![
        (box_a.as_ref() as *const u64).addr(),
        (box_b.as_ref() as *const u64).addr(),
        vec_c.as_ptr().addr(),
    ];
    black_box((&box_a, &box_b, &vec_c));

    let mut stack_steps = Vec::with_capacity(stack_depth.max(1));
    record_stack_frames(1, stack_depth.max(1), 0, &mut stack_steps);
    let stack_grows_downward = stack_steps
        .windows(2)
        .all(|pair| pair[1].local_addr < pair[0].local_addr);

    LiveProcessSnapshot {
        text_addr,
        rodata_addr,
        data_addr,
        bss_addr,
        heap_addrs,
        stack_steps,
        stack_grows_downward,
    }
}

/// Ví dụ bố cục `#[repr(C)]` sắp trường chưa tối ưu (`u8` -> `u64` -> `u16` = 24 byte).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnpaddedC {
    pub tag: u8,
    pub ptr_val: u64,
    pub flags: u16,
}

/// Ví dụ bố cục `#[repr(C)]` sắp trường giảm dần theo căn chỉnh (`u64` -> `u16` -> `u8` = 16 byte).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactC {
    pub ptr_val: u64,
    pub flags: u16,
    pub tag: u8,
}

/// Bố cục mặc định `#[repr(Rust)]`: trình biên dịch tự sắp xếp lại để triệt tiêu đệm thừa (16 byte).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RustReordered {
    pub tag: u8,
    pub ptr_val: u64,
    pub flags: u16,
}

/// Báo cáo kích thước, độ căn lề và số byte đệm của một kiểu dữ liệu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutReport {
    pub name: &'static str,
    pub size: usize,
    pub align: usize,
    pub payload_bytes: usize,
    pub padding_bytes: usize,
}

pub fn inspect_layout<T>(name: &'static str, payload_bytes: usize) -> LayoutReport {
    let size = size_of::<T>();
    LayoutReport {
        name,
        size,
        align: align_of::<T>(),
        payload_bytes,
        padding_bytes: size.saturating_sub(payload_bytes),
    }
}

fn main() {
    println!("====================================================================");
    println!("  CHƯƠNG 37: BẢN ĐỒ BỘ NHỚ ẢO, MMU 4 CẤP & KIỂM TOÁN BẢO MẬT       ");
    println!("====================================================================");

    let snap = probe_live_process_layout(4);
    println!("\n[1] Tọa độ thực tiến trình hiện tại (Strict Provenance):");
    println!("    - .text   (mã máy)        : 0x{:016x}", snap.text_addr);
    println!(
        "    - .rodata (chuỗi hằng)    : 0x{:016x}",
        snap.rodata_addr
    );
    println!("    - .data   (tĩnh != 0)     : 0x{:016x}", snap.data_addr);
    println!("    - .bss    (tĩnh == 0)     : 0x{:016x}", snap.bss_addr);
    for (i, addr) in snap.heap_addrs.iter().enumerate() {
        println!("    - Heap #{}                 : 0x{:016x}", i + 1, addr);
    }
    for step in &snap.stack_steps {
        println!(
            "    - Stack Frame #{}         : 0x{:016x} (delta = {:+} byte)",
            step.depth, step.local_addr, step.delta_from_prev
        );
    }
    println!(
        "    => Stack đi xuống?        : {}",
        snap.stack_grows_downward
    );

    println!("\n[2] Căn lề & Phần đệm struct (1 + 8 + 2 = 11 byte dữ liệu thật):");
    let layouts = [
        inspect_layout::<UnpaddedC>("UnpaddedC (#[repr(C)])", 11),
        inspect_layout::<CompactC>("CompactC (#[repr(C)])", 11),
        inspect_layout::<RustReordered>("RustReordered (#[repr(Rust)])", 11),
    ];
    for rep in &layouts {
        println!(
            "    - {:<30}: size={}B, align={}B, padding={}B",
            rep.name, rep.size, rep.align, rep.padding_bytes
        );
    }

    println!("\n[3] Bản đồ 64-bit chuẩn hóa + Kiểm toán ASLR/DEP/Guard Page:");
    let map =
        AddressSpaceMap::new_canonical_layout(0x2026_0037, 4).expect("bố cục chuẩn tắc hợp lệ");
    for r in map.regions() {
        println!(
            "    - {:<12} | {}..0x{:016x} | {:>5} KiB | {}",
            r.name,
            r.start,
            r.end_exclusive,
            r.size_bytes() / 1024,
            r.flags.rwx_notation()
        );
    }
    let audit = audit_address_space(&map);
    println!(
        "    => Hardened: {} | GuardPage: {} | Rodata R--: {} | W^X violations: {}",
        audit.is_hardened(),
        audit.has_guard_page,
        audit.rodata_protected,
        audit.wx_violations
    );

    println!("\n[4] Mô phỏng Dịch địa chỉ MMU 4 cấp & Bảo vệ Stack Frame:");
    let mmu = map.into_mmu(true).expect("nạp MMU hợp lệ");
    let text_region = map.find_by_kind(SegmentKind::Text).expect(".text tồn tại");
    let stack_region = map.find_by_kind(SegmentKind::Stack).expect("stack tồn tại");
    let guard_region = map
        .find_by_kind(SegmentKind::StackGuard)
        .expect("guard tồn tại");
    let kernel_region = map
        .find_by_kind(SegmentKind::Kernel)
        .expect("kernel tồn tại");

    let ok_exec = mmu
        .translate(
            text_region.start,
            MemoryAccess::Execute,
            PrivilegeRing::Ring3User,
        )
        .expect("Ring 3 được phép thực thi .text");
    println!(
        "    - Dịch .text ({}) -> vật lý {} (tổng {} bảng trang 4 KiB cho {} trang)",
        text_region.start,
        ok_exec.physical,
        mmu.allocated_table_count(),
        mmu.mapped_page_count()
    );

    let nx_err = mmu
        .translate(
            stack_region.start,
            MemoryAccess::Execute,
            PrivilegeRing::Ring3User,
        )
        .unwrap_err();
    let priv_err = mmu
        .translate(
            kernel_region.start,
            MemoryAccess::Read,
            PrivilegeRing::Ring3User,
        )
        .unwrap_err();
    println!("    - Thử thực thi trên Stack : {nx_err}");
    println!("    - Ring 3 đọc vùng Kernel  : {priv_err}");

    let mut stack_sim =
        StackFrameSimulator::new(stack_region, guard_region, text_region.start).unwrap();
    let callee_rip = VirtualAddress::new(text_region.start.raw() + 0x120).unwrap();
    let frame = stack_sim
        .push_frame("verify_session", callee_rip, 100)
        .unwrap();
    println!(
        "    - Push frame '{}': RSP=0x{:016x}, RBP=0x{:016x}, SavedRIP={}",
        frame.function_name, frame.frame_top_rsp, frame.frame_base_rbp, frame.return_rip
    );
    let _ = stack_sim.pop_frame().unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_user_and_kernel_boundaries_accept_and_reject_hole() {
        assert_eq!(VirtualAddress::new(0).unwrap().half(), AddressHalf::User);
        assert_eq!(
            VirtualAddress::new(USER_CANONICAL_MAX).unwrap().half(),
            AddressHalf::User
        );
        assert_eq!(
            VirtualAddress::new(KERNEL_CANONICAL_MIN).unwrap().half(),
            AddressHalf::Kernel
        );
        assert_eq!(
            VirtualAddress::new(u64::MAX).unwrap().half(),
            AddressHalf::Kernel
        );

        let err_low = VirtualAddress::new(USER_CANONICAL_MAX + 1).unwrap_err();
        let err_high = VirtualAddress::new(KERNEL_CANONICAL_MIN - 1).unwrap_err();
        assert!(matches!(err_low, MemoryFault::NonCanonicalAddress { .. }));
        assert!(matches!(err_high, MemoryFault::NonCanonicalAddress { .. }));
    }

    #[test]
    fn four_level_page_indices_round_trip_user_and_kernel() {
        let samples = [
            0x0000_0000_0000_0000u64,
            0x0000_5555_5554_1234u64,
            0x0000_7FFF_FFFF_FFFFu64,
            0xFFFF_8000_0000_0000u64,
            0xFFFF_8800_1234_5678u64,
            0xFFFF_FFFF_FFFF_FFFFu64,
        ];
        for raw in samples {
            let vaddr = VirtualAddress::new(raw).unwrap();
            let idx = vaddr.indices();
            let rebuilt = VirtualAddress::from_indices(idx).unwrap();
            assert_eq!(rebuilt, vaddr, "lệch tái dựng địa chỉ 0x{raw:016x}");
        }
    }

    #[test]
    fn from_indices_rejects_out_of_range_fields() {
        let bad = PageIndices {
            pml4: 512,
            pdpt: 0,
            pd: 0,
            pt: 0,
            offset: 0,
        };
        assert_eq!(
            VirtualAddress::from_indices(bad),
            Err(MemoryFault::InvalidPageIndices)
        );
        let bad_offset = PageIndices {
            pml4: 1,
            pdpt: 1,
            pd: 1,
            pt: 1,
            offset: 4096,
        };
        assert_eq!(
            VirtualAddress::from_indices(bad_offset),
            Err(MemoryFault::InvalidPageIndices)
        );
    }

    #[test]
    fn mmu_translates_with_exact_physical_frame_and_offset() {
        let mut mmu = MmuSimulator::new(true);
        let vpage = VirtualAddress::new(0x0000_5555_5554_0000).unwrap();
        mmu.map_page(vpage, 0x000A_0000, PageFlags::data_rw())
            .unwrap();

        let target = VirtualAddress::new(0x0000_5555_5554_07AB).unwrap();
        let res = mmu
            .translate(target, MemoryAccess::Write, PrivilegeRing::Ring3User)
            .unwrap();
        assert_eq!(res.physical.frame(), 0x000A_0000);
        assert_eq!(res.physical.offset(), 0x07AB);
        assert_eq!(res.physical.raw(), (0x000A_0000u64 << 12) | 0x07AB);
        assert_eq!(res.levels_walked, 4);
    }

    #[test]
    fn mmu_blocks_unaligned_and_wx_pages_when_enforced() {
        let mut mmu = MmuSimulator::new(true);
        let unaligned = VirtualAddress::new(0x0000_5555_5554_0001).unwrap();
        assert_eq!(
            mmu.map_page(unaligned, 1, PageFlags::data_rw()),
            Err(MemoryFault::UnalignedAddress {
                addr: unaligned.raw()
            })
        );

        let aligned = VirtualAddress::new(0x0000_5555_5554_0000).unwrap();
        assert_eq!(
            mmu.map_page(aligned, 1, PageFlags::insecure_rwx()),
            Err(MemoryFault::WxPolicyViolation { region: "page" })
        );
    }

    #[test]
    fn mmu_enforces_nx_and_write_protection_and_unmapped_faults() {
        let map = AddressSpaceMap::new_canonical_layout(42, 2).unwrap();
        let mmu = map.into_mmu(true).unwrap();

        let text = map.find_by_kind(SegmentKind::Text).unwrap();
        let rodata = map.find_by_kind(SegmentKind::Rodata).unwrap();
        let heap = map.find_by_kind(SegmentKind::Heap).unwrap();
        let stack = map.find_by_kind(SegmentKind::Stack).unwrap();

        assert!(matches!(
            mmu.translate(text.start, MemoryAccess::Write, PrivilegeRing::Ring3User),
            Err(MemoryFault::WriteProtectionViolation { .. })
        ));
        assert!(matches!(
            mmu.translate(rodata.start, MemoryAccess::Write, PrivilegeRing::Ring3User),
            Err(MemoryFault::WriteProtectionViolation { .. })
        ));
        assert!(matches!(
            mmu.translate(heap.start, MemoryAccess::Execute, PrivilegeRing::Ring3User),
            Err(MemoryFault::NxViolation { .. })
        ));
        assert!(matches!(
            mmu.translate(stack.start, MemoryAccess::Execute, PrivilegeRing::Ring3User),
            Err(MemoryFault::NxViolation { .. })
        ));

        let unmapped = VirtualAddress::new(0x0000_1234_0000_0000).unwrap();
        assert!(matches!(
            mmu.translate(unmapped, MemoryAccess::Read, PrivilegeRing::Ring3User),
            Err(MemoryFault::PageNotPresent { .. })
        ));
    }

    #[test]
    fn mmu_enforces_ring0_isolation_and_guard_page() {
        let map = AddressSpaceMap::new_canonical_layout(99, 2).unwrap();
        let mmu = map.into_mmu(true).unwrap();

        let kernel = map.find_by_kind(SegmentKind::Kernel).unwrap();
        let guard = map.find_by_kind(SegmentKind::StackGuard).unwrap();

        assert!(matches!(
            mmu.translate(kernel.start, MemoryAccess::Read, PrivilegeRing::Ring3User),
            Err(MemoryFault::PrivilegeViolation {
                ring: PrivilegeRing::Ring3User,
                ..
            })
        ));
        assert!(
            mmu.translate(
                kernel.start,
                MemoryAccess::Execute,
                PrivilegeRing::Ring0Kernel
            )
            .is_ok()
        );
        assert!(matches!(
            mmu.translate(guard.start, MemoryAccess::Write, PrivilegeRing::Ring3User),
            Err(MemoryFault::GuardPageTriggered { .. })
        ));
    }

    #[test]
    fn sparse_four_level_table_uses_far_fewer_tables_than_flat_array() {
        let map = AddressSpaceMap::new_canonical_layout(7, 4).unwrap();
        let mmu = map.into_mmu(true).unwrap();
        assert_eq!(mmu.mapped_page_count(), 37);
        // Mỗi nhánh phân vùng cách xa nhau nhưng tổng số bảng 4 KiB cấp phát vẫn cực nhỏ (< 30).
        assert!(mmu.allocated_table_count() < 30);
    }

    #[test]
    fn region_validation_rejects_misaligned_zero_or_cross_half_ranges() {
        let user_base = VirtualAddress::new(0x0000_5000_0000_0000).unwrap();
        assert!(matches!(
            MemoryRegion::new(
                "empty",
                SegmentKind::Data,
                user_base,
                user_base.raw(),
                PageFlags::data_rw()
            ),
            Err(MemoryFault::InvalidRange { .. })
        ));
        assert!(matches!(
            MemoryRegion::new(
                "unaligned_end",
                SegmentKind::Data,
                user_base,
                user_base.raw() + 100,
                PageFlags::data_rw()
            ),
            Err(MemoryFault::InvalidRange { .. })
        ));
        // Kết thúc sát biên User Space (0x0000_8000_0000_0000) là hợp lệ vì last_byte = 0x0000_7FFF_FFFF_FFFF.
        let top_user = MemoryRegion::new(
            "top_user",
            SegmentKind::Stack,
            VirtualAddress::new(0x0000_7FFF_FFFF_F000).unwrap(),
            0x0000_8000_0000_0000,
            PageFlags::data_rw(),
        );
        assert!(top_user.is_ok());

        // Băng qua lỗ hổng phi chuẩn tắc từ User sang hole là bất hợp lệ.
        let cross_hole = MemoryRegion::new(
            "cross_hole",
            SegmentKind::Stack,
            VirtualAddress::new(0x0000_7FFF_FFFF_F000).unwrap(),
            0x0000_8000_0000_1000,
            PageFlags::data_rw(),
        );
        assert!(matches!(
            cross_hole,
            Err(MemoryFault::NonCanonicalAddress { .. })
        ));
    }

    #[test]
    fn address_space_map_rejects_overlapping_regions_and_preserves_order() {
        let mut map = AddressSpaceMap::empty(1);
        let r1 = MemoryRegion::new(
            ".text",
            SegmentKind::Text,
            VirtualAddress::new(0x0000_4000_0000_0000).unwrap(),
            0x0000_4000_0000_2000,
            PageFlags::text_rx(),
        )
        .unwrap();
        let overlap = MemoryRegion::new(
            ".data",
            SegmentKind::Data,
            VirtualAddress::new(0x0000_4000_0000_1000).unwrap(),
            0x0000_4000_0000_3000,
            PageFlags::data_rw(),
        )
        .unwrap();
        map.add_region(r1).unwrap();
        assert_eq!(
            map.add_region(overlap),
            Err(MemoryFault::OverlappingRegion {
                existing: ".text",
                candidate: ".data"
            })
        );
    }

    #[test]
    fn canonical_layout_preserves_segment_hierarchy_and_aslr_entropy() {
        let m1 = AddressSpaceMap::new_canonical_layout(101, 4).unwrap();
        let m2 = AddressSpaceMap::new_canonical_layout(202, 4).unwrap();

        let kind_order: Vec<SegmentKind> = m1.regions().iter().map(|r| r.kind).collect();
        assert_eq!(
            kind_order,
            vec![
                SegmentKind::Text,
                SegmentKind::Rodata,
                SegmentKind::Data,
                SegmentKind::Bss,
                SegmentKind::Heap,
                SegmentKind::Mmap,
                SegmentKind::StackGuard,
                SegmentKind::Stack,
                SegmentKind::Kernel,
            ]
        );

        assert_ne!(
            m1.find_by_kind(SegmentKind::Text).unwrap().start,
            m2.find_by_kind(SegmentKind::Text).unwrap().start
        );
        assert_ne!(
            m1.find_by_kind(SegmentKind::Heap).unwrap().start,
            m2.find_by_kind(SegmentKind::Heap).unwrap().start
        );
        assert_ne!(
            m1.find_by_kind(SegmentKind::Stack).unwrap().start,
            m2.find_by_kind(SegmentKind::Stack).unwrap().start
        );
    }

    #[test]
    fn audit_passes_hardened_layout_with_zero_findings() {
        let map = AddressSpaceMap::new_canonical_layout(0xCAFE, 4).unwrap();
        let report = audit_address_space(&map);
        assert!(report.is_hardened());
        assert_eq!(report.wx_violations, 0);
        assert!(report.has_guard_page);
        assert!(report.rodata_protected);
    }

    #[test]
    fn audit_detects_rwx_executable_stack_missing_guard_and_static_aslr() {
        let mut map = AddressSpaceMap::empty(0);
        map.add_region(
            MemoryRegion::new(
                ".text",
                SegmentKind::Text,
                VirtualAddress::new(0x0000_4000_0000_0000).unwrap(),
                0x0000_4000_0000_2000,
                PageFlags::insecure_rwx(),
            )
            .unwrap(),
        )
        .unwrap();
        map.add_region(
            MemoryRegion::new(
                "stack",
                SegmentKind::Stack,
                VirtualAddress::new(0x0000_7FFF_FFFF_0000).unwrap(),
                0x0000_7FFF_FFFF_4000,
                PageFlags::insecure_rwx(),
            )
            .unwrap(),
        )
        .unwrap();

        let report = audit_address_space(&map);
        assert!(!report.is_hardened());
        assert_eq!(report.wx_violations, 2);
        assert!(!report.has_guard_page);
        let rules: Vec<&str> = report.findings.iter().map(|f| f.rule).collect();
        assert!(rules.contains(&"WX_POLICY"));
        assert!(rules.contains(&"TEXT_WRITABLE"));
        assert!(rules.contains(&"EXECUTABLE_DATA_OR_STACK"));
        assert!(rules.contains(&"MISSING_STACK_GUARD"));
        assert!(rules.contains(&"STATIC_ASLR_SEED"));
    }

    #[test]
    fn audit_detects_kernel_user_accessible_and_writable_rodata() {
        let mut map = AddressSpaceMap::empty(77);
        map.add_region(
            MemoryRegion::new(
                ".rodata",
                SegmentKind::Rodata,
                VirtualAddress::new(0x0000_4000_0001_0000).unwrap(),
                0x0000_4000_0001_1000,
                PageFlags::data_rw(),
            )
            .unwrap(),
        )
        .unwrap();
        map.add_region(
            MemoryRegion::new(
                "kernel:bad",
                SegmentKind::Kernel,
                VirtualAddress::new(0xFFFF_8800_0000_0000).unwrap(),
                0xFFFF_8800_0000_1000,
                PageFlags::text_rx(),
            )
            .unwrap(),
        )
        .unwrap();

        let report = audit_address_space(&map);
        let rules: Vec<&str> = report.findings.iter().map(|f| f.rule).collect();
        assert!(rules.contains(&"RODATA_UNPROTECTED"));
        assert!(rules.contains(&"KERNEL_USER_ACCESSIBLE"));
        assert!(!report.rodata_protected);
    }

    #[test]
    fn stack_frame_simulator_grows_downward_maintains_16b_align_and_restores_on_pop() {
        let map = AddressSpaceMap::new_canonical_layout(12, 2).unwrap();
        let text = map.find_by_kind(SegmentKind::Text).unwrap();
        let stack = map.find_by_kind(SegmentKind::Stack).unwrap();
        let guard = map.find_by_kind(SegmentKind::StackGuard).unwrap();

        let mut sim = StackFrameSimulator::new(stack, guard, text.start).unwrap();
        let rsp0 = sim.current_rsp();
        let rbp0 = sim.current_rbp();

        let rip1 = VirtualAddress::new(text.start.raw() + 0x40).unwrap();
        let f1 = sim.push_frame("fn_a", rip1, 24).unwrap().clone();
        assert!(f1.frame_top_rsp < rsp0);
        assert_eq!(f1.frame_top_rsp % DEFAULT_STACK_ALIGN, 0);
        assert_eq!(f1.frame_bytes, 16 + 32);
        assert_eq!(f1.return_rip, text.start);
        assert_eq!(f1.saved_rbp, rbp0);

        let rip2 = VirtualAddress::new(text.start.raw() + 0x80).unwrap();
        let f2 = sim.push_frame("fn_b", rip2, 8).unwrap().clone();
        assert!(f2.frame_top_rsp < f1.frame_top_rsp);
        assert_eq!(sim.depth(), 2);

        let popped2 = sim.pop_frame().unwrap();
        assert_eq!(popped2.function_name, "fn_b");
        assert_eq!(sim.current_rsp(), f1.frame_top_rsp);
        assert_eq!(sim.current_rbp(), f1.frame_base_rbp);
        assert_eq!(sim.current_rip(), rip1);

        let _ = sim.pop_frame().unwrap();
        assert_eq!(sim.current_rsp(), rsp0);
        assert_eq!(sim.current_rbp(), rbp0);
        assert_eq!(sim.current_rip(), text.start);
        assert_eq!(sim.pop_frame(), Err(MemoryFault::EmptyStackFrame));
    }

    #[test]
    fn stack_frame_simulator_triggers_guard_page_on_overflow() {
        let map = AddressSpaceMap::new_canonical_layout(55, 1).unwrap();
        let text = map.find_by_kind(SegmentKind::Text).unwrap();
        let stack = map.find_by_kind(SegmentKind::Stack).unwrap();
        let guard = map.find_by_kind(SegmentKind::StackGuard).unwrap();

        let mut sim = StackFrameSimulator::new(stack, guard, text.start).unwrap();
        let callee = VirtualAddress::new(text.start.raw() + 0x10).unwrap();

        // Đẩy khung 2048 byte nhiều lần vượt qua 4096 byte stack sẽ chạm Guard Page.
        sim.push_frame("ok_frame", callee, 2000).unwrap();
        let err = sim.push_frame("overflow_frame", callee, 2200).unwrap_err();
        assert_eq!(
            err,
            MemoryFault::GuardPageTriggered {
                addr: guard.start.raw(),
                access: MemoryAccess::Write
            }
        );
    }

    #[test]
    fn live_process_probe_captures_distinct_segments_and_downward_stack() {
        let snap = probe_live_process_layout(4);
        assert_ne!(snap.text_addr, 0);
        assert_ne!(snap.rodata_addr, 0);
        assert_ne!(snap.data_addr, 0);
        assert_ne!(snap.bss_addr, 0);
        assert_ne!(snap.data_addr, snap.bss_addr);
        assert_eq!(snap.heap_addrs.len(), 3);
        assert!(snap.heap_addrs.iter().all(|&a| a != 0));
        assert_eq!(snap.stack_steps.len(), 4);
        assert!(snap.stack_grows_downward);
        // Các biến Stack phải khác biệt rõ rệt với vùng tĩnh và Heap.
        assert_ne!(snap.stack_steps[0].local_addr, snap.text_addr);
        assert_ne!(snap.stack_steps[0].local_addr, snap.heap_addrs[0]);
    }

    #[test]
    fn alignment_and_padding_reports_match_c_vs_rust_layout_rules() {
        let unpadded = inspect_layout::<UnpaddedC>("UnpaddedC", 11);
        let compact = inspect_layout::<CompactC>("CompactC", 11);
        let reordered = inspect_layout::<RustReordered>("RustReordered", 11);

        assert_eq!(unpadded.size, 24);
        assert_eq!(unpadded.align, 8);
        assert_eq!(unpadded.padding_bytes, 13);

        assert_eq!(compact.size, 16);
        assert_eq!(compact.align, 8);
        assert_eq!(compact.padding_bytes, 5);

        assert_eq!(reordered.size, 16);
        assert_eq!(reordered.align, 8);
        assert_eq!(reordered.padding_bytes, 5);
    }

    #[test]
    fn find_region_handles_inclusive_start_and_exclusive_end() {
        let map = AddressSpaceMap::new_canonical_layout(7, 2).unwrap();
        let text = map.find_by_kind(SegmentKind::Text).unwrap();

        assert_eq!(map.find_region(text.start).unwrap().name, ".text");
        let last_byte = VirtualAddress::new(text.end_exclusive - 1).unwrap();
        assert_eq!(map.find_region(last_byte).unwrap().name, ".text");
        let just_past = VirtualAddress::new(text.end_exclusive).unwrap();
        assert_eq!(map.find_region(just_past).unwrap().name, ".rodata");
    }

    #[test]
    fn page_flags_rwx_notation_and_wx_check() {
        assert_eq!(PageFlags::text_rx().rwx_notation(), "R-X");
        assert_eq!(PageFlags::rodata_r().rwx_notation(), "R--");
        assert_eq!(PageFlags::data_rw().rwx_notation(), "RW-");
        assert_eq!(PageFlags::guard_page().rwx_notation(), "---");
        assert_eq!(PageFlags::insecure_rwx().rwx_notation(), "RWX");
        assert!(PageFlags::insecure_rwx().is_wx_violation());
        assert!(!PageFlags::text_rx().is_wx_violation());
    }

    #[test]
    fn display_formatting_on_addresses_and_faults_is_informative() {
        let v = VirtualAddress::new(0x0000_5555_5554_0000).unwrap();
        let p = PhysicalAddress::from_frame_and_offset(0x100, 0x20);
        assert_eq!(v.to_string(), "0x0000555555540000");
        assert_eq!(p.to_string(), "0x000000100020");

        let fault = MemoryFault::NxViolation { addr: v.raw() };
        assert!(fault.to_string().contains("DEP/NX"));
    }

    #[test]
    fn virtual_address_page_base_and_alignment_helpers_preserve_canonical_half() {
        let user = VirtualAddress::new(0x0000_5555_5554_1ABC).unwrap();
        assert!(!user.is_page_aligned());
        assert_eq!(user.page_base().raw(), 0x0000_5555_5554_1000);
        assert!(user.page_base().is_page_aligned());
        assert_eq!(user.page_base().half(), AddressHalf::User);

        let kernel = VirtualAddress::new(0xFFFF_8800_0000_1234).unwrap();
        assert_eq!(kernel.page_base().raw(), 0xFFFF_8800_0000_1000);
        assert_eq!(kernel.page_base().half(), AddressHalf::Kernel);
    }

    #[test]
    fn mmu_without_wx_enforcement_permits_rwx_while_audit_flags_it() {
        let mut map = AddressSpaceMap::new_canonical_layout(77, 2).unwrap();
        let jit_addr = VirtualAddress::new(0x0000_6000_0000_0000).unwrap();
        map.add_region(
            MemoryRegion::new(
                "jit_rwx",
                SegmentKind::Mmap,
                jit_addr,
                jit_addr.raw() + PAGE_SIZE,
                PageFlags::insecure_rwx(),
            )
            .unwrap(),
        )
        .unwrap();

        assert!(matches!(
            map.into_mmu(true),
            Err(MemoryFault::WxPolicyViolation { region: "jit_rwx" })
        ));
        let permissive_mmu = map.into_mmu(false).unwrap();
        assert!(
            permissive_mmu
                .translate(jit_addr, MemoryAccess::Write, PrivilegeRing::Ring3User)
                .is_ok()
        );
        assert!(
            permissive_mmu
                .translate(jit_addr, MemoryAccess::Execute, PrivilegeRing::Ring3User)
                .is_ok()
        );

        let audit = audit_address_space(&map);
        assert_eq!(audit.wx_violations, 1);
        assert!(!audit.is_hardened());
    }
}
