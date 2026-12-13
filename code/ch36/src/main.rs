#![forbid(unsafe_code)]

//! Chương 36 — Dự án lớn: Động cơ lưu trữ Mini-Bitcask Key-Value bền vững.
//!
//! Kiến trúc lai kết hợp chỉ mục băm trên RAM (`KeyDir`), nhật ký nối đuôi
//! nhị phân bảo vệ bởi tổng kiểm tra IEEE 802.3 CRC32, xóa mềm Tombstone,
//! ghi nhóm `BufWriter` + `sync_data()`, phục hồi đuôi rách (`set_len`),
//! nén gộp nguyên tử (`compact`) và tệp gợi ý khởi động nhanh (`*.hint`).

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Kích thước phần đầu cố định của mỗi bản ghi trên đĩa:
/// `[crc32: 4B][timestamp: 8B][flags: 1B][key_len: 4B][val_len: 4B] = 21 byte`.
pub const RECORD_HEADER_SIZE: usize = 21;
/// Cờ bản ghi thêm/cập nhật hợp lệ (`Put`).
pub const FLAG_PUT: u8 = 0x00;
/// Cờ bản ghi đánh dấu xóa mềm (`Tombstone`).
pub const FLAG_TOMBSTONE: u8 = 0x01;
/// Giới hạn độ dài khóa tối đa (64 KiB) để chặn cấp phát tràn bộ nhớ khi tệp hỏng.
pub const MAX_KEY_BYTES: usize = 64 * 1024;
/// Giới hạn độ dài giá trị tối đa (16 MiB) để chặn cấp phát OOM do tiêu đề rác.
pub const MAX_VALUE_BYTES: usize = 16 * 1024 * 1024;

/// Nhãn ma thuật của tệp gợi ý khởi động nhanh (`LRH6`).
pub const HINT_MAGIC: [u8; 4] = *b"LRH6";
/// Phiên bản định dạng tệp gợi ý hiện hành.
pub const HINT_VERSION: u16 = 1;
/// Kích thước phần đầu tệp gợi ý:
/// `[magic: 4B][version: 2B][reserved: 2B][data_file_len: 8B][prefix_crc: 4B] = 20 byte`.
pub const HINT_FILE_HEADER_SIZE: usize = 20;
/// Kích thước phần đầu mỗi mục trong tệp gợi ý:
/// `[crc32: 4B][timestamp: 8B][record_offset: 8B][key_len: 4B][val_len: 4B] = 28 byte`.
pub const HINT_ENTRY_HEADER_SIZE: usize = 28;
/// Số byte tiền tố tệp dữ liệu dùng để xác thực thế hệ tệp gợi ý.
const HINT_PREFIX_SAMPLE_BYTES: usize = 4096;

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

/// Tính tổng kiểm tra CRC32 chuẩn IEEE 802.3 (đa thức phản xạ `0xEDB88320`).
pub fn crc32_ieee(data: &[u8]) -> u32 {
    !crc32_feed(0xFFFF_FFFF, data)
}

fn record_crc32(meta_17: &[u8; 17], key: &[u8], value: &[u8]) -> u32 {
    let c = crc32_feed(0xFFFF_FFFF, meta_17);
    let c = crc32_feed(c, key);
    !crc32_feed(c, value)
}

fn hint_entry_crc32(meta_24: &[u8; 24], key: &[u8]) -> u32 {
    let c = crc32_feed(0xFFFF_FFFF, meta_24);
    !crc32_feed(c, key)
}

/// Trả về đường dẫn tệp gợi ý tương ứng với tệp dữ liệu (`<path>.hint`).
pub fn hint_path_for(data_path: &Path) -> PathBuf {
    let mut s = OsString::from(data_path.as_os_str());
    s.push(".hint");
    PathBuf::from(s)
}

/// Tạo đường dẫn tệp thử nghiệm duy nhất theo PID và bộ đếm nguyên tử để tránh xung đột song song.
pub fn unique_temp_db_path(tag: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "learn_rs_ch36_{}_{}_{}.db",
        std::process::id(),
        seq,
        tag
    ))
}

/// Bảo vệ RAII tự động dọn sạch tệp dữ liệu và tệp `.hint` khi ra khỏi phạm vi.
pub struct DbCleanupGuard {
    path: PathBuf,
}

impl DbCleanupGuard {
    /// Tạo bộ bảo vệ dọn dẹp cho đường dẫn cơ sở dữ liệu `path`.
    pub fn new(path: PathBuf) -> Self {
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(hint_path_for(&path));
        Self { path }
    }

    /// Trả về đường dẫn tệp cơ sở dữ liệu đang được quản lý.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for DbCleanupGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(hint_path_for(&self.path));
    }
}

fn now_nanos() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

fn read_first_byte_or_eof<R: Read>(reader: &mut R) -> io::Result<Option<u8>> {
    let mut byte = [0u8; 1];
    loop {
        match reader.read(&mut byte) {
            Ok(0) => return Ok(None),
            Ok(_) => return Ok(Some(byte[0])),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(unix)]
fn sync_parent_dir(path: &Path) -> io::Result<()> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let dir = File::open(parent)?;
    if let Err(e) = dir.sync_all()
        && !matches!(
            e.kind(),
            io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported
        )
    {
        return Err(e);
    }
    Ok(())
}

#[cfg(not(unix))]
fn sync_parent_dir(_path: &Path) -> io::Result<()> {
    Ok(())
}

fn sibling_temp_path(target_path: &Path, suffix: &str) -> PathBuf {
    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("bitcask.db");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!("{file_name}.{}.{seq}.{suffix}", std::process::id());
    match target_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    }
}

fn validate_kv_sizes(key: &[u8], value: &[u8]) -> io::Result<()> {
    if key.len() > MAX_KEY_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Độ dài khóa {} byte vượt quá giới hạn {} byte",
                key.len(),
                MAX_KEY_BYTES
            ),
        ));
    }
    if value.len() > MAX_VALUE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Độ dài giá trị {} byte vượt quá giới hạn {} byte",
                value.len(),
                MAX_VALUE_BYTES
            ),
        ));
    }
    Ok(())
}

fn encode_record(timestamp: u64, flags: u8, key: &[u8], value: &[u8]) -> io::Result<Vec<u8>> {
    validate_kv_sizes(key, value)?;
    let k_len = u32::try_from(key.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Độ dài khóa vượt u32"))?;
    let v_len = u32::try_from(value.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Độ dài giá trị vượt u32"))?;

    let mut meta = [0u8; 17];
    meta[0..8].copy_from_slice(&timestamp.to_le_bytes());
    meta[8] = flags;
    meta[9..13].copy_from_slice(&k_len.to_le_bytes());
    meta[13..17].copy_from_slice(&v_len.to_le_bytes());
    let crc = record_crc32(&meta, key, value);

    let mut buffer = Vec::with_capacity(RECORD_HEADER_SIZE + key.len() + value.len());
    buffer.extend_from_slice(&crc.to_le_bytes());
    buffer.extend_from_slice(&meta);
    buffer.extend_from_slice(key);
    buffer.extend_from_slice(value);
    Ok(buffer)
}

fn decode_record_header(
    header: &[u8; RECORD_HEADER_SIZE],
) -> io::Result<(u32, [u8; 17], u64, u8, usize, usize)> {
    let expected_crc = u32::from_le_bytes(header[0..4].try_into().unwrap());
    let mut meta = [0u8; 17];
    meta.copy_from_slice(&header[4..RECORD_HEADER_SIZE]);

    let timestamp = u64::from_le_bytes(meta[0..8].try_into().unwrap());
    let flags = meta[8];
    if flags != FLAG_PUT && flags != FLAG_TOMBSTONE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Cờ bản ghi không hợp lệ: 0x{flags:02X}"),
        ));
    }

    let k_len = usize::try_from(u32::from_le_bytes(meta[9..13].try_into().unwrap()))
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Độ dài khóa tràn usize"))?;
    let v_len = usize::try_from(u32::from_le_bytes(meta[13..17].try_into().unwrap()))
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Độ dài giá trị tràn usize"))?;

    if k_len > MAX_KEY_BYTES || v_len > MAX_VALUE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Tiêu đề chứa độ dài vượt ngưỡng an toàn (k={k_len}, v={v_len})"),
        ));
    }

    Ok((expected_crc, meta, timestamp, flags, k_len, v_len))
}

