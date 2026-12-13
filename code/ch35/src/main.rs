#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

/// Mã giao dịch: số nguyên dương tăng dần theo thứ tự BẮT ĐẦU giao dịch.
pub type TxId = u64;

/// Số thứ tự nhật ký ghi trước (Log Sequence Number — LSN).
pub type Lsn = u64;

/// Mã giao dịch đặc biệt đại diện cho các phiên bản đã được đóng băng (`VACUUM FREEZE`).
/// Mọi phiên bản mang `FROZEN_TX_ID` luôn khả kiến với tất cả giao dịch hiện tại và tương lai,
/// cho phép cắt bỏ lịch sử trạng thái cũ mà không sợ mất dữ liệu hay tràn vòng mã giao dịch.
pub const FROZEN_TX_ID: TxId = 0;

/// Trạng thái vòng đời của một giao dịch trong động cơ MVCC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxStatus {
    Active,
    Committed,
    Aborted,
}

/// Cấp độ cô lập giao dịch được hỗ trợ bởi động cơ MVCC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsolationLevel {
    /// Chỉ thấy dữ liệu đã commit tính tới thời điểm thực thi từng lệnh đọc (chống Dirty Read).
    ReadCommitted,
    /// Đọc nhất quán trên một ảnh chụp cố định tại thời điểm `begin` + chặn Lost Update (SI).
    Snapshot,
    /// Kiểm soát tuần tự đa phiên bản (SSI): phát hiện thêm xung đột đọc–ghi để chặn Write Skew.
    Serializable,
}

/// Ảnh chụp (snapshot) được ghi nhận cố định lúc giao dịch bắt đầu:
/// - `xmin`: mã nhỏ nhất trong các giao dịch đang chạy lúc bắt đầu (dùng tính đường chân trời dọn rác).
/// - `xmax`: mọi giao dịch có mã `>= xmax` bắt đầu SAU giao dịch này -> vô hình.
/// - `active`: tập các giao dịch còn đang chạy lúc bắt đầu -> vô hình kể cả khi chúng commit sau.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    xmin: TxId,
    xmax: TxId,
    active: BTreeSet<TxId>,
}

impl Snapshot {
    /// Trả về ngưỡng `xmin` của ảnh chụp.
    pub const fn xmin(&self) -> TxId {
        self.xmin
    }

    /// Trả về ngưỡng `xmax` của ảnh chụp.
    pub const fn xmax(&self) -> TxId {
        self.xmax
    }

    /// Trả về tập mã giao dịch đang chạy tại thời điểm chụp ảnh.
    pub const fn active_txs(&self) -> &BTreeSet<TxId> {
        &self.active
    }
}

/// Một giao dịch đang mở. Không cài `Clone` hay `Copy`: `commit`, `try_commit`, và `abort`
/// nhận `Transaction` theo giá trị (move semantics) để trình biên dịch cấm tái sử dụng sau khi đóng.
#[derive(Debug)]
pub struct Transaction {
    pub id: TxId,
    isolation: IsolationLevel,
    snapshot: Snapshot,
}

impl Transaction {
    /// Cấp độ cô lập của giao dịch hiện tại.
    pub const fn isolation(&self) -> IsolationLevel {
        self.isolation
    }

    /// Tham chiếu bất biến tới ảnh chụp của giao dịch.
    pub const fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }
}

/// Biên lai xác nhận giao dịch đã commit bền vững vào WAL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitReceipt {
    pub tx_id: TxId,
    pub commit_lsn: Lsn,
    pub isolation: IsolationLevel,
}

/// Một phiên bản bản ghi trong chuỗi đa phiên bản của một khóa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionedRecord {
    /// Mã giao dịch tạo ra phiên bản này (`FROZEN_TX_ID` nếu đã đóng băng).
    pub created_by_tx: TxId,
    /// Mã giao dịch đã xóa hoặc ghi đè phiên bản này (`None` nếu chưa bị xóa).
    pub deleted_by_tx: Option<TxId>,
    /// Giá trị lưu trữ thực tế.
    pub value: String,
}

/// Lỗi phát sinh trong xử lý giao dịch ACID, MVCC, SSI và khôi phục WAL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MvccError {
    /// Xung đột ghi–ghi: một giao dịch khác mà ta không nhìn thấy đã tạo hoặc xóa khóa này.
    WriteConflict { key: String, other_tx: TxId },
    /// Vi phạm tính tuần tự dưới chế độ `Serializable` (phát hiện cấu trúc nguy hiểm Write Skew).
    SerializationFailure { tx_id: TxId, reason: &'static str },
    /// Nhật ký WAL bị hỏng ở vùng không phải phần đuôi cắt dở khi sập nguồn.
    WalCorruption { lsn: Lsn, reason: &'static str },
    /// Giao dịch không ở trạng thái `Active` hợp lệ trong kho hiện tại.
    InvalidTransactionState { tx_id: TxId, reason: &'static str },
    /// Vi phạm ràng buộc nhất quán nghiệp vụ (chữ C trong ACID).
    InvariantViolation { detail: String },
}

impl fmt::Display for MvccError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WriteConflict { key, other_tx } => write!(
                f,
                "xung đột ghi–ghi trên khóa '{key}' với giao dịch #{other_tx}"
            ),
            Self::SerializationFailure { tx_id, reason } => write!(
                f,
                "giao dịch #{tx_id} không thể tuần tự hóa (SSI): {reason}"
            ),
            Self::WalCorruption { lsn, reason } => {
                write!(f, "lỗi toàn vẹn WAL tại LSN {lsn}: {reason}")
            }
            Self::InvalidTransactionState { tx_id, reason } => {
                write!(f, "trạng thái giao dịch #{tx_id} không hợp lệ: {reason}")
            }
            Self::InvariantViolation { detail } => {
                write!(f, "vi phạm tính nhất quán dữ liệu: {detail}")
            }
        }
    }
}

impl Error for MvccError {}

/// Các phép toán được ghi nhận vào nhật ký ghi trước WAL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WalOp {
    Begin {
        isolation: IsolationLevel,
    },
    Write {
        key: String,
        prev_value: Option<String>,
        new_value: String,
    },
    Delete {
        key: String,
        prev_value: Option<String>,
    },
    Commit,
    Abort,
}

/// Một bản ghi hoàn chỉnh trong WAL có gắn tổng kiểm tra (checksum) 32-bit tất định.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WalRecord {
    pub lsn: Lsn,
    pub tx_id: TxId,
    pub op: WalOp,
    pub checksum: u32,
}

impl WalRecord {
    /// Khởi tạo bản ghi WAL và tính sẵn checksum FNV-1a trên toàn bộ nội dung.
    pub fn new(lsn: Lsn, tx_id: TxId, op: WalOp) -> Self {
        let checksum = compute_wal_checksum(lsn, tx_id, &op);
        Self {
            lsn,
            tx_id,
            op,
            checksum,
        }
    }

    /// Kiểm tra bản ghi có toàn vẹn (không bị ghi rách hoặc lật bit) hay không.
    pub fn verify(&self) -> bool {
        self.checksum == compute_wal_checksum(self.lsn, self.tx_id, &self.op)
    }
}

fn fnv1a_feed(hash: &mut u32, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u32::from(b);
        *hash = hash.wrapping_mul(0x0100_0193);
    }
}

fn feed_opt_str(hash: &mut u32, s: Option<&str>) {
    match s {
        Some(text) => {
            fnv1a_feed(hash, &[1]);
            fnv1a_feed(hash, &(text.len() as u64).to_le_bytes());
            fnv1a_feed(hash, text.as_bytes());
        }
        None => fnv1a_feed(hash, &[0]),
    }
}

fn compute_wal_checksum(lsn: Lsn, tx_id: TxId, op: &WalOp) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    fnv1a_feed(&mut hash, &lsn.to_le_bytes());
    fnv1a_feed(&mut hash, &tx_id.to_le_bytes());
    match op {
        WalOp::Begin { isolation } => {
            let tag = match isolation {
                IsolationLevel::ReadCommitted => 1u8,
                IsolationLevel::Snapshot => 2u8,
                IsolationLevel::Serializable => 3u8,
            };
            fnv1a_feed(&mut hash, &[0x10, tag]);
        }
        WalOp::Write {
            key,
            prev_value,
            new_value,
        } => {
            fnv1a_feed(&mut hash, &[0x20]);
            fnv1a_feed(&mut hash, &(key.len() as u64).to_le_bytes());
            fnv1a_feed(&mut hash, key.as_bytes());
            feed_opt_str(&mut hash, prev_value.as_deref());
            fnv1a_feed(&mut hash, &(new_value.len() as u64).to_le_bytes());
            fnv1a_feed(&mut hash, new_value.as_bytes());
        }
        WalOp::Delete { key, prev_value } => {
            fnv1a_feed(&mut hash, &[0x30]);
            fnv1a_feed(&mut hash, &(key.len() as u64).to_le_bytes());
            fnv1a_feed(&mut hash, key.as_bytes());
            feed_opt_str(&mut hash, prev_value.as_deref());
        }
        WalOp::Commit => fnv1a_feed(&mut hash, &[0x40]),
        WalOp::Abort => fnv1a_feed(&mut hash, &[0x50]),
    }
    hash
}

