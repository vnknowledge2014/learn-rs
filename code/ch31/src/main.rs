#![forbid(unsafe_code)]

//! Chương 31: Cơ chế lưu trữ đĩa cứng, tuần tự hóa nhị phân Little-Endian,
//! khung dữ liệu có tổng kiểm tra CRC32, bộ đệm `BufReader`/`BufWriter`,
//! đồng bộ bền vững `sync_data`/`sync_all`, khôi phục đuôi ghi rách và thay thế tệp nguyên tử.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Nhãn ma thuật nhận diện định dạng kho lưu trữ Chương 31 (`LR31`).
pub const FILE_MAGIC: [u8; 4] = *b"LR31";
/// Phiên bản định dạng tệp hiện hành.
pub const FORMAT_VERSION: u16 = 1;
/// Kích thước tiêu đề tệp cố định (4B magic + 2B version + 2B flags).
pub const FILE_HEADER_SIZE: usize = 8;
/// Kích thước phần đầu mỗi khung bản ghi (1B status + 4B payload_len).
pub const FRAME_HEADER_SIZE: usize = 5;
/// Kích thước phần đuôi kiểm tra toàn vẹn (4B CRC32).
pub const FRAME_FOOTER_SIZE: usize = 4;
/// Trạng thái bản ghi đang hoạt động trong khung.
pub const RECORD_ACTIVE: u8 = 0x01;
/// Giới hạn tải trọng tối đa của một khung `UserRecord` để chặn cấp phát quá cỡ khi tệp hỏng.
pub const MAX_PAYLOAD_BYTES: usize = UserRecord::WIRE_HEADER_SIZE + u16::MAX as usize;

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

fn frame_crc32(status: u8, len_bytes: [u8; 4], payload: &[u8]) -> u32 {
    let crc = crc32_feed(0xFFFF_FFFF, &[status]);
    let crc = crc32_feed(crc, &len_bytes);
    !crc32_feed(crc, payload)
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

fn read_first_byte_or_eof<R: Read>(reader: &mut R) -> io::Result<Option<u8>> {
    let mut first = [0u8; 1];
    loop {
        match reader.read(&mut first) {
            Ok(0) => return Ok(None),
            Ok(_) => return Ok(Some(first[0])),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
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

/// Tạo đường dẫn tệp tạm duy nhất theo PID tiến trình và bộ đếm nguyên tử để tránh xung đột song song.
pub fn unique_temp_path(tag: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "learn_rs_ch31_{}_{}_{}.bin",
        std::process::id(),
        seq,
        tag
    ))
}

/// Bản ghi người dùng đóng gói nhị phân theo bố cục Little-Endian nén chặt (không padding).
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct UserRecord {
    pub id: u32,
    pub age: u8,
    pub full_name: String,
}

impl UserRecord {
    /// Kích thước phần đầu cố định trên đĩa: `id (4B) + age (1B) + name_len (2B) = 7B`.
    pub const WIRE_HEADER_SIZE: usize = 7;

    /// Khởi tạo bản ghi người dùng mới.
    pub fn new(id: u32, age: u8, full_name: &str) -> Self {
        Self {
            id,
            age,
            full_name: full_name.to_string(),
        }
    }

    /// Tính chính xác số byte khi tuần tự hóa xuống đĩa (loại bỏ hoàn toàn alignment padding).
    pub fn wire_len(&self) -> io::Result<usize> {
        let name_len = u16::try_from(self.full_name.len()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Tên dài quá 65.535 byte, không vừa trường độ dài u16",
            )
        })?;
        Ok(Self::WIRE_HEADER_SIZE + usize::from(name_len))
    }

    /// Tuần tự hóa bản ghi thành chuỗi byte Little-Endian:
    /// `[id: u32 LE][age: u8][name_len: u16 LE][utf8_name: N byte]`.
    pub fn serialize(&self) -> io::Result<Vec<u8>> {
        let name_bytes = self.full_name.as_bytes();
        let name_len = u16::try_from(name_bytes.len()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Tên dài quá 65.535 byte, không vừa trường độ dài u16",
            )
        })?;

        let mut buf = Vec::with_capacity(Self::WIRE_HEADER_SIZE + name_bytes.len());
        buf.extend_from_slice(&self.id.to_le_bytes());
        buf.push(self.age);
        buf.extend_from_slice(&name_len.to_le_bytes());
        buf.extend_from_slice(name_bytes);
        Ok(buf)
    }

    /// Giải mã một bản ghi từ lát cắt byte Little-Endian, trả về `(bản_ghi, số_byte_đã_tiêu_thụ)`.
    pub fn deserialize(data: &[u8]) -> io::Result<(Self, usize)> {
        if data.len() < Self::WIRE_HEADER_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Dữ liệu byte quá ngắn, không đủ đọc phần đầu 7 byte",
            ));
        }

        let id = u32::from_le_bytes(read_array::<4>(data, 0)?);
        let age = data[4];
        let name_len = usize::from(u16::from_le_bytes(read_array::<2>(data, 5)?));
        let total_size = Self::WIRE_HEADER_SIZE + name_len;

        let name_slice = data
            .get(Self::WIRE_HEADER_SIZE..total_size)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Dữ liệu không đủ độ dài chuỗi tên như khai báo",
                )
            })?;

        let full_name = std::str::from_utf8(name_slice)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
            .to_owned();

        Ok((Self { id, age, full_name }, total_size))
    }
}

