#![forbid(unsafe_code)]

//! Chương 53: Nền tảng hệ phân tán, Định lý CAP & Thuật toán đồng thuận Raft
//! (Distributed Consensus, CAP Theorem & Raft Protocol).
//!
//! Crate này hiện thực hóa toàn bộ nền tảng đồng thuận phân tán bằng
//! **100% Rust 2024 thuần `std`** với bốn mô-đun tách biệt:
//! - [`clock`]: Đồng hồ logic Lamport (`LamportClock`) và đồng hồ vector
//!   (`VectorClock`) phát hiện quan hệ nhân–quả và xung đột ghi đồng thời.
//! - [`cap`]: Mô phỏng Định lý CAP & PACELC (`CapCluster`), hình học quá bán
//!   `quorum` và hòa giải xung đột Last-Write-Wins khi mạng nối lại.
//! - [`raft`]: Động cơ đồng thuận Raft chuẩn hóa theo bài báo gốc (Hình 2,
//!   hạn chế bầu cử §5.4.1, quay lui nhanh §5.3, luật Hình 8 §5.4.2, `NOOP` khi
//!   nhậm chức, đọc tuyến tính `ReadIndex`, và máy trạng thái `KvStateMachine`).
//! - [`cluster`]: Bộ mô phỏng mạng tất định có tiêm sự cố chia cắt mạng
//!   (split-brain), lặp gói tin, sập/khởi động lại nút và kiểm tra bất biến.

pub use raft::{LogEntry, RaftNode, RaftRole};

/// Ngưỡng quá bán của cả cụm (tính cả Leader): `floor(N / 2) + 1`.
pub fn quorum(total_nodes: usize) -> usize {
    total_nodes / 2 + 1
}

/// Số nút tối đa có thể sập đồng thời mà cụm vẫn giữ được đa số.
pub fn max_crash_faults(total_nodes: usize) -> usize {
    total_nodes.saturating_sub(1) / 2
}

pub mod clock {
    use std::collections::{BTreeMap, BTreeSet};

    /// Quan hệ thứ tự nhân–quả giữa hai đồng hồ vector.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CausalOrder {
        /// Sự kiện A xảy ra trước sự kiện B (`A -> B`).
        Before,
        /// Sự kiện A xảy ra sau sự kiện B (`B -> A`).
        After,
        /// Hai đồng hồ vector trùng khớp hoàn toàn.
        Equal,
        /// Hai sự kiện đồng thời, không có đường đi nhân–quả (`A || B`).
        Concurrent,
    }

    /// Đồng hồ logic Lamport bảo toàn thứ tự từng phần: nếu `a -> b` thì `L(a) < L(b)`.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct LamportClock {
        time: u64,
    }

    impl LamportClock {
        /// Khởi tạo đồng hồ Lamport ở mốc 0.
        pub fn new() -> Self {
            Self { time: 0 }
        }

        /// Đọc giá trị đồng hồ logic hiện tại.
        pub fn now(&self) -> u64 {
            self.time
        }

        /// Tăng đồng hồ khi có sự kiện cục bộ hoặc gửi thông điệp.
        pub fn tick(&mut self) -> u64 {
            self.time = self.time.saturating_add(1);
            self.time
        }

        /// Hợp nhất khi nhận thông điệp mang nhãn thời gian `remote_time`.
        pub fn update(&mut self, remote_time: u64) -> u64 {
            self.time = self.time.max(remote_time).saturating_add(1);
            self.time
        }
    }

    /// Đồng hồ vector phát hiện chính xác quan hệ nhân–quả và ghi xung đột đồng thời.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct VectorClock {
        clocks: BTreeMap<u64, u64>,
    }

    impl VectorClock {
        /// Khởi tạo đồng hồ vector rỗng.
        pub fn new() -> Self {
            Self {
                clocks: BTreeMap::new(),
            }
        }

        /// Tạo đồng hồ vector từ danh sách `(node_id, counter)`.
        pub fn from_pairs(pairs: &[(u64, u64)]) -> Self {
            let mut vc = Self::new();
            for &(node_id, count) in pairs {
                if count > 0 {
                    vc.clocks.insert(node_id, count);
                }
            }
            vc
        }

        /// Đọc bộ đếm của một nút cụ thể.
        pub fn get(&self, node_id: u64) -> u64 {
            self.clocks.get(&node_id).copied().unwrap_or(0)
        }

        /// Tăng bộ đếm cho nút `node_id` khi phát sinh sự kiện mới.
        pub fn increment(&mut self, node_id: u64) -> u64 {
            let entry = self.clocks.entry(node_id).or_insert(0);
            *entry = entry.saturating_add(1);
            *entry
        }

        /// Hợp nhất từng thành phần theo phép lấy cực đại (`max`) khi đồng bộ.
        pub fn merge(&mut self, other: &VectorClock) {
            for (&node_id, &remote_val) in &other.clocks {
                let entry = self.clocks.entry(node_id).or_insert(0);
                *entry = (*entry).max(remote_val);
            }
        }

        /// So sánh quan hệ nhân–quả giữa `self` và `other`.
        pub fn compare(&self, other: &VectorClock) -> CausalOrder {
            let keys: BTreeSet<u64> = self
                .clocks
                .keys()
                .chain(other.clocks.keys())
                .copied()
                .collect();
            let mut le_all = true;
            let mut ge_all = true;
            for k in keys {
                let a = self.get(k);
                let b = other.get(k);
                if a > b {
                    le_all = false;
                }
                if a < b {
                    ge_all = false;
                }
            }
            match (le_all, ge_all) {
                (true, true) => CausalOrder::Equal,
                (true, false) => CausalOrder::Before,
                (false, true) => CausalOrder::After,
                (false, false) => CausalOrder::Concurrent,
            }
        }
    }
}

pub mod cap {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fmt::{self, Display};

    use crate::clock::{CausalOrder, LamportClock, VectorClock};
    use crate::quorum;

