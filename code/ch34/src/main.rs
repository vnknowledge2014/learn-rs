#![forbid(unsafe_code)]

//! Chương 34: Nhật ký ghi trước WAL & Động cơ lưu trữ hiện đại LSM-Tree
//! (Write-Ahead Logging, MemTable, Bloom Filter, SSTable với Sparse Index,
//! K-Way Merge Compaction và Sổ mục lục MANIFEST nguyên tử).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Nhãn ma thuật đầu tệp WAL (`LW34`).
pub const WAL_MAGIC: [u8; 4] = *b"LW34";
/// Nhãn ma thuật cuối tệp SSTable (`LS34`).
pub const SST_MAGIC: [u8; 4] = *b"LS34";
/// Nhãn ma thuật tệp sổ mục lục (`LM34`).
pub const MANIFEST_MAGIC: [u8; 4] = *b"LM34";
/// Phiên bản định dạng nhị phân hiện hành.
pub const FORMAT_VERSION: u16 = 1;

/// Kích thước tiêu đề tệp WAL (4B magic + 2B version + 2B flags).
pub const WAL_HEADER_SIZE: usize = 8;
/// Kích thước phần đầu cố định của mỗi bản ghi WAL (8B seq + 1B op + 4B klen + 4B vlen).
pub const WAL_RECORD_PREFIX_SIZE: usize = 17;
/// Tổng phần khung ngoài key/value của mỗi bản ghi WAL (17B prefix + 4B CRC32).
pub const WAL_RECORD_OVERHEAD: usize = WAL_RECORD_PREFIX_SIZE + 4;
/// Kích thước phần đuôi cố định của mỗi tệp SSTable (32 byte).
pub const SST_FOOTER_SIZE: usize = 32;

/// Giới hạn khóa tối đa (1 MiB) để chặn bẫy cấp phát OOM khi tệp bị hỏng.
pub const MAX_KEY_BYTES: usize = 1024 * 1024;
/// Giới hạn giá trị tối đa (16 MiB) để chặn bẫy cấp phát OOM khi tệp bị hỏng.
pub const MAX_VALUE_BYTES: usize = 16 * 1024 * 1024;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

const fn build_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32_TABLE: [u32; 256] = build_crc32_table();

fn crc32_feed(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        let idx = ((crc ^ u32::from(b)) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32_TABLE[idx];
    }
    crc
}

/// Tính tổng kiểm tra CRC32 chuẩn IEEE 802.3 (`0xEDB88320`).
pub fn crc32_ieee(data: &[u8]) -> u32 {
    !crc32_feed(0xFFFF_FFFF, data)
}

fn read_array<const N: usize>(data: &[u8], start: usize) -> io::Result<[u8; N]> {
    let end = start
        .checked_add(N)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Tràn chỉ số byte"))?;
    let slice = data
        .get(start..end)
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "Không đủ byte để giải mã"))?;
    slice
        .try_into()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Độ dài lát cắt không khớp"))
}

fn read_u16_at(data: &[u8], pos: &mut usize) -> io::Result<u16> {
    let v = u16::from_le_bytes(read_array::<2>(data, *pos)?);
    *pos += 2;
    Ok(v)
}

fn read_u32_at(data: &[u8], pos: &mut usize) -> io::Result<u32> {
    let v = u32::from_le_bytes(read_array::<4>(data, *pos)?);
    *pos += 4;
    Ok(v)
}

fn read_u64_at(data: &[u8], pos: &mut usize) -> io::Result<u64> {
    let v = u64::from_le_bytes(read_array::<8>(data, *pos)?);
    *pos += 8;
    Ok(v)
}

fn read_len_prefixed_str(data: &[u8], pos: &mut usize, max_len: usize) -> io::Result<String> {
    let len = usize::try_from(read_u32_at(data, pos)?)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Độ dài chuỗi vượt usize"))?;
    if len > max_len {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Chuỗi dài {len} byte vượt giới hạn {max_len}"),
        ));
    }
    let end = pos
        .checked_add(len)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Tràn chỉ số chuỗi"))?;
    let slice = data
        .get(*pos..end)
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "Thiếu dữ liệu chuỗi"))?;
    let s = std::str::from_utf8(slice)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
        .to_owned();
    *pos = end;
    Ok(s)
}

#[cfg(unix)]
fn sync_parent_dir(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let dir = File::open(parent)?;
        if let Err(e) = dir.sync_all()
            && !matches!(
                e.kind(),
                io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported
            )
        {
            return Err(e);
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn sync_parent_dir(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// Tạo đường dẫn thư mục tạm duy nhất theo PID tiến trình và bộ đếm nguyên tử.
pub fn unique_temp_dir(tag: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "learn_rs_ch34_{}_{}_{}",
        std::process::id(),
        seq,
        tag
    ))
}

fn write_atomic_file(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data");
    let tmp_path = target.with_file_name(format!(".{file_name}.{seq}.tmp"));
    let _ = fs::remove_file(&tmp_path);

    {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }

    fs::rename(&tmp_path, target)?;
    sync_parent_dir(target)?;
    Ok(())
}

// ============================================================================
// TẦNG 1: NHẬT KÝ GHI TRƯỚC WAL NHỊ PHÂN CÓ KHUNG CRC32 & KHÔI PHỤC ĐUÔI RÁCH
// ============================================================================

/// Loại thao tác lưu trong bản ghi WAL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum WalOp {
    Put = 1,
    Delete = 2,
}

impl WalOp {
    fn from_byte(b: u8) -> io::Result<Self> {
        match b {
            1 => Ok(Self::Put),
            2 => Ok(Self::Delete),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Mã lệnh WAL không hợp lệ: 0x{b:02X}"),
            )),
        }
    }
}

/// Một bản ghi nhật ký ghi trước WAL có số thứ tự đơn điệu `seq`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalRecord {
    pub seq: u64,
    pub op: WalOp,
    pub key: String,
    pub value: String,
}

impl WalRecord {
    /// Tạo bản ghi ghi/cập nhật khóa.
    pub fn put(seq: u64, key: &str, value: &str) -> Self {
        Self {
            seq,
            op: WalOp::Put,
            key: key.to_string(),
            value: value.to_string(),
        }
    }

    /// Tạo bản ghi xóa mềm (bia mộ - tombstone).
    pub fn delete(seq: u64, key: &str) -> Self {
        Self {
            seq,
            op: WalOp::Delete,
            key: key.to_string(),
            value: String::new(),
        }
    }

    fn validate(&self) -> io::Result<(u32, u32)> {
        if self.key.len() > MAX_KEY_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Khóa vượt giới hạn {} byte", MAX_KEY_BYTES),
            ));
        }
        if self.value.len() > MAX_VALUE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Giá trị vượt giới hạn {} byte", MAX_VALUE_BYTES),
            ));
        }
        let klen = u32::try_from(self.key.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Độ dài khóa vượt u32"))?;
        let vlen = u32::try_from(self.value.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Độ dài giá trị vượt u32"))?;
        Ok((klen, vlen))
    }

    fn encode_into(&self, out: &mut Vec<u8>) -> io::Result<()> {
        let (klen, vlen) = self.validate()?;
        let start = out.len();
        out.reserve(WAL_RECORD_OVERHEAD + self.key.len() + self.value.len());
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.push(self.op as u8);
        out.extend_from_slice(&klen.to_le_bytes());
        out.extend_from_slice(&vlen.to_le_bytes());
        out.extend_from_slice(self.key.as_bytes());
        out.extend_from_slice(self.value.as_bytes());
        let crc = crc32_ieee(&out[start..]);
        out.extend_from_slice(&crc.to_le_bytes());
        Ok(())
    }
}

/// Chính sách đồng bộ hóa xuống thiết bị lưu trữ của WAL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncPolicy {
    /// Gọi `sync_data()` (`fdatasync`) sau mỗi lần ghi — chuẩn sản xuất cân bằng bền vững và tốc độ.
    SyncDataOnWrite,
    /// Gọi `sync_all()` (`fsync`) sau mỗi lần ghi — đẩy cả siêu dữ liệu inode.
    SyncAllOnWrite,
    /// Chỉ ghi xuống OS Page Cache, chờ gọi `sync()` tường minh (hoặc gom nhóm).
    Buffered,
}

/// Báo cáo kết quả phục hồi WAL khi mở lại động cơ lưu trữ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WalRecoveryReport {
    pub replayed_records: usize,
    pub valid_bytes: u64,
    pub truncated_tail_bytes: u64,
}

/// Tệp nhật ký ghi trước WAL nhị phân bảo vệ bằng CRC32.
pub struct WalLog {
    file: File,
    path: PathBuf,
    sync_policy: SyncPolicy,
}

impl WalLog {
    /// Mở tệp WAL hiện có hoặc tạo mới với tiêu đề `LW34`, đồng thời cắt bỏ đuôi bị ghi rách (nếu có).
    pub fn open(
        path: &Path,
        sync_policy: SyncPolicy,
    ) -> io::Result<(Self, Vec<WalRecord>, WalRecoveryReport)> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;

        let file_len = file.seek(SeekFrom::End(0))?;
        if file_len == 0 {
            let mut header = [0u8; WAL_HEADER_SIZE];
            header[0..4].copy_from_slice(&WAL_MAGIC);
            header[4..6].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
            header[6..8].copy_from_slice(&0u16.to_le_bytes());
            file.write_all(&header)?;
            file.sync_all()?;
            sync_parent_dir(path)?;
            let report = WalRecoveryReport {
                replayed_records: 0,
                valid_bytes: WAL_HEADER_SIZE as u64,
                truncated_tail_bytes: 0,
            };
            return Ok((
                Self {
                    file,
                    path: path.to_path_buf(),
                    sync_policy,
                },
                Vec::new(),
                report,
            ));
        }