fn encode_active_frame(record: &UserRecord) -> io::Result<Vec<u8>> {
    let payload = record.serialize()?;
    let payload_len = u32::try_from(payload.len()).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "Kích thước tải trọng vượt u32")
    })?;
    let len_bytes = payload_len.to_le_bytes();
    let crc = frame_crc32(RECORD_ACTIVE, len_bytes, &payload);

    let mut frame = Vec::with_capacity(FRAME_HEADER_SIZE + payload.len() + FRAME_FOOTER_SIZE);
    frame.push(RECORD_ACTIVE);
    frame.extend_from_slice(&len_bytes);
    frame.extend_from_slice(&payload);
    frame.extend_from_slice(&crc.to_le_bytes());
    Ok(frame)
}

fn read_next_frame<R: Read>(reader: &mut R) -> io::Result<Option<(u8, Vec<u8>, usize)>> {
    let Some(status) = read_first_byte_or_eof(reader)? else {
        return Ok(None);
    };

    let mut len_bytes = [0u8; 4];
    reader.read_exact(&mut len_bytes)?;
    let payload_len = usize::try_from(u32::from_le_bytes(len_bytes)).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "Độ dài khung vượt kích thước bộ nhớ tiến trình",
        )
    })?;

    if !(UserRecord::WIRE_HEADER_SIZE..=MAX_PAYLOAD_BYTES).contains(&payload_len) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Độ dài khung bản ghi bất hợp lệ: {payload_len} byte"),
        ));
    }

    let mut payload = vec![0u8; payload_len];
    reader.read_exact(&mut payload)?;

    let mut crc_bytes = [0u8; 4];
    reader.read_exact(&mut crc_bytes)?;
    let expected_crc = u32::from_le_bytes(crc_bytes);
    let actual_crc = frame_crc32(status, len_bytes, &payload);
    if actual_crc != expected_crc {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "Sai checksum CRC32: kỳ vọng 0x{expected_crc:08X}, tính được 0x{actual_crc:08X}"
            ),
        ));
    }

    let total_bytes = FRAME_HEADER_SIZE + payload_len + FRAME_FOOTER_SIZE;
    Ok(Some((status, payload, total_bytes)))
}

fn decode_record_from_frame(status: u8, payload: &[u8]) -> io::Result<UserRecord> {
    if status != RECORD_ACTIVE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Trạng thái khung bản ghi không hợp lệ: 0x{status:02X}"),
        ));
    }
    let (record, consumed) = UserRecord::deserialize(payload)?;
    if consumed != payload.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Khung bản ghi chứa byte thừa sau tải trọng",
        ));
    }
    Ok(record)
}

fn build_file_header() -> [u8; FILE_HEADER_SIZE] {
    let mut header = [0u8; FILE_HEADER_SIZE];
    header[0..4].copy_from_slice(&FILE_MAGIC);
    header[4..6].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
    header[6..8].copy_from_slice(&0u16.to_le_bytes());
    header
}

fn validate_file_header(file: &mut File) -> io::Result<()> {
    file.seek(SeekFrom::Start(0))?;
    let mut header = [0u8; FILE_HEADER_SIZE];
    file.read_exact(&mut header)?;
    if header[0..4] != FILE_MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nhãn ma thuật tệp không khớp định dạng LR31",
        ));
    }
    let version = u16::from_le_bytes([header[4], header[5]]);
    if version != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Phiên bản định dạng không được hỗ trợ: {version}"),
        ));
    }
    Ok(())
}

/// Báo cáo kết quả khôi phục phần đuôi tệp bị ghi dở dang sau sự cố mất điện.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryReport {
    pub valid_records: usize,
    pub valid_end_offset: u64,
    pub truncated_tail_bytes: u64,
}

/// Kho lưu trữ bản ghi nhị phân nối đuôi trên đĩa có tiêu đề ma thuật và bảo vệ CRC32.
pub struct BinaryStore {
    path: PathBuf,
    file: File,
}