    /// Chế độ đánh đổi CAP/PACELC của cụm lưu trữ phân tán.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ConsistencyMode {
        /// PC/EC: Khi chia cắt từ chối thiểu số (bảo vệ C); khi bình thường chịu trễ đồng bộ.
        CpLinearizable,
        /// PA/EL: Khi chia cắt vẫn cho phép ghi mọi phía (bảo vệ A); khi bình thường phản hồi cục bộ nhanh.
        ApEventual,
    }

    /// Lỗi miền từ mô phỏng CAP/PACELC.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum CapError {
        EmptyCluster,
        UnknownNode(u64),
        PartitionUnavailable { reachable: usize, required: usize },
    }

    impl Display for CapError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyCluster => write!(f, "Cụm CAP không thể có 0 nút"),
                Self::UnknownNode(id) => write!(f, "Không tìm thấy nút #{id} trong cụm"),
                Self::PartitionUnavailable {
                    reachable,
                    required,
                } => write!(
                    f,
                    "Bị cô lập ở nhánh thiểu số ({reachable}/{required} nút): từ chối thao tác để bảo toàn CP"
                ),
            }
        }
    }

    impl std::error::Error for CapError {}

    /// Một phiên bản giá trị gắn kèm đồng hồ Lamport, đồng hồ vector và nút ghi.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct VersionedValue {
        pub value: String,
        pub lamport_ts: u64,
        pub writer_id: u64,
        pub vclock: VectorClock,
    }

    /// Kết quả đọc ở tầng CAP.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ReadOutcome {
        /// Một giá trị duy nhất nhất quán tại nút điều phối.
        Single(Option<VersionedValue>),
        /// Phát hiện nhiều phiên bản xung đột đồng thời (`A || B`) cần ứng dụng hoặc CRDT giải quyết.
        ConcurrentConflicts(Vec<VersionedValue>),
    }

    /// Biên lai thao tác ghi cho thấy độ trễ PACELC và số bản sao nhận đồng bộ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct WriteReceipt {
        pub acked_replicas: usize,
        pub latency_units: u64,
        pub lamport_ts: u64,
    }

    #[derive(Debug, Clone)]
    struct ReplicaNode {
        clock: LamportClock,
        data: BTreeMap<String, VersionedValue>,
    }

    /// Mô phỏng cụm sao chép đối chiếu trực tiếp đánh đổi CP vs AP (CAP) và Latency vs Consistency (PACELC).
    pub struct CapCluster {
        mode: ConsistencyMode,
        nodes: BTreeMap<u64, ReplicaNode>,
        blocked: BTreeSet<(u64, u64)>,
    }

    impl CapCluster {
        /// Khởi tạo cụm CAP/PACELC với danh sách nút và chế độ nhất quán.
        pub fn new(node_ids: &[u64], mode: ConsistencyMode) -> Result<Self, CapError> {
            if node_ids.is_empty() {
                return Err(CapError::EmptyCluster);
            }
            let mut nodes = BTreeMap::new();
            for &id in node_ids {
                nodes.insert(
                    id,
                    ReplicaNode {
                        clock: LamportClock::new(),
                        data: BTreeMap::new(),
                    },
                );
            }
            Ok(Self {
                mode,
                nodes,
                blocked: BTreeSet::new(),
            })
        }

        /// Đọc chế độ nhất quán hiện hành của cụm.
        pub fn mode(&self) -> ConsistencyMode {
            self.mode
        }

        /// Cắt đứt liên lạc hai chiều giữa `group_a` và `group_b`.
        pub fn partition(&mut self, group_a: &[u64], group_b: &[u64]) {
            for &a in group_a {
                for &b in group_b {
                    if a != b {
                        self.blocked.insert((a, b));
                        self.blocked.insert((b, a));
                    }
                }
            }
        }

        /// Khôi phục toàn bộ kết nối mạng giữa các nút.
        pub fn heal(&mut self) {
            self.blocked.clear();
        }

        fn reachable_from(&self, origin: u64) -> Result<Vec<u64>, CapError> {
            if !self.nodes.contains_key(&origin) {
                return Err(CapError::UnknownNode(origin));
            }
            Ok(self
                .nodes
                .keys()
                .copied()
                .filter(|&id| id == origin || !self.blocked.contains(&(origin, id)))
                .collect())
        }

        /// Ghi một cặp `(key, value)` thông qua nút điều phối `coordinator`.
        pub fn write(
            &mut self,
            coordinator: u64,
            key: &str,
            value: &str,
        ) -> Result<WriteReceipt, CapError> {
            let reachable = self.reachable_from(coordinator)?;
            let required = quorum(self.nodes.len());

            if self.mode == ConsistencyMode::CpLinearizable && reachable.len() < required {
                return Err(CapError::PartitionUnavailable {
                    reachable: reachable.len(),
                    required,
                });
            }

            let base_vc = self.nodes[&coordinator]
                .data
                .get(key)
                .map(|v| v.vclock.clone())
                .unwrap_or_default();
            let mut new_vc = base_vc;
            new_vc.increment(coordinator);

            let ts = {
                let node = self
                    .nodes
                    .get_mut(&coordinator)
                    .ok_or(CapError::UnknownNode(coordinator))?;
                node.clock.tick()
            };

            let version = VersionedValue {
                value: value.to_string(),
                lamport_ts: ts,
                writer_id: coordinator,
                vclock: new_vc,
            };

            match self.mode {
                ConsistencyMode::CpLinearizable => {
                    // PACELC (PC/EC): Ghi đồng bộ tới mọi nút trong nhánh đa số trước khi trả OK
                    for &peer in &reachable {
                        if let Some(n) = self.nodes.get_mut(&peer) {
                            n.clock.update(ts);
                            n.data.insert(key.to_string(), version.clone());
                        }
                    }
                    let latency = if reachable.len() > 1 { 20 } else { 1 };
                    Ok(WriteReceipt {
                        acked_replicas: reachable.len(),
                        latency_units: latency,
                        lamport_ts: ts,
                    })
                }
                ConsistencyMode::ApEventual => {
                    // PACELC (PA/EL): Phản hồi ngay ở nút cục bộ (1 đơn vị trễ), chỉ lan truyền
                    // bất đồng bộ trong vùng kết nối được; phần bị cô lập vẫn giữ bản cũ/ghi riêng.
                    for &peer in &reachable {
                        if let Some(n) = self.nodes.get_mut(&peer) {
                            if peer != coordinator {
                                n.clock.update(ts);
                            }
                            n.data.insert(key.to_string(), version.clone());
                        }
                    }
                    Ok(WriteReceipt {
                        acked_replicas: 1,
                        latency_units: 1,
                        lamport_ts: ts,
                    })
                }
            }
        }

        /// Đọc giá trị tại nút điều phối `coordinator`.
        pub fn read(&self, coordinator: u64, key: &str) -> Result<ReadOutcome, CapError> {
            let reachable = self.reachable_from(coordinator)?;
            let required = quorum(self.nodes.len());

            if self.mode == ConsistencyMode::CpLinearizable && reachable.len() < required {
                return Err(CapError::PartitionUnavailable {
                    reachable: reachable.len(),
                    required,
                });
            }

            if self.mode == ConsistencyMode::CpLinearizable {
                let latest = reachable
                    .iter()
                    .filter_map(|id| self.nodes[id].data.get(key))
                    .max_by_key(|v| (v.lamport_ts, v.writer_id))
                    .cloned();
                Ok(ReadOutcome::Single(latest))
            } else {
                Ok(ReadOutcome::Single(
                    self.nodes[&coordinator].data.get(key).cloned(),
                ))
            }
        }

        /// Thu thập các phiên bản không có thứ tự nhân–quả (đồng thời) trên toàn cụm cho `key`.
        pub fn detect_concurrent_siblings(&self, key: &str) -> Vec<VersionedValue> {
            let all: Vec<VersionedValue> = self
                .nodes
                .values()
                .filter_map(|n| n.data.get(key).cloned())
                .collect();
            let mut maximal = Vec::new();
            for cand in &all {
                let dominated = all
                    .iter()
                    .any(|other| cand.vclock.compare(&other.vclock) == CausalOrder::Before);
                if !dominated && !maximal.iter().any(|m: &VersionedValue| m == cand) {
                    maximal.push(cand.clone());
                }
            }
            maximal
        }

        /// Hợp nhất sau khi nối mạng theo chiến lược Last-Write-Wins (LWW) dựa trên `(lamport_ts, writer_id)`.
        pub fn reconcile_lww(&mut self, key: &str) -> ReadOutcome {
            let siblings = self.detect_concurrent_siblings(key);
            if siblings.is_empty() {
                return ReadOutcome::Single(None);
            }
            let mut merged_vc = VectorClock::new();
            for s in &siblings {
                merged_vc.merge(&s.vclock);
            }
            let mut winner = siblings
                .iter()
                .max_by_key(|v| (v.lamport_ts, v.writer_id))
                .cloned()
                .expect("siblings đã kiểm tra không rỗng");
            winner.vclock = merged_vc;

            for node in self.nodes.values_mut() {
                node.clock.update(winner.lamport_ts);
                node.data.insert(key.to_string(), winner.clone());
            }

            if siblings.len() > 1 {
                ReadOutcome::ConcurrentConflicts(siblings)
            } else {
                ReadOutcome::Single(Some(winner))
            }
        }
    }
}

pub mod raft {
    use std::collections::{BTreeMap, BTreeSet, HashSet};
    use std::fmt::{self, Display};

    use crate::quorum;

    /// Chu kỳ gửi nhịp tim mặc định của Leader (tính theo nhịp tick logic).
    pub const DEFAULT_HEARTBEAT_INTERVAL: u64 = 2;
    /// Ngưỡng cơ bản cho thời gian chờ bầu cử (tính theo nhịp tick logic).
    pub const BASE_ELECTION_TIMEOUT: u64 = 6;

    /// Ba vai trò khả dĩ của một nút trong cụm đồng thuận Raft.
    #[derive(Debug, PartialEq, Eq, Clone, Copy)]
    pub enum RaftRole {
        Follower,
        Candidate,
        Leader,
    }