        if file_len < WAL_HEADER_SIZE as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Tiêu đề tệp WAL bị cắt cụt dưới 8 byte",
            ));
        }

        file.seek(SeekFrom::Start(0))?;
        let mut header = [0u8; WAL_HEADER_SIZE];
        file.read_exact(&mut header)?;
        if header[0..4] != WAL_MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Nhãn ma thuật tệp WAL không khớp LW34",
            ));
        }
        let version = u16::from_le_bytes([header[4], header[5]]);
        if version != FORMAT_VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Phiên bản WAL không được hỗ trợ: {version}"),
            ));
        }

        let mut records = Vec::new();
        let mut valid_end_offset = WAL_HEADER_SIZE as u64;
        {
            let mut reader = BufReader::with_capacity(8192, &mut file);
            loop {
                let remaining = file_len - valid_end_offset;
                if remaining == 0 {
                    break;
                }
                if remaining < WAL_RECORD_OVERHEAD as u64 {
                    // Đuôi tệp không đủ kích thước tối thiểu của một bản ghi -> ghi rách khi sập nguồn.
                    break;
                }

                let mut prefix = [0u8; WAL_RECORD_PREFIX_SIZE];
                reader.read_exact(&mut prefix)?;
                let seq = u64::from_le_bytes(read_array::<8>(&prefix, 0)?);
                let op_byte = prefix[8];
                let klen = u32::from_le_bytes(read_array::<4>(&prefix, 9)?) as usize;
                let vlen = u32::from_le_bytes(read_array::<4>(&prefix, 13)?) as usize;

                let frame_len = (WAL_RECORD_OVERHEAD as u64)
                    .saturating_add(klen as u64)
                    .saturating_add(vlen as u64);
                if frame_len > remaining {
                    // Bản ghi cuối vượt quá phần còn lại của tệp -> ghi rách giữa chừng, cắt bỏ.
                    break;
                }
                if klen > MAX_KEY_BYTES || vlen > MAX_VALUE_BYTES {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Độ dài bản ghi WAL vượt ngưỡng an toàn",
                    ));
                }

                let mut key_buf = vec![0u8; klen];
                reader.read_exact(&mut key_buf)?;
                let mut val_buf = vec![0u8; vlen];
                reader.read_exact(&mut val_buf)?;
                let mut crc_bytes = [0u8; 4];
                reader.read_exact(&mut crc_bytes)?;
                let expected_crc = u32::from_le_bytes(crc_bytes);

                let crc = crc32_feed(0xFFFF_FFFF, &prefix);
                let crc = crc32_feed(crc, &key_buf);
                let actual_crc = !crc32_feed(crc, &val_buf);
                if actual_crc != expected_crc {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "Sai checksum CRC32 tại bản ghi WAL offset {valid_end_offset}: kỳ vọng 0x{expected_crc:08X}, thực tế 0x{actual_crc:08X}"
                        ),
                    ));
                }

                let op = WalOp::from_byte(op_byte)?;
                let key = String::from_utf8(key_buf)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
                let value = String::from_utf8(val_buf)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;

                records.push(WalRecord {
                    seq,
                    op,
                    key,
                    value,
                });
                valid_end_offset += frame_len;
            }
        }

        let truncated_tail_bytes = file_len - valid_end_offset;
        if truncated_tail_bytes > 0 {
            file.set_len(valid_end_offset)?;
            file.sync_all()?;
        }
        file.seek(SeekFrom::Start(valid_end_offset))?;

        let report = WalRecoveryReport {
            replayed_records: records.len(),
            valid_bytes: valid_end_offset,
            truncated_tail_bytes,
        };
        Ok((
            Self {
                file,
                path: path.to_path_buf(),
                sync_policy,
            },
            records,
            report,
        ))
    }

    fn apply_sync_policy(&self) -> io::Result<bool> {
        match self.sync_policy {
            SyncPolicy::SyncDataOnWrite => {
                self.file.sync_data()?;
                Ok(true)
            }
            SyncPolicy::SyncAllOnWrite => {
                self.file.sync_all()?;
                Ok(true)
            }
            SyncPolicy::Buffered => Ok(false),
        }
    }

    /// Ghi nối đuôi một bản ghi WAL và đồng bộ theo `SyncPolicy`.
    pub fn append(&mut self, record: &WalRecord) -> io::Result<bool> {
        let mut buf =
            Vec::with_capacity(WAL_RECORD_OVERHEAD + record.key.len() + record.value.len());
        record.encode_into(&mut buf)?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.write_all(&buf)?;
        self.apply_sync_policy()
    }

    /// Gom nhóm một bó bản ghi vào `BufWriter` rồi `flush()` + đồng bộ một lần (Group Commit).
    pub fn append_batch(&mut self, records: &[WalRecord]) -> io::Result<bool> {
        if records.is_empty() {
            return Ok(false);
        }
        let mut buf = Vec::new();
        for rec in records {
            rec.encode_into(&mut buf)?;
        }
        self.file.seek(SeekFrom::End(0))?;
        {
            let mut writer = BufWriter::with_capacity(8192, &mut self.file);
            writer.write_all(&buf)?;
            writer.flush()?;
        }
        self.apply_sync_policy()
    }

    /// Chủ động ép dữ liệu WAL từ Page Cache xuống đĩa (hữu ích khi dùng `SyncPolicy::Buffered`).
    pub fn sync(&self) -> io::Result<()> {
        match self.sync_policy {
            SyncPolicy::SyncAllOnWrite => self.file.sync_all(),
            SyncPolicy::SyncDataOnWrite | SyncPolicy::Buffered => self.file.sync_data(),
        }
    }

    /// Xóa trắng nhật ký về ngay sau tiêu đề 8 byte sau khi MemTable đã xả an toàn xuống SSTable.
    pub fn reset(&mut self) -> io::Result<()> {
        self.file.set_len(WAL_HEADER_SIZE as u64)?;
        self.file.seek(SeekFrom::Start(WAL_HEADER_SIZE as u64))?;
        self.file.sync_all()
    }

    /// Trả về kích thước hiện tại của tệp WAL trên đĩa.
    pub fn file_len(&mut self) -> io::Result<u64> {
        self.file.seek(SeekFrom::End(0))
    }

    /// Đường dẫn tới tệp WAL.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

// ============================================================================
// TẦNG 2: BỘ NHỚ ĐỆM SẮP XẾP MEMTABLE CÓ HỖ TRỢ BIA MỘ (TOMBSTONE)
// ============================================================================

/// Giá trị gắn số thứ tự phiên bản trong MemTable và SSTable.
/// `value == None` biểu diễn bia mộ (Tombstone) đánh dấu khóa đã bị xóa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueEntry {
    pub seq: u64,
    pub value: Option<String>,
}

/// Bộ nhớ đệm RAM tự sắp xếp dựa trên `BTreeMap`.
#[derive(Debug, Default)]
pub struct MemTable {
    entries: BTreeMap<String, ValueEntry>,
    approx_bytes: usize,
    tombstones: usize,
}

impl MemTable {
    /// Khởi tạo MemTable rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    fn upsert(&mut self, key: String, seq: u64, value: Option<String>) {
        let new_val_len = value.as_ref().map_or(0, String::len);
        if value.is_none() {
            self.tombstones += 1;
        }
        match self.entries.get_mut(&key) {
            Some(existing) => {
                if existing.value.is_none() {
                    self.tombstones -= 1;
                }
                let old_val_len = existing.value.as_ref().map_or(0, String::len);
                self.approx_bytes = self.approx_bytes - old_val_len + new_val_len;
                existing.seq = seq;
                existing.value = value;
            }
            None => {
                self.approx_bytes += key.len() + new_val_len + 16;
                self.entries.insert(key, ValueEntry { seq, value });
            }
        }
    }

    /// Ghi hoặc ghi đè một cặp khóa-giá trị.
    pub fn put(&mut self, seq: u64, key: &str, value: &str) {
        self.upsert(key.to_string(), seq, Some(value.to_string()));
    }

    /// Đánh dấu xóa khóa bằng bia mộ (`value = None`) để che khuất bản cũ trong các SSTable.
    pub fn delete(&mut self, seq: u64, key: &str) {
        self.upsert(key.to_string(), seq, None);
    }

    /// Tra cứu khóa trên RAM theo $O(\log N)$.
    pub fn get(&self, key: &str) -> Option<&ValueEntry> {
        self.entries.get(key)
    }

    /// Tổng số khóa (gồm cả bia mộ) đang giữ trong MemTable.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Trả về `true` nếu MemTable đang trống.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Ước lượng dung lượng bộ nhớ của MemTable tính bằng byte.
    pub fn approx_bytes(&self) -> usize {
        self.approx_bytes
    }

    /// Số lượng bia mộ đang nằm trong MemTable.
    pub fn tombstone_count(&self) -> usize {
        self.tombstones
    }

    /// Duyệt toàn bộ mục trong MemTable theo thứ tự khóa tăng dần.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &ValueEntry)> {
        self.entries.iter()
    }

    /// Duyệt theo dải `[start, end]` bao gồm hai đầu.
    pub fn range(&self, start: &str, end: &str) -> impl Iterator<Item = (&String, &ValueEntry)> {
        self.entries.range(start.to_string()..=end.to_string())
    }

    /// Xóa toàn bộ dữ liệu trên RAM sau khi đã xả xuống SSTable.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.approx_bytes = 0;
        self.tombstones = 0;
    }
}

// ============================================================================
// TẦNG 3: BỘ LỌC BLOOM TẤT ĐỊNH (DOUBLE HASHING KIRSCH-MITZENMACHER)
// ============================================================================

fn hash_pair_64(key: &[u8]) -> (u64, u64) {
    // FNV-1a 64-bit làm hàm băm thứ nhất
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in key {
        h1 ^= u64::from(b);
        h1 = h1.wrapping_mul(0x0100_0000_01b3);
    }
    // SplitMix64 từ bản xoay bit + trộn chiều dài làm hàm băm thứ hai độc lập
    let mut z = h1.rotate_left(31) ^ (key.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let h2 = (z ^ (z >> 31)) | 1; // Đảm bảo luôn lẻ, tránh bước nhảy bằng 0
    (h1, h2)
}

/// Bộ lọc Bloom nhỏ gọn ngăn các lượt đọc đĩa thừa cho khóa không tồn tại trong SSTable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BloomFilter {
    bits: Vec<u8>,
    num_bits: u32,
    num_hashes: u8,
}

impl BloomFilter {
    /// Xây dựng bộ lọc Bloom từ tập khóa đã biết và số bit mỗi khóa (`bits_per_key`).
    pub fn from_keys<'a, I>(keys: I, bits_per_key: usize) -> Self
    where
        I: Iterator<Item = &'a str>,
    {
        let collected: Vec<&'a str> = keys.collect();
        let bpk = bits_per_key.max(4);
        let raw_bits = collected.len().saturating_mul(bpk).max(64);
        let num_bits = u32::try_from(raw_bits).unwrap_or(u32::MAX - 8);
        let byte_len = (num_bits as usize).div_ceil(8);
        let num_hashes = ((bpk as f64) * std::f64::consts::LN_2)
            .round()
            .clamp(1.0, 16.0) as u8;

        let mut filter = Self {
            bits: vec![0u8; byte_len],
            num_bits,
            num_hashes,
        };
        for key in collected {
            filter.insert(key);
        }
        filter
    }

    fn insert(&mut self, key: &str) {
        let (h1, h2) = hash_pair_64(key.as_bytes());
        let m = u64::from(self.num_bits);
        for i in 0..u64::from(self.num_hashes) {
            let bit_idx = (h1.wrapping_add(i.wrapping_mul(h2))) % m;
            let byte_idx = (bit_idx / 8) as usize;
            let bit_off = (bit_idx % 8) as u8;
            self.bits[byte_idx] |= 1u8 << bit_off;
        }
    }

    /// Trả về `false` nếu **chắc chắn 100%** khóa không tồn tại; `true` nếu có thể tồn tại.
    pub fn may_contain(&self, key: &str) -> bool {
        let (h1, h2) = hash_pair_64(key.as_bytes());
        let m = u64::from(self.num_bits);
        for i in 0..u64::from(self.num_hashes) {
            let bit_idx = (h1.wrapping_add(i.wrapping_mul(h2))) % m;
            let byte_idx = (bit_idx / 8) as usize;
            let bit_off = (bit_idx % 8) as u8;
            if (self.bits[byte_idx] & (1u8 << bit_off)) == 0 {
                return false;
            }
        }
        true
    }

    /// Số bit của mảng lọc.
    pub fn bit_len(&self) -> u32 {
        self.num_bits
    }

    /// Số hàm băm `k` sử dụng.
    pub fn hash_count(&self) -> u8 {
        self.num_hashes
    }

    /// Tuần tự hóa bộ lọc Bloom để gắn vào cuối tệp SSTable.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(5 + self.bits.len());
        out.extend_from_slice(&self.num_bits.to_le_bytes());
        out.push(self.num_hashes);
        out.extend_from_slice(&self.bits);
        out
    }

    /// Giải mã bộ lọc Bloom từ mảng byte đã đọc trên đĩa.
    pub fn decode(data: &[u8]) -> io::Result<Self> {
        if data.len() < 5 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Khối Bloom Filter quá ngắn",
            ));
        }
        let num_bits = u32::from_le_bytes(read_array::<4>(data, 0)?);
        let num_hashes = data[4];
        if num_bits == 0 || num_hashes == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Tham số Bloom Filter bằng 0 không hợp lệ",
            ));
        }
        let expected_bytes = (num_bits as usize).div_ceil(8);
        if data.len() != 5 + expected_bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Kích thước bitset Bloom Filter không khớp",
            ));
        }
        Ok(Self {
            bits: data[5..].to_vec(),
            num_bits,
            num_hashes,
        })
    }
}

// ============================================================================
// TẦNG 4: BẢNG CHUỖI SẮP XẾP SSTABLE BẤT BIẾN, CHỈ MỤC THƯA & FOOTER CRC32
// ============================================================================

