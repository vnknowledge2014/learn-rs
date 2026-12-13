//! Chương 63 — Ứng dụng Desktop & Đa nền tảng:
//! Kiến trúc Elm thuần túy (Model–Message–Update–Effect + Undo/Redo),
//! Cầu IPC kiểu Tauri 2.0 với Capabilities ACL & hộp cát AppFs chống Path Traversal/Symlink,
//! Bộ lập lịch & Ảo hóa khung nhìn GPU kiểu `gpui` (120 FPS coalescing + O(1) viewport),
//! Đường ống đồ họa đa nền tảng kiểu `wgpu` (HiDPI, chặn 0x0 minimize, kiểm chứng RenderPass).
//! Lõi thuần `std` (Rust 2024), tất định, không dùng `unsafe`, kiểm thử đầy đủ.

#![forbid(unsafe_code)]

use std::collections::HashMap;

pub use core_elm::{Effect, Filter, HistoryStore, Message, Model, Task};
pub use gpui_sim::{EntityId, GpuiFrameStats, GpuiScheduler, VirtualViewport};
pub use ipc::{
    AppFs, BackendCommand, Capability, CommandResult, IpcAuditEntry, IpcBridge, ListFilesCommand,
    ReadFileCommand, SaveFileCommand, SystemInfoCommand, safe_relative_path,
};
pub use portable_app::DesktopAppShell;
pub use wgpu_sim::{
    ColorRgba, DpiScale, GraphicsBackend, PipelineError, RenderCommand, RenderFrameStats,
    SurfaceConfig, WgpuPipelineSim,
};

// ============================================================================
// 1. KIẾN TRÚC TRẠNG THÁI THUẦN TÚY (The Elm Architecture — Core)
// ============================================================================

pub mod core_elm {
    use std::collections::{HashSet, VecDeque};

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Task {
        pub id: u64,
        pub title: String,
        pub done: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Filter {
        All,
        Active,
        Completed,
    }

    impl Filter {
        pub const fn as_str(self) -> &'static str {
            match self {
                Self::All => "all",
                Self::Active => "active",
                Self::Completed => "completed",
            }
        }

        pub fn parse(raw: &str) -> Result<Self, String> {
            match raw {
                "all" => Ok(Self::All),
                "active" => Ok(Self::Active),
                "completed" => Ok(Self::Completed),
                other => Err(format!("bộ lọc không hợp lệ: `{other}`")),
            }
        }
    }

    /// Mọi sự kiện có thể làm thay đổi trạng thái ứng dụng đều đi qua enum này.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Message {
        AddTask(String),
        Toggle(u64),
        Remove(u64),
        SetFilter(Filter),
        ClearCompleted,
    }

    /// Ý định tác dụng phụ thuần túy được lõi trả về cho vỏ nền tảng (Tauri/gpui/WASM) thực thi.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Effect {
        PersistSnapshot {
            total_tasks: usize,
            pending_tasks: usize,
        },
        NotifyStatus(String),
        AuditAction {
            action: &'static str,
            task_id: Option<u64>,
        },
    }

    /// Toàn bộ trạng thái ứng dụng nằm tập trung tại một chỗ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Model {
        pub tasks: Vec<Task>,
        pub filter: Filter,
        pub next_id: u64,
    }

    impl Default for Model {
        fn default() -> Self {
            Self {
                tasks: Vec::new(),
                filter: Filter::All,
                next_id: 1,
            }
        }
    }

    impl Model {
        pub fn new() -> Self {
            Self::default()
        }

        /// Hàm `update` thuần túy: `(Model, Message) -> Model`.
        pub fn update(self, msg: Message) -> Self {
            self.update_with_effects(msg).0
        }

        /// Phiên bản chuẩn TEA đầy đủ: trả về `(Model mới, danh sách Effect)`.
        /// Lõi không bao giờ tự gọi đĩa, mạng hay IPC — chỉ mô tả ý định bằng dữ liệu.
        pub fn update_with_effects(mut self, msg: Message) -> (Self, Vec<Effect>) {
            let mut effects = Vec::new();
            match msg {
                Message::AddTask(title) => {
                    let clean = title.trim();
                    if clean.is_empty() {
                        effects.push(Effect::NotifyStatus("bỏ qua công việc rỗng".into()));
                    } else {
                        let id = self.next_id;
                        self.tasks.push(Task {
                            id,
                            title: clean.to_string(),
                            done: false,
                        });
                        self.next_id += 1;
                        effects.push(Effect::AuditAction {
                            action: "add_task",
                            task_id: Some(id),
                        });
                        effects.push(Effect::PersistSnapshot {
                            total_tasks: self.tasks.len(),
                            pending_tasks: self.pending_count(),
                        });
                    }
                }
                Message::Toggle(id) => {
                    if let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) {
                        task.done = !task.done;
                        effects.push(Effect::AuditAction {
                            action: "toggle_task",
                            task_id: Some(id),
                        });
                        effects.push(Effect::PersistSnapshot {
                            total_tasks: self.tasks.len(),
                            pending_tasks: self.pending_count(),
                        });
                    } else {
                        effects.push(Effect::NotifyStatus(format!(
                            "không tìm thấy công việc #{id}"
                        )));
                    }
                }
                Message::Remove(id) => {
                    let before = self.tasks.len();
                    self.tasks.retain(|t| t.id != id);
                    if self.tasks.len() < before {
                        effects.push(Effect::AuditAction {
                            action: "remove_task",
                            task_id: Some(id),
                        });
                        effects.push(Effect::PersistSnapshot {
                            total_tasks: self.tasks.len(),
                            pending_tasks: self.pending_count(),
                        });
                    } else {
                        effects.push(Effect::NotifyStatus(format!(
                            "không có công việc #{id} để xóa"
                        )));
                    }
                }
                Message::SetFilter(filter) => {
                    if self.filter != filter {
                        self.filter = filter;
                        effects.push(Effect::AuditAction {
                            action: "set_filter",
                            task_id: None,
                        });
                    }
                }
                Message::ClearCompleted => {
                    let before = self.tasks.len();
                    self.tasks.retain(|t| !t.done);
                    if self.tasks.len() < before {
                        effects.push(Effect::AuditAction {
                            action: "clear_completed",
                            task_id: None,
                        });
                        effects.push(Effect::PersistSnapshot {
                            total_tasks: self.tasks.len(),
                            pending_tasks: self.pending_count(),
                        });
                    } else {
                        effects.push(Effect::NotifyStatus(
                            "không có công việc hoàn thành để dọn".into(),
                        ));
                    }
                }
            }
            (self, effects)
        }

        /// Dẫn xuất thuần túy: danh sách đang hiển thị theo bộ lọc hiện tại.
        pub fn visible(&self) -> Vec<&Task> {
            self.tasks
                .iter()
                .filter(|t| match self.filter {
                    Filter::All => true,
                    Filter::Active => !t.done,
                    Filter::Completed => t.done,
                })
                .collect()
        }

        pub fn pending_count(&self) -> usize {
            self.tasks.iter().filter(|t| !t.done).count()
        }

        /// Phát lại chuỗi thông điệp từ trạng thái rỗng (Event Sourcing / Chương 54).
        pub fn replay(messages: &[Message]) -> Self {
            messages
                .iter()
                .cloned()
                .fold(Self::new(), |model, msg| model.update(msg))
        }

        /// Tuần tự hóa bất biến sang định dạng dòng văn bản thuần túy để vỏ IPC lưu trữ.
        pub fn to_wire_lines(&self) -> String {
            let mut out = format!("META|{}|{}\n", self.next_id, self.filter.as_str());
            for task in &self.tasks {
                let done_flag = u8::from(task.done);
                let escaped = escape_wire_field(&task.title);
                out.push_str(&format!("TASK|{}|{done_flag}|{escaped}\n", task.id));
            }
            out
        }

        /// Giải tuần tự kèm kiểm tra bất biến miền (ID duy nhất, `next_id` hợp lệ).
        pub fn from_wire_lines(raw: &str) -> Result<Self, String> {
            let mut lines = raw.lines();
            let header = lines.next().ok_or_else(|| "thiếu dòng META".to_string())?;
            let meta_parts: Vec<&str> = header.split('|').collect();
            if meta_parts.len() != 3 || meta_parts[0] != "META" {
                return Err("định dạng dòng META không hợp lệ".into());
            }
            let next_id: u64 = meta_parts[1]
                .parse()
                .map_err(|_| "next_id không hợp lệ".to_string())?;
            let filter = Filter::parse(meta_parts[2])?;

            let mut tasks = Vec::new();
            let mut seen_ids = HashSet::new();
            for line in lines {
                if line.is_empty() {
                    continue;
                }
                let parts: Vec<&str> = line.splitn(4, '|').collect();
                if parts.len() != 4 || parts[0] != "TASK" {
                    return Err(format!("dòng TASK sai cấu trúc: `{line}`"));
                }
                let id: u64 = parts[1]
                    .parse()
                    .map_err(|_| format!("id công việc sai: `{}`", parts[1]))?;
                if !seen_ids.insert(id) {
                    return Err(format!("trùng id công việc #{id}"));
                }
                if id >= next_id {
                    return Err(format!(
                        "vi phạm bất biến: id #{id} phải nhỏ hơn next_id {next_id}"
                    ));
                }
                let done = match parts[2] {
                    "0" => false,
                    "1" => true,
                    other => return Err(format!("cờ done sai: `{other}`")),
                };
                let title = unescape_wire_field(parts[3])?;
                if title.trim().is_empty() {
                    return Err("tiêu đề công việc rỗng trong snapshot".into());
                }
                tasks.push(Task { id, title, done });
            }

            Ok(Self {
                tasks,
                filter,
                next_id: next_id.max(1),
            })
        }
    }

    fn escape_wire_field(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        for ch in input.chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '|' => out.push_str("\\p"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                _ => out.push(ch),
            }
        }
        out
    }

    fn unescape_wire_field(input: &str) -> Result<String, String> {
        let mut out = String::with_capacity(input.len());
        let mut chars = input.chars();
        while let Some(ch) = chars.next() {
            if ch != '\\' {
                out.push(ch);
                continue;
            }
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('p') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => return Err(format!("mã thoát wire không hợp lệ: \\{other}")),
                None => return Err("dấu gạch chéo ngược treo ở cuối trường wire".into()),
            }
        }
        Ok(out)
    }

    /// Kho lịch sử có giới hạn kích thước cho Undo/Redo nhờ tính thuần túy của `update`.
    #[derive(Debug, Clone)]
    pub struct HistoryStore {
        states: VecDeque<Model>,
        cursor: usize,
        max_snapshots: usize,
        journal: Vec<Message>,
    }

    impl HistoryStore {
        pub fn new(max_snapshots: usize) -> Self {
            let mut states = VecDeque::new();
            states.push_back(Model::new());
            Self {
                states,
                cursor: 0,
                max_snapshots: max_snapshots.max(1),
                journal: Vec::new(),
            }
        }

        pub fn current(&self) -> &Model {
            &self.states[self.cursor]
        }

        pub fn snapshot_count(&self) -> usize {
            self.states.len()
        }

        pub fn journal(&self) -> &[Message] {
            &self.journal
        }

        pub fn can_undo(&self) -> bool {
            self.cursor > 0
        }

        pub fn can_redo(&self) -> bool {
            self.cursor + 1 < self.states.len()
        }

        pub fn dispatch(&mut self, msg: Message) -> Vec<Effect> {
            let (next, effects) = self.current().clone().update_with_effects(msg.clone());
            self.journal.push(msg);

            // Chỉ lưu ảnh chụp mới khi trạng thái thật sự thay đổi, tránh làm rác lịch sử undo.
            if &next != self.current() {
                while self.states.len() > self.cursor + 1 {
                    self.states.pop_back();
                }
                self.states.push_back(next);
                if self.states.len() > self.max_snapshots {
                    self.states.pop_front();
                    self.cursor = self.states.len() - 1;
                } else {
                    self.cursor += 1;
                }
            }
            effects
        }

        pub fn undo(&mut self) -> bool {
            if self.can_undo() {
                self.cursor -= 1;
                true
            } else {
                false
            }
        }

        pub fn redo(&mut self) -> bool {
            if self.can_redo() {
                self.cursor += 1;
                true
            } else {
                false
            }
        }
    }
}