    /// Một bản ghi nhật ký giao dịch trong sổ cái Raft (chỉ số logic bắt đầu từ 1).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LogEntry {
        pub term: u64,
        pub index: u64,
        pub command: String,
    }

    /// Phần trạng thái bền vững bắt buộc phải lưu xuống đĩa (`fsync`) trước khi trả lời RPC.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PersistentState {
        pub current_term: u64,
        pub voted_for: Option<u64>,
        pub log: Vec<LogEntry>,
    }

    /// Lỗi phát sinh từ máy trạng thái đồng thuận Raft.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RaftError {
        InvalidClusterSize,
        EmptyCommand,
        NotLeader { leader_hint: Option<u64> },
        ReadQuorumNotVerified { acks: usize, required: usize },
        LeaderTermNotYetCommitted,
        UnknownNode(u64),
    }

    impl Display for RaftError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidClusterSize => {
                    write!(f, "Cụm Raft phải chứa ít nhất 1 nút và ID không trùng")
                }
                Self::EmptyCommand => write!(f, "Lệnh gửi vào nhật ký Raft không được rỗng"),
                Self::NotLeader { leader_hint } => {
                    write!(f, "Nút không phải Leader (gợi ý Leader: {:?})", leader_hint)
                }
                Self::ReadQuorumNotVerified { acks, required } => write!(
                    f,
                    "Không xác minh được đa số ReadIndex ({acks}/{required}): từ chối đọc để tránh stale read"
                ),
                Self::LeaderTermNotYetCommitted => {
                    write!(f, "Leader mới chưa cam kết bản ghi thuộc nhiệm kỳ hiện tại")
                }
                Self::UnknownNode(id) => write!(f, "Không tìm thấy nút Raft #{id}"),
            }
        }
    }

    impl std::error::Error for RaftError {}

    /// Máy trạng thái Khóa–Giá trị tất định tiêu thụ các bản ghi đã cam kết theo đúng thứ tự.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct KvStateMachine {
        kv: BTreeMap<String, String>,
        applied_log: Vec<(u64, String)>,
    }

    impl KvStateMachine {
        /// Áp dụng một bản ghi ở `index` vào máy trạng thái.
        pub fn apply(&mut self, index: u64, command: &str) {
            self.applied_log.push((index, command.to_string()));
            let parts: Vec<&str> = command.split_whitespace().collect();
            match parts.as_slice() {
                ["SET", key, val] => {
                    self.kv.insert((*key).to_string(), (*val).to_string());
                }
                ["DEL", key] => {
                    self.kv.remove(*key);
                }
                _ => {}
            }
        }

        /// Truy vấn giá trị hiện tại theo khóa.
        pub fn get(&self, key: &str) -> Option<&str> {
            self.kv.get(key).map(String::as_str)
        }

        /// Toàn bộ ánh xạ khóa–giá trị hiện hành.
        pub fn entries(&self) -> &BTreeMap<String, String> {
            &self.kv
        }

        /// Lịch sử toàn bộ lệnh đã áp dụng theo thứ tự chỉ số.
        pub fn applied_history(&self) -> &[(u64, String)] {
            &self.applied_log
        }
    }

    /// Yêu cầu xin phiếu bầu `RequestVote` (Hình 2, bài báo Raft).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RequestVoteReq {
        pub term: u64,
        pub candidate_id: u64,
        pub last_log_index: u64,
        pub last_log_term: u64,
    }

    /// Phản hồi phiếu bầu `RequestVote`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RequestVoteResp {
        pub term: u64,
        pub voter_id: u64,
        pub vote_granted: bool,
    }

    /// Yêu cầu sao chép nhật ký hoặc nhịp tim `AppendEntries`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AppendEntriesReq {
        pub term: u64,
        pub leader_id: u64,
        pub prev_log_index: u64,
        pub prev_log_term: u64,
        pub entries: Vec<LogEntry>,
        pub leader_commit: u64,
        pub read_seq: u64,
    }

    /// Phản hồi `AppendEntries` kèm thông tin quay lui nhanh (`conflict_term`, `conflict_index`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AppendEntriesResp {
        pub term: u64,
        pub follower_id: u64,
        pub success: bool,
        pub match_index: u64,
        pub conflict_term: Option<u64>,
        pub conflict_index: u64,
        pub read_seq: u64,
    }

    /// Thông điệp mạng bọc các RPC của Raft truyền giữa các nút.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RaftMessage {
        RequestVote {
            from: u64,
            to: u64,
            req: RequestVoteReq,
        },
        RequestVoteReply {
            from: u64,
            to: u64,
            resp: RequestVoteResp,
        },
        AppendEntries {
            from: u64,
            to: u64,
            req: AppendEntriesReq,
        },
        AppendEntriesReply {
            from: u64,
            to: u64,
            resp: AppendEntriesResp,
        },
    }

    impl RaftMessage {
        /// Địa chỉ nút gửi.
        pub fn from_node(&self) -> u64 {
            match self {
                Self::RequestVote { from, .. }
                | Self::RequestVoteReply { from, .. }
                | Self::AppendEntries { from, .. }
                | Self::AppendEntriesReply { from, .. } => *from,
            }
        }

        /// Địa chỉ nút nhận.
        pub fn to_node(&self) -> u64 {
            match self {
                Self::RequestVote { to, .. }
                | Self::RequestVoteReply { to, .. }
                | Self::AppendEntries { to, .. }
                | Self::AppendEntriesReply { to, .. } => *to,
            }
        }
    }

    fn deterministic_timeout(node_id: u64, term: u64) -> u64 {
        let mut x =
            node_id.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ term.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
        BASE_ELECTION_TIMEOUT + (x % 7)
    }

    /// Thực thể một nút trong cụm đồng thuận Raft.
    pub struct RaftNode {
        pub node_id: u64,
        pub peer_ids: Vec<u64>,
        pub total_nodes: usize,
        pub current_term: u64,
        pub voted_for: Option<u64>,
        pub role: RaftRole,
        pub log: Vec<LogEntry>,
        pub commit_index: u64,
        pub last_applied: u64,
        pub leader_id: Option<u64>,
        /// Tập ID các nút đã bỏ phiếu thuận ở nhiệm kỳ hiện tại (chống đếm trùng gói tin lặp).
        pub votes_received: HashSet<u64>,
        /// Chỉ số bản ghi tiếp theo Leader sẽ gửi cho từng Follower.
        pub next_index: BTreeMap<u64, u64>,
        /// Chỉ số bản ghi cao nhất đã biết là khớp trên từng Follower.
        pub match_index: BTreeMap<u64, u64>,
        pub state_machine: KvStateMachine,
        election_elapsed: u64,
        election_timeout: u64,
        heartbeat_elapsed: u64,
        heartbeat_interval: u64,
        read_seq: u64,
        read_acks: HashSet<u64>,
        committed_in_current_term: bool,
    }

    impl RaftNode {
        /// Khởi tạo nút độc lập (phục vụ kiểm thử đơn lẻ và khả năng tương thích API).
        pub fn new(node_id: u64) -> Self {
            Self {
                node_id,
                peer_ids: Vec::new(),
                total_nodes: 1,
                current_term: 0,
                voted_for: None,
                role: RaftRole::Follower,
                log: Vec::new(),
                commit_index: 0,
                last_applied: 0,
                leader_id: None,
                votes_received: HashSet::new(),
                next_index: BTreeMap::new(),
                match_index: BTreeMap::new(),
                state_machine: KvStateMachine::default(),
                election_elapsed: 0,
                election_timeout: deterministic_timeout(node_id, 0),
                heartbeat_elapsed: 0,
                heartbeat_interval: DEFAULT_HEARTBEAT_INTERVAL,
                read_seq: 0,
                read_acks: HashSet::new(),
                committed_in_current_term: false,
            }
        }

        /// Khởi tạo nút nhận biết cấu hình cụm `all_node_ids`.
        pub fn with_cluster(node_id: u64, all_node_ids: &[u64]) -> Result<Self, RaftError> {
            let unique: BTreeSet<u64> = all_node_ids.iter().copied().collect();
            if unique.is_empty() || unique.len() != all_node_ids.len() || !unique.contains(&node_id)
            {
                return Err(RaftError::InvalidClusterSize);
            }
            let mut node = Self::new(node_id);
            node.peer_ids = all_node_ids
                .iter()
                .copied()
                .filter(|&id| id != node_id)
                .collect();
            node.total_nodes = all_node_ids.len();
            Ok(node)
        }

        /// Phục hồi nút từ trạng thái bền vững sau khi sập nguồn (xóa sạch trạng thái khả biến).
        pub fn restore(
            node_id: u64,
            all_node_ids: &[u64],
            persisted: PersistentState,
        ) -> Result<Self, RaftError> {
            let mut node = Self::with_cluster(node_id, all_node_ids)?;
            node.current_term = persisted.current_term;
            node.voted_for = persisted.voted_for;
            node.log = persisted.log;
            node.election_timeout = deterministic_timeout(node_id, node.current_term);
            Ok(node)
        }

        /// Trích xuất phần trạng thái bắt buộc phải ghi bền vững xuống đĩa.
        pub fn persistent_state(&self) -> PersistentState {
            PersistentState {
                current_term: self.current_term,
                voted_for: self.voted_for,
                log: self.log.clone(),
            }
        }

        /// Chỉ số bản ghi cuối cùng trong nhật ký (0 nếu nhật ký rỗng).
        pub fn last_log_index(&self) -> u64 {
            self.log.len() as u64
        }

        /// Nhiệm kỳ của bản ghi cuối cùng (0 nếu nhật ký rỗng).
        pub fn last_log_term(&self) -> u64 {
            self.log.last().map_or(0, |e| e.term)
        }

        /// Số phiếu bầu duy nhất ứng viên đã gom được trong nhiệm kỳ hiện tại.
        pub fn votes_count(&self) -> usize {
            self.votes_received.len()
        }

        /// Thời hạn chờ bầu cử tất định hiện tại (tính theo nhịp tick).
        pub fn election_timeout(&self) -> u64 {
            self.election_timeout
        }

        /// Term của bản ghi tại `index` (`index == 0` quy ước là cột mốc gốc có `term == 0`).
        pub fn term_at(&self, index: u64) -> Option<u64> {
            if index == 0 {
                Some(0)
            } else {
                self.log.get(index as usize - 1).map(|e| e.term)
            }
        }

        fn become_follower(&mut self, new_term: u64) {
            if new_term > self.current_term {
                self.current_term = new_term;
                self.voted_for = None;
                self.votes_received.clear();
            }
            self.role = RaftRole::Follower;
            self.heartbeat_elapsed = 0;
            self.read_acks.clear();
            self.committed_in_current_term = false;
        }

        fn become_leader(&mut self) -> Vec<RaftMessage> {
            self.role = RaftRole::Leader;
            self.leader_id = Some(self.node_id);
            self.heartbeat_elapsed = 0;
            self.read_acks.clear();
            self.committed_in_current_term = false;

            // Raft §8: Leader mới đẩy một bản ghi NOOP thuộc nhiệm kỳ hiện tại để sớm
            // đạt chuẩn xác nhận gián tiếp các bản ghi cũ và mở khóa ReadIndex.
            let noop_index = self.last_log_index() + 1;
            self.log.push(LogEntry {
                term: self.current_term,
                index: noop_index,
                command: "NOOP".to_string(),
            });

            self.next_index.clear();
            self.match_index.clear();
            for &peer in &self.peer_ids {
                self.next_index.insert(peer, noop_index + 1);
                self.match_index.insert(peer, 0);
            }

            // Nếu cụm 1 nút, cam kết ngay lập tức
            self.advance_commit_index(self.total_nodes);
            self.apply_committed();
            self.broadcast_append_entries()
        }

        /// Tạo gói tin `AppendEntries` chuẩn cho một Follower cụ thể.
        pub fn build_append_entries_for(&self, peer_id: u64) -> AppendEntriesReq {
            let next_idx = self
                .next_index
                .get(&peer_id)
                .copied()
                .unwrap_or_else(|| self.last_log_index() + 1)
                .max(1);
            let prev_log_index = next_idx - 1;
            let prev_log_term = self.term_at(prev_log_index).unwrap_or(0);
            let start = (next_idx as usize).saturating_sub(1);
            let entries = if start < self.log.len() {
                self.log[start..].to_vec()
            } else {
                Vec::new()
            };
            AppendEntriesReq {
                term: self.current_term,
                leader_id: self.node_id,
                prev_log_index,
                prev_log_term,
                entries,
                leader_commit: self.commit_index,
                read_seq: self.read_seq,
            }
        }

        /// Phát tán `AppendEntries` tới mọi peer trong cụm.
        pub fn broadcast_append_entries(&self) -> Vec<RaftMessage> {
            self.peer_ids
                .iter()
                .map(|&peer| RaftMessage::AppendEntries {
                    from: self.node_id,
                    to: peer,
                    req: self.build_append_entries_for(peer),
                })
                .collect()
        }

        /// Bắt đầu một vòng tranh cử mới và trả về danh sách `RequestVote` cần gửi.
        pub fn start_election(&mut self) -> Vec<RaftMessage> {
            self.role = RaftRole::Candidate;
            self.current_term += 1;
            self.voted_for = Some(self.node_id);
            self.leader_id = None;
            self.votes_received.clear();
            self.votes_received.insert(self.node_id);
            self.election_elapsed = 0;
            self.election_timeout = deterministic_timeout(self.node_id, self.current_term);

            if self.votes_received.len() >= quorum(self.total_nodes) {
                return self.become_leader();
            }

            let req = RequestVoteReq {
                term: self.current_term,
                candidate_id: self.node_id,
                last_log_index: self.last_log_index(),
                last_log_term: self.last_log_term(),
            };
            self.peer_ids
                .iter()
                .map(|&peer| RaftMessage::RequestVote {
                    from: self.node_id,
                    to: peer,
                    req: req.clone(),
                })
                .collect()
        }

        /// Tiến đồng hồ logic của nút thêm 1 nhịp tick.
        pub fn step_tick(&mut self) -> Vec<RaftMessage> {
            match self.role {
                RaftRole::Leader => {
                    self.heartbeat_elapsed += 1;
                    if self.heartbeat_elapsed >= self.heartbeat_interval {
                        self.heartbeat_elapsed = 0;
                        return self.broadcast_append_entries();
                    }
                    Vec::new()
                }
                RaftRole::Follower | RaftRole::Candidate => {
                    self.election_elapsed += 1;
                    if self.election_elapsed >= self.election_timeout {
                        return self.start_election();
                    }
                    Vec::new()
                }
            }
        }

        /// Kích hoạt khi hết thời gian chờ bầu cử trên mô hình gọi trực tiếp.
        pub fn handle_election_timeout(&mut self, total_cluster_nodes: usize) {
            self.total_nodes = total_cluster_nodes.max(1);
            let _ = self.start_election();
        }

        /// Ứng viên ghi nhận phiếu bầu từ nút `voter_id`; đủ quá bán thì đắc cử.
        pub fn receive_vote(&mut self, voter_id: u64, granted: bool, total_cluster_nodes: usize) {
            self.total_nodes = total_cluster_nodes.max(1);
            if self.role != RaftRole::Candidate || !granted {
                return;
            }
            self.votes_received.insert(voter_id);
            if self.votes_received.len() >= quorum(self.total_nodes) {
                let _ = self.become_leader();
            }
        }

        /// Xử lý thông điệp `RequestVote` theo đúng quy tắc Hình 2 & Hạn chế bầu cử §5.4.1.
        pub fn step_request_vote(&mut self, req: RequestVoteReq) -> RequestVoteResp {
            if req.term < self.current_term {
                return RequestVoteResp {
                    term: self.current_term,
                    voter_id: self.node_id,
                    vote_granted: false,
                };
            }

            if req.term > self.current_term {
                self.become_follower(req.term);
            }

            // Hạn chế bầu cử (§5.4.1): ứng viên phải có nhật ký mới ít nhất bằng của cử tri.
            let candidate_up_to_date = (req.last_log_term, req.last_log_index)
                >= (self.last_log_term(), self.last_log_index());
            let can_vote = self.voted_for.is_none() || self.voted_for == Some(req.candidate_id);

            let granted = if candidate_up_to_date && can_vote {
                self.voted_for = Some(req.candidate_id);
                self.election_elapsed = 0;
                true
            } else {
                false
            };

            RequestVoteResp {
                term: self.current_term,
                voter_id: self.node_id,
                vote_granted: granted,
            }
        }

        /// Xử lý phản hồi `RequestVoteReply` tại nút ứng viên.
        pub fn step_request_vote_response(&mut self, resp: RequestVoteResp) -> Vec<RaftMessage> {
            if resp.term > self.current_term {
                self.become_follower(resp.term);
                return Vec::new();
            }
            if self.role == RaftRole::Candidate
                && resp.term == self.current_term
                && resp.vote_granted
            {
                self.votes_received.insert(resp.voter_id);
                if self.votes_received.len() >= quorum(self.total_nodes) {
                    return self.become_leader();
                }
            }
            Vec::new()
        }

        /// Bao bọc gọn gàng `step_request_vote` cho kịch bản kiểm thử gọi trực tiếp.
        pub fn handle_request_vote(
            &mut self,
            candidate_id: u64,
            candidate_term: u64,
            candidate_last_log_index: u64,
            candidate_last_log_term: u64,
        ) -> bool {
            self.step_request_vote(RequestVoteReq {
                term: candidate_term,
                candidate_id,
                last_log_index: candidate_last_log_index,
                last_log_term: candidate_last_log_term,
            })
            .vote_granted
        }

        /// Tiếp nhận lệnh ghi từ Client (chỉ Leader mới có quyền tiếp nhận).
        pub fn append_client_command(&mut self, command: &str) -> Result<u64, RaftError> {
            if self.role != RaftRole::Leader {
                return Err(RaftError::NotLeader {
                    leader_hint: self.leader_id,
                });
            }
            if command.trim().is_empty() {
                return Err(RaftError::EmptyCommand);
            }

            let new_index = self.last_log_index() + 1;
            let entry = LogEntry {
                term: self.current_term,
                index: new_index,
                command: command.to_string(),
            };
            self.log.push(entry);
            self.advance_commit_index(self.total_nodes);
            self.apply_committed();
            Ok(new_index)
        }

        /// Xử lý `AppendEntries` RPC tại Follower/Candidate kèm quay lui nhanh §5.3.
        pub fn step_append_entries(&mut self, req: AppendEntriesReq) -> AppendEntriesResp {
            if req.term < self.current_term {
                return AppendEntriesResp {
                    term: self.current_term,
                    follower_id: self.node_id,
                    success: false,
                    match_index: 0,
                    conflict_term: None,
                    conflict_index: 0,
                    read_seq: req.read_seq,
                };
            }

            if req.term > self.current_term || self.role != RaftRole::Follower {
                self.become_follower(req.term);
            }
            self.leader_id = Some(req.leader_id);
            self.election_elapsed = 0;

            // Kiểm tra điểm neo `prev_log_index`
            if req.prev_log_index > self.last_log_index() {
                return AppendEntriesResp {
                    term: self.current_term,
                    follower_id: self.node_id,
                    success: false,
                    match_index: 0,
                    conflict_term: None,
                    conflict_index: self.last_log_index() + 1,
                    read_seq: req.read_seq,
                };
            }

            if self.term_at(req.prev_log_index) != Some(req.prev_log_term) {
                let c_term = self.term_at(req.prev_log_index).unwrap_or(0);
                let mut first_idx = req.prev_log_index;
                while first_idx > 1 && self.term_at(first_idx - 1) == Some(c_term) {
                    first_idx -= 1;
                }
                return AppendEntriesResp {
                    term: self.current_term,
                    follower_id: self.node_id,
                    success: false,
                    match_index: 0,
                    conflict_term: Some(c_term),
                    conflict_index: first_idx,
                    read_seq: req.read_seq,
                };
            }

            // CHỈ cắt nhật ký khi có XUNG ĐỘT (cùng index, khác term); không cắt mù quáng
            // để tránh gói tin đến trễ làm mất bản ghi mới hơn hoặc đã cam kết.
            for entry in &req.entries {
                match self.term_at(entry.index) {
                    Some(t) if t == entry.term => continue,
                    Some(_) => {
                        self.log.truncate(entry.index as usize - 1);
                        self.log.push(entry.clone());
                    }
                    None => self.log.push(entry.clone()),
                }
            }

            let last_new_index = req.prev_log_index + req.entries.len() as u64;
            if req.leader_commit > self.commit_index {
                self.commit_index = req.leader_commit.min(last_new_index);
            }
            self.apply_committed();

            AppendEntriesResp {
                term: self.current_term,
                follower_id: self.node_id,
                success: true,
                match_index: last_new_index,
                conflict_term: None,
                conflict_index: 0,
                read_seq: req.read_seq,
            }
        }

        /// Leader xử lý phản hồi `AppendEntriesReply`, cập nhật `match_index`/`next_index` hoặc quay lui nhanh.
        pub fn step_append_entries_response(
            &mut self,
            resp: AppendEntriesResp,
        ) -> Option<AppendEntriesReq> {
            if resp.term > self.current_term {
                self.become_follower(resp.term);
                return None;
            }
            if self.role != RaftRole::Leader || resp.term != self.current_term {
                return None;
            }

            if resp.read_seq > 0 && resp.read_seq == self.read_seq {
                self.read_acks.insert(resp.follower_id);
            }

            if resp.success {
                self.record_replication(resp.follower_id, resp.match_index);
                let next = resp.match_index + 1;
                let entry = self.next_index.entry(resp.follower_id).or_insert(next);
                *entry = (*entry).max(next);
                self.advance_commit_index(self.total_nodes);
                self.apply_committed();
                None
            } else {
                let target_next = if let Some(ct) = resp.conflict_term {
                    if let Some(last_of_ct) =
                        self.log.iter().rfind(|e| e.term == ct).map(|e| e.index)
                    {
                        last_of_ct + 1
                    } else {
                        resp.conflict_index.max(1)
                    }
                } else {
                    resp.conflict_index.max(1)
                };
                self.next_index.insert(resp.follower_id, target_next);
                Some(self.build_append_entries_for(resp.follower_id))
            }
        }

        /// Bao bọc gọn gàng `step_append_entries` cho kịch bản gọi trực tiếp.
        pub fn handle_append_entries(
            &mut self,
            leader_term: u64,
            prev_log_index: u64,
            prev_log_term: u64,
            entries: &[LogEntry],
            leader_commit: u64,
        ) -> bool {
            self.step_append_entries(AppendEntriesReq {
                term: leader_term,
                leader_id: 0,
                prev_log_index,
                prev_log_term,
                entries: entries.to_vec(),
                leader_commit,
                read_seq: 0,
            })
            .success
        }

        /// Ghi nhận một Follower đã khớp nhật ký tới `match_index`.
        pub fn record_replication(&mut self, follower_id: u64, match_index: u64) {
            let current = self.match_index.entry(follower_id).or_insert(0);
            *current = (*current).max(match_index);
        }

        /// Nâng `commit_index` tới chỉ số `N` cao nhất đạt đa số và thuộc nhiệm kỳ hiện tại (§5.4.2 Hình 8).
        pub fn advance_commit_index(&mut self, total_nodes: usize) {
            if self.role != RaftRole::Leader {
                return;
            }
            for n in (self.commit_index + 1..=self.last_log_index()).rev() {
                if self.term_at(n) != Some(self.current_term) {
                    continue;
                }
                let replicas = 1 + self.match_index.values().filter(|&&m| m >= n).count();
                if replicas >= quorum(total_nodes) {
                    self.commit_index = n;
                    self.committed_in_current_term = true;
                    return;
                }
            }
        }

        /// Đẩy toàn bộ các bản ghi đã cam kết chưa áp dụng (`last_applied < commit_index`) vào máy trạng thái.
        pub fn apply_committed(&mut self) -> usize {
            let mut count = 0;
            while self.last_applied < self.commit_index {
                self.last_applied += 1;
                if let Some(entry) = self.log.get(self.last_applied as usize - 1) {
                    self.state_machine.apply(entry.index, &entry.command);
                    count += 1;
                }
            }
            count
        }

        /// Bắt đầu vòng xác nhận nhịp tim `ReadIndex` để bảo đảm đọc tuyến tính không trả dữ liệu cũ.
        pub fn start_read_barrier(&mut self) -> Result<Vec<RaftMessage>, RaftError> {
            if self.role != RaftRole::Leader {
                return Err(RaftError::NotLeader {
                    leader_hint: self.leader_id,
                });
            }
            if !self.committed_in_current_term {
                return Err(RaftError::LeaderTermNotYetCommitted);
            }
            self.read_seq += 1;
            self.read_acks.clear();
            self.read_acks.insert(self.node_id);
            Ok(self.broadcast_append_entries())
        }

        /// Thực hiện đọc khóa sau khi kiểm chứng đủ đa số `ReadIndex` ở nhiệm kỳ hiện tại.
        pub fn read_linearizable(&self, key: &str) -> Result<Option<String>, RaftError> {
            if self.role != RaftRole::Leader {
                return Err(RaftError::NotLeader {
                    leader_hint: self.leader_id,
                });
            }
            if !self.committed_in_current_term {
                return Err(RaftError::LeaderTermNotYetCommitted);
            }
            let required = quorum(self.total_nodes);
            if self.read_acks.len() < required {
                return Err(RaftError::ReadQuorumNotVerified {
                    acks: self.read_acks.len(),
                    required,
                });
            }
            Ok(self.state_machine.get(key).map(str::to_string))
        }
    }
}

