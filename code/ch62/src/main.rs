//! Chương 62 — Phát triển Frontend với Rust & WebAssembly:
//! Động cơ phản ứng mịn push-pull (Leptos/SolidJS), Virtual DOM + Keyed Diff (React/Yew/Dioxus),
//! mô phỏng DOM thật kèm kiểm chứng bản vá, bảo mật XSS đa ngữ cảnh, và cầu nối ABI WASM↔JS.
//! Lõi thuần `std` (Rust 2024), tất định, không dùng `unsafe`, kiểm thử đầy đủ.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

pub use dom::{DomMetrics, DomNode, DomSimulator, DomText, bind_text};
pub use error::FrontendError;
pub use reactive::{Effect, Memo, ReactiveRead, ReactiveStats, Runtime, Signal};
pub use security::{
    SafeHtml, escape_html_text, validate_attr_name, validate_tag_name, validate_url_attr,
};
pub use vdom::{CounterState, Patch, TodoItem, VirtualNode, counter_view, diff, todo_view};
pub use wasm_abi::{AbiMetrics, AbiOp, JsHandle, WasmDomBridge};

// ============================================================================
// 1. LỖI MIỀN FRONTEND (Structured Domain Errors)
// ============================================================================

pub mod error {
    use std::fmt;

    /// Các lỗi có cấu trúc trong động cơ phản ứng, trình kết xuất DOM và cầu ABI WASM.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum FrontendError {
        /// Phát hiện chu trình phụ thuộc giữa các `Memo` (ví dụ A -> B -> A).
        CycleDetected { memo_id: usize },
        /// Truy cập hoặc cập nhật nút phản ứng đã được giải phóng (`dispose`).
        DisposedNode { kind: &'static str, id: usize },
        /// Sai kiểu động khi giải đóng gói từ kho lưu trữ tổng quát của Runtime.
        TypeMismatch { id: usize, expected: &'static str },
        /// Tên thẻ HTML chứa ký tự nguy hiểm hoặc rỗng (chống tiêm thẻ).
        InvalidTagName(String),
        /// Tên thuộc tính HTML chứa khoảng trắng hoặc dấu đóng mở (chống thoát thuộc tính).
        InvalidAttrName(String),
        /// Đường dẫn URL trong `href`/`src`/`action` dùng giao thức nguy hiểm như `javascript:`.
        UnsafeUrlScheme { attr: String, value: String },
        /// Đường dẫn bản vá Virtual DOM không hợp lệ hoặc vượt ngoài biên cây DOM thật.
        InvalidPatchPath { path: Vec<usize>, reason: String },
    }

    impl fmt::Display for FrontendError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::CycleDetected { memo_id } => {
                    write!(f, "phát hiện chu trình phụ thuộc tại memo #{memo_id}")
                }
                Self::DisposedNode { kind, id } => {
                    write!(f, "nút phản ứng {kind} #{id} đã bị giải phóng (disposed)")
                }
                Self::TypeMismatch { id, expected } => {
                    write!(f, "lệch kiểu tại nút #{id}, kỳ vọng kiểu `{expected}`")
                }
                Self::InvalidTagName(tag) => {
                    write!(f, "tên thẻ HTML không hợp lệ: `{tag}`")
                }
                Self::InvalidAttrName(attr) => {
                    write!(f, "tên thuộc tính HTML không hợp lệ: `{attr}`")
                }
                Self::UnsafeUrlScheme { attr, value } => {
                    write!(f, "từ chối URL nguy hiểm ở thuộc tính `{attr}`: `{value}`")
                }
                Self::InvalidPatchPath { path, reason } => {
                    write!(f, "bản vá thất bại tại đường dẫn {path:?}: {reason}")
                }
            }
        }
    }

    impl std::error::Error for FrontendError {}
}

// ============================================================================
// 2. BẢO MẬT KẾT XUẤT HTML & CHỐNG XSS ĐA NGỮ CẢNH (Chương 57)
// ============================================================================

pub mod security {
    use crate::error::FrontendError;

    /// Kiểu bọc HTML đã được thoát hoặc kiểm chứng an toàn theo ngữ cảnh.
    /// Trường bên trong riêng tư để ngăn nhầm lẫn với chuỗi thô chưa thoát.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SafeHtml(String);

    impl SafeHtml {
        /// Tạo `SafeHtml` từ văn bản thường bằng cách thoát ký tự một lượt.
        pub fn escaped_text(raw: &str) -> Self {
            Self(escape_html_text(raw))
        }

        /// Chỉ tạo trực tiếp trong crate từ bộ kết xuất đã kiểm chứng từng tầng.
        pub(crate) fn from_verified(html: String) -> Self {
            Self(html)
        }

        /// Tạo `SafeHtml` từ chuỗi HTML tĩnh tin cậy (compile-time literal).
        pub fn from_trusted_static(trusted: &'static str) -> Self {
            Self(trusted.to_string())
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }

        pub fn into_string(self) -> String {
            self.0
        }
    }

    /// Thoát ký tự HTML trong MỘT lượt duyệt (`O(N)`), tránh lỗi thoát kép `&lt;` -> `&amp;lt;`.
    pub fn escape_html_text(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        for ch in input.chars() {
            match ch {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\'' => out.push_str("&#39;"),
                _ => out.push(ch),
            }
        }
        out
    }

    /// Kiểm tra tên thẻ HTML: phải bắt đầu bằng chữ cái ASCII và chỉ gồm `[a-zA-Z0-9-]`.
    pub fn validate_tag_name(tag: &str) -> Result<(), FrontendError> {
        let mut chars = tag.chars();
        let Some(first) = chars.next() else {
            return Err(FrontendError::InvalidTagName(tag.to_string()));
        };
        if !first.is_ascii_alphabetic() || !chars.all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(FrontendError::InvalidTagName(tag.to_string()));
        }
        Ok(())
    }

    /// Kiểm tra tên thuộc tính HTML: không rỗng, chỉ cho phép `[a-zA-Z0-9_:-]`.
    pub fn validate_attr_name(name: &str) -> Result<(), FrontendError> {
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'))
        {
            return Err(FrontendError::InvalidAttrName(name.to_string()));
        }
        Ok(())
    }

    /// Kiểm tra URL trong ngữ cảnh thuộc tính `href`/`src`/`action`/`formaction`:
    /// loại bỏ ký tự điều khiển/khoảng trắng kiểu `java\tscript:` trước khi kiểm tra giao thức.
    pub fn validate_url_attr(attr: &str, value: &str) -> Result<(), FrontendError> {
        if !matches!(
            attr.to_ascii_lowercase().as_str(),
            "href" | "src" | "action" | "formaction"
        ) {
            return Ok(());
        }
        let normalized: String = value
            .chars()
            .filter(|c| !c.is_control() && !c.is_whitespace())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if normalized.starts_with("javascript:")
            || normalized.starts_with("vbscript:")
            || normalized.starts_with("data:text/html")
        {
            return Err(FrontendError::UnsafeUrlScheme {
                attr: attr.to_string(),
                value: value.to_string(),
            });
        }
        Ok(())
    }
}

// ============================================================================
// 3. ĐỘNG CƠ PHẢN ỨNG MỊN PUSH-PULL (Reactive Graph Engine — Leptos/SolidJS)
// ============================================================================

pub mod reactive {
    use std::any::Any;
    use std::cell::RefCell;
    use std::collections::{HashSet, VecDeque};
    use std::marker::PhantomData;
    use std::rc::Rc;

    use crate::error::FrontendError;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum SourceId {
        Signal(usize),
        Memo(usize),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum ObserverId {
        Memo(usize),
        Effect(usize),
    }

    struct SignalSlot {
        value: Option<Box<dyn Any>>,
        value_version: u64,
        subscribers: Vec<ObserverId>,
    }

    type MemoCompute = Rc<dyn Fn() -> Result<Box<dyn Any>, FrontendError>>;
    type EffectCallback = Rc<RefCell<Box<dyn FnMut()>>>;

    struct MemoSlot {
        recompute: MemoCompute,
        eq_fn: fn(&dyn Any, &dyn Any) -> bool,
        cached: Option<Box<dyn Any>>,
        value_version: u64,
        stale: bool,
        evaluating: bool,
        disposed: bool,
        deps: Vec<(SourceId, u64)>,
        subscribers: Vec<ObserverId>,
        computations: u64,
    }

    struct EffectSlot {
        callback: Option<EffectCallback>,
        deps: Vec<(SourceId, u64)>,
        has_run: bool,
        disposed: bool,
        runs: u64,
    }

    /// Thống kê vận hành của `Runtime` để kiểm chứng tối ưu và giải phóng tài nguyên.
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct ReactiveStats {
        pub active_signals: usize,
        pub active_memos: usize,
        pub active_effects: usize,
        pub memo_computations: u64,
        pub effect_runs: u64,
        pub skipped_effects: u64,
    }

    #[derive(Default)]
    struct RuntimeInner {
        signals: Vec<SignalSlot>,
        memos: Vec<MemoSlot>,
        effects: Vec<EffectSlot>,
        tracking_stack: Vec<ObserverId>,
        pending_effects: VecDeque<usize>,
        batch_depth: usize,
        flushing: bool,
        total_memo_computations: u64,
        total_effect_runs: u64,
        skipped_effects: u64,
    }

    /// Bộ điều phối đồ thị phản ứng đặt trên Arena:
    /// tự động theo dõi phụ thuộc, giải quyết bài toán kim cương không glitch,
    /// gộp cập nhật qua `batch`, phát hiện chu trình và giải phóng bộ nhớ an toàn.
    #[derive(Clone, Default)]
    pub struct Runtime {
        inner: Rc<RefCell<RuntimeInner>>,
    }

    impl Runtime {
        pub fn new() -> Self {
            Self::default()
        }

        /// Tạo một tín hiệu gốc (`Signal<T>`) nằm trong kho Arena của `Runtime`.
        pub fn create_signal<T: Clone + PartialEq + 'static>(&self, value: T) -> Signal<T> {
            let mut inner = self.inner.borrow_mut();
            let id = inner.signals.len();
            inner.signals.push(SignalSlot {
                value: Some(Box::new(value)),
                value_version: 0,
                subscribers: Vec::new(),
            });
            Signal {
                id,
                rt: self.clone(),
                _marker: PhantomData,
            }
        }

        /// Tạo một giá trị dẫn xuất có bộ nhớ hóa (`Memo<T>`):
        /// tự động ghi nhận mọi `Signal`/`Memo` được đọc bên trong `compute`,
        /// chỉ tính lại khi phiên bản nguồn đổi và cắt lan truyền nếu đầu ra không đổi.
        pub fn create_memo<T: Clone + PartialEq + 'static>(
            &self,
            compute: impl Fn() -> T + 'static,
        ) -> Memo<T> {
            self.create_try_memo(move || Ok(compute()))
        }