// ============================================================================
// 2. CẦU IPC & HỘP CÁT QUYỀN HẠN KIỂU TAURI 2.0 (Trust Boundary)
// ============================================================================

pub mod ipc {
    use std::collections::{BTreeMap, HashMap};
    use std::path::{Component, Path, PathBuf};

    /// Phân quyền theo năng lực (Capabilities ACL của Tauri 2.0) cho từng cửa sổ webview.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum Capability {
        ReadSystemInfo,
        ReadAppFile,
        WriteAppFile,
        ListAppFiles,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum CommandResult {
        Ok(String),
        Failed(String),
    }

    /// Kiểm đường dẫn tương đối từ webview:
    /// chỉ chấp nhận các đoạn `Component::Normal`, chặn `..`, `/`, `\`, `\0`, `.`, và ổ đĩa `C:`.
    pub fn safe_relative_path(name: &str) -> Option<PathBuf> {
        if name.is_empty() || name.contains('\\') || name.contains('\0') || name.starts_with('/') {
            return None;
        }
        let mut clean = PathBuf::new();
        for component in Path::new(name).components() {
            match component {
                Component::Normal(part) => {
                    let s = part.to_str()?;
                    // Chặn tiền tố ổ đĩa kiểu `C:foo` đồng nhất trên cả Unix lẫn Windows.
                    if s.is_empty() || s.contains(':') || s == "." || s == ".." {
                        return None;
                    }
                    clean.push(part);
                }
                _ => return None,
            }
        }
        if clean.as_os_str().is_empty() {
            None
        } else {
            Some(clean)
        }
    }