pub mod cluster {
    use std::collections::{BTreeMap, BTreeSet, VecDeque};

    use crate::raft::{PersistentState, RaftError, RaftMessage, RaftNode, RaftRole};

    /// Bộ mô phỏng cụm Raft tất định hỗ trợ chia cắt mạng, lặp gói tin và sập/phục hồi nút.
    pub struct SimulatedCluster {
        nodes: BTreeMap<u64, RaftNode>,
        persisted: BTreeMap<u64, PersistentState>,
        in_flight: VecDeque<RaftMessage>,
        blocked_links: BTreeSet<(u64, u64)>,
        crashed_nodes: BTreeSet<u64>,
        duplicate_next: bool,
        dropped_messages: u64,
    }

    impl SimulatedCluster {
        /// Khởi tạo cụm mô phỏng với danh sách ID các nút.
        pub fn new(node_ids: &[u64]) -> Result<Self, RaftError> {
            let mut nodes = BTreeMap::new();
            let mut persisted = BTreeMap::new();
            for &id in node_ids {
                let node = RaftNode::with_cluster(id, node_ids)?;
                persisted.insert(id, node.persistent_state());
                nodes.insert(id, node);
            }
            Ok(Self {
                nodes,
                persisted,
                in_flight: VecDeque::new(),
                blocked_links: BTreeSet::new(),
                crashed_nodes: BTreeSet::new(),
                duplicate_next: false,
                dropped_messages: 0,
            })
        }

