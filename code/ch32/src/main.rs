#![forbid(unsafe_code)]

use std::collections::{HashMap, VecDeque};
use std::error::Error;
use std::fmt;

/// Kích thước trang vật lý chuẩn của hệ quản trị cơ sở dữ liệu (4KB).
pub const PAGE_SIZE: usize = 4096;

/// Kích thước phần đầu trang (page_id: u32, slot_count: u16, free_space_pointer: u16).
pub const PAGE_HEADER_SIZE: usize = 8;

/// Kích thước mỗi mục trong thư mục khe (offset: u16, length: u16).
pub const SLOT_ENTRY_SIZE: usize = 4;

/// Giá trị lính canh đánh dấu khe đã bị xóa (bia mộ - tombstone).
/// Vì 8 byte đầu là header, không bản ghi sống nào có thể bắt đầu tại offset 0.
pub const TOMBSTONE_OFFSET: u16 = 0;

/// Định danh toàn cục của một bản ghi trong cơ sở dữ liệu: `(page_id, slot_id)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rid {
    pub page_id: u32,
    pub slot_id: u16,
}

impl Rid {
    /// Tạo mới một định danh bản ghi `Rid`.
    pub const fn new(page_id: u32, slot_id: u16) -> Self {
        Self { page_id, slot_id }
    }
}

impl fmt::Display for Rid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RID({}:{})", self.page_id, self.slot_id)
    }
}

/// Cấu trúc khe lưu trữ trong thư mục Slotted-Page (4 byte).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordSlot {
    pub offset: u16,
    pub length: u16,
}

impl RecordSlot {
    /// Trả về `true` nếu khe này đang ở trạng thái bia mộ (đã xóa).
    pub const fn is_deleted(self) -> bool {
        self.offset == TOMBSTONE_OFFSET
    }
}

/// Lỗi tầng bố cục nhị phân của trang `SlottedPage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageError {
    PageFull { needed: usize, available: usize },
    RecordTooLarge { len: usize, max: usize },
    InvalidSlot { slot_id: u16, slot_count: u16 },
    SlotDeleted { slot_id: u16 },
    CorruptedLayout(&'static str),
}

impl fmt::Display for PageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PageFull { needed, available } => write!(
                f,
                "trang đã đầy: cần {needed} byte nhưng chỉ còn {available} byte trống liên tiếp"
            ),
            Self::RecordTooLarge { len, max } => write!(
                f,
                "bản ghi quá lớn ({len} byte), vượt sức chứa tối đa của trang ({max} byte)"
            ),
            Self::InvalidSlot {
                slot_id,
                slot_count,
            } => write!(
                f,
                "chỉ số khe {slot_id} không hợp lệ (trang chỉ có {slot_count} khe)"
            ),
            Self::SlotDeleted { slot_id } => {
                write!(f, "khe {slot_id} đã bị xóa (tombstone)")
            }
            Self::CorruptedLayout(reason) => {
                write!(f, "bố cục trang nhị phân bị hỏng: {reason}")
            }
        }
    }
}

impl Error for PageError {}

/// Trang dữ liệu phân khe chuẩn 4KB (Slotted-Page) dùng thứ tự byte Little-Endian.
///
/// Bố cục vật lý trong `[u8; PAGE_SIZE]`:
/// - `[0..4]`: `page_id` (`u32` LE)
/// - `[4..6]`: `slot_count` (`u16` LE)
/// - `[6..8]`: `free_space_pointer` (`u16` LE, khởi tạo = 4096)
/// - `[8 .. 8 + 4*slot_count]`: Thư mục khe mọc xuôi từ trên xuống
/// - `[free_space_pointer .. 4096]`: Dữ liệu bản ghi mọc ngược từ đáy lên
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlottedPage {
    pub page_id: u32,
    pub data: [u8; PAGE_SIZE],
}

impl SlottedPage {
    /// Kích thước tải trọng lớn nhất mà một bản ghi đơn lẻ có thể vừa trong trang rỗng.
    pub const MAX_RECORD_SIZE: usize = PAGE_SIZE - PAGE_HEADER_SIZE - SLOT_ENTRY_SIZE;

    /// Khởi tạo một trang mới tinh kích thước 4096 byte.
    pub fn new(page_id: u32) -> Self {
        let mut page = Self {
            page_id,
            data: [0u8; PAGE_SIZE],
        };
        page.data[0..4].copy_from_slice(&page_id.to_le_bytes());
        page.data[4..6].copy_from_slice(&0u16.to_le_bytes());
        page.data[6..8].copy_from_slice(&(PAGE_SIZE as u16).to_le_bytes());
        page
    }

    /// Nạp và kiểm chứng toàn bộ bất biến nhị phân của một trang thô đọc từ đĩa.
    pub fn from_bytes(raw: [u8; PAGE_SIZE]) -> Result<Self, PageError> {
        let page_id = u32::from_le_bytes(raw[0..4].try_into().expect("header 4 bytes"));
        let slot_count = u16::from_le_bytes(raw[4..6].try_into().expect("slot_count 2 bytes"));
        let free_ptr = u16::from_le_bytes(raw[6..8].try_into().expect("free_ptr 2 bytes"));

        if free_ptr as usize > PAGE_SIZE {
            return Err(PageError::CorruptedLayout(
                "free_space_pointer vượt quá PAGE_SIZE",
            ));
        }

        let dir_end = PAGE_HEADER_SIZE + (slot_count as usize) * SLOT_ENTRY_SIZE;
        if dir_end > free_ptr as usize {
            return Err(PageError::CorruptedLayout(
                "thư mục khe chồng lấn vùng dữ liệu",
            ));
        }

        for sid in 0..slot_count {
            let base = PAGE_HEADER_SIZE + (sid as usize) * SLOT_ENTRY_SIZE;
            let offset =
                u16::from_le_bytes(raw[base..base + 2].try_into().expect("offset 2 bytes"));
            let length =
                u16::from_le_bytes(raw[base + 2..base + 4].try_into().expect("length 2 bytes"));

            if offset == TOMBSTONE_OFFSET {
                if length != 0 {
                    return Err(PageError::CorruptedLayout("khe bia mộ có độ dài khác 0"));
                }
                continue;
            }

            if (offset as usize) < (free_ptr as usize) {
                return Err(PageError::CorruptedLayout(
                    "offset bản ghi nằm dưới free_space_pointer",
                ));
            }

            let Some(end) = (offset as usize).checked_add(length as usize) else {
                return Err(PageError::CorruptedLayout("tràn số offset + length"));
            };
            if end > PAGE_SIZE {
                return Err(PageError::CorruptedLayout(
                    "bản ghi vượt quá biên PAGE_SIZE",
                ));
            }
        }

        Ok(Self { page_id, data: raw })
    }

    /// Trả về lát cắt toàn bộ mảng byte vật lý 4KB để ghi xuống đĩa.
    pub fn as_bytes(&self) -> &[u8; PAGE_SIZE] {
        &self.data
    }

    /// Số lượng mục khe hiện có trong thư mục khe (bao gồm cả bia mộ).
    pub fn slot_count(&self) -> u16 {
        u16::from_le_bytes(self.data[4..6].try_into().expect("slot_count 2 bytes"))
    }