impl BinaryStore {
    /// Mở hoặc tạo mới kho lưu trữ nhị phân. Không dùng `.append(true)` để giữ toàn quyền điều khiển `Seek`.
    pub fn open<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let path_buf = path.as_ref().to_path_buf();
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path_buf)?;

        let len = file.metadata()?.len();
        if len == 0 {
            let header = build_file_header();
            file.write_all(&header)?;
            file.sync_all()?;
            sync_parent_dir(&path_buf)?;
        } else if len < FILE_HEADER_SIZE as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Tiêu đề tệp nhị phân bị cắt cụt (< 8 byte)",
            ));
        } else {
            validate_file_header(&mut file)?;
        }

        Ok(Self {
            path: path_buf,
            file,
        })
    }

    /// Trả về đường dẫn tệp đang gắn với kho lưu trữ.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Trả về tổng kích thước tệp hiện tại trên đĩa (tính bằng byte).
    pub fn file_len(&mut self) -> io::Result<u64> {
        self.file.seek(SeekFrom::End(0))
    }

    /// Ghi nối đuôi một bản ghi đóng khung CRC32 và đồng bộ xuống đĩa bằng `sync_data()`.
    pub fn append_record(&mut self, record: &UserRecord) -> io::Result<u64> {
        let frame = encode_active_frame(record)?;
        let offset = self.file.seek(SeekFrom::End(0))?;
        self.file.write_all(&frame)?;
        self.file.sync_data()?;
        Ok(offset)
    }

    /// Ghi nối đuôi hàng loạt bản ghi qua `BufWriter` rồi `flush()` + `sync_data()` một lần duy nhất (Group Sync).
    pub fn append_batch(&mut self, records: &[UserRecord]) -> io::Result<Vec<u64>> {
        let mut frames = Vec::with_capacity(records.len());
        for rec in records {
            frames.push(encode_active_frame(rec)?);
        }
        if frames.is_empty() {
            return Ok(Vec::new());
        }

        let mut cursor = self.file.seek(SeekFrom::End(0))?;
        let mut offsets = Vec::with_capacity(frames.len());
        let mut writer = BufWriter::with_capacity(8192, &mut self.file);
        for frame in &frames {
            offsets.push(cursor);
            writer.write_all(frame)?;
            cursor += frame.len() as u64;
        }
        writer.flush()?;
        drop(writer);
        self.file.sync_data()?;
        Ok(offsets)
    }

    /// Nhảy trực tiếp tới `offset` trên đĩa, kiểm tra CRC32 và giải mã bản ghi trong $O(1)$ thao tác Seek.
    pub fn read_record_at(&mut self, offset: u64) -> io::Result<UserRecord> {
        if offset < FILE_HEADER_SIZE as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Offset nằm trong vùng tiêu đề tệp 8 byte",
            ));
        }
        self.file.seek(SeekFrom::Start(offset))?;
        let Some((status, payload, _)) = read_next_frame(&mut self.file)? else {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Offset nằm đúng cuối tệp, không có bản ghi",
            ));
        };
        decode_record_from_frame(status, &payload)
    }

    /// Quét tuần tự toàn bộ bản ghi hợp lệ từ sau tiêu đề tệp qua `BufReader`.
    pub fn scan_all(&mut self) -> io::Result<Vec<(u64, UserRecord)>> {
        self.file.seek(SeekFrom::Start(FILE_HEADER_SIZE as u64))?;
        let mut reader = BufReader::with_capacity(8192, &mut self.file);
        let mut cursor = FILE_HEADER_SIZE as u64;
        let mut records = Vec::new();

        while let Some((status, payload, frame_len)) = read_next_frame(&mut reader)? {
            let record = decode_record_from_frame(status, &payload)?;
            records.push((cursor, record));
            cursor += frame_len as u64;
        }

        Ok(records)
    }

    /// Khôi phục phần tiền tố hợp lệ: cắt bỏ khung ghi dở dang hoặc sai CRC ở đuôi tệp bằng `set_len`.
    pub fn recover_torn_tail(&mut self) -> io::Result<RecoveryReport> {
        let total_len = self.file.seek(SeekFrom::End(0))?;
        self.file.seek(SeekFrom::Start(FILE_HEADER_SIZE as u64))?;

        let mut valid_records = 0usize;
        let mut valid_end_offset = FILE_HEADER_SIZE as u64;

        {
            let mut reader = BufReader::with_capacity(8192, &mut self.file);
            loop {
                match read_next_frame(&mut reader) {
                    Ok(None) => break,
                    Ok(Some((status, payload, frame_len))) => {
                        if decode_record_from_frame(status, &payload).is_ok() {
                            valid_records += 1;
                            valid_end_offset += frame_len as u64;
                        } else {
                            break;
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData
                        ) =>
                    {
                        break;
                    }
                    Err(e) => return Err(e),
                }
            }
        }

        let truncated_tail_bytes = total_len.saturating_sub(valid_end_offset);
        if truncated_tail_bytes > 0 {
            self.file.set_len(valid_end_offset)?;
            self.file.sync_all()?;
        }

        Ok(RecoveryReport {
            valid_records,
            valid_end_offset,
            truncated_tail_bytes,
        })
    }

    /// Nén lọc và thay thế kho lưu trữ theo mẫu nguyên tử:
    /// ghi tệp tạm cùng thư mục -> `flush` -> `sync_all` -> đóng handle -> `rename` -> `sync_parent_dir`.
    pub fn into_compacted(mut self, keep_if: impl Fn(&UserRecord) -> bool) -> io::Result<Self> {
        let records = self.scan_all()?;
        let kept_frames: Vec<Vec<u8>> = records
            .into_iter()
            .filter(|(_, rec)| keep_if(rec))
            .map(|(_, rec)| encode_active_frame(&rec))
            .collect::<io::Result<Vec<_>>>()?;

        let target_path = self.path.clone();
        let file_name = target_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("store.bin");
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp_name = format!("{file_name}.{}.{seq}.compact.tmp", std::process::id());
        let tmp_path = match target_path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.join(tmp_name),
            _ => PathBuf::from(tmp_name),
        };

        let write_result = (|| -> io::Result<()> {
            let tmp_file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)?;
            let mut writer = BufWriter::with_capacity(8192, tmp_file);
            writer.write_all(&build_file_header())?;
            for frame in &kept_frames {
                writer.write_all(frame)?;
            }
            writer.flush()?;
            let inner_tmp = writer
                .into_inner()
                .map_err(|e| io::Error::new(e.error().kind(), e.to_string()))?;
            inner_tmp.sync_all()?;
            Ok(())
        })();

        if let Err(e) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }

        // Đóng file handle cũ trước khi rename để chạy tin cậy trên cả Windows lẫn POSIX.
        drop(self.file);
        if let Err(e) = fs::rename(&tmp_path, &target_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }
        sync_parent_dir(&target_path)?;

        Self::open(target_path)
    }
}