        /// Biến thể `Memo` cho phép truyền lỗi (như phát hiện chu trình) ra ngoài qua `Result`.
        pub fn create_try_memo<T: Clone + PartialEq + 'static>(
            &self,
            compute: impl Fn() -> Result<T, FrontendError> + 'static,
        ) -> Memo<T> {
            let mut inner = self.inner.borrow_mut();
            let id = inner.memos.len();
            let boxed_compute: MemoCompute = Rc::new(move || Ok(Box::new(compute()?)));
            inner.memos.push(MemoSlot {
                recompute: boxed_compute,
                eq_fn: any_eq::<T>,
                cached: None,
                value_version: 0,
                stale: true,
                evaluating: false,
                disposed: false,
                deps: Vec::new(),
                subscribers: Vec::new(),
                computations: 0,
            });
            Memo {
                id,
                rt: self.clone(),
                _marker: PhantomData,
            }
        }

        /// Đăng ký một hiệu ứng (`Effect`): chạy lần đầu để tự thu thập phụ thuộc,
        /// sau đó tự chạy lại mỗi khi có ít nhất một nguồn phụ thuộc đổi giá trị thật sự.
        pub fn create_effect(&self, f: impl FnMut() + 'static) -> Effect {
            let id = {
                let mut inner = self.inner.borrow_mut();
                let id = inner.effects.len();
                inner.effects.push(EffectSlot {
                    callback: Some(Rc::new(RefCell::new(Box::new(f)))),
                    deps: Vec::new(),
                    has_run: false,
                    disposed: false,
                    runs: 0,
                });
                inner.pending_effects.push_back(id);
                id
            };
            self.flush_if_ready();
            Effect {
                id,
                rt: self.clone(),
            }
        }

        /// Gom nhiều cập nhật `Signal::set` vào một giao dịch:
        /// mọi `Effect` chỉ chạy MỘT lần sau khi giao dịch kết thúc, triệt tiêu glitch trung gian.
        pub fn batch<R>(&self, f: impl FnOnce() -> R) -> R {
            struct BatchGuard<'a> {
                rt: &'a Runtime,
            }
            impl Drop for BatchGuard<'_> {
                fn drop(&mut self) {
                    let should_flush = {
                        let mut inner = self.rt.inner.borrow_mut();
                        inner.batch_depth = inner.batch_depth.saturating_sub(1);
                        inner.batch_depth == 0 && !inner.flushing
                    };
                    if should_flush {
                        self.rt.flush_effects();
                    }
                }
            }

            {
                let mut inner = self.inner.borrow_mut();
                inner.batch_depth += 1;
            }
            let _guard = BatchGuard { rt: self };
            f()
        }

        /// Đọc trạng thái thống kê hiện tại của đồ thị phản ứng.
        pub fn stats(&self) -> ReactiveStats {
            let inner = self.inner.borrow();
            ReactiveStats {
                active_signals: inner.signals.iter().filter(|s| s.value.is_some()).count(),
                active_memos: inner.memos.iter().filter(|m| !m.disposed).count(),
                active_effects: inner.effects.iter().filter(|e| !e.disposed).count(),
                memo_computations: inner.total_memo_computations,
                effect_runs: inner.total_effect_runs,
                skipped_effects: inner.skipped_effects,
            }
        }

        fn flush_if_ready(&self) {
            let should_flush = {
                let inner = self.inner.borrow();
                inner.batch_depth == 0 && !inner.flushing
            };
            if should_flush {
                self.flush_effects();
            }
        }

        fn flush_effects(&self) {
            struct FlushGuard<'a> {
                rt: &'a Runtime,
            }
            impl Drop for FlushGuard<'_> {
                fn drop(&mut self) {
                    self.rt.inner.borrow_mut().flushing = false;
                }
            }

            {
                let mut inner = self.inner.borrow_mut();
                if inner.flushing || inner.batch_depth > 0 {
                    return;
                }
                inner.flushing = true;
            }
            let _flush_guard = FlushGuard { rt: self };

            const MAX_FLUSH_ITERATIONS: usize = 10_000;
            let mut steps = 0usize;

            loop {
                if steps >= MAX_FLUSH_ITERATIONS {
                    break;
                }
                let next = self.inner.borrow_mut().pending_effects.pop_front();
                let Some(eff_id) = next else {
                    break;
                };
                steps += 1;

                let (should_run, cb_opt) = match self.prepare_effect_run(eff_id) {
                    Some(pair) => pair,
                    None => continue,
                };
                if !should_run {
                    self.inner.borrow_mut().skipped_effects += 1;
                    continue;
                }
                let Some(cb) = cb_opt else {
                    continue;
                };

                struct EffectTrackGuard<'a> {
                    rt: &'a Runtime,
                }
                impl Drop for EffectTrackGuard<'_> {
                    fn drop(&mut self) {
                        let mut inner = self.rt.inner.borrow_mut();
                        let popped = inner.tracking_stack.pop();
                        debug_assert!(matches!(popped, Some(ObserverId::Effect(_))));
                    }
                }

                {
                    let mut inner = self.inner.borrow_mut();
                    detach_observer_deps(&mut inner, ObserverId::Effect(eff_id));
                    inner.tracking_stack.push(ObserverId::Effect(eff_id));
                }
                let _track_guard = EffectTrackGuard { rt: self };
                // Nhả hoàn toàn mượn `RuntimeInner` trước khi chạy callback người dùng,
                // nhờ đó `set()` bên trong effect không bao giờ panic `RefCell already borrowed`.
                (cb.borrow_mut())();
                drop(_track_guard);

                let mut inner = self.inner.borrow_mut();
                if let Some(slot) = inner.effects.get_mut(eff_id)
                    && !slot.disposed
                {
                    slot.has_run = true;
                    slot.runs += 1;
                    inner.total_effect_runs += 1;
                }
            }
        }

        fn prepare_effect_run(&self, eff_id: usize) -> Option<(bool, Option<EffectCallback>)> {
            let (has_run, deps, cb) = {
                let inner = self.inner.borrow();
                let slot = inner.effects.get(eff_id)?;
                if slot.disposed {
                    return None;
                }
                (slot.has_run, slot.deps.clone(), slot.callback.clone())
            };

            if !has_run {
                return Some((true, cb));
            }

            let mut changed = false;
            for (src, seen_ver) in deps {
                if let SourceId::Memo(memo_id) = src {
                    let _ = self.ensure_memo_fresh(memo_id);
                }
                let cur_ver = self.source_version(src);
                if cur_ver != Some(seen_ver) {
                    changed = true;
                    break;
                }
            }
            Some((changed, cb))
        }

        fn source_version(&self, src: SourceId) -> Option<u64> {
            let inner = self.inner.borrow();
            match src {
                SourceId::Signal(id) => inner.signals.get(id).map(|s| s.value_version),
                SourceId::Memo(id) => inner.memos.get(id).map(|m| m.value_version),
            }
        }

        fn ensure_memo_fresh(&self, memo_id: usize) -> Result<(), FrontendError> {
            struct EvalGuard<'a> {
                rt: &'a Runtime,
                memo_id: usize,
            }
            impl Drop for EvalGuard<'_> {
                fn drop(&mut self) {
                    if let Some(m) = self.rt.inner.borrow_mut().memos.get_mut(self.memo_id) {
                        m.evaluating = false;
                    }
                }
            }

            let deps_snapshot = {
                let mut inner = self.inner.borrow_mut();
                let slot = inner
                    .memos
                    .get_mut(memo_id)
                    .ok_or(FrontendError::DisposedNode {
                        kind: "Memo",
                        id: memo_id,
                    })?;
                if slot.disposed {
                    return Err(FrontendError::DisposedNode {
                        kind: "Memo",
                        id: memo_id,
                    });
                }
                if slot.evaluating {
                    return Err(FrontendError::CycleDetected { memo_id });
                }
                if !slot.stale && slot.cached.is_some() {
                    return Ok(());
                }
                slot.evaluating = true;
                slot.cached.as_ref().map(|_| slot.deps.clone())
            };
            let _eval_guard = EvalGuard { rt: self, memo_id };

            if let Some(deps) = deps_snapshot {
                let mut upstream_changed = false;
                for (src, seen_ver) in deps {
                    if let SourceId::Memo(up_id) = src {
                        self.ensure_memo_fresh(up_id)?;
                    }
                    if self.source_version(src) != Some(seen_ver) {
                        upstream_changed = true;
                        break;
                    }
                }
                if !upstream_changed {
                    if let Some(m) = self.inner.borrow_mut().memos.get_mut(memo_id) {
                        m.stale = false;
                    }
                    return Ok(());
                }
            }

            struct MemoTrackGuard<'a> {
                rt: &'a Runtime,
            }
            impl Drop for MemoTrackGuard<'_> {
                fn drop(&mut self) {
                    let mut inner = self.rt.inner.borrow_mut();
                    let popped = inner.tracking_stack.pop();
                    debug_assert!(matches!(popped, Some(ObserverId::Memo(_))));
                }
            }

            let recompute = {
                let mut inner = self.inner.borrow_mut();
                detach_observer_deps(&mut inner, ObserverId::Memo(memo_id));
                inner.tracking_stack.push(ObserverId::Memo(memo_id));
                inner.memos[memo_id].recompute.clone()
            };
            let _track_guard = MemoTrackGuard { rt: self };
            let next_val = recompute()?;
            drop(_track_guard);

            let mut inner = self.inner.borrow_mut();
            let slot = &mut inner.memos[memo_id];
            let changed = match slot.cached.as_deref() {
                Some(old) => !(slot.eq_fn)(old, &*next_val),
                None => true,
            };
            if changed {
                slot.value_version += 1;
            }
            slot.cached = Some(next_val);
            slot.stale = false;
            slot.computations += 1;
            inner.total_memo_computations += 1;
            Ok(())
        }
    }

    fn any_eq<T: PartialEq + 'static>(a: &dyn Any, b: &dyn Any) -> bool {
        matches!(
            (a.downcast_ref::<T>(), b.downcast_ref::<T>()),
            (Some(x), Some(y)) if x == y
        )
    }

    fn record_dependency(inner: &mut RuntimeInner, src: SourceId, version: u64) {
        let Some(&observer) = inner.tracking_stack.last() else {
            return;
        };
        let obs_deps = match observer {
            ObserverId::Memo(id) => &mut inner.memos[id].deps,
            ObserverId::Effect(id) => &mut inner.effects[id].deps,
        };
        if !obs_deps.iter().any(|(existing, _)| *existing == src) {
            obs_deps.push((src, version));
        }
        let subs = match src {
            SourceId::Signal(id) => &mut inner.signals[id].subscribers,
            SourceId::Memo(id) => &mut inner.memos[id].subscribers,
        };
        if !subs.contains(&observer) {
            subs.push(observer);
        }
    }

    fn detach_observer_deps(inner: &mut RuntimeInner, observer: ObserverId) {
        let old_deps = match observer {
            ObserverId::Memo(id) => std::mem::take(&mut inner.memos[id].deps),
            ObserverId::Effect(id) => std::mem::take(&mut inner.effects[id].deps),
        };
        for (src, _) in old_deps {
            let subs = match src {
                SourceId::Signal(id) => inner.signals.get_mut(id).map(|s| &mut s.subscribers),
                SourceId::Memo(id) => inner.memos.get_mut(id).map(|m| &mut m.subscribers),
            };
            if let Some(subs) = subs {
                subs.retain(|o| *o != observer);
            }
        }
    }

    fn propagate_dirty(inner: &mut RuntimeInner, root_subs: &[ObserverId]) {
        let mut stack: Vec<ObserverId> = root_subs.to_vec();
        let mut visited: HashSet<ObserverId> = HashSet::new();
        while let Some(obs) = stack.pop() {
            if !visited.insert(obs) {
                continue;
            }
            match obs {
                ObserverId::Memo(memo_id) => {
                    if let Some(m) = inner.memos.get_mut(memo_id)
                        && !m.disposed
                    {
                        m.stale = true;
                        stack.extend(m.subscribers.iter().copied());
                    }
                }
                ObserverId::Effect(eff_id) => {
                    if let Some(e) = inner.effects.get(eff_id)
                        && !e.disposed
                        && !inner.pending_effects.contains(&eff_id)
                    {
                        inner.pending_effects.push_back(eff_id);
                    }
                }
            }
        }
    }

    /// Giao ước đọc chung cho cả `Signal<T>` và `Memo<T>`, giúp các hàm gắn DOM
    /// như `bind_text` hoạt động đồng nhất trên mọi nút nguồn phản ứng.
    pub trait ReactiveRead<T> {
        fn try_get(&self) -> Result<T, FrontendError>;
        fn get(&self) -> T {
            self.try_get()
                .expect("đọc giá trị phản ứng thất bại (đã dispose hoặc có chu trình)")
        }
        fn runtime(&self) -> &Runtime;
    }

    /// Tay cầm tới một ô trạng thái phản ứng trong `Runtime`.
    /// Cài `Clone` thủ công để không đòi `T: Clone` ở chữ ký `Clone`.
    pub struct Signal<T> {
        id: usize,
        rt: Runtime,
        _marker: PhantomData<fn() -> T>,
    }

    impl<T> Clone for Signal<T> {
        fn clone(&self) -> Self {
            Self {
                id: self.id,
                rt: self.rt.clone(),
                _marker: PhantomData,
            }
        }
    }

    impl<T: Clone + PartialEq + 'static> Signal<T> {
        /// Đọc giá trị kèm kiểm tra lỗi và tự động đăng ký phụ thuộc nếu đang chạy trong Memo/Effect.
        pub fn try_get(&self) -> Result<T, FrontendError> {
            let mut inner = self.rt.inner.borrow_mut();
            let slot = inner
                .signals
                .get(self.id)
                .ok_or(FrontendError::DisposedNode {
                    kind: "Signal",
                    id: self.id,
                })?;
            let val_any = slot.value.as_deref().ok_or(FrontendError::DisposedNode {
                kind: "Signal",
                id: self.id,
            })?;
            let typed = val_any
                .downcast_ref::<T>()
                .ok_or(FrontendError::TypeMismatch {
                    id: self.id,
                    expected: std::any::type_name::<T>(),
                })?
                .clone();
            let ver = slot.value_version;
            record_dependency(&mut inner, SourceId::Signal(self.id), ver);
            Ok(typed)
        }

        pub fn get(&self) -> T {
            self.try_get().expect("không thể đọc Signal đã giải phóng")
        }

        /// Đọc không theo dõi phụ thuộc (`untracked`), hữu ích khi chỉ cần lấy mẫu tức thời.
        pub fn get_untracked(&self) -> Result<T, FrontendError> {
            let inner = self.rt.inner.borrow();
            let slot = inner
                .signals
                .get(self.id)
                .and_then(|s| s.value.as_deref())
                .ok_or(FrontendError::DisposedNode {
                    kind: "Signal",
                    id: self.id,
                })?;
            slot.downcast_ref::<T>()
                .cloned()
                .ok_or(FrontendError::TypeMismatch {
                    id: self.id,
                    expected: std::any::type_name::<T>(),
                })
        }

        /// Đặt giá trị mới. Trả về `Ok(true)` nếu giá trị thực sự đổi, `Ok(false)` nếu giữ nguyên.
        pub fn try_set(&self, new: T) -> Result<bool, FrontendError> {
            let changed = {
                let mut inner = self.rt.inner.borrow_mut();
                let slot = inner
                    .signals
                    .get_mut(self.id)
                    .ok_or(FrontendError::DisposedNode {
                        kind: "Signal",
                        id: self.id,
                    })?;
                let val_any = slot.value.as_mut().ok_or(FrontendError::DisposedNode {
                    kind: "Signal",
                    id: self.id,
                })?;
                let current = val_any
                    .downcast_mut::<T>()
                    .ok_or(FrontendError::TypeMismatch {
                        id: self.id,
                        expected: std::any::type_name::<T>(),
                    })?;
                if *current == new {
                    return Ok(false);
                }
                *current = new;
                slot.value_version += 1;
                let subs = slot.subscribers.clone();
                propagate_dirty(&mut inner, &subs);
                true
            };
            if changed {
                self.rt.flush_if_ready();
            }
            Ok(changed)
        }

        pub fn set(&self, new: T) {
            let _ = self.try_set(new);
        }

        /// Cập nhật tại chỗ theo giá trị cũ (nhả mượn trước khi gọi `try_set`).
        pub fn try_update(&self, f: impl FnOnce(&T) -> T) -> Result<bool, FrontendError> {
            let current = self.get_untracked()?;
            let next = f(&current);
            self.try_set(next)
        }

        pub fn update(&self, f: impl FnOnce(&T) -> T) {
            let _ = self.try_update(f);
        }

        pub fn version(&self) -> u64 {
            self.rt
                .inner
                .borrow()
                .signals
                .get(self.id)
                .map_or(0, |s| s.value_version)
        }

        /// Giải phóng giá trị và toàn bộ danh sách người nghe gắn với `Signal`.
        pub fn dispose(&self) {
            let mut inner = self.rt.inner.borrow_mut();
            if let Some(slot) = inner.signals.get_mut(self.id) {
                slot.value = None;
                slot.subscribers.clear();
            }
        }
    }

    impl<T: Clone + PartialEq + 'static> ReactiveRead<T> for Signal<T> {
        fn try_get(&self) -> Result<T, FrontendError> {
            Signal::try_get(self)
        }
        fn runtime(&self) -> &Runtime {
            &self.rt
        }
    }

    /// Giá trị dẫn xuất có bộ nhớ hóa + tự động theo dõi phụ thuộc + cắt lan truyền bằng `PartialEq`.
    pub struct Memo<T> {
        id: usize,
        rt: Runtime,
        _marker: PhantomData<fn() -> T>,
    }

    impl<T> Clone for Memo<T> {
        fn clone(&self) -> Self {
            Self {
                id: self.id,
                rt: self.rt.clone(),
                _marker: PhantomData,
            }
        }
    }

    impl<T: Clone + PartialEq + 'static> Memo<T> {
        pub fn try_get(&self) -> Result<T, FrontendError> {
            self.rt.ensure_memo_fresh(self.id)?;
            let mut inner = self.rt.inner.borrow_mut();
            let slot = inner
                .memos
                .get(self.id)
                .ok_or(FrontendError::DisposedNode {
                    kind: "Memo",
                    id: self.id,
                })?;
            let val_any = slot.cached.as_deref().ok_or(FrontendError::DisposedNode {
                kind: "Memo",
                id: self.id,
            })?;
            let typed = val_any
                .downcast_ref::<T>()
                .ok_or(FrontendError::TypeMismatch {
                    id: self.id,
                    expected: std::any::type_name::<T>(),
                })?
                .clone();
            let ver = slot.value_version;
            record_dependency(&mut inner, SourceId::Memo(self.id), ver);
            Ok(typed)
        }

        pub fn get(&self) -> T {
            self.try_get()
                .expect("không thể đọc Memo (đã dispose hoặc có chu trình)")
        }

        pub fn version(&self) -> u64 {
            self.rt
                .inner
                .borrow()
                .memos
                .get(self.id)
                .map_or(0, |m| m.value_version)
        }

        /// Tổng số lần hàm tính toán thực sự được thực thi.
        pub fn computations(&self) -> u64 {
            self.rt
                .inner
                .borrow()
                .memos
                .get(self.id)
                .map_or(0, |m| m.computations)
        }

        /// Gỡ bỏ `Memo` khỏi đồ thị phụ thuộc để giải phóng bộ nhớ.
        pub fn dispose(&self) {
            let mut inner = self.rt.inner.borrow_mut();
            detach_observer_deps(&mut inner, ObserverId::Memo(self.id));
            if let Some(m) = inner.memos.get_mut(self.id) {
                m.disposed = true;
                m.cached = None;
                m.subscribers.clear();
            }
        }
    }

    impl<T: Clone + PartialEq + 'static> ReactiveRead<T> for Memo<T> {
        fn try_get(&self) -> Result<T, FrontendError> {
            Memo::try_get(self)
        }
        fn runtime(&self) -> &Runtime {
            &self.rt
        }
    }

    /// Tay cầm quản lý vòng đời một `Effect` (tách khỏi `Rc` để tránh rò rỉ khi unmount).
    #[derive(Clone)]
    pub struct Effect {
        id: usize,
        rt: Runtime,
    }

    impl Effect {
        pub fn id(&self) -> usize {
            self.id
        }

        pub fn runs(&self) -> u64 {
            self.rt
                .inner
                .borrow()
                .effects
                .get(self.id)
                .map_or(0, |e| e.runs)
        }

        pub fn is_active(&self) -> bool {
            self.rt
                .inner
                .borrow()
                .effects
                .get(self.id)
                .is_some_and(|e| !e.disposed)
        }

        /// Ngắt kết nối hiệu ứng khỏi toàn bộ nguồn tín hiệu và thả closure (giải phóng `Rc`).
        pub fn dispose(&self) {
            let mut inner = self.rt.inner.borrow_mut();
            detach_observer_deps(&mut inner, ObserverId::Effect(self.id));
            if let Some(slot) = inner.effects.get_mut(self.id) {
                slot.disposed = true;
                slot.callback = None;
            }
        }
    }
}