    fn set_slot_count(&mut self, count: u16) {
        self.data[4..6].copy_from_slice(&count.to_le_bytes());
    }

    /// Con trỏ đáy vùng trống hiện tại (ranh giới dưới của khoảng trống tự do).
    pub fn free_space_pointer(&self) -> u16 {
        u16::from_le_bytes(self.data[6..8].try_into().expect("free_ptr 2 bytes"))
    }

    fn set_free_space_pointer(&mut self, ptr: u16) {
        self.data[6..8].copy_from_slice(&ptr.to_le_bytes());
    }

    /// Đọc siêu dữ liệu khe tại `slot_id`.
    pub fn read_slot(&self, slot_id: u16) -> Option<RecordSlot> {
        if slot_id >= self.slot_count() {
            return None;
        }
        let base = PAGE_HEADER_SIZE + (slot_id as usize) * SLOT_ENTRY_SIZE;
        let offset = u16::from_le_bytes(
            self.data[base..base + 2]
                .try_into()
                .expect("offset 2 bytes"),
        );
        let length = u16::from_le_bytes(
            self.data[base + 2..base + 4]
                .try_into()
                .expect("length 2 bytes"),
        );
        Some(RecordSlot { offset, length })
    }

    fn write_slot(&mut self, slot_id: u16, slot: RecordSlot) {
        let base = PAGE_HEADER_SIZE + (slot_id as usize) * SLOT_ENTRY_SIZE;
        self.data[base..base + 2].copy_from_slice(&slot.offset.to_le_bytes());
        self.data[base + 2..base + 4].copy_from_slice(&slot.length.to_le_bytes());
    }

    fn first_deleted_slot(&self) -> Option<u16> {
        let count = self.slot_count();
        for sid in 0..count {
            if let Some(slot) = self.read_slot(sid)
                && slot.is_deleted()
            {
                return Some(sid);
            }
        }
        None
    }

    /// Lượng không gian trống liền kề ở khoảng giữa trang (tính bằng byte).
    pub fn contiguous_free_space(&self) -> usize {
        let dir_end = PAGE_HEADER_SIZE + (self.slot_count() as usize) * SLOT_ENTRY_SIZE;
        (self.free_space_pointer() as usize).saturating_sub(dir_end)
    }

    /// Số lượng bản ghi còn sống (không tính các khe bia mộ).
    pub fn live_record_count(&self) -> u16 {
        let count = self.slot_count();
        let mut live = 0u16;
        for sid in 0..count {
            if let Some(slot) = self.read_slot(sid)
                && !slot.is_deleted()
            {
                live += 1;
            }
        }
        live
    }

    /// Số byte rác bị phân mảnh ở vùng đáy do thao tác xóa hoặc cập nhật co ngắn để lại.
    pub fn fragmented_bytes(&self) -> usize {
        let total_tuple_region = PAGE_SIZE - (self.free_space_pointer() as usize);
        let mut live_bytes = 0usize;
        for sid in 0..self.slot_count() {
            if let Some(slot) = self.read_slot(sid)
                && !slot.is_deleted()
            {
                live_bytes += slot.length as usize;
            }
        }
        total_tuple_region.saturating_sub(live_bytes)
    }

    /// Chèn bản ghi có chẩn đoán lỗi rõ ràng; ưu tiên tái sử dụng khe bia mộ nếu có.
    pub fn try_insert_record(&mut self, record: &[u8]) -> Result<u16, PageError> {
        if record.len() > Self::MAX_RECORD_SIZE {
            return Err(PageError::RecordTooLarge {
                len: record.len(),
                max: Self::MAX_RECORD_SIZE,
            });
        }

        let reuse_slot = self.first_deleted_slot();
        let slot_overhead = if reuse_slot.is_some() {
            0
        } else {
            SLOT_ENTRY_SIZE
        };
        let needed = record.len() + slot_overhead;
        let available = self.contiguous_free_space();

        if needed > available {
            return Err(PageError::PageFull { needed, available });
        }

        let record_len = record.len() as u16;
        let free_ptr = self.free_space_pointer();
        let new_offset = free_ptr - record_len;
        self.data[new_offset as usize..free_ptr as usize].copy_from_slice(record);

        let slot_id = match reuse_slot {
            Some(sid) => sid,
            None => {
                let sid = self.slot_count();
                self.set_slot_count(sid + 1);
                sid
            }
        };

        self.write_slot(
            slot_id,
            RecordSlot {
                offset: new_offset,
                length: record_len,
            },
        );
        self.set_free_space_pointer(new_offset);
        Ok(slot_id)
    }

    /// Thêm một bản ghi nhị phân vào trang — trả về `slot_id` trong $O(1)$ hoặc `None` nếu đầy.
    pub fn insert_record(&mut self, record: &[u8]) -> Option<u16> {
        self.try_insert_record(record).ok()
    }

    /// Thử chèn bản ghi; nếu không đủ chỗ liền kề nhưng trang có rác phân mảnh thì tự động nén rồi thử lại.
    pub fn insert_with_compaction(&mut self, record: &[u8]) -> Result<u16, PageError> {
        match self.try_insert_record(record) {
            Err(PageError::PageFull { .. }) if self.fragmented_bytes() > 0 => {
                self.compact();
                self.try_insert_record(record)
            }
            other => other,
        }
    }

    /// Đọc bản ghi qua `slot_id` trong $O(1)$; trả về `None` nếu ngoài biên hoặc đã bị xóa.
    pub fn read_record(&self, slot_id: u16) -> Option<&[u8]> {
        let slot = self.read_slot(slot_id)?;
        if slot.is_deleted() {
            return None;
        }
        let start = slot.offset as usize;
        let end = start + slot.length as usize;
        Some(&self.data[start..end])
    }

    /// Xóa bản ghi bằng bia mộ (`TOMBSTONE_OFFSET`) trong $O(1)$, không phá vỡ `slot_id` các bản ghi khác.
    pub fn delete_record(&mut self, slot_id: u16) -> Result<(), PageError> {
        let slot_count = self.slot_count();
        let Some(slot) = self.read_slot(slot_id) else {
            return Err(PageError::InvalidSlot {
                slot_id,
                slot_count,
            });
        };
        if slot.is_deleted() {
            return Err(PageError::SlotDeleted { slot_id });
        }
        self.write_slot(
            slot_id,
            RecordSlot {
                offset: TOMBSTONE_OFFSET,
                length: 0,
            },
        );
        Ok(())
    }