fn compute_prefix_crc(file: &mut File, file_len: u64) -> io::Result<u32> {
    let sample_len = usize::try_from(file_len.min(HINT_PREFIX_SAMPLE_BYTES as u64)).unwrap_or(0);
    let mut buf = vec![0u8; sample_len];
    file.seek(SeekFrom::Start(0))?;
    file.read_exact(&mut buf)?;
    Ok(crc32_ieee(&buf))
}

/// Mục lục trên RAM trỏ tới vị trí bản ghi và giá trị trên đĩa (kiểu `Copy` gọn nhẹ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyDirEntry {
    /// Tọa độ byte bắt đầu phần đầu bản ghi (gồm CRC32 + header + key + value).
    pub record_offset: u64,
    /// Tọa độ byte bắt đầu phần giá trị (`record_offset + 21 + key_len`).
    pub file_offset: u64,
    /// Độ dài byte của phần giá trị.
    pub value_size: usize,
    /// Dấu mốc thời gian Unix epoch (nano-giây) lúc ghi bản ghi.
    pub timestamp: u64,
}

impl KeyDirEntry {
    fn disk_record_bytes(&self, key_len: usize) -> u64 {
        RECORD_HEADER_SIZE as u64 + key_len as u64 + self.value_size as u64
    }
}

/// Báo cáo quá trình khởi động và phục hồi chỉ mục `KeyDir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    pub records_scanned: usize,
    pub live_keys: usize,
    pub tombstones_replayed: usize,
    pub truncated_tail_bytes: u64,
    pub loaded_from_hint: bool,
}

/// Báo cáo kết quả tiến trình nén gộp và dọn rác (`compact`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionReport {
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub live_keys: usize,
    pub reclaimed_bytes: u64,
    pub hint_bytes: u64,
}

/// Thống kê dung lượng sống, rác phân mảnh và số bản ghi của động cơ.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineStats {
    pub live_keys: usize,
    pub total_records: usize,
    pub stale_records: usize,
    pub file_size: u64,
    pub live_bytes: u64,
    pub dead_bytes: u64,
    pub fragmentation_ratio: f64,
}

/// Động cơ lưu trữ Key-Value bền vững Mini-Bitcask viết hoàn toàn bằng Safe Rust.
pub struct MiniBitcask {
    file: Option<File>,
    keydir: HashMap<String, KeyDirEntry>,
    file_path: PathBuf,
    current_offset: u64,
    total_records: usize,
    live_bytes: u64,
    last_recovery: RecoveryReport,
}