/// Nhật ký ghi trước mô phỏng rào chắn bền vững (`fsync`) cho mọi giao dịch.
#[derive(Clone, Debug, Default)]
pub struct WalJournal {
    records: Vec<WalRecord>,
    next_lsn: Lsn,
    synced_lsn: Lsn,
    fsync_calls: usize,
}

impl WalJournal {
    /// Tạo một nhật ký WAL trống bắt đầu từ LSN 1.
    pub fn new() -> Self {
        Self {
            records: Vec::new(),
            next_lsn: 1,
            synced_lsn: 0,
            fsync_calls: 0,
        }
    }

    /// Ghi nối đuôi một bản ghi mới vào nhật ký và trả về mã LSN vừa cấp.
    pub fn append(&mut self, tx_id: TxId, op: WalOp) -> Lsn {
        let lsn = self.next_lsn;
        self.next_lsn += 1;
        self.records.push(WalRecord::new(lsn, tx_id, op));
        lsn
    }

    /// Mô phỏng lệnh `sync_data`/`fsync` ép toàn bộ bản ghi đang chờ xuống đĩa.
    pub fn sync(&mut self) -> Lsn {
        if let Some(last) = self.records.last() {
            self.synced_lsn = last.lsn;
            self.fsync_calls += 1;
        }
        self.synced_lsn
    }

    /// Danh sách bản ghi hiện có trong nhật ký.
    pub fn records(&self) -> &[WalRecord] {
        &self.records
    }

    /// LSN cao nhất đã được đồng bộ bền vững.
    pub const fn synced_lsn(&self) -> Lsn {
        self.synced_lsn
    }

    /// Số bản ghi mới ghi vào bộ đệm nhưng chưa `sync`.
    pub fn pending_sync_count(&self) -> usize {
        self.records
            .iter()
            .filter(|r| r.lsn > self.synced_lsn)
            .count()
    }

    /// Tổng số lần đồng bộ đĩa (`fsync`) đã thực hiện.
    pub const fn fsync_calls(&self) -> usize {
        self.fsync_calls
    }
}

/// Báo cáo kết quả khôi phục sau sự cố từ nhật ký WAL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryReport {
    pub committed_txs: usize,
    pub undone_txs: usize,
    pub aborted_txs: usize,
    pub truncated_corrupted_tail: bool,
    pub recovered_keys: usize,
}

/// Thống kê của thao tác dọn rác kết hợp đóng băng mã giao dịch (`vacuum_freeze`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VacuumStats {
    pub removed_versions: usize,
    pub frozen_versions: usize,
    pub pruned_statuses: usize,
}

/// Bộ theo dõi phụ thuộc ngược đọc–ghi (`rw`-antidependency) phục vụ Serializable Snapshot Isolation.
#[derive(Clone, Debug, Default)]
struct SsiTracker {
    /// Thời điểm `next_tx_id` khi giao dịch kết thúc (giúp kiểm tra đồng thời trong O(1)).
    tx_end_next_id: BTreeMap<TxId, TxId>,
    /// Tập các giao dịch `Serializable` đã đọc một khóa cụ thể.
    key_readers: BTreeMap<String, BTreeSet<TxId>>,
    /// Tập các giao dịch `Serializable` đã quét một tiền tố khóa cụ thể (chống Phantom Write Skew).
    prefix_readers: BTreeMap<String, BTreeSet<TxId>>,
    /// Tập các giao dịch đã tạo hoặc xóa phiên bản trên một khóa cụ thể.
    key_writers: BTreeMap<String, BTreeSet<TxId>>,
    /// `in_conflicts[W]` chứa các `R` sao cho tồn tại cạnh `R --rw--> W`.
    in_conflicts: BTreeMap<TxId, BTreeSet<TxId>>,
    /// `out_conflicts[R]` chứa các `W` sao cho tồn tại cạnh `R --rw--> W`.
    out_conflicts: BTreeMap<TxId, BTreeSet<TxId>>,
}

impl SsiTracker {
    fn add_rw_edge(&mut self, reader: TxId, writer: TxId) {
        if reader == writer {
            return;
        }
        self.out_conflicts.entry(reader).or_default().insert(writer);
        self.in_conflicts.entry(writer).or_default().insert(reader);
    }

    fn prune_below(&mut self, horizon: TxId) {
        self.tx_end_next_id.retain(|&tx_id, _| tx_id >= horizon);
        for readers in self.key_readers.values_mut() {
            readers.retain(|&tx_id| tx_id >= horizon);
        }
        self.key_readers.retain(|_, set| !set.is_empty());

        for readers in self.prefix_readers.values_mut() {
            readers.retain(|&tx_id| tx_id >= horizon);
        }
        self.prefix_readers.retain(|_, set| !set.is_empty());

        for writers in self.key_writers.values_mut() {
            writers.retain(|&tx_id| tx_id >= horizon);
        }
        self.key_writers.retain(|_, set| !set.is_empty());

        self.in_conflicts.retain(|&tx_id, peers| {
            peers.retain(|&p| p >= horizon);
            tx_id >= horizon && !peers.is_empty()
        });
        self.out_conflicts.retain(|&tx_id, peers| {
            peers.retain(|&p| p >= horizon);
            tx_id >= horizon && !peers.is_empty()
        });
    }
}

/// Động cơ lưu trữ đa phiên bản MVCC hỗ trợ ACID, `ReadCommitted`, `Snapshot Isolation`,
/// `Serializable Snapshot Isolation` (SSI), `VACUUM FREEZE` và khôi phục WAL.
///
/// Mô hình đơn luồng tất định: nhiều giao dịch chạy xen kẽ nhau, mỗi thao tác trên kho là nguyên tử.
pub struct MvccStore {
    data: BTreeMap<String, Vec<VersionedRecord>>,
    statuses: BTreeMap<TxId, TxStatus>,
    /// Với mỗi giao dịch đang chạy: mã `xmin` nhỏ nhất trong ảnh chụp của nó.
    active_xmins: BTreeMap<TxId, TxId>,
    next_tx_id: TxId,
    wal: WalJournal,
    ssi: SsiTracker,
}

impl MvccStore {
    /// Khởi tạo một kho MVCC trống sẵn sàng tiếp nhận giao dịch từ `tx_id = 1`.
    pub fn new() -> Self {
        Self {
            data: BTreeMap::new(),
            statuses: BTreeMap::new(),
            active_xmins: BTreeMap::new(),
            next_tx_id: 1,
            wal: WalJournal::new(),
            ssi: SsiTracker::default(),
        }
    }

    fn status_in(statuses: &BTreeMap<TxId, TxStatus>, tx_id: TxId) -> TxStatus {
        if tx_id == FROZEN_TX_ID {
            return TxStatus::Committed;
        }
        // Mã chưa từng cấp hoặc đã bị bỏ qua do không ghi nhận -> coi như bị hủy.
        statuses.get(&tx_id).copied().unwrap_or(TxStatus::Aborted)
    }

    fn status(&self, tx_id: TxId) -> TxStatus {
        Self::status_in(&self.statuses, tx_id)
    }

    /// Khởi động giao dịch mới ở chế độ mặc định `IsolationLevel::Snapshot`.
    pub fn begin(&mut self) -> Transaction {
        self.begin_with(IsolationLevel::Snapshot)
    }

    /// Khởi động giao dịch mới với cấp độ cô lập chỉ định (`ReadCommitted`, `Snapshot`, `Serializable`).
    pub fn begin_with(&mut self, isolation: IsolationLevel) -> Transaction {
        let id = self.next_tx_id;
        self.next_tx_id += 1;
        let active: BTreeSet<TxId> = self.active_xmins.keys().copied().collect();
        let xmin = active.iter().copied().min().unwrap_or(id);
        self.statuses.insert(id, TxStatus::Active);
        self.active_xmins.insert(id, xmin);
        self.wal.append(id, WalOp::Begin { isolation });
        Transaction {
            id,
            isolation,
            snapshot: Snapshot {
                xmin,
                xmax: id,
                active,
            },
        }
    }

    /// Kiểm tra giao dịch `tx` có nhìn thấy tác động của `other` theo cấp độ cô lập của `tx` hay không.
    fn sees(&self, tx: &Transaction, other: TxId) -> bool {
        if other == FROZEN_TX_ID || other == tx.id {
            return true;
        }
        match tx.isolation {
            IsolationLevel::ReadCommitted => self.status(other) == TxStatus::Committed,
            IsolationLevel::Snapshot | IsolationLevel::Serializable => {
                self.status(other) == TxStatus::Committed
                    && other < tx.snapshot.xmax
                    && !tx.snapshot.active.contains(&other)
            }
        }
    }