    /// Cập nhật bản ghi mà vẫn giữ nguyên tuyệt đối `slot_id` (`Rid` không đổi).
    ///
    /// - Nếu `new_record.len() <= old_len`: ghi đè trực tiếp tại chỗ.
    /// - Nếu dài hơn: cấp phát phần đáy mới trên cùng trang và trỏ khe sang tọa độ mới.
    pub fn update_record(&mut self, slot_id: u16, new_record: &[u8]) -> Result<(), PageError> {
        let slot_count = self.slot_count();
        let Some(slot) = self.read_slot(slot_id) else {
            return Err(PageError::InvalidSlot {
                slot_id,
                slot_count,
            });
        };
        if slot.is_deleted() {
            return Err(PageError::SlotDeleted { slot_id });
        }
        if new_record.len() > Self::MAX_RECORD_SIZE {
            return Err(PageError::RecordTooLarge {
                len: new_record.len(),
                max: Self::MAX_RECORD_SIZE,
            });
        }

        let new_len = new_record.len() as u16;
        if new_len <= slot.length {
            let start = slot.offset as usize;
            let end = start + new_record.len();
            self.data[start..end].copy_from_slice(new_record);
            self.write_slot(
                slot_id,
                RecordSlot {
                    offset: slot.offset,
                    length: new_len,
                },
            );
            return Ok(());
        }

        let available = self.contiguous_free_space();
        if new_record.len() > available {
            return Err(PageError::PageFull {
                needed: new_record.len(),
                available,
            });
        }

        let free_ptr = self.free_space_pointer();
        let new_offset = free_ptr - new_len;
        self.data[new_offset as usize..free_ptr as usize].copy_from_slice(new_record);
        self.write_slot(
            slot_id,
            RecordSlot {
                offset: new_offset,
                length: new_len,
            },
        );
        self.set_free_space_pointer(new_offset);
        Ok(())
    }

    /// Dồn toàn bộ các bản ghi còn sống xuống sát đáy `PAGE_SIZE` để thu hồi byte rác,
    /// đồng thời bảo toàn nguyên vẹn mọi `slot_id` của thư mục khe. Trả về số byte thu hồi được.
    pub fn compact(&mut self) -> usize {
        let old_free_ptr = self.free_space_pointer() as usize;
        let slot_count = self.slot_count();

        let mut next_buf = [0u8; PAGE_SIZE];
        next_buf[0..4].copy_from_slice(&self.page_id.to_le_bytes());
        next_buf[4..6].copy_from_slice(&slot_count.to_le_bytes());

        let mut write_ptr = PAGE_SIZE;
        for sid in 0..slot_count {
            let slot = self.read_slot(sid).expect("sid < slot_count");
            let base = PAGE_HEADER_SIZE + (sid as usize) * SLOT_ENTRY_SIZE;
            if slot.is_deleted() {
                next_buf[base..base + 2].copy_from_slice(&TOMBSTONE_OFFSET.to_le_bytes());
                next_buf[base + 2..base + 4].copy_from_slice(&0u16.to_le_bytes());
                continue;
            }
            let len = slot.length as usize;
            let src_start = slot.offset as usize;
            let dst_start = write_ptr - len;
            next_buf[dst_start..write_ptr].copy_from_slice(&self.data[src_start..src_start + len]);
            write_ptr = dst_start;

            next_buf[base..base + 2].copy_from_slice(&(dst_start as u16).to_le_bytes());
            next_buf[base + 2..base + 4].copy_from_slice(&slot.length.to_le_bytes());
        }

        next_buf[6..8].copy_from_slice(&(write_ptr as u16).to_le_bytes());
        self.data = next_buf;
        write_ptr.saturating_sub(old_free_ptr)
    }

    /// Bộ lặp qua tất cả bản ghi còn sống theo thứ tự `(slot_id, &[u8])`.
    pub fn iter_live(&self) -> impl Iterator<Item = (u16, &[u8])> {
        (0..self.slot_count())
            .filter_map(move |sid| self.read_record(sid).map(|bytes| (sid, bytes)))
    }
}

/// Khung trang quản lý bên trong `BufferPool` cơ bản.
pub struct Frame {
    pub page: SlottedPage,
    pub is_dirty: bool,
}

/// Bộ đệm trang LRU đơn giản giữ nguyên API cốt lõi cho bài học nền tảng.
pub struct BufferPool {
    capacity: usize,
    frames: HashMap<u32, Frame>,
    lru_list: VecDeque<u32>,
    dirty_evictions: usize,
    clean_evictions: usize,
}

impl BufferPool {
    /// Tạo mới `BufferPool` với sức chứa tối đa `capacity` trang.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            frames: HashMap::new(),
            lru_list: VecDeque::new(),
            dirty_evictions: 0,
            clean_evictions: 0,
        }
    }

    fn touch_lru(&mut self, page_id: u32) {
        self.lru_list.retain(|&id| id != page_id);
        self.lru_list.push_back(page_id);
    }

    /// Lấy tham chiếu đọc trang từ bộ nhớ đệm nếu có và cập nhật LRU.
    pub fn get_page(&mut self, page_id: u32) -> Option<&SlottedPage> {
        if self.frames.contains_key(&page_id) {
            self.touch_lru(page_id);
            return self.frames.get(&page_id).map(|f| &f.page);
        }
        None
    }

    /// Đưa trang vào `BufferPool`; nếu đầy sẽ tự động trục xuất trang nguội nhất.
    /// Cờ bẩn không bao giờ bị xóa bởi thao tác ghi đè với `is_dirty = false`.
    pub fn put_page(&mut self, page: SlottedPage, is_dirty: bool) {
        if self.capacity == 0 {
            return;
        }
        let id = page.page_id;

        if !self.frames.contains_key(&id)
            && self.frames.len() >= self.capacity
            && let Some(evict_id) = self.lru_list.pop_front()
            && let Some(evicted) = self.frames.remove(&evict_id)
        {
            if evicted.is_dirty {
                self.dirty_evictions += 1;
            } else {
                self.clean_evictions += 1;
            }
        }

        let was_dirty = self.frames.get(&id).is_some_and(|f| f.is_dirty);
        self.frames.insert(
            id,
            Frame {
                page,
                is_dirty: was_dirty || is_dirty,
            },
        );
        self.touch_lru(id);
    }

    /// Kiểm tra trang có trong bộ đệm và đang bật cờ bẩn hay không.
    pub fn is_dirty(&self, page_id: u32) -> Option<bool> {
        self.frames.get(&page_id).map(|f| f.is_dirty)
    }

    /// Số trang hiện đang nằm trong `BufferPool`.
    pub fn page_count(&self) -> usize {
        self.frames.len()
    }

    /// Tổng số lần trục xuất trang bẩn đã xảy ra.
    pub fn dirty_evictions(&self) -> usize {
        self.dirty_evictions
    }

    /// Tổng số lần trục xuất trang sạch đã xảy ra.
    pub fn clean_evictions(&self) -> usize {
        self.clean_evictions
    }
}

/// Giao ước tầng đĩa cứng mô phỏng khối trang 4KB.
pub trait DiskStorage {
    fn allocate_page(&mut self) -> u32;
    fn read_page(&mut self, page_id: u32) -> Result<[u8; PAGE_SIZE], BufferError>;
    fn write_page(&mut self, page_id: u32, data: &[u8; PAGE_SIZE]) -> Result<(), BufferError>;
    fn page_exists(&self, page_id: u32) -> bool;
}

/// Đĩa cứng giả lập tất định trên bộ nhớ để kiểm chứng I/O ngoại tuyến 100%.
#[derive(Debug, Default)]
pub struct InMemoryDisk {
    pages: HashMap<u32, [u8; PAGE_SIZE]>,
    next_page_id: u32,
    reads: usize,
    writes: usize,
}

impl InMemoryDisk {
    /// Tạo mới một đĩa cứng trống bắt đầu cấp `page_id` từ 1.
    pub fn new() -> Self {
        Self {
            pages: HashMap::new(),
            next_page_id: 1,
            reads: 0,
            writes: 0,
        }
    }

    /// Tổng số lượt đọc trang 4KB đã phát xuống đĩa.
    pub fn reads(&self) -> usize {
        self.reads
    }