// ============================================================================
// 4. VIRTUAL DOM, ĐỐI SOÁT CÓ KHÓA (KEYED RECONCILIATION) & THUẬT TOÁN DIFF
// ============================================================================

pub mod vdom {
    use std::collections::{HashMap, VecDeque};

    use crate::error::FrontendError;
    use crate::reactive::Signal;
    use crate::security::{
        SafeHtml, escape_html_text, validate_attr_name, validate_tag_name, validate_url_attr,
    };

    /// Nút giao diện trong cây ảo (mô hình React/Yew/Dioxus).
    /// Trường `key` tùy chọn giúp thuật toán đối soát giữ nguyên danh tính nút khi sắp xếp lại danh sách.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum VirtualNode {
        Element {
            tag: String,
            key: Option<String>,
            attrs: Vec<(String, String)>,
            children: Vec<VirtualNode>,
        },
        Text(String),
    }

    impl VirtualNode {
        pub fn element(tag: &str, attrs: Vec<(&str, &str)>, children: Vec<VirtualNode>) -> Self {
            Self::Element {
                tag: tag.to_string(),
                key: None,
                attrs: attrs
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                children,
            }
        }

        pub fn keyed_element(
            tag: &str,
            key: &str,
            attrs: Vec<(&str, &str)>,
            children: Vec<VirtualNode>,
        ) -> Self {
            Self::Element {
                tag: tag.to_string(),
                key: Some(key.to_string()),
                attrs: attrs
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                children,
            }
        }

        pub fn text(s: &str) -> Self {
            Self::Text(s.to_string())
        }

        pub fn key(&self) -> Option<&str> {
            match self {
                Self::Element { key, .. } => key.as_deref(),
                Self::Text(_) => None,
            }
        }

        /// Kết xuất HTML có kiểm tra an toàn tên thẻ, tên thuộc tính và lược đồ URL chống XSS.
        pub fn try_to_html(&self) -> Result<SafeHtml, FrontendError> {
            let mut buf = String::new();
            self.write_html_verified(&mut buf)?;
            Ok(SafeHtml::from_verified(buf))
        }

        fn write_html_verified(&self, out: &mut String) -> Result<(), FrontendError> {
            match self {
                Self::Text(s) => out.push_str(&escape_html_text(s)),
                Self::Element {
                    tag,
                    key: _,
                    attrs,
                    children,
                } => {
                    validate_tag_name(tag)?;
                    out.push('<');
                    out.push_str(tag);
                    for (k, v) in attrs {
                        validate_attr_name(k)?;
                        validate_url_attr(k, v)?;
                        out.push(' ');
                        out.push_str(k);
                        out.push_str("=\"");
                        out.push_str(&escape_html_text(v));
                        out.push('"');
                    }
                    out.push('>');
                    for child in children {
                        child.write_html_verified(out)?;
                    }
                    out.push_str("</");
                    out.push_str(tag);
                    out.push('>');
                }
            }
            Ok(())
        }

        /// Kết xuất chuỗi HTML thoát ký tự nhanh (dùng trong demo/SSR cơ bản).
        pub fn to_html(&self) -> String {
            match self {
                Self::Text(s) => escape_html_text(s),
                Self::Element {
                    tag,
                    key: _,
                    attrs,
                    children,
                } => {
                    let attrs_html: String = attrs
                        .iter()
                        .map(|(k, v)| format!(" {k}=\"{}\"", escape_html_text(v)))
                        .collect();
                    let inner: String = children.iter().map(|c| c.to_html()).collect();
                    format!("<{tag}{attrs_html}>{inner}</{tag}>")
                }
            }
        }
    }

    /// Một bản vá nguyên tử mô tả thay đổi tối thiểu cần áp lên cây DOM thật.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Patch {
        Replaced {
            path: Vec<usize>,
            node: VirtualNode,
        },
        TextChanged {
            path: Vec<usize>,
            text: String,
        },
        AttrChanged {
            path: Vec<usize>,
            name: String,
            value: String,
        },
        AttrRemoved {
            path: Vec<usize>,
            name: String,
        },
        ChildInserted {
            path: Vec<usize>,
            index: usize,
            node: VirtualNode,
        },
        ChildRemoved {
            path: Vec<usize>,
            index: usize,
        },
        ChildMoved {
            path: Vec<usize>,
            from: usize,
            to: usize,
        },
    }

    /// Thuật toán Diff tổng hợp:
    /// tự động chọn đối soát theo khóa (`key`) khi danh sách con có mang khóa,
    /// hoặc đối soát vị trí `O(n)` khi các con không mang khóa.
    pub fn diff(old: &VirtualNode, new: &VirtualNode, path: Vec<usize>) -> Vec<Patch> {
        match (old, new) {
            (VirtualNode::Text(a), VirtualNode::Text(b)) => {
                if a != b {
                    vec![Patch::TextChanged {
                        path,
                        text: b.clone(),
                    }]
                } else {
                    vec![]
                }
            }
            (
                VirtualNode::Element {
                    tag: tag_a,
                    key: key_a,
                    attrs: attrs_a,
                    children: kids_a,
                },
                VirtualNode::Element {
                    tag: tag_b,
                    key: key_b,
                    attrs: attrs_b,
                    children: kids_b,
                },
            ) if tag_a == tag_b && key_a == key_b => {
                let mut patches = Vec::new();
                diff_attrs(attrs_a, attrs_b, &path, &mut patches);
                let has_keys = kids_a.iter().any(|k| k.key().is_some())
                    || kids_b.iter().any(|k| k.key().is_some());
                if has_keys {
                    diff_children_keyed(kids_a, kids_b, &path, &mut patches);
                } else {
                    diff_children_positional(kids_a, kids_b, &path, &mut patches);
                }
                patches
            }
            _ => vec![Patch::Replaced {
                path,
                node: new.clone(),
            }],
        }
    }

    fn diff_attrs(
        attrs_a: &[(String, String)],
        attrs_b: &[(String, String)],
        path: &[usize],
        patches: &mut Vec<Patch>,
    ) {
        let old_attrs: HashMap<&str, &str> = attrs_a
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        for (k, v) in attrs_b {
            if old_attrs.get(k.as_str()) != Some(&v.as_str()) {
                patches.push(Patch::AttrChanged {
                    path: path.to_vec(),
                    name: k.clone(),
                    value: v.clone(),
                });
            }
        }
        for (k, _) in attrs_a {
            if !attrs_b.iter().any(|(kb, _)| kb == k) {
                patches.push(Patch::AttrRemoved {
                    path: path.to_vec(),
                    name: k.clone(),
                });
            }
        }
    }

    fn diff_children_positional(
        kids_a: &[VirtualNode],
        kids_b: &[VirtualNode],
        path: &[usize],
        patches: &mut Vec<Patch>,
    ) {
        let shared = kids_a.len().min(kids_b.len());
        for i in 0..shared {
            let mut child_path = path.to_vec();
            child_path.push(i);
            patches.extend(diff(&kids_a[i], &kids_b[i], child_path));
        }
        for index in (shared..kids_a.len()).rev() {
            patches.push(Patch::ChildRemoved {
                path: path.to_vec(),
                index,
            });
        }
        for (offset, node) in kids_b[shared..].iter().enumerate() {
            patches.push(Patch::ChildInserted {
                path: path.to_vec(),
                index: shared + offset,
                node: node.clone(),
            });
        }
    }

    fn diff_children_keyed(
        kids_a: &[VirtualNode],
        kids_b: &[VirtualNode],
        path: &[usize],
        patches: &mut Vec<Patch>,
    ) {
        let mut keyed_old: HashMap<&str, VecDeque<usize>> = HashMap::new();
        let mut unkeyed_old: VecDeque<usize> = VecDeque::new();
        for (i, node) in kids_a.iter().enumerate() {
            if let Some(k) = node.key() {
                keyed_old.entry(k).or_default().push_back(i);
            } else {
                unkeyed_old.push_back(i);
            }
        }

        let mut matched_old: Vec<Option<usize>> = vec![None; kids_b.len()];
        let mut old_used = vec![false; kids_a.len()];

        // Lượt 1: ghép chính xác các nút có khóa trùng nhau.
        for (new_idx, node) in kids_b.iter().enumerate() {
            if let Some(k) = node.key()
                && let Some(queue) = keyed_old.get_mut(k)
                && let Some(old_idx) = queue.pop_front()
            {
                matched_old[new_idx] = Some(old_idx);
                old_used[old_idx] = true;
            }
        }
        // Lượt 2: ghép các nút không mang khóa theo thứ tự còn lại.
        for (new_idx, node) in kids_b.iter().enumerate() {
            if node.key().is_none()
                && let Some(old_idx) = unkeyed_old.pop_front()
            {
                matched_old[new_idx] = Some(old_idx);
                old_used[old_idx] = true;
            }
        }

        // Xóa các con cũ không còn dùng theo thứ tự giảm dần để tránh lệch chỉ số.
        for old_idx in (0..kids_a.len()).rev() {
            if !old_used[old_idx] {
                patches.push(Patch::ChildRemoved {
                    path: path.to_vec(),
                    index: old_idx,
                });
            }
        }

        // Mô phỏng mảng vị trí sống sau khi xóa để sinh lệnh Move/Insert chuẩn xác.
        let mut live: Vec<Option<usize>> = (0..kids_a.len())
            .filter(|&i| old_used[i])
            .map(Some)
            .collect();

        for (target_idx, new_node) in kids_b.iter().enumerate() {
            match matched_old[target_idx] {
                None => {
                    patches.push(Patch::ChildInserted {
                        path: path.to_vec(),
                        index: target_idx,
                        node: new_node.clone(),
                    });
                    live.insert(target_idx, None);
                }
                Some(old_idx) => {
                    let cur_pos = live
                        .iter()
                        .position(|&slot| slot == Some(old_idx))
                        .expect("nút khớp phải tồn tại trong danh sách sống");
                    if cur_pos != target_idx {
                        patches.push(Patch::ChildMoved {
                            path: path.to_vec(),
                            from: cur_pos,
                            to: target_idx,
                        });
                        let moved = live.remove(cur_pos);
                        live.insert(target_idx, moved);
                    }
                    let mut child_path = path.to_vec();
                    child_path.push(target_idx);
                    patches.extend(diff(&kids_a[old_idx], new_node, child_path));
                }
            }
        }
    }

    #[derive(Clone)]
    pub struct CounterState {
        pub count: Signal<i64>,
    }

    /// Component thuần túy: ánh xạ trạng thái sang cây Virtual DOM (giao diện khai báo).
    pub fn counter_view(state: &CounterState) -> VirtualNode {
        VirtualNode::element(
            "div",
            vec![("class", "counter")],
            vec![
                VirtualNode::element(
                    "h1",
                    vec![],
                    vec![VirtualNode::text(&format!("Đếm: {}", state.count.get()))],
                ),
                VirtualNode::element(
                    "button",
                    vec![("id", "inc")],
                    vec![VirtualNode::text("Tăng")],
                ),
                VirtualNode::element(
                    "button",
                    vec![("id", "dec")],
                    vec![VirtualNode::text("Giảm")],
                ),
            ],
        )
    }

    /// Mục công việc có khóa định danh duy nhất cho danh sách động.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TodoItem {
        pub id: String,
        pub title: String,
        pub done: bool,
    }

    pub fn todo_view(items: &[TodoItem]) -> VirtualNode {
        let children = items
            .iter()
            .map(|item| {
                let class = if item.done { "done" } else { "pending" };
                VirtualNode::keyed_element(
                    "li",
                    &item.id,
                    vec![("class", class)],
                    vec![VirtualNode::text(&item.title)],
                )
            })
            .collect();
        VirtualNode::element("ul", vec![("class", "todo-list")], children)
    }
}