    /// Hai giao dịch `a` và `b` có khoảng thực thi chồng lấn (đồng thời) hay không.
    fn are_concurrent(&self, a: TxId, b: TxId) -> bool {
        if a == b || a == FROZEN_TX_ID || b == FROZEN_TX_ID {
            return false;
        }
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        if self.active_xmins.contains_key(&lo) {
            return true;
        }
        self.ssi
            .tx_end_next_id
            .get(&lo)
            .is_some_and(|&end_next| hi < end_next)
    }

    /// Quy tắc khả kiến: phiên bản hiện ra với `tx` khi người tạo được `tx` nhìn thấy
    /// và dấu xóa (nếu có) thì KHÔNG được `tx` nhìn thấy.
    fn is_visible(&self, tx: &Transaction, version: &VersionedRecord) -> bool {
        self.sees(tx, version.created_by_tx)
            && !version.deleted_by_tx.is_some_and(|d| self.sees(tx, d))
    }

    /// Đọc cô lập không sao chép (zero-copy) theo ảnh chụp hoặc câu lệnh của `tx`.
    /// Không làm thay đổi trạng thái kho, cho phép nhiều luồng đọc thuần túy đồng thời.
    pub fn read(&self, tx: &Transaction, key: &str) -> Option<&str> {
        self.data
            .get(key)?
            .iter()
            .rev()
            .find(|v| self.is_visible(tx, v))
            .map(|v| v.value.as_str())
    }

    /// Đọc khóa kèm ghi nhận dấu vết `SIREAD` phục vụ phát hiện Write Skew dưới chế độ `Serializable`.
    pub fn read_tracked(&mut self, tx: &Transaction, key: &str) -> Option<&str> {
        if tx.isolation == IsolationLevel::Serializable && self.status(tx.id) == TxStatus::Active {
            self.record_key_read(tx, key);
        }
        self.read(tx, key)
    }

    /// Quét tuần tự mọi khóa bắt đầu bằng `prefix` theo thứ tự từ điển trong tầm nhìn của `tx`.
    /// Dưới chế độ `Snapshot` / `Serializable`, ngăn chặn hoàn toàn Phantom Read.
    pub fn scan_prefix(&self, tx: &Transaction, prefix: &str) -> Vec<(&str, &str)> {
        let mut out = Vec::new();
        for (k, versions) in self.data.range(prefix.to_string()..) {
            if !k.starts_with(prefix) {
                break;
            }
            if let Some(v) = versions.iter().rev().find(|v| self.is_visible(tx, v)) {
                out.push((k.as_str(), v.value.as_str()));
            }
        }
        out
    }

    /// Quét tiền tố kèm ghi nhận khóa vị từ (`SIREAD` predicate lock) cho giao dịch `Serializable`.
    pub fn scan_prefix_tracked(&mut self, tx: &Transaction, prefix: &str) -> Vec<(&str, &str)> {
        if tx.isolation == IsolationLevel::Serializable && self.status(tx.id) == TxStatus::Active {
            self.record_prefix_read(tx, prefix);
        }
        self.scan_prefix(tx, prefix)
    }

    fn link_writers_to_reader(&mut self, reader: &Transaction, writers: Vec<TxId>) {
        for w_id in writers {
            if self.status(w_id) != TxStatus::Aborted
                && self.are_concurrent(reader.id, w_id)
                && !self.sees(reader, w_id)
            {
                self.ssi.add_rw_edge(reader.id, w_id);
            }
        }
    }

    fn link_readers_to_writer(&mut self, writer_id: TxId, readers: Vec<TxId>) {
        for r_id in readers {
            if self.status(r_id) != TxStatus::Aborted && self.are_concurrent(r_id, writer_id) {
                self.ssi.add_rw_edge(r_id, writer_id);
            }
        }
    }

    fn record_key_read(&mut self, reader: &Transaction, key: &str) {
        self.ssi
            .key_readers
            .entry(key.to_string())
            .or_default()
            .insert(reader.id);

        if let Some(writers) = self.ssi.key_writers.get(key) {
            let writers: Vec<TxId> = writers.iter().copied().collect();
            self.link_writers_to_reader(reader, writers);
        }
    }

    fn record_prefix_read(&mut self, reader: &Transaction, prefix: &str) {
        self.ssi
            .prefix_readers
            .entry(prefix.to_string())
            .or_default()
            .insert(reader.id);

        let matching_writers: Vec<TxId> = self
            .ssi
            .key_writers
            .iter()
            .filter(|(k, _)| k.starts_with(prefix))
            .flat_map(|(_, writers)| writers.iter().copied())
            .collect();

        self.link_writers_to_reader(reader, matching_writers);
    }

    fn record_key_write(&mut self, writer_id: TxId, key: &str) {
        self.ssi
            .key_writers
            .entry(key.to_string())
            .or_default()
            .insert(writer_id);

        if let Some(readers) = self.ssi.key_readers.get(key) {
            let readers: Vec<TxId> = readers.iter().copied().collect();
            self.link_readers_to_writer(writer_id, readers);
        }

        let prefix_readers: Vec<TxId> = self
            .ssi
            .prefix_readers
            .iter()
            .filter(|(prefix, _)| key.starts_with(prefix.as_str()))
            .flat_map(|(_, readers)| readers.iter().copied())
            .collect();

        self.link_readers_to_writer(writer_id, prefix_readers);
    }

    /// Chỉ số phiên bản đầu của khóa: phiên bản mới nhất không do giao dịch đã hủy tạo ra.
    fn head_index(&self, key: &str) -> Option<usize> {
        self.data
            .get(key)?
            .iter()
            .rposition(|v| self.status(v.created_by_tx) != TxStatus::Aborted)
    }

    fn ensure_active(&self, tx: &Transaction) -> Result<(), MvccError> {
        if self.status(tx.id) != TxStatus::Active {
            return Err(MvccError::InvalidTransactionState {
                tx_id: tx.id,
                reason: "giao dịch không còn đang hoạt động trong kho này",
            });
        }
        Ok(())
    }

    /// Kiểm tra xung đột ghi–ghi theo chiến lược First-Updater-Wins trên phiên bản đầu của khóa.
    ///
    /// Dưới `Snapshot` / `Serializable`, mọi thay đổi chưa nhìn thấy được (đang chạy hoặc commit sau
    /// ảnh chụp của `tx`) đều bị chặn ngay để chống Lost Update. Dưới `ReadCommitted`, chỉ chặn khi
    /// phiên bản đầu đang thuộc về một giao dịch khác chưa kết thúc.
    fn check_write_conflict(&self, tx: &Transaction, key: &str) -> Result<(), MvccError> {
        let Some(i) = self.head_index(key) else {
            return Ok(());
        };
        let head = &self.data[key][i];
        let conflict = |other: TxId| MvccError::WriteConflict {
            key: key.to_string(),
            other_tx: other,
        };
        if !self.sees(tx, head.created_by_tx) {
            return Err(conflict(head.created_by_tx));
        }
        if let Some(d) = head.deleted_by_tx
            && self.status(d) != TxStatus::Aborted
            && !self.sees(tx, d)
        {
            return Err(conflict(d));
        }
        Ok(())
    }

    /// Ghi hoặc cập nhật một khóa trong giao dịch `tx`.
    /// Tự động cập nhật chuỗi đa phiên bản, ghi WAL và cập nhật đồ thị SSI.
    pub fn write(&mut self, tx: &Transaction, key: &str, value: &str) -> Result<(), MvccError> {
        self.ensure_active(tx)?;
        self.check_write_conflict(tx, key)?;

        let prev_value = self.read(tx, key).map(str::to_owned);
        let head = self.head_index(key);
        let head_dead = head.is_some_and(|i| {
            self.data[key][i]
                .deleted_by_tx
                .is_some_and(|d| self.status(d) != TxStatus::Aborted)
        });
        let versions = self.data.entry(key.to_string()).or_default();
        if let Some(i) = head {
            let h = &mut versions[i];
            if h.created_by_tx == tx.id && h.deleted_by_tx.is_none() {
                // Ghi nhiều lần cùng khóa trong một giao dịch -> cập nhật tại chỗ phiên bản riêng.
                h.value = value.to_string();
                self.wal.append(
                    tx.id,
                    WalOp::Write {
                        key: key.to_string(),
                        prev_value,
                        new_value: value.to_string(),
                    },
                );
                self.record_key_write(tx.id, key);
                return Ok(());
            }
            if !head_dead {
                h.deleted_by_tx = Some(tx.id);
            }
        }
        versions.push(VersionedRecord {
            created_by_tx: tx.id,
            deleted_by_tx: None,
            value: value.to_string(),
        });
        self.wal.append(
            tx.id,
            WalOp::Write {
                key: key.to_string(),
                prev_value,
                new_value: value.to_string(),
            },
        );
        self.record_key_write(tx.id, key);
        Ok(())
    }