    /// Tổng số lượt ghi trang 4KB đã phát xuống đĩa.
    pub fn writes(&self) -> usize {
        self.writes
    }

    /// Số trang hiện có trên đĩa.
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
}

impl DiskStorage for InMemoryDisk {
    fn allocate_page(&mut self) -> u32 {
        let id = self.next_page_id;
        self.next_page_id += 1;
        let fresh = SlottedPage::new(id);
        self.pages.insert(id, *fresh.as_bytes());
        id
    }

    fn read_page(&mut self, page_id: u32) -> Result<[u8; PAGE_SIZE], BufferError> {
        let Some(bytes) = self.pages.get(&page_id) else {
            return Err(BufferError::PageNotFound(page_id));
        };
        self.reads += 1;
        Ok(*bytes)
    }

    fn write_page(&mut self, page_id: u32, data: &[u8; PAGE_SIZE]) -> Result<(), BufferError> {
        self.writes += 1;
        self.pages.insert(page_id, *data);
        Ok(())
    }

    fn page_exists(&self, page_id: u32) -> bool {
        self.pages.contains_key(&page_id)
    }
}

/// Lỗi phát sinh từ `BufferPoolManager`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferError {
    ZeroCapacity,
    AllFramesPinned { capacity: usize },
    PageNotFound(u32),
    PageAlreadyPinned { page_id: u32, pin_count: usize },
    ZeroUnpin(u32),
    PageCorrupted(PageError),
}

impl fmt::Display for BufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroCapacity => write!(f, "sức chứa BufferPoolManager phải lớn hơn 0"),
            Self::AllFramesPinned { capacity } => write!(
                f,
                "toàn bộ {capacity} khung trang đều đang bị ghim (pin_count > 0), không thể trục xuất"
            ),
            Self::PageNotFound(id) => write!(f, "không tìm thấy trang #{id}"),
            Self::PageAlreadyPinned { page_id, pin_count } => write!(
                f,
                "trang #{page_id} đang bị ghim ({pin_count} luồng), không thể xóa"
            ),
            Self::ZeroUnpin(id) => write!(f, "không thể unpin trang #{id} khi pin_count == 0"),
            Self::PageCorrupted(err) => write!(f, "dữ liệu trang đọc từ đĩa bị hỏng: {err}"),
        }
    }
}

impl Error for BufferError {}

impl From<PageError> for BufferError {
    fn from(value: PageError) -> Self {
        Self::PageCorrupted(value)
    }
}

/// Bộ chọn nạn nhân LRU chỉ theo dõi các khung không bị ghim (`pin_count == 0`).
#[derive(Debug, Default)]
pub struct LruReplacer {
    candidates: VecDeque<usize>,
}

impl LruReplacer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Gỡ khung khỏi danh sách ứng viên trục xuất vì đang có người dùng (`pin_count > 0`).
    pub fn pin(&mut self, frame_id: usize) {
        self.candidates.retain(|&id| id != frame_id);
    }

    /// Đưa khung vào cuối hàng đợi ứng viên khi `pin_count` về 0.
    pub fn unpin(&mut self, frame_id: usize) {
        self.candidates.retain(|&id| id != frame_id);
        self.candidates.push_back(frame_id);
    }

    /// Trục xuất khung nguội nhất trong số các khung không bị ghim.
    pub fn evict(&mut self) -> Option<usize> {
        self.candidates.pop_front()
    }

    /// Số lượng khung hiện sẵn sàng cho phép trục xuất.
    pub fn len(&self) -> usize {
        self.candidates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.candidates.is_empty()
    }
}

/// Thống kê vận hành của `BufferPoolManager`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PoolMetrics {
    pub hits: usize,
    pub misses: usize,
    pub evictions: usize,
    pub dirty_flushes: usize,
}

struct PoolFrame {
    page: Option<SlottedPage>,
    is_dirty: bool,
    pin_count: usize,
}

/// Bộ quản lý bộ nhớ đệm cấp hệ quản trị cơ sở dữ liệu với `pin_count`, cờ bẩn và đĩa lưu trữ.
pub struct BufferPoolManager<D: DiskStorage> {
    frames: Vec<PoolFrame>,
    page_table: HashMap<u32, usize>,
    free_list: VecDeque<usize>,
    replacer: LruReplacer,
    disk: D,
    metrics: PoolMetrics,
}

impl<D: DiskStorage> BufferPoolManager<D> {
    /// Khởi tạo bộ đệm với mảng khung cố định `capacity` trang trên RAM.
    pub fn new(capacity: usize, disk: D) -> Result<Self, BufferError> {
        if capacity == 0 {
            return Err(BufferError::ZeroCapacity);
        }
        let mut frames = Vec::with_capacity(capacity);
        let mut free_list = VecDeque::with_capacity(capacity);
        for fid in 0..capacity {
            frames.push(PoolFrame {
                page: None,
                is_dirty: false,
                pin_count: 0,
            });
            free_list.push_back(fid);
        }
        Ok(Self {
            frames,
            page_table: HashMap::new(),
            free_list,
            replacer: LruReplacer::new(),
            disk,
            metrics: PoolMetrics::default(),
        })
    }

    fn acquire_frame(&mut self) -> Result<usize, BufferError> {
        if let Some(fid) = self.free_list.pop_front() {
            return Ok(fid);
        }
        let Some(victim_fid) = self.replacer.evict() else {
            return Err(BufferError::AllFramesPinned {
                capacity: self.frames.len(),
            });
        };

        let old_page = self.frames[victim_fid]
            .page
            .take()
            .expect("victim frame must contain a page");
        let old_id = old_page.page_id;
        let was_dirty = self.frames[victim_fid].is_dirty;

        self.page_table.remove(&old_id);
        self.frames[victim_fid].is_dirty = false;
        self.frames[victim_fid].pin_count = 0;
        self.metrics.evictions += 1;

        if was_dirty {
            self.disk.write_page(old_id, old_page.as_bytes())?;
            self.metrics.dirty_flushes += 1;
        }
        Ok(victim_fid)
    }

    fn resolve_frame(&mut self, page_id: u32, mark_dirty: bool) -> Result<usize, BufferError> {
        if let Some(&fid) = self.page_table.get(&page_id) {
            self.metrics.hits += 1;
            self.frames[fid].pin_count += 1;
            self.frames[fid].is_dirty |= mark_dirty;
            self.replacer.pin(fid);
            return Ok(fid);
        }

        // Đọc và kiểm chứng trang từ đĩa TRƯỚC khi trục xuất nạn nhân,
        // tránh đuổi oan một trang hợp lệ nếu page_id không tồn tại hoặc hỏng.
        let raw = self.disk.read_page(page_id)?;
        let page = SlottedPage::from_bytes(raw)?;

        self.metrics.misses += 1;
        let fid = self.acquire_frame()?;
        self.frames[fid] = PoolFrame {
            page: Some(page),
            is_dirty: mark_dirty,
            pin_count: 1,
        };
        self.page_table.insert(page_id, fid);
        self.replacer.pin(fid);
        Ok(fid)
    }