/// Một mục trong chỉ mục thưa giữ khóa đại diện và offset bắt đầu khối trên đĩa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SparseIndexEntry {
    pub key: String,
    pub offset: u64,
}

fn encode_sst_entry(key: &str, entry: &ValueEntry, out: &mut Vec<u8>) -> io::Result<()> {
    if key.len() > MAX_KEY_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Khóa SSTable vượt giới hạn",
        ));
    }
    let val_str = entry.value.as_deref().unwrap_or("");
    if val_str.len() > MAX_VALUE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Giá trị SSTable vượt giới hạn",
        ));
    }
    let klen = u32::try_from(key.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Độ dài khóa vượt u32"))?;
    let vlen = u32::try_from(val_str.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Độ dài giá trị vượt u32"))?;

    out.clear();
    out.reserve(17 + key.len() + val_str.len());
    out.extend_from_slice(&entry.seq.to_le_bytes());
    out.push(u8::from(entry.value.is_none())); // 1 = Tombstone, 0 = Live
    out.extend_from_slice(&klen.to_le_bytes());
    out.extend_from_slice(&vlen.to_le_bytes());
    out.extend_from_slice(key.as_bytes());
    out.extend_from_slice(val_str.as_bytes());
    Ok(())
}

fn parse_sst_header(head: &[u8]) -> io::Result<(u64, bool, usize, usize)> {
    if head.len() < 17 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Thiếu header bản ghi SSTable",
        ));
    }
    let seq = u64::from_le_bytes(read_array::<8>(head, 0)?);
    let tombstone = head[8];
    let is_tombstone = match tombstone {
        0 => false,
        1 => true,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Cờ tombstone SSTable không hợp lệ: {tombstone}"),
            ));
        }
    };
    let klen = u32::from_le_bytes(read_array::<4>(head, 9)?) as usize;
    let vlen = u32::from_le_bytes(read_array::<4>(head, 13)?) as usize;
    if klen > MAX_KEY_BYTES || vlen > MAX_VALUE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Độ dài bản ghi SSTable vượt giới hạn an toàn",
        ));
    }
    Ok((seq, is_tombstone, klen, vlen))
}

fn decode_sst_entry(data: &[u8], pos: &mut usize) -> io::Result<(String, ValueEntry)> {
    let header_slice = data.get(*pos..).ok_or_else(|| {
        io::Error::new(io::ErrorKind::UnexpectedEof, "Thiếu header bản ghi SSTable")
    })?;
    let (seq, is_tombstone, klen, vlen) = parse_sst_header(header_slice)?;
    *pos += 17;

    let key_end = pos
        .checked_add(klen)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Tràn chỉ số khóa"))?;
    let key_slice = data
        .get(*pos..key_end)
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "Thiếu dữ liệu khóa"))?;
    let key = std::str::from_utf8(key_slice)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
        .to_owned();
    *pos = key_end;

    let val_end = pos
        .checked_add(vlen)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Tràn chỉ số giá trị"))?;
    let val_slice = data
        .get(*pos..val_end)
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "Thiếu dữ liệu giá trị"))?;
    let val = std::str::from_utf8(val_slice)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
        .to_owned();
    *pos = val_end;

    let value = if is_tombstone { None } else { Some(val) };
    Ok((key, ValueEntry { seq, value }))
}

/// Bộ dựng tệp SSTable bất biến tuần tự, bảo đảm khóa tăng dần và ghi thay thế nguyên tử.
pub struct SsTableBuilder {
    tmp_path: PathBuf,
    writer: BufWriter<File>,
    current_offset: u64,
    entry_count: u32,
    index_interval: usize,
    bits_per_key: usize,
    min_key: Option<String>,
    last_key: Option<String>,
    sparse_index: Vec<SparseIndexEntry>,
    keys_for_bloom: Vec<String>,
    body_crc: u32,
    scratch: Vec<u8>,
}

impl SsTableBuilder {
    /// Tạo tệp SSTable tạm trong cùng thư mục để chuẩn bị ghi tuần tự các khóa đã sắp xếp.
    pub fn create(
        final_path: &Path,
        index_interval: usize,
        bits_per_key: usize,
    ) -> io::Result<Self> {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let name = final_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("sst");
        let tmp_path = final_path.with_file_name(format!(".{name}.{seq}.tmp"));
        let _ = fs::remove_file(&tmp_path);

        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;

        Ok(Self {
            tmp_path,
            writer: BufWriter::with_capacity(8192, file),
            current_offset: 0,
            entry_count: 0,
            index_interval: index_interval.max(1),
            bits_per_key,
            min_key: None,
            last_key: None,
            sparse_index: Vec::new(),
            keys_for_bloom: Vec::new(),
            body_crc: 0xFFFF_FFFF,
            scratch: Vec::new(),
        })
    }

    /// Nối một cặp khóa-giá trị (hoặc bia mộ) theo thứ tự khóa tăng dần nghiêm ngặt.
    pub fn add(&mut self, key: &str, entry: &ValueEntry) -> io::Result<()> {
        if let Some(prev) = &self.last_key
            && key <= prev.as_str()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Khóa SSTable phải tăng dần nghiêm ngặt: '{key}' <= '{prev}'"),
            ));
        }

        if (self.entry_count as usize).is_multiple_of(self.index_interval) {
            self.sparse_index.push(SparseIndexEntry {
                key: key.to_string(),
                offset: self.current_offset,
            });
        }
        if self.min_key.is_none() {
            self.min_key = Some(key.to_string());
        }
        self.last_key = Some(key.to_string());
        self.keys_for_bloom.push(key.to_string());

        encode_sst_entry(key, entry, &mut self.scratch)?;
        self.body_crc = crc32_feed(self.body_crc, &self.scratch);
        self.writer.write_all(&self.scratch)?;
        self.current_offset += self.scratch.len() as u64;
        self.entry_count = self
            .entry_count
            .checked_add(1)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Số lượng khóa vượt u32"))?;
        Ok(())
    }

    /// Số bản ghi đã thêm vào bộ dựng.
    pub fn len(&self) -> u32 {
        self.entry_count
    }

    /// Trả về `true` nếu chưa có bản ghi nào được thêm vào bộ dựng.
    pub fn is_empty(&self) -> bool {
        self.entry_count == 0
    }

    /// Hoàn tất phần chỉ mục thưa, bộ lọc Bloom, Footer 32B CRC32 và đổi tên nguyên tử sang `final_path`.
    pub fn finish(mut self, final_path: &Path) -> io::Result<()> {
        if self.entry_count == 0 {
            let _ = fs::remove_file(&self.tmp_path);
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Không thể tạo SSTable rỗng",
            ));
        }

        let min_key = self.min_key.as_deref().unwrap_or("");
        let max_key = self.last_key.as_deref().unwrap_or("");

        // 1. Ghi vùng Chỉ mục Thưa + biên khóa [min_key, max_key]
        let index_offset = self.current_offset;
        let mut index_buf = Vec::new();
        index_buf.extend_from_slice(&(min_key.len() as u32).to_le_bytes());
        index_buf.extend_from_slice(min_key.as_bytes());
        index_buf.extend_from_slice(&(max_key.len() as u32).to_le_bytes());
        index_buf.extend_from_slice(max_key.as_bytes());
        index_buf.extend_from_slice(&(self.sparse_index.len() as u32).to_le_bytes());
        for entry in &self.sparse_index {
            index_buf.extend_from_slice(&(entry.key.len() as u32).to_le_bytes());
            index_buf.extend_from_slice(entry.key.as_bytes());
            index_buf.extend_from_slice(&entry.offset.to_le_bytes());
        }
        self.body_crc = crc32_feed(self.body_crc, &index_buf);
        self.writer.write_all(&index_buf)?;
        self.current_offset += index_buf.len() as u64;

        // 2. Ghi vùng Bộ lọc Bloom
        let bloom_offset = self.current_offset;
        let bloom = BloomFilter::from_keys(
            self.keys_for_bloom.iter().map(String::as_str),
            self.bits_per_key,
        );
        let bloom_bytes = bloom.encode();
        self.body_crc = crc32_feed(self.body_crc, &bloom_bytes);
        self.writer.write_all(&bloom_bytes)?;

        // 3. Ghi Footer 32 byte:
        //    [index_offset:8][bloom_offset:8][entry_count:4][body_crc:4][footer_crc:4][magic:4]
        let body_crc = !self.body_crc;
        let mut footer = [0u8; SST_FOOTER_SIZE];
        footer[0..8].copy_from_slice(&index_offset.to_le_bytes());
        footer[8..16].copy_from_slice(&bloom_offset.to_le_bytes());
        footer[16..20].copy_from_slice(&self.entry_count.to_le_bytes());
        footer[20..24].copy_from_slice(&body_crc.to_le_bytes());
        let footer_crc = crc32_ieee(&footer[0..24]);
        footer[24..28].copy_from_slice(&footer_crc.to_le_bytes());
        footer[28..32].copy_from_slice(&SST_MAGIC);
        self.writer.write_all(&footer)?;

        // 4. Ép xuống đĩa, đóng hoàn toàn handle trước khi đổi tên (tương thích cả Windows & POSIX)
        self.writer.flush()?;
        let file = self.writer.into_inner().map_err(|e| e.into_error())?;
        file.sync_all()?;
        drop(file);

        fs::rename(&self.tmp_path, final_path)?;
        sync_parent_dir(final_path)?;
        Ok(())
    }
}

/// Bộ đọc SSTable: chỉ giữ biên khóa, Chỉ mục Thưa và Bộ lọc Bloom trên RAM.
#[derive(Debug, Clone)]
pub struct SsTableReader {
    id: u64,
    level: usize,
    path: PathBuf,
    file_len: u64,
    index_offset: u64,
    entry_count: u32,
    body_crc: u32,
    min_key: String,
    max_key: String,
    sparse_index: Vec<SparseIndexEntry>,
    bloom: BloomFilter,
}