// ============================================================================
// 5. MÔ PHỎNG DOM THẬT, RÀNG BUỘC PHẢN ỨNG MỊN & BỘ ÁP BẢN VÁ
// ============================================================================

pub mod dom {
    use std::cell::RefCell;
    use std::rc::Rc;

    use crate::error::FrontendError;
    use crate::reactive::{Effect, ReactiveRead};
    use crate::security::{
        escape_html_text, validate_attr_name, validate_tag_name, validate_url_attr,
    };
    use crate::vdom::{Patch, VirtualNode};

    /// Nút văn bản đơn lẻ dùng để đo số lần ghi trực tiếp khi nối phản ứng mịn.
    #[derive(Default, Debug, Clone, PartialEq, Eq)]
    pub struct DomText {
        pub content: String,
        pub writes: u32,
    }

    /// Gắn trực tiếp một nguồn phản ứng (`Signal` hoặc `Memo`) vào một nút văn bản DOM thật.
    /// Trả về `Effect` để người gọi có thể giải phóng (`dispose`) khi component bị gỡ bỏ.
    pub fn bind_text<T: Clone + PartialEq + 'static>(
        source: &(impl ReactiveRead<T> + Clone + 'static),
        node: Rc<RefCell<DomText>>,
        render: impl Fn(&T) -> String + 'static,
    ) -> Effect {
        let src = source.clone();
        source.runtime().create_effect(move || {
            let val = src.get();
            let next_text = render(&val);
            let mut target = node.borrow_mut();
            if target.content != next_text || target.writes == 0 {
                target.content = next_text;
                target.writes += 1;
            }
        })
    }