    /// Cấp phát một trang mới trên đĩa, nạp vào RAM và ghim sẵn với `pin_count = 1`.
    pub fn new_page(&mut self) -> Result<u32, BufferError> {
        let fid = self.acquire_frame()?;
        let page_id = self.disk.allocate_page();
        self.frames[fid] = PoolFrame {
            page: Some(SlottedPage::new(page_id)),
            is_dirty: true,
            pin_count: 1,
        };
        self.page_table.insert(page_id, fid);
        self.replacer.pin(fid);
        Ok(page_id)
    }

    /// Nạp trang để đọc và tự động tăng `pin_count`.
    pub fn fetch_page(&mut self, page_id: u32) -> Result<&SlottedPage, BufferError> {
        let fid = self.resolve_frame(page_id, false)?;
        Ok(self.frames[fid]
            .page
            .as_ref()
            .expect("resolved frame contains page"))
    }

    /// Nạp trang để sửa đổi, tự động tăng `pin_count` và bật cờ bẩn.
    pub fn fetch_page_mut(&mut self, page_id: u32) -> Result<&mut SlottedPage, BufferError> {
        let fid = self.resolve_frame(page_id, true)?;
        Ok(self.frames[fid]
            .page
            .as_mut()
            .expect("resolved frame contains page"))
    }

    /// Giảm `pin_count` của trang; nếu về 0, đưa khung trở lại danh sách ứng viên LRU.
    pub fn unpin_page(&mut self, page_id: u32, is_dirty: bool) -> Result<usize, BufferError> {
        let Some(&fid) = self.page_table.get(&page_id) else {
            return Err(BufferError::PageNotFound(page_id));
        };
        if self.frames[fid].pin_count == 0 {
            return Err(BufferError::ZeroUnpin(page_id));
        }
        self.frames[fid].pin_count -= 1;
        self.frames[fid].is_dirty |= is_dirty;
        let remaining = self.frames[fid].pin_count;
        if remaining == 0 {
            self.replacer.unpin(fid);
        }
        Ok(remaining)
    }

    /// Ghi trang xuống đĩa nếu cờ bẩn đang bật và xóa cờ bẩn về `false`.
    pub fn flush_page(&mut self, page_id: u32) -> Result<bool, BufferError> {
        let Some(&fid) = self.page_table.get(&page_id) else {
            return Err(BufferError::PageNotFound(page_id));
        };
        if !self.frames[fid].is_dirty {
            return Ok(false);
        }
        let page = self.frames[fid]
            .page
            .as_ref()
            .expect("resident frame has page");
        self.disk.write_page(page_id, page.as_bytes())?;
        self.frames[fid].is_dirty = false;
        self.metrics.dirty_flushes += 1;
        Ok(true)
    }

    /// Đồng bộ toàn bộ các trang bẩn hiện có trong bộ đệm xuống đĩa theo thứ tự `page_id`.
    pub fn flush_all_pages(&mut self) -> Result<usize, BufferError> {
        let mut ids: Vec<u32> = self.page_table.keys().copied().collect();
        ids.sort_unstable();
        let mut flushed = 0usize;
        for id in ids {
            if self.flush_page(id)? {
                flushed += 1;
            }
        }
        Ok(flushed)
    }

    /// Giải phóng khung chứa trang khỏi bộ nhớ đệm (chỉ hợp lệ khi `pin_count == 0`).
    pub fn delete_page(&mut self, page_id: u32) -> Result<(), BufferError> {
        let Some(&fid) = self.page_table.get(&page_id) else {
            if !self.disk.page_exists(page_id) {
                return Err(BufferError::PageNotFound(page_id));
            }
            return Ok(());
        };
        let pin_count = self.frames[fid].pin_count;
        if pin_count > 0 {
            return Err(BufferError::PageAlreadyPinned { page_id, pin_count });
        }
        self.page_table.remove(&page_id);
        self.replacer.pin(fid);
        self.frames[fid] = PoolFrame {
            page: None,
            is_dirty: false,
            pin_count: 0,
        };
        self.free_list.push_back(fid);
        Ok(())
    }

    pub fn pin_count(&self, page_id: u32) -> Option<usize> {
        self.page_table
            .get(&page_id)
            .map(|&fid| self.frames[fid].pin_count)
    }

    pub fn is_dirty(&self, page_id: u32) -> Option<bool> {
        self.page_table
            .get(&page_id)
            .map(|&fid| self.frames[fid].is_dirty)
    }

    pub fn resident_page_count(&self) -> usize {
        self.page_table.len()
    }

    pub fn evictable_count(&self) -> usize {
        self.replacer.len()
    }

    pub fn metrics(&self) -> PoolMetrics {
        self.metrics
    }

    pub fn disk(&self) -> &D {
        &self.disk
    }
}

