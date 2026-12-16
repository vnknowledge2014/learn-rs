#![forbid(unsafe_code)]

//! Chương 06: Quy tắc Sở hữu (Ownership), Cơ chế Di chuyển (Move Semantics),
//! `Copy` vs `Clone`, Di chuyển từng phần (Partial Move), Thứ tự `Drop` RAII tất định,
//! và Máy mô phỏng Quyền truy cập (`R / W / O`) kiểu Aquascope.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::mpsc::{self, Sender};

// ============================================================================
// 1. CÁC HÀM NỀN TẢNG VỀ CHUYỂN GIAO QUYỀN SỞ HỮU (OWNERSHIP PRIMITIVES)
// ============================================================================

/// Tiếp nhận quyền sở hữu `String`, xử lý và tự động giải phóng (`Drop`) khi thoát hàm.
/// Trả về độ dài byte đã tiêu thụ để kiểm thử tất định mà không giữ tham chiếu lơ lửng.
pub fn consume_string(text: String) -> usize {
    let bytes = text.len();
    println!("-> [consume_string]: Đã tiếp nhận & sắp Drop '{text}' ({bytes} byte)");
    bytes
}

/// Tiếp nhận quyền sở hữu `String` khả biến, nối thêm hậu tố rồi trả lại quyền sở hữu cho nơi gọi.
pub fn append_suffix(mut text: String) -> String {
    text.push_str(" (Đã được kiểm định)");
    text
}

/// Minh họa mẫu "nhận vào rồi trả lại qua Tuple" trước khi học phép mượn `&T` ở Chương 07.
pub fn calculate_length(s: String) -> (String, usize) {
    let len = s.len();
    (s, len)
}

/// Tiếp nhận giá trị `i32` (`Copy`): bản sao trên Stack được truyền vào, biến gốc vẫn còn nguyên.
pub fn print_int(n: i32) -> i32 {
    println!("-> [print_int]: Giá trị Copy trên Stack = {n}");
    n
}

// ============================================================================
// 2. ĐƯỜNG ỐNG ZERO-COPY MOVE: COPY HEADER VS HEAP PAYLOAD & PARTIAL MOVE
// ============================================================================

/// Tiêu đề gói tin nằm gọn trên Stack và triển khai `Copy` (chỉ 16 byte, không sở hữu Heap).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyHeader {
    pub packet_id: u64,
    pub priority: u8,
    pub checksum: u32,
}