/// Bảng bản ghi kích thước cố định (`4 byte` mỗi số `u32`) cho phép Seek số học $O(1)$ và sửa tại chỗ.
pub struct FixedU32Table {
    file: File,
}

impl FixedU32Table {
    /// Kích thước cố định mỗi ô lưu trữ (4 byte).
    pub const SLOT_BYTES: u64 = 4;

    /// Mở hoặc tạo mới bảng số nguyên 4-byte cố định.
    pub fn open<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let len = file.metadata()?.len();
        if len % Self::SLOT_BYTES != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Kích thước tệp không chia hết cho 4 byte",
            ));
        }
        Ok(Self { file })
    }

    /// Số lượng phần tử `u32` đang lưu trên đĩa.
    pub fn len(&mut self) -> io::Result<u64> {
        Ok(self.file.seek(SeekFrom::End(0))? / Self::SLOT_BYTES)
    }

    /// Kiểm tra bảng có rỗng hay không.
    pub fn is_empty(&mut self) -> io::Result<bool> {
        Ok(self.len()? == 0)
    }

    /// Ghi nối một phần tử `u32` vào cuối tệp và trả về chỉ số vừa cấp.
    pub fn push(&mut self, value: u32) -> io::Result<u64> {
        let offset = self.file.seek(SeekFrom::End(0))?;
        self.file.write_all(&value.to_le_bytes())?;
        self.file.sync_data()?;
        Ok(offset / Self::SLOT_BYTES)
    }

    /// Đọc trực tiếp phần tử tại chỉ số `index` bằng phép nhân tọa độ `index * 4` ($O(1)$).
    pub fn read_at(&mut self, index: u64) -> io::Result<u32> {
        let offset = index
            .checked_mul(Self::SLOT_BYTES)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Tràn chỉ số offset"))?;
        self.file.seek(SeekFrom::Start(offset))?;
        let mut buf = [0u8; 4];
        self.file.read_exact(&mut buf)?;
        Ok(u32::from_le_bytes(buf))
    }

    /// Ghi đè tại chỗ một ô có sẵn bằng cách nhảy thẳng tới `index * 4` mà không dịch chuyển byte nào khác.
    pub fn write_at(&mut self, index: u64, value: u32) -> io::Result<()> {
        let count = self.len()?;
        if index >= count {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Chỉ số {index} vượt quá số phần tử hiện có ({count})"),
            ));
        }
        let offset = index * Self::SLOT_BYTES;
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(&value.to_le_bytes())?;
        self.file.sync_data()?;
        Ok(())
    }
}

/// Bộ bọc `Write` dùng để đo đạc chính xác số lần gọi `write()` và `flush()` xuống lớp dưới.
pub struct SyscallCounter<W> {
    inner: W,
    pub write_calls: usize,
    pub flush_calls: usize,
    pub bytes_written: usize,
}

impl<W> SyscallCounter<W> {
    /// Khởi tạo bộ đếm bọc quanh luồng ghi `inner`.
    pub fn new(inner: W) -> Self {
        Self {
            inner,
            write_calls: 0,
            flush_calls: 0,
            bytes_written: 0,
        }
    }
}

impl<W: Write> Write for SyscallCounter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.write_calls += 1;
        let n = self.inner.write(buf)?;
        self.bytes_written += n;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flush_calls += 1;
        self.inner.flush()
    }
}

/// Kết quả đối chiếu số lần gọi `write` giữa ghi trực tiếp và ghi qua `BufWriter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferingReport {
    pub total_bytes: usize,
    pub unbuffered_write_calls: usize,
    pub buffered_write_calls: usize,
    pub buffered_flush_calls: usize,
}

/// So sánh số lượng lệnh `write()` khi ghi cùng một tập mảnh byte không đệm vs qua `BufWriter`.
pub fn compare_buffering_syscalls(
    chunks: &[&[u8]],
    buffer_capacity: usize,
) -> io::Result<BufferingReport> {
    let mut unbuffered = SyscallCounter::new(io::sink());
    for chunk in chunks {
        unbuffered.write_all(chunk)?;
    }

    let counter = SyscallCounter::new(io::sink());
    let mut buffered = BufWriter::with_capacity(buffer_capacity.max(1), counter);
    for chunk in chunks {
        buffered.write_all(chunk)?;
    }
    buffered.flush()?;
    let buffered_inner = buffered
        .into_inner()
        .map_err(|e| io::Error::new(e.error().kind(), e.to_string()))?;

    Ok(BufferingReport {
        total_bytes: unbuffered.bytes_written,
        unbuffered_write_calls: unbuffered.write_calls,
        buffered_write_calls: buffered_inner.write_calls,
        buffered_flush_calls: buffered_inner.flush_calls,
    })
}

/// Bảo vệ dọn dẹp tệp tạm theo nguyên lý RAII (`Drop`) khi thoát khối hoặc khi kiểm thử kết thúc.
struct TempPathGuard {
    path: PathBuf,
}