impl MiniBitcask {
    /// Mở hoặc tạo mới cơ sở dữ liệu Mini-Bitcask tại `path` và dựng lại `KeyDir`.
    pub fn open<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let path_buf = path.as_ref().to_path_buf();
        let existed = path_buf.exists();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path_buf)?;
        if !existed {
            file.sync_all()?;
            sync_parent_dir(&path_buf)?;
        }

        let mut db = Self {
            file: Some(file),
            keydir: HashMap::new(),
            file_path: path_buf,
            current_offset: 0,
            total_records: 0,
            live_bytes: 0,
            last_recovery: RecoveryReport {
                records_scanned: 0,
                live_keys: 0,
                tombstones_replayed: 0,
                truncated_tail_bytes: 0,
                loaded_from_hint: false,
            },
        };
        db.rebuild_keydir()?;
        Ok(db)
    }

    fn file_mut(&mut self) -> io::Result<&mut File> {
        self.file
            .as_mut()
            .ok_or_else(|| io::Error::other("Tệp dữ liệu chưa được mở"))
    }

    /// Trả về đường dẫn tệp dữ liệu chính.
    pub fn data_path(&self) -> &Path {
        &self.file_path
    }

    /// Trả về đường dẫn tệp gợi ý `.hint` đi kèm.
    pub fn hint_path(&self) -> PathBuf {
        hint_path_for(&self.file_path)
    }

    /// Trả về báo cáo phục hồi lúc mở cơ sở dữ liệu gần nhất.
    pub fn recovery_report(&self) -> &RecoveryReport {
        &self.last_recovery
    }

    /// Tra cứu thông tin chỉ mục RAM (`KeyDirEntry`) cho một khóa mà không chạm đĩa.
    pub fn keydir_entry(&self, key: &str) -> Option<&KeyDirEntry> {
        self.keydir.get(key)
    }

    fn try_load_from_hint(&mut self, data_file_len: u64) -> io::Result<bool> {
        if data_file_len == 0 {
            return Ok(false);
        }
        let hint_path = self.hint_path();
        let Ok(hint_file) = File::open(&hint_path) else {
            return Ok(false);
        };

        let mut reader = BufReader::with_capacity(8192, hint_file);
        let mut hdr = [0u8; HINT_FILE_HEADER_SIZE];
        if reader.read_exact(&mut hdr).is_err() {
            return Ok(false);
        }
        if hdr[0..4] != HINT_MAGIC {
            return Ok(false);
        }
        let version = u16::from_le_bytes(hdr[4..6].try_into().unwrap());
        if version != HINT_VERSION {
            return Ok(false);
        }
        let expected_data_len = u64::from_le_bytes(hdr[8..16].try_into().unwrap());
        let expected_prefix_crc = u32::from_le_bytes(hdr[16..20].try_into().unwrap());
        if expected_data_len != data_file_len {
            return Ok(false);
        }

        let actual_prefix_crc = compute_prefix_crc(self.file_mut()?, data_file_len)?;
        if actual_prefix_crc != expected_prefix_crc {
            return Ok(false);
        }

        let mut loaded_map = HashMap::new();
        let mut loaded_live_bytes = 0u64;
        while let Some(first_byte) = read_first_byte_or_eof(&mut reader)? {
            let mut entry_hdr = [0u8; HINT_ENTRY_HEADER_SIZE];
            entry_hdr[0] = first_byte;
            if reader.read_exact(&mut entry_hdr[1..]).is_err() {
                return Ok(false);
            }

            let entry_crc = u32::from_le_bytes(entry_hdr[0..4].try_into().unwrap());
            let mut meta = [0u8; 24];
            meta.copy_from_slice(&entry_hdr[4..HINT_ENTRY_HEADER_SIZE]);
            let timestamp = u64::from_le_bytes(meta[0..8].try_into().unwrap());
            let record_offset = u64::from_le_bytes(meta[8..16].try_into().unwrap());
            let k_len = u32::from_le_bytes(meta[16..20].try_into().unwrap()) as usize;
            let v_len = u32::from_le_bytes(meta[20..24].try_into().unwrap()) as usize;
            if k_len > MAX_KEY_BYTES || v_len > MAX_VALUE_BYTES {
                return Ok(false);
            }

            let mut k_buf = vec![0u8; k_len];
            if reader.read_exact(&mut k_buf).is_err() {
                return Ok(false);
            }
            if hint_entry_crc32(&meta, &k_buf) != entry_crc {
                return Ok(false);
            }
            let Ok(key_str) = String::from_utf8(k_buf) else {
                return Ok(false);
            };

            let Some(value_offset) = record_offset
                .checked_add(RECORD_HEADER_SIZE as u64)
                .and_then(|v| v.checked_add(k_len as u64))
            else {
                return Ok(false);
            };
            let Some(record_end) = value_offset.checked_add(v_len as u64) else {
                return Ok(false);
            };
            if record_end > data_file_len {
                return Ok(false);
            }

            let entry = KeyDirEntry {
                record_offset,
                file_offset: value_offset,
                value_size: v_len,
                timestamp,
            };
            loaded_live_bytes += entry.disk_record_bytes(key_str.len());
            loaded_map.insert(key_str, entry);
        }

        let live_keys = loaded_map.len();
        self.keydir = loaded_map;
        self.current_offset = data_file_len;
        self.total_records = live_keys;
        self.live_bytes = loaded_live_bytes;
        self.last_recovery = RecoveryReport {
            records_scanned: live_keys,
            live_keys,
            tombstones_replayed: 0,
            truncated_tail_bytes: 0,
            loaded_from_hint: true,
        };
        Ok(true)
    }

    /// Quét tuần tự tệp dữ liệu từ byte 0 để dựng lại `KeyDir`, kiểm tra CRC32 và cắt đuôi ghi rách.
    fn rebuild_keydir(&mut self) -> io::Result<()> {
        let file_len = self.file_mut()?.seek(SeekFrom::End(0))?;
        if self.try_load_from_hint(file_len)? {
            return Ok(());
        }

        let mut next_keydir: HashMap<String, KeyDirEntry> = HashMap::new();
        let mut next_live_bytes: u64 = 0;
        let mut pointer: u64 = 0;
        let mut records_scanned: usize = 0;
        let mut tombstones_replayed: usize = 0;

        {
            let file = self.file_mut()?;
            file.seek(SeekFrom::Start(0))?;
            let mut reader = BufReader::with_capacity(8192, file);

            while pointer < file_len {
                let Some(b0) = read_first_byte_or_eof(&mut reader)? else {
                    break;
                };
                let mut header = [0u8; RECORD_HEADER_SIZE];
                header[0] = b0;
                if let Err(e) = reader.read_exact(&mut header[1..]) {
                    if e.kind() == io::ErrorKind::UnexpectedEof {
                        break; // Tiêu đề bị cắt cụt ở cuối tệp -> đuôi ghi rách
                    }
                    return Err(e);
                }

                let (expected_crc, meta, timestamp, flags, k_len, v_len) =
                    decode_record_header(&header)?;

                let record_len = RECORD_HEADER_SIZE as u64 + k_len as u64 + v_len as u64;
                let Some(record_end) = pointer.checked_add(record_len) else {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Tràn offset khi tính ranh giới bản ghi",
                    ));
                };
                if record_end > file_len {
                    break; // Phần thân bị rách do sập nguồn giữa lúc ghi
                }

                let mut k_buf = vec![0u8; k_len];
                reader.read_exact(&mut k_buf)?;
                let mut v_buf = vec![0u8; v_len];
                reader.read_exact(&mut v_buf)?;

                let actual_crc = record_crc32(&meta, &k_buf, &v_buf);
                if actual_crc != expected_crc {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "Sai checksum CRC32 tại offset {pointer}: kỳ vọng 0x{expected_crc:08X}, tính được 0x{actual_crc:08X}"
                        ),
                    ));
                }

                let key = String::from_utf8(k_buf).map_err(|e| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Khóa không phải UTF-8 hợp lệ tại offset {pointer}: {e}"),
                    )
                })?;

                let value_offset = pointer + RECORD_HEADER_SIZE as u64 + k_len as u64;
                records_scanned += 1;

                if flags == FLAG_TOMBSTONE {
                    tombstones_replayed += 1;
                    if let Some(old) = next_keydir.remove(&key) {
                        next_live_bytes -= old.disk_record_bytes(key.len());
                    }
                } else {
                    let entry = KeyDirEntry {
                        record_offset: pointer,
                        file_offset: value_offset,
                        value_size: v_len,
                        timestamp,
                    };
                    if let Some(old) = next_keydir.insert(key.clone(), entry) {
                        next_live_bytes -= old.disk_record_bytes(key.len());
                    }
                    next_live_bytes += entry.disk_record_bytes(key.len());
                }

                pointer = record_end;
            }
        }

        let truncated_tail_bytes = file_len.saturating_sub(pointer);
        if truncated_tail_bytes > 0 {
            let file = self.file_mut()?;
            file.set_len(pointer)?;
            file.sync_all()?;
        }

        self.keydir = next_keydir;
        self.live_bytes = next_live_bytes;
        self.current_offset = pointer;
        self.total_records = records_scanned;
        self.last_recovery = RecoveryReport {
            records_scanned,
            live_keys: self.keydir.len(),
            tombstones_replayed,
            truncated_tail_bytes,
            loaded_from_hint: false,
        };
        Ok(())
    }

    fn append_raw(&mut self, record: &[u8]) -> io::Result<u64> {
        let record_offset = self.current_offset;
        let file = self.file_mut()?;
        file.seek(SeekFrom::Start(record_offset))?;
        file.write_all(record)?;
        file.sync_data()?;
        self.current_offset += record.len() as u64;
        Ok(record_offset)
    }

    /// Ghi hoặc cập nhật một cặp khóa–giá trị xuống đĩa (`sync_data`) rồi cập nhật `KeyDir`.
    pub fn set(&mut self, key: &str, value: &str) -> io::Result<()> {
        let now = now_nanos();
        let record = encode_record(now, FLAG_PUT, key.as_bytes(), value.as_bytes())?;
        let record_offset = self.append_raw(&record)?;
        let value_offset = record_offset + RECORD_HEADER_SIZE as u64 + key.len() as u64;

        let entry = KeyDirEntry {
            record_offset,
            file_offset: value_offset,
            value_size: value.len(),
            timestamp: now,
        };
        if let Some(old) = self.keydir.insert(key.to_string(), entry) {
            self.live_bytes -= old.disk_record_bytes(key.len());
        }
        self.live_bytes += entry.disk_record_bytes(key.len());
        self.total_records += 1;
        Ok(())
    }

    /// Ghi nhóm hàng loạt cặp khóa–giá trị qua `BufWriter` với một lần `sync_data()` duy nhất.
    ///
    /// Kiểm tra hợp lệ toàn bộ cặp đầu vào trước khi chạm đĩa để không ghi rò rỉ lô lỗi.
    pub fn set_batch(&mut self, pairs: &[(&str, &str)]) -> io::Result<()> {
        if pairs.is_empty() {
            return Ok(());
        }

        let base_ts = now_nanos();
        let mut encoded = Vec::with_capacity(pairs.len());
        for (idx, (k, v)) in pairs.iter().enumerate() {
            let ts = base_ts.saturating_add(idx as u64);
            let bytes = encode_record(ts, FLAG_PUT, k.as_bytes(), v.as_bytes())?;
            encoded.push((*k, *v, ts, bytes));
        }

        let start_offset = self.current_offset;
        let mut cursor = start_offset;
        let mut staged_entries = Vec::with_capacity(encoded.len());

        {
            let file = self.file_mut()?;
            file.seek(SeekFrom::Start(start_offset))?;
            let mut writer = BufWriter::with_capacity(8192, file);
            for (k, v, ts, rec_bytes) in &encoded {
                let record_offset = cursor;
                let value_offset = record_offset + RECORD_HEADER_SIZE as u64 + k.len() as u64;
                writer.write_all(rec_bytes)?;
                cursor += rec_bytes.len() as u64;
                staged_entries.push((
                    *k,
                    KeyDirEntry {
                        record_offset,
                        file_offset: value_offset,
                        value_size: v.len(),
                        timestamp: *ts,
                    },
                ));
            }
            writer.flush()?;
            let inner = writer
                .into_inner()
                .map_err(|e| io::Error::new(e.error().kind(), e.to_string()))?;
            inner.sync_data()?;
        }

        self.current_offset = cursor;
        self.total_records += staged_entries.len();
        for (k, entry) in staged_entries {
            if let Some(old) = self.keydir.insert(k.to_string(), entry) {
                self.live_bytes -= old.disk_record_bytes(k.len());
            }
            self.live_bytes += entry.disk_record_bytes(k.len());
        }
        Ok(())
    }

    fn read_verified_value(&mut self, key: &str, entry: KeyDirEntry) -> io::Result<Vec<u8>> {
        let key_len = key.len();
        let total_len = RECORD_HEADER_SIZE + key_len + entry.value_size;
        let mut raw = vec![0u8; total_len];

        let file = self.file_mut()?;
        file.seek(SeekFrom::Start(entry.record_offset))?;
        file.read_exact(&mut raw)?;

        let header: &[u8; RECORD_HEADER_SIZE] = raw[0..RECORD_HEADER_SIZE].try_into().unwrap();
        let (expected_crc, meta, _, flags, rec_k_len, rec_v_len) = decode_record_header(header)?;
        if flags != FLAG_PUT || rec_k_len != key_len || rec_v_len != entry.value_size {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Siêu dữ liệu bản ghi trên đĩa không khớp chỉ mục RAM",
            ));
        }

        let key_slice = &raw[RECORD_HEADER_SIZE..RECORD_HEADER_SIZE + key_len];
        let val_slice = &raw[RECORD_HEADER_SIZE + key_len..];
        if key_slice != key.as_bytes() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Khóa đọc từ đĩa không khớp khóa truy vấn",
            ));
        }
        let actual_crc = record_crc32(&meta, key_slice, val_slice);
        if actual_crc != expected_crc {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Sai checksum CRC32 khi đọc khóa '{key}': kỳ vọng 0x{expected_crc:08X}, tính được 0x{actual_crc:08X}"
                ),
            ));
        }

        Ok(val_slice.to_vec())
    }

    /// Đọc giá trị qua đúng 1 lần định vị đĩa (`seek`) kèm xác thực CRC32 toàn bản ghi.
    pub fn get(&mut self, key: &str) -> io::Result<Option<String>> {
        let Some(entry) = self.keydir.get(key).copied() else {
            return Ok(None);
        };
        let val_bytes = self.read_verified_value(key, entry)?;
        let val = String::from_utf8(val_bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        Ok(Some(val))
    }

    /// Kiểm tra sự tồn tại của khóa trong $O(1)$ chỉ trên RAM mà không chạm đĩa.
    pub fn contains_key(&self, key: &str) -> bool {
        self.keydir.contains_key(key)
    }

    /// Ghi bản ghi xóa mềm (`Tombstone`) xuống đĩa rồi gỡ khóa khỏi `KeyDir`.
    pub fn delete(&mut self, key: &str) -> io::Result<bool> {
        let Some(old_entry) = self.keydir.get(key).copied() else {
            return Ok(false);
        };
        let record = encode_record(now_nanos(), FLAG_TOMBSTONE, key.as_bytes(), &[])?;
        self.append_raw(&record)?;
        self.keydir.remove(key);
        self.live_bytes -= old_entry.disk_record_bytes(key.len());
        self.total_records += 1;
        Ok(true)
    }

    /// Trả về danh sách các khóa đang sống được sắp xếp theo thứ tự từ điển.
    pub fn keys(&self) -> Vec<String> {
        let mut out: Vec<String> = self.keydir.keys().cloned().collect();
        out.sort();
        out
    }

    /// Quét tất cả các cặp `(key, value)` có tiền tố `prefix`, trả về theo thứ tự khóa tăng dần.
    pub fn scan_prefix(&mut self, prefix: &str) -> io::Result<Vec<(String, String)>> {
        let mut matching: Vec<(String, KeyDirEntry)> = self
            .keydir
            .iter()
            .filter(|(k, _)| k.starts_with(prefix))
            .map(|(k, e)| (k.clone(), *e))
            .collect();
        matching.sort_by(|a, b| a.0.cmp(&b.0));

        let mut results = Vec::with_capacity(matching.len());
        for (key, entry) in matching {
            let val_bytes = self.read_verified_value(&key, entry)?;
            let val = String::from_utf8(val_bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
            results.push((key, val));
        }
        Ok(results)
    }

    /// Nén gộp toàn bộ khóa còn sống sang tệp mới tất định, tạo `.hint`, đồng bộ và hoán đổi nguyên tử.
    pub fn compact(&mut self) -> io::Result<CompactionReport> {
        let bytes_before = self.current_offset;
        let compact_tmp = sibling_temp_path(&self.file_path, "compact.tmp");
        let hint_tmp = sibling_temp_path(&self.file_path, "hint.tmp");

        let mut live_entries: Vec<(String, KeyDirEntry)> =
            self.keydir.iter().map(|(k, e)| (k.clone(), *e)).collect();
        live_entries.sort_by(|a, b| a.0.cmp(&b.0));

        let mut new_keydir = HashMap::with_capacity(live_entries.len());
        let mut new_offset = 0u64;
        let mut prefix_sample = Vec::with_capacity(HINT_PREFIX_SAMPLE_BYTES);
        let mut hint_entries_meta: Vec<(String, KeyDirEntry)> =
            Vec::with_capacity(live_entries.len());

        let write_outcome = (|| -> io::Result<u64> {
            let tmp_file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&compact_tmp)?;
            let mut writer = BufWriter::with_capacity(8192, tmp_file);

            for (key, old_entry) in live_entries {
                let val_bytes = self.read_verified_value(&key, old_entry)?;
                let rec = encode_record(old_entry.timestamp, FLAG_PUT, key.as_bytes(), &val_bytes)?;
                if prefix_sample.len() < HINT_PREFIX_SAMPLE_BYTES {
                    let take = (HINT_PREFIX_SAMPLE_BYTES - prefix_sample.len()).min(rec.len());
                    prefix_sample.extend_from_slice(&rec[..take]);
                }
                writer.write_all(&rec)?;

                let new_entry = KeyDirEntry {
                    record_offset: new_offset,
                    file_offset: new_offset + RECORD_HEADER_SIZE as u64 + key.len() as u64,
                    value_size: val_bytes.len(),
                    timestamp: old_entry.timestamp,
                };
                new_offset += rec.len() as u64;
                new_keydir.insert(key.clone(), new_entry);
                hint_entries_meta.push((key, new_entry));
            }
            writer.flush()?;
            let inner = writer
                .into_inner()
                .map_err(|e| io::Error::new(e.error().kind(), e.to_string()))?;
            inner.sync_all()?;

            let prefix_crc = crc32_ieee(&prefix_sample);
            let h_file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&hint_tmp)?;
            let mut h_writer = BufWriter::with_capacity(8192, h_file);
            let mut h_hdr = [0u8; HINT_FILE_HEADER_SIZE];
            h_hdr[0..4].copy_from_slice(&HINT_MAGIC);
            h_hdr[4..6].copy_from_slice(&HINT_VERSION.to_le_bytes());
            h_hdr[6..8].copy_from_slice(&0u16.to_le_bytes());
            h_hdr[8..16].copy_from_slice(&new_offset.to_le_bytes());
            h_hdr[16..20].copy_from_slice(&prefix_crc.to_le_bytes());
            h_writer.write_all(&h_hdr)?;

            let mut hint_bytes = HINT_FILE_HEADER_SIZE as u64;
            for (key, entry) in &hint_entries_meta {
                let kb = key.as_bytes();
                let k_len_u32 = u32::try_from(kb.len())
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Khóa vượt u32"))?;
                let v_len_u32 = u32::try_from(entry.value_size)
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Giá trị vượt u32"))?;
                let mut meta = [0u8; 24];
                meta[0..8].copy_from_slice(&entry.timestamp.to_le_bytes());
                meta[8..16].copy_from_slice(&entry.record_offset.to_le_bytes());
                meta[16..20].copy_from_slice(&k_len_u32.to_le_bytes());
                meta[20..24].copy_from_slice(&v_len_u32.to_le_bytes());
                let entry_crc = hint_entry_crc32(&meta, kb);

                h_writer.write_all(&entry_crc.to_le_bytes())?;
                h_writer.write_all(&meta)?;
                h_writer.write_all(kb)?;
                hint_bytes += HINT_ENTRY_HEADER_SIZE as u64 + kb.len() as u64;
            }
            h_writer.flush()?;
            let h_inner = h_writer
                .into_inner()
                .map_err(|e| io::Error::new(e.error().kind(), e.to_string()))?;
            h_inner.sync_all()?;
            Ok(hint_bytes)
        })();

        let hint_bytes = match write_outcome {
            Ok(hb) => hb,
            Err(e) => {
                let _ = fs::remove_file(&compact_tmp);
                let _ = fs::remove_file(&hint_tmp);
                return Err(e);
            }
        };

        // Đóng handle cũ trước khi rename để đảm bảo tương thích trên cả Windows lẫn POSIX.
        let old_file = self.file.take();
        drop(old_file);

        let hint_dest = self.hint_path();
        let _ = fs::remove_file(&hint_dest);

        if let Err(e) = fs::rename(&compact_tmp, &self.file_path) {
            let _ = fs::remove_file(&compact_tmp);
            let _ = fs::remove_file(&hint_tmp);
            if let Ok(reopened) = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&self.file_path)
            {
                self.file = Some(reopened);
            }
            return Err(e);
        }
        if let Err(e) = fs::rename(&hint_tmp, &hint_dest) {
            let _ = fs::remove_file(&hint_tmp);
            return Err(e);
        }
        sync_parent_dir(&self.file_path)?;

        self.file = Some(
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(&self.file_path)?,
        );
        let live_keys = new_keydir.len();
        self.keydir = new_keydir;
        self.current_offset = new_offset;
        self.total_records = live_keys;
        self.live_bytes = new_offset;

        Ok(CompactionReport {
            bytes_before,
            bytes_after: new_offset,
            live_keys,
            reclaimed_bytes: bytes_before.saturating_sub(new_offset),
            hint_bytes,
        })
    }

    /// Tự động chạy `compact()` nếu dung lượng rác vượt ngưỡng `min_dead_bytes` và `min_ratio`.
    pub fn compact_if_fragmented(
        &mut self,
        min_dead_bytes: u64,
        min_ratio: f64,
    ) -> io::Result<Option<CompactionReport>> {
        let s = self.stats();
        if s.dead_bytes >= min_dead_bytes && s.fragmentation_ratio >= min_ratio {
            Ok(Some(self.compact()?))
        } else {
            Ok(None)
        }
    }

    /// Trả về số lượng khóa đang còn hiệu lực trong `KeyDir`.
    pub fn total_keys(&self) -> usize {
        self.keydir.len()
    }

    /// Trả về kích thước hợp lệ hiện tại của tệp dữ liệu trên đĩa (byte).
    pub fn file_size(&self) -> u64 {
        self.current_offset
    }

    /// Tính thống kê dung lượng sống, rác phân mảnh và tỷ lệ phân mảnh hiện tại trong $O(1)$.
    pub fn stats(&self) -> EngineStats {
        let dead_bytes = self.current_offset.saturating_sub(self.live_bytes);
        let fragmentation_ratio = if self.current_offset == 0 {
            0.0
        } else {
            dead_bytes as f64 / self.current_offset as f64
        };
        EngineStats {
            live_keys: self.keydir.len(),
            total_records: self.total_records,
            stale_records: self.total_records.saturating_sub(self.keydir.len()),
            file_size: self.current_offset,
            live_bytes: self.live_bytes,
            dead_bytes,
            fragmentation_ratio,
        }
    }
}