/// Tính mã kiểm tra FNV-1a 32-bit tất định cho lát byte dữ liệu.
pub fn checksum_bytes(data: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for &b in data {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Bộ đệm tải trọng sở hữu `String` và `Vec<u8>` trên Heap -> KHÔNG triển khai `Copy`, luôn `Move`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadBuffer {
    pub header: CopyHeader,
    pub channel: String,
    pub data: Vec<u8>,
}

impl PayloadBuffer {
    /// Khởi tạo bộ đệm hợp lệ trên Heap kèm mã kiểm tra toàn vẹn.
    pub fn new(
        packet_id: u64,
        priority: u8,
        channel: &str,
        data: Vec<u8>,
    ) -> Result<Self, OwnershipError> {
        if channel.trim().is_empty() {
            return Err(OwnershipError::InvalidInput {
                reason: "tên kênh không được để trống".to_string(),
            });
        }
        if data.is_empty() {
            return Err(OwnershipError::InvalidInput {
                reason: "payload không được rỗng".to_string(),
            });
        }
        let checksum = checksum_bytes(&data);
        Ok(Self {
            header: CopyHeader {
                packet_id,
                priority,
                checksum,
            },
            channel: channel.to_string(),
            data,
        })
    }

    /// Địa chỉ vùng Heap chứa `data` (chỉ đọc địa chỉ dưới dạng `usize`, 100% Safe Rust).
    /// Giúp chứng minh `Move` không bao giờ sao chép lại dữ liệu trên Heap.
    pub fn heap_ptr_addr(&self) -> usize {
        self.data.as_ptr() as usize
    }

    /// Địa chỉ vùng Heap chứa `channel`.
    pub fn channel_ptr_addr(&self) -> usize {
        self.channel.as_ptr() as usize
    }

    /// Số byte dữ liệu thực tế trong `data`.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Kiểm tra bộ đệm rỗng.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

/// Phong bì niêm phong sau khi di chuyển qua nhiều chặng mà vẫn giữ nguyên địa chỉ Heap gốc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedEnvelope {
    pub header: CopyHeader,
    pub channel: String,
    pub payload_len: usize,
    pub original_heap_addr: usize,
    pub final_heap_addr: usize,
    pub payload_bytes: Vec<u8>,
}

impl SealedEnvelope {
    /// Xác nhận dữ liệu Heap chưa hề bị tái cấp phát hay nhân bản trong quá trình `Move`.
    pub fn is_zero_copy(&self) -> bool {
        self.original_heap_addr == self.final_heap_addr
    }
}

/// Chặng 1: Nhận quyền sở hữu `PayloadBuffer`, gắn nhãn định tuyến lên `channel` rồi trả lại sở hữu.
pub fn attach_routing_tag(
    mut buf: PayloadBuffer,
    tag: &str,
) -> Result<PayloadBuffer, OwnershipError> {
    if tag.trim().is_empty() {
        return Err(OwnershipError::InvalidInput {
            reason: "nhãn định tuyến không được rỗng".to_string(),
        });
    }
    buf.channel.push(':');
    buf.channel.push_str(tag);
    Ok(buf)
}

/// Chặng 2: Kiểm tra checksum và niêm phong `PayloadBuffer` thành `SealedEnvelope` với 0-copy Heap.
pub fn seal_pipeline(buf: PayloadBuffer, tag: &str) -> Result<SealedEnvelope, OwnershipError> {
    let original_heap_addr = buf.heap_ptr_addr();
    let staged = attach_routing_tag(buf, tag)?;

    let actual_checksum = checksum_bytes(&staged.data);
    if actual_checksum != staged.header.checksum {
        return Err(OwnershipError::ChecksumMismatch {
            expected: staged.header.checksum,
            actual: actual_checksum,
        });
    }

    let payload_len = staged.len();
    let final_heap_addr = staged.heap_ptr_addr();
    Ok(SealedEnvelope {
        header: staged.header,
        channel: staged.channel,
        payload_len,
        original_heap_addr,
        final_heap_addr,
        payload_bytes: staged.data,
    })
}

/// Vé phiên làm việc gồm các trường `Copy` (`session_id`, `tier`) và 1 trường sở hữu Heap (`bearer_token`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTicket {
    pub session_id: u64,
    pub tier: u8,
    pub bearer_token: String,
}

/// Minh họa **Di chuyển từng phần (Partial Move)**:
/// Lấy quyền sở hữu `bearer_token` ra khỏi `ticket`, trong khi các trường `Copy` (`session_id`, `tier`)
/// vẫn hoàn toàn hợp lệ để đọc tiếp từ `ticket`!
pub fn extract_bearer_partial_move(ticket: SessionTicket) -> (u64, u8, String) {
    let token = ticket.bearer_token; // Partial move: chỉ trường `bearer_token` bị di chuyển!
    // Lúc này `ticket` tổng thể không còn dùng trọn vẹn được nữa, nhưng 2 trường Copy vẫn đọc bình thường:
    let sid = ticket.session_id;
    let tier = ticket.tier;
    (sid, tier, token)
}

// ============================================================================
// 3. THÁM TỬ THỨ TỰ DROP RAII TẤT ĐỊNH (LIFO, REASSIGNMENT, FIELD ORDER)
// ============================================================================

/// Tài nguyên giả lập phát sự kiện qua `mpsc::Sender` ngay tại thời điểm `Drop::drop` chạy.
/// Vì cài `Drop`, kiểu này tuyệt đối KHÔNG thể triển khai `Copy` (`E0184`).
pub struct TrackedResource {
    pub label: String,
    pub size_bytes: usize,
    tx: Sender<String>,
}

impl TrackedResource {
    /// Tạo tài nguyên mới gắn với kênh ghi dấu vết `Drop`.
    pub fn new(label: &str, size_bytes: usize, tx: Sender<String>) -> Self {
        Self {
            label: label.to_string(),
            size_bytes,
            tx,
        }
    }
}

impl Drop for TrackedResource {
    fn drop(&mut self) {
        let _ = self.tx.send(format!("{}:{}B", self.label, self.size_bytes));
    }
}

/// Chứng minh các biến cục bộ trên Stack bị `Drop` theo thứ tự **ngược chiều khai báo (LIFO)**:
/// Khai báo `a`, `b`, `c` -> giải phóng theo đúng thứ tự `c`, `b`, `a`.
pub fn trace_stack_lifo_three(a: &str, b: &str, c: &str) -> Vec<String> {
    let (tx, rx) = mpsc::channel();
    {
        let _first = TrackedResource::new(a, 16, tx.clone());
        let _second = TrackedResource::new(b, 32, tx.clone());
        let _third = TrackedResource::new(c, 64, tx.clone());
    }
    drop(tx);
    rx.iter().collect()
}

/// Chứng minh 3 mốc giải phóng tức thì:
/// 1) Gán đè (`res = new_res`) giải phóng giá trị cũ **ngay tại dấu `=`**.
/// 2) Khối con `{ let inner = ...; }` giải phóng ngay tại `}`.
/// 3) `std::mem::drop(early)` giải phóng sớm trước khi thoát hàm.
pub fn trace_early_drop_and_reassignment() -> Vec<String> {
    let (tx, rx) = mpsc::channel();
    {
        let mut active = TrackedResource::new("old_conn", 128, tx.clone());
        let early = TrackedResource::new("early_buf", 256, tx.clone());
        let survivor = TrackedResource::new("survivor", 512, tx.clone());
        let _old_size = active.size_bytes;

        // 1. Gán đè -> `old_conn` bị Drop ngay lập tức trước khi gán `new_conn`!
        let replacement = TrackedResource::new("new_conn", 128, tx.clone());
        active = replacement;

        // 2. Khối lồng nhau -> `nested` bị Drop ngay khi gặp `}`
        {
            let _nested = TrackedResource::new("nested_tmp", 64, tx.clone());
        }

        // 3. Giải phóng sớm tường minh bằng `std::mem::drop` (hàm nhận giá trị by-value)
        drop(early);

        // Giữ `active` và `survivor` sống tới cuối scope ngoài: `survivor` (khai báo sau) Drop trước `active`!
        let _keep_active = active;
        let _keep_survivor = survivor;
    }
    drop(tx);
    rx.iter().collect()
}

/// Chứng minh khi thoát sớm do lỗi (`return Err`), Rust vẫn tự động `Drop` mọi biến đã khởi tạo.
pub fn trace_early_return_cleanup(
    fail_midway: bool,
) -> (Result<&'static str, &'static str>, Vec<String>) {
    let (tx, rx) = mpsc::channel();

    let run = || -> Result<&'static str, &'static str> {
        let _db_conn = TrackedResource::new("db_conn", 1024, tx.clone());
        let _tx_guard = TrackedResource::new("tx_guard", 256, tx.clone());
        if fail_midway {
            return Err("hủy giao dịch giữa chừng");
        }
        let _commit_receipt = TrackedResource::new("receipt", 64, tx.clone());
        Ok("hoàn tất giao dịch")
    };

    let outcome = run();
    drop(tx);
    (outcome, rx.iter().collect())
}

/// Cấu trúc chứa 2 trường tài nguyên để kiểm chứng thứ tự `Drop` trường trong `struct`:
/// Khác với biến cục bộ (LIFO), các trường của `struct` được `Drop` theo **đúng thứ tự khai báo từ trên xuống dưới**!
struct TwoStageGuard {
    _first_field: TrackedResource,
    _second_field: TrackedResource,
}

/// Chứng minh trường trong `struct` bị `Drop` theo chiều thuận (`first` -> `second`).
pub fn trace_struct_field_drop_order() -> Vec<String> {
    let (tx, rx) = mpsc::channel();
    {
        let _guard = TwoStageGuard {
            _first_field: TrackedResource::new("field_1_first", 8, tx.clone()),
            _second_field: TrackedResource::new("field_2_second", 16, tx.clone()),
        };
    }
    drop(tx);
    rx.iter().collect()
}

// ============================================================================
// 4. MÁY MÔ PHỎNG QUYỀN TRUY CẬP AQUASCOPE (R / W / O) & LỖI SỞ HỮU
// ============================================================================

/// Phân loại ngữ nghĩa gán của một kiểu dữ liệu trong Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    CopyPrimitive,
    OwnedHeap,
}

/// Bộ ba quyền truy cập kiểu Aquascope trên một biến: Read (`R`), Write (`W`), Own (`O`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionSet {
    pub read: bool,
    pub write: bool,
    pub own: bool,
}

impl PermissionSet {
    pub const NONE: Self = Self {
        read: false,
        write: false,
        own: false,
    };

    /// Khởi tạo bộ quyền ban đầu dựa trên biến có `mut` hay bất biến.
    pub fn for_binding(mutable: bool) -> Self {
        Self {
            read: true,
            write: mutable,
            own: true,
        }
    }