impl TempPathGuard {
    fn new(path: PathBuf) -> Self {
        let _ = fs::remove_file(&path);
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempPathGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn main() -> io::Result<()> {
    println!("============================================================");
    println!("  CHƯƠNG 31 — CƠ CHẾ LƯU TRỮ ĐĨA CỨNG & TỆP NHỊ PHÂN      ");
    println!("============================================================");

    // 1. Đối chiếu bố cục RAM vs định dạng nhị phân nén trên đĩa
    let sample = UserRecord::new(101, 24, "Nguyễn Văn An");
    let packed = sample.serialize()?;
    println!(
        "\n[1] Bố cục bộ nhớ vs Đĩa:\n    - size_of::<UserRecord>() trên Stack = {} B (+ Heap String = {} B)\n    - Đóng gói nhị phân Little-Endian      = {} B (CRC32 = 0x{:08X})",
        std::mem::size_of::<UserRecord>(),
        sample.full_name.capacity(),
        sample.wire_len()?,
        crc32_ieee(&packed)
    );

    // 2. Đo giảm syscall nhờ BufWriter
    let tiny_chunks: Vec<&[u8]> = vec![b"record-hdr|"; 200];
    let buf_report = compare_buffering_syscalls(&tiny_chunks, 4096)?;
    println!(
        "\n[2] Chi phí Syscall khi ghi {} byte (200 mảnh nhỏ):\n    - Ghi trực tiếp (unbuffered): {} lệnh write()\n    - Qua BufWriter(4096)     : {} lệnh write() (+ {} flush)",
        buf_report.total_bytes,
        buf_report.unbuffered_write_calls,
        buf_report.buffered_write_calls,
        buf_report.buffered_flush_calls
    );

    // 3. Kho bản ghi nhị phân đóng khung CRC32, Batch Group Sync, Seek O(1), Tail Recovery & Atomic Compact
    let store_guard = TempPathGuard::new(unique_temp_path("demo_store"));
    let mut store = BinaryStore::open(store_guard.path())?;

    let r1 = UserRecord::new(101, 24, "Nguyễn Văn An");
    let r2 = UserRecord::new(102, 30, "Trần Thị Bình");
    let r3 = UserRecord::new(103, 19, "Lê Hoàng Cường");
    let r4 = UserRecord::new(104, 41, "Phạm Thị Dung");

    let off1 = store.append_record(&r1)?;
    let batch_offsets = store.append_batch(&[r2.clone(), r3.clone(), r4.clone()])?;
    println!(
        "\n[3] BinaryStore đã ghi 4 bản ghi (off1={}, batch={:?}), kích thước tệp = {} B",
        off1,
        batch_offsets,
        store.file_len()?
    );
    assert_eq!(store.read_record_at(batch_offsets[1])?, r3);
    assert_eq!(store.scan_all()?.len(), 4);

    // Mô phỏng ghi rách 5 byte rác ở đuôi tệp do mất điện giữa chừng
    {
        let mut raw = OpenOptions::new().write(true).open(store.path())?;
        raw.seek(SeekFrom::End(0))?;
        raw.write_all(&[0x01, 0xFF, 0x00, 0x00, 0x99])?;
        raw.sync_data()?;
    }
    let recovery = store.recover_torn_tail()?;
    println!(
        "    - Khôi phục đuôi ghi rách: giữ {} bản ghi, cắt bỏ {} byte hỏng (kích thước mới = {} B)",
        recovery.valid_records, recovery.truncated_tail_bytes, recovery.valid_end_offset
    );

    // Nén lọc nguyên tử chỉ giữ tuổi >= 24
    store = store.into_compacted(|rec| rec.age >= 24)?;
    let remaining = store.scan_all()?;
    println!(
        "    - Sau nén nguyên tử (age >= 24): còn {} bản ghi",
        remaining.len()
    );
    assert_eq!(remaining.len(), 3);

    // 4. Bảng cố định FixedU32Table: Seek số học O(1)
    let table_guard = TempPathGuard::new(unique_temp_path("demo_fixed_u32"));
    let mut table = FixedU32Table::open(table_guard.path())?;
    for v in [10, 20, 30, 40, 50] {
        table.push(v)?;
    }
    table.write_at(2, 999)?;
    println!(
        "\n[4] FixedU32Table (O(1) Seek): phần tử [2] sau ghi đè tại chỗ = {}, tổng = {} ô",
        table.read_at(2)?,
        table.len()?
    );
    assert_eq!(table.read_at(2)?, 999);
    assert!(!table.is_empty()?);

    println!("\nHOÀN TẤT THỰC NGHIỆM CHƯƠNG 31.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_crc32_matches_standard_ieee_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
    }

    #[test]
    fn test_02_crc32_detects_single_bit_flip() {
        let orig = b"Rust 2024 Disk Storage Integrity";
        let mut flipped = *orig;
        flipped[10] ^= 0x01;
        assert_ne!(crc32_ieee(orig), crc32_ieee(&flipped));
    }

    #[test]
    fn test_03_user_record_little_endian_wire_layout_exact_bytes() {
        let rec = UserRecord::new(0x0102_0304, 25, "Alice");
        let bytes = rec.serialize().unwrap();
        assert_eq!(bytes.len(), 12);
        // ID Little-Endian: [0x04, 0x03, 0x02, 0x01]
        assert_eq!(&bytes[0..4], &[0x04, 0x03, 0x02, 0x01]);
        // Age: 25
        assert_eq!(bytes[4], 25);
        // name_len = 5 Little-Endian: [0x05, 0x00]
        assert_eq!(&bytes[5..7], &[0x05, 0x00]);
        assert_eq!(&bytes[7..12], b"Alice");
    }

    #[test]
    fn test_04_user_record_serialize_deserialize_roundtrip_unicode() {
        let rec = UserRecord::new(77, 29, "Nguyễn Hoàng Minh 🦀");
        let bytes = rec.serialize().unwrap();
        assert_eq!(bytes.len(), rec.wire_len().unwrap());
        let (decoded, used) = UserRecord::deserialize(&bytes).unwrap();
        assert_eq!(decoded, rec);
        assert_eq!(used, bytes.len());
    }

    #[test]
    fn test_05_user_record_deserialize_supports_trailing_stream_bytes() {
        let r1 = UserRecord::new(1, 20, "An");
        let r2 = UserRecord::new(2, 30, "Bình");
        let mut stream = r1.serialize().unwrap();
        let len1 = stream.len();
        stream.extend_from_slice(&r2.serialize().unwrap());

        let (d1, used1) = UserRecord::deserialize(&stream).unwrap();
        let (d2, used2) = UserRecord::deserialize(&stream[used1..]).unwrap();
        assert_eq!(d1, r1);
        assert_eq!(used1, len1);
        assert_eq!(d2, r2);
        assert_eq!(used1 + used2, stream.len());
    }

    #[test]
    fn test_06_user_record_rejects_oversized_name_without_truncation() {
        let oversized = "a".repeat(65_540);
        let rec = UserRecord::new(1, 1, &oversized);
        assert_eq!(
            rec.serialize().unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            rec.wire_len().unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }

    #[test]
    fn test_07_user_record_deserialize_rejects_short_header_and_truncated_body() {
        assert_eq!(
            UserRecord::deserialize(&[1, 2, 3]).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );

        let full = UserRecord::new(9, 18, "LongName").serialize().unwrap();
        let truncated = &full[..full.len() - 2];
        assert_eq!(
            UserRecord::deserialize(truncated).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn test_08_user_record_deserialize_rejects_invalid_utf8() {
        let mut bytes = UserRecord::new(5, 22, "AB").serialize().unwrap();
        bytes[7] = 0xFF;
        bytes[8] = 0xFE;
        assert_eq!(
            UserRecord::deserialize(&bytes).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn test_09_binary_store_writes_magic_header_on_new_file() {
        let guard = TempPathGuard::new(unique_temp_path("t09"));
        let mut store = BinaryStore::open(guard.path()).unwrap();
        assert_eq!(store.file_len().unwrap(), FILE_HEADER_SIZE as u64);

        let raw = fs::read(guard.path()).unwrap();
        assert_eq!(&raw[0..4], b"LR31");
        assert_eq!(u16::from_le_bytes([raw[4], raw[5]]), FORMAT_VERSION);
    }

    #[test]
    fn test_10_binary_store_rejects_bad_magic_or_truncated_header() {
        let bad_magic = TempPathGuard::new(unique_temp_path("t10_magic"));
        fs::write(bad_magic.path(), b"NOPE\x01\x00\x00\x00").unwrap();
        assert_eq!(
            BinaryStore::open(bad_magic.path()).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );

        let short_hdr = TempPathGuard::new(unique_temp_path("t10_short"));
        fs::write(short_hdr.path(), b"LR31").unwrap();
        assert_eq!(
            BinaryStore::open(short_hdr.path()).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn test_11_binary_store_append_and_random_seek_read_out_of_order() {
        let guard = TempPathGuard::new(unique_temp_path("t11"));
        let mut store = BinaryStore::open(guard.path()).unwrap();

        let a = UserRecord::new(1, 21, "Alpha");
        let b = UserRecord::new(2, 22, "Beta");
        let c = UserRecord::new(3, 23, "Gamma");

        let off_a = store.append_record(&a).unwrap();
        let off_b = store.append_record(&b).unwrap();
        let off_c = store.append_record(&c).unwrap();

        assert_eq!(off_a, FILE_HEADER_SIZE as u64);
        assert_eq!(store.read_record_at(off_c).unwrap(), c);
        assert_eq!(store.read_record_at(off_a).unwrap(), a);
        assert_eq!(store.read_record_at(off_b).unwrap(), b);
    }

    #[test]
    fn test_12_binary_store_reopen_preserves_existing_records() {
        let guard = TempPathGuard::new(unique_temp_path("t12"));
        let off1;
        {
            let mut store = BinaryStore::open(guard.path()).unwrap();
            off1 = store
                .append_record(&UserRecord::new(55, 35, "Persisted"))
                .unwrap();
        }
        let mut reopened = BinaryStore::open(guard.path()).unwrap();
        let off2 = reopened
            .append_record(&UserRecord::new(56, 36, "Second"))
            .unwrap();
        assert_eq!(
            reopened.read_record_at(off1).unwrap(),
            UserRecord::new(55, 35, "Persisted")
        );
        assert_eq!(
            reopened.read_record_at(off2).unwrap(),
            UserRecord::new(56, 36, "Second")
        );
    }

    #[test]
    fn test_13_binary_store_append_batch_writes_all_and_returns_exact_offsets() {
        let guard = TempPathGuard::new(unique_temp_path("t13"));
        let mut store = BinaryStore::open(guard.path()).unwrap();

        let batch = vec![
            UserRecord::new(10, 20, "One"),
            UserRecord::new(11, 21, "Two"),
            UserRecord::new(12, 22, "Three"),
        ];
        let offsets = store.append_batch(&batch).unwrap();
        assert_eq!(offsets.len(), 3);
        for (off, rec) in offsets.iter().zip(batch.iter()) {
            assert_eq!(&store.read_record_at(*off).unwrap(), rec);
        }
        assert!(store.append_batch(&[]).unwrap().is_empty());
    }

    #[test]
    fn test_14_binary_store_append_batch_rejects_invalid_record_atomically() {
        let guard = TempPathGuard::new(unique_temp_path("t14"));
        let mut store = BinaryStore::open(guard.path()).unwrap();
        let initial_len = store.file_len().unwrap();

        let bad_batch = vec![
            UserRecord::new(1, 20, "Valid"),
            UserRecord::new(2, 21, &"x".repeat(70_000)),
        ];
        assert_eq!(
            store.append_batch(&bad_batch).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        // Không ghi rò rỉ bản ghi đầu khi bản ghi sau lỗi xác thực
        assert_eq!(store.file_len().unwrap(), initial_len);
    }

    #[test]
    fn test_15_binary_store_read_record_at_rejects_invalid_and_oob_offsets() {
        let guard = TempPathGuard::new(unique_temp_path("t15"));
        let mut store = BinaryStore::open(guard.path()).unwrap();
        store
            .append_record(&UserRecord::new(1, 20, "Only"))
            .unwrap();

        assert_eq!(
            store.read_record_at(0).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        let eof = store.file_len().unwrap();
        assert_eq!(
            store.read_record_at(eof).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn test_16_binary_store_detects_bit_rot_via_crc32_mismatch() {
        let guard = TempPathGuard::new(unique_temp_path("t16"));
        let off = {
            let mut store = BinaryStore::open(guard.path()).unwrap();
            store
                .append_record(&UserRecord::new(99, 44, "Checksummed"))
                .unwrap()
        };

        // Lật đúng 1 bit trong phần payload trên đĩa
        {
            let mut raw = OpenOptions::new()
                .read(true)
                .write(true)
                .open(guard.path())
                .unwrap();
            raw.seek(SeekFrom::Start(off + FRAME_HEADER_SIZE as u64 + 1))
                .unwrap();
            let mut byte = [0u8; 1];
            raw.read_exact(&mut byte).unwrap();
            byte[0] ^= 0x04;
            raw.seek(SeekFrom::Start(off + FRAME_HEADER_SIZE as u64 + 1))
                .unwrap();
            raw.write_all(&byte).unwrap();
        }

        let mut store = BinaryStore::open(guard.path()).unwrap();
        assert_eq!(
            store.read_record_at(off).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn test_17_binary_store_rejects_corrupted_giant_length_prefix() {
        let guard = TempPathGuard::new(unique_temp_path("t17"));
        let off = {
            let mut store = BinaryStore::open(guard.path()).unwrap();
            store
                .append_record(&UserRecord::new(1, 10, "Safe"))
                .unwrap()
        };

        // Ghi đè trường payload_len thành 1 GiB để kiểm tra chặn cấp phát OOM DoS
        {
            let mut raw = OpenOptions::new().write(true).open(guard.path()).unwrap();
            raw.seek(SeekFrom::Start(off + 1)).unwrap();
            raw.write_all(&1_000_000_000u32.to_le_bytes()).unwrap();
        }

        let mut store = BinaryStore::open(guard.path()).unwrap();
        let err = store.read_record_at(off).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn test_18_binary_store_scan_all_reads_sequentially_with_buf_reader() {
        let guard = TempPathGuard::new(unique_temp_path("t18"));
        let mut store = BinaryStore::open(guard.path()).unwrap();
        let expected: Vec<UserRecord> = (0..50)
            .map(|i| UserRecord::new(i, (i % 90) as u8, &format!("User #{i}")))
            .collect();
        store.append_batch(&expected).unwrap();

        let scanned = store.scan_all().unwrap();
        assert_eq!(scanned.len(), 50);
        for ((_, got), want) in scanned.iter().zip(expected.iter()) {
            assert_eq!(got, want);
        }
    }

    #[test]
    fn test_19_binary_store_recover_torn_tail_truncates_partial_frame() {
        let guard = TempPathGuard::new(unique_temp_path("t19"));
        let mut store = BinaryStore::open(guard.path()).unwrap();
        store
            .append_batch(&[
                UserRecord::new(1, 20, "First"),
                UserRecord::new(2, 25, "Second"),
            ])
            .unwrap();
        let good_len = store.file_len().unwrap();

        // Chèn thêm 3 byte nửa vời ở cuối tệp (mô phỏng mất điện giữa chừng)
        {
            let mut raw = OpenOptions::new().write(true).open(guard.path()).unwrap();
            raw.seek(SeekFrom::End(0)).unwrap();
            raw.write_all(&[RECORD_ACTIVE, 0x20, 0x00]).unwrap();
        }
        assert_eq!(store.file_len().unwrap(), good_len + 3);

        let report = store.recover_torn_tail().unwrap();
        assert_eq!(report.valid_records, 2);
        assert_eq!(report.valid_end_offset, good_len);
        assert_eq!(report.truncated_tail_bytes, 3);
        assert_eq!(store.file_len().unwrap(), good_len);

        // Có thể ghi nối tiếp ngay sau khi phục hồi
        let off3 = store
            .append_record(&UserRecord::new(3, 30, "Third"))
            .unwrap();
        assert_eq!(off3, good_len);
        assert_eq!(store.scan_all().unwrap().len(), 3);
    }

    #[test]
    fn test_20_binary_store_recover_torn_tail_truncates_corrupted_tail_crc() {
        let guard = TempPathGuard::new(unique_temp_path("t20"));
        let mut store = BinaryStore::open(guard.path()).unwrap();
        store
            .append_record(&UserRecord::new(1, 20, "Healthy"))
            .unwrap();
        let good_len = store.file_len().unwrap();

        // Ghi một khung đủ độ dài nhưng sai CRC ở đuôi
        let mut bad_frame = encode_active_frame(&UserRecord::new(2, 22, "TornCrc")).unwrap();
        let last = bad_frame.len() - 1;
        bad_frame[last] ^= 0xFF;
        {
            let mut raw = OpenOptions::new().write(true).open(guard.path()).unwrap();
            raw.seek(SeekFrom::End(0)).unwrap();
            raw.write_all(&bad_frame).unwrap();
        }

        let report = store.recover_torn_tail().unwrap();
        assert_eq!(report.valid_records, 1);
        assert_eq!(report.valid_end_offset, good_len);
        assert_eq!(report.truncated_tail_bytes, bad_frame.len() as u64);
        assert_eq!(store.scan_all().unwrap().len(), 1);
    }

    #[test]
    fn test_21_binary_store_into_compacted_replaces_store_atomically() {
        let guard = TempPathGuard::new(unique_temp_path("t21"));
        let mut store = BinaryStore::open(guard.path()).unwrap();
        store
            .append_batch(&[
                UserRecord::new(1, 17, "Minor"),
                UserRecord::new(2, 25, "Adult A"),
                UserRecord::new(3, 15, "Teen"),
                UserRecord::new(4, 40, "Adult B"),
            ])
            .unwrap();
        let before_bytes = store.file_len().unwrap();

        let mut compacted = store.into_compacted(|r| r.age >= 18).unwrap();
        assert!(compacted.file_len().unwrap() < before_bytes);

        let items = compacted.scan_all().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].1.id, 2);
        assert_eq!(items[1].1.id, 4);
        assert_eq!(
            compacted.read_record_at(items[1].0).unwrap().full_name,
            "Adult B"
        );
    }

    #[test]
    fn test_22_buffering_reduces_write_syscalls_dramatically() {
        let chunks: Vec<&[u8]> = vec![b"1234567890"; 500];
        let report = compare_buffering_syscalls(&chunks, 4096).unwrap();
        assert_eq!(report.total_bytes, 5000);
        assert_eq!(report.unbuffered_write_calls, 500);
        // 5000 byte qua bộ đệm 4096 chỉ cần ~2 lệnh write thay vì 500
        assert!(report.buffered_write_calls <= 3);
        assert_eq!(report.buffered_flush_calls, 1);
    }

    #[test]
    fn test_23_fixed_u32_table_o1_arithmetic_seek_and_in_place_update() {
        let guard = TempPathGuard::new(unique_temp_path("t23"));
        let mut table = FixedU32Table::open(guard.path()).unwrap();
        assert!(table.is_empty().unwrap());

        for i in 1..=10u32 {
            let idx = table.push(i * 10).unwrap();
            assert_eq!(idx, u64::from(i - 1));
        }
        assert_eq!(table.len().unwrap(), 10);
        assert_eq!(table.read_at(4).unwrap(), 50);

        table.write_at(4, 777).unwrap();
        assert_eq!(table.read_at(4).unwrap(), 777);
        assert_eq!(table.read_at(3).unwrap(), 40);
        assert_eq!(table.read_at(5).unwrap(), 60);
    }

    #[test]
    fn test_24_fixed_u32_table_rejects_oob_index_and_misaligned_file() {
        let guard = TempPathGuard::new(unique_temp_path("t24_oob"));
        let mut table = FixedU32Table::open(guard.path()).unwrap();
        table.push(100).unwrap();
        assert_eq!(
            table.write_at(5, 999).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            table.read_at(5).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );

        let bad = TempPathGuard::new(unique_temp_path("t24_bad"));
        fs::write(bad.path(), [1u8, 2, 3]).unwrap();
        assert_eq!(
            FixedU32Table::open(bad.path()).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[cfg(all(test, unix))]
    #[test]
    fn test_25_unix_restricts_database_file_permissions_without_world_access() {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let guard = TempPathGuard::new(unique_temp_path("t25_unix_perm"));
        {
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(guard.path())
                .unwrap();
            f.write_all(&build_file_header()).unwrap();
            f.sync_all().unwrap();
        }
        let meta = fs::metadata(guard.path()).unwrap();
        // Mọi bit nhóm và người ngoài (0o077) đều tắt khi mở với mode 0o600
        assert_eq!(meta.permissions().mode() & 0o077, 0);
        let mut store = BinaryStore::open(guard.path()).unwrap();
        assert_eq!(store.file_len().unwrap(), FILE_HEADER_SIZE as u64);
    }
}