impl SsTableReader {
    /// Mở và xác thực Footer + Chỉ mục Thưa + Bộ lọc Bloom của một tệp SSTable.
    pub fn open(path: &Path, level: usize, id: u64) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let file_len = file.seek(SeekFrom::End(0))?;
        if file_len < SST_FOOTER_SIZE as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Tệp SSTable ngắn hơn 32 byte Footer",
            ));
        }

        let footer_pos = file_len - SST_FOOTER_SIZE as u64;
        file.seek(SeekFrom::Start(footer_pos))?;
        let mut footer = [0u8; SST_FOOTER_SIZE];
        file.read_exact(&mut footer)?;

        if footer[28..32] != SST_MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Nhãn ma thuật SSTable không khớp LS34",
            ));
        }
        let expected_fcrc = u32::from_le_bytes(read_array::<4>(&footer, 24)?);
        let actual_fcrc = crc32_ieee(&footer[0..24]);
        if actual_fcrc != expected_fcrc {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Footer SSTable sai checksum CRC32",
            ));
        }

        let index_offset = u64::from_le_bytes(read_array::<8>(&footer, 0)?);
        let bloom_offset = u64::from_le_bytes(read_array::<8>(&footer, 8)?);
        let entry_count = u32::from_le_bytes(read_array::<4>(&footer, 16)?);
        let body_crc = u32::from_le_bytes(read_array::<4>(&footer, 20)?);

        if entry_count == 0 || index_offset > bloom_offset || bloom_offset > footer_pos {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Độ dời cấu trúc bên trong SSTable bị hỏng",
            ));
        }

        let index_len = usize::try_from(bloom_offset - index_offset)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Chỉ mục quá lớn"))?;
        let bloom_len = usize::try_from(footer_pos - bloom_offset)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Bloom Filter quá lớn"))?;

        file.seek(SeekFrom::Start(index_offset))?;
        let mut index_buf = vec![0u8; index_len];
        file.read_exact(&mut index_buf)?;
        let mut pos = 0usize;
        let min_key = read_len_prefixed_str(&index_buf, &mut pos, MAX_KEY_BYTES)?;
        let max_key = read_len_prefixed_str(&index_buf, &mut pos, MAX_KEY_BYTES)?;
        let sparse_count = read_u32_at(&index_buf, &mut pos)? as usize;
        let mut sparse_index = Vec::with_capacity(sparse_count.min(4096));
        for _ in 0..sparse_count {
            let key = read_len_prefixed_str(&index_buf, &mut pos, MAX_KEY_BYTES)?;
            let offset = read_u64_at(&index_buf, &mut pos)?;
            if offset >= index_offset {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Offset chỉ mục thưa vượt khỏi vùng dữ liệu",
                ));
            }
            sparse_index.push(SparseIndexEntry { key, offset });
        }
        if pos != index_buf.len() || sparse_index.is_empty() || min_key > max_key {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Vùng chỉ mục thưa SSTable không nhất quán",
            ));
        }

        let mut bloom_buf = vec![0u8; bloom_len];
        file.read_exact(&mut bloom_buf)?;
        let bloom = BloomFilter::decode(&bloom_buf)?;

        Ok(Self {
            id,
            level,
            path: path.to_path_buf(),
            file_len,
            index_offset,
            entry_count,
            body_crc,
            min_key,
            max_key,
            sparse_index,
            bloom,
        })
    }

    /// Kiểm chứng toàn vẹn CRC32 của toàn bộ phần thân dữ liệu + chỉ mục + Bloom của SSTable.
    pub fn verify_full_checksum(&self) -> io::Result<()> {
        let mut file = File::open(&self.path)?;
        let body_len = self.file_len - SST_FOOTER_SIZE as u64;
        let mut remaining = body_len;
        let mut crc = 0xFFFF_FFFFu32;
        let mut chunk = [0u8; 8192];
        while remaining > 0 {
            let to_read = (remaining as usize).min(chunk.len());
            file.read_exact(&mut chunk[..to_read])?;
            crc = crc32_feed(crc, &chunk[..to_read]);
            remaining -= to_read as u64;
        }
        let actual = !crc;
        if actual != self.body_crc {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "SSTable {} sai CRC32 toàn phần: kỳ vọng 0x{:08X}, thực tế 0x{:08X}",
                    self.id, self.body_crc, actual
                ),
            ));
        }
        Ok(())
    }

    /// Tra cứu điểm một khóa qua ba bước: biên khóa -> Bloom Filter -> nhảy Seek Chỉ mục Thưa.
    pub fn get(&self, key: &str, metrics: &mut LsmMetrics) -> io::Result<Option<ValueEntry>> {
        if key < self.min_key.as_str() || key > self.max_key.as_str() {
            metrics.range_skips += 1;
            return Ok(None);
        }
        if !self.bloom.may_contain(key) {
            metrics.bloom_skips += 1;
            return Ok(None);
        }

        let idx = self.sparse_index.partition_point(|e| e.key.as_str() <= key);
        if idx == 0 {
            return Ok(None);
        }
        let block_start = self.sparse_index[idx - 1].offset;
        let block_end = self
            .sparse_index
            .get(idx)
            .map_or(self.index_offset, |e| e.offset);
        let block_len = usize::try_from(block_end - block_start)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Khối dữ liệu quá lớn"))?;

        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(block_start))?;
        let mut block = vec![0u8; block_len];
        file.read_exact(&mut block)?;
        metrics.sst_disk_reads += 1;

        let mut pos = 0usize;
        while pos < block.len() {
            let (entry_key, entry) = decode_sst_entry(&block, &mut pos)?;
            match entry_key.as_str().cmp(key) {
                std::cmp::Ordering::Equal => return Ok(Some(entry)),
                std::cmp::Ordering::Greater => return Ok(None),
                std::cmp::Ordering::Less => {}
            }
        }
        Ok(None)
    }

    /// Mở bộ lặp tuần tự đọc từng bản ghi của SSTable mà không nạp hết toàn bộ giá trị vào RAM.
    fn cursor(&self) -> io::Result<SsTableCursor> {
        let file = File::open(&self.path)?;
        Ok(SsTableCursor {
            reader: BufReader::with_capacity(8192, file),
            offset: 0,
            limit: self.index_offset,
        })
    }

    /// Đọc các mục nằm trong dải khóa `[start, end]` bằng Chỉ mục Thưa để bỏ qua phần đầu.
    fn scan_range_into(
        &self,
        start: &str,
        end: &str,
        out: &mut BTreeMap<String, ValueEntry>,
    ) -> io::Result<()> {
        if end < self.min_key.as_str() || start > self.max_key.as_str() {
            return Ok(());
        }
        let idx = self
            .sparse_index
            .partition_point(|e| e.key.as_str() <= start);
        let start_offset = if idx == 0 {
            0
        } else {
            self.sparse_index[idx - 1].offset
        };

        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(start_offset))?;
        let mut reader = BufReader::with_capacity(8192, file);
        let mut offset = start_offset;
        while offset < self.index_offset {
            let Some((key, entry, bytes)) =
                read_next_cursor_entry(&mut reader, offset, self.index_offset)?
            else {
                break;
            };
            offset += bytes as u64;
            if key.as_str() > end {
                break;
            }
            if key.as_str() >= start {
                match out.get_mut(&key) {
                    Some(cur) if cur.seq >= entry.seq => {}
                    _ => {
                        out.insert(key, entry);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn level(&self) -> usize {
        self.level
    }

    pub fn entry_count(&self) -> u32 {
        self.entry_count
    }

    pub fn sparse_index_len(&self) -> usize {
        self.sparse_index.len()
    }

    pub fn min_key(&self) -> &str {
        &self.min_key
    }

    pub fn max_key(&self) -> &str {
        &self.max_key
    }

    pub fn file_len(&self) -> u64 {
        self.file_len
    }

    pub fn bloom(&self) -> &BloomFilter {
        &self.bloom
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn read_next_cursor_entry(
    reader: &mut BufReader<File>,
    offset: u64,
    limit: u64,
) -> io::Result<Option<(String, ValueEntry, usize)>> {
    if offset >= limit {
        return Ok(None);
    }
    if limit - offset < 17 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Bản ghi SSTable bị cắt cụt",
        ));
    }
    let mut head = [0u8; 17];
    reader.read_exact(&mut head)?;
    let (seq, is_tombstone, klen, vlen) = parse_sst_header(&head)?;
    let total = 17 + klen + vlen;
    if offset + (total as u64) > limit {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Bản ghi SSTable vượt ranh giới chỉ mục",
        ));
    }
    let mut kbuf = vec![0u8; klen];
    reader.read_exact(&mut kbuf)?;
    let mut vbuf = vec![0u8; vlen];
    reader.read_exact(&mut vbuf)?;
    let key = String::from_utf8(kbuf)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    let val = String::from_utf8(vbuf)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    let value = if is_tombstone { None } else { Some(val) };
    Ok(Some((key, ValueEntry { seq, value }, total)))
}

struct SsTableCursor {
    reader: BufReader<File>,
    offset: u64,
    limit: u64,
}

impl SsTableCursor {
    fn next_entry(&mut self) -> io::Result<Option<(String, ValueEntry)>> {
        let Some((k, e, bytes)) =
            read_next_cursor_entry(&mut self.reader, self.offset, self.limit)?
        else {
            return Ok(None);
        };
        self.offset += bytes as u64;
        Ok(Some((k, e)))
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct MergeHeapItem {
    key: String,
    seq: u64,
    value: Option<String>,
    source_idx: usize,
}

impl Ord for MergeHeapItem {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Sắp tăng dần theo khóa; nếu trùng khóa thì seq CAO HƠN đứng trước (nhỏ hơn để Reverse bật ra trước).
        self.key
            .cmp(&other.key)
            .then_with(|| other.seq.cmp(&self.seq))
            .then_with(|| self.source_idx.cmp(&other.source_idx))
    }
}

impl PartialOrd for MergeHeapItem {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

// ============================================================================
// TẦNG 5: SỔ MỤC LỤC MANIFEST NGUYÊN TỬ & ĐỘNG CƠ MINI LSM-TREE HOÀN CHỈNH
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
struct ManifestRecord {
    next_sst_id: u64,
    flushed_seq: u64,
    l0_files: Vec<(u64, String)>,
    l1_files: Vec<(u64, String)>,
}

impl Default for ManifestRecord {
    fn default() -> Self {
        Self {
            next_sst_id: 1,
            flushed_seq: 0,
            l0_files: Vec::new(),
            l1_files: Vec::new(),
        }
    }
}

impl ManifestRecord {
    fn encode(&self) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        out.extend_from_slice(&MANIFEST_MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&self.next_sst_id.to_le_bytes());
        out.extend_from_slice(&self.flushed_seq.to_le_bytes());

        for list in [&self.l0_files, &self.l1_files] {
            let count = u32::try_from(list.len()).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidInput, "Quá nhiều tệp SSTable")
            })?;
            out.extend_from_slice(&count.to_le_bytes());
            for (id, name) in list {
                let nlen = u16::try_from(name.len())
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Tên tệp quá dài"))?;
                out.extend_from_slice(&id.to_le_bytes());
                out.extend_from_slice(&nlen.to_le_bytes());
                out.extend_from_slice(name.as_bytes());
            }
        }
        let crc = crc32_ieee(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        Ok(out)
    }

    fn decode(data: &[u8]) -> io::Result<Self> {
        if data.len() < 4 + 2 + 8 + 8 + 4 + 4 + 4 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Tệp MANIFEST quá ngắn",
            ));
        }
        let body_end = data.len() - 4;
        let expected_crc = u32::from_le_bytes(read_array::<4>(data, body_end)?);
        let actual_crc = crc32_ieee(&data[..body_end]);
        if actual_crc != expected_crc {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Tệp MANIFEST sai checksum CRC32",
            ));
        }
        if data[0..4] != MANIFEST_MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Nhãn ma thuật MANIFEST không khớp LM34",
            ));
        }
        let mut pos = 4usize;
        let version = read_u16_at(data, &mut pos)?;
        if version != FORMAT_VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Phiên bản MANIFEST không khớp",
            ));
        }
        let next_sst_id = read_u64_at(data, &mut pos)?;
        let flushed_seq = read_u64_at(data, &mut pos)?;

        let decode_list = |pos: &mut usize| -> io::Result<Vec<(u64, String)>> {
            let count = read_u32_at(data, pos)? as usize;
            let mut items = Vec::with_capacity(count.min(1024));
            for _ in 0..count {
                let id = read_u64_at(data, pos)?;
                let nlen = read_u16_at(data, pos)? as usize;
                let end = pos
                    .checked_add(nlen)
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Tràn tên tệp"))?;
                let slice = data.get(*pos..end).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::UnexpectedEof, "Thiếu tên tệp MANIFEST")
                })?;
                if end > body_end {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "Tên tệp vượt ranh giới MANIFEST",
                    ));
                }
                let name = std::str::from_utf8(slice)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
                    .to_owned();
                *pos = end;
                items.push((id, name));
            }
            Ok(items)
        };

        let l0_files = decode_list(&mut pos)?;
        let l1_files = decode_list(&mut pos)?;
        if pos != body_end {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Dữ liệu thừa trong tệp MANIFEST",
            ));
        }
        Ok(Self {
            next_sst_id,
            flushed_seq,
            l0_files,
            l1_files,
        })
    }
}