    /// Định dạng chuỗi huy hiệu quyền giống sơ đồ Aquascope (`[R W O]`, `[R - O]`, `[- - -]`).
    pub fn format_badges(&self) -> String {
        let r = if self.read { 'R' } else { '-' };
        let w = if self.write { 'W' } else { '-' };
        let o = if self.own { 'O' } else { '-' };
        format!("[{r} {w} {o}]")
    }
}

/// Trạng thái sống / chuyển giao / đã giải phóng của một biến trong máy mô phỏng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarStatus {
    Alive {
        mutable: bool,
        kind: ValueKind,
        perms: PermissionSet,
        resource_id: u64,
    },
    Moved {
        moved_to: String,
    },
    Dropped,
}

/// Bản ghi dấu vết tại một bước thực thi trong `OwnershipMachine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceStep {
    pub step_index: usize,
    pub action: String,
    pub snapshot: Vec<(String, VarStatus)>,
}

/// Tập lệnh mô phỏng các thao tác sở hữu và di chuyển trong một hàm Rust.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnershipOp {
    Declare {
        name: String,
        mutable: bool,
        kind: ValueKind,
    },
    AssignMoveOrCopy {
        from: String,
        to: String,
        to_mutable: bool,
    },
    CloneFrom {
        from: String,
        to: String,
        to_mutable: bool,
    },
    Reassign {
        target: String,
        from: String,
    },
    ReadUse {
        name: String,
    },
    MutateUse {
        name: String,
    },
    ExplicitDrop {
        name: String,
    },
    EnterScope,
    ExitScope,
}

/// Tập lỗi kiểm tra tĩnh và biên dữ liệu của Chương 06.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnershipError {
    UseAfterMove { var: String, moved_to: String },
    UseAfterDrop { var: String },
    MutateImmutable { var: String },
    ReassignImmutable { var: String },
    DuplicateBinding { var: String },
    UndefinedVariable { var: String },
    UnclosedScope { open_scopes: usize },
    CannotExitRootScope,
    InvalidInput { reason: String },
    ChecksumMismatch { expected: u32, actual: u32 },
}

impl OwnershipError {
    /// Mã lỗi chuẩn `rustc` tương ứng (hoặc `LOGIC` cho lỗi đầu vào).
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::UseAfterMove { .. } | Self::UseAfterDrop { .. } => "E0382",
            Self::MutateImmutable { .. } => "E0596",
            Self::ReassignImmutable { .. } => "E0384",
            Self::DuplicateBinding { .. }
            | Self::UndefinedVariable { .. }
            | Self::UnclosedScope { .. }
            | Self::CannotExitRootScope
            | Self::InvalidInput { .. }
            | Self::ChecksumMismatch { .. } => "LOGIC",
        }
    }
}

impl fmt::Display for OwnershipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UseAfterMove { var, moved_to } => {
                write!(
                    f,
                    "error[E0382]: sử dụng biến `{var}` sau khi đã Move sang `{moved_to}`"
                )
            }
            Self::UseAfterDrop { var } => {
                write!(f, "error[E0382]: sử dụng biến `{var}` sau khi đã bị Drop")
            }
            Self::MutateImmutable { var } => {
                write!(
                    f,
                    "error[E0596]: không thể ghi/thay đổi biến bất biến `{var}` (thiếu `mut`)"
                )
            }
            Self::ReassignImmutable { var } => {
                write!(
                    f,
                    "error[E0384]: không thể gán lại giá trị mới cho biến bất biến `{var}`"
                )
            }
            Self::DuplicateBinding { var } => {
                write!(f, "biến `{var}` đã tồn tại trong máy mô phỏng")
            }
            Self::UndefinedVariable { var } => write!(f, "không tìm thấy biến `{var}`"),
            Self::UnclosedScope { open_scopes } => {
                write!(f, "còn {open_scopes} scope lồng nhau chưa đóng")
            }
            Self::CannotExitRootScope => write!(f, "không thể ExitScope khi đang ở scope gốc"),
            Self::InvalidInput { reason } => write!(f, "dữ liệu không hợp lệ: {reason}"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "checksum sai lệch: kỳ vọng {expected:#x}, thực tế {actual:#x}"
                )
            }
        }
    }
}

impl std::error::Error for OwnershipError {}

/// Máy trạng thái kiểm tra quyền `R / W / O`, Move vs Copy, gán đè và thứ tự `Drop` LIFO.
#[derive(Debug)]
pub struct OwnershipMachine {
    next_resource_id: u64,
    scopes: Vec<Vec<String>>,
    vars: BTreeMap<String, VarStatus>,
    declared_mut: BTreeMap<String, bool>,
    drop_log: Vec<(String, u64)>,
    trace: Vec<TraceStep>,
}