        /// Cắt đứt liên lạc hai chiều giữa hai nhóm nút (mô phỏng sự cố đứt cáp).
        pub fn partition(&mut self, group_a: &[u64], group_b: &[u64]) {
            for &a in group_a {
                for &b in group_b {
                    if a != b {
                        self.blocked_links.insert((a, b));
                        self.blocked_links.insert((b, a));
                    }
                }
            }
        }

        /// Hàn gắn toàn bộ sự cố chia cắt mạng.
        pub fn heal_partition(&mut self) {
            self.blocked_links.clear();
        }

        /// Đánh dấu một nút bị sập nguồn (không xử lý tick/RPC cho tới khi khởi động lại).
        pub fn crash_node(&mut self, node_id: u64) -> Result<(), RaftError> {
            if !self.nodes.contains_key(&node_id) {
                return Err(RaftError::UnknownNode(node_id));
            }
            self.crashed_nodes.insert(node_id);
            Ok(())
        }

        /// Khởi động lại nút bị sập từ phần trạng thái bền vững trên đĩa.
        pub fn restart_node(&mut self, node_id: u64) -> Result<(), RaftError> {
            let state = self
                .persisted
                .get(&node_id)
                .cloned()
                .ok_or(RaftError::UnknownNode(node_id))?;
            let all_ids: Vec<u64> = self.nodes.keys().copied().collect();
            let restored = RaftNode::restore(node_id, &all_ids, state)?;
            self.nodes.insert(node_id, restored);
            self.crashed_nodes.remove(&node_id);
            Ok(())
        }

        /// Tiêm lỗi mạng: thông điệp kế tiếp sẽ được phát lặp 2 lần tới đích.
        pub fn duplicate_next_message(&mut self) {
            self.duplicate_next = true;
        }

        /// Số lượng gói tin bị rớt do chia cắt mạng hoặc nút đích đang sập.
        pub fn dropped_messages(&self) -> u64 {
            self.dropped_messages
        }

        /// Truy cập đọc tới một nút trong cụm.
        pub fn node(&self, id: u64) -> Option<&RaftNode> {
            self.nodes.get(&id)
        }

        /// Truy cập sửa tới một nút trong cụm.
        pub fn node_mut(&mut self, id: u64) -> Option<&mut RaftNode> {
            self.nodes.get_mut(&id)
        }

        /// Danh sách ID các nút đang đóng vai trò Leader (đã sắp xếp tăng dần).
        pub fn leader_ids(&self) -> Vec<u64> {
            self.nodes
                .values()
                .filter(|n| !self.crashed_nodes.contains(&n.node_id) && n.role == RaftRole::Leader)
                .map(|n| n.node_id)
                .collect()
        }

        /// Tìm Leader có nhiệm kỳ cao nhất trong cụm hiện tại.
        pub fn current_leader(&self) -> Option<u64> {
            self.nodes
                .values()
                .filter(|n| !self.crashed_nodes.contains(&n.node_id) && n.role == RaftRole::Leader)
                .max_by_key(|n| (n.current_term, n.node_id))
                .map(|n| n.node_id)
        }

        fn sync_persisted(&mut self, node_id: u64) {
            if let Some(node) = self.nodes.get(&node_id) {
                self.persisted.insert(node_id, node.persistent_state());
            }
        }

        /// Đưa toàn bộ hàng đợi thông điệp hiện có đi qua mạng tất định cho tới khi cạn.
        pub fn deliver_pending(&mut self) {
            let mut safety_budget = 10_000usize;
            while let Some(msg) = self.in_flight.pop_front() {
                safety_budget -= 1;
                assert!(
                    safety_budget > 0,
                    "Vòng lặp thông điệp vượt giới hạn an toàn"
                );

                let from = msg.from_node();
                let to = msg.to_node();
                if self.crashed_nodes.contains(&to) || self.blocked_links.contains(&(from, to)) {
                    self.dropped_messages += 1;
                    continue;
                }

                if self.duplicate_next {
                    self.duplicate_next = false;
                    self.in_flight.push_front(msg.clone());
                }

                let mut replies = Vec::new();
                if let Some(target) = self.nodes.get_mut(&to) {
                    match msg {
                        RaftMessage::RequestVote { req, .. } => {
                            let resp = target.step_request_vote(req);
                            replies.push(RaftMessage::RequestVoteReply {
                                from: to,
                                to: from,
                                resp,
                            });
                        }
                        RaftMessage::RequestVoteReply { resp, .. } => {
                            replies.extend(target.step_request_vote_response(resp));
                        }
                        RaftMessage::AppendEntries { req, .. } => {
                            let resp = target.step_append_entries(req);
                            replies.push(RaftMessage::AppendEntriesReply {
                                from: to,
                                to: from,
                                resp,
                            });
                        }
                        RaftMessage::AppendEntriesReply { resp, .. } => {
                            if let Some(retry) = target.step_append_entries_response(resp) {
                                replies.push(RaftMessage::AppendEntries {
                                    from: to,
                                    to: from,
                                    req: retry,
                                });
                            }
                        }
                    }
                }
                self.sync_persisted(to);
                for r in replies {
                    self.in_flight.push_back(r);
                }
            }
        }

        /// Tua cụm tiến thêm `steps` nhịp tick và chuyển phát toàn bộ thông điệp sinh ra.
        pub fn tick(&mut self, steps: u64) {
            let ids: Vec<u64> = self.nodes.keys().copied().collect();
            for _ in 0..steps {
                for &id in &ids {
                    if self.crashed_nodes.contains(&id) {
                        continue;
                    }
                    if let Some(node) = self.nodes.get_mut(&id) {
                        let out = node.step_tick();
                        self.in_flight.extend(out);
                    }
                    self.sync_persisted(id);
                }
                self.deliver_pending();
            }
        }

        /// Gửi lệnh ghi qua Leader hiện hành và kích hoạt đồng bộ tới phần cụm kết nối được.
        pub fn submit_command(&mut self, command: &str) -> Result<(u64, u64), RaftError> {
            let leader_id = self
                .current_leader()
                .ok_or(RaftError::NotLeader { leader_hint: None })?;
            let idx = {
                let leader = self
                    .nodes
                    .get_mut(&leader_id)
                    .ok_or(RaftError::UnknownNode(leader_id))?;
                let idx = leader.append_client_command(command)?;
                let msgs = leader.broadcast_append_entries();
                self.in_flight.extend(msgs);
                idx
            };
            self.sync_persisted(leader_id);
            self.deliver_pending();
            // Phát thêm một nhịp heartbeat để đẩy `leader_commit` mới nhất xuống Follower
            if let Some(leader) = self.nodes.get(&leader_id)
                && leader.role == RaftRole::Leader
            {
                let msgs = leader.broadcast_append_entries();
                self.in_flight.extend(msgs);
                self.deliver_pending();
            }
            Ok((leader_id, idx))
        }