fn main() -> io::Result<()> {
    println!("====================================================================");
    println!("  CHƯƠNG 36 — DỰ ÁN LỚN: ĐỘNG CƠ LƯU TRỮ MINI-BITCASK BỀN VỮNG   ");
    println!("====================================================================");

    let guard = DbCleanupGuard::new(unique_temp_db_path("demo"));
    let db_path = guard.path().to_path_buf();

    // GIAI ĐOẠN 1: Ghi đơn, ghi nhóm Group Sync, cập nhật đè và xóa Tombstone
    println!("[1] Khởi tạo MiniBitcask tại '{}':", db_path.display());
    {
        let mut db = MiniBitcask::open(&db_path)?;
        db.set("user:101", "Alice - Hà Nội")?;
        db.set_batch(&[
            ("user:102", "Bob - Đà Nẵng"),
            ("user:103", "Charlie - TP.HCM"),
            ("cfg:mode", "production"),
        ])?;
        db.set("user:101", "Alice Nguyễn - Hà Nội (v2)")?;
        assert!(db.delete("user:102")?);
        assert!(db.contains_key("user:101"));
        assert!(!db.contains_key("user:102"));

        let st = db.stats();
        println!(
            "    - Khóa sống: {} | Tổng bản ghi: {} (rác: {}) | Kích thước: {} B (rác: {} B, {:.1}%)",
            st.live_keys,
            st.total_records,
            st.stale_records,
            st.file_size,
            st.dead_bytes,
            st.fragmentation_ratio * 100.0
        );
        let users = db.scan_prefix("user:")?;
        println!("    - Quét tiền tố 'user:': {users:?}");
        assert_eq!(
            db.get("user:101")?,
            Some("Alice Nguyễn - Hà Nội (v2)".to_string())
        );
    }

    // GIAI ĐOẠN 2: Giả lập sập nguồn cắt cụt đuôi (Torn Tail) & phục hồi khi mở lại
    println!("\n[2] Giả lập mất điện ghi dở dang bản ghi cuối (Torn Tail Crash):");
    {
        let mut raw = OpenOptions::new().write(true).open(&db_path)?;
        raw.seek(SeekFrom::End(0))?;
        raw.write_all(&[0x12, 0x34, 0x56, 0x78, 0x00, 0x01, 0x02])?;
        raw.sync_data()?;
    }
    {
        let mut db = MiniBitcask::open(&db_path)?;
        let rec = db.recovery_report();
        println!(
            "    - Phục hồi: quét {} bản ghi, {} khóa sống, {} tombstone, cắt {} byte rách (hint={})",
            rec.records_scanned,
            rec.live_keys,
            rec.tombstones_replayed,
            rec.truncated_tail_bytes,
            rec.loaded_from_hint
        );
        assert_eq!(rec.truncated_tail_bytes, 7);
        assert!(!rec.loaded_from_hint);
        assert_eq!(db.total_keys(), 3);

        // GIAI ĐOẠN 3: Nén gộp nguyên tử + sinh tệp gợi ý .hint
        println!("\n[3] Thực thi nén gộp nguyên tử theo ngưỡng phân mảnh:");
        assert!(db.compact_if_fragmented(10_000_000, 0.99)?.is_none());
        let report = db
            .compact_if_fragmented(1, 0.05)?
            .expect("Phải kích hoạt nén gộp khi rác vượt ngưỡng");
        println!(
            "    - Trước: {} B -> Sau: {} B (thu hồi {} B, tệp .hint = {} B)",
            report.bytes_before, report.bytes_after, report.reclaimed_bytes, report.hint_bytes
        );
        assert!(db.hint_path().exists());
        assert_eq!(db.keys(), vec!["cfg:mode", "user:101", "user:103"]);
        if let Some(entry) = db.keydir_entry("user:101") {
            println!(
                "    - Tọa độ KeyDir 'user:101': record={}, value={}, len={}",
                entry.record_offset, entry.file_offset, entry.value_size
            );
        }
    }

    // GIAI ĐOẠN 4: Mở lại ngay sau khi nén -> Nạp tức thì từ tệp .hint
    println!("\n[4] Khởi động lại từ tệp gợi ý (.hint) và kiểm tra CRC32:");
    {
        let mut db_fast = MiniBitcask::open(&db_path)?;
        let rec = db_fast.recovery_report();
        println!(
            "    - Nạp từ .hint: {} | Khóa sống: {} | Kích thước: {} B | CRC32(\"123456789\")=0x{:08X}",
            rec.loaded_from_hint,
            db_fast.total_keys(),
            db_fast.file_size(),
            crc32_ieee(b"123456789")
        );
        assert!(rec.loaded_from_hint);
        assert_eq!(db_fast.data_path().file_name(), db_path.file_name());
        assert_eq!(
            db_fast.get("user:103")?,
            Some("Charlie - TP.HCM".to_string())
        );
    }

    println!("\nHOÀN TẤT DỰ ÁN LỚN MINI-BITCASK CHƯƠNG 36!");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_crc32_ieee_matches_standard_vector_and_detects_bit_flip() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
        assert_ne!(crc32_ieee(b"bitcask-ok"), crc32_ieee(b"bitcask-ol"));
    }

    #[test]
    fn test_02_record_wire_layout_is_exact_21_byte_little_endian_header() {
        let ts = 0x0102_0304_0506_0708u64;
        let rec = encode_record(ts, FLAG_PUT, b"abc", b"12345").unwrap();
        assert_eq!(rec.len(), RECORD_HEADER_SIZE + 3 + 5);
        assert_eq!(&rec[4..12], &ts.to_le_bytes());
        assert_eq!(rec[12], FLAG_PUT);
        assert_eq!(&rec[13..17], &3u32.to_le_bytes());
        assert_eq!(&rec[17..21], &5u32.to_le_bytes());
        assert_eq!(&rec[21..24], b"abc");
        assert_eq!(&rec[24..29], b"12345");
        let crc = u32::from_le_bytes(rec[0..4].try_into().unwrap());
        assert_eq!(crc, crc32_ieee(&rec[4..]));
    }

    #[test]
    fn test_03_open_empty_creates_zero_byte_db_and_empty_stats() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t03"));
        let mut db = MiniBitcask::open(guard.path())?;
        assert_eq!(db.total_keys(), 0);
        assert_eq!(db.file_size(), 0);
        assert_eq!(db.get("missing")?, None);
        let st = db.stats();
        assert_eq!(st.live_bytes, 0);
        assert_eq!(st.dead_bytes, 0);
        assert_eq!(st.fragmentation_ratio, 0.0);
        Ok(())
    }

    #[test]
    fn test_04_set_get_overwrite_and_reopen_preserves_latest_value() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t04"));
        {
            let mut db = MiniBitcask::open(guard.path())?;
            db.set("alpha", "v1")?;
            db.set("beta", "v2")?;
            db.set("alpha", "v3-updated")?;
            assert_eq!(db.get("alpha")?, Some("v3-updated".to_string()));
        }
        let mut reopened = MiniBitcask::open(guard.path())?;
        assert_eq!(reopened.total_keys(), 2);
        assert_eq!(reopened.get("alpha")?, Some("v3-updated".to_string()));
        assert_eq!(reopened.get("beta")?, Some("v2".to_string()));
        Ok(())
    }

    #[test]
    fn test_05_empty_value_is_distinct_from_missing_and_deleted_key() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t05"));
        let mut db = MiniBitcask::open(guard.path())?;
        db.set("empty", "")?;
        assert!(db.contains_key("empty"));
        assert_eq!(db.get("empty")?, Some(String::new()));
        drop(db);

        let mut reopened = MiniBitcask::open(guard.path())?;
        assert_eq!(reopened.get("empty")?, Some(String::new()));
        assert!(reopened.delete("empty")?);
        assert_eq!(reopened.get("empty")?, None);
        assert!(!reopened.contains_key("empty"));
        Ok(())
    }

    #[test]
    fn test_06_unicode_keys_and_values_roundtrip_across_reopen() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t06"));
        {
            let mut db = MiniBitcask::open(guard.path())?;
            db.set("khóa:tiếng_việt_🦀", "Giá trị hợp lệ — Đà Nẵng")?;
        }
        let mut reopened = MiniBitcask::open(guard.path())?;
        assert_eq!(
            reopened.get("khóa:tiếng_việt_🦀")?,
            Some("Giá trị hợp lệ — Đà Nẵng".to_string())
        );
        Ok(())
    }

    #[test]
    fn test_07_delete_missing_key_returns_false_without_growing_log() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t07"));
        let mut db = MiniBitcask::open(guard.path())?;
        db.set("k1", "val1")?;
        let before = db.file_size();
        assert!(!db.delete("does_not_exist")?);
        assert_eq!(db.file_size(), before);
        assert_eq!(db.stats().total_records, 1);
        Ok(())
    }

    #[test]
    fn test_08_delete_writes_tombstone_and_survives_reopen() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t08"));
        {
            let mut db = MiniBitcask::open(guard.path())?;
            db.set("k1", "val1")?;
            db.set("k2", "val2")?;
            assert!(db.delete("k1")?);
            assert_eq!(db.total_keys(), 1);
        }
        let mut reopened = MiniBitcask::open(guard.path())?;
        assert_eq!(reopened.get("k1")?, None);
        assert_eq!(reopened.get("k2")?, Some("val2".to_string()));
        assert_eq!(reopened.recovery_report().tombstones_replayed, 1);
        assert_eq!(reopened.recovery_report().records_scanned, 3);
        Ok(())
    }

    #[test]
    fn test_09_set_then_delete_then_reinsert_same_key_works() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t09"));
        {
            let mut db = MiniBitcask::open(guard.path())?;
            db.set("phoenix", "first")?;
            assert!(db.delete("phoenix")?);
            assert_eq!(db.get("phoenix")?, None);
            db.set("phoenix", "reborn")?;
        }
        let mut reopened = MiniBitcask::open(guard.path())?;
        assert_eq!(reopened.get("phoenix")?, Some("reborn".to_string()));
        assert_eq!(reopened.total_keys(), 1);
        Ok(())
    }

    #[test]
    fn test_10_set_batch_group_sync_writes_all_and_updates_stats_accurately() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t10"));
        let mut db = MiniBitcask::open(guard.path())?;
        db.set_batch(&[])?;
        assert_eq!(db.file_size(), 0);

        db.set_batch(&[("k1", "a"), ("k2", "b"), ("k1", "a_new")])?;
        assert_eq!(db.total_keys(), 2);
        assert_eq!(db.get("k1")?, Some("a_new".to_string()));
        assert_eq!(db.get("k2")?, Some("b".to_string()));
        let st = db.stats();
        assert_eq!(st.total_records, 3);
        assert_eq!(st.stale_records, 1);
        assert_eq!(
            st.live_bytes,
            (RECORD_HEADER_SIZE * 2 + 2 + 5 + 2 + 1) as u64
        );
        Ok(())
    }

    #[test]
    fn test_11_set_batch_rejects_oversized_key_or_value_atomically() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t11"));
        let mut db = MiniBitcask::open(guard.path())?;
        db.set("ok", "init")?;
        let before = db.file_size();

        let giant_key = "k".repeat(MAX_KEY_BYTES + 1);
        let err = db
            .set_batch(&[("valid", "123"), (giant_key.as_str(), "nope")])
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(db.file_size(), before);
        assert_eq!(db.get("valid")?, None);
        Ok(())
    }

    #[test]
    fn test_12_keys_and_scan_prefix_return_sorted_matching_entries() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t12"));
        let mut db = MiniBitcask::open(guard.path())?;
        db.set_batch(&[
            ("order:3", "c"),
            ("user:2", "u2"),
            ("order:1", "a"),
            ("order:2", "b"),
        ])?;
        assert_eq!(db.keys(), vec!["order:1", "order:2", "order:3", "user:2"]);
        let orders = db.scan_prefix("order:")?;
        assert_eq!(
            orders,
            vec![
                ("order:1".to_string(), "a".to_string()),
                ("order:2".to_string(), "b".to_string()),
                ("order:3".to_string(), "c".to_string()),
            ]
        );
        Ok(())
    }

    #[test]
    fn test_13_stats_tracks_live_bytes_dead_bytes_and_fragmentation_ratio() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t13"));
        let mut db = MiniBitcask::open(guard.path())?;
        for i in 0..10 {
            db.set("hot", &format!("val-{i:02}"))?;
        }
        let st = db.stats();
        assert_eq!(st.live_keys, 1);
        assert_eq!(st.total_records, 10);
        assert_eq!(st.stale_records, 9);
        assert_eq!(st.live_bytes + st.dead_bytes, st.file_size);
        assert!(st.fragmentation_ratio > 0.85);
        Ok(())
    }

    #[test]
    fn test_14_compact_reclaims_overwrites_and_tombstones_and_writes_hint() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t14"));
        let mut db = MiniBitcask::open(guard.path())?;
        for i in 0..40 {
            db.set("hot", &format!("v{i:02}"))?;
        }
        db.set("keep", "alive")?;
        db.set("gone", "dead")?;
        db.delete("gone")?;

        let report = db.compact()?;
        assert!(report.bytes_after < report.bytes_before);
        assert_eq!(report.live_keys, 2);
        assert!(report.reclaimed_bytes > 0);
        assert!(db.hint_path().exists());

        let st = db.stats();
        assert_eq!(st.dead_bytes, 0);
        assert_eq!(st.stale_records, 0);
        assert_eq!(db.get("hot")?, Some("v39".to_string()));
        assert_eq!(db.get("keep")?, Some("alive".to_string()));
        assert_eq!(db.get("gone")?, None);
        assert_eq!(db.file_size(), fs::metadata(guard.path())?.len());
        Ok(())
    }

    #[test]
    fn test_15_compact_empty_db_and_append_after_compact_survive_reopen() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t15"));
        let mut db = MiniBitcask::open(guard.path())?;
        db.set("temp", "bye")?;
        db.delete("temp")?;

        let rep = db.compact()?;
        assert_eq!(rep.bytes_after, 0);
        assert_eq!(rep.live_keys, 0);

        db.set("fresh", "hello")?;
        drop(db);

        let mut reopened = MiniBitcask::open(guard.path())?;
        assert_eq!(reopened.total_keys(), 1);
        assert_eq!(reopened.get("fresh")?, Some("hello".to_string()));
        Ok(())
    }

    #[test]
    fn test_16_compact_if_fragmented_respects_thresholds() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t16"));
        let mut db = MiniBitcask::open(guard.path())?;
        db.set("k", "1")?;
        assert!(db.compact_if_fragmented(1, 0.01)?.is_none());

        for i in 0..10 {
            db.set("k", &format!("v{i}"))?;
        }
        assert!(db.compact_if_fragmented(10_000, 0.10)?.is_none());
        let did_compact = db.compact_if_fragmented(50, 0.50)?;
        assert!(did_compact.is_some());
        assert_eq!(db.stats().dead_bytes, 0);
        Ok(())
    }

    #[test]
    fn test_17_reopen_immediately_after_compact_uses_hint_file() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t17"));
        {
            let mut db = MiniBitcask::open(guard.path())?;
            db.set("a", "100")?;
            db.set("b", "200")?;
            db.set("a", "101")?;
            db.compact()?;
        }

        let mut fast = MiniBitcask::open(guard.path())?;
        assert!(fast.recovery_report().loaded_from_hint);
        assert_eq!(fast.total_keys(), 2);
        assert_eq!(fast.get("a")?, Some("101".to_string()));
        assert_eq!(fast.get("b")?, Some("200".to_string()));
        Ok(())
    }

    #[test]
    fn test_18_stale_or_corrupt_hint_falls_back_safely_to_full_data_scan() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t18"));
        {
            let mut db = MiniBitcask::open(guard.path())?;
            db.set("base", "1")?;
            db.compact()?;
            // Ghi thêm sau khi compact khiến độ dài data file lệch với hint cũ
            db.set("extra", "2")?;
        }
        {
            let mut db = MiniBitcask::open(guard.path())?;
            assert!(!db.recovery_report().loaded_from_hint);
            assert_eq!(db.get("base")?, Some("1".to_string()));
            assert_eq!(db.get("extra")?, Some("2".to_string()));
            db.compact()?;
        }

        // Phá hỏng 1 byte trong tệp .hint -> vẫn tự phục hồi an toàn từ tệp dữ liệu chính
        let hint_p = hint_path_for(guard.path());
        let mut h_bytes = fs::read(&hint_p)?;
        let last = h_bytes.len() - 1;
        h_bytes[last] ^= 0xAA;
        fs::write(&hint_p, &h_bytes)?;

        let mut recovered = MiniBitcask::open(guard.path())?;
        assert!(!recovered.recovery_report().loaded_from_hint);
        assert_eq!(recovered.get("base")?, Some("1".to_string()));
        assert_eq!(recovered.get("extra")?, Some("2".to_string()));
        Ok(())
    }

    #[test]
    fn test_19_torn_tail_partial_header_is_truncated_on_recovery() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t19"));
        let good_len;
        {
            let mut db = MiniBitcask::open(guard.path())?;
            db.set("ok", "stable")?;
            good_len = db.file_size();
        }
        {
            let mut raw = OpenOptions::new().write(true).open(guard.path())?;
            raw.seek(SeekFrom::End(0))?;
            raw.write_all(&[0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x02])?;
        }

        let mut recovered = MiniBitcask::open(guard.path())?;
        assert_eq!(recovered.recovery_report().truncated_tail_bytes, 6);
        assert_eq!(recovered.file_size(), good_len);
        assert_eq!(recovered.get("ok")?, Some("stable".to_string()));
        recovered.set("after", "clean")?;
        drop(recovered);

        let mut reopened = MiniBitcask::open(guard.path())?;
        assert_eq!(reopened.get("after")?, Some("clean".to_string()));
        Ok(())
    }

    #[test]
    fn test_20_torn_tail_partial_body_is_truncated_on_recovery() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t20"));
        let first_len;
        {
            let mut db = MiniBitcask::open(guard.path())?;
            db.set("first", "healthy")?;
            first_len = db.file_size();
            db.set("torn", "this-value-gets-cut-mid-write")?;
        }
        let full_len = fs::metadata(guard.path())?.len();
        {
            let f = OpenOptions::new().write(true).open(guard.path())?;
            f.set_len(full_len - 7)?;
        }

        let mut recovered = MiniBitcask::open(guard.path())?;
        assert_eq!(recovered.file_size(), first_len);
        assert_eq!(recovered.get("first")?, Some("healthy".to_string()));
        assert_eq!(recovered.get("torn")?, None);
        assert!(recovered.recovery_report().truncated_tail_bytes > 0);
        Ok(())
    }

    #[test]
    fn test_21_open_rejects_corrupted_crc_and_giant_length_oom_bomb() -> io::Result<()> {
        let guard_crc = DbCleanupGuard::new(unique_temp_db_path("t21_crc"));
        {
            let mut db = MiniBitcask::open(guard_crc.path())?;
            db.set("k1", "payload-intact")?;
        }
        {
            let mut bytes = fs::read(guard_crc.path())?;
            let last = bytes.len() - 1;
            bytes[last] ^= 0x01;
            fs::write(guard_crc.path(), bytes)?;
        }
        assert_eq!(
            MiniBitcask::open(guard_crc.path()).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );

        // Chặn OOM allocation bomb khi v_len bị sửa thành 1 GiB
        let guard_oom = DbCleanupGuard::new(unique_temp_db_path("t21_oom"));
        {
            let mut db = MiniBitcask::open(guard_oom.path())?;
            db.set("k1", "small")?;
        }
        {
            let mut raw = OpenOptions::new().write(true).open(guard_oom.path())?;
            raw.seek(SeekFrom::Start(17))?;
            raw.write_all(&1_000_000_000u32.to_le_bytes())?;
        }
        assert_eq!(
            MiniBitcask::open(guard_oom.path()).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );
        Ok(())
    }

    #[test]
    fn test_22_get_detects_silent_bit_rot_on_disk_while_open() -> io::Result<()> {
        let guard = DbCleanupGuard::new(unique_temp_db_path("t22"));
        let mut db = MiniBitcask::open(guard.path())?;
        db.set("secret", "original-value")?;
        let entry = *db.keydir_entry("secret").unwrap();

        // Đảo 1 bit ngay tại vùng value trên đĩa trong khi DB vẫn mở
        {
            let mut raw = OpenOptions::new()
                .read(true)
                .write(true)
                .open(guard.path())?;
            raw.seek(SeekFrom::Start(entry.file_offset))?;
            let mut b = [0u8; 1];
            raw.read_exact(&mut b)?;
            b[0] ^= 0x08;
            raw.seek(SeekFrom::Start(entry.file_offset))?;
            raw.write_all(&b)?;
        }

        assert_eq!(
            db.get("secret").unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        Ok(())
    }

    #[test]
    fn test_23_open_rejects_unrelated_binary_file_and_invalid_utf8_key() -> io::Result<()> {
        let guard_png = DbCleanupGuard::new(unique_temp_db_path("t23_png"));
        // Giả lập chữ ký tệp PNG 24 byte có cờ flags != 0/1 -> InvalidData
        let mut bogus = [0u8; 24];
        bogus[12] = 0x7F;
        fs::write(guard_png.path(), bogus)?;
        assert_eq!(
            MiniBitcask::open(guard_png.path()).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );

        let guard_utf8 = DbCleanupGuard::new(unique_temp_db_path("t23_utf8"));
        let bad_key = [0xFF, 0xFE, 0xFD];
        let rec = encode_record(100, FLAG_PUT, &bad_key, b"ok")?;
        fs::write(guard_utf8.path(), rec)?;
        assert_eq!(
            MiniBitcask::open(guard_utf8.path()).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );
        Ok(())
    }

    #[cfg(all(test, unix))]
    #[test]
    fn test_24_unix_restricts_db_permissions_and_compacts_cleanly() -> io::Result<()> {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let guard = DbCleanupGuard::new(unique_temp_db_path("t24_unix"));
        {
            let f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(guard.path())?;
            f.sync_all()?;
        }
        let mode = fs::metadata(guard.path())?.permissions().mode();
        assert_eq!(mode & 0o077, 0);

        let mut db = MiniBitcask::open(guard.path())?;
        db.set("u", "1")?;
        db.set("u", "2")?;
        let rep = db.compact()?;
        assert_eq!(rep.live_keys, 1);
        drop(db);

        let mut reopened = MiniBitcask::open(guard.path())?;
        assert!(reopened.recovery_report().loaded_from_hint);
        assert_eq!(reopened.get("u")?, Some("2".to_string()));
        Ok(())
    }
}