    /// Đánh dấu xóa mềm khóa đang nhìn thấy bởi giao dịch `tx`.
    /// Trả về `Ok(true)` nếu khóa đang tồn tại trong tầm nhìn của `tx`, `Ok(false)` nếu không thấy.
    pub fn delete(&mut self, tx: &Transaction, key: &str) -> Result<bool, MvccError> {
        self.ensure_active(tx)?;
        self.check_write_conflict(tx, key)?;
        let Some(i) = self.head_index(key) else {
            return Ok(false);
        };
        if !self.is_visible(tx, &self.data[key][i]) {
            return Ok(false);
        }
        let prev_value = Some(self.data[key][i].value.clone());
        if let Some(versions) = self.data.get_mut(key) {
            versions[i].deleted_by_tx = Some(tx.id);
        }
        self.wal.append(
            tx.id,
            WalOp::Delete {
                key: key.to_string(),
                prev_value,
            },
        );
        self.record_key_write(tx.id, key);
        Ok(true)
    }

    fn has_live_in_conflict(&self, tx_id: TxId) -> bool {
        self.ssi.in_conflicts.get(&tx_id).is_some_and(|peers| {
            peers
                .iter()
                .any(|&peer| self.status(peer) != TxStatus::Aborted)
        })
    }

    fn has_committed_out_conflict(&self, tx_id: TxId) -> bool {
        self.ssi.out_conflicts.get(&tx_id).is_some_and(|peers| {
            peers
                .iter()
                .any(|&peer| self.status(peer) == TxStatus::Committed)
        })
    }

    fn has_committed_in_pivot(&self, tx_id: TxId) -> bool {
        self.ssi.in_conflicts.get(&tx_id).is_some_and(|peers| {
            peers.iter().any(|&pivot| {
                self.status(pivot) == TxStatus::Committed && self.has_live_in_conflict(pivot)
            })
        })
    }

    /// Xác nhận giao dịch kèm kiểm tra SSI (với chế độ `Serializable`) và đồng bộ WAL.
    ///
    /// Nếu phát hiện cấu trúc `rw`-antidependency nguy hiểm dẫn tới dị thường Write Skew,
    /// giao dịch tự động chuyển sang `Aborted` và trả về `Err(MvccError::SerializationFailure)`.
    pub fn try_commit(&mut self, tx: Transaction) -> Result<CommitReceipt, MvccError> {
        self.ensure_active(&tx)?;
        let tx_id = tx.id;
        let isolation = tx.isolation;

        if isolation == IsolationLevel::Serializable {
            let pivot_conflict =
                self.has_live_in_conflict(tx_id) && self.has_committed_out_conflict(tx_id);
            let downstream_of_committed_pivot = self.has_committed_in_pivot(tx_id);
            if pivot_conflict || downstream_of_committed_pivot {
                self.abort(tx);
                return Err(MvccError::SerializationFailure {
                    tx_id,
                    reason: "phát hiện cặp cạnh rw-antidependency nguy hiểm (nguy cơ Write Skew)",
                });
            }
        }

        self.statuses.insert(tx_id, TxStatus::Committed);
        self.active_xmins.remove(&tx_id);
        self.ssi.tx_end_next_id.insert(tx_id, self.next_tx_id);
        self.wal.append(tx_id, WalOp::Commit);
        let commit_lsn = self.wal.sync();
        Ok(CommitReceipt {
            tx_id,
            commit_lsn,
            isolation,
        })
    }

    /// Xác nhận hoàn tất giao dịch ở chế độ `Snapshot` hoặc `ReadCommitted`.
    /// Nếu gọi trên giao dịch `Serializable` gặp xung đột SSI, tự động hủy giao dịch an toàn;
    /// ưu tiên gọi `try_commit` khi làm việc với `Serializable`.
    pub fn commit(&mut self, tx: Transaction) {
        let _ = self.try_commit(tx);
    }

    /// Hủy giao dịch ngay bằng cách đánh dấu trạng thái `Aborted` (phong cách PostgreSQL).
    /// Quy tắc khả kiến lập tức bỏ qua mọi phiên bản và dấu xóa của `tx`; `vacuum` sẽ thu gom sau.
    pub fn abort(&mut self, tx: Transaction) {
        let tx_id = tx.id;
        if self.status(tx_id) == TxStatus::Active {
            self.statuses.insert(tx_id, TxStatus::Aborted);
            self.active_xmins.remove(&tx_id);
            self.ssi.tx_end_next_id.insert(tx_id, self.next_tx_id);
            self.wal.append(tx_id, WalOp::Abort);
        }
    }

    /// Đường chân trời dọn rác hiện tại: mọi giao dịch kết thúc có mã `< horizon`
    /// đều nằm trọn trong tầm nhìn của tất cả giao dịch đang chạy và tương lai.
    pub fn active_horizon(&self) -> TxId {
        self.active_xmins
            .values()
            .copied()
            .min()
            .unwrap_or(self.next_tx_id)
    }

    /// Thu gom rác các phiên bản chết mà không giao dịch nào còn nhìn thấy được.
    /// Trả về tổng số phiên bản đã được loại bỏ khỏi bộ nhớ.
    pub fn vacuum(&mut self) -> usize {
        let horizon = self.active_horizon();
        let statuses = &self.statuses;
        let mut removed = 0;
        for versions in self.data.values_mut() {
            let before = versions.len();
            versions.retain(|v| {
                let creator_aborted =
                    Self::status_in(statuses, v.created_by_tx) == TxStatus::Aborted;
                let dead_for_everyone = v.deleted_by_tx.is_some_and(|d| {
                    Self::status_in(statuses, d) == TxStatus::Committed && d < horizon
                });
                !creator_aborted && !dead_for_everyone
            });
            removed += before - versions.len();
            for v in versions.iter_mut() {
                if v.deleted_by_tx
                    .is_some_and(|d| Self::status_in(statuses, d) == TxStatus::Aborted)
                {
                    v.deleted_by_tx = None;
                }
            }
        }
        self.data.retain(|_, v| !v.is_empty());
        removed
    }

    /// Thu gom rác kèm đóng băng (`VACUUM FREEZE`): chuyển các phiên bản sống có `created_by_tx < horizon`
    /// sang `FROZEN_TX_ID` rồi cắt tỉa bảng trạng thái và đồ thị SSI cũ dưới `horizon`.
    pub fn vacuum_freeze(&mut self) -> VacuumStats {
        let removed_versions = self.vacuum();
        let horizon = self.active_horizon();
        let statuses = &self.statuses;
        let mut frozen_versions = 0;

        for versions in self.data.values_mut() {
            for v in versions.iter_mut() {
                if v.created_by_tx != FROZEN_TX_ID
                    && v.created_by_tx < horizon
                    && Self::status_in(statuses, v.created_by_tx) == TxStatus::Committed
                {
                    v.created_by_tx = FROZEN_TX_ID;
                    frozen_versions += 1;
                }
            }
        }

        let before_statuses = self.statuses.len();
        self.statuses
            .retain(|&tx_id, _| tx_id >= horizon || self.active_xmins.contains_key(&tx_id));
        let pruned_statuses = before_statuses - self.statuses.len();

        self.ssi.prune_below(horizon);

        VacuumStats {
            removed_versions,
            frozen_versions,
            pruned_statuses,
        }
    }

    /// Tham chiếu tới nhật ký WAL nội bộ để kiểm tra số bản ghi và điểm `fsync`.
    pub const fn wal(&self) -> &WalJournal {
        &self.wal
    }