        /// Đọc tuyến tính có hàng rào `ReadIndex` trực tiếp trên nút `node_id`.
        pub fn verify_linearizable_read(
            &mut self,
            node_id: u64,
            key: &str,
        ) -> Result<Option<String>, RaftError> {
            let msgs = {
                let node = self
                    .nodes
                    .get_mut(&node_id)
                    .ok_or(RaftError::UnknownNode(node_id))?;
                node.start_read_barrier()?
            };
            self.in_flight.extend(msgs);
            self.deliver_pending();
            let node = self
                .nodes
                .get(&node_id)
                .ok_or(RaftError::UnknownNode(node_id))?;
            node.read_linearizable(key)
        }

        /// Kiểm chứng năm bất biến an toàn cốt lõi của Raft trên toàn bộ các nút.
        pub fn check_invariants(&self) -> Result<(), String> {
            let mut leaders_by_term: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
            for node in self.nodes.values() {
                if node.role == RaftRole::Leader {
                    leaders_by_term
                        .entry(node.current_term)
                        .or_default()
                        .push(node.node_id);
                }
                if node.last_applied > node.commit_index {
                    return Err(format!(
                        "Node {}: last_applied ({}) > commit_index ({})",
                        node.node_id, node.last_applied, node.commit_index
                    ));
                }
                if node.commit_index > node.last_log_index() {
                    return Err(format!(
                        "Node {}: commit_index ({}) > log.len() ({})",
                        node.node_id,
                        node.commit_index,
                        node.last_log_index()
                    ));
                }
            }
            for (term, leaders) in leaders_by_term {
                if leaders.len() > 1 {
                    return Err(format!(
                        "Vi phạm Election Safety ở Term {term}: nhiều Leader {:?}",
                        leaders
                    ));
                }
            }

            // Log Matching & State Machine Safety
            let ids: Vec<u64> = self.nodes.keys().copied().collect();
            for i in 0..ids.len() {
                for j in (i + 1)..ids.len() {
                    let a = &self.nodes[&ids[i]];
                    let b = &self.nodes[&ids[j]];
                    let common_len = a.log.len().min(b.log.len());
                    let mut matched_prefix = true;
                    for idx in (0..common_len).rev() {
                        if a.log[idx].term == b.log[idx].term {
                            for k in 0..=idx {
                                if a.log[k] != b.log[k] {
                                    matched_prefix = false;
                                    break;
                                }
                            }
                            break;
                        }
                    }
                    if !matched_prefix {
                        return Err(format!(
                            "Vi phạm Log Matching giữa Node {} và Node {}",
                            a.node_id, b.node_id
                        ));
                    }

                    let applied = a.last_applied.min(b.last_applied) as usize;
                    for idx in 0..applied {
                        if a.state_machine.applied_history()[idx]
                            != b.state_machine.applied_history()[idx]
                        {
                            return Err(format!(
                                "Vi phạm State Machine Safety tại index {} giữa Node {} và Node {}",
                                idx + 1,
                                a.node_id,
                                b.node_id
                            ));
                        }
                    }
                }
            }

            // Leader Completeness: Leader ở nhiệm kỳ cao nhất phải chứa mọi bản ghi đã cam kết
            if let Some(leader_id) = self.current_leader() {
                let leader = &self.nodes[&leader_id];
                for node in self.nodes.values() {
                    let c = node.commit_index as usize;
                    if c > leader.log.len() {
                        return Err(format!(
                            "Vi phạm Leader Completeness: Node {} đã cam kết index {} vượt log Leader {}",
                            node.node_id, c, leader_id
                        ));
                    }
                    for idx in 0..c {
                        if node.log[idx] != leader.log[idx] {
                            return Err(format!(
                                "Vi phạm Leader Completeness tại index {} giữa Node {} và Leader {}",
                                idx + 1,
                                node.node_id,
                                leader_id
                            ));
                        }
                    }
                }
            }
            Ok(())
        }
    }
}

/// Chạy kịch bản minh họa đầu–cuối cho CAP/PACELC và Raft 5 nút với sự cố chia cắt mạng.
pub fn run_demo() -> Result<(), String> {
    use cap::{CapCluster, ConsistencyMode, ReadOutcome};
    use cluster::SimulatedCluster;

    println!("=========================================================================");
    println!("  CHƯƠNG 53: ĐỊNH LÝ CAP, PACELC & ĐỒNG THUẬN RAFT THUẦN STD (RUST 2024) ");
    println!("=========================================================================");

    // Phần A: Đối chiếu CAP (CP vs AP) dưới chia cắt mạng {1,2} | {3,4,5}
    let ids = [1, 2, 3, 4, 5];
    let mut cp =
        CapCluster::new(&ids, ConsistencyMode::CpLinearizable).map_err(|e| e.to_string())?;
    cp.write(1, "so_du_alice", "1000")
        .map_err(|e| e.to_string())?;
    cp.partition(&[1, 2], &[3, 4, 5]);
    let minority_cp = cp.write(1, "so_du_alice", "500");
    let majority_cp = cp
        .write(3, "so_du_alice", "1500")
        .map_err(|e| e.to_string())?;
    println!(
        "[CAP-CP] Nhánh thiểu số ghi bị chặn: {:?} | Nhánh đa số ACK {} nút (latency={}u)",
        minority_cp.is_err(),
        majority_cp.acked_replicas,
        majority_cp.latency_units
    );

    let mut ap = CapCluster::new(&ids, ConsistencyMode::ApEventual).map_err(|e| e.to_string())?;
    ap.partition(&[1, 2], &[3, 4, 5]);
    let w_min = ap
        .write(1, "gio_hang", "sach_rust")
        .map_err(|e| e.to_string())?;
    let w_maj = ap
        .write(3, "gio_hang", "ban_phim")
        .map_err(|e| e.to_string())?;
    ap.heal();
    let merged = ap.reconcile_lww("gio_hang");
    println!(
        "[CAP-AP] Cả hai nhánh đều ghi (latency={}u/{}u); nối mạng phát hiện xung đột: {}",
        w_min.latency_units,
        w_maj.latency_units,
        matches!(merged, ReadOutcome::ConcurrentConflicts(_))
    );

    // Phần B: Cụm Raft 5 nút vượt qua chia cắt mạng và ReadIndex chống stale read
    let mut raft = SimulatedCluster::new(&ids).map_err(|e| e.to_string())?;
    raft.tick(20);
    let leader_1 = raft.current_leader().ok_or("Chưa bầu được Leader")?;
    let (_, idx1) = raft
        .submit_command("SET alice 1000")
        .map_err(|e| e.to_string())?;
    println!("[RAFT] Leader đầu tiên: Node {leader_1}, cam kết SET alice=1000 tại index #{idx1}");

    // Chia cắt chính Leader cũ sang nhóm thiểu số cùng 1 nút khác
    let minority_pair: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|&id| id != leader_1)
        .take(1)
        .chain(std::iter::once(leader_1))
        .collect();
    let majority_trio: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|id| !minority_pair.contains(id))
        .collect();
    raft.partition(&minority_pair, &majority_trio);

    // Leader cũ bị cô lập phải bị ReadIndex chặn đọc stale!
    let stale_attempt = raft.verify_linearizable_read(leader_1, "alice");
    println!(
        "[RAFT] Leader cũ Node {leader_1} ở phe thiểu số ReadIndex bị chặn: {}",
        stale_attempt.is_err()
    );

    // Phe đa số bầu Leader mới ở nhiệm kỳ cao hơn và ghi giá trị mới
    raft.tick(25);
    let leader_2 = raft
        .current_leader()
        .filter(|&id| majority_trio.contains(&id))
        .ok_or("Phe đa số phải bầu được Leader mới")?;
    let (_, idx2) = raft
        .submit_command("SET alice 2500")
        .map_err(|e| e.to_string())?;
    let fresh = raft
        .verify_linearizable_read(leader_2, "alice")
        .map_err(|e| e.to_string())?;
    println!(
        "[RAFT] Phe đa số bầu Leader Node {leader_2}, cam kết tại index #{idx2}, đọc ReadIndex = {:?}",
        fresh
    );

    // Hàn gắn mạng: tất cả 5 nút đồng bộ hoàn toàn về cùng trạng thái
    raft.heal_partition();
    raft.tick(10);
    raft.check_invariants()?;
    for id in ids {
        let val = raft
            .node(id)
            .and_then(|n| n.state_machine.get("alice"))
            .ok_or("Thiếu khóa alice sau hội tụ")?;
        if val != "2500" {
            return Err(format!("Node {id} chưa hội tụ về 2500 (đang là {val})"));
        }
    }
    println!(
        "[RAFT] Toàn cụm 5 nút đã hội tụ cùng máy trạng thái (alice = 2500). 0 vi phạm bất biến!"
    );
    Ok(())
}