    /// Bộ đếm chi phí thao tác lên DOM thật của trình duyệt.
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct DomMetrics {
        pub nodes_created: usize,
        pub nodes_removed: usize,
        pub nodes_moved: usize,
        pub text_writes: usize,
        pub attr_writes: usize,
        pub attr_removals: usize,
    }

    impl DomMetrics {
        pub fn total_mutations(&self) -> usize {
            self.nodes_created
                + self.nodes_removed
                + self.nodes_moved
                + self.text_writes
                + self.attr_writes
                + self.attr_removals
        }
    }

    /// Đại diện một nút trong cây DOM thật giả lập.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DomNode {
        Element {
            tag: String,
            attrs: Vec<(String, String)>,
            children: Vec<DomNode>,
        },
        Text(String),
    }

    impl DomNode {
        pub fn to_html(&self) -> String {
            match self {
                Self::Text(s) => escape_html_text(s),
                Self::Element {
                    tag,
                    attrs,
                    children,
                } => {
                    let attrs_html: String = attrs
                        .iter()
                        .map(|(k, v)| format!(" {k}=\"{}\"", escape_html_text(v)))
                        .collect();
                    let inner: String = children.iter().map(|c| c.to_html()).collect();
                    format!("<{tag}{attrs_html}>{inner}</{tag}>")
                }
            }
        }
    }

    /// Bộ mô phỏng DOM thật cho phép áp trực tiếp các `Patch` từ `diff` và đo chi phí.
    #[derive(Debug, Clone)]
    pub struct DomSimulator {
        root: DomNode,
        metrics: DomMetrics,
    }

    impl DomSimulator {
        pub fn from_vdom(vdom: &VirtualNode) -> Result<Self, FrontendError> {
            let mut metrics = DomMetrics::default();
            let root = materialize_node(vdom, &mut metrics)?;
            Ok(Self { root, metrics })
        }

        pub fn root(&self) -> &DomNode {
            &self.root
        }

        pub fn metrics(&self) -> DomMetrics {
            self.metrics
        }

        pub fn reset_metrics(&mut self) {
            self.metrics = DomMetrics::default();
        }

        pub fn to_html(&self) -> String {
            self.root.to_html()
        }

        /// Áp tuần tự danh sách bản vá lên cây DOM thật kèm kiểm chứng đường dẫn và XSS.
        pub fn apply_patches(&mut self, patches: &[Patch]) -> Result<(), FrontendError> {
            for patch in patches {
                match patch {
                    Patch::Replaced { path, node } => {
                        let slot = find_node_mut(&mut self.root, path)?;
                        let removed_count = count_nodes(slot);
                        *slot = materialize_node(node, &mut self.metrics)?;
                        self.metrics.nodes_removed += removed_count;
                    }
                    Patch::TextChanged { path, text } => {
                        let slot = find_node_mut(&mut self.root, path)?;
                        match slot {
                            DomNode::Text(existing) => {
                                *existing = text.clone();
                                self.metrics.text_writes += 1;
                            }
                            DomNode::Element { .. } => {
                                return Err(FrontendError::InvalidPatchPath {
                                    path: path.clone(),
                                    reason: "kỳ vọng nút Text nhưng gặp Element".into(),
                                });
                            }
                        }
                    }
                    Patch::AttrChanged { path, name, value } => {
                        validate_attr_name(name)?;
                        validate_url_attr(name, value)?;
                        let slot = find_node_mut(&mut self.root, path)?;
                        let DomNode::Element { attrs, .. } = slot else {
                            return Err(FrontendError::InvalidPatchPath {
                                path: path.clone(),
                                reason: "không thể gắn thuộc tính lên nút Text".into(),
                            });
                        };
                        if let Some((_, v)) = attrs.iter_mut().find(|(k, _)| k == name) {
                            *v = value.clone();
                        } else {
                            attrs.push((name.clone(), value.clone()));
                        }
                        self.metrics.attr_writes += 1;
                    }
                    Patch::AttrRemoved { path, name } => {
                        let slot = find_node_mut(&mut self.root, path)?;
                        let DomNode::Element { attrs, .. } = slot else {
                            return Err(FrontendError::InvalidPatchPath {
                                path: path.clone(),
                                reason: "không thể xóa thuộc tính trên nút Text".into(),
                            });
                        };
                        let before = attrs.len();
                        attrs.retain(|(k, _)| k != name);
                        if attrs.len() < before {
                            self.metrics.attr_removals += 1;
                        }
                    }
                    Patch::ChildInserted { path, index, node } => {
                        let parent = find_node_mut(&mut self.root, path)?;
                        let DomNode::Element { children, .. } = parent else {
                            return Err(FrontendError::InvalidPatchPath {
                                path: path.clone(),
                                reason: "nút cha không phải Element khi chèn con".into(),
                            });
                        };
                        if *index > children.len() {
                            return Err(FrontendError::InvalidPatchPath {
                                path: path.clone(),
                                reason: format!(
                                    "chỉ số chèn {index} vượt độ dài {}",
                                    children.len()
                                ),
                            });
                        }
                        let built = materialize_node(node, &mut self.metrics)?;
                        children.insert(*index, built);
                    }
                    Patch::ChildRemoved { path, index } => {
                        let parent = find_node_mut(&mut self.root, path)?;
                        let DomNode::Element { children, .. } = parent else {
                            return Err(FrontendError::InvalidPatchPath {
                                path: path.clone(),
                                reason: "nút cha không phải Element khi xóa con".into(),
                            });
                        };
                        if *index >= children.len() {
                            return Err(FrontendError::InvalidPatchPath {
                                path: path.clone(),
                                reason: format!(
                                    "chỉ số xóa {index} vượt độ dài {}",
                                    children.len()
                                ),
                            });
                        }
                        let removed = children.remove(*index);
                        self.metrics.nodes_removed += count_nodes(&removed);
                    }
                    Patch::ChildMoved { path, from, to } => {
                        let parent = find_node_mut(&mut self.root, path)?;
                        let DomNode::Element { children, .. } = parent else {
                            return Err(FrontendError::InvalidPatchPath {
                                path: path.clone(),
                                reason: "nút cha không phải Element khi di chuyển con".into(),
                            });
                        };
                        if *from >= children.len() || *to >= children.len() {
                            return Err(FrontendError::InvalidPatchPath {
                                path: path.clone(),
                                reason: format!(
                                    "chỉ số di chuyển ({from} -> {to}) vượt độ dài {}",
                                    children.len()
                                ),
                            });
                        }
                        let moved = children.remove(*from);
                        children.insert(*to, moved);
                        self.metrics.nodes_moved += 1;
                    }
                }
            }
            Ok(())
        }
    }

    fn materialize_node(
        vnode: &VirtualNode,
        metrics: &mut DomMetrics,
    ) -> Result<DomNode, FrontendError> {
        metrics.nodes_created += 1;
        match vnode {
            VirtualNode::Text(s) => Ok(DomNode::Text(s.clone())),
            VirtualNode::Element {
                tag,
                key: _,
                attrs,
                children,
            } => {
                validate_tag_name(tag)?;
                let mut verified_attrs = Vec::with_capacity(attrs.len());
                for (k, v) in attrs {
                    validate_attr_name(k)?;
                    validate_url_attr(k, v)?;
                    verified_attrs.push((k.clone(), v.clone()));
                }
                let mut built_children = Vec::with_capacity(children.len());
                for c in children {
                    built_children.push(materialize_node(c, metrics)?);
                }
                Ok(DomNode::Element {
                    tag: tag.clone(),
                    attrs: verified_attrs,
                    children: built_children,
                })
            }
        }
    }

    fn count_nodes(node: &DomNode) -> usize {
        match node {
            DomNode::Text(_) => 1,
            DomNode::Element { children, .. } => {
                1 + children.iter().map(count_nodes).sum::<usize>()
            }
        }
    }

    fn find_node_mut<'a>(
        root: &'a mut DomNode,
        path: &[usize],
    ) -> Result<&'a mut DomNode, FrontendError> {
        let mut current = root;
        for (depth, &idx) in path.iter().enumerate() {
            match current {
                DomNode::Element { children, .. } => {
                    if idx >= children.len() {
                        return Err(FrontendError::InvalidPatchPath {
                            path: path.to_vec(),
                            reason: format!(
                                "chỉ số con {idx} ở tầng {depth} vượt độ dài {}",
                                children.len()
                            ),
                        });
                    }
                    current = &mut children[idx];
                }
                DomNode::Text(_) => {
                    return Err(FrontendError::InvalidPatchPath {
                        path: path.to_vec(),
                        reason: format!("gặp nút Text ở tầng {depth}, không thể đi tiếp"),
                    });
                }
            }
        }
        Ok(current)
    }
}

// ============================================================================
// 6. MÔ PHỎNG BỘ NHỚ TUYẾN TÍNH WASM & CẦU NỐI ABI JS↔WASM
// ============================================================================

pub mod wasm_abi {
    /// Tay cầm số nguyên đại diện cho một đối tượng DOM nằm trong bảng `ExternRef` phía JS.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct JsHandle(pub u32);