    fn pathbuf_to_posix_key(path: &Path) -> Option<String> {
        let mut parts = Vec::new();
        for c in path.components() {
            match c {
                Component::Normal(seg) => parts.push(seg.to_str()?.to_string()),
                _ => return None,
            }
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("/"))
        }
    }

    /// Hệ thống tệp ảo trong hộp cát `app_data/`, mô phỏng phòng thủ Symlink Escape & hạn mức đĩa.
    #[derive(Debug, Clone)]
    pub struct AppFs {
        files: BTreeMap<String, String>,
        symlinks: BTreeMap<String, String>,
        max_file_bytes: usize,
        max_total_bytes: usize,
    }

    impl Default for AppFs {
        fn default() -> Self {
            Self::new(64 * 1024, 512 * 1024)
        }
    }

    impl AppFs {
        pub fn new(max_file_bytes: usize, max_total_bytes: usize) -> Self {
            Self {
                files: BTreeMap::new(),
                symlinks: BTreeMap::new(),
                max_file_bytes,
                max_total_bytes,
            }
        }

        pub fn total_bytes(&self) -> usize {
            self.files.values().map(String::len).sum()
        }

        /// Đăng ký liên kết tượng trưng giả lập để kiểm chứng phòng thủ Symlink Escape (Chương 57).
        pub fn register_symlink(&mut self, link_path: &str, target: &str) -> Result<(), String> {
            let normalized = safe_relative_path(link_path)
                .and_then(|p| pathbuf_to_posix_key(&p))
                .ok_or_else(|| "đường dẫn symlink không hợp lệ".to_string())?;
            self.symlinks.insert(normalized, target.to_string());
            Ok(())
        }

        fn resolve_contained(&self, raw: &str) -> Result<String, String> {
            let mut current = safe_relative_path(raw)
                .and_then(|p| pathbuf_to_posix_key(&p))
                .ok_or_else(|| "đường dẫn không an toàn".to_string())?;

            // Theo dõi tối đa 8 bước symlink và kiểm tra bất biến biên chứa `app_data/`.
            for _ in 0..8 {
                let mut redirected: Option<String> = None;
                let segments: Vec<&str> = current.split('/').collect();
                for idx in 0..segments.len() {
                    let prefix = segments[..=idx].join("/");
                    if let Some(target) = self.symlinks.get(&prefix) {
                        let safe_target = safe_relative_path(target)
                            .and_then(|p| pathbuf_to_posix_key(&p))
                            .ok_or_else(|| {
                                "phát hiện symlink trỏ ra ngoài hộp cát app_data".to_string()
                            })?;
                        let mut rebuilt = safe_target;
                        if idx + 1 < segments.len() {
                            rebuilt.push('/');
                            rebuilt.push_str(&segments[idx + 1..].join("/"));
                        }
                        redirected = Some(rebuilt);
                        break;
                    }
                }
                match redirected {
                    Some(next) => current = next,
                    None => {
                        let full = format!("app_data/{current}");
                        if !full.starts_with("app_data/") {
                            return Err("vi phạm biên chứa hộp cát".into());
                        }
                        return Ok(current);
                    }
                }
            }
            Err("vượt quá giới hạn theo dõi symlink (nghi vòng lặp)".into())
        }

        pub fn write_file(&mut self, raw_path: &str, content: &str) -> Result<String, String> {
            if content.len() > self.max_file_bytes {
                return Err(format!(
                    "kích thước tệp {}B vượt ngưỡng {}B",
                    content.len(),
                    self.max_file_bytes
                ));
            }
            let key = self.resolve_contained(raw_path)?;
            let previous_len = self.files.get(&key).map_or(0, String::len);
            let projected_total = self
                .total_bytes()
                .saturating_sub(previous_len)
                .saturating_add(content.len());
            if projected_total > self.max_total_bytes {
                return Err(format!(
                    "vượt hạn mức bộ nhớ hộp cát ({projected_total}B > {}B)",
                    self.max_total_bytes
                ));
            }
            self.files.insert(key.clone(), content.to_string());
            Ok(format!("app_data/{key}"))
        }

        pub fn read_file(&self, raw_path: &str) -> Result<&str, String> {
            let key = self.resolve_contained(raw_path)?;
            self.files
                .get(&key)
                .map(String::as_str)
                .ok_or_else(|| format!("không tìm thấy tệp `app_data/{key}`"))
        }

        pub fn list_files(&self) -> Vec<&str> {
            self.files.keys().map(String::as_str).collect()
        }
    }

    pub trait BackendCommand {
        fn name(&self) -> &str;
        fn required_capability(&self) -> Capability;
        fn run(&self, args: &HashMap<String, String>, fs: &mut AppFs) -> CommandResult;
    }

    pub struct SystemInfoCommand;
    impl BackendCommand for SystemInfoCommand {
        fn name(&self) -> &str {
            "system_info"
        }
        fn required_capability(&self) -> Capability {
            Capability::ReadSystemInfo
        }
        fn run(&self, _: &HashMap<String, String>, _: &mut AppFs) -> CommandResult {
            CommandResult::Ok(format!(
                "os={};arch={}",
                std::env::consts::OS,
                std::env::consts::ARCH
            ))
        }
    }

    pub struct SaveFileCommand;
    impl BackendCommand for SaveFileCommand {
        fn name(&self) -> &str {
            "save_file"
        }
        fn required_capability(&self) -> Capability {
            Capability::WriteAppFile
        }
        fn run(&self, args: &HashMap<String, String>, fs: &mut AppFs) -> CommandResult {
            let Some(name) = args.get("name") else {
                return CommandResult::Failed("thiếu tên tệp".into());
            };
            let content = args.get("content").map(String::as_str).unwrap_or("");
            match fs.write_file(name, content) {
                Ok(saved_path) => CommandResult::Ok(format!("đã lưu {saved_path}")),
                Err(err) => CommandResult::Failed(err),
            }
        }
    }

    pub struct ReadFileCommand;
    impl BackendCommand for ReadFileCommand {
        fn name(&self) -> &str {
            "read_file"
        }
        fn required_capability(&self) -> Capability {
            Capability::ReadAppFile
        }
        fn run(&self, args: &HashMap<String, String>, fs: &mut AppFs) -> CommandResult {
            let Some(name) = args.get("name") else {
                return CommandResult::Failed("thiếu tên tệp".into());
            };
            match fs.read_file(name) {
                Ok(body) => CommandResult::Ok(body.to_string()),
                Err(err) => CommandResult::Failed(err),
            }
        }
    }

    pub struct ListFilesCommand;
    impl BackendCommand for ListFilesCommand {
        fn name(&self) -> &str {
            "list_files"
        }
        fn required_capability(&self) -> Capability {
            Capability::ListAppFiles
        }
        fn run(&self, _: &HashMap<String, String>, fs: &mut AppFs) -> CommandResult {
            CommandResult::Ok(fs.list_files().join("\n"))
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct IpcAuditEntry {
        pub window_id: String,
        pub command: String,
        pub allowed: bool,
        pub detail: String,
    }

    /// Cầu IPC kiểu Tauri 2.0: kiểm tra kích thước tải trọng, danh sách lệnh,
    /// quyền hạn theo cửa sổ (`Capability`), hộp cát `AppFs` và ghi nhật ký kiểm toán.
    pub struct IpcBridge {
        commands: Vec<Box<dyn BackendCommand>>,
        window_caps: HashMap<String, Vec<Capability>>,
        fs: AppFs,
        max_arg_bytes: usize,
        audit_log: Vec<IpcAuditEntry>,
    }

    impl Default for IpcBridge {
        fn default() -> Self {
            let mut window_caps = HashMap::new();
            window_caps.insert(
                "main".to_string(),
                vec![
                    Capability::ReadSystemInfo,
                    Capability::ReadAppFile,
                    Capability::WriteAppFile,
                    Capability::ListAppFiles,
                ],
            );
            Self {
                commands: Vec::new(),
                window_caps,
                fs: AppFs::default(),
                max_arg_bytes: 128 * 1024,
                audit_log: Vec::new(),
            }
        }
    }

    impl IpcBridge {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn register(mut self, command: Box<dyn BackendCommand>) -> Self {
            self.commands.push(command);
            self
        }

        pub fn with_window_caps(mut self, window_id: &str, caps: Vec<Capability>) -> Self {
            self.window_caps.insert(window_id.to_string(), caps);
            self
        }

        pub fn with_max_arg_bytes(mut self, limit: usize) -> Self {
            self.max_arg_bytes = limit;
            self
        }

        pub fn fs(&self) -> &AppFs {
            &self.fs
        }

        pub fn fs_mut(&mut self) -> &mut AppFs {
            &mut self.fs
        }

        pub fn audit_log(&self) -> &[IpcAuditEntry] {
            &self.audit_log
        }

        /// Điều phối mặc định từ cửa sổ chính `"main"`.
        pub fn invoke(&mut self, name: &str, args: HashMap<String, String>) -> CommandResult {
            self.invoke_from("main", name, args)
        }

        /// Điều phối lệnh có kiểm soát theo định danh cửa sổ (Tauri 2.0 Capabilities).
        pub fn invoke_from(
            &mut self,
            window_id: &str,
            name: &str,
            args: HashMap<String, String>,
        ) -> CommandResult {
            let payload_bytes: usize = args.iter().map(|(k, v)| k.len() + v.len()).sum();
            if payload_bytes > self.max_arg_bytes {
                let reason = format!(
                    "tải trọng IPC {payload_bytes}B vượt giới hạn {}B",
                    self.max_arg_bytes
                );
                self.audit_log.push(IpcAuditEntry {
                    window_id: window_id.to_string(),
                    command: name.to_string(),
                    allowed: false,
                    detail: reason.clone(),
                });
                return CommandResult::Failed(reason);
            }

            let Some(cmd) = self.commands.iter().find(|c| c.name() == name) else {
                let reason = format!("lệnh {name:?} không được đăng ký");
                self.audit_log.push(IpcAuditEntry {
                    window_id: window_id.to_string(),
                    command: name.to_string(),
                    allowed: false,
                    detail: reason.clone(),
                });
                return CommandResult::Failed(reason);
            };

            let required = cmd.required_capability();
            let permitted = self
                .window_caps
                .get(window_id)
                .is_some_and(|caps| caps.contains(&required));

            if !permitted {
                let reason = format!("cửa sổ {window_id:?} thiếu quyền {required:?}");
                self.audit_log.push(IpcAuditEntry {
                    window_id: window_id.to_string(),
                    command: name.to_string(),
                    allowed: false,
                    detail: reason.clone(),
                });
                return CommandResult::Failed(reason);
            }

            let result = cmd.run(&args, &mut self.fs);
            self.audit_log.push(IpcAuditEntry {
                window_id: window_id.to_string(),
                command: name.to_string(),
                allowed: true,
                detail: match &result {
                    CommandResult::Ok(_) => "ok".into(),
                    CommandResult::Failed(err) => format!("failed: {err}"),
                },
            });
            result
        }
    }
}

// ============================================================================
// 3. MÔ PHỎNG LẬP LỊCH & ẢO HÓA KHUNG NHÌN `gpui` (120 FPS Native GPU UI)
// ============================================================================

pub mod gpui_sim {
    use std::ops::Range;

    pub const BUDGET_120FPS_US: u32 = 8_333;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct EntityId(pub usize);

    /// Tính cửa sổ hiển thị O(1) cho danh sách hàng trăm nghìn dòng mà không cấp phát cây phần tử thừa.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct VirtualViewport {
        pub total_items: usize,
        pub row_height_px: f32,
        pub viewport_height_px: f32,
        pub overscan: usize,
    }

    impl VirtualViewport {
        pub fn new(
            total_items: usize,
            row_height_px: f32,
            viewport_height_px: f32,
            overscan: usize,
        ) -> Result<Self, String> {
            if !row_height_px.is_finite() || row_height_px <= 0.0 {
                return Err("chiều cao dòng phải hữu hạn và > 0".into());
            }
            if !viewport_height_px.is_finite() || viewport_height_px < 0.0 {
                return Err("chiều cao khung nhìn phải hữu hạn và >= 0".into());
            }
            Ok(Self {
                total_items,
                row_height_px,
                viewport_height_px,
                overscan,
            })
        }

        pub fn max_scroll_px(&self) -> f32 {
            let content_h = (self.total_items as f32) * self.row_height_px;
            (content_h - self.viewport_height_px).max(0.0)
        }

        pub fn visible_range(&self, scroll_offset_px: f32) -> Range<usize> {
            if self.total_items == 0 || self.viewport_height_px == 0.0 {
                return 0..0;
            }
            let clamped = if scroll_offset_px.is_finite() {
                scroll_offset_px.clamp(0.0, self.max_scroll_px())
            } else {
                0.0
            };
            let first = (clamped / self.row_height_px).floor() as usize;
            let visible_count = (self.viewport_height_px / self.row_height_px).ceil() as usize;
            let start = first.saturating_sub(self.overscan).min(self.total_items);
            let end = first
                .saturating_add(visible_count)
                .saturating_add(self.overscan)
                .min(self.total_items);
            start..end
        }
    }

    #[derive(Debug, Clone)]
    struct EntitySlot {
        label: String,
        dirty: bool,
        est_render_us: u32,
    }

    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct GpuiFrameStats {
        pub frames_rendered: usize,
        pub entity_renders: usize,
        pub notifications_received: usize,
        pub notifications_coalesced: usize,
        pub last_frame_us: u32,
        pub within_120fps_budget: bool,
    }

    /// Bộ lập lịch Entity kiểu `gpui`:
    /// gom nhiều lần gọi `cx.notify()` trên cùng thực thể trong một khung hình thành 1 lần vẽ lại duy nhất.
    #[derive(Debug, Default)]
    pub struct GpuiScheduler {
        entities: Vec<EntitySlot>,
        stats: GpuiFrameStats,
    }

    impl GpuiScheduler {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn spawn_entity(&mut self, label: &str, est_render_us: u32) -> EntityId {
            let id = EntityId(self.entities.len());
            self.entities.push(EntitySlot {
                label: label.to_string(),
                dirty: true, // vẽ lần đầu khi gắn vào cửa sổ
                est_render_us,
            });
            id
        }

        pub fn entity_label(&self, id: EntityId) -> Option<&str> {
            self.entities.get(id.0).map(|e| e.label.as_str())
        }

        /// Đánh dấu thực thể cần vẽ lại. Trả `true` nếu thực thể chuyển từ sạch sang bẩn.
        pub fn notify(&mut self, id: EntityId) -> bool {
            let Some(slot) = self.entities.get_mut(id.0) else {
                return false;
            };
            self.stats.notifications_received += 1;
            if slot.dirty {
                self.stats.notifications_coalesced += 1;
                false
            } else {
                slot.dirty = true;
                true
            }
        }

        pub fn dirty_count(&self) -> usize {
            self.entities.iter().filter(|e| e.dirty).count()
        }

        /// Chạy một nhịp VSync: chỉ `render()` đúng các thực thể đang `dirty`.
        pub fn flush_frame(&mut self) -> Option<GpuiFrameStats> {
            let mut rendered = 0usize;
            let mut frame_us = 0u32;
            for slot in &mut self.entities {
                if slot.dirty {
                    slot.dirty = false;
                    rendered += 1;
                    frame_us = frame_us.saturating_add(slot.est_render_us);
                }
            }
            if rendered == 0 {
                return None;
            }
            self.stats.frames_rendered += 1;
            self.stats.entity_renders += rendered;
            self.stats.last_frame_us = frame_us;
            self.stats.within_120fps_budget = frame_us <= BUDGET_120FPS_US;
            Some(self.stats)
        }

        pub fn stats(&self) -> GpuiFrameStats {
            self.stats
        }
    }
}