impl Default for OwnershipMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl OwnershipMachine {
    /// Khởi tạo máy mô phỏng với scope gốc (mức 0).
    pub fn new() -> Self {
        Self {
            next_resource_id: 1,
            scopes: vec![Vec::new()],
            vars: BTreeMap::new(),
            declared_mut: BTreeMap::new(),
            drop_log: Vec::new(),
            trace: Vec::new(),
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_resource_id;
        self.next_resource_id += 1;
        id
    }

    fn record_trace(&mut self, action: String) {
        let step_index = self.trace.len() + 1;
        let snapshot = self
            .vars
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        self.trace.push(TraceStep {
            step_index,
            action,
            snapshot,
        });
    }

    fn ensure_alive(
        &self,
        name: &str,
    ) -> Result<(bool, ValueKind, PermissionSet, u64), OwnershipError> {
        match self.vars.get(name) {
            None => Err(OwnershipError::UndefinedVariable {
                var: name.to_string(),
            }),
            Some(VarStatus::Moved { moved_to }) => Err(OwnershipError::UseAfterMove {
                var: name.to_string(),
                moved_to: moved_to.clone(),
            }),
            Some(VarStatus::Dropped) => Err(OwnershipError::UseAfterDrop {
                var: name.to_string(),
            }),
            Some(VarStatus::Alive {
                mutable,
                kind,
                perms,
                resource_id,
            }) => Ok((*mutable, *kind, *perms, *resource_id)),
        }
    }

    fn drop_scope_vars(&mut self, names: Vec<String>) {
        // Giải phóng biến cục bộ theo thứ tự ngược chiều khai báo (LIFO)
        for name in names.into_iter().rev() {
            if let Some(VarStatus::Alive {
                kind: ValueKind::OwnedHeap,
                resource_id,
                ..
            }) = self.vars.get(&name).cloned()
            {
                self.drop_log.push((name.clone(), resource_id));
                self.vars.insert(name, VarStatus::Dropped);
            } else if let Some(VarStatus::Alive {
                kind: ValueKind::CopyPrimitive,
                ..
            }) = self.vars.get(&name)
            {
                self.vars.insert(name, VarStatus::Dropped);
            }
        }
    }

    /// Thực thi từng bước lệnh và cập nhật bảng quyền `R / W / O`.
    pub fn step(&mut self, op: OwnershipOp) -> Result<(), OwnershipError> {
        match op {
            OwnershipOp::Declare {
                name,
                mutable,
                kind,
            } => {
                if name.trim().is_empty() {
                    return Err(OwnershipError::InvalidInput {
                        reason: "tên biến không được để trống".to_string(),
                    });
                }
                if self.vars.contains_key(&name) {
                    return Err(OwnershipError::DuplicateBinding { var: name });
                }
                let resource_id = self.alloc_id();
                self.declared_mut.insert(name.clone(), mutable);
                self.vars.insert(
                    name.clone(),
                    VarStatus::Alive {
                        mutable,
                        kind,
                        perms: PermissionSet::for_binding(mutable),
                        resource_id,
                    },
                );
                if let Some(top) = self.scopes.last_mut() {
                    top.push(name.clone());
                }
                self.record_trace(format!(
                    "let {}{} (#{resource_id})",
                    if mutable { "mut " } else { "" },
                    name
                ));
            }

            OwnershipOp::AssignMoveOrCopy {
                from,
                to,
                to_mutable,
            } => {
                if to.trim().is_empty() {
                    return Err(OwnershipError::InvalidInput {
                        reason: "tên biến đích không được để trống".to_string(),
                    });
                }
                if self.vars.contains_key(&to) {
                    return Err(OwnershipError::DuplicateBinding { var: to });
                }
                let (_, kind, _, src_res_id) = self.ensure_alive(&from)?;

                let new_res_id = match kind {
                    ValueKind::CopyPrimitive => self.alloc_id(),
                    ValueKind::OwnedHeap => {
                        // Di chuyển quyền sở hữu: biến nguồn bị vô hiệu hóa ngay lập tức!
                        self.vars.insert(
                            from.clone(),
                            VarStatus::Moved {
                                moved_to: to.clone(),
                            },
                        );
                        src_res_id // Giữ nguyên ID tài nguyên trên Heap (zero-copy move!)
                    }
                };

                self.declared_mut.insert(to.clone(), to_mutable);
                self.vars.insert(
                    to.clone(),
                    VarStatus::Alive {
                        mutable: to_mutable,
                        kind,
                        perms: PermissionSet::for_binding(to_mutable),
                        resource_id: new_res_id,
                    },
                );
                if let Some(top) = self.scopes.last_mut() {
                    top.push(to.clone());
                }
                let verb = if kind == ValueKind::CopyPrimitive {
                    "Copy"
                } else {
                    "Move"
                };
                self.record_trace(format!("{verb}: {to} = {from} (#{new_res_id})"));
            }

            OwnershipOp::CloneFrom {
                from,
                to,
                to_mutable,
            } => {
                if to.trim().is_empty() {
                    return Err(OwnershipError::InvalidInput {
                        reason: "tên biến đích không được để trống".to_string(),
                    });
                }
                if self.vars.contains_key(&to) {
                    return Err(OwnershipError::DuplicateBinding { var: to });
                }
                let (_, kind, _, _) = self.ensure_alive(&from)?;
                // `.clone()` cấp phát một tài nguyên độc lập mới, biến nguồn vẫn sống nguyên vẹn!
                let new_res_id = self.alloc_id();
                self.declared_mut.insert(to.clone(), to_mutable);
                self.vars.insert(
                    to.clone(),
                    VarStatus::Alive {
                        mutable: to_mutable,
                        kind,
                        perms: PermissionSet::for_binding(to_mutable),
                        resource_id: new_res_id,
                    },
                );
                if let Some(top) = self.scopes.last_mut() {
                    top.push(to.clone());
                }
                self.record_trace(format!("Clone: {to} = {from}.clone() (#{new_res_id})"));
            }

            OwnershipOp::Reassign { target, from } => {
                if target == from {
                    let (target_mut, _, _, _) = self.ensure_alive(&target)?;
                    if !target_mut {
                        return Err(OwnershipError::ReassignImmutable { var: target });
                    }
                    self.record_trace(format!("Self-assign no-op: {target}"));
                    return Ok(());
                }

                // Kiểm tra biến đích tồn tại và có `mut` (E0384 nếu bất biến — kể cả khi đã Move/Drop)
                let target_status = self.vars.get(&target).cloned().ok_or_else(|| {
                    OwnershipError::UndefinedVariable {
                        var: target.clone(),
                    }
                })?;
                let target_mutable = self.declared_mut.get(&target).copied().unwrap_or(false);
                if !target_mutable {
                    return Err(OwnershipError::ReassignImmutable { var: target });
                }

                let (_, from_kind, _, from_res_id) = self.ensure_alive(&from)?;

                // Nếu `target` đang sở hữu một tài nguyên Heap, tài nguyên cũ bị Drop ngay tại dấu `=`!
                if let VarStatus::Alive {
                    kind: ValueKind::OwnedHeap,
                    resource_id: old_id,
                    ..
                } = target_status
                {
                    self.drop_log.push((target.clone(), old_id));
                }

                let new_res_id = match from_kind {
                    ValueKind::CopyPrimitive => self.alloc_id(),
                    ValueKind::OwnedHeap => {
                        self.vars.insert(
                            from.clone(),
                            VarStatus::Moved {
                                moved_to: target.clone(),
                            },
                        );
                        from_res_id
                    }
                };

                self.vars.insert(
                    target.clone(),
                    VarStatus::Alive {
                        mutable: true,
                        kind: from_kind,
                        perms: PermissionSet::for_binding(true),
                        resource_id: new_res_id,
                    },
                );
                self.record_trace(format!("Reassign: {target} = {from} (#{new_res_id})"));
            }

            OwnershipOp::ReadUse { name } => {
                let (_, _, perms, res_id) = self.ensure_alive(&name)?;
                if !perms.read {
                    return Err(OwnershipError::UseAfterDrop { var: name });
                }
                self.record_trace(format!(
                    "Read `{name}` (#{res_id}) {}",
                    perms.format_badges()
                ));
            }

            OwnershipOp::MutateUse { name } => {
                let (mutable, _, perms, res_id) = self.ensure_alive(&name)?;
                if !mutable || !perms.write {
                    return Err(OwnershipError::MutateImmutable { var: name });
                }
                self.record_trace(format!(
                    "Mutate `{name}` (#{res_id}) {}",
                    perms.format_badges()
                ));
            }

            OwnershipOp::ExplicitDrop { name } => {
                let (_, kind, perms, res_id) = self.ensure_alive(&name)?;
                if !perms.own {
                    return Err(OwnershipError::UseAfterDrop { var: name });
                }
                match kind {
                    ValueKind::CopyPrimitive => {
                        // Cạm bẫy kinh điển: `std::mem::drop(x)` với `x: Copy` chỉ chép bản sao vào drop(),
                        // biến gốc `x` vẫn sống nguyên vẹn!
                        self.record_trace(format!(
                            "drop({name}) [Copy no-op: `{name}` (#{res_id}) vẫn còn sống!]"
                        ));
                    }
                    ValueKind::OwnedHeap => {
                        self.drop_log.push((name.clone(), res_id));
                        self.vars.insert(name.clone(), VarStatus::Dropped);
                        self.record_trace(format!("drop({name}) -> giải phóng #{res_id}"));
                    }
                }
            }

            OwnershipOp::EnterScope => {
                self.scopes.push(Vec::new());
                let depth = self.scopes.len() - 1;
                self.record_trace(format!("EnterScope (depth={depth})"));
            }

            OwnershipOp::ExitScope => {
                if self.scopes.len() <= 1 {
                    return Err(OwnershipError::CannotExitRootScope);
                }
                let exiting = self.scopes.pop().unwrap_or_default();
                self.drop_scope_vars(exiting);
                let depth = self.scopes.len() - 1;
                self.record_trace(format!("ExitScope -> LIFO Drop (depth={depth})"));
            }
        }
        Ok(())
    }

    /// Chạy một chuỗi thao tác và xác minh không còn scope lồng nhau bị bỏ quên.
    pub fn run_program(&mut self, ops: &[OwnershipOp]) -> Result<(), OwnershipError> {
        for op in ops {
            self.step(op.clone())?;
        }
        if self.scopes.len() > 1 {
            return Err(OwnershipError::UnclosedScope {
                open_scopes: self.scopes.len() - 1,
            });
        }
        Ok(())
    }

    /// Kết thúc scope gốc để dọn nốt mọi biến còn sống theo thứ tự LIFO.
    pub fn finish_root_scope(&mut self) -> Result<(), OwnershipError> {
        if self.scopes.len() > 1 {
            return Err(OwnershipError::UnclosedScope {
                open_scopes: self.scopes.len() - 1,
            });
        }
        let root_vars = self.scopes.pop().unwrap_or_default();
        self.drop_scope_vars(root_vars);
        self.scopes.push(Vec::new());
        self.record_trace("ExitRootScope -> LIFO Drop toàn bộ biến còn sống".to_string());
        Ok(())
    }

    /// Truy xuất trạng thái hiện hành của một biến.
    pub fn state_of(&self, name: &str) -> Option<&VarStatus> {
        self.vars.get(name)
    }

    /// Lịch sử `(tên_biến, resource_id)` đã bị `Drop` theo đúng thứ tự thời gian.
    pub fn drop_log(&self) -> &[(String, u64)] {
        &self.drop_log
    }

    /// Toàn bộ dấu vết từng bước thực thi cùng bảng quyền.
    pub fn trace(&self) -> &[TraceStep] {
        &self.trace
    }
}

// ============================================================================
// 5. HÀM CHÍNH MINH HỌA TẤT ĐỊNH TOÀN BỘ KIẾN TRÚC CHƯƠNG 06
// ============================================================================

fn main() {
    println!("==================================================================");
    println!(" CHƯƠNG 06 — QUY TẮC SỞ HỮU, MOVE SEMANTICS, DROP LIFO & AQUASCOPE");
    println!("==================================================================");

    // 1. Copy vs Move cơ bản & lấy lại quyền sở hữu qua tuple/return
    println!("\n1) Copy trên Stack vs Move & hoàn trả quyền sở hữu:");
    let base_score = 100;
    let copied_score = print_int(base_score);
    println!("   base_score={base_score} vẫn sống sau print_int; copied_score={copied_score}");

    let raw_profile = String::from("Ứng viên Nguyễn Văn A");
    let decorated = append_suffix(raw_profile);
    let (recovered, byte_len) = calculate_length(decorated);
    println!("   calculate_length trả về lại: '{recovered}' ({byte_len} byte)");
    let consumed = consume_string(recovered);
    println!("   consume_string đã giải phóng hoàn toàn {consumed} byte trên Heap.");

    // 2. Chứng minh Zero-Copy Move (con trỏ Heap bất biến) vs Clone (cấp phát Heap mới)
    println!("\n2) Chứng minh Zero-Copy Move vs .clone() bằng địa chỉ Heap:");
    let buf = PayloadBuffer::new(42, 1, "telemetry", b"rust-ownership-zero-copy".to_vec())
        .expect("payload mẫu hợp lệ");
    let cloned_buf = buf.clone();
    let orig_addr = buf.heap_ptr_addr();
    let orig_chan_addr = buf.channel_ptr_addr();
    let clone_addr = cloned_buf.heap_ptr_addr();
    let envelope = seal_pipeline(buf, "vn-hcm").expect("niêm phong thành công");
    println!(
        "   buf.data addr={orig_addr:#x}, channel addr={orig_chan_addr:#x} -> after Move={:#x} (zero_copy={})",
        envelope.final_heap_addr,
        envelope.is_zero_copy()
    );
    println!(
        "   cloned_buf.data addr={clone_addr:#x} (khác bản gốc? {})",
        clone_addr != orig_addr
    );
    println!(
        "   envelope: id={}, channel='{}', len={}, empty={}",
        envelope.header.packet_id,
        envelope.channel,
        envelope.payload_bytes.len(),
        cloned_buf.is_empty()
    );

    // 3. Partial Move trên struct hỗn hợp Copy + Owned
    let ticket = SessionTicket {
        session_id: 9001,
        tier: 3,
        bearer_token: String::from("tok_live_2026"),
    };
    let (sid, tier, token) = extract_bearer_partial_move(ticket);
    println!("\n3) Partial Move trên SessionTicket: id={sid}, tier={tier}, token='{token}'");

    // 4. Kiểm chứng thứ tự Drop RAII (LIFO stack, early drop, reassignment, early return, struct fields)
    println!("\n4) Dấu vết thứ tự Drop RAII tất định:");
    println!(
        "   - LIFO 3 biến cục bộ : {:?}",
        trace_stack_lifo_three("a", "b", "c")
    );
    println!(
        "   - Gán đè & early drop: {:?}",
        trace_early_drop_and_reassignment()
    );
    let (early_res, early_drops) = trace_early_return_cleanup(true);
    println!("   - Thoát sớm Result   : {early_res:?} -> drops={early_drops:?}");
    println!(
        "   - Trường struct      : {:?}",
        trace_struct_field_drop_order()
    );

    // 5. Chạy máy mô phỏng quyền R/W/O kiểu Aquascope
    println!("\n5) Máy mô phỏng quyền Aquascope [R W O]:");
    let mut vm = OwnershipMachine::new();
    let program = [
        OwnershipOp::Declare {
            name: "s1".to_string(),
            mutable: false,
            kind: ValueKind::OwnedHeap,
        },
        OwnershipOp::AssignMoveOrCopy {
            from: "s1".to_string(),
            to: "s2".to_string(),
            to_mutable: true,
        },
        OwnershipOp::MutateUse {
            name: "s2".to_string(),
        },
        OwnershipOp::CloneFrom {
            from: "s2".to_string(),
            to: "s3".to_string(),
            to_mutable: false,
        },
        OwnershipOp::ReadUse {
            name: "s3".to_string(),
        },
        OwnershipOp::ExplicitDrop {
            name: "s2".to_string(),
        },
    ];
    vm.run_program(&program).expect("chương trình mẫu hợp lệ");
    vm.finish_root_scope().expect("đóng scope gốc");

    for step in vm.trace() {
        let states: Vec<String> = step
            .snapshot
            .iter()
            .map(|(n, st)| match st {
                VarStatus::Alive { perms, .. } => format!("{n}:{}", perms.format_badges()),
                VarStatus::Moved { moved_to } => format!("{n}:[MOVED->{moved_to}]"),
                VarStatus::Dropped => format!("{n}:[DROPPED]"),
            })
            .collect();
        println!(
            "   #{:02} {:<38} | {}",
            step.step_index,
            step.action,
            states.join(", ")
        );
    }
    println!("   Thứ tự Drop trong VM: {:?}", vm.drop_log());
}

// ============================================================================
// 6. BỘ KIỂM THỬ ĐƠN VỊ TOÀN DIỆN (25 UNIT TESTS TẤT ĐỊNH)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_consume_string_returns_exact_byte_length() {
        let msg = String::from("Sở hữu Rust 2024");
        let expected = msg.len();
        assert_eq!(consume_string(msg), expected);
    }

    #[test]
    fn test_02_append_suffix_and_calculate_length_round_trip_ownership() {
        let profile = String::from("Kỹ sư hệ thống");
        let updated = append_suffix(profile);
        let (returned, len) = calculate_length(updated);
        assert!(returned.ends_with("(Đã được kiểm định)"));
        assert_eq!(len, returned.len());
    }

    #[test]
    fn test_03_copy_primitive_remains_usable_after_assignment_and_call() {
        let score = 42;
        let copy_a = score;
        let returned = print_int(score);
        assert_eq!(score, 42);
        assert_eq!(copy_a, 42);
        assert_eq!(returned, 42);
    }

    #[test]
    fn test_04_copy_header_duplicates_without_invalidating_source() {
        let h1 = CopyHeader {
            packet_id: 7,
            priority: 2,
            checksum: 0xDEAD_BEEF,
        };
        let h2 = h1; // Copy bitwise
        assert_eq!(h1, h2);
        assert_eq!(h1.packet_id, 7);
        assert_eq!(h2.checksum, 0xDEAD_BEEF);
    }

    #[test]
    fn test_05_move_preserves_exact_heap_address_zero_copy() {
        let payload = vec![10_u8; 256];
        let buf = PayloadBuffer::new(101, 5, "orders", payload).unwrap();
        let addr_before = buf.heap_ptr_addr();

        // Di chuyển ownership qua 2 chặng (`seal_pipeline` -> `attach_routing_tag` -> `SealedEnvelope`)
        let env = seal_pipeline(buf, "eu-west").unwrap();
        assert!(env.is_zero_copy());
        assert_eq!(env.original_heap_addr, addr_before);
        assert_eq!(env.final_heap_addr, addr_before);
        assert_eq!(env.channel, "orders:eu-west");
        assert_eq!(env.payload_len, 256);
    }

    #[test]
    fn test_06_clone_allocates_independent_heap_address() {
        let buf = PayloadBuffer::new(102, 1, "logs", b"hello-heap".to_vec()).unwrap();
        let cloned = buf.clone();
        assert_ne!(buf.heap_ptr_addr(), cloned.heap_ptr_addr());
        assert_ne!(buf.channel_ptr_addr(), cloned.channel_ptr_addr());
        assert_eq!(buf.data, cloned.data);
    }

    #[test]
    fn test_07_payload_buffer_rejects_empty_channel_or_empty_data() {
        let err_chan = PayloadBuffer::new(1, 0, "   ", vec![1, 2]).unwrap_err();
        assert_eq!(err_chan.error_code(), "LOGIC");
        assert!(matches!(err_chan, OwnershipError::InvalidInput { .. }));

        let err_data = PayloadBuffer::new(1, 0, "metrics", Vec::new()).unwrap_err();
        assert!(matches!(err_data, OwnershipError::InvalidInput { .. }));
    }

    #[test]
    fn test_08_seal_pipeline_detects_corrupted_checksum_and_drops_buffer() {
        let mut buf = PayloadBuffer::new(9, 1, "audit", b"valid-data".to_vec()).unwrap();
        buf.data[0] ^= 0xFF; // Làm sai lệch dữ liệu so với header.checksum
        let err = seal_pipeline(buf, "prod").unwrap_err();
        assert!(matches!(err, OwnershipError::ChecksumMismatch { .. }));
    }

    #[test]
    fn test_09_partial_move_allows_reading_remaining_copy_fields() {
        let ticket = SessionTicket {
            session_id: 55_001,
            tier: 2,
            bearer_token: String::from("secret_xyz"),
        };
        let (sid, tier, token) = extract_bearer_partial_move(ticket);
        assert_eq!(sid, 55_001);
        assert_eq!(tier, 2);
        assert_eq!(token, "secret_xyz");
    }

    #[test]
    fn test_10_local_stack_variables_drop_in_strict_lifo_reverse_order() {
        let drops = trace_stack_lifo_three("first", "second", "third");
        assert_eq!(drops, vec!["third:64B", "second:32B", "first:16B"]);
    }

    #[test]
    fn test_11_reassignment_nested_scope_and_explicit_drop_timing() {
        let drops = trace_early_drop_and_reassignment();
        assert_eq!(
            drops,
            vec![
                "old_conn:128B",  // Drop ngay lúc gán đè `active = replacement`
                "nested_tmp:64B", // Drop ngay tại dấu `}` của khối con
                "early_buf:256B", // Drop ngay tại `drop(early)`
                "survivor:512B",  // Biến giữ khai báo sau (`_keep_survivor`) Drop trước
                "new_conn:128B",  // Biến giữ khai báo trước (`_keep_active`) Drop cuối cùng
            ]
        );
    }

    #[test]
    fn test_12_early_return_drops_only_already_constructed_resources_lifo() {
        let (err_outcome, err_drops) = trace_early_return_cleanup(true);
        assert!(err_outcome.is_err());
        assert_eq!(err_drops, vec!["tx_guard:256B", "db_conn:1024B"]);

        let (ok_outcome, ok_drops) = trace_early_return_cleanup(false);
        assert!(ok_outcome.is_ok());
        assert_eq!(
            ok_drops,
            vec!["receipt:64B", "tx_guard:256B", "db_conn:1024B"]
        );
    }

    #[test]
    fn test_13_struct_fields_drop_in_declaration_forward_order() {
        let drops = trace_struct_field_drop_order();
        assert_eq!(drops, vec!["field_1_first:8B", "field_2_second:16B"]);
    }

    #[test]
    fn test_14_machine_detects_e0382_use_after_move() {
        let mut vm = OwnershipMachine::new();
        vm.step(OwnershipOp::Declare {
            name: "s1".to_string(),
            mutable: false,
            kind: ValueKind::OwnedHeap,
        })
        .unwrap();
        vm.step(OwnershipOp::AssignMoveOrCopy {
            from: "s1".to_string(),
            to: "s2".to_string(),
            to_mutable: false,
        })
        .unwrap();

        let err = vm
            .step(OwnershipOp::ReadUse {
                name: "s1".to_string(),
            })
            .unwrap_err();
        assert_eq!(
            err,
            OwnershipError::UseAfterMove {
                var: "s1".to_string(),
                moved_to: "s2".to_string(),
            }
        );
        assert_eq!(err.error_code(), "E0382");
        assert!(err.to_string().contains("E0382"));
    }

    #[test]
    fn test_15_machine_allows_reading_copy_primitive_after_assignment() {
        let mut vm = OwnershipMachine::new();
        vm.run_program(&[
            OwnershipOp::Declare {
                name: "x".to_string(),
                mutable: false,
                kind: ValueKind::CopyPrimitive,
            },
            OwnershipOp::AssignMoveOrCopy {
                from: "x".to_string(),
                to: "y".to_string(),
                to_mutable: false,
            },
            OwnershipOp::ReadUse {
                name: "x".to_string(),
            },
            OwnershipOp::ReadUse {
                name: "y".to_string(),
            },
        ])
        .unwrap();

        assert!(matches!(
            vm.state_of("x"),
            Some(VarStatus::Alive {
                kind: ValueKind::CopyPrimitive,
                ..
            })
        ));
        assert!(matches!(
            vm.state_of("y"),
            Some(VarStatus::Alive {
                kind: ValueKind::CopyPrimitive,
                ..
            })
        ));
    }

    #[test]
    fn test_16_machine_clone_keeps_source_alive_with_distinct_resource_id() {
        let mut vm = OwnershipMachine::new();
        vm.run_program(&[
            OwnershipOp::Declare {
                name: "orig".to_string(),
                mutable: false,
                kind: ValueKind::OwnedHeap,
            },
            OwnershipOp::CloneFrom {
                from: "orig".to_string(),
                to: "dup".to_string(),
                to_mutable: true,
            },
            OwnershipOp::ReadUse {
                name: "orig".to_string(),
            },
            OwnershipOp::MutateUse {
                name: "dup".to_string(),
            },
        ])
        .unwrap();

        let id_orig = match vm.state_of("orig").unwrap() {
            VarStatus::Alive { resource_id, .. } => *resource_id,
            other => panic!("kỳ vọng Alive, nhận {other:?}"),
        };
        let id_dup = match vm.state_of("dup").unwrap() {
            VarStatus::Alive { resource_id, .. } => *resource_id,
            other => panic!("kỳ vọng Alive, nhận {other:?}"),
        };
        assert_ne!(id_orig, id_dup);
    }

    #[test]
    fn test_17_machine_detects_e0596_mutating_immutable_binding() {
        let mut vm = OwnershipMachine::new();
        vm.step(OwnershipOp::Declare {
            name: "cfg".to_string(),
            mutable: false,
            kind: ValueKind::OwnedHeap,
        })
        .unwrap();

        let err = vm
            .step(OwnershipOp::MutateUse {
                name: "cfg".to_string(),
            })
            .unwrap_err();
        assert_eq!(
            err,
            OwnershipError::MutateImmutable {
                var: "cfg".to_string()
            }
        );
        assert_eq!(err.error_code(), "E0596");
    }

    #[test]
    fn test_18_machine_detects_e0384_reassigning_immutable_binding() {
        let mut vm = OwnershipMachine::new();
        vm.step(OwnershipOp::Declare {
            name: "a".to_string(),
            mutable: false,
            kind: ValueKind::OwnedHeap,
        })
        .unwrap();
        vm.step(OwnershipOp::Declare {
            name: "b".to_string(),
            mutable: false,
            kind: ValueKind::OwnedHeap,
        })
        .unwrap();

        let err = vm
            .step(OwnershipOp::Reassign {
                target: "a".to_string(),
                from: "b".to_string(),
            })
            .unwrap_err();
        assert_eq!(
            err,
            OwnershipError::ReassignImmutable {
                var: "a".to_string()
            }
        );
        assert_eq!(err.error_code(), "E0384");
    }

    #[test]
    fn test_19_machine_reassignment_drops_previous_heap_resource_immediately() {
        let mut vm = OwnershipMachine::new();
        vm.run_program(&[
            OwnershipOp::Declare {
                name: "buf".to_string(),
                mutable: true,
                kind: ValueKind::OwnedHeap,
            }, // resource #1
            OwnershipOp::Declare {
                name: "fresh".to_string(),
                mutable: false,
                kind: ValueKind::OwnedHeap,
            }, // resource #2
            OwnershipOp::Reassign {
                target: "buf".to_string(),
                from: "fresh".to_string(),
            },
        ])
        .unwrap();

        // Tài nguyên #1 của `buf` phải bị Drop ngay khi gán đè!
        assert_eq!(vm.drop_log(), &[("buf".to_string(), 1)]);
        assert!(matches!(
            vm.state_of("fresh"),
            Some(VarStatus::Moved { moved_to }) if moved_to == "buf"
        ));
        assert!(matches!(
            vm.state_of("buf"),
            Some(VarStatus::Alive { resource_id: 2, .. })
        ));
    }

    #[test]
    fn test_20_machine_explicit_drop_on_copy_is_noop_while_owned_drops() {
        let mut vm = OwnershipMachine::new();
        vm.run_program(&[
            OwnershipOp::Declare {
                name: "num".to_string(),
                mutable: false,
                kind: ValueKind::CopyPrimitive,
            },
            OwnershipOp::Declare {
                name: "text".to_string(),
                mutable: false,
                kind: ValueKind::OwnedHeap,
            },
            OwnershipOp::ExplicitDrop {
                name: "num".to_string(),
            },
            OwnershipOp::ExplicitDrop {
                name: "text".to_string(),
            },
            // `num` vẫn đọc được vì `Copy` chỉ chép bản sao vào `drop`!
            OwnershipOp::ReadUse {
                name: "num".to_string(),
            },
        ])
        .unwrap();

        let err = vm
            .step(OwnershipOp::ReadUse {
                name: "text".to_string(),
            })
            .unwrap_err();
        assert_eq!(
            err,
            OwnershipError::UseAfterDrop {
                var: "text".to_string()
            }
        );
        assert_eq!(err.error_code(), "E0382");
        assert_eq!(vm.drop_log(), &[("text".to_string(), 2)]);
    }

    #[test]
    fn test_21_machine_nested_scopes_drop_only_inner_vars_in_lifo_order() {
        let mut vm = OwnershipMachine::new();
        vm.run_program(&[
            OwnershipOp::Declare {
                name: "outer".to_string(),
                mutable: false,
                kind: ValueKind::OwnedHeap,
            }, // #1
            OwnershipOp::EnterScope,
            OwnershipOp::Declare {
                name: "inner_1".to_string(),
                mutable: false,
                kind: ValueKind::OwnedHeap,
            }, // #2
            OwnershipOp::Declare {
                name: "inner_2".to_string(),
                mutable: false,
                kind: ValueKind::OwnedHeap,
            }, // #3
            OwnershipOp::ExitScope,
        ])
        .unwrap();

        assert_eq!(
            vm.drop_log(),
            &[("inner_2".to_string(), 3), ("inner_1".to_string(), 2)]
        );
        // `outer` vẫn còn sống cho tới `finish_root_scope`
        assert!(matches!(
            vm.state_of("outer"),
            Some(VarStatus::Alive { resource_id: 1, .. })
        ));
        vm.finish_root_scope().unwrap();
        assert_eq!(
            vm.drop_log(),
            &[
                ("inner_2".to_string(), 3),
                ("inner_1".to_string(), 2),
                ("outer".to_string(), 1),
            ]
        );
    }

    #[test]
    fn test_22_machine_rejects_unclosed_scope_and_root_exit() {
        let mut vm = OwnershipMachine::new();
        assert_eq!(
            vm.step(OwnershipOp::ExitScope).unwrap_err(),
            OwnershipError::CannotExitRootScope
        );
        let err = vm.run_program(&[OwnershipOp::EnterScope]).unwrap_err();
        assert_eq!(err, OwnershipError::UnclosedScope { open_scopes: 1 });
    }

    #[test]
    fn test_23_machine_rejects_duplicate_and_undefined_bindings() {
        let mut vm = OwnershipMachine::new();
        vm.step(OwnershipOp::Declare {
            name: "dup".to_string(),
            mutable: false,
            kind: ValueKind::CopyPrimitive,
        })
        .unwrap();
        assert_eq!(
            vm.step(OwnershipOp::Declare {
                name: "dup".to_string(),
                mutable: false,
                kind: ValueKind::CopyPrimitive,
            })
            .unwrap_err(),
            OwnershipError::DuplicateBinding {
                var: "dup".to_string()
            }
        );
        assert_eq!(
            vm.step(OwnershipOp::ReadUse {
                name: "ghost".to_string()
            })
            .unwrap_err(),
            OwnershipError::UndefinedVariable {
                var: "ghost".to_string()
            }
        );
    }

    #[test]
    fn test_24_permission_badges_format_accurately() {
        assert_eq!(PermissionSet::for_binding(false).format_badges(), "[R - O]");
        assert_eq!(PermissionSet::for_binding(true).format_badges(), "[R W O]");
        assert_eq!(PermissionSet::NONE.format_badges(), "[- - -]");
    }

    #[test]
    fn test_25_error_display_messages_include_expected_codes() {
        let e1 = OwnershipError::UseAfterMove {
            var: "a".to_string(),
            moved_to: "b".to_string(),
        };
        let e2 = OwnershipError::MutateImmutable {
            var: "x".to_string(),
        };
        let e3 = OwnershipError::ReassignImmutable {
            var: "y".to_string(),
        };
        assert!(e1.to_string().contains("E0382"));
        assert!(e2.to_string().contains("E0596"));
        assert!(e3.to_string().contains("E0384"));
    }

    #[test]
    fn test_26_machine_allows_reinitializing_mutable_binding_after_move() {
        let mut vm = OwnershipMachine::new();
        vm.run_program(&[
            OwnershipOp::Declare {
                name: "slot".to_string(),
                mutable: true,
                kind: ValueKind::OwnedHeap,
            }, // #1
            OwnershipOp::AssignMoveOrCopy {
                from: "slot".to_string(),
                to: "taker".to_string(),
                to_mutable: false,
            }, // `slot` giờ Moved, #1 thuộc `taker`
            OwnershipOp::Declare {
                name: "fresh".to_string(),
                mutable: false,
                kind: ValueKind::OwnedHeap,
            }, // #2
            OwnershipOp::Reassign {
                target: "slot".to_string(),
                from: "fresh".to_string(),
            }, // Hợp lệ vì `slot` có `mut`: `slot` sống lại với #2, #1 KHÔNG bị drop hai lần!
        ])
        .unwrap();

        assert!(vm.drop_log().is_empty());
        assert!(matches!(
            vm.state_of("slot"),
            Some(VarStatus::Alive { resource_id: 2, .. })
        ));
        vm.finish_root_scope().unwrap();
        // `slot` (khai báo trước) và `taker` (khai báo sau) bị drop đúng thứ tự LIFO, mỗi ID đúng 1 lần!
        assert_eq!(
            vm.drop_log(),
            &[("taker".to_string(), 1), ("slot".to_string(), 2)]
        );
    }
}