    /// Lệnh ghi vào hàng đợi lô nhị phân trong bộ nhớ tuyến tính WASM.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AbiOp {
        SetText {
            handle: JsHandle,
            ptr: usize,
            len: usize,
        },
        SetAttr {
            handle: JsHandle,
            name_ptr: usize,
            name_len: usize,
            val_ptr: usize,
            val_len: usize,
        },
    }

    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct AbiMetrics {
        pub boundary_crossings: usize,
        pub utf8_bytes_written: usize,
        pub utf16_units_decoded: usize,
    }

    #[derive(Debug, Default, Clone)]
    struct SimulatedJsNode {
        text: String,
        attrs: Vec<(String, String)>,
    }

    /// Mô phỏng ranh giới giữa vùng nhớ tuyến tính UTF-8 của WebAssembly và DOM UTF-16 của JavaScript:
    /// cho thấy vì sao gom lô lệnh giúp giảm số lần vượt ranh giới WASM↔JS từ `O(n)` xuống `1`.
    #[derive(Debug, Default)]
    pub struct WasmDomBridge {
        linear_memory: Vec<u8>,
        handle_slab: Vec<Option<SimulatedJsNode>>,
        pending_ops: Vec<AbiOp>,
        metrics: AbiMetrics,
    }

    impl WasmDomBridge {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn alloc_node(&mut self, initial_text: &str) -> JsHandle {
            let id = self.handle_slab.len() as u32;
            self.handle_slab.push(Some(SimulatedJsNode {
                text: initial_text.to_string(),
                attrs: Vec::new(),
            }));
            JsHandle(id)
        }

        pub fn metrics(&self) -> AbiMetrics {
            self.metrics
        }

        pub fn linear_memory_len(&self) -> usize {
            self.linear_memory.len()
        }

        pub fn read_node_text(&self, handle: JsHandle) -> Option<&str> {
            self.handle_slab
                .get(handle.0 as usize)
                .and_then(|s| s.as_ref())
                .map(|n| n.text.as_str())
        }

        pub fn read_node_attr(&self, handle: JsHandle, name: &str) -> Option<&str> {
            self.handle_slab
                .get(handle.0 as usize)
                .and_then(|s| s.as_ref())
                .and_then(|n| {
                    n.attrs
                        .iter()
                        .find(|(k, _)| k == name)
                        .map(|(_, v)| v.as_str())
                })
        }

        /// Cách ngây thơ: mỗi lần cập nhật một nút phải vượt ranh giới WASM↔JS và giải mã UTF-8→UTF-16 ngay.
        pub fn write_text_unbatched(&mut self, handle: JsHandle, text: &str) -> bool {
            let (ptr, len) = self.write_linear_utf8(text);
            self.metrics.boundary_crossings += 1;
            self.apply_set_text(handle, ptr, len)
        }

        /// Cách tối ưu (kiểu Dioxus Sledgehammer / Leptos batch): ghi chuỗi vào bộ nhớ tuyến tính
        /// và đẩy opcode vào bộ đệm lô; chưa gọi JS cho tới `flush_batch`.
        pub fn queue_text_update(&mut self, handle: JsHandle, text: &str) {
            let (ptr, len) = self.write_linear_utf8(text);
            self.pending_ops.push(AbiOp::SetText { handle, ptr, len });
        }

        pub fn queue_attr_update(&mut self, handle: JsHandle, name: &str, value: &str) {
            let (name_ptr, name_len) = self.write_linear_utf8(name);
            let (val_ptr, val_len) = self.write_linear_utf8(value);
            self.pending_ops.push(AbiOp::SetAttr {
                handle,
                name_ptr,
                name_len,
                val_ptr,
                val_len,
            });
        }

        /// Xả toàn bộ hàng đợi lệnh sang JS trong ĐÚNG MỘT lần vượt ranh giới WASM↔JS.
        pub fn flush_batch(&mut self) -> usize {
            if self.pending_ops.is_empty() {
                return 0;
            }
            self.metrics.boundary_crossings += 1;
            let ops = std::mem::take(&mut self.pending_ops);
            let count = ops.len();
            for op in ops {
                match op {
                    AbiOp::SetText { handle, ptr, len } => {
                        self.apply_set_text(handle, ptr, len);
                    }
                    AbiOp::SetAttr {
                        handle,
                        name_ptr,
                        name_len,
                        val_ptr,
                        val_len,
                    } => {
                        let name = self.decode_slice_to_js(name_ptr, name_len);
                        let value = self.decode_slice_to_js(val_ptr, val_len);
                        if let Some(Some(node)) = self.handle_slab.get_mut(handle.0 as usize) {
                            if let Some((_, existing)) =
                                node.attrs.iter_mut().find(|(k, _)| k == &name)
                            {
                                *existing = value;
                            } else {
                                node.attrs.push((name, value));
                            }
                        }
                    }
                }
            }
            self.linear_memory.clear();
            count
        }

        fn write_linear_utf8(&mut self, s: &str) -> (usize, usize) {
            let ptr = self.linear_memory.len();
            let bytes = s.as_bytes();
            self.linear_memory.extend_from_slice(bytes);
            self.metrics.utf8_bytes_written += bytes.len();
            (ptr, bytes.len())
        }

        fn decode_slice_to_js(&mut self, ptr: usize, len: usize) -> String {
            let slice = &self.linear_memory[ptr..ptr + len];
            let s = String::from_utf8_lossy(slice).into_owned();
            // JS DOM lưu chuỗi theo UTF-16 code units; đếm chi phí chuyển đổi UTF-8 -> UTF-16.
            self.metrics.utf16_units_decoded += s.encode_utf16().count();
            s
        }

        fn apply_set_text(&mut self, handle: JsHandle, ptr: usize, len: usize) -> bool {
            let decoded = self.decode_slice_to_js(ptr, len);
            if let Some(Some(node)) = self.handle_slab.get_mut(handle.0 as usize) {
                node.text = decoded;
                true
            } else {
                false
            }
        }
    }
}

// ============================================================================
// 7. CHƯƠNG TRÌNH MINH HỌA CHÍNH
// ============================================================================

fn main() {
    println!("════════════════════════════════════════════════════════════════════════════");
    println!("   CHƯƠNG 62: PHÁT TRIỂN FRONTEND VỚI RUST & WEBASSEMBLY (SOTA v2)          ");
    println!("════════════════════════════════════════════════════════════════════════════");

    // 1. Đồ thị phản ứng không glitch & cắt lan truyền Memo
    let rt = Runtime::new();
    let base = rt.create_signal(2i64);
    let doubled = rt.create_memo({
        let base = base.clone();
        move || base.get() * 2
    });
    let tripled = rt.create_memo({
        let base = base.clone();
        move || base.get() * 3
    });
    let diamond_sum = rt.create_memo({
        let doubled = doubled.clone();
        let tripled = tripled.clone();
        move || doubled.get() + tripled.get()
    });

    let h1 = Rc::new(RefCell::new(DomText::default()));
    let eff = bind_text(&diamond_sum, Rc::clone(&h1), |v| {
        format!("Tổng kim cương: {v}")
    });
    println!("\n1. PHẢN ỨNG MỊN KHÔNG GLITCH (Leptos/SolidJS):");
    println!(
        "   Khởi tạo: \"{}\" (lần ghi DOM = {})",
        h1.borrow().content,
        h1.borrow().writes
    );

    base.set(5); // doubled=10, tripled=15 -> diamond_sum=25; effect chỉ chạy ĐÚNG 1 LẦN
    println!(
        "   Sau base=5: \"{}\" (lần ghi DOM = {}, tổng tính Memo = {})",
        h1.borrow().content,
        h1.borrow().writes,
        diamond_sum.computations()
    );
    base.set(5); // đặt lại cùng giá trị -> bỏ qua hoàn toàn
    println!(
        "   Đặt lại base=5: lần ghi DOM vẫn = {}",
        h1.borrow().writes
    );
    eff.dispose();

    // 2. Virtual DOM + Keyed Reconciliation + DomSimulator
    println!("\n2. VIRTUAL DOM + ĐỐI SOÁT CÓ KHÓA (React/Yew/Dioxus):");
    let old_list = todo_view(&[
        TodoItem {
            id: "1".into(),
            title: "Học Ownership".into(),
            done: false,
        },
        TodoItem {
            id: "2".into(),
            title: "Viết Router".into(),
            done: true,
        },
        TodoItem {
            id: "3".into(),
            title: "Đóng gói WASM".into(),
            done: false,
        },
    ]);
    let new_list = todo_view(&[
        TodoItem {
            id: "0".into(),
            title: "Cài Rust 2024".into(),
            done: true,
        },
        TodoItem {
            id: "1".into(),
            title: "Học Ownership".into(),
            done: false,
        },
        TodoItem {
            id: "2".into(),
            title: "Viết Router".into(),
            done: true,
        },
        TodoItem {
            id: "3".into(),
            title: "Đóng gói WASM".into(),
            done: false,
        },
    ]);
    let mut sim = DomSimulator::from_vdom(&old_list).expect("VDOM hợp lệ");
    sim.reset_metrics();
    let patches = diff(&old_list, &new_list, vec![]);
    sim.apply_patches(&patches).expect("áp bản vá thành công");
    println!(
        "   Chèn đầu danh sách có khóa -> số bản vá = {}, đột biến DOM = {:?}",
        patches.len(),
        sim.metrics()
    );
    assert_eq!(sim.to_html(), new_list.to_html());

    // 3. Chống XSS đa ngữ cảnh
    println!("\n3. PHÒNG THỦ XSS ĐA NGỮ CẢNH (Chương 57):");
    let safe_node = VirtualNode::element(
        "p",
        vec![("data-role", "comment\"")],
        vec![VirtualNode::text("<script>alert(1)</script>")],
    );
    println!(
        "   Văn bản thoát an toàn: {}",
        safe_node.try_to_html().unwrap().as_str()
    );
    let evil_link = VirtualNode::element("a", vec![("href", "java\tscript:alert(1)")], vec![]);
    println!("   Chặn liên kết độc: {:?}", evil_link.try_to_html());

    // 4. Cầu nối ABI WASM↔JS
    println!("\n4. CẦU NỐI BỘ NHỚ TUYẾN TÍNH WASM↔JS:");
    let mut bridge = WasmDomBridge::new();
    let n1 = bridge.alloc_node("");
    let n2 = bridge.alloc_node("");
    bridge.queue_text_update(n1, "Xin chào WASM");
    bridge.queue_text_update(n2, "Đếm: 42 🚀");
    let flushed = bridge.flush_batch();
    println!(
        "   Xả lô {} lệnh: số lần vượt ranh giới WASM↔JS = {} (UTF-8 = {} B, UTF-16 = {} đơn vị)",
        flushed,
        bridge.metrics().boundary_crossings,
        bridge.metrics().utf8_bytes_written,
        bridge.metrics().utf16_units_decoded
    );
}