    /// Danh sách thô tất cả phiên bản đang lưu cho một khóa (phục vụ kiểm tra và gỡ lỗi).
    pub fn inspect_versions(&self, key: &str) -> &[VersionedRecord] {
        self.data.get(key).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Số lượng giao dịch đang được lưu trạng thái trong bảng `statuses`.
    pub fn status_count(&self) -> usize {
        self.statuses.len()
    }

    /// Số giao dịch hiện còn đang mở (`Active`).
    pub fn active_tx_count(&self) -> usize {
        self.active_xmins.len()
    }

    /// Khôi phục trạng thái nhất quán từ chuỗi bản ghi WAL sau sự cố sập nguồn.
    ///
    /// - Phát hiện bản ghi rách ở cuối nhật ký (sai checksum tại phần tử cuối) và cắt bỏ an toàn.
    /// - Từ chối với `Err(MvccError::WalCorruption)` nếu lỗi checksum nằm ở giữa nhật ký.
    /// - **REDO** mọi giao dịch đã có `WalOp::Commit`; **UNDO / bỏ qua** mọi giao dịch chưa commit.
    pub fn recover_from_wal(records: &[WalRecord]) -> Result<(Self, RecoveryReport), MvccError> {
        let mut valid_len = records.len();
        let mut truncated_corrupted_tail = false;
        let mut prev_lsn = 0;

        for (idx, rec) in records.iter().enumerate() {
            if rec.lsn <= prev_lsn {
                return Err(MvccError::WalCorruption {
                    lsn: rec.lsn,
                    reason: "LSN trong WAL không tăng nghiêm ngặt",
                });
            }
            if !rec.verify() {
                if idx + 1 == records.len() {
                    valid_len = idx;
                    truncated_corrupted_tail = true;
                    break;
                }
                return Err(MvccError::WalCorruption {
                    lsn: rec.lsn,
                    reason: "sai checksum ở bản ghi giữa nhật ký WAL",
                });
            }
            prev_lsn = rec.lsn;
        }

        let valid_records = &records[..valid_len];
        let mut tx_final: BTreeMap<TxId, TxStatus> = BTreeMap::new();
        let mut max_tx_id: TxId = 0;

        for rec in valid_records {
            max_tx_id = max_tx_id.max(rec.tx_id);
            match rec.op {
                WalOp::Begin { .. } => {
                    tx_final.entry(rec.tx_id).or_insert(TxStatus::Active);
                }
                WalOp::Commit => {
                    tx_final.insert(rec.tx_id, TxStatus::Committed);
                }
                WalOp::Abort => {
                    tx_final.insert(rec.tx_id, TxStatus::Aborted);
                }
                WalOp::Write { .. } | WalOp::Delete { .. } => {
                    tx_final.entry(rec.tx_id).or_insert(TxStatus::Active);
                }
            }
        }

        let mut store = Self::new();
        store.next_tx_id = max_tx_id + 1;

        let mut committed_txs = 0;
        let mut undone_txs = 0;
        let mut aborted_txs = 0;

        // Áp dụng các thay đổi của giao dịch đã Commit theo đúng thứ tự LSN.
        for rec in valid_records {
            let final_status = tx_final
                .get(&rec.tx_id)
                .copied()
                .unwrap_or(TxStatus::Aborted);
            store.wal.append(rec.tx_id, rec.op.clone());

            if final_status != TxStatus::Committed {
                continue;
            }
            match &rec.op {
                WalOp::Write { key, new_value, .. } => {
                    let versions = store.data.entry(key.clone()).or_default();
                    if let Some(last) = versions.last_mut() {
                        if last.created_by_tx == rec.tx_id && last.deleted_by_tx.is_none() {
                            last.value = new_value.clone();
                            continue;
                        }
                        if last.deleted_by_tx.is_none() {
                            last.deleted_by_tx = Some(rec.tx_id);
                        }
                    }
                    versions.push(VersionedRecord {
                        created_by_tx: rec.tx_id,
                        deleted_by_tx: None,
                        value: new_value.clone(),
                    });
                }
                WalOp::Delete { key, .. } => {
                    if let Some(versions) = store.data.get_mut(key)
                        && let Some(last) = versions.last_mut()
                        && last.deleted_by_tx.is_none()
                    {
                        last.deleted_by_tx = Some(rec.tx_id);
                    }
                }
                WalOp::Begin { .. } | WalOp::Commit | WalOp::Abort => {}
            }
        }

        for (&tx_id, &status) in &tx_final {
            match status {
                TxStatus::Committed => {
                    committed_txs += 1;
                    store.statuses.insert(tx_id, TxStatus::Committed);
                    store.ssi.tx_end_next_id.insert(tx_id, max_tx_id + 1);
                }
                TxStatus::Aborted => {
                    aborted_txs += 1;
                    store.statuses.insert(tx_id, TxStatus::Aborted);
                }
                TxStatus::Active => {
                    // Đang chạy lúc sập nguồn -> không có bản ghi Commit -> UNDO (đánh dấu Aborted).
                    undone_txs += 1;
                    store.statuses.insert(tx_id, TxStatus::Aborted);
                }
            }
        }
        store.wal.sync();

        let recovered_keys = store
            .data
            .values()
            .filter(|versions| {
                versions.iter().rev().any(|v| {
                    Self::status_in(&store.statuses, v.created_by_tx) == TxStatus::Committed
                        && v.deleted_by_tx.is_none_or(|d| {
                            Self::status_in(&store.statuses, d) != TxStatus::Committed
                        })
                })
            })
            .count();

        Ok((
            store,
            RecoveryReport {
                committed_txs,
                undone_txs,
                aborted_txs,
                truncated_corrupted_tail,
                recovered_keys,
            },
        ))
    }
}

impl Default for MvccStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Thực hiện chuyển tiền nguyên tử giữa hai tài khoản, bảo toàn bất biến:
/// tổng số dư không đổi, số tiền dương và tài khoản nguồn không âm (chữ C trong ACID).
pub fn transfer_funds(
    store: &mut MvccStore,
    from_key: &str,
    to_key: &str,
    amount: i64,
    isolation: IsolationLevel,
) -> Result<CommitReceipt, MvccError> {
    if amount <= 0 {
        return Err(MvccError::InvariantViolation {
            detail: format!("số tiền chuyển phải dương, nhận {amount}"),
        });
    }
    if from_key == to_key {
        return Err(MvccError::InvariantViolation {
            detail: "tài khoản nguồn và đích phải khác nhau".to_string(),
        });
    }

    let tx = store.begin_with(isolation);

    let from_raw = match store.read_tracked(&tx, from_key) {
        Some(v) => v.to_owned(),
        None => {
            store.abort(tx);
            return Err(MvccError::InvariantViolation {
                detail: format!("không tìm thấy tài khoản '{from_key}'"),
            });
        }
    };
    let to_raw = match store.read_tracked(&tx, to_key) {
        Some(v) => v.to_owned(),
        None => {
            store.abort(tx);
            return Err(MvccError::InvariantViolation {
                detail: format!("không tìm thấy tài khoản '{to_key}'"),
            });
        }
    };

    let from_bal: i64 = match from_raw.parse() {
        Ok(n) => n,
        Err(_) => {
            store.abort(tx);
            return Err(MvccError::InvariantViolation {
                detail: format!("số dư '{from_key}' không hợp lệ: '{from_raw}'"),
            });
        }
    };
    let to_bal: i64 = match to_raw.parse() {
        Ok(n) => n,
        Err(_) => {
            store.abort(tx);
            return Err(MvccError::InvariantViolation {
                detail: format!("số dư '{to_key}' không hợp lệ: '{to_raw}'"),
            });
        }
    };

    if from_bal < amount {
        store.abort(tx);
        return Err(MvccError::InvariantViolation {
            detail: format!("số dư '{from_key}' ({from_bal}) nhỏ hơn {amount}"),
        });
    }

    let Some(new_from) = from_bal.checked_sub(amount) else {
        store.abort(tx);
        return Err(MvccError::InvariantViolation {
            detail: "tràn số khi trừ tài khoản nguồn".to_string(),
        });
    };
    let Some(new_to) = to_bal.checked_add(amount) else {
        store.abort(tx);
        return Err(MvccError::InvariantViolation {
            detail: "tràn số khi cộng tài khoản đích".to_string(),
        });
    };

    if let Err(err) = store.write(&tx, from_key, &new_from.to_string()) {
        store.abort(tx);
        return Err(err);
    }
    if let Err(err) = store.write(&tx, to_key, &new_to.to_string()) {
        store.abort(tx);
        return Err(err);
    }

    store.try_commit(tx)
}

fn main() {
    println!("============================================================");
    println!("  GIAO DỊCH, ĐẢM BẢO ACID & KIỂM SOÁT ĐỒNG THỜI MVCC TRONG RUST");
    println!("============================================================");

    let mut store = MvccStore::new();

    // 1. Khởi tạo số dư ban đầu và xác nhận qua WAL
    let init = store.begin();
    store.write(&init, "account:A", "1000").unwrap();
    store.write(&init, "account:B", "500").unwrap();
    let receipt = store.try_commit(init).unwrap();
    println!(
        "[1] Khởi tạo (tx={}, commit_lsn={}): A=1000, B=500",
        receipt.tx_id, receipt.commit_lsn
    );

    // 2. Chứng minh người đọc không chặn người ghi, không Dirty Read & không trôi ảnh chụp
    let reader = store.begin();
    let writer = store.begin();
    store.write(&writer, "account:A", "1500").unwrap();
    let early = store.begin();

    assert_eq!(store.read(&reader, "account:A"), Some("1000"));
    assert_eq!(store.read(&early, "account:A"), Some("1000"));
    assert_eq!(store.read(&writer, "account:A"), Some("1500"));

    store.commit(writer);
    assert_eq!(store.read(&reader, "account:A"), Some("1000"));
    let late = store.begin();
    assert_eq!(store.read(&late, "account:A"), Some("1500"));
    println!(
        "[2] Snapshot Isolation: reader(#{}) thấy 1000 ổn định, late(#{}) thấy 1500",
        reader.id, late.id
    );
    store.commit(reader);
    store.commit(early);
    store.commit(late);

    // 3. Chống Lost Update bằng First-Updater-Wins + thử lại an toàn
    let t_a = store.begin();
    let t_b = store.begin();
    let seen_a: i64 = store.read(&t_a, "account:A").unwrap().parse().unwrap();
    let seen_b: i64 = store.read(&t_b, "account:A").unwrap().parse().unwrap();
    store
        .write(&t_a, "account:A", &(seen_a + 100).to_string())
        .unwrap();
    let conflict = store.write(&t_b, "account:A", &(seen_b + 200).to_string());
    assert!(matches!(conflict, Err(MvccError::WriteConflict { .. })));
    store.commit(t_a);
    store.abort(t_b);

    let retry = store.begin();
    let seen_retry: i64 = store.read(&retry, "account:A").unwrap().parse().unwrap();
    store
        .write(&retry, "account:A", &(seen_retry + 200).to_string())
        .unwrap();
    store.commit(retry);

    // 4. Chuyển tiền nguyên tử giữ tổng A + B bất biến
    transfer_funds(
        &mut store,
        "account:A",
        "account:B",
        300,
        IsolationLevel::Serializable,
    )
    .unwrap();
    let check = store.begin();
    println!(
        "[3] Sau thử lại & chuyển 300 A->B: A={:?}, B={:?}",
        store.read(&check, "account:A"),
        store.read(&check, "account:B")
    );
    assert_eq!(store.read(&check, "account:A"), Some("1500"));
    assert_eq!(store.read(&check, "account:B"), Some("800"));
    store.commit(check);

    // 5. Mô phỏng Write Skew bị chặn bởi Serializable Snapshot Isolation (SSI)
    let seed_doc = store.begin();
    store.write(&seed_doc, "doc:alice", "on_call").unwrap();
    store.write(&seed_doc, "doc:bob", "on_call").unwrap();
    store.commit(seed_doc);

    let d1 = store.begin_with(IsolationLevel::Serializable);
    let d2 = store.begin_with(IsolationLevel::Serializable);
    assert_eq!(store.read_tracked(&d1, "doc:alice"), Some("on_call"));
    assert_eq!(store.read_tracked(&d1, "doc:bob"), Some("on_call"));
    assert_eq!(store.read_tracked(&d2, "doc:alice"), Some("on_call"));
    assert_eq!(store.read_tracked(&d2, "doc:bob"), Some("on_call"));
    store.write(&d1, "doc:alice", "off").unwrap();
    store.write(&d2, "doc:bob", "off").unwrap();
    assert!(store.try_commit(d1).is_ok());
    let skew_blocked = store.try_commit(d2);
    assert!(matches!(
        skew_blocked,
        Err(MvccError::SerializationFailure { .. })
    ));
    println!(
        "[4] SSI đã chặn đứng dị thường Write Skew: {:?}",
        skew_blocked
    );

    // 6. Dọn rác + Đóng băng (VACUUM FREEZE) & Khôi phục từ WAL
    let stats = store.vacuum_freeze();
    println!(
        "[5] VACUUM FREEZE: đã dọn {} phiên bản, đóng băng {} phiên bản, cắt {} trạng thái cũ",
        stats.removed_versions, stats.frozen_versions, stats.pruned_statuses
    );
    let (_recovered, report) = MvccStore::recover_from_wal(store.wal().records()).unwrap();
    println!(
        "[6] Phục hồi WAL: {} giao dịch commit, {} giao dịch undo, {} khóa sống",
        report.committed_txs, report.undone_txs, report.recovered_keys
    );
    println!("============================================================");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with(key: &str, value: &str) -> MvccStore {
        let mut store = MvccStore::new();
        let t = store.begin();
        store.write(&t, key, value).unwrap();
        store.commit(t);
        store
    }

    #[test]
    fn transaction_ids_are_unique_and_increasing() {
        let mut store = MvccStore::new();
        let ids: Vec<TxId> = (0..5)
            .map(|_| {
                let t = store.begin();
                let id = t.id;
                store.commit(t);
                id
            })
            .collect();
        assert_eq!(ids, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn no_dirty_read_even_for_younger_transactions() {
        let mut store = store_with("k", "old");
        let writer = store.begin();
        store.write(&writer, "k", "uncommitted").unwrap();
        let younger = store.begin();
        assert_eq!(store.read(&younger, "k"), Some("old"));
        store.abort(writer);
        assert_eq!(store.read(&younger, "k"), Some("old"));
    }

    #[test]
    fn repeatable_read_within_snapshot() {
        let mut store = store_with("k", "v1");
        let reader = store.begin();
        assert_eq!(store.read(&reader, "k"), Some("v1"));
        let writer = store.begin();
        store.write(&writer, "k", "v2").unwrap();
        store.commit(writer);
        assert_eq!(
            store.read(&reader, "k"),
            Some("v1"),
            "ảnh chụp không được đổi"
        );
        let after = store.begin();
        assert_eq!(store.read(&after, "k"), Some("v2"));
    }

    #[test]
    fn transaction_active_at_begin_stays_invisible_after_commit() {
        let mut store = MvccStore::new();
        let t2 = store.begin();
        let t3 = store.begin();
        store.write(&t2, "k", "from_t2").unwrap();
        store.commit(t2);
        assert_eq!(store.read(&t3, "k"), None);
    }

    #[test]
    fn lost_update_is_prevented() {
        let mut store = store_with("counter", "0");
        let a = store.begin();
        let b = store.begin();
        store.write(&a, "counter", "1").unwrap();
        assert_eq!(
            store.write(&b, "counter", "1"),
            Err(MvccError::WriteConflict {
                key: "counter".into(),
                other_tx: a.id
            })
        );
        store.commit(a);
        assert!(store.write(&b, "counter", "1").is_err());
        store.abort(b);
        let c = store.begin();
        store.write(&c, "counter", "2").unwrap();
        store.commit(c);
        let d = store.begin();
        assert_eq!(store.read(&d, "counter"), Some("2"));
    }

    #[test]
    fn aborted_writes_and_deletes_are_invisible() {
        let mut store = store_with("k", "keep");
        let t = store.begin();
        store.write(&t, "k", "discard").unwrap();
        store.write(&t, "k", "discard again").unwrap();
        assert_eq!(store.read(&t, "k"), Some("discard again"));
        store.abort(t);
        let t = store.begin();
        assert!(store.delete(&t, "k").unwrap());
        assert_eq!(store.read(&t, "k"), None);
        store.abort(t);
        let after = store.begin();
        assert_eq!(store.read(&after, "k"), Some("keep"));
        store.write(&after, "k", "new").unwrap();
        store.commit(after);
    }

    #[test]
    fn committed_delete_hides_key_for_later_snapshots_only() {
        let mut store = store_with("k", "v");
        let old_reader = store.begin();
        let deleter = store.begin();
        assert!(store.delete(&deleter, "k").unwrap());
        store.commit(deleter);
        assert_eq!(store.read(&old_reader, "k"), Some("v"));
        let new_reader = store.begin();
        assert_eq!(store.read(&new_reader, "k"), None);
    }

    #[test]
    fn vacuum_keeps_versions_needed_by_active_snapshots() {
        let mut store = store_with("k", "v1");
        let old_reader = store.begin();
        let w = store.begin();
        store.write(&w, "k", "v2").unwrap();
        store.commit(w);
        assert_eq!(store.vacuum(), 0, "old_reader vẫn cần v1");
        assert_eq!(store.read(&old_reader, "k"), Some("v1"));
        store.commit(old_reader);
        assert_eq!(store.vacuum(), 1);
        let t = store.begin();
        assert_eq!(store.read(&t, "k"), Some("v2"));
    }

    #[test]
    fn write_same_key_twice_in_same_tx_updates_in_place() {
        let mut store = MvccStore::new();
        let t = store.begin();
        store.write(&t, "k", "first").unwrap();
        store.write(&t, "k", "second").unwrap();
        assert_eq!(store.inspect_versions("k").len(), 1);
        assert_eq!(store.read(&t, "k"), Some("second"));
        store.commit(t);
        let check = store.begin();
        assert_eq!(store.read(&check, "k"), Some("second"));
    }

    #[test]
    fn delete_missing_or_already_deleted_key_returns_false() {
        let mut store = store_with("k", "v");
        let t1 = store.begin();
        assert!(!store.delete(&t1, "missing").unwrap());
        assert!(store.delete(&t1, "k").unwrap());
        assert!(!store.delete(&t1, "k").unwrap());
        store.commit(t1);

        let t2 = store.begin();
        assert!(!store.delete(&t2, "k").unwrap());
        store.commit(t2);
    }

    #[test]
    fn snapshot_isolation_prevents_phantom_reads_on_scan_prefix() {
        let mut store = MvccStore::new();
        let t0 = store.begin();
        store.write(&t0, "order:01", "100").unwrap();
        store.write(&t0, "order:02", "200").unwrap();
        store.write(&t0, "user:01", "alice").unwrap();
        store.commit(t0);

        let scanner = store.begin();
        assert_eq!(
            store.scan_prefix(&scanner, "order:"),
            vec![("order:01", "100"), ("order:02", "200")]
        );

        let inserter = store.begin();
        store.write(&inserter, "order:03", "300").unwrap();
        store.commit(inserter);

        // Ảnh chụp của `scanner` không được xuất hiện bản ghi bóng ma "order:03".
        assert_eq!(
            store.scan_prefix(&scanner, "order:"),
            vec![("order:01", "100"), ("order:02", "200")]
        );
        store.commit(scanner);

        let fresh = store.begin();
        assert_eq!(
            store.scan_prefix(&fresh, "order:"),
            vec![
                ("order:01", "100"),
                ("order:02", "200"),
                ("order:03", "300")
            ]
        );
    }

    #[test]
    fn read_committed_blocks_dirty_read_but_allows_non_repeatable_and_phantom() {
        let mut store = store_with("order:01", "100");
        let rc = store.begin_with(IsolationLevel::ReadCommitted);
        assert_eq!(store.read(&rc, "order:01"), Some("100"));

        let writer = store.begin();
        store.write(&writer, "order:01", "250").unwrap();
        store.write(&writer, "order:02", "400").unwrap();
        // Chưa commit -> ReadCommitted tuyệt đối không Dirty Read.
        assert_eq!(store.read(&rc, "order:01"), Some("100"));

        store.commit(writer);
        // Sau khi commit -> câu lệnh mới trong ReadCommitted thấy ngay thay đổi (Non-Repeatable + Phantom).
        assert_eq!(store.read(&rc, "order:01"), Some("250"));
        assert_eq!(
            store.scan_prefix(&rc, "order:"),
            vec![("order:01", "250"), ("order:02", "400")]
        );
        store.commit(rc);
    }

    #[test]
    fn read_committed_can_overwrite_after_concurrent_writer_commits() {
        let mut store = store_with("k", "v0");
        let w1 = store.begin();
        let rc = store.begin_with(IsolationLevel::ReadCommitted);

        store.write(&w1, "k", "v1").unwrap();
        // Trong lúc w1 chưa commit -> bị chặn để không ghi đè bản ghi chưa xác nhận.
        assert!(matches!(
            store.write(&rc, "k", "v2"),
            Err(MvccError::WriteConflict { .. })
        ));

        store.commit(w1);
        // Sau khi w1 commit, ReadCommitted nhìn thấy "v1" nên được phép ghi tiếp "v2".
        store.write(&rc, "k", "v2").unwrap();
        store.commit(rc);

        let check = store.begin();
        assert_eq!(store.read(&check, "k"), Some("v2"));
    }

    #[test]
    fn snapshot_isolation_allows_write_skew_on_disjoint_keys() {
        let mut store = MvccStore::new();
        let seed = store.begin();
        store.write(&seed, "doc:alice", "on_call").unwrap();
        store.write(&seed, "doc:bob", "on_call").unwrap();
        store.commit(seed);

        let t1 = store.begin();
        let t2 = store.begin();
        assert_eq!(store.read(&t1, "doc:bob"), Some("on_call"));
        assert_eq!(store.read(&t2, "doc:alice"), Some("on_call"));

        store.write(&t1, "doc:alice", "off").unwrap();
        store.write(&t2, "doc:bob", "off").unwrap();
        store.commit(t1);
        store.commit(t2);

        let after = store.begin();
        assert_eq!(store.read(&after, "doc:alice"), Some("off"));
        assert_eq!(store.read(&after, "doc:bob"), Some("off"));
    }

    #[test]
    fn serializable_ssi_blocks_two_tx_write_skew_across_interleavings() {
        // Kịch bản A: cả hai đọc trước, ghi song song, commit lần lượt.
        let mut store = MvccStore::new();
        let seed = store.begin();
        store.write(&seed, "doc:alice", "on_call").unwrap();
        store.write(&seed, "doc:bob", "on_call").unwrap();
        store.commit(seed);

        let t1 = store.begin_with(IsolationLevel::Serializable);
        let t2 = store.begin_with(IsolationLevel::Serializable);
        store.read_tracked(&t1, "doc:alice");
        store.read_tracked(&t1, "doc:bob");
        store.read_tracked(&t2, "doc:alice");
        store.read_tracked(&t2, "doc:bob");
        store.write(&t1, "doc:alice", "off").unwrap();
        store.write(&t2, "doc:bob", "off").unwrap();

        assert!(store.try_commit(t1).is_ok());
        assert!(matches!(
            store.try_commit(t2),
            Err(MvccError::SerializationFailure { .. })
        ));

        // Kịch bản B: t3 ghi trước khi t4 đọc "doc:alice".
        let mut store2 = MvccStore::new();
        let seed2 = store2.begin();
        store2.write(&seed2, "doc:alice", "on_call").unwrap();
        store2.write(&seed2, "doc:bob", "on_call").unwrap();
        store2.commit(seed2);

        let t3 = store2.begin_with(IsolationLevel::Serializable);
        let t4 = store2.begin_with(IsolationLevel::Serializable);
        store2.read_tracked(&t3, "doc:bob");
        store2.write(&t3, "doc:alice", "off").unwrap();
        assert!(store2.try_commit(t3).is_ok());

        assert_eq!(store2.read_tracked(&t4, "doc:alice"), Some("on_call"));
        store2.write(&t4, "doc:bob", "off").unwrap();
        assert!(matches!(
            store2.try_commit(t4),
            Err(MvccError::SerializationFailure { .. })
        ));
    }

    #[test]
    fn serializable_ssi_blocks_predicate_phantom_write_skew_via_scan_prefix() {
        let mut store = MvccStore::new();
        let seed = store.begin();
        store.write(&seed, "shift:alice", "on").unwrap();
        store.commit(seed);

        let t1 = store.begin_with(IsolationLevel::Serializable);
        let t2 = store.begin_with(IsolationLevel::Serializable);
        assert_eq!(
            store.scan_prefix_tracked(&t1, "shift:"),
            vec![("shift:alice", "on")]
        );
        assert_eq!(
            store.scan_prefix_tracked(&t2, "shift:"),
            vec![("shift:alice", "on")]
        );

        // Hai giao dịch chèn hai khóa mới rời nhau vào cùng dải tiền tố đã quét.
        store.write(&t1, "shift:bob", "off").unwrap();
        store.write(&t2, "shift:charlie", "off").unwrap();

        assert!(store.try_commit(t1).is_ok());
        assert!(matches!(
            store.try_commit(t2),
            Err(MvccError::SerializationFailure { .. })
        ));
    }

    #[test]
    fn serializable_ssi_allows_disjoint_and_read_only_concurrent_txs() {
        let mut store = MvccStore::new();
        let seed = store.begin();
        store.write(&seed, "k1", "10").unwrap();
        store.write(&seed, "k2", "20").unwrap();
        store.commit(seed);

        let t1 = store.begin_with(IsolationLevel::Serializable);
        let t2 = store.begin_with(IsolationLevel::Serializable);
        let observer = store.begin_with(IsolationLevel::Serializable);

        assert_eq!(store.read_tracked(&t1, "k1"), Some("10"));
        store.write(&t1, "k1", "11").unwrap();

        assert_eq!(store.read_tracked(&t2, "k2"), Some("20"));
        store.write(&t2, "k2", "21").unwrap();

        assert_eq!(store.read_tracked(&observer, "k1"), Some("10"));
        assert_eq!(store.read_tracked(&observer, "k2"), Some("20"));

        assert!(store.try_commit(t1).is_ok());
        assert!(store.try_commit(t2).is_ok());
        assert!(store.try_commit(observer).is_ok());
    }

    #[test]
    fn serializable_ssi_breaks_three_tx_cycle_with_single_abort() {
        let mut store = MvccStore::new();
        let seed = store.begin();
        store.write(&seed, "x", "0").unwrap();
        store.write(&seed, "y", "0").unwrap();
        store.write(&seed, "z", "0").unwrap();
        store.commit(seed);

        let t1 = store.begin_with(IsolationLevel::Serializable);
        let t2 = store.begin_with(IsolationLevel::Serializable);
        let t3 = store.begin_with(IsolationLevel::Serializable);

        store.read_tracked(&t1, "x");
        store.read_tracked(&t2, "y");
        store.read_tracked(&t3, "z");

        // Tạo vòng cạnh rw: T1 -> T2 -> T3 -> T1.
        store.write(&t2, "x", "1").unwrap();
        store.write(&t3, "y", "1").unwrap();
        store.write(&t1, "z", "1").unwrap();

        assert!(store.try_commit(t1).is_ok());
        assert!(matches!(
            store.try_commit(t2),
            Err(MvccError::SerializationFailure { .. })
        ));
        // T2 đã bị hủy, nên T3 không còn kẹt trong chu trình và commit sạch sẽ.
        assert!(store.try_commit(t3).is_ok());
    }

    #[test]
    fn vacuum_freeze_sets_frozen_tx_id_and_prunes_statuses_safely() {
        let mut store = store_with("old_key", "immortal");
        let t_temp = store.begin();
        store.write(&t_temp, "temp", "v1").unwrap();
        store.commit(t_temp);
        let t_up = store.begin();
        store.write(&t_up, "temp", "v2").unwrap();
        store.commit(t_up);
        assert!(store.status_count() >= 3);

        let stats = store.vacuum_freeze();
        assert_eq!(stats.removed_versions, 1);
        assert_eq!(stats.frozen_versions, 2);
        assert_eq!(stats.pruned_statuses, 3);
        assert_eq!(store.status_count(), 0);
        assert_eq!(
            store.inspect_versions("old_key")[0].created_by_tx,
            FROZEN_TX_ID
        );

        // Bản ghi đóng băng vẫn luôn khả kiến dù bảng `statuses` đã được giải phóng hoàn toàn.
        let reader = store.begin();
        assert_eq!(store.read(&reader, "old_key"), Some("immortal"));
        assert_eq!(store.read(&reader, "temp"), Some("v2"));
    }

    #[test]
    fn vacuum_freeze_respects_long_running_active_snapshot_horizon() {
        let mut store = store_with("ancient", "v1");
        let long_reader = store.begin();
        let updater = store.begin();
        store.write(&updater, "ancient", "v2").unwrap();
        store.commit(updater);

        let stats = store.vacuum_freeze();
        // `long_reader` giữ horizon = 2: bản v1 bị xóa bởi tx 3 >= horizon -> chưa được dọn;
        // nhưng tx 1 < horizon nên v1 được đóng băng an toàn!
        assert_eq!(stats.removed_versions, 0);
        assert_eq!(stats.frozen_versions, 1);
        assert_eq!(store.read(&long_reader, "ancient"), Some("v1"));

        store.commit(long_reader);
        let stats2 = store.vacuum_freeze();
        assert_eq!(stats2.removed_versions, 1);
        assert_eq!(stats2.frozen_versions, 1);
    }

    #[test]
    fn wal_recovery_redoes_committed_and_undoes_uncommitted_after_crash() {
        let mut store = MvccStore::new();
        let t1 = store.begin();
        store.write(&t1, "acct:1", "100").unwrap();
        store.write(&t1, "acct:2", "200").unwrap();
        store.commit(t1);

        let t2 = store.begin();
        store.write(&t2, "acct:1", "999").unwrap();
        store.delete(&t2, "acct:2").unwrap();
        // Mô phỏng sập nguồn trước khi t2 kịp commit (chỉ giữ bản ghi WAL hiện có).
        let crashed_log = store.wal().records().to_vec();

        let (recovered, report) = MvccStore::recover_from_wal(&crashed_log).unwrap();
        assert_eq!(report.committed_txs, 1);
        assert_eq!(report.undone_txs, 1);
        assert!(!report.truncated_corrupted_tail);
        assert_eq!(report.recovered_keys, 2);
        assert_eq!(recovered.wal().records().len(), crashed_log.len());

        let mut recovered = recovered;
        let check = recovered.begin();
        assert_eq!(check.id, 3);
        assert_eq!(recovered.read(&check, "acct:1"), Some("100"));
        assert_eq!(recovered.read(&check, "acct:2"), Some("200"));
    }

    #[test]
    fn snapshot_and_wal_metadata_track_lifecycle_accurately() {
        let mut store = MvccStore::new();
        let t1 = store.begin();
        assert_eq!(t1.isolation(), IsolationLevel::Snapshot);
        assert_eq!(t1.snapshot().xmin(), 1);
        assert_eq!(t1.snapshot().xmax(), 1);
        assert!(t1.snapshot().active_txs().is_empty());

        let t2 = store.begin_with(IsolationLevel::Serializable);
        assert_eq!(t2.isolation(), IsolationLevel::Serializable);
        assert_eq!(t2.snapshot().xmin(), 1);
        assert_eq!(t2.snapshot().xmax(), 2);
        assert!(t2.snapshot().active_txs().contains(&1));
        assert!(store.wal().pending_sync_count() >= 2);
        let calls_before = store.wal().fsync_calls();

        let receipt = store.try_commit(t1).unwrap();
        assert_eq!(store.wal().fsync_calls(), calls_before + 1);
        assert_eq!(store.wal().synced_lsn(), receipt.commit_lsn);
        assert_eq!(store.wal().pending_sync_count(), 0);
        store.abort(t2);
    }

    #[test]
    fn wal_recovery_rejects_non_increasing_lsn_and_handles_empty_log() {
        let (empty_store, empty_report) = MvccStore::recover_from_wal(&[]).unwrap();
        assert_eq!(empty_report.committed_txs, 0);
        assert_eq!(empty_store.wal().synced_lsn(), 0);

        let bad = vec![
            WalRecord::new(
                2,
                1,
                WalOp::Begin {
                    isolation: IsolationLevel::Snapshot,
                },
            ),
            WalRecord::new(2, 1, WalOp::Commit),
        ];
        assert!(matches!(
            MvccStore::recover_from_wal(&bad),
            Err(MvccError::WalCorruption { lsn: 2, .. })
        ));
    }

    #[test]
    fn wal_recovery_truncates_torn_tail_and_rejects_mid_log_corruption() {
        let mut store = MvccStore::new();
        let t1 = store.begin();
        store.write(&t1, "k", "stable").unwrap();
        store.commit(t1);

        let t2 = store.begin();
        store.write(&t2, "k", "half-written").unwrap();
        let mut torn_log = store.wal().records().to_vec();
        torn_log.last_mut().unwrap().checksum ^= 0xDEAD_BEEF;

        let (mut recovered, report) = MvccStore::recover_from_wal(&torn_log).unwrap();
        assert!(report.truncated_corrupted_tail);
        let r = recovered.begin();
        assert_eq!(recovered.read(&r, "k"), Some("stable"));

        // Hỏng checksum ở bản ghi GIỮA nhật ký -> phải báo lỗi WalCorruption, không âm thầm cắt cụt!
        let mut mid_corrupted = store.wal().records().to_vec();
        mid_corrupted[1].checksum ^= 0x1;
        assert!(matches!(
            MvccStore::recover_from_wal(&mid_corrupted),
            Err(MvccError::WalCorruption { lsn: 2, .. })
        ));
    }

    #[test]
    fn transfer_funds_enforces_atomicity_and_consistency_invariants() {
        let mut store = MvccStore::new();
        let seed = store.begin();
        store.write(&seed, "a", "500").unwrap();
        store.write(&seed, "b", "500").unwrap();
        store.commit(seed);

        assert!(matches!(
            transfer_funds(&mut store, "a", "b", 0, IsolationLevel::Snapshot),
            Err(MvccError::InvariantViolation { .. })
        ));
        assert!(matches!(
            transfer_funds(&mut store, "a", "b", 600, IsolationLevel::Snapshot),
            Err(MvccError::InvariantViolation { .. })
        ));
        assert!(matches!(
            transfer_funds(&mut store, "a", "missing", 100, IsolationLevel::Snapshot),
            Err(MvccError::InvariantViolation { .. })
        ));

        let receipt =
            transfer_funds(&mut store, "a", "b", 150, IsolationLevel::Serializable).unwrap();
        assert!(receipt.commit_lsn > 0);
        let check = store.begin();
        assert_eq!(store.read(&check, "a"), Some("350"));
        assert_eq!(store.read(&check, "b"), Some("650"));
    }

    #[test]
    fn mvcc_error_display_and_foreign_tx_rejection() {
        let mut store_a = store_with("k", "v");
        let mut store_b = MvccStore::new();
        let tx_from_b = store_b.begin();

        let err = store_a.write(&tx_from_b, "k", "intrude").unwrap_err();
        assert!(matches!(err, MvccError::InvalidTransactionState { .. }));
        assert!(err.to_string().contains("không hợp lệ"));
        assert_eq!(store_a.active_tx_count(), 0);
        store_b.abort(tx_from_b);
    }
}