/// Cấu hình cho động cơ lưu trữ LSM-Tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LsmConfig {
    /// Số mục tối đa trong MemTable trước khi tự động xả xuống L0.
    pub memtable_max_entries: usize,
    /// Dung lượng ước lượng tối đa của MemTable trước khi tự động xả xuống L0.
    pub memtable_max_bytes: usize,
    /// Số tệp L0 kích hoạt tiến trình nén gộp sang L1.
    pub l0_compaction_trigger: usize,
    /// Số mục tối đa trên mỗi phân đoạn SSTable ở tầng L1 (`0` = gộp thành một tệp L1).
    pub l1_max_entries_per_table: usize,
    /// Khoảng cách khóa giữa hai mục liên tiếp trong Chỉ mục Thưa.
    pub sparse_index_interval: usize,
    /// Số bit cho mỗi khóa trong Bộ lọc Bloom.
    pub bloom_bits_per_key: usize,
    /// Chính sách đồng bộ hóa WAL xuống đĩa.
    pub sync_policy: SyncPolicy,
}

impl Default for LsmConfig {
    fn default() -> Self {
        Self {
            memtable_max_entries: 1024,
            memtable_max_bytes: 64 * 1024,
            l0_compaction_trigger: 4,
            l1_max_entries_per_table: 256,
            sparse_index_interval: 4,
            bloom_bits_per_key: 10,
            sync_policy: SyncPolicy::SyncDataOnWrite,
        }
    }
}

/// Thao tác đầu vào cho chế độ ghi lô (Group Commit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchOp<'a> {
    Put(&'a str, &'a str),
    Delete(&'a str),
}

/// Bộ đếm hiệu năng và hành vi nội bộ của `MiniLsmEngine`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LsmMetrics {
    pub wal_writes: u64,
    pub wal_syncs: u64,
    pub memtable_hits: u64,
    pub range_skips: u64,
    pub bloom_skips: u64,
    pub sst_disk_reads: u64,
    pub flushes: u64,
    pub compactions: u64,
    pub tombstones_dropped: u64,
}

/// Báo cáo kết quả sau một lượt nén gộp K-Way Merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompactionReport {
    pub input_tables: usize,
    pub output_tables: usize,
    pub input_entries: usize,
    pub output_entries: usize,
    pub overwritten_versions_dropped: usize,
    pub tombstones_dropped: usize,
    pub bytes_reclaimed: i64,
}

/// Động cơ lưu trữ Mini LSM-Tree hoàn chỉnh: WAL CRC32 + MemTable + SSTable (Bloom & Chỉ mục thưa)
/// + Nén gộp K-way Merge + MANIFEST nguyên tử.
pub struct MiniLsmEngine {
    dir: PathBuf,
    config: LsmConfig,
    wal: WalLog,
    memtable: MemTable,
    l0_tables: Vec<SsTableReader>,
    l1_tables: Vec<SsTableReader>,
    next_sst_id: u64,
    next_seq: u64,
    flushed_seq: u64,
    last_recovery: WalRecoveryReport,
    metrics: LsmMetrics,
}

impl MiniLsmEngine {
    /// Mở động cơ LSM-Tree tại thư mục `dir` với cấu hình mặc định.
    pub fn open_default(dir: impl AsRef<Path>) -> io::Result<Self> {
        Self::open(dir, LsmConfig::default())
    }

    /// Mở hoặc phục hồi động cơ LSM-Tree tại thư mục `dir`.
    pub fn open(dir: impl AsRef<Path>, config: LsmConfig) -> io::Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;

        let manifest_path = dir.join("manifest.dat");
        let manifest = if manifest_path.exists() {
            let raw = fs::read(&manifest_path)?;
            ManifestRecord::decode(&raw)?
        } else {
            let initial = ManifestRecord::default();
            let encoded = initial.encode()?;
            write_atomic_file(&manifest_path, &encoded)?;
            initial
        };

        let mut active_names = HashSet::new();
        let mut l0_tables = Vec::with_capacity(manifest.l0_files.len());
        for (id, name) in &manifest.l0_files {
            active_names.insert(name.clone());
            l0_tables.push(SsTableReader::open(&dir.join(name), 0, *id)?);
        }

        let mut l1_tables = Vec::with_capacity(manifest.l1_files.len());
        for (id, name) in &manifest.l1_files {
            active_names.insert(name.clone());
            l1_tables.push(SsTableReader::open(&dir.join(name), 1, *id)?);
        }