// ============================================================================
// 8. KIỂM THỬ ĐƠN VỊ TẤT ĐỊNH (>= 24 TESTS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signal_stores_skips_same_value_and_updates() {
        let rt = Runtime::new();
        let count = rt.create_signal(10i64);
        assert_eq!(count.get(), 10);
        assert_eq!(count.version(), 0);

        assert!(!count.try_set(10).unwrap(), "cùng giá trị phải trả false");
        assert_eq!(count.version(), 0);

        assert!(count.try_set(20).unwrap());
        assert_eq!(count.get(), 20);
        assert_eq!(count.version(), 1);

        count.update(|n| n + 5);
        assert_eq!(count.get(), 25);
        assert_eq!(count.version(), 2);
    }

    #[test]
    fn memo_tracks_dependencies_automatically_and_caches() {
        let rt = Runtime::new();
        let price = rt.create_signal(100i64);
        let tax = rt.create_memo({
            let price = price.clone();
            move || price.get() * 10 / 100
        });

        assert_eq!(tax.get(), 10);
        assert_eq!(tax.get(), 10);
        assert_eq!(tax.computations(), 1, "đọc lặp lại phải lấy từ cache");

        price.set(100);
        assert_eq!(tax.get(), 10);
        assert_eq!(tax.computations(), 1);

        price.set(200);
        assert_eq!(tax.get(), 20);
        assert_eq!(tax.computations(), 2);
    }

    #[test]
    fn memo_equality_cutoff_skips_downstream_effect() {
        let rt = Runtime::new();
        let count = rt.create_signal(2i64);
        let is_even = rt.create_memo({
            let count = count.clone();
            move || count.get() % 2 == 0
        });

        let node = Rc::new(RefCell::new(DomText::default()));
        let _eff = bind_text(&is_even, Rc::clone(&node), |even| {
            if *even {
                "chẵn".into()
            } else {
                "lẻ".into()
            }
        });
        assert_eq!(node.borrow().content, "chẵn");
        assert_eq!(node.borrow().writes, 1);

        // 2 -> 4: giá trị nguồn đổi nhưng đầu ra `is_even` vẫn là `true` -> cắt lan truyền!
        count.set(4);
        assert_eq!(is_even.computations(), 2);
        assert_eq!(is_even.version(), 1);
        assert_eq!(
            node.borrow().writes,
            1,
            "không được ghi DOM khi Memo không đổi"
        );
        assert_eq!(rt.stats().skipped_effects, 1);

        // 4 -> 5: `is_even` đổi thành `false` -> ghi DOM 1 lần
        count.set(5);
        assert_eq!(node.borrow().content, "lẻ");
        assert_eq!(node.borrow().writes, 2);
    }

    #[test]
    fn diamond_dependency_and_batch_are_glitch_free() {
        let rt = Runtime::new();
        let base = rt.create_signal(1i64);
        let left = rt.create_memo({
            let base = base.clone();
            move || base.get() * 2
        });
        let right = rt.create_memo({
            let base = base.clone();
            move || base.get() * 3
        });
        let combined = rt.create_memo({
            let left = left.clone();
            let right = right.clone();
            move || left.get() + right.get()
        });

        let log: Rc<RefCell<Vec<i64>>> = Rc::new(RefCell::new(Vec::new()));
        let _eff = rt.create_effect({
            let combined = combined.clone();
            let log = Rc::clone(&log);
            move || log.borrow_mut().push(combined.get())
        });
        assert_eq!(*log.borrow(), vec![5]);

        // Đổi `base` 1 -> 10: KHÔNG được xuất hiện trạng thái trung gian (20+3=23 hay 2+30=32)!
        base.set(10);
        assert_eq!(*log.borrow(), vec![5, 50]);

        // Gộp hai tín hiệu rời qua `batch` cũng chỉ chạy effect đúng 1 lần sau cùng.
        let a = rt.create_signal(1i64);
        let b = rt.create_signal(2i64);
        let sum_log: Rc<RefCell<Vec<i64>>> = Rc::new(RefCell::new(Vec::new()));
        let _sum_eff = rt.create_effect({
            let a = a.clone();
            let b = b.clone();
            let sum_log = Rc::clone(&sum_log);
            move || sum_log.borrow_mut().push(a.get() + b.get())
        });
        rt.batch(|| {
            a.set(10);
            b.set(20);
        });
        assert_eq!(*sum_log.borrow(), vec![3, 30]);
    }

    #[test]
    fn dynamic_branch_tracking_drops_stale_dependencies() {
        let rt = Runtime::new();
        let show_a = rt.create_signal(true);
        let a = rt.create_signal(1i64);
        let b = rt.create_signal(100i64);

        let runs = Rc::new(RefCell::new(0u32));
        let observed = Rc::new(RefCell::new(0i64));
        let _eff = rt.create_effect({
            let show_a = show_a.clone();
            let a = a.clone();
            let b = b.clone();
            let runs = Rc::clone(&runs);
            let observed = Rc::clone(&observed);
            move || {
                *runs.borrow_mut() += 1;
                *observed.borrow_mut() = if show_a.get() { a.get() } else { b.get() };
            }
        });
        assert_eq!((*runs.borrow(), *observed.borrow()), (1, 1));

        // Đang ở nhánh `a`, đổi `b` không kích hoạt effect!
        b.set(200);
        assert_eq!(*runs.borrow(), 1);

        // Chuyển nhánh sang `b`, từ đây đổi `a` không còn kích hoạt effect nữa!
        show_a.set(false);
        assert_eq!((*runs.borrow(), *observed.borrow()), (2, 200));
        a.set(999);
        assert_eq!(*runs.borrow(), 2);
        b.set(300);
        assert_eq!((*runs.borrow(), *observed.borrow()), (3, 300));
    }

    #[test]
    fn reentrant_signal_set_inside_effect_does_not_panic() {
        let rt = Runtime::new();
        let input = rt.create_signal(0i64);
        let doubled = rt.create_signal(0i64);

        let _eff = rt.create_effect({
            let input = input.clone();
            let doubled = doubled.clone();
            move || {
                // Ghi vào tín hiệu khác ngay trong effect (mô hình truyền thống dùng RefCell dễ panic).
                doubled.set(input.get() * 2);
            }
        });
        assert_eq!(doubled.get(), 0);
        input.set(7);
        assert_eq!(doubled.get(), 14);
    }

    #[test]
    fn cycle_detection_returns_error_without_stack_overflow() {
        let rt = Runtime::new();
        let cell: Rc<RefCell<Option<Memo<i64>>>> = Rc::new(RefCell::new(None));
        let m = rt.create_try_memo({
            let cell = Rc::clone(&cell);
            move || {
                let self_ref = cell.borrow().clone().expect("đã gán");
                self_ref.try_get()
            }
        });
        *cell.borrow_mut() = Some(m.clone());

        assert_eq!(
            m.try_get(),
            Err(FrontendError::CycleDetected { memo_id: 0 })
        );
    }

    #[test]
    fn disposing_effect_and_signal_stops_notifications() {
        let rt = Runtime::new();
        let count = rt.create_signal(0i64);
        let node = Rc::new(RefCell::new(DomText::default()));
        let eff = bind_text(&count, Rc::clone(&node), |n| format!("{n}"));
        assert!(eff.is_active());
        assert_eq!(eff.runs(), 1);

        eff.dispose();
        assert!(!eff.is_active());
        count.set(10);
        assert_eq!(node.borrow().content, "0");
        assert_eq!(node.borrow().writes, 1);

        count.dispose();
        assert!(matches!(
            count.try_get(),
            Err(FrontendError::DisposedNode { kind: "Signal", .. })
        ));
    }

    #[test]
    fn escape_html_is_single_pass_and_prevents_double_escaping() {
        let raw = "5 < 10 & 'x' == \"y\"";
        let escaped = escape_html_text(raw);
        assert_eq!(escaped, "5 &lt; 10 &amp; &#39;x&#39; == &quot;y&quot;");
        assert!(!escaped.contains("&amp;lt;"));
    }

    #[test]
    fn safe_html_blocks_script_tag_and_xss_urls() {
        let evil_text = VirtualNode::text("<script>alert(1)</script>");
        let rendered = evil_text.try_to_html().unwrap();
        assert_eq!(rendered.as_str(), "&lt;script&gt;alert(1)&lt;/script&gt;");

        let bad_tag = VirtualNode::element("div><script", vec![], vec![]);
        assert!(matches!(
            bad_tag.try_to_html(),
            Err(FrontendError::InvalidTagName(_))
        ));

        let bad_attr = VirtualNode::element("div", vec![("on click", "x")], vec![]);
        assert!(matches!(
            bad_attr.try_to_html(),
            Err(FrontendError::InvalidAttrName(_))
        ));

        let obfuscated_js_url =
            VirtualNode::element("a", vec![("href", " \tJaVa\nScRiPt:alert(1)")], vec![]);
        assert!(matches!(
            obfuscated_js_url.try_to_html(),
            Err(FrontendError::UnsafeUrlScheme { .. })
        ));

        let valid_url =
            VirtualNode::element("a", vec![("href", "https://example.org/docs")], vec![]);
        assert!(valid_url.try_to_html().is_ok());
    }

    #[test]
    fn diff_identical_trees_yields_zero_patches() {
        let rt = Runtime::new();
        let tree = counter_view(&CounterState {
            count: rt.create_signal(5),
        });
        assert!(diff(&tree, &tree.clone(), vec![]).is_empty());
    }

    #[test]
    fn diff_detects_counter_text_change_only() {
        let rt = Runtime::new();
        let a = counter_view(&CounterState {
            count: rt.create_signal(3),
        });
        let b = counter_view(&CounterState {
            count: rt.create_signal(4),
        });
        let patches = diff(&a, &b, vec![]);
        assert_eq!(
            patches,
            vec![Patch::TextChanged {
                path: vec![0, 0],
                text: "Đếm: 4".into()
            }]
        );
    }

    #[test]
    fn diff_detects_added_changed_and_removed_attributes() {
        let old = VirtualNode::element("li", vec![("class", "todo"), ("id", "a")], vec![]);
        let new = VirtualNode::element("li", vec![("class", "done"), ("data-x", "1")], vec![]);
        let patches = diff(&old, &new, vec![]);
        assert_eq!(patches.len(), 3);
        assert!(patches.contains(&Patch::AttrChanged {
            path: vec![],
            name: "class".into(),
            value: "done".into(),
        }));
        assert!(patches.contains(&Patch::AttrChanged {
            path: vec![],
            name: "data-x".into(),
            value: "1".into(),
        }));
        assert!(patches.contains(&Patch::AttrRemoved {
            path: vec![],
            name: "id".into(),
        }));
    }

    #[test]
    fn diff_positional_insert_and_remove_children() {
        let old = VirtualNode::element("ul", vec![], vec![VirtualNode::text("a")]);
        let new = VirtualNode::element(
            "ul",
            vec![],
            vec![VirtualNode::text("a"), VirtualNode::text("b")],
        );
        assert_eq!(
            diff(&old, &new, vec![]),
            vec![Patch::ChildInserted {
                path: vec![],
                index: 1,
                node: VirtualNode::text("b"),
            }]
        );
        assert_eq!(
            diff(&new, &old, vec![]),
            vec![Patch::ChildRemoved {
                path: vec![],
                index: 1,
            }]
        );
    }

    #[test]
    fn diff_replaces_when_tag_or_key_differs() {
        let a = VirtualNode::element("div", vec![], vec![]);
        let b = VirtualNode::element("span", vec![], vec![]);
        assert!(matches!(diff(&a, &b, vec![])[0], Patch::Replaced { .. }));

        let k1 = VirtualNode::keyed_element("li", "1", vec![], vec![]);
        let k2 = VirtualNode::keyed_element("li", "2", vec![], vec![]);
        assert!(matches!(diff(&k1, &k2, vec![])[0], Patch::Replaced { .. }));
    }

    #[test]
    fn keyed_prepend_inserts_only_new_item_without_rewriting_siblings() {
        let old = todo_view(&[
            TodoItem {
                id: "1".into(),
                title: "A".into(),
                done: false,
            },
            TodoItem {
                id: "2".into(),
                title: "B".into(),
                done: false,
            },
            TodoItem {
                id: "3".into(),
                title: "C".into(),
                done: false,
            },
        ]);
        let new = todo_view(&[
            TodoItem {
                id: "0".into(),
                title: "Mới".into(),
                done: true,
            },
            TodoItem {
                id: "1".into(),
                title: "A".into(),
                done: false,
            },
            TodoItem {
                id: "2".into(),
                title: "B".into(),
                done: false,
            },
            TodoItem {
                id: "3".into(),
                title: "C".into(),
                done: false,
            },
        ]);
        let patches = diff(&old, &new, vec![]);
        assert_eq!(patches.len(), 1);
        assert!(matches!(
            &patches[0],
            Patch::ChildInserted { path, index: 0, .. } if path.is_empty()
        ));

        let mut sim = DomSimulator::from_vdom(&old).unwrap();
        sim.reset_metrics();
        sim.apply_patches(&patches).unwrap();
        assert_eq!(sim.to_html(), new.to_html());
        assert_eq!(sim.metrics().text_writes, 0);
        assert_eq!(sim.metrics().nodes_moved, 0);
        assert_eq!(sim.metrics().nodes_created, 2); // <li> mới + Text con
    }

    #[test]
    fn keyed_reorder_reverse_and_remove_preserves_dom_equivalence() {
        let old = todo_view(&[
            TodoItem {
                id: "a".into(),
                title: "Một".into(),
                done: false,
            },
            TodoItem {
                id: "b".into(),
                title: "Hai".into(),
                done: false,
            },
            TodoItem {
                id: "c".into(),
                title: "Ba".into(),
                done: true,
            },
            TodoItem {
                id: "d".into(),
                title: "Bốn".into(),
                done: false,
            },
        ]);
        let new = todo_view(&[
            TodoItem {
                id: "c".into(),
                title: "Ba".into(),
                done: false,
            },
            TodoItem {
                id: "a".into(),
                title: "Một".into(),
                done: false,
            },
            TodoItem {
                id: "e".into(),
                title: "Năm".into(),
                done: true,
            },
        ]);
        let patches = diff(&old, &new, vec![]);
        let mut sim = DomSimulator::from_vdom(&old).unwrap();
        sim.reset_metrics();
        sim.apply_patches(&patches).unwrap();

        assert_eq!(sim.to_html(), new.to_html());
        assert_eq!(
            sim.metrics().text_writes,
            0,
            "khóa cũ không bị ghi lại văn bản"
        );
        assert_eq!(
            sim.metrics().attr_writes,
            1,
            "chỉ đổi thuộc tính class của mục `c`"
        );
    }

    #[test]
    fn dom_simulator_apply_patches_matches_arbitrary_complex_tree_diff() {
        let old = VirtualNode::element(
            "section",
            vec![("id", "app"), ("data-v", "1")],
            vec![
                VirtualNode::element("h1", vec![], vec![VirtualNode::text("Cũ")]),
                VirtualNode::element(
                    "div",
                    vec![("class", "box")],
                    vec![
                        VirtualNode::text("a"),
                        VirtualNode::text("b"),
                        VirtualNode::text("c"),
                    ],
                ),
            ],
        );
        let new = VirtualNode::element(
            "section",
            vec![("id", "app"), ("role", "main")],
            vec![
                VirtualNode::element("h2", vec![], vec![VirtualNode::text("Mới")]),
                VirtualNode::element(
                    "div",
                    vec![("class", "box active")],
                    vec![VirtualNode::text("a"), VirtualNode::text("d")],
                ),
                VirtualNode::element("footer", vec![], vec![VirtualNode::text("hết")]),
            ],
        );
        let patches = diff(&old, &new, vec![]);
        let mut sim = DomSimulator::from_vdom(&old).unwrap();
        sim.apply_patches(&patches).unwrap();
        assert_eq!(sim.to_html(), new.to_html());
    }

    #[test]
    fn dom_simulator_rejects_out_of_bounds_patch_and_xss_patch() {
        let base = VirtualNode::element("div", vec![], vec![VirtualNode::text("hi")]);
        let mut sim = DomSimulator::from_vdom(&base).unwrap();

        let bad_path = vec![Patch::TextChanged {
            path: vec![5],
            text: "oops".into(),
        }];
        assert!(matches!(
            sim.apply_patches(&bad_path),
            Err(FrontendError::InvalidPatchPath { .. })
        ));

        let xss_attr = vec![Patch::AttrChanged {
            path: vec![],
            name: "href".into(),
            value: "javascript:evil()".into(),
        }];
        assert!(matches!(
            sim.apply_patches(&xss_attr),
            Err(FrontendError::UnsafeUrlScheme { .. })
        ));
    }

    #[test]
    fn wasm_bridge_batching_reduces_boundary_crossings_to_one() {
        let mut unbatched = WasmDomBridge::new();
        let u1 = unbatched.alloc_node("");
        let u2 = unbatched.alloc_node("");
        let u3 = unbatched.alloc_node("");
        assert!(unbatched.write_text_unbatched(u1, "A"));
        assert!(unbatched.write_text_unbatched(u2, "B"));
        assert!(unbatched.write_text_unbatched(u3, "C"));
        assert_eq!(unbatched.metrics().boundary_crossings, 3);

        let mut batched = WasmDomBridge::new();
        let b1 = batched.alloc_node("");
        let b2 = batched.alloc_node("");
        let b3 = batched.alloc_node("");
        batched.queue_text_update(b1, "A");
        batched.queue_text_update(b2, "B");
        batched.queue_text_update(b3, "C");
        batched.queue_attr_update(b1, "class", "hot");
        assert_eq!(batched.metrics().boundary_crossings, 0);
        assert!(batched.linear_memory_len() > 0);

        let ops = batched.flush_batch();
        assert_eq!(ops, 4);
        assert_eq!(batched.metrics().boundary_crossings, 1);
        assert_eq!(batched.linear_memory_len(), 0);
        assert_eq!(batched.read_node_text(b1), Some("A"));
        assert_eq!(batched.read_node_attr(b1, "class"), Some("hot"));
    }

    #[test]
    fn wasm_bridge_accounts_for_utf8_vs_utf16_surrogate_pairs() {
        let mut bridge = WasmDomBridge::new();
        let handle = bridge.alloc_node("");
        // "Đếm 🚀": 11 byte UTF-8 (Đ=2, ế=3, m=1, ' '=1, 🚀=4), nhưng 6 code unit UTF-16.
        let sample = "Đếm 🚀";
        bridge.write_text_unbatched(handle, sample);
        assert_eq!(bridge.metrics().utf8_bytes_written, sample.len());
        assert_eq!(
            bridge.metrics().utf16_units_decoded,
            sample.encode_utf16().count()
        );
        assert_eq!(bridge.read_node_text(handle), Some(sample));
    }

    #[test]
    fn nested_batch_flushes_only_once_at_outermost_exit() {
        let rt = Runtime::new();
        let a = rt.create_signal(1i64);
        let b = rt.create_signal(1i64);
        let log = Rc::new(RefCell::new(Vec::new()));
        let _eff = rt.create_effect({
            let a = a.clone();
            let b = b.clone();
            let log = Rc::clone(&log);
            move || log.borrow_mut().push(a.get() + b.get())
        });

        rt.batch(|| {
            a.set(10);
            rt.batch(|| {
                b.set(20);
            });
            // Chưa thoát batch ngoài cùng -> effect chưa chạy thêm lần nào!
            assert_eq!(log.borrow().len(), 1);
            a.set(100);
        });
        assert_eq!(*log.borrow(), vec![2, 120]);
    }

    #[test]
    fn disposed_memo_returns_disposed_error() {
        let rt = Runtime::new();
        let s = rt.create_signal(3i64);
        let m = rt.create_memo({
            let s = s.clone();
            move || s.get() * 10
        });
        assert_eq!(m.get(), 30);
        m.dispose();
        assert_eq!(
            m.try_get(),
            Err(FrontendError::DisposedNode {
                kind: "Memo",
                id: 0
            })
        );
    }

    #[test]
    fn mixed_keyed_and_unkeyed_children_reconcile_cleanly() {
        let old = VirtualNode::element(
            "div",
            vec![],
            vec![
                VirtualNode::text("Tiêu đề"),
                VirtualNode::keyed_element("span", "k1", vec![], vec![VirtualNode::text("Một")]),
                VirtualNode::keyed_element("span", "k2", vec![], vec![VirtualNode::text("Hai")]),
            ],
        );
        let new = VirtualNode::element(
            "div",
            vec![],
            vec![
                VirtualNode::keyed_element("span", "k2", vec![], vec![VirtualNode::text("Hai")]),
                VirtualNode::text("Tiêu đề mới"),
                VirtualNode::keyed_element("span", "k1", vec![], vec![VirtualNode::text("Một")]),
            ],
        );
        let patches = diff(&old, &new, vec![]);
        let mut sim = DomSimulator::from_vdom(&old).unwrap();
        sim.apply_patches(&patches).unwrap();
        assert_eq!(sim.to_html(), new.to_html());
    }

    #[test]
    fn safe_html_constructors_and_dom_metrics_track_cost_accurately() {
        let raw = SafeHtml::escaped_text("<a>&\"'");
        assert_eq!(raw.as_str(), "&lt;a&gt;&amp;&quot;&#39;");
        let static_safe = SafeHtml::from_trusted_static("<b>ok</b>");
        assert_eq!(static_safe.into_string(), "<b>ok</b>");

        let v1 = VirtualNode::element("div", vec![("id", "box")], vec![VirtualNode::text("1")]);
        let v2 = VirtualNode::element(
            "div",
            vec![("id", "box"), ("class", "on")],
            vec![VirtualNode::text("2")],
        );
        let mut sim = DomSimulator::from_vdom(&v1).unwrap();
        assert_eq!(sim.metrics().nodes_created, 2);
        sim.reset_metrics();
        sim.apply_patches(&diff(&v1, &v2, vec![])).unwrap();
        let m = sim.metrics();
        assert_eq!(m.attr_writes, 1);
        assert_eq!(m.text_writes, 1);
        assert_eq!(m.total_mutations(), 2);
    }
}