fn main() {
    println!("============================================================");
    println!("  KIẾN TRÚC TRANG SLOTTED-PAGE 4KB & BỘ QUẢN LÝ BUFFER POOL");
    println!("============================================================");

    // 1. Khảo sát SlottedPage: chèn, xóa bia mộ, cập nhật giữ nguyên RID, và nén trang
    let mut page_1 = SlottedPage::new(1);
    let rec_a = "Người dùng: Nguyễn Văn An - Hà Nội".as_bytes();
    let rec_b = "Người dùng: Trần Thị Bình - TP Hồ Chí Minh (VIP)".as_bytes();
    let rec_c = "Người dùng: Lê Hoàng Cường - Đà Nẵng".as_bytes();

    let slot_a = page_1.insert_record(rec_a).expect("chèn A");
    let slot_b = page_1.insert_record(rec_b).expect("chèn B");
    let slot_c = page_1.insert_record(rec_c).expect("chèn C");
    let rid_b = Rid::new(page_1.page_id, slot_b);
    println!(
        "[1] Chèn 3 bản ghi -> {}, slot_count={}, trống={}B",
        rid_b,
        page_1.slot_count(),
        page_1.contiguous_free_space()
    );

    // Xóa A (bia mộ) và cập nhật C dài hơn -> C vẫn giữ nguyên slot_c!
    page_1.delete_record(slot_a).expect("xóa A");
    let rec_c_longer =
        "Người dùng: Lê Hoàng Cường - Đà Nẵng (Đã nâng cấp hạng Kim Cương)".as_bytes();
    page_1
        .update_record(slot_c, rec_c_longer)
        .expect("cập nhật C");
    println!(
        "    Sau xóa slot {} & nâng cấp slot {}: sống={}, rác phân mảnh={}B",
        slot_a,
        slot_c,
        page_1.live_record_count(),
        page_1.fragmented_bytes()
    );

    let reclaimed = page_1.compact();
    let live_items: Vec<(u16, usize)> = page_1.iter_live().map(|(s, b)| (s, b.len())).collect();
    println!(
        "    Sau compact(): thu hồi {}B rác, bản ghi sống={:?}, free_ptr={}",
        reclaimed,
        live_items,
        page_1.free_space_pointer()
    );
    assert_eq!(page_1.read_record(slot_b), Some(rec_b));
    assert_eq!(page_1.read_record(slot_c), Some(rec_c_longer));

    // Kiểm chứng tái nạp từ byte thô
    let cloned = SlottedPage::from_bytes(*page_1.as_bytes()).expect("trang hợp lệ");
    assert_eq!(cloned.read_slot(slot_a).map(|s| s.is_deleted()), Some(true));

    // 2. Khảo sát BufferPool cơ bản (API tương thích bài học nền tảng)
    let mut basic_pool = BufferPool::new(2);
    basic_pool.put_page(cloned, true);
    basic_pool.put_page(SlottedPage::new(2), false);
    assert!(basic_pool.get_page(1).is_some());
    basic_pool.put_page(SlottedPage::new(3), false);
    println!(
        "\n[2] BufferPool cơ bản: đang giữ {} trang, clean_evictions={}, dirty_evictions={}",
        basic_pool.page_count(),
        basic_pool.clean_evictions(),
        basic_pool.dirty_evictions()
    );
    assert_eq!(basic_pool.is_dirty(1), Some(true));

    // 3. Khảo sát BufferPoolManager cấp hệ quản trị CSDL (pin_count + DiskStorage)
    let mut bpm = BufferPoolManager::new(2, InMemoryDisk::new()).expect("khởi tạo BPM");
    let p1 = bpm.new_page().expect("cấp p1");
    {
        let page = bpm.fetch_page_mut(p1).expect("lấy p1 mut");
        let sid = page
            .insert_with_compaction(b"order:1001:paid")
            .expect("ghi order");
        assert_eq!(sid, 0);
    }
    // Giải phóng 2 lần ghim (1 từ new_page, 1 từ fetch_page_mut)
    bpm.unpin_page(p1, false).expect("unpin 1");
    assert_eq!(bpm.is_dirty(p1), Some(true));
    assert_eq!(bpm.pin_count(p1), Some(1));
    bpm.unpin_page(p1, false).expect("unpin 2");
    assert_eq!(bpm.evictable_count(), 1);

    let p2 = bpm.new_page().expect("cấp p2");
    assert_eq!(bpm.resident_page_count(), 2);
    // p2 đang bị ghim (pin_count=1); p1 hết ghim -> p3 sẽ trục xuất p1 và ghi p1 xuống đĩa!
    let p3 = bpm.new_page().expect("cấp p3");
    bpm.unpin_page(p2, false).expect("unpin p2");
    bpm.unpin_page(p3, false).expect("unpin p3");
    bpm.flush_all_pages().expect("đồng bộ toàn bộ");

    // Nạp lại p1 từ đĩa và đọc lại dữ liệu bền vững
    {
        let reloaded = bpm.fetch_page(p1).expect("nạp lại p1");
        assert_eq!(reloaded.read_record(0), Some(&b"order:1001:paid"[..]));
    }
    bpm.unpin_page(p1, false).expect("unpin p1 đọc");
    bpm.delete_page(p3).expect("xóa p3 khỏi RAM");

    let stats = bpm.metrics();
    println!(
        "\n[3] BufferPoolManager: hits={}, misses={}, evictions={}, dirty_flushes={}, disk(r={}, w={}, pages={})",
        stats.hits,
        stats.misses,
        stats.evictions,
        stats.dirty_flushes,
        bpm.disk().reads(),
        bpm.disk().writes(),
        bpm.disk().page_count()
    );
    println!("============================================================");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_read_back() {
        let mut page = SlottedPage::new(7);
        let a = page.insert_record(b"alpha").unwrap();
        let b = page.insert_record(b"beta").unwrap();
        assert_eq!(page.read_record(a), Some(&b"alpha"[..]));
        assert_eq!(page.read_record(b), Some(&b"beta"[..]));
        assert_eq!(page.read_record(2), None);
        assert_eq!(page.free_space_pointer() as usize, PAGE_SIZE - 5 - 4);
    }

    #[test]
    fn exactly_39_records_of_100_bytes_fit() {
        let mut page = SlottedPage::new(1);
        let record = [0xABu8; 100];
        for i in 0..39 {
            assert_eq!(page.insert_record(&record), Some(i));
        }
        assert_eq!(page.insert_record(&record), None);
        assert_eq!(page.contiguous_free_space(), 32);
    }

    #[test]
    fn full_page_returns_none_instead_of_panicking() {
        let mut page = SlottedPage::new(1);
        let fill = PAGE_SIZE - 8 - 4 - 4;
        assert!(page.insert_record(&vec![1u8; fill]).is_some());
        assert!(page.insert_record(&[]).is_some());
        assert_eq!(page.insert_record(&[]), None);
        assert_eq!(page.insert_record(b"x"), None);
    }

    #[test]
    fn empty_live_record_is_distinguished_from_tombstone() {
        let mut page = SlottedPage::new(3);
        let s0 = page.insert_record(&[]).unwrap();
        let s1 = page.insert_record(b"live").unwrap();
        assert_eq!(page.read_record(s0), Some(&[][..]));
        assert_eq!(page.live_record_count(), 2);

        page.delete_record(s0).unwrap();
        assert_eq!(page.read_record(s0), None);
        assert_eq!(page.read_record(s1), Some(&b"live"[..]));
        assert_eq!(page.live_record_count(), 1);
    }

    #[test]
    fn oversized_record_is_rejected_with_typed_error() {
        let mut page = SlottedPage::new(1);
        assert_eq!(page.insert_record(&vec![0u8; 65_540]), None);
        assert_eq!(
            page.try_insert_record(&vec![0u8; SlottedPage::MAX_RECORD_SIZE + 1]),
            Err(PageError::RecordTooLarge {
                len: SlottedPage::MAX_RECORD_SIZE + 1,
                max: SlottedPage::MAX_RECORD_SIZE,
            })
        );
        assert_eq!(page.slot_count(), 0);
    }

    #[test]
    fn delete_and_slot_reuse_avoids_directory_bloat() {
        let mut page = SlottedPage::new(1);
        let s0 = page.insert_record(b"first-payload").unwrap();
        let s1 = page.insert_record(b"second-payload").unwrap();
        page.delete_record(s0).unwrap();
        assert_eq!(
            page.delete_record(s0),
            Err(PageError::SlotDeleted { slot_id: s0 })
        );
        assert_eq!(
            page.delete_record(99),
            Err(PageError::InvalidSlot {
                slot_id: 99,
                slot_count: 2
            })
        );

        let reused = page.insert_record(b"replacement").unwrap();
        assert_eq!(reused, s0);
        assert_eq!(page.slot_count(), 2);
        assert_eq!(page.read_record(s0), Some(&b"replacement"[..]));
        assert_eq!(page.read_record(s1), Some(&b"second-payload"[..]));
    }

    #[test]
    fn update_in_place_and_relocate_preserve_slot_id() {
        let mut page = SlottedPage::new(5);
        let s0 = page.insert_record(b"abcdefghij").unwrap(); // 10 bytes
        let ptr_before = page.free_space_pointer();

        // Co ngắn hơn -> ghi tại chỗ, không tiêu tốn vùng đáy mới
        page.update_record(s0, b"abc").unwrap();
        assert_eq!(page.free_space_pointer(), ptr_before);
        assert_eq!(page.read_record(s0), Some(&b"abc"[..]));
        assert_eq!(page.fragmented_bytes(), 7);

        // Nới dài hơn -> di dời trong trang, giữ nguyên s0
        page.update_record(s0, b"0123456789ABCDEF").unwrap();
        assert_eq!(page.read_record(s0), Some(&b"0123456789ABCDEF"[..]));
        assert_eq!(page.free_space_pointer(), ptr_before - 16);
        assert_eq!(page.fragmented_bytes(), 10);
    }

    #[test]
    fn compaction_reclaims_fragmentation_and_preserves_rids() {
        let mut page = SlottedPage::new(2);
        let s0 = page.insert_record(&[0x11u8; 1500]).unwrap();
        let s1 = page.insert_record(&[0x22u8; 1500]).unwrap();
        let s2 = page.insert_record(&[0x33u8; 1000]).unwrap();
        assert_eq!(page.slot_count(), 3);

        page.delete_record(s1).unwrap();
        assert_eq!(page.fragmented_bytes(), 1500);

        // Không còn đủ vùng trống liên tiếp cho 1400 byte, dù rác còn 1500 byte
        assert!(matches!(
            page.try_insert_record(&[0x44u8; 1400]),
            Err(PageError::PageFull { .. })
        ));

        // insert_with_compaction tự động dồn s0 và s2 rồi chèn vào khe s1 đã tái sử dụng
        let reused = page.insert_with_compaction(&[0x44u8; 1400]).unwrap();
        assert_eq!(reused, s1);
        assert_eq!(page.fragmented_bytes(), 0);
        assert_eq!(page.read_record(s0), Some(&[0x11u8; 1500][..]));
        assert_eq!(page.read_record(s1), Some(&[0x44u8; 1400][..]));
        assert_eq!(page.read_record(s2), Some(&[0x33u8; 1000][..]));
    }

    #[test]
    fn compact_on_clean_page_reclaims_zero_bytes() {
        let mut page = SlottedPage::new(9);
        page.insert_record(b"one").unwrap();
        page.insert_record(b"two").unwrap();
        assert_eq!(page.compact(), 0);
        assert_eq!(page.read_record(0), Some(&b"one"[..]));
        assert_eq!(page.read_record(1), Some(&b"two"[..]));
    }

    #[test]
    fn from_bytes_validates_corrupted_layouts() {
        let mut good = SlottedPage::new(42);
        good.insert_record(b"hello-page").unwrap();
        let parsed = SlottedPage::from_bytes(*good.as_bytes()).unwrap();
        assert_eq!(parsed.page_id, 42);
        assert_eq!(parsed.read_record(0), Some(&b"hello-page"[..]));

        // Lỗi 1: free_space_pointer > PAGE_SIZE
        let mut bad_ptr = *good.as_bytes();
        bad_ptr[6..8].copy_from_slice(&(PAGE_SIZE as u16 + 1).to_le_bytes());
        assert!(matches!(
            SlottedPage::from_bytes(bad_ptr),
            Err(PageError::CorruptedLayout(_))
        ));

        // Lỗi 2: slot_count lớn khiến directory chồng lấn vùng dữ liệu
        let mut overlap = *good.as_bytes();
        overlap[4..6].copy_from_slice(&2000u16.to_le_bytes());
        assert!(matches!(
            SlottedPage::from_bytes(overlap),
            Err(PageError::CorruptedLayout(_))
        ));

        // Lỗi 3: bản ghi vượt quá biên PAGE_SIZE
        let mut oob = *good.as_bytes();
        oob[10..12].copy_from_slice(&500u16.to_le_bytes());
        assert!(matches!(
            SlottedPage::from_bytes(oob),
            Err(PageError::CorruptedLayout(_))
        ));
    }

    #[test]
    fn basic_buffer_pool_lru_evicts_least_recently_used() {
        let mut pool = BufferPool::new(2);
        pool.put_page(SlottedPage::new(1), false);
        pool.put_page(SlottedPage::new(2), false);
        assert!(pool.get_page(1).is_some());
        pool.put_page(SlottedPage::new(3), false);
        assert!(pool.get_page(2).is_none());
        assert!(pool.get_page(1).is_some());
        assert!(pool.get_page(3).is_some());
        assert_eq!(pool.page_count(), 2);
        assert_eq!(pool.clean_evictions(), 1);
    }

    #[test]
    fn basic_buffer_pool_preserves_dirty_flag_and_zero_capacity_is_safe() {
        let mut pool = BufferPool::new(2);
        pool.put_page(SlottedPage::new(1), true);
        pool.put_page(SlottedPage::new(1), false);
        assert_eq!(pool.is_dirty(1), Some(true));

        let mut zero_pool = BufferPool::new(0);
        zero_pool.put_page(SlottedPage::new(1), true);
        assert_eq!(zero_pool.page_count(), 0);
    }

    #[test]
    fn lru_replacer_pins_unpins_and_evicts_in_fifo_recency_order() {
        let mut rep = LruReplacer::new();
        assert_eq!(rep.evict(), None);
        rep.unpin(0);
        rep.unpin(1);
        rep.unpin(2);
        assert_eq!(rep.len(), 3);

        rep.pin(1);
        assert_eq!(rep.len(), 2);
        assert_eq!(rep.evict(), Some(0));
        assert_eq!(rep.evict(), Some(2));
        assert!(rep.is_empty());
    }

    #[test]
    fn bpm_rejects_zero_capacity() {
        let res = BufferPoolManager::new(0, InMemoryDisk::new());
        assert!(matches!(res, Err(BufferError::ZeroCapacity)));
    }

    #[test]
    fn bpm_pinned_frames_cannot_be_evicted_and_return_all_frames_pinned() {
        let mut bpm = BufferPoolManager::new(2, InMemoryDisk::new()).unwrap();
        let p1 = bpm.new_page().unwrap();
        let p2 = bpm.new_page().unwrap();
        assert_eq!(bpm.pin_count(p1), Some(1));
        assert_eq!(bpm.pin_count(p2), Some(1));
        assert_eq!(bpm.evictable_count(), 0);

        let err = bpm.new_page().unwrap_err();
        assert_eq!(err, BufferError::AllFramesPinned { capacity: 2 });
        assert_eq!(bpm.disk().page_count(), 2);

        bpm.unpin_page(p1, false).unwrap();
        assert_eq!(bpm.evictable_count(), 1);
        let p3 = bpm.new_page().unwrap();
        assert_eq!(bpm.resident_page_count(), 2);
        assert_eq!(bpm.pin_count(p1), None);
        assert_eq!(bpm.pin_count(p2), Some(1));
        assert_eq!(bpm.pin_count(p3), Some(1));
    }

    #[test]
    fn bpm_dirty_page_flushes_to_disk_on_eviction_and_reloads_intact() {
        let mut bpm = BufferPoolManager::new(1, InMemoryDisk::new()).unwrap();
        let p1 = bpm.new_page().unwrap();
        {
            let page = bpm.fetch_page_mut(p1).unwrap();
            page.insert_record(b"persisted-tuple").unwrap();
        }
        // Unpin cả 2 lần với is_dirty=false; cờ bẩn từ fetch_page_mut vẫn phải được giữ!
        bpm.unpin_page(p1, false).unwrap();
        bpm.unpin_page(p1, false).unwrap();
        assert_eq!(bpm.is_dirty(p1), Some(true));

        // Cấp p2 buộc trục xuất p1 -> ghi đĩa 1 lần
        let p2 = bpm.new_page().unwrap();
        assert_eq!(bpm.disk().writes(), 1);
        bpm.unpin_page(p2, false).unwrap();

        // Nạp lại p1 từ đĩa -> dữ liệu phải còn nguyên vẹn
        let reloaded = bpm.fetch_page(p1).unwrap();
        assert_eq!(reloaded.read_record(0), Some(&b"persisted-tuple"[..]));
        assert_eq!(bpm.is_dirty(p1), Some(false));
        assert_eq!(bpm.disk().reads(), 1);
    }

    #[test]
    fn bpm_clean_eviction_skips_disk_write() {
        let mut bpm = BufferPoolManager::new(1, InMemoryDisk::new()).unwrap();
        let p1 = bpm.new_page().unwrap();
        bpm.unpin_page(p1, false).unwrap();
        assert!(bpm.flush_page(p1).unwrap());
        assert!(!bpm.flush_page(p1).unwrap()); // Gọi lần 2 không tốn ghi đĩa nữa
        assert_eq!(bpm.disk().writes(), 1);

        // Nạp p2 sạch rồi flush; sau đó trục xuất trang sạch không được ghi thêm xuống đĩa
        let _ = bpm.fetch_page(p1).unwrap();
        bpm.unpin_page(p1, false).unwrap();
        let p2 = bpm.new_page().unwrap();
        assert_eq!(bpm.disk().writes(), 1); // p1 sạch bị hủy trên RAM không ghi đĩa!
        bpm.unpin_page(p2, false).unwrap();
    }

    #[test]
    fn bpm_unpin_tracks_dirty_flag_monotonically_and_rejects_underflow() {
        let mut bpm = BufferPoolManager::new(2, InMemoryDisk::new()).unwrap();
        let p1 = bpm.new_page().unwrap();
        bpm.unpin_page(p1, false).unwrap();
        bpm.flush_page(p1).unwrap();
        assert_eq!(bpm.is_dirty(p1), Some(false));

        // Hai người cùng giữ trang: một người đánh dấu bẩn, người sau unpin sạch
        bpm.fetch_page(p1).unwrap();
        bpm.fetch_page(p1).unwrap();
        assert_eq!(bpm.unpin_page(p1, true).unwrap(), 1);
        assert_eq!(bpm.unpin_page(p1, false).unwrap(), 0);
        assert_eq!(bpm.is_dirty(p1), Some(true));

        assert_eq!(bpm.unpin_page(p1, false), Err(BufferError::ZeroUnpin(p1)));
        assert_eq!(
            bpm.unpin_page(999, false),
            Err(BufferError::PageNotFound(999))
        );
    }

    #[test]
    fn bpm_delete_page_refuses_pinned_and_frees_unpinned_frame() {
        let mut bpm = BufferPoolManager::new(1, InMemoryDisk::new()).unwrap();
        let p1 = bpm.new_page().unwrap();
        assert_eq!(
            bpm.delete_page(p1),
            Err(BufferError::PageAlreadyPinned {
                page_id: p1,
                pin_count: 1
            })
        );

        bpm.unpin_page(p1, false).unwrap();
        bpm.delete_page(p1).unwrap();
        assert_eq!(bpm.resident_page_count(), 0);
        assert_eq!(bpm.evictable_count(), 0);
        assert_eq!(bpm.delete_page(777), Err(BufferError::PageNotFound(777)));
    }

    #[test]
    fn bpm_flush_all_pages_clears_all_dirty_flags() {
        let mut bpm = BufferPoolManager::new(3, InMemoryDisk::new()).unwrap();
        let p1 = bpm.new_page().unwrap();
        let p2 = bpm.new_page().unwrap();
        let p3 = bpm.new_page().unwrap();
        for id in [p1, p2, p3] {
            bpm.unpin_page(id, true).unwrap();
        }
        assert_eq!(bpm.flush_all_pages().unwrap(), 3);
        assert_eq!(bpm.flush_all_pages().unwrap(), 0);
        for id in [p1, p2, p3] {
            assert_eq!(bpm.is_dirty(id), Some(false));
        }
    }

    #[test]
    fn bpm_missing_disk_page_does_not_evict_resident_frame() {
        let mut bpm = BufferPoolManager::new(1, InMemoryDisk::new()).unwrap();
        let p1 = bpm.new_page().unwrap();
        bpm.unpin_page(p1, false).unwrap();

        let res = bpm.fetch_page(9999);
        assert!(matches!(res, Err(BufferError::PageNotFound(9999))));
        assert_eq!(bpm.resident_page_count(), 1);
        assert_eq!(bpm.pin_count(p1), Some(0));
    }

    #[test]
    fn rid_display_and_ordering_work() {
        let r1 = Rid::new(1, 0);
        let r2 = Rid::new(1, 2);
        let r3 = Rid::new(2, 0);
        assert_eq!(r1.to_string(), "RID(1:0)");
        assert!(r1 < r2 && r2 < r3);
    }

    #[test]
    fn update_record_error_cases_leave_old_data_intact() {
        let mut page = SlottedPage::new(11);
        let s0 = page.insert_record(&[0xAAu8; 3900]).unwrap();
        // Không đủ chỗ để nới dài từ 3900 lên 4000 byte
        assert!(matches!(
            page.update_record(s0, &[0xBBu8; 4000]),
            Err(PageError::PageFull { .. })
        ));
        // Bản ghi cũ phải còn nguyên vẹn hoàn toàn
        assert_eq!(page.read_record(s0), Some(&[0xAAu8; 3900][..]));

        assert!(matches!(
            page.update_record(s0, &[0u8; SlottedPage::MAX_RECORD_SIZE + 1]),
            Err(PageError::RecordTooLarge { .. })
        ));
        assert_eq!(
            page.update_record(42, b"x"),
            Err(PageError::InvalidSlot {
                slot_id: 42,
                slot_count: 1
            })
        );
        page.delete_record(s0).unwrap();
        assert_eq!(
            page.update_record(s0, b"x"),
            Err(PageError::SlotDeleted { slot_id: s0 })
        );
    }

    #[test]
    fn iter_live_skips_deleted_slots() {
        let mut page = SlottedPage::new(12);
        let s0 = page.insert_record(b"r0").unwrap();
        let s1 = page.insert_record(b"r1").unwrap();
        let s2 = page.insert_record(b"r2").unwrap();
        page.delete_record(s1).unwrap();

        let live: Vec<(u16, &[u8])> = page.iter_live().collect();
        assert_eq!(live, vec![(s0, &b"r0"[..]), (s2, &b"r2"[..])]);
    }

    #[test]
    fn bpm_lru_evicts_least_recently_used_unpinned_page() {
        let mut bpm = BufferPoolManager::new(2, InMemoryDisk::new()).unwrap();
        let p1 = bpm.new_page().unwrap();
        let p2 = bpm.new_page().unwrap();
        bpm.unpin_page(p1, false).unwrap();
        bpm.unpin_page(p2, false).unwrap();

        // Đọc lại p1 rồi nhả ghim -> p1 nóng trở lại, p2 thành nạn nhân LRU
        assert!(bpm.fetch_page(p1).is_ok());
        bpm.unpin_page(p1, false).unwrap();

        let p3 = bpm.new_page().unwrap();
        bpm.unpin_page(p3, false).unwrap();

        assert_eq!(bpm.pin_count(p2), None); // p2 đã bị trục xuất
        assert_eq!(bpm.pin_count(p1), Some(0));
        assert_eq!(bpm.pin_count(p3), Some(0));
    }
}