        // Dọn rác còn sót sau sự cố (tệp .tmp hoặc tệp .sst không còn trong MANIFEST).
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if fname.ends_with(".tmp") || (fname.ends_with(".sst") && !active_names.contains(fname))
            {
                let _ = fs::remove_file(&path);
            }
        }

        let wal_path = dir.join("wal.log");
        let (wal, wal_records, last_recovery) = WalLog::open(&wal_path, config.sync_policy)?;

        let mut memtable = MemTable::new();
        let mut max_seq = manifest.flushed_seq;
        for rec in wal_records {
            if rec.seq > max_seq {
                max_seq = rec.seq;
            }
            // Chỉ phát lại các bản ghi mới hơn dấu mốc đã xả an toàn trong MANIFEST.
            if rec.seq <= manifest.flushed_seq {
                continue;
            }
            match rec.op {
                WalOp::Put => memtable.put(rec.seq, &rec.key, &rec.value),
                WalOp::Delete => memtable.delete(rec.seq, &rec.key),
            }
        }

        Ok(Self {
            dir,
            config,
            wal,
            memtable,
            l0_tables,
            l1_tables,
            next_sst_id: manifest.next_sst_id,
            next_seq: max_seq + 1,
            flushed_seq: manifest.flushed_seq,
            last_recovery,
            metrics: LsmMetrics::default(),
        })
    }

    fn persist_manifest(&self) -> io::Result<()> {
        let l0_files = self
            .l0_tables
            .iter()
            .map(|t| {
                (
                    t.id(),
                    t.path()
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            })
            .collect();
        let l1_files = self
            .l1_tables
            .iter()
            .map(|t| {
                (
                    t.id(),
                    t.path()
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            })
            .collect();
        let manifest = ManifestRecord {
            next_sst_id: self.next_sst_id,
            flushed_seq: self.flushed_seq,
            l0_files,
            l1_files,
        };
        let encoded = manifest.encode()?;
        write_atomic_file(&self.dir.join("manifest.dat"), &encoded)
    }

    fn sst_filename(level: usize, id: u64) -> String {
        format!("sst_L{level}_{id:06}.sst")
    }

    /// Ghi hoặc cập nhật một khóa (WAL trước -> MemTable sau, tự động xả nếu chạm ngưỡng).
    pub fn put(&mut self, key: &str, value: &str) -> io::Result<()> {
        let seq = self.next_seq;
        let rec = WalRecord::put(seq, key, value);
        let synced = self.wal.append(&rec)?;
        self.next_seq += 1;
        self.metrics.wal_writes += 1;
        if synced {
            self.metrics.wal_syncs += 1;
        }
        self.memtable.put(seq, key, value);
        self.maybe_flush()
    }

    /// Xóa mềm một khóa bằng cách ghi bia mộ (Tombstone) vào WAL và MemTable mà không cần đọc đĩa trước.
    pub fn delete(&mut self, key: &str) -> io::Result<()> {
        let seq = self.next_seq;
        let rec = WalRecord::delete(seq, key);
        let synced = self.wal.append(&rec)?;
        self.next_seq += 1;
        self.metrics.wal_writes += 1;
        if synced {
            self.metrics.wal_syncs += 1;
        }
        self.memtable.delete(seq, key);
        self.maybe_flush()
    }

    /// Ghi nguyên bó thao tác theo kỹ thuật Group Commit (chỉ đồng bộ đĩa 1 lần cho cả bó).
    pub fn write_batch(&mut self, ops: &[BatchOp<'_>]) -> io::Result<()> {
        if ops.is_empty() {
            return Ok(());
        }
        let mut records = Vec::with_capacity(ops.len());
        let mut seq = self.next_seq;
        for op in ops {
            let rec = match *op {
                BatchOp::Put(k, v) => WalRecord::put(seq, k, v),
                BatchOp::Delete(k) => WalRecord::delete(seq, k),
            };
            rec.validate()?;
            records.push(rec);
            seq += 1;
        }

        let synced = self.wal.append_batch(&records)?;
        self.next_seq = seq;
        self.metrics.wal_writes += records.len() as u64;
        if synced {
            self.metrics.wal_syncs += 1;
        }
        for rec in records {
            match rec.op {
                WalOp::Put => self.memtable.put(rec.seq, &rec.key, &rec.value),
                WalOp::Delete => self.memtable.delete(rec.seq, &rec.key),
            }
        }
        self.maybe_flush()
    }

    /// Ép đồng bộ WAL hiện tại xuống thiết bị vật lý (dùng khi chạy `SyncPolicy::Buffered`).
    pub fn sync_wal(&mut self) -> io::Result<()> {
        self.wal.sync()?;
        self.metrics.wal_syncs += 1;
        Ok(())
    }

    fn maybe_flush(&mut self) -> io::Result<()> {
        if self.memtable.len() >= self.config.memtable_max_entries
            || self.memtable.approx_bytes() >= self.config.memtable_max_bytes
        {
            self.flush_memtable()?;
        }
        Ok(())
    }

    /// Đọc giá trị mới nhất của `key` từ MemTable -> L0 (mới tới cũ) -> L1 (không chồng lấn).
    pub fn get(&mut self, key: &str) -> io::Result<Option<String>> {
        if let Some(entry) = self.memtable.get(key) {
            self.metrics.memtable_hits += 1;
            return Ok(entry.value.clone());
        }

        for sst in self.l0_tables.iter().rev() {
            if let Some(entry) = sst.get(key, &mut self.metrics)? {
                return Ok(entry.value);
            }
        }

        // Ở tầng L1, các bảng không chồng lấn dải khóa và đã sắp xếp theo `min_key`.
        let cand = self.l1_tables.partition_point(|t| t.min_key() <= key);
        if cand > 0
            && let Some(entry) = self.l1_tables[cand - 1].get(key, &mut self.metrics)?
        {
            return Ok(entry.value);
        }
        Ok(None)
    }

    /// Quét dải khóa `[start_key, end_key]` trả về các cặp còn sống được sắp xếp tăng dần.
    pub fn scan_range(&self, start_key: &str, end_key: &str) -> io::Result<Vec<(String, String)>> {
        if start_key > end_key {
            return Ok(Vec::new());
        }
        let mut merged: BTreeMap<String, ValueEntry> = BTreeMap::new();
        for sst in &self.l1_tables {
            sst.scan_range_into(start_key, end_key, &mut merged)?;
        }
        for sst in &self.l0_tables {
            sst.scan_range_into(start_key, end_key, &mut merged)?;
        }
        for (k, e) in self.memtable.range(start_key, end_key) {
            match merged.get_mut(k) {
                Some(cur) if cur.seq >= e.seq => {}
                _ => {
                    merged.insert(k.clone(), e.clone());
                }
            }
        }
        Ok(merged
            .into_iter()
            .filter_map(|(k, e)| e.value.map(|v| (k, v)))
            .collect())
    }

    /// Xả MemTable hiện tại ra một tệp `SSTable` tầng L0, cập nhật MANIFEST nguyên tử rồi làm mới WAL.
    pub fn flush_memtable(&mut self) -> io::Result<Option<u64>> {
        if self.memtable.is_empty() {
            return Ok(None);
        }

        let sst_id = self.next_sst_id;
        let filename = Self::sst_filename(0, sst_id);
        let sst_path = self.dir.join(&filename);

        let mut builder = SsTableBuilder::create(
            &sst_path,
            self.config.sparse_index_interval,
            self.config.bloom_bits_per_key,
        )?;
        let mut max_flushed_seq = self.flushed_seq;
        for (k, entry) in self.memtable.iter() {
            if entry.seq > max_flushed_seq {
                max_flushed_seq = entry.seq;
            }
            builder.add(k, entry)?;
        }
        builder.finish(&sst_path)?;

        let reader = SsTableReader::open(&sst_path, 0, sst_id)?;
        self.next_sst_id += 1;
        self.flushed_seq = max_flushed_seq;
        self.l0_tables.push(reader);

        // Chốt MANIFEST trước khi dọn MemTable và cắt trắng WAL để chống mất dữ liệu khi mất điện.
        self.persist_manifest()?;
        self.memtable.clear();
        self.wal.reset()?;
        self.metrics.flushes += 1;

        if self.l0_tables.len() >= self.config.l0_compaction_trigger {
            self.compact_all()?;
        }

        Ok(Some(sst_id))
    }

    /// Nén gộp toàn bộ SSTable từ L0 và L1 bằng K-Way Merge Sort (`BinaryHeap`),
    /// giữ phiên bản `seq` cao nhất, loại bỏ toàn bộ bia mộ ở tầng đáy và cắt phân đoạn L1 không chồng lấn.
    pub fn compact_all(&mut self) -> io::Result<CompactionReport> {
        let input_tables = self.l0_tables.len() + self.l1_tables.len();
        if input_tables == 0 {
            return Ok(CompactionReport::default());
        }

        let mut all_inputs: Vec<&SsTableReader> = Vec::with_capacity(input_tables);
        for t in &self.l0_tables {
            all_inputs.push(t);
        }
        for t in &self.l1_tables {
            all_inputs.push(t);
        }

        let old_bytes: u64 = all_inputs.iter().map(|t| t.file_len()).sum();
        let mut cursors: Vec<SsTableCursor> = Vec::with_capacity(all_inputs.len());
        for t in &all_inputs {
            cursors.push(t.cursor()?);
        }

        let mut heap = BinaryHeap::new();
        for (idx, cursor) in cursors.iter_mut().enumerate() {
            if let Some((key, entry)) = cursor.next_entry()? {
                heap.push(Reverse(MergeHeapItem {
                    key,
                    seq: entry.seq,
                    value: entry.value,
                    source_idx: idx,
                }));
            }
        }

        let mut new_l1_paths: Vec<(u64, PathBuf)> = Vec::new();
        let mut builder: Option<(u64, PathBuf, SsTableBuilder)> = None;
        let max_per_table = self.config.l1_max_entries_per_table;

        let mut input_entries = 0usize;
        let mut output_entries = 0usize;
        let mut overwritten_versions_dropped = 0usize;
        let mut tombstones_dropped = 0usize;
        let mut last_key: Option<String> = None;

        while let Some(Reverse(item)) = heap.pop() {
            input_entries += 1;
            if let Some((next_k, next_e)) = cursors[item.source_idx].next_entry()? {
                heap.push(Reverse(MergeHeapItem {
                    key: next_k,
                    seq: next_e.seq,
                    value: next_e.value,
                    source_idx: item.source_idx,
                }));
            }

            if last_key.as_deref() == Some(item.key.as_str()) {
                overwritten_versions_dropped += 1;
                continue;
            }
            last_key = Some(item.key.clone());

            // Tầng L1 là tầng đáy cuối cùng -> mọi bia mộ thắng cuộc có thể xóa vĩnh viễn!
            let Some(val) = item.value else {
                tombstones_dropped += 1;
                continue;
            };

            if max_per_table > 0
                && builder
                    .as_ref()
                    .is_some_and(|(_, _, b)| b.len() as usize >= max_per_table)
                && let Some((id, path, b)) = builder.take()
            {
                b.finish(&path)?;
                new_l1_paths.push((id, path));
            }

            if builder.is_none() {
                let id = self.next_sst_id;
                self.next_sst_id += 1;
                let path = self.dir.join(Self::sst_filename(1, id));
                let b = SsTableBuilder::create(
                    &path,
                    self.config.sparse_index_interval,
                    self.config.bloom_bits_per_key,
                )?;
                builder = Some((id, path, b));
            }

            if let Some((_, _, b)) = builder.as_mut() {
                b.add(
                    &item.key,
                    &ValueEntry {
                        seq: item.seq,
                        value: Some(val),
                    },
                )?;
                output_entries += 1;
            }
        }

        if let Some((id, path, b)) = builder.take() {
            b.finish(&path)?;
            new_l1_paths.push((id, path));
        }

        // Đóng toàn bộ cursor đang mở trên các tệp SSTable cũ trước khi xóa.
        drop(cursors);

        let mut new_l1_readers = Vec::with_capacity(new_l1_paths.len());
        let mut new_bytes = 0u64;
        for (id, path) in &new_l1_paths {
            let r = SsTableReader::open(path, 1, *id)?;
            new_bytes += r.file_len();
            new_l1_readers.push(r);
        }

        let old_l0 = std::mem::take(&mut self.l0_tables);
        let old_l1 = std::mem::take(&mut self.l1_tables);
        self.l1_tables = new_l1_readers;

        // Cập nhật MANIFEST nguyên tử trỏ sang tập L1 mới trước khi gỡ bỏ các tệp cũ.
        self.persist_manifest()?;

        let old_paths: Vec<PathBuf> = old_l0
            .into_iter()
            .chain(old_l1)
            .map(|t| t.path().to_path_buf())
            .collect();
        for p in old_paths {
            let _ = fs::remove_file(p);
        }
        sync_parent_dir(&self.dir.join("manifest.dat"))?;

        self.metrics.compactions += 1;
        self.metrics.tombstones_dropped += tombstones_dropped as u64;

        Ok(CompactionReport {
            input_tables,
            output_tables: self.l1_tables.len(),
            input_entries,
            output_entries,
            overwritten_versions_dropped,
            tombstones_dropped,
            bytes_reclaimed: old_bytes as i64 - new_bytes as i64,
        })
    }

    /// Kiểm chứng tổng kiểm tra CRC32 của tất cả các tệp SSTable hiện hành.
    pub fn verify_all_sstables(&self) -> io::Result<()> {
        for t in self.l0_tables.iter().chain(&self.l1_tables) {
            t.verify_full_checksum()?;
        }
        Ok(())
    }

    pub fn memtable_len(&self) -> usize {
        self.memtable.len()
    }

    pub fn memtable_tombstones(&self) -> usize {
        self.memtable.tombstone_count()
    }

    pub fn l0_count(&self) -> usize {
        self.l0_tables.len()
    }

    pub fn l1_count(&self) -> usize {
        self.l1_tables.len()
    }

    pub fn l0_tables(&self) -> &[SsTableReader] {
        &self.l0_tables
    }

    pub fn l1_tables(&self) -> &[SsTableReader] {
        &self.l1_tables
    }

    pub fn metrics(&self) -> LsmMetrics {
        self.metrics
    }

    pub fn last_recovery(&self) -> WalRecoveryReport {
        self.last_recovery
    }

    pub fn wal_file_len(&mut self) -> io::Result<u64> {
        self.wal.file_len()
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

fn main() -> io::Result<()> {
    println!("====================================================================");
    println!("   CHƯƠNG 34: NHẬT KÝ WAL CRC32 & ĐỘNG CƠ LƯU TRỮ LSM-TREE HOÀN CHỈNH");
    println!("====================================================================");

    let db_dir = unique_temp_dir("demo");
    let _ = fs::remove_dir_all(&db_dir);

    let config = LsmConfig {
        memtable_max_entries: 4,
        memtable_max_bytes: 4096,
        l0_compaction_trigger: 3,
        l1_max_entries_per_table: 4,
        sparse_index_interval: 2,
        bloom_bits_per_key: 10,
        sync_policy: SyncPolicy::SyncDataOnWrite,
    };

    println!("[1] Khởi tạo động cơ MiniLsmEngine & ghi theo Group Commit:");
    {
        let mut engine = MiniLsmEngine::open(&db_dir, config.clone())?;
        engine.write_batch(&[
            BatchOp::Put("user:01", "An"),
            BatchOp::Put("user:02", "Bình"),
            BatchOp::Put("user:03", "Cường"),
            BatchOp::Put("user:04", "Dũng"),
        ])?;
        println!(
            "    - Đã xả lô đầu tiên thành SSTable L0 (L0 = {}, MemTable = {})",
            engine.l0_count(),
            engine.memtable_len()
        );

        engine.put("user:02", "Bình Nguyễn")?;
        engine.put("user:05", "Giang")?;
        engine.delete("user:03")?; // Bia mộ che khuất bản cũ trong L0!
        engine.put("user:06", "Hương")?;
        println!(
            "    - Sau lô 2 (có ghi đè & bia mộ): L0 = {}, L1 = {}",
            engine.l0_count(),
            engine.l1_count()
        );

        // Ghi thêm phần còn lại vào MemTable để kiểm tra phục hồi WAL sau sự cố
        engine.put("user:07", "Khánh")?;
        engine.put("user:08", "Lan")?;
        assert_eq!(engine.get("user:02")?, Some("Bình Nguyễn".to_string()));
        assert_eq!(engine.get("user:03")?, None);
        assert_eq!(engine.get("missing:999")?, None);
        assert_eq!(engine.get("user:04_missing")?, None);

        println!(
            "    - Metrics đọc trước sập nguồn: bloom_skips={}, range_skips={}, sst_reads={}",
            engine.metrics().bloom_skips,
            engine.metrics().range_skips,
            engine.metrics().sst_disk_reads
        );
    }

    println!("\n[2] Giả lập đuôi WAL bị ghi rách do mất điện & Khởi động phục hồi:");
    {
        let mut raw_wal = OpenOptions::new()
            .write(true)
            .open(db_dir.join("wal.log"))?;
        raw_wal.seek(SeekFrom::End(0))?;
        raw_wal.write_all(&[0x01, 0x00, 0x99, 0xFF, 0x42])?;
        raw_wal.sync_all()?;
    }

    {
        let mut recovered = MiniLsmEngine::open(&db_dir, config)?;
        let rec = recovered.last_recovery();
        println!(
            "    - Phục hồi WAL: replayed={} bản ghi, cắt bỏ {} byte đuôi rách",
            rec.replayed_records, rec.truncated_tail_bytes
        );
        assert_eq!(rec.replayed_records, 2);
        assert_eq!(rec.truncated_tail_bytes, 5);
        assert_eq!(recovered.get("user:02")?, Some("Bình Nguyễn".to_string()));
        assert_eq!(recovered.get("user:03")?, None);
        assert_eq!(recovered.get("user:07")?, Some("Khánh".to_string()));

        println!("\n[3] Chạy K-Way Merge Compaction dọn bia mộ & phân đoạn L1:");
        let report = recovered.compact_all()?;
        println!(
            "    - Compaction: {} bảng -> {} bảng L1 | gộp {} -> {} bản ghi (rớt {} ghi đè, {} bia mộ)",
            report.input_tables,
            report.output_tables,
            report.input_entries,
            report.output_entries,
            report.overwritten_versions_dropped,
            report.tombstones_dropped
        );
        recovered.verify_all_sstables()?;

        let scan = recovered.scan_range("user:01", "user:08")?;
        println!(
            "    - Kết quả quét dải [user:01..user:08]: {} khóa sống",
            scan.len()
        );
        assert_eq!(scan.len(), 7);
    }

    fs::remove_dir_all(&db_dir)?;
    println!("====================================================================");
    println!("                    HOÀN TẤT THỰC NGHIỆM CHƯƠNG 34                  ");
    println!("====================================================================");
    Ok(())
}

// ============================================================================
// BỘ KIỂM THỬ TỰ ĐỘNG (24 UNIT TESTS CHẠY SONG SONG AN TOÀN)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(tag: &str) -> Self {
            let path = unique_temp_dir(tag);
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("tạo thư mục tạm test");
            Self { path }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn test_config() -> LsmConfig {
        LsmConfig {
            memtable_max_entries: 4,
            memtable_max_bytes: 8192,
            l0_compaction_trigger: 4,
            l1_max_entries_per_table: 4,
            sparse_index_interval: 2,
            bloom_bits_per_key: 10,
            sync_policy: SyncPolicy::SyncDataOnWrite,
        }
    }

    #[test]
    fn crc32_matches_ieee_standard_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
    }

    #[test]
    fn wal_recovers_records_and_handles_special_chars() -> io::Result<()> {
        let dir = TempDirGuard::new("wal_special");
        let wal_path = dir.path.join("wal.log");
        {
            let (mut wal, initial, _) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
            assert!(initial.is_empty());
            wal.append(&WalRecord::put(1, "k=1:a\nb", "val=x\nline2"))?;
            wal.append(&WalRecord::put(2, "tiếng:việt", "Hà Nội"))?;
            wal.append(&WalRecord::delete(3, "k=1:a\nb"))?;
        }
        let (_, replayed, report) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
        assert_eq!(report.replayed_records, 3);
        assert_eq!(report.truncated_tail_bytes, 0);
        assert_eq!(replayed[0].key, "k=1:a\nb");
        assert_eq!(replayed[0].value, "val=x\nline2");
        assert_eq!(replayed[1].value, "Hà Nội");
        assert_eq!(replayed[2].op, WalOp::Delete);
        Ok(())
    }

    #[test]
    fn wal_truncates_torn_tail_and_accepts_subsequent_writes() -> io::Result<()> {
        let dir = TempDirGuard::new("wal_torn");
        let wal_path = dir.path.join("wal.log");
        let valid_len = {
            let (mut wal, _, _) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
            wal.append(&WalRecord::put(1, "alpha", "100"))?;
            wal.append(&WalRecord::put(2, "beta", "200"))?;
            wal.file_len()?
        };
        // Mô phỏng sập nguồn ghi dở 11 byte rác ở cuối WAL
        {
            let mut raw = OpenOptions::new().write(true).open(&wal_path)?;
            raw.seek(SeekFrom::End(0))?;
            raw.write_all(&[
                0xAA, 0xBB, 0xCC, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
            ])?;
            raw.sync_all()?;
        }
        {
            let (mut wal, replayed, report) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
            assert_eq!(replayed.len(), 2);
            assert_eq!(report.valid_bytes, valid_len);
            assert_eq!(report.truncated_tail_bytes, 11);
            wal.append(&WalRecord::put(3, "gamma", "300"))?;
        }
        let (_, replayed2, report2) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
        assert_eq!(report2.truncated_tail_bytes, 0);
        assert_eq!(replayed2.len(), 3);
        assert_eq!(replayed2[2].key, "gamma");
        Ok(())
    }

    #[test]
    fn wal_truncates_mid_frame_incomplete_payload() -> io::Result<()> {
        let dir = TempDirGuard::new("wal_mid_cut");
        let wal_path = dir.path.join("wal.log");
        let one_len = {
            let (mut wal, _, _) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
            wal.append(&WalRecord::put(1, "first", "one"))?;
            let after_one = wal.file_len()?;
            wal.append(&WalRecord::put(
                2,
                "second_key",
                "very_long_value_cut_short",
            ))?;
            after_one
        };
        // Cắt bớt 8 byte cuối của bản ghi thứ 2 (bản ghi thứ 2 có header > 21 byte nhưng thiếu payload/CRC)
        let cur_len = fs::metadata(&wal_path)?.len();
        {
            let f = OpenOptions::new().write(true).open(&wal_path)?;
            f.set_len(cur_len - 8)?;
            f.sync_all()?;
        }
        let (_, replayed, report) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
        assert_eq!(replayed.len(), 1);
        assert_eq!(replayed[0].key, "first");
        assert_eq!(report.valid_bytes, one_len);
        assert!(report.truncated_tail_bytes > 0);
        Ok(())
    }

    #[test]
    fn wal_detects_bit_rot_via_crc32() -> io::Result<()> {
        let dir = TempDirGuard::new("wal_bitrot");
        let wal_path = dir.path.join("wal.log");
        {
            let (mut wal, _, _) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
            wal.append(&WalRecord::put(1, "safe", "payload"))?;
        }
        let mut bytes = fs::read(&wal_path)?;
        // Đảo 1 bit ngay trong phần tải trọng của bản ghi đã hoàn chỉnh
        let idx = WAL_HEADER_SIZE + WAL_RECORD_PREFIX_SIZE + 1;
        bytes[idx] ^= 0x01;
        fs::write(&wal_path, &bytes)?;

        let err = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)
            .err()
            .expect("phải bắt được lỗi bit-rot");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        Ok(())
    }

    #[test]
    fn wal_rejects_bad_magic_header() -> io::Result<()> {
        let dir = TempDirGuard::new("wal_bad_magic");
        let wal_path = dir.path.join("wal.log");
        fs::write(&wal_path, b"PNG\x89\x00\x00\x00\x00\x00\x00")?;
        let err = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)
            .err()
            .expect("phải từ chối magic sai");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        Ok(())
    }

    #[test]
    fn wal_buffered_mode_and_explicit_sync_work() -> io::Result<()> {
        let dir = TempDirGuard::new("wal_buffered");
        let wal_path = dir.path.join("wal.log");
        let (mut wal, _, _) = WalLog::open(&wal_path, SyncPolicy::Buffered)?;
        assert!(!wal.append(&WalRecord::put(1, "k1", "v1"))?);
        assert!(
            !wal.append_batch(&[WalRecord::put(2, "k2", "v2"), WalRecord::put(3, "k3", "v3"),])?
        );
        wal.sync()?;
        drop(wal);

        let (_, replayed, _) = WalLog::open(&wal_path, SyncPolicy::SyncAllOnWrite)?;
        assert_eq!(replayed.len(), 3);
        Ok(())
    }

    #[test]
    fn memtable_tracks_tombstones_and_approx_bytes() {
        let mut mt = MemTable::new();
        mt.put(1, "a", "hello");
        mt.put(2, "b", "world!");
        assert_eq!(mt.len(), 2);
        assert_eq!(mt.tombstone_count(), 0);
        let bytes_before = mt.approx_bytes();

        mt.delete(3, "a");
        assert_eq!(mt.len(), 2); // Bia mộ vẫn nằm lại MemTable!
        assert_eq!(mt.tombstone_count(), 1);
        assert_eq!(mt.get("a").unwrap().value, None);
        assert!(mt.approx_bytes() < bytes_before);

        mt.put(4, "a", "reborn");
        assert_eq!(mt.tombstone_count(), 0);
        assert_eq!(mt.get("a").unwrap().value.as_deref(), Some("reborn"));
    }

    #[test]
    fn bloom_filter_zero_false_negatives_and_roundtrip_encoding() -> io::Result<()> {
        let keys: Vec<String> = (0..500).map(|i| format!("key:{i:04}")).collect();
        let bloom = BloomFilter::from_keys(keys.iter().map(String::as_str), 10);
        assert_eq!(bloom.hash_count(), 7);
        assert!(bloom.bit_len() >= 5000);

        for k in &keys {
            assert!(bloom.may_contain(k), "không bao giờ được báo âm tính giả");
        }
        let encoded = bloom.encode();
        let decoded = BloomFilter::decode(&encoded)?;
        assert_eq!(decoded, bloom);

        let false_positives = (1000..2000)
            .filter(|i| decoded.may_contain(&format!("missing:{i:04}")))
            .count();
        assert!(
            false_positives < 40,
            "tỉ lệ dương tính giả quá cao: {false_positives}/1000"
        );
        Ok(())
    }

    #[test]
    fn sstable_enforces_sorted_keys_and_sparse_index_lookup() -> io::Result<()> {
        let dir = TempDirGuard::new("sst_sparse");
        let sst_path = dir.path.join("sst_L0_000001.sst");
        let mut builder = SsTableBuilder::create(&sst_path, 3, 10)?;
        for i in 0..10 {
            let k = format!("k{i:02}");
            let v = format!("val_{i:02}");
            builder.add(
                &k,
                &ValueEntry {
                    seq: (i + 1) as u64,
                    value: Some(v),
                },
            )?;
        }
        builder.finish(&sst_path)?;

        let reader = SsTableReader::open(&sst_path, 0, 1)?;
        reader.verify_full_checksum()?;
        assert_eq!(reader.entry_count(), 10);
        assert_eq!(reader.sparse_index_len(), 4); // chỉ mục tại 0, 3, 6, 9

        let mut metrics = LsmMetrics::default();
        assert_eq!(
            reader.get("k07", &mut metrics)?.and_then(|e| e.value),
            Some("val_07".to_string())
        );
        assert_eq!(metrics.sst_disk_reads, 1);

        // Khóa nằm ngoài [k00, k09] phải bị bỏ qua ở tầng range_skips (0 đọc đĩa!)
        assert_eq!(reader.get("z99", &mut metrics)?, None);
        assert_eq!(metrics.range_skips, 1);
        assert_eq!(metrics.sst_disk_reads, 1);
        Ok(())
    }

    #[test]
    fn sstable_rejects_unsorted_keys_and_empty_build() -> io::Result<()> {
        let dir = TempDirGuard::new("sst_unsorted");
        let sst_path = dir.path.join("bad.sst");
        let mut builder = SsTableBuilder::create(&sst_path, 2, 10)?;
        builder.add(
            "b",
            &ValueEntry {
                seq: 1,
                value: Some("1".into()),
            },
        )?;
        let err = builder
            .add(
                "a",
                &ValueEntry {
                    seq: 2,
                    value: Some("2".into()),
                },
            )
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        drop(builder);

        let empty_path = dir.path.join("empty.sst");
        let empty = SsTableBuilder::create(&empty_path, 2, 10)?;
        assert_eq!(
            empty.finish(&empty_path).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        Ok(())
    }

    #[test]
    fn sstable_detects_bit_flip_via_full_checksum() -> io::Result<()> {
        let dir = TempDirGuard::new("sst_bitrot");
        let sst_path = dir.path.join("sst_L0_000001.sst");
        let mut builder = SsTableBuilder::create(&sst_path, 2, 10)?;
        builder.add(
            "alpha",
            &ValueEntry {
                seq: 1,
                value: Some("secret".into()),
            },
        )?;
        builder.finish(&sst_path)?;

        let reader = SsTableReader::open(&sst_path, 0, 1)?;
        reader.verify_full_checksum()?;

        // Đảo 1 bit trong payload dữ liệu
        let mut raw = fs::read(&sst_path)?;
        raw[18] ^= 0x01;
        fs::write(&sst_path, &raw)?;

        assert_eq!(
            reader.verify_full_checksum().unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        Ok(())
    }

    #[test]
    fn tombstone_prevents_zombie_key_resurrection_across_flush() -> io::Result<()> {
        let dir = TempDirGuard::new("zombie");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100; // Tự chủ động gọi flush
        let mut engine = MiniLsmEngine::open(&dir.path, cfg)?;

        engine.put("user:1", "Alice")?;
        engine.put("user:2", "Bob")?;
        engine.flush_memtable()?; // Bob nằm bền vững trong L0_000001

        // Xóa Bob -> bia mộ phải chặn không cho đọc nhầm bản cũ trong L0_000001!
        engine.delete("user:2")?;
        assert_eq!(engine.get("user:2")?, None);

        // Xả tiếp bia mộ xuống L0_000002 -> Bob vẫn phải chết!
        engine.flush_memtable()?;
        assert_eq!(engine.l0_count(), 2);
        assert_eq!(engine.get("user:2")?, None);
        assert_eq!(engine.get("user:1")?, Some("Alice".to_string()));
        Ok(())
    }

    #[test]
    fn newer_l0_overrides_older_l0_and_l1() -> io::Result<()> {
        let dir = TempDirGuard::new("override");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100;
        let mut engine = MiniLsmEngine::open(&dir.path, cfg)?;

        engine.put("k", "v1")?;
        engine.flush_memtable()?;
        engine.compact_all()?; // v1 nằm ở L1

        engine.put("k", "v2")?;
        engine.flush_memtable()?; // v2 nằm ở L0 cũ

        engine.put("k", "v3")?;
        engine.flush_memtable()?; // v3 nằm ở L0 mới nhất

        engine.put("k", "v4")?; // v4 nằm trong MemTable
        assert_eq!(engine.get("k")?, Some("v4".to_string()));

        engine.flush_memtable()?; // v4 xuống L0 mới nhất
        assert_eq!(engine.get("k")?, Some("v4".to_string()));
        Ok(())
    }

    #[test]
    fn flush_resets_wal_and_persists_manifest_watermark() -> io::Result<()> {
        let dir = TempDirGuard::new("flush_wal");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100;
        let mut engine = MiniLsmEngine::open(&dir.path, cfg.clone())?;

        for i in 0..5 {
            engine.put(&format!("k{i}"), &format!("v{i}"))?;
        }
        assert!(engine.wal_file_len()? > WAL_HEADER_SIZE as u64);

        let sst_id = engine.flush_memtable()?.expect("phải sinh SSTable");
        assert_eq!(sst_id, 1);
        assert_eq!(engine.memtable_len(), 0);
        assert_eq!(engine.wal_file_len()?, WAL_HEADER_SIZE as u64);
        assert_eq!(engine.metrics().flushes, 1);
        drop(engine);

        let mut reopened = MiniLsmEngine::open(&dir.path, cfg)?;
        assert_eq!(reopened.memtable_len(), 0);
        assert_eq!(reopened.l0_count(), 1);
        assert_eq!(reopened.get("k3")?, Some("v3".to_string()));
        Ok(())
    }

    #[test]
    fn compaction_merges_levels_drops_tombstones_and_splits_l1() -> io::Result<()> {
        let dir = TempDirGuard::new("compact_split");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100;
        cfg.l1_max_entries_per_table = 3; // Mỗi tệp L1 tối đa 3 khóa
        let mut engine = MiniLsmEngine::open(&dir.path, cfg.clone())?;

        // Lượt 1: 6 khóa
        for i in 0..6 {
            engine.put(&format!("item:{i:02}"), &format!("old_{i}"))?;
        }
        engine.flush_memtable()?;

        // Lượt 2: ghi đè 2 khóa và xóa 2 khóa
        engine.put("item:00", "new_0")?;
        engine.put("item:05", "new_5")?;
        engine.delete("item:02")?;
        engine.delete("item:04")?;
        engine.put("item:06", "live_6")?;
        engine.put("item:07", "live_7")?;
        engine.flush_memtable()?;

        let report = engine.compact_all()?;
        assert_eq!(report.input_tables, 2);
        assert_eq!(report.overwritten_versions_dropped, 4);
        assert_eq!(report.tombstones_dropped, 2);
        assert_eq!(report.output_entries, 6); // còn 00, 01, 03, 05, 06, 07
        assert_eq!(report.output_tables, 2); // chia 2 phân đoạn L1 (mỗi đoạn 3 khóa)
        assert_eq!(engine.l0_count(), 0);
        assert_eq!(engine.l1_count(), 2);

        // Xác nhận 2 phân đoạn L1 hoàn toàn không chồng lấn khoảng khóa
        let l1 = engine.l1_tables();
        assert!(l1[0].max_key() < l1[1].min_key());
        engine.verify_all_sstables()?;

        assert_eq!(engine.get("item:00")?, Some("new_0".to_string()));
        assert_eq!(engine.get("item:02")?, None);
        assert_eq!(engine.get("item:04")?, None);
        assert_eq!(engine.get("item:07")?, Some("live_7".to_string()));
        drop(engine);

        // Mở lại sau nén gộp để xác nhận MANIFEST trỏ chính xác sang các tệp L1 mới
        let mut reopened = MiniLsmEngine::open(&dir.path, cfg)?;
        assert_eq!(reopened.l0_count(), 0);
        assert_eq!(reopened.l1_count(), 2);
        assert_eq!(reopened.get("item:05")?, Some("new_5".to_string()));
        Ok(())
    }

    #[test]
    fn compaction_removes_all_tables_when_all_keys_deleted() -> io::Result<()> {
        let dir = TempDirGuard::new("compact_empty");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100;
        let mut engine = MiniLsmEngine::open(&dir.path, cfg)?;

        engine.put("a", "1")?;
        engine.put("b", "2")?;
        engine.flush_memtable()?;

        engine.delete("a")?;
        engine.delete("b")?;
        engine.flush_memtable()?;

        let report = engine.compact_all()?;
        assert_eq!(report.tombstones_dropped, 2);
        assert_eq!(report.output_entries, 0);
        assert_eq!(report.output_tables, 0);
        assert_eq!(engine.l0_count(), 0);
        assert_eq!(engine.l1_count(), 0);
        assert_eq!(engine.get("a")?, None);
        Ok(())
    }

    #[test]
    fn bloom_filter_skips_disk_reads_for_missing_keys() -> io::Result<()> {
        let dir = TempDirGuard::new("bloom_skips");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100;
        let mut engine = MiniLsmEngine::open(&dir.path, cfg)?;

        for i in 0..40 {
            engine.put(&format!("a_{i:03}"), "payload")?;
        }
        engine.flush_memtable()?;

        // Đọc 39 khóa nằm TRONG dải [a_000..a_039] nhưng KHÔNG tồn tại (ví dụ "a_010_nope"):
        // phạm vi min..max lọt qua nên Bloom Filter phải đứng ra chặn đọc đĩa!
        for i in 0..39 {
            let missing = format!("a_{i:03}_nope");
            assert_eq!(engine.get(&missing)?, None);
        }
        // Đọc khóa nằm NGOÀI dải [a_000..a_039] -> bị chặn ở tầng range_skips trước Bloom!
        assert_eq!(engine.get("z_999")?, None);
        let m = engine.metrics();
        assert_eq!(m.range_skips, 1);
        assert!(
            m.bloom_skips >= 35,
            "Bloom Filter phải chặn phần lớn lượt đọc đĩa thừa: skips={}",
            m.bloom_skips
        );
        assert!(m.sst_disk_reads <= 4);
        Ok(())
    }

    #[test]
    fn write_batch_group_commit_uses_single_wal_sync_and_recovers() -> io::Result<()> {
        let dir = TempDirGuard::new("group_commit");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100;
        {
            let mut engine = MiniLsmEngine::open(&dir.path, cfg.clone())?;
            engine.write_batch(&[
                BatchOp::Put("b1", "v1"),
                BatchOp::Put("b2", "v2"),
                BatchOp::Put("b3", "v3"),
                BatchOp::Delete("b2"),
                BatchOp::Put("b4", "v4"),
            ])?;
            let m = engine.metrics();
            assert_eq!(m.wal_writes, 5);
            assert_eq!(m.wal_syncs, 1);
        }
        let mut reopened = MiniLsmEngine::open(&dir.path, cfg)?;
        assert_eq!(reopened.get("b1")?, Some("v1".to_string()));
        assert_eq!(reopened.get("b2")?, None);
        assert_eq!(reopened.get("b4")?, Some("v4".to_string()));
        Ok(())
    }

    #[test]
    fn auto_flush_and_auto_compaction_trigger_on_thresholds() -> io::Result<()> {
        let dir = TempDirGuard::new("auto_trigger");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 3;
        cfg.l0_compaction_trigger = 3;
        let mut engine = MiniLsmEngine::open(&dir.path, cfg)?;

        // 9 lần put => 3 lần xả MemTable => chạm trigger L0=3 => tự động nén sang L1!
        for i in 0..9 {
            engine.put(&format!("auto:{i:02}"), &format!("v{i}"))?;
        }
        let m = engine.metrics();
        assert_eq!(m.flushes, 3);
        assert_eq!(m.compactions, 1);
        assert_eq!(engine.l0_count(), 0);
        assert!(engine.l1_count() >= 1);
        assert_eq!(engine.get("auto:04")?, Some("v4".to_string()));
        Ok(())
    }

    #[test]
    fn range_scan_merges_memtable_l0_and_l1_without_zombies() -> io::Result<()> {
        let dir = TempDirGuard::new("range_scan");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100;
        let mut engine = MiniLsmEngine::open(&dir.path, cfg)?;

        engine.put("k01", "old1")?;
        engine.put("k02", "old2")?;
        engine.put("k03", "old3")?;
        engine.flush_memtable()?;
        engine.compact_all()?; // k01..k03 ở L1

        engine.put("k02", "l0_2")?;
        engine.put("k04", "l0_4")?;
        engine.flush_memtable()?; // k02, k04 ở L0

        engine.delete("k03")?; // bia mộ ở MemTable
        engine.put("k05", "mem_5")?;

        let rows = engine.scan_range("k02", "k05")?;
        assert_eq!(
            rows,
            vec![
                ("k02".to_string(), "l0_2".to_string()),
                ("k04".to_string(), "l0_4".to_string()),
                ("k05".to_string(), "mem_5".to_string()),
            ]
        );
        assert!(engine.scan_range("k99", "k00")?.is_empty());
        Ok(())
    }

    #[test]
    fn crash_after_manifest_update_before_wal_reset_skips_flushed_seq() -> io::Result<()> {
        let dir = TempDirGuard::new("manifest_watermark");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100;
        {
            let mut engine = MiniLsmEngine::open(&dir.path, cfg.clone())?;
            engine.put("x1", "10")?;
            engine.put("x2", "20")?;
            // Lưu bản sao WAL có cả x1, x2 trước khi flush
            let wal_backup = fs::read(dir.path.join("wal.log"))?;
            engine.flush_memtable()?;
            // Giả lập sập nguồn ngay sau khi MANIFEST cập nhật nhưng WAL chưa kịp cắt trắng!
            fs::write(dir.path.join("wal.log"), wal_backup)?;
        }

        let mut recovered = MiniLsmEngine::open(&dir.path, cfg)?;
        // Nhờ flushed_seq trong MANIFEST, MemTable không bị phát lại trùng dữ liệu đã xả
        assert_eq!(recovered.memtable_len(), 0);
        assert_eq!(recovered.l0_count(), 1);
        assert_eq!(recovered.get("x1")?, Some("10".to_string()));
        assert_eq!(recovered.get("x2")?, Some("20".to_string()));
        Ok(())
    }

    #[test]
    fn open_cleans_up_orphan_tmp_and_unreferenced_sst_files() -> io::Result<()> {
        let dir = TempDirGuard::new("orphan_cleanup");
        let mut cfg = test_config();
        cfg.memtable_max_entries = 100;
        {
            let mut engine = MiniLsmEngine::open(&dir.path, cfg.clone())?;
            engine.put("live", "yes")?;
            engine.flush_memtable()?;
        }
        // Tạo tệp rác còn sót lại từ lần sập nguồn giữa chừng compaction
        let tmp_orphan = dir.path.join("orphan.sst.tmp");
        let sst_orphan = dir.path.join("sst_L1_999999.sst");
        fs::write(&tmp_orphan, b"partial")?;
        fs::write(&sst_orphan, b"unreferenced")?;

        let mut reopened = MiniLsmEngine::open(&dir.path, cfg)?;
        assert!(!tmp_orphan.exists());
        assert!(!sst_orphan.exists());
        assert_eq!(reopened.get("live")?, Some("yes".to_string()));
        Ok(())
    }

    #[cfg(all(test, unix))]
    #[test]
    fn unix_directory_sync_and_restricted_wal_permissions() -> io::Result<()> {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let dir = TempDirGuard::new("unix_perm");
        let secret_wal = dir.path.join("secure_wal.log");
        {
            let f = OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&secret_wal)?;
            f.sync_all()?;
        }
        let mode = fs::metadata(&secret_wal)?.permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        sync_parent_dir(&secret_wal)?;

        let mut engine = MiniLsmEngine::open(&dir.path, test_config())?;
        engine.put("unix_key", "ok")?;
        assert_eq!(engine.get("unix_key")?, Some("ok".to_string()));
        Ok(())
    }
}