fn main() {
    if let Err(err) = run_demo() {
        eprintln!("Lỗi thực thi mô phỏng Chương 53: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::cap::{CapCluster, CapError, ConsistencyMode, ReadOutcome};
    use super::clock::{CausalOrder, LamportClock, VectorClock};
    use super::cluster::SimulatedCluster;
    use super::raft::{AppendEntriesReq, LogEntry, RaftError, RaftNode, RaftRole, RequestVoteReq};
    use super::{max_crash_faults, quorum, run_demo};

    fn entry(term: u64, index: u64) -> LogEntry {
        LogEntry {
            term,
            index,
            command: format!("SET k{index} v{index}"),
        }
    }

    fn leader_with_log(terms: &[u64], current_term: u64) -> RaftNode {
        let mut node = RaftNode::with_cluster(1, &[1, 2, 3]).unwrap();
        node.log = terms
            .iter()
            .enumerate()
            .map(|(i, &t)| entry(t, i as u64 + 1))
            .collect();
        node.current_term = current_term;
        node.role = RaftRole::Leader;
        node
    }

    #[test]
    fn lamport_and_vector_clock_detect_causality_and_concurrency() {
        let mut lc_a = LamportClock::new();
        let mut lc_b = LamportClock::new();
        let t1 = lc_a.tick();
        let t2 = lc_b.update(t1);
        assert!(t1 < t2);

        let mut vc1 = VectorClock::new();
        vc1.increment(1);
        let mut vc2 = vc1.clone();
        vc2.increment(2);
        assert_eq!(vc1.compare(&vc2), CausalOrder::Before);
        assert_eq!(vc2.compare(&vc1), CausalOrder::After);
        assert_eq!(vc1.compare(&vc1), CausalOrder::Equal);

        let mut vc_fork = vc1.clone();
        vc_fork.increment(3);
        assert_eq!(vc2.compare(&vc_fork), CausalOrder::Concurrent);
    }

    #[test]
    fn quorum_and_even_cluster_fault_tolerance_bounds() {
        assert_eq!(quorum(1), 1);
        assert_eq!(quorum(3), 2);
        assert_eq!(quorum(4), 3);
        assert_eq!(quorum(5), 3);
        assert_eq!(quorum(7), 4);

        // Cụm 4 nút không chịu thêm được lỗi nào so với cụm 3 nút
        assert_eq!(max_crash_faults(3), 1);
        assert_eq!(max_crash_faults(4), 1);
        assert_eq!(max_crash_faults(5), 2);
        assert!(quorum(5) + quorum(5) > 5);
    }

    #[test]
    fn cap_cp_mode_rejects_minority_writes_and_preserves_consistency() {
        assert!(matches!(
            CapCluster::new(&[], ConsistencyMode::CpLinearizable),
            Err(CapError::EmptyCluster)
        ));
        let mut cap = CapCluster::new(&[1, 2, 3, 4, 5], ConsistencyMode::CpLinearizable).unwrap();
        let w0 = cap.write(1, "bal", "100").unwrap();
        assert_eq!(w0.acked_replicas, 5);

        cap.partition(&[1, 2], &[3, 4, 5]);
        assert!(matches!(
            cap.write(1, "bal", "999"),
            Err(CapError::PartitionUnavailable {
                reachable: 2,
                required: 3
            })
        ));
        assert!(matches!(
            cap.read(2, "bal"),
            Err(CapError::PartitionUnavailable { .. })
        ));
        cap.write(3, "bal", "200").unwrap();
        assert!(matches!(
            cap.read(4, "bal").unwrap(),
            ReadOutcome::Single(Some(v)) if v.value == "200"
        ));
    }

    #[test]
    fn cap_ap_mode_accepts_minority_writes_and_exposes_divergent_siblings() {
        let mut ap = CapCluster::new(&[1, 2, 3, 4, 5], ConsistencyMode::ApEventual).unwrap();
        ap.write(1, "cart", "base").unwrap();
        ap.partition(&[1, 2], &[3, 4, 5]);

        ap.write(1, "cart", "milk").unwrap();
        ap.write(3, "cart", "bread").unwrap();

        let siblings = ap.detect_concurrent_siblings("cart");
        assert_eq!(siblings.len(), 2);

        ap.heal();
        let reconciled = ap.reconcile_lww("cart");
        assert!(matches!(reconciled, ReadOutcome::ConcurrentConflicts(s) if s.len() == 2));
        // Sau hòa giải chỉ còn 1 phiên bản thống nhất trên mọi nút
        assert_eq!(ap.detect_concurrent_siblings("cart").len(), 1);
    }

    #[test]
    fn pacelc_tradeoff_shows_lower_latency_in_ap_when_unpartitioned() {
        let mut cp = CapCluster::new(&[1, 2, 3], ConsistencyMode::CpLinearizable).unwrap();
        let mut ap = CapCluster::new(&[1, 2, 3], ConsistencyMode::ApEventual).unwrap();
        assert_eq!(cp.mode(), ConsistencyMode::CpLinearizable);
        assert_eq!(ap.mode(), ConsistencyMode::ApEventual);

        let r_cp = cp.write(1, "k", "v").unwrap();
        let r_ap = ap.write(1, "k", "v").unwrap();
        assert!(r_ap.latency_units < r_cp.latency_units);
        assert_eq!(r_cp.acked_replicas, 3);
        assert_eq!(r_ap.acked_replicas, 1);
    }

    #[test]
    fn single_node_cluster_elects_self_immediately() {
        let mut node = RaftNode::new(1);
        node.handle_election_timeout(1);
        assert_eq!(node.role, RaftRole::Leader);
        assert_eq!(node.current_term, 1);
        assert_eq!(node.commit_index, 1); // NOOP đã được tự cam kết
        let idx = node.append_client_command("SET solo ok").unwrap();
        assert_eq!(idx, 2);
        assert_eq!(node.state_machine.get("solo"), Some("ok"));
    }

    #[test]
    fn election_rejects_candidate_with_stale_log_term_or_shorter_log() {
        let mut voter = RaftNode::new(2);
        voter.log = vec![entry(1, 1), entry(2, 2)];
        voter.current_term = 2;

        // Term ứng viên cao hơn nhưng nhật ký thiếu bản ghi term 2
        assert!(!voter.handle_request_vote(3, 3, 1, 1));
        // Nhật ký dài hơn nhưng term cuối thấp hơn cũng bị từ chối
        assert!(!voter.handle_request_vote(3, 3, 5, 1));
        // Term cuối bằng nhau nhưng ngắn hơn cũng bị từ chối
        assert!(!voter.handle_request_vote(3, 3, 1, 2));
    }

    #[test]
    fn election_grants_vote_to_higher_last_log_term_even_if_shorter() {
        let mut voter = RaftNode::new(2);
        voter.log = vec![entry(1, 1), entry(1, 2), entry(1, 3)];
        assert!(voter.handle_request_vote(3, 4, 2, 2));
        // Không được bầu cho ứng viên thứ hai khác trong cùng term
        assert!(!voter.handle_request_vote(4, 4, 5, 2));
        // Nhưng idempotent nếu cùng ứng viên 3 hỏi lại
        assert!(voter.handle_request_vote(3, 4, 2, 2));
    }

    #[test]
    fn duplicate_vote_response_does_not_double_count_toward_quorum() {
        let mut candidate = RaftNode::with_cluster(1, &[1, 2, 3, 4, 5]).unwrap();
        let _ = candidate.start_election();
        assert_eq!(candidate.votes_count(), 1);

        // Nhận cùng phiếu của Node 2 hai lần do mạng lặp gói tin
        candidate.receive_vote(2, true, 5);
        candidate.receive_vote(2, true, 5);
        assert_eq!(candidate.votes_count(), 2);
        assert_eq!(candidate.role, RaftRole::Candidate);

        // Cần thêm phiếu thực sự từ Node 3 mới đạt 3/5
        candidate.receive_vote(3, true, 5);
        assert_eq!(candidate.role, RaftRole::Leader);
    }

    #[test]
    fn heartbeat_from_newer_term_clears_old_vote_and_demotes_candidate() {
        let mut node = RaftNode::new(2);
        assert!(node.handle_request_vote(1, 1, 0, 0));
        node.handle_election_timeout(3); // node thành Candidate ở term 2
        assert_eq!(node.role, RaftRole::Candidate);

        assert!(node.handle_append_entries(3, 0, 0, &[], 0));
        assert_eq!(node.role, RaftRole::Follower);
        assert_eq!(node.current_term, 3);
        assert!(node.handle_request_vote(3, 4, 0, 0));
    }

    #[test]
    fn stale_leader_with_lower_term_is_rejected() {
        let mut follower = RaftNode::new(2);
        follower.current_term = 5;
        assert!(!follower.handle_append_entries(4, 0, 0, &[entry(4, 1)], 0));
        assert!(follower.log.is_empty());
        assert_eq!(follower.current_term, 5);
    }

    #[test]
    fn commits_per_index_not_whole_log() {
        let mut leader = leader_with_log(&[1, 1, 1], 1);
        leader.record_replication(2, 1);
        leader.advance_commit_index(3);
        assert_eq!(leader.commit_index, 1);

        leader.record_replication(3, 3);
        leader.advance_commit_index(3);
        assert_eq!(leader.commit_index, 3);
    }

    #[test]
    fn figure_8_old_term_entry_not_committed_by_counting_replicas() {
        let mut leader = leader_with_log(&[1, 2], 4);
        leader.record_replication(2, 2);
        leader.advance_commit_index(3);
        assert_eq!(leader.commit_index, 0);

        leader.append_client_command("SET x 1").unwrap();
        leader.record_replication(2, 3);
        leader.advance_commit_index(3);
        assert_eq!(leader.commit_index, 3);
    }

    #[test]
    fn stale_append_entries_does_not_truncate_committed_entries() {
        let mut follower = RaftNode::new(2);
        let log = vec![entry(1, 1), entry(1, 2), entry(1, 3)];
        assert!(follower.handle_append_entries(1, 0, 0, &log, 3));
        assert_eq!(follower.commit_index, 3);

        // AppendEntries đến trễ chỉ mang bản ghi 1 và commit=1
        assert!(follower.handle_append_entries(1, 0, 0, &log[..1], 1));
        assert_eq!(follower.log.len(), 3);
        assert_eq!(follower.commit_index, 3);
    }

    #[test]
    fn conflicting_suffix_is_replaced_on_term_mismatch() {
        let mut follower = RaftNode::new(2);
        follower.log = vec![entry(1, 1), entry(2, 2), entry(2, 3)];
        follower.current_term = 2;
        let fresh = [entry(3, 2)];
        assert!(follower.handle_append_entries(3, 1, 1, &fresh, 0));
        assert_eq!(follower.log, vec![entry(1, 1), entry(3, 2)]);
    }

    #[test]
    fn fast_log_backtracking_jumps_over_entire_conflicting_term() {
        let mut leader = leader_with_log(&[1, 1, 5, 5], 5);
        leader.next_index.insert(2, 5);

        let mut follower = RaftNode::with_cluster(2, &[1, 2, 3]).unwrap();
        // Follower tụt hậu và mang 4 bản ghi rác ở term 2 (chỉ số 3..=6)
        follower.log = vec![
            entry(1, 1),
            entry(1, 2),
            entry(2, 3),
            entry(2, 4),
            entry(2, 5),
            entry(2, 6),
        ];
        follower.current_term = 2;

        // Lần 1: prev_log_index = 4 -> khớp index > không hợp lệ hoặc lệch term (term 2 != term 5)
        let req1 = leader.build_append_entries_for(2);
        let resp1 = follower.step_append_entries(req1);
        assert!(!resp1.success);
        assert_eq!(resp1.conflict_term, Some(2));
        assert_eq!(resp1.conflict_index, 3); // nhảy thẳng về đầu term 2!

        let req2 = leader.step_append_entries_response(resp1).unwrap();
        assert_eq!(req2.prev_log_index, 2); // nhảy thẳng từ 5 về 3 (chỉ 1 RTT!)
        let resp2 = follower.step_append_entries(req2);
        assert!(resp2.success);
        assert_eq!(follower.log, leader.log);
    }

    #[test]
    fn append_client_command_rejects_non_leader_and_empty_command() {
        let mut follower = RaftNode::with_cluster(2, &[1, 2, 3]).unwrap();
        assert!(matches!(
            follower.append_client_command("SET a 1"),
            Err(RaftError::NotLeader { .. })
        ));
        let mut leader = leader_with_log(&[], 1);
        assert_eq!(
            leader.append_client_command("   "),
            Err(RaftError::EmptyCommand)
        );
        assert!(matches!(
            leader.start_read_barrier(),
            Err(RaftError::LeaderTermNotYetCommitted)
        ));
    }

    #[test]
    fn cluster_elects_single_leader_and_replicates_kv_commands() {
        let mut sim = SimulatedCluster::new(&[1, 2, 3, 4, 5]).unwrap();
        sim.tick(20);
        assert_eq!(sim.leader_ids().len(), 1);
        sim.submit_command("SET balance 500").unwrap();
        sim.submit_command("SET owner Alice").unwrap();
        sim.submit_command("DEL owner").unwrap();
        sim.check_invariants().unwrap();

        for id in 1..=5 {
            let sm = &sim.node(id).unwrap().state_machine;
            assert_eq!(sm.get("balance"), Some("500"));
            assert_eq!(sm.get("owner"), None);
        }
    }

    #[test]
    fn split_brain_partition_blocks_minority_and_allows_majority_progress() {
        let mut sim = SimulatedCluster::new(&[1, 2, 3, 4, 5]).unwrap();
        sim.tick(20);
        let old_leader = sim.current_leader().unwrap();
        sim.submit_command("SET v 1").unwrap();

        let partner = (1..=5u64).find(|&x| x != old_leader).unwrap();
        let minority = [old_leader, partner];
        let majority: Vec<u64> = (1..=5u64).filter(|x| !minority.contains(x)).collect();
        sim.partition(&minority, &majority);

        // Phe đa số bầu Leader mới và ghi thành công
        sim.tick(25);
        let new_leader = sim.current_leader().unwrap();
        assert!(majority.contains(&new_leader));
        sim.submit_command("SET v 2").unwrap();
        assert_eq!(
            sim.verify_linearizable_read(new_leader, "v").unwrap(),
            Some("2".to_string())
        );

        // Phe thiểu số dù cố gửi lệnh vào Leader cũ cũng KHÔNG thể cam kết thêm
        let old_commit = sim.node(old_leader).unwrap().commit_index;
        let _ = sim
            .node_mut(old_leader)
            .unwrap()
            .append_client_command("SET v 999");
        let msgs = sim.node(old_leader).unwrap().broadcast_append_entries();
        for m in msgs {
            if let super::raft::RaftMessage::AppendEntries { to, req, .. } = m
                && minority.contains(&to)
            {
                let resp = sim.node_mut(to).unwrap().step_append_entries(req);
                let _ = sim
                    .node_mut(old_leader)
                    .unwrap()
                    .step_append_entries_response(resp);
            }
        }
        assert_eq!(sim.node(old_leader).unwrap().commit_index, old_commit);
    }

    #[test]
    fn deposed_partitioned_leader_cannot_serve_stale_linearizable_reads() {
        let mut sim = SimulatedCluster::new(&[1, 2, 3, 4, 5]).unwrap();
        sim.tick(20);
        let leader = sim.current_leader().unwrap();
        sim.submit_command("SET status active").unwrap();

        let minority = [leader];
        let majority: Vec<u64> = (1..=5u64).filter(|&x| x != leader).collect();
        sim.partition(&minority, &majority);

        let err = sim.verify_linearizable_read(leader, "status").unwrap_err();
        assert!(matches!(
            err,
            RaftError::ReadQuorumNotVerified {
                acks: 1,
                required: 3
            }
        ));
    }

    #[test]
    fn cluster_heals_divergent_minority_and_converges_state_machine() {
        let mut sim = SimulatedCluster::new(&[1, 2, 3, 4, 5]).unwrap();
        sim.tick(20);
        let old_leader = sim.current_leader().unwrap();
        sim.submit_command("SET account 100").unwrap();

        let minority = [old_leader];
        let majority: Vec<u64> = (1..=5u64).filter(|&x| x != old_leader).collect();
        sim.partition(&minority, &majority);

        // Chèn bản ghi chưa cam kết trên Leader cũ ở phe cô lập
        let _ = sim
            .node_mut(old_leader)
            .unwrap()
            .append_client_command("SET account -9999");

        // Phe đa số bầu Leader mới và cam kết giao dịch hợp lệ
        sim.tick(25);
        sim.submit_command("SET account 777").unwrap();

        // Nối lại mạng -> Leader cũ tự hạ vai trò, cắt bỏ bản ghi xung đột và đồng bộ sạch
        sim.heal_partition();
        sim.tick(10);
        sim.check_invariants().unwrap();
        for id in 1..=5 {
            assert_eq!(
                sim.node(id).unwrap().state_machine.get("account"),
                Some("777")
            );
        }
    }

    #[test]
    fn crash_and_restart_preserves_voted_for_and_replays_kv_state_machine() {
        let mut sim = SimulatedCluster::new(&[1, 2, 3]).unwrap();
        sim.tick(15);
        sim.submit_command("SET session valid").unwrap();
        let follower_id = (1..=3u64)
            .find(|&id| id != sim.current_leader().unwrap())
            .unwrap();
        let term_before = sim.node(follower_id).unwrap().current_term;
        let voted_before = sim.node(follower_id).unwrap().voted_for;

        sim.crash_node(follower_id).unwrap();
        sim.submit_command("SET extra done").unwrap();
        sim.restart_node(follower_id).unwrap();

        let restarted = sim.node(follower_id).unwrap();
        assert_eq!(restarted.current_term, term_before);
        assert_eq!(restarted.voted_for, voted_before);
        assert_eq!(restarted.commit_index, 0);

        // Khi có nhịp tim mới từ Leader, nút vừa sống lại áp dụng lại đầy đủ máy trạng thái
        sim.tick(5);
        sim.check_invariants().unwrap();
        assert_eq!(
            sim.node(follower_id).unwrap().state_machine.get("extra"),
            Some("done")
        );
    }

    #[test]
    fn invariants_hold_across_cascading_leader_failovers() {
        let mut sim = SimulatedCluster::new(&[1, 2, 3, 4, 5]).unwrap();
        sim.duplicate_next_message();
        sim.tick(20);
        sim.submit_command("SET step 1").unwrap();
        let l1 = sim.current_leader().unwrap();
        sim.crash_node(l1).unwrap();

        sim.tick(25);
        sim.submit_command("SET step 2").unwrap();
        let l2 = sim.current_leader().unwrap();
        assert_ne!(l1, l2);
        sim.crash_node(l2).unwrap();

        sim.tick(25);
        sim.submit_command("SET step 3").unwrap();
        assert!(sim.dropped_messages() > 0);

        sim.restart_node(l1).unwrap();
        sim.restart_node(l2).unwrap();
        sim.tick(10);
        sim.check_invariants().unwrap();

        for id in 1..=5 {
            assert_eq!(sim.node(id).unwrap().state_machine.get("step"), Some("3"));
        }
    }

    #[test]
    fn reject_stale_term_request_vote_and_empty_cluster_construction() {
        assert!(matches!(
            RaftNode::with_cluster(1, &[]),
            Err(RaftError::InvalidClusterSize)
        ));
        assert!(matches!(
            RaftNode::with_cluster(9, &[1, 2, 3]),
            Err(RaftError::InvalidClusterSize)
        ));

        let mut node = RaftNode::with_cluster(2, &[1, 2, 3]).unwrap();
        node.current_term = 5;
        let resp = node.step_request_vote(RequestVoteReq {
            term: 3,
            candidate_id: 1,
            last_log_index: 10,
            last_log_term: 3,
        });
        assert!(!resp.vote_granted);
        assert_eq!(resp.term, 5);

        let rej = node.step_append_entries(AppendEntriesReq {
            term: 3,
            leader_id: 1,
            prev_log_index: 0,
            prev_log_term: 0,
            entries: vec![],
            leader_commit: 0,
            read_seq: 0,
        });
        assert!(!rej.success);
        assert_eq!(rej.term, 5);
    }

    #[test]
    fn end_to_end_demo_executes_deterministically() {
        assert!(run_demo().is_ok());
    }

    #[cfg(all(test, unix))]
    #[test]
    fn unix_threaded_cluster_observer_maintains_raft_invariants() {
        use std::sync::{Arc, Mutex};

        let sim = Arc::new(Mutex::new(SimulatedCluster::new(&[1, 2, 3, 4, 5]).unwrap()));
        {
            let mut guard = sim.lock().unwrap();
            guard.tick(20);
        }

        std::thread::scope(|s| {
            let writer = Arc::clone(&sim);
            s.spawn(move || {
                for i in 1..=6u64 {
                    let mut guard = writer.lock().unwrap();
                    let _ = guard.submit_command(&format!("SET k{i} v{i}"));
                    guard.tick(2);
                }
            });
            let reader = Arc::clone(&sim);
            s.spawn(move || {
                for _ in 0..6 {
                    let guard = reader.lock().unwrap();
                    guard.check_invariants().unwrap();
                }
            });
        });

        let guard = sim.lock().unwrap();
        guard.check_invariants().unwrap();
        for id in 1..=5 {
            assert_eq!(guard.node(id).unwrap().state_machine.get("k6"), Some("v6"));
        }
    }
}