// ============================================================================
// 4. ĐƯỜNG ỐNG ĐỒ HỌA ĐA NỀN TẢNG `wgpu` (Surface, HiDPI & Command Validation)
// ============================================================================

pub mod wgpu_sim {
    use std::fmt;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum GraphicsBackend {
        Metal,
        Vulkan,
        Dx12,
        OpenGl,
        WebGpu,
    }

    impl GraphicsBackend {
        pub const fn name(self) -> &'static str {
            match self {
                Self::Metal => "Metal",
                Self::Vulkan => "Vulkan",
                Self::Dx12 => "DirectX 12",
                Self::OpenGl => "OpenGL",
                Self::WebGpu => "WebGPU",
            }
        }

        pub const fn min_uniform_alignment(self) -> u32 {
            256
        }

        pub fn native_for_os(os: &str) -> Self {
            match os {
                "macos" | "ios" => Self::Metal,
                "windows" => Self::Dx12,
                _ => Self::Vulkan,
            }
        }
    }

    /// Hệ số phóng đại HiDPI (macOS Retina = 2.0, Windows 150% = 1.5, chuẩn = 1.0).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct DpiScale(f32);

    impl DpiScale {
        pub fn new(factor: f32) -> Result<Self, String> {
            if !factor.is_finite() || !(0.5..=8.0).contains(&factor) {
                return Err(format!("hệ số DPI không hợp lệ: {factor}"));
            }
            Ok(Self(factor))
        }

        pub const fn factor(self) -> f32 {
            self.0
        }

        pub fn to_physical_size(self, logical_w: u32, logical_h: u32) -> (u32, u32) {
            let pw = ((logical_w as f32) * self.0).round() as u32;
            let ph = ((logical_h as f32) * self.0).round() as u32;
            (pw, ph)
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct SurfaceConfig {
        pub backend: GraphicsBackend,
        pub logical_width: u32,
        pub logical_height: u32,
        pub scale: DpiScale,
    }

    impl SurfaceConfig {
        pub fn physical_dimensions(&self) -> (u32, u32) {
            self.scale
                .to_physical_size(self.logical_width, self.logical_height)
        }

        pub fn validate(&self) -> Result<(u32, u32), PipelineError> {
            let (pw, ph) = self.physical_dimensions();
            if pw == 0 || ph == 0 {
                return Err(PipelineError::ZeroSizedSurface {
                    physical_w: pw,
                    physical_h: ph,
                });
            }
            Ok((pw, ph))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ColorRgba {
        pub r: f32,
        pub g: f32,
        pub b: f32,
        pub a: f32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub enum RenderCommand {
        BeginRenderPass {
            clear: ColorRgba,
        },
        SetPipeline {
            label: String,
        },
        BindUniform {
            offset: u32,
            size: u32,
        },
        Draw {
            vertex_count: u32,
            instance_count: u32,
        },
        EndRenderPass,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PipelineError {
        SurfaceNotConfigured,
        ZeroSizedSurface { physical_w: u32, physical_h: u32 },
        UnalignedUniform { offset: u32, required_align: u32 },
        NoActiveRenderPass { cmd: &'static str },
        MissingPipelineBeforeDraw,
        NestedRenderPass,
        UnclosedRenderPass,
        EmptySubmission,
    }

    impl fmt::Display for PipelineError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::SurfaceNotConfigured => write!(f, "bề mặt GPU chưa được cấu hình"),
                Self::ZeroSizedSurface {
                    physical_w,
                    physical_h,
                } => {
                    write!(
                        f,
                        "kích thước bề mặt vật lý bằng 0 ({physical_w}x{physical_h}), bỏ qua để tránh panic"
                    )
                }
                Self::UnalignedUniform {
                    offset,
                    required_align,
                } => {
                    write!(
                        f,
                        "độ lệch uniform {offset} không chia hết cho bội số căn chỉnh {required_align}"
                    )
                }
                Self::NoActiveRenderPass { cmd } => {
                    write!(f, "lệnh `{cmd}` phải nằm bên trong BeginRenderPass")
                }
                Self::MissingPipelineBeforeDraw => {
                    write!(f, "gọi Draw trước khi SetPipeline")
                }
                Self::NestedRenderPass => write!(f, "không thể lồng hai RenderPass"),
                Self::UnclosedRenderPass => write!(f, "thiếu EndRenderPass trước khi submit"),
                Self::EmptySubmission => write!(f, "hàng đợi lệnh GPU rỗng"),
            }
        }
    }

    impl std::error::Error for PipelineError {}

    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct RenderFrameStats {
        pub frames_presented: usize,
        pub draw_calls: usize,
        pub vertices_submitted: u64,
        pub surface_reconfigurations: usize,
        pub physical_width: u32,
        pub physical_height: u32,
    }

    /// Bộ kiểm chứng & mô phỏng hàng đợi lệnh `wgpu`:
    /// bảo vệ mọi bất biến WebGPU trước khi đẩy lệnh sang driver Metal/Vulkan/DX12.
    #[derive(Debug, Default)]
    pub struct WgpuPipelineSim {
        surface: Option<SurfaceConfig>,
        stats: RenderFrameStats,
    }

    impl WgpuPipelineSim {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn configure_surface(
            &mut self,
            cfg: SurfaceConfig,
        ) -> Result<(u32, u32), PipelineError> {
            let (pw, ph) = cfg.validate()?;
            self.surface = Some(cfg);
            self.stats.surface_reconfigurations += 1;
            self.stats.physical_width = pw;
            self.stats.physical_height = ph;
            Ok((pw, ph))
        }

        pub fn submit_frame(
            &mut self,
            commands: &[RenderCommand],
        ) -> Result<RenderFrameStats, PipelineError> {
            let Some(cfg) = &self.surface else {
                return Err(PipelineError::SurfaceNotConfigured);
            };
            cfg.validate()?;
            if commands.is_empty() {
                return Err(PipelineError::EmptySubmission);
            }

            let align = cfg.backend.min_uniform_alignment();
            let mut in_pass = false;
            let mut has_pipeline = false;
            let mut frame_draws = 0usize;
            let mut frame_vertices = 0u64;

            for cmd in commands {
                match cmd {
                    RenderCommand::BeginRenderPass { .. } => {
                        if in_pass {
                            return Err(PipelineError::NestedRenderPass);
                        }
                        in_pass = true;
                        has_pipeline = false;
                    }
                    RenderCommand::SetPipeline { .. } => {
                        if !in_pass {
                            return Err(PipelineError::NoActiveRenderPass { cmd: "SetPipeline" });
                        }
                        has_pipeline = true;
                    }
                    RenderCommand::BindUniform { offset, size: _ } => {
                        if !in_pass {
                            return Err(PipelineError::NoActiveRenderPass { cmd: "BindUniform" });
                        }
                        if offset % align != 0 {
                            return Err(PipelineError::UnalignedUniform {
                                offset: *offset,
                                required_align: align,
                            });
                        }
                    }
                    RenderCommand::Draw {
                        vertex_count,
                        instance_count,
                    } => {
                        if !in_pass {
                            return Err(PipelineError::NoActiveRenderPass { cmd: "Draw" });
                        }
                        if !has_pipeline {
                            return Err(PipelineError::MissingPipelineBeforeDraw);
                        }
                        frame_draws += 1;
                        frame_vertices += u64::from(*vertex_count) * u64::from(*instance_count);
                    }
                    RenderCommand::EndRenderPass => {
                        if !in_pass {
                            return Err(PipelineError::NoActiveRenderPass {
                                cmd: "EndRenderPass",
                            });
                        }
                        in_pass = false;
                    }
                }
            }

            if in_pass {
                return Err(PipelineError::UnclosedRenderPass);
            }

            self.stats.frames_presented += 1;
            self.stats.draw_calls += frame_draws;
            self.stats.vertices_submitted += frame_vertices;
            Ok(self.stats)
        }

        pub fn stats(&self) -> &RenderFrameStats {
            &self.stats
        }
    }
}

// ============================================================================
// 5. VỎ ỨNG DỤNG ĐA NỀN TẢNG (Pure Core + Imperative Shell Integration)
// ============================================================================

pub mod portable_app {
    use std::collections::HashMap;

    use crate::core_elm::{Effect, HistoryStore, Message};
    use crate::gpui_sim::{EntityId, GpuiScheduler, VirtualViewport};
    use crate::ipc::{
        Capability, CommandResult, IpcBridge, ListFilesCommand, ReadFileCommand, SaveFileCommand,
        SystemInfoCommand,
    };
    use crate::wgpu_sim::{
        ColorRgba, DpiScale, GraphicsBackend, PipelineError, RenderCommand, SurfaceConfig,
        WgpuPipelineSim,
    };

    /// Hợp nhất toàn bộ kiến trúc Chương 63:
    /// Một lõi `HistoryStore` (Elm) điều khiển đồng thời cầu IPC Tauri 2,
    /// bộ lập lịch `gpui` và đường ống kết xuất `wgpu`.
    pub struct DesktopAppShell {
        pub history: HistoryStore,
        pub bridge: IpcBridge,
        pub scheduler: GpuiScheduler,
        pub list_entity: EntityId,
        pub gpu: WgpuPipelineSim,
    }

    impl DesktopAppShell {
        pub fn new(backend: GraphicsBackend, scale: DpiScale) -> Result<Self, PipelineError> {
            let bridge = IpcBridge::new()
                .register(Box::new(SystemInfoCommand))
                .register(Box::new(SaveFileCommand))
                .register(Box::new(ReadFileCommand))
                .register(Box::new(ListFilesCommand))
                .with_window_caps("preview_untrusted", vec![Capability::ReadSystemInfo]);

            let mut scheduler = GpuiScheduler::new();
            let list_entity = scheduler.spawn_entity("task_list_view", 420);

            let mut gpu = WgpuPipelineSim::new();
            gpu.configure_surface(SurfaceConfig {
                backend,
                logical_width: 1280,
                logical_height: 800,
                scale,
            })?;

            Ok(Self {
                history: HistoryStore::new(64),
                bridge,
                scheduler,
                list_entity,
                gpu,
            })
        }

        pub fn dispatch_ui_message(&mut self, msg: Message) -> Vec<Effect> {
            let effects = self.history.dispatch(msg);
            self.scheduler.notify(self.list_entity);
            for eff in &effects {
                if matches!(eff, Effect::PersistSnapshot { .. }) {
                    let wire = self.history.current().to_wire_lines();
                    let mut args = HashMap::new();
                    args.insert("name".into(), "snapshots/tasks.db".into());
                    args.insert("content".into(), wire);
                    let _ = self.bridge.invoke_from("main", "save_file", args);
                }
            }
            effects
        }

        pub fn undo_and_sync(&mut self) -> bool {
            if !self.history.undo() {
                return false;
            }
            self.scheduler.notify(self.list_entity);
            let mut args = HashMap::new();
            args.insert("name".into(), "snapshots/tasks.db".into());
            args.insert("content".into(), self.history.current().to_wire_lines());
            matches!(
                self.bridge.invoke_from("main", "save_file", args),
                CommandResult::Ok(_)
            )
        }

        pub fn render_frame(
            &mut self,
            viewport_height_px: f32,
            scroll_offset_px: f32,
        ) -> Result<usize, PipelineError> {
            let visible_total = self.history.current().visible().len();
            let viewport = VirtualViewport::new(visible_total, 28.0, viewport_height_px, 2)
                .unwrap_or(VirtualViewport {
                    total_items: visible_total,
                    row_height_px: 28.0,
                    viewport_height_px: 280.0,
                    overscan: 2,
                });
            let range = viewport.visible_range(scroll_offset_px);
            let drawn = range.len();

            if self.scheduler.flush_frame().is_some() {
                let mut cmds = vec![
                    RenderCommand::BeginRenderPass {
                        clear: ColorRgba {
                            r: 0.08,
                            g: 0.09,
                            b: 0.12,
                            a: 1.0,
                        },
                    },
                    RenderCommand::SetPipeline {
                        label: "ui_quad_pipeline".into(),
                    },
                    RenderCommand::BindUniform {
                        offset: 256,
                        size: 64,
                    },
                ];
                if drawn > 0 {
                    cmds.push(RenderCommand::Draw {
                        vertex_count: 6,
                        instance_count: drawn as u32,
                    });
                }
                cmds.push(RenderCommand::EndRenderPass);
                self.gpu.submit_frame(&cmds)?;
            }

            Ok(drawn)
        }
    }
}

fn args(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn main() {
    println!("════════════════════════════════════════════════════════════════════════════");
    println!("   CHƯƠNG 63: ỨNG DỤNG DESKTOP & ĐA NỀN TẢNG (TAURI 2.0 · GPUI · WGPU)      ");
    println!("════════════════════════════════════════════════════════════════════════════");

    // 1. Khởi tạo vỏ ứng dụng đa nền tảng với backend gốc của hệ điều hành hiện hành
    let native_backend = GraphicsBackend::native_for_os(std::env::consts::OS);
    let scale = DpiScale::new(2.0).expect("scale 2.0 hợp lệ");
    let mut app = DesktopAppShell::new(native_backend, scale).expect("khởi tạo shell thành công");

    println!("\n1. KIẾN TRÚC ELM + HIỆU ỨNG THUẦN TÚY + UNDO/REDO:");
    let effs = app.dispatch_ui_message(Message::AddTask("Thiết kế lõi thuần túy".into()));
    let _ = app.dispatch_ui_message(Message::AddTask("Bọc cầu IPC Tauri 2.0".into()));
    let _ = app.dispatch_ui_message(Message::AddTask("Tối ưu render 120 FPS".into()));
    let _ = app.dispatch_ui_message(Message::Toggle(1));
    println!("   Số hiệu ứng phát sinh ở bước #1: {}", effs.len());
    println!(
        "   Tổng việc: {}, chưa xong: {}, có thể undo: {}, redo: {}",
        app.history.current().tasks.len(),
        app.history.current().pending_count(),
        app.history.can_undo(),
        app.history.can_redo()
    );
    app.undo_and_sync();
    println!(
        "   Sau Undo -> chưa xong: {}, có thể redo: {}",
        app.history.current().pending_count(),
        app.history.can_redo()
    );
    app.history.redo();
    let _ = app.dispatch_ui_message(Message::SetFilter(Filter::Active));
    println!(
        "   Lọc 'Active': {:?}, số sự kiện đã ghi journal: {}",
        app.history
            .current()
            .visible()
            .iter()
            .map(|t| &t.title)
            .collect::<Vec<_>>(),
        app.history.journal().len()
    );

    // 2. Cầu IPC Tauri 2.0: Capabilities ACL, Path Traversal, Symlink & Read/List
    println!("\n2. CẦU IPC TAURI 2.0 & PHÒNG THỦ HỘP CÁT:");
    println!(
        "   main -> system_info: {:?}",
        app.bridge.invoke("system_info", HashMap::new())
    );
    println!(
        "   preview_untrusted -> save_file (bị chặn ACL): {:?}",
        app.bridge.invoke_from(
            "preview_untrusted",
            "save_file",
            args(&[("name", "hack.txt"), ("content", "x")])
        )
    );
    println!(
        "   main -> save_file('../../etc/passwd'): {:?}",
        app.bridge.invoke(
            "save_file",
            args(&[("name", "../../etc/passwd"), ("content", "x")])
        )
    );
    println!(
        "   main -> read_file('snapshots/tasks.db'): {:?}",
        app.bridge
            .invoke("read_file", args(&[("name", "snapshots/tasks.db")]))
    );
    println!(
        "   main -> list_files: {:?}",
        app.bridge.invoke("list_files", HashMap::new())
    );
    println!(
        "   Tổng byte hộp cát: {}B, số mục kiểm toán IPC: {}",
        app.bridge.fs().total_bytes(),
        app.bridge.audit_log().len()
    );

    // 3. Lập lịch gpui (coalescing + O(1) viewport) & đường ống wgpu
    println!(
        "\n3. GPUI SCHEDULER (120 FPS) & ĐƯỜNG ỐNG WGPU ({}):",
        native_backend.name()
    );
    app.scheduler.notify(app.list_entity);
    app.scheduler.notify(app.list_entity);
    let drawn = app
        .render_frame(600.0, 0.0)
        .expect("submit khung hình GPU hợp lệ");
    let big_viewport =
        VirtualViewport::new(100_000, 24.0, 720.0, 3).expect("viewport 100k dòng hợp lệ");
    let visible_slice = big_viewport.visible_range(240_000.0);
    println!(
        "   Thực thể `{}` vẽ {} dòng thật | VirtualViewport 100k dòng chỉ dựng {:?} ({} dòng)",
        app.scheduler
            .entity_label(app.list_entity)
            .unwrap_or("unknown"),
        drawn,
        visible_slice,
        visible_slice.len()
    );
    println!(
        "   Thống kê gpui: {:?} | Thống kê wgpu: {:?}",
        app.scheduler.stats(),
        app.gpu.stats()
    );

    // Minh họa lỗi zero-sized surface khi thu nhỏ cửa sổ trên Windows
    let minimized = SurfaceConfig {
        backend: GraphicsBackend::Dx12,
        logical_width: 0,
        logical_height: 0,
        scale,
    };
    println!(
        "   Chặn bề mặt 0x0 khi thu nhỏ cửa sổ: {:?}",
        minimized.validate()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn add_task_increments_id_and_emits_effects() {
        let (m, eff1) = Model::new().update_with_effects(Message::AddTask("  A  ".into()));
        let (m, eff2) = m.update_with_effects(Message::AddTask("B".into()));
        assert_eq!(m.tasks.len(), 2);
        assert_eq!(m.tasks[0].id, 1);
        assert_eq!(m.tasks[0].title, "A");
        assert_eq!(m.tasks[1].id, 2);
        assert!(matches!(
            eff1.as_slice(),
            [
                Effect::AuditAction {
                    action: "add_task",
                    task_id: Some(1)
                },
                Effect::PersistSnapshot {
                    total_tasks: 1,
                    pending_tasks: 1
                }
            ]
        ));
        assert!(matches!(
            eff2.as_slice(),
            [
                Effect::AuditAction {
                    action: "add_task",
                    task_id: Some(2)
                },
                Effect::PersistSnapshot {
                    total_tasks: 2,
                    pending_tasks: 2
                }
            ]
        ));
    }

    #[test]
    fn empty_title_is_ignored_without_persist_effect() {
        let (m, eff) = Model::new().update_with_effects(Message::AddTask("   \t ".into()));
        assert!(m.tasks.is_empty());
        assert_eq!(m.next_id, 1);
        assert!(matches!(eff.as_slice(), [Effect::NotifyStatus(_)]));
    }

    #[test]
    fn toggle_remove_and_clear_completed_invariants() {
        let m = Model::new()
            .update(Message::AddTask("A".into()))
            .update(Message::AddTask("B".into()))
            .update(Message::AddTask("C".into()))
            .update(Message::Toggle(1))
            .update(Message::Toggle(3));
        assert_eq!(m.pending_count(), 1);

        let m2 = m.clone().update(Message::Remove(2));
        assert_eq!(m2.tasks.len(), 2);

        let m3 = m.update(Message::ClearCompleted);
        assert_eq!(m3.tasks.len(), 1);
        assert_eq!(m3.tasks[0].title, "B");
        assert_eq!(m3.next_id, 4); // ID không bao giờ cấp lại sau khi xóa
    }

    #[test]
    fn filter_shows_correct_items() {
        let m = Model::new()
            .update(Message::AddTask("A".into()))
            .update(Message::AddTask("B".into()))
            .update(Message::Toggle(1));
        let count = |f| m.clone().update(Message::SetFilter(f)).visible().len();
        assert_eq!(count(Filter::All), 2);
        assert_eq!(count(Filter::Completed), 1);
        assert_eq!(count(Filter::Active), 1);
    }

    #[test]
    fn pure_update_enables_deterministic_replay() {
        let journal = vec![
            Message::AddTask("X".into()),
            Message::AddTask("Y".into()),
            Message::Toggle(1),
            Message::SetFilter(Filter::Active),
        ];
        assert_eq!(Model::replay(&journal), Model::replay(&journal));
        assert_eq!(Model::replay(&journal).visible().len(), 1);
    }

    #[test]
    fn wire_roundtrip_preserves_special_characters_and_rejects_corrupt_data() {
        let m = Model::new()
            .update(Message::AddTask("Mục | chứa \\ ký tự\nđặc biệt".into()))
            .update(Message::AddTask("Bình thường".into()))
            .update(Message::Toggle(1))
            .update(Message::SetFilter(Filter::Active));

        let wire = m.to_wire_lines();
        let parsed = Model::from_wire_lines(&wire).expect("roundtrip hợp lệ");
        assert_eq!(parsed, m);

        // Sai bất biến `id >= next_id` bị từ chối
        let bad_id = "META|1|all\nTASK|1|0|X\n";
        assert!(Model::from_wire_lines(bad_id).is_err());

        // Trùng ID bị từ chối
        let dup_id = "META|5|all\nTASK|2|0|A\nTASK|2|1|B\n";
        assert!(Model::from_wire_lines(dup_id).is_err());
    }

    #[test]
    fn history_store_undo_redo_truncates_stale_branch_and_respects_bound() {
        let mut h = HistoryStore::new(3);
        h.dispatch(Message::AddTask("1".into()));
        h.dispatch(Message::AddTask("2".into()));
        h.dispatch(Message::AddTask("".into())); // no-op không làm rác stack undo
        assert_eq!(h.snapshot_count(), 3); // [init, 1, 2]

        assert!(h.undo());
        assert_eq!(h.current().tasks.len(), 1);
        assert!(h.can_redo());

        // Thao tác mới sau undo phải cắt bỏ nhánh redo cũ ("2")
        h.dispatch(Message::AddTask("3".into()));
        assert!(!h.redo());
        assert_eq!(h.current().tasks[1].title, "3");

        // Đẩy quá giới hạn 3 snapshot -> tự cắt snapshot cũ nhất nhưng cursor vẫn hợp lệ
        h.dispatch(Message::AddTask("4".into()));
        h.dispatch(Message::AddTask("5".into()));
        assert_eq!(h.snapshot_count(), 3);
        assert_eq!(h.current().tasks.len(), 4);
        assert!(h.undo());
        assert!(h.undo());
        assert!(!h.undo());
    }

    #[test]
    fn ipc_dispatches_and_enforces_window_capabilities() {
        let mut bridge = IpcBridge::new()
            .register(Box::new(SystemInfoCommand))
            .register(Box::new(SaveFileCommand))
            .register(Box::new(ReadFileCommand))
            .with_window_caps("untrusted_preview", vec![Capability::ReadSystemInfo]);

        assert!(matches!(
            bridge.invoke("system_info", HashMap::new()),
            CommandResult::Ok(_)
        ));
        assert!(matches!(
            bridge.invoke("no_such_command", HashMap::new()),
            CommandResult::Failed(_)
        ));

        // Cửa sổ phụ chỉ đọc được system_info, không thể save_file hay read_file!
        assert!(matches!(
            bridge.invoke_from("untrusted_preview", "system_info", HashMap::new()),
            CommandResult::Ok(_)
        ));
        let denied = bridge.invoke_from(
            "untrusted_preview",
            "save_file",
            args(&[("name", "a.txt"), ("content", "hi")]),
        );
        assert!(matches!(denied, CommandResult::Failed(ref msg) if msg.contains("thiếu quyền")));
        assert!(
            bridge
                .audit_log()
                .iter()
                .any(|e| !e.allowed && e.window_id == "untrusted_preview")
        );
    }

    #[test]
    fn ipc_blocks_path_traversal_and_cross_platform_prefixes() {
        let mut bridge = IpcBridge::new().register(Box::new(SaveFileCommand));
        let mut save = |name: &str| bridge.invoke("save_file", args(&[("name", name)]));
        assert!(matches!(save("note.txt"), CommandResult::Ok(_)));
        assert!(matches!(save("notes/2024/a.txt"), CommandResult::Ok(_)));

        for bad in [
            "../../../etc/passwd",
            "notes/../../secret",
            "/etc/passwd",
            "..\\..\\windows\\system32",
            "C:\\Users\\secret.txt",
            "C:relative_drive.txt",
            "./",
            ".",
            "",
            "a\0b",
        ] {
            assert!(
                matches!(save(bad), CommandResult::Failed(_)),
                "phải chặn {bad:?}"
            );
        }
    }

    #[test]
    fn safe_path_normalizes_harmless_slashes() {
        assert_eq!(safe_relative_path("a//b"), Some(PathBuf::from("a/b")));
        assert_eq!(safe_relative_path("a/b/"), Some(PathBuf::from("a/b")));
    }

    #[test]
    fn app_fs_blocks_symlink_escape_and_symlink_loop() {
        let mut fs = AppFs::new(1024, 4096);
        fs.register_symlink("escape", "../../etc/passwd").unwrap();
        fs.register_symlink("abs_escape", "/etc/shadow").unwrap();
        fs.register_symlink("ok_link", "nested/real.txt").unwrap();
        fs.register_symlink("loop_a", "loop_b").unwrap();
        fs.register_symlink("loop_b", "loop_a").unwrap();

        assert!(fs.write_file("escape", "pwn").is_err());
        assert!(fs.write_file("abs_escape/sub", "pwn").is_err());
        assert!(fs.write_file("loop_a", "loop").is_err());

        // Symlink nội bộ hợp lệ trỏ về `nested/real.txt` bên trong app_data
        assert_eq!(
            fs.write_file("ok_link", "xin chào").as_deref(),
            Ok("app_data/nested/real.txt")
        );
        assert_eq!(fs.read_file("nested/real.txt"), Ok("xin chào"));
    }

    #[test]
    fn app_fs_and_ipc_enforce_size_quotas() {
        let mut fs = AppFs::new(10, 15);
        assert!(fs.write_file("a.txt", "123456").is_ok());
        assert!(fs.write_file("b.txt", "12345678901").is_err()); // > 10B per-file
        assert!(fs.write_file("b.txt", "1234567890").is_err()); // 6 + 10 = 16 > 15B total
        // Ghi đè tệp cũ được trừ dung lượng cũ trước khi kiểm tra tổng
        assert!(fs.write_file("a.txt", "1234567890").is_ok());

        let mut bridge = IpcBridge::new()
            .register(Box::new(SaveFileCommand))
            .with_max_arg_bytes(20);
        let huge = bridge.invoke(
            "save_file",
            args(&[("name", "x.txt"), ("content", "01234567890123456789")]),
        );
        assert!(matches!(huge, CommandResult::Failed(ref m) if m.contains("vượt giới hạn")));
    }

    #[test]
    fn ipc_read_and_list_commands_work_inside_sandbox() {
        let mut bridge = IpcBridge::new()
            .register(Box::new(SaveFileCommand))
            .register(Box::new(ReadFileCommand))
            .register(Box::new(ListFilesCommand));
        assert_eq!(
            bridge.invoke(
                "save_file",
                args(&[("name", "docs/readme.md"), ("content", "# Hello")])
            ),
            CommandResult::Ok("đã lưu app_data/docs/readme.md".into())
        );
        assert_eq!(
            bridge.invoke("read_file", args(&[("name", "docs/readme.md")])),
            CommandResult::Ok("# Hello".into())
        );
        assert_eq!(
            bridge.invoke("list_files", HashMap::new()),
            CommandResult::Ok("docs/readme.md".into())
        );
    }

    #[test]
    fn gpui_scheduler_coalesces_multiple_notifications_per_frame() {
        let mut sched = GpuiScheduler::new();
        let e1 = sched.spawn_entity("editor", 2_000);
        let e2 = sched.spawn_entity("sidebar", 500);

        let first = sched.flush_frame().expect("khung đầu phải vẽ");
        assert_eq!(first.entity_renders, 2);
        assert!(first.within_120fps_budget);
        assert_eq!(sched.dirty_count(), 0);

        // Gõ 4 ký tự liên tiếp trước VSync -> chỉ tính 1 lần render cho `editor`
        assert!(sched.notify(e1));
        assert!(!sched.notify(e1));
        assert!(!sched.notify(e1));
        assert!(!sched.notify(e1));
        let second = sched.flush_frame().expect("khung hai chỉ vẽ editor");
        assert_eq!(second.entity_renders, 3); // 2 + 1 (sidebar không bẩn!)
        assert_eq!(second.notifications_received, 4);
        assert_eq!(second.notifications_coalesced, 3);
        assert!(sched.flush_frame().is_none()); // không bẩn -> 0 frame thừa
        assert_eq!(sched.entity_label(e2), Some("sidebar"));
    }

    #[test]
    fn gpui_scheduler_detects_over_120fps_budget() {
        let mut sched = GpuiScheduler::new();
        let heavy = sched.spawn_entity("unvirtualized_dom", 12_000);
        let stats = sched.flush_frame().unwrap();
        assert!(!stats.within_120fps_budget);
        assert!(sched.notify(heavy));
    }

    #[test]
    fn virtual_viewport_computes_o1_window_for_100k_lines() {
        let vp = VirtualViewport::new(100_000, 20.0, 600.0, 2).unwrap();
        assert_eq!(vp.visible_range(0.0), 0..32);
        assert_eq!(vp.visible_range(10_000.0), 498..532);
        // Cuộn vượt quá đáy hoặc âm hoặc NaN vẫn an toàn trong biên
        assert_eq!(vp.visible_range(-500.0), 0..32);
        assert_eq!(vp.visible_range(f32::NAN), 0..32);
        let at_bottom = vp.visible_range(99_999_999.0);
        assert_eq!(at_bottom.end, 100_000);
        assert!(at_bottom.len() <= 34);
    }

    #[test]
    fn virtual_viewport_rejects_invalid_dimensions() {
        assert!(VirtualViewport::new(10, 0.0, 100.0, 0).is_err());
        assert!(VirtualViewport::new(10, -5.0, 100.0, 0).is_err());
        assert!(VirtualViewport::new(10, 20.0, f32::INFINITY, 0).is_err());
        let empty = VirtualViewport::new(0, 20.0, 600.0, 2).unwrap();
        assert_eq!(empty.visible_range(100.0), 0..0);
    }

    #[test]
    fn wgpu_dpi_scaling_and_zero_size_minimize_guard() {
        assert!(DpiScale::new(0.0).is_err());
        assert!(DpiScale::new(f32::NAN).is_err());
        let retina = DpiScale::new(2.0).unwrap();
        assert_eq!(retina.factor(), 2.0);
        let frac = DpiScale::new(1.5).unwrap();
        assert_eq!(frac.to_physical_size(1001, 500), (1502, 750));

        let minimized = SurfaceConfig {
            backend: GraphicsBackend::Dx12,
            logical_width: 0,
            logical_height: 800,
            scale: retina,
        };
        assert_eq!(
            minimized.validate(),
            Err(PipelineError::ZeroSizedSurface {
                physical_w: 0,
                physical_h: 1600
            })
        );
    }

    #[test]
    fn wgpu_pipeline_validates_render_pass_state_and_uniform_alignment() {
        let mut gpu = WgpuPipelineSim::new();
        assert_eq!(
            gpu.submit_frame(&[RenderCommand::EndRenderPass]),
            Err(PipelineError::SurfaceNotConfigured)
        );
        gpu.configure_surface(SurfaceConfig {
            backend: GraphicsBackend::native_for_os("macos"),
            logical_width: 800,
            logical_height: 600,
            scale: DpiScale::new(2.0).unwrap(),
        })
        .unwrap();

        // Lệch alignment uniform (không chia hết cho 256)
        let unaligned = [
            RenderCommand::BeginRenderPass {
                clear: ColorRgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                },
            },
            RenderCommand::SetPipeline { label: "p".into() },
            RenderCommand::BindUniform {
                offset: 128,
                size: 64,
            },
            RenderCommand::EndRenderPass,
        ];
        assert_eq!(
            gpu.submit_frame(&unaligned),
            Err(PipelineError::UnalignedUniform {
                offset: 128,
                required_align: 256
            })
        );

        // Draw trước khi SetPipeline
        let missing_pipe = [
            RenderCommand::BeginRenderPass {
                clear: ColorRgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                },
            },
            RenderCommand::Draw {
                vertex_count: 3,
                instance_count: 1,
            },
            RenderCommand::EndRenderPass,
        ];
        assert_eq!(
            gpu.submit_frame(&missing_pipe),
            Err(PipelineError::MissingPipelineBeforeDraw)
        );

        // Thiếu EndRenderPass
        let unclosed = [RenderCommand::BeginRenderPass {
            clear: ColorRgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
        }];
        assert_eq!(
            gpu.submit_frame(&unclosed),
            Err(PipelineError::UnclosedRenderPass)
        );
    }

    #[test]
    fn desktop_app_shell_integrates_elm_ipc_gpui_and_wgpu() {
        let mut app = DesktopAppShell::new(GraphicsBackend::Vulkan, DpiScale::new(1.5).unwrap())
            .expect("tạo shell thành công");
        app.dispatch_ui_message(Message::AddTask("Task 1".into()));
        app.dispatch_ui_message(Message::AddTask("Task 2".into()));
        let drawn = app.render_frame(400.0, 0.0).unwrap();
        assert_eq!(drawn, 2);
        assert_eq!(app.gpu.stats().frames_presented, 1);
        assert_eq!(app.gpu.stats().vertices_submitted, 12); // 6 đỉnh * 2 instance

        // Snapshot đã lưu vào hộp cát và phục hồi được nguyên vẹn
        let saved = match app
            .bridge
            .invoke("read_file", args(&[("name", "snapshots/tasks.db")]))
        {
            CommandResult::Ok(s) => s,
            other => panic!("kỳ vọng đọc được snapshot, nhận {other:?}"),
        };
        assert_eq!(
            &Model::from_wire_lines(&saved).unwrap(),
            app.history.current()
        );

        // Undo đồng bộ lại hộp cát và đánh dấu render lại
        assert!(app.undo_and_sync());
        let drawn_after_undo = app.render_frame(400.0, 0.0).unwrap();
        assert_eq!(drawn_after_undo, 1);
        assert_eq!(app.gpu.stats().frames_presented, 2);
    }

    #[test]
    fn elm_missing_ids_and_noop_clear_do_not_pollute_history() {
        let mut h = HistoryStore::new(16);
        h.dispatch(Message::AddTask("Duy nhất".into()));
        assert_eq!(h.snapshot_count(), 2);

        let e1 = h.dispatch(Message::Toggle(999));
        let e2 = h.dispatch(Message::Remove(999));
        let e3 = h.dispatch(Message::ClearCompleted);
        assert!(matches!(e1.as_slice(), [Effect::NotifyStatus(_)]));
        assert!(matches!(e2.as_slice(), [Effect::NotifyStatus(_)]));
        assert!(matches!(e3.as_slice(), [Effect::NotifyStatus(_)]));
        assert_eq!(h.snapshot_count(), 2);
    }

    #[test]
    fn wire_parser_rejects_malformed_records_and_escapes() {
        assert!(Model::from_wire_lines("").is_err());
        assert!(Model::from_wire_lines("BAD|1|all\n").is_err());
        assert!(Model::from_wire_lines("META|2|invalid_filter\n").is_err());
        assert!(Model::from_wire_lines("META|2|all\nTASK|1|2|bad_flag\n").is_err());
        assert!(Model::from_wire_lines("META|2|all\nTASK|1|0|bad\\xescape\n").is_err());
        assert!(Model::from_wire_lines("META|2|all\nTASK|1|0|   \n").is_err());
    }

    #[test]
    fn ipc_rejects_unregistered_window_and_missing_file_arguments() {
        let mut bridge = IpcBridge::new()
            .register(Box::new(SystemInfoCommand))
            .register(Box::new(SaveFileCommand))
            .register(Box::new(ReadFileCommand));

        let res = bridge.invoke_from("unknown_popup", "system_info", HashMap::new());
        assert!(matches!(res, CommandResult::Failed(ref msg) if msg.contains("thiếu quyền")));

        assert!(matches!(
            bridge.invoke("save_file", HashMap::new()),
            CommandResult::Failed(ref msg) if msg.contains("thiếu tên tệp")
        ));
        assert!(matches!(
            bridge.invoke("read_file", HashMap::new()),
            CommandResult::Failed(ref msg) if msg.contains("thiếu tên tệp")
        ));
    }

    #[test]
    fn wgpu_pipeline_rejects_empty_nested_and_out_of_pass_commands() {
        let mut gpu = WgpuPipelineSim::new();
        gpu.configure_surface(SurfaceConfig {
            backend: GraphicsBackend::Vulkan,
            logical_width: 640,
            logical_height: 480,
            scale: DpiScale::new(1.0).unwrap(),
        })
        .unwrap();

        assert_eq!(gpu.submit_frame(&[]), Err(PipelineError::EmptySubmission));
        assert_eq!(
            gpu.submit_frame(&[RenderCommand::Draw {
                vertex_count: 3,
                instance_count: 1
            }]),
            Err(PipelineError::NoActiveRenderPass { cmd: "Draw" })
        );
        let nested = [
            RenderCommand::BeginRenderPass {
                clear: ColorRgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                },
            },
            RenderCommand::BeginRenderPass {
                clear: ColorRgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                },
            },
        ];
        assert_eq!(
            gpu.submit_frame(&nested),
            Err(PipelineError::NestedRenderPass)
        );
    }

    #[cfg(all(test, unix))]
    #[test]
    fn unix_root_paths_and_symlink_targets_are_rejected_by_ipc_sandbox() {
        // Trên POSIX, `/etc/passwd` mang Component::RootDir và không được lọt qua cầu IPC.
        assert_eq!(safe_relative_path("/etc/passwd"), None);
        assert_eq!(safe_relative_path("/tmp/sub"), None);
        let mut fs = AppFs::default();
        fs.register_symlink("posix_link", "/var/log/syslog")
            .unwrap();
        assert!(fs.read_file("posix_link").is_err());
    }
}
