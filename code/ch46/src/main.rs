#![forbid(unsafe_code)]

//! Chương 46: Trình biên dịch là Trọng tài Tối cao — Tự sửa lỗi cùng AI & Tái cấu trúc mã nguồn
//! (`Compiler as Supreme Arbiter: AI Self-Correction & Refactoring`).
//!
//! Kiến trúc ba mô-đun thuần `std` mô phỏng một đường ống kiểm chứng tự động chuẩn sản xuất:
//! - [`diagnostic_parser`]: Giải mã chẩn đoán 4 tầng của `rustc`, phân biệt sửa chữa kiến trúc
//!   (`note:`) với băng dính cơ học (`help: .clone()`), và phân loại ưu tiên lỗi gốc.
//! - [`self_correction`]: Bộ kiểm duyệt [`PatchGuard`], máy quét từ vựng mã Rust thuần `std`, và
//!   động cơ vòng lặp tự sửa lỗi 3 cổng (`rustc` + `clippy` + `tests`) có phát hiện dao động.
//! - [`refactoring_bench`]: Đối chiếu định lượng tái cấu trúc Zero-Copy (`&'a str`), đường ống
//!   Iterator (`filter`/`map`/`fold`/`checked_div`), phân tích độ trễ `MetricsAnalyzer`, và kiểm
//!   toán vệ sinh tái cấu trúc [`audit_refactor_diff`].

pub mod diagnostic_parser {
    use std::collections::BTreeMap;
    use std::fmt::{self, Display};

    /// Mức độ nghiêm trọng của một thông điệp chẩn đoán từ `rustc`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum DiagnosticLevel {
        Error,
        Warning,
        Note,
        Help,
    }

    impl Display for DiagnosticLevel {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let s = match self {
                Self::Error => "error",
                Self::Warning => "warning",
                Self::Note => "note",
                Self::Help => "help",
            };
            f.write_str(s)
        }
    }

    /// Phân nhóm gốc rễ các lỗi biên dịch Rust thường gặp trong quy trình AI Self-Correction.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum DiagnosticCategory {
        TypeOrTraitContract,
        OwnershipMove,
        BorrowConflict,
        LifetimeScope,
        MutabilityOrDestructor,
        Other,
    }

    impl DiagnosticCategory {
        /// Thứ hạng ưu tiên sửa lỗi (nhỏ hơn = sửa trước để tránh lỗi dây chuyền).
        pub fn priority_rank(self) -> u8 {
            match self {
                Self::TypeOrTraitContract => 0,
                Self::OwnershipMove => 1,
                Self::BorrowConflict => 2,
                Self::LifetimeScope => 3,
                Self::MutabilityOrDestructor => 4,
                Self::Other => 5,
            }
        }

        /// Tên hiển thị ngắn gọn của nhóm lỗi.
        pub fn label(self) -> &'static str {
            match self {
                Self::TypeOrTraitContract => "Hợp đồng Kiểu & Trait",
                Self::OwnershipMove => "Sở hữu & Di chuyển (Move)",
                Self::BorrowConflict => "Xung đột Vay mượn (Borrow)",
                Self::LifetimeScope => "Vòng đời Tham chiếu (Lifetime)",
                Self::MutabilityOrDestructor => "Khả biến & Hàm hủy (Mut/Drop)",
                Self::Other => "Lỗi Cú pháp/Khác",
            }
        }
    }

    impl Display for DiagnosticCategory {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.label())
        }
    }

    /// Lỗi khi phân tích cú pháp thông báo chẩn đoán của trình biên dịch.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DiagnosticParseError {
        EmptyInput,
        InvalidErrorCode(String),
        NoDiagnosticsFound,
    }

    impl Display for DiagnosticParseError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyInput => write!(f, "đầu vào chẩn đoán `rustc` đang rỗng"),
                Self::InvalidErrorCode(raw) => {
                    write!(f, "mã lỗi `{raw}` không đúng định dạng chuẩn E0xxx")
                }
                Self::NoDiagnosticsFound => {
                    write!(f, "không tìm thấy mục chẩn đoán error/warning nào hợp lệ")
                }
            }
        }
    }

    impl std::error::Error for DiagnosticParseError {}

    /// Mã lỗi `rustc` đã được kiểm chứng đúng khuôn dạng `E` + 4 chữ số thập phân (ví dụ `E0382`).
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ErrorCode(String);

    impl ErrorCode {
        /// Kiểm chứng và khởi tạo `ErrorCode` chuẩn hóa.
        pub fn parse(raw: &str) -> Result<Self, DiagnosticParseError> {
            let trimmed = raw.trim();
            let bytes = trimmed.as_bytes();
            if bytes.len() == 5 && bytes[0] == b'E' && bytes[1..].iter().all(|b| b.is_ascii_digit())
            {
                Ok(Self(trimmed.to_string()))
            } else {
                Err(DiagnosticParseError::InvalidErrorCode(trimmed.to_string()))
            }
        }

        /// Trả về lát cắt chuỗi mã lỗi (ví dụ `"E0382"`).
        pub fn as_str(&self) -> &str {
            &self.0
        }

        /// Phân loại nhóm nguyên nhân gốc rễ dựa trên mã lỗi `rustc`.
        pub fn category(&self) -> DiagnosticCategory {
            match self.0.as_str() {
                "E0061" | "E0277" | "E0308" | "E0412" | "E0425" | "E0432" | "E0433" | "E0599" => {
                    DiagnosticCategory::TypeOrTraitContract
                }
                "E0382" | "E0505" | "E0507" | "E0508" | "E0509" => {
                    DiagnosticCategory::OwnershipMove
                }
                "E0499" | "E0502" | "E0503" | "E0506" => DiagnosticCategory::BorrowConflict,
                "E0106" | "E0515" | "E0597" | "E0621" | "E0716" => {
                    DiagnosticCategory::LifetimeScope
                }
                "E0384" | "E0596" | "E0184" | "E0040" => DiagnosticCategory::MutabilityOrDestructor,
                _ => DiagnosticCategory::Other,
            }
        }
    }

    impl Display for ErrorCode {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// Tọa độ mã nguồn gắn với một thông điệp chẩn đoán (`file:line:column`).
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
    pub struct SpanLocation {
        pub file: String,
        pub line: usize,
        pub column: usize,
    }

    impl SpanLocation {
        /// Phân giải dòng `--> path/to/file.rs:18:30` (hỗ trợ cả đường dẫn Windows có `:`).
        pub fn parse_arrow_line(line_text: &str) -> Option<Self> {
            let rest = line_text.trim().strip_prefix("-->")?.trim();
            let mut parts = rest.rsplitn(3, ':');
            let col_str = parts.next()?.trim();
            let line_str = parts.next()?.trim();
            let file = parts.next()?.trim();
            if file.is_empty() {
                return None;
            }
            let column = col_str.parse::<usize>().ok()?;
            let line = line_str.parse::<usize>().ok()?;
            Some(Self {
                file: file.to_string(),
                line,
                column,
            })
        }
    }

    /// Chiến lược sửa lỗi rút ra từ cặp `note:` (kiến trúc) và `help:` (gợi ý cục bộ).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FixStrategy {
        ArchitecturalBorrow,
        LifetimeAnnotation,
        OwnedReturn,
        ScopeSeparation,
        ContractAlignment,
        MechanicalCloneBandAid,
        MechanicalSuppression,
        GeneralFix,
    }

    impl FixStrategy {
        /// Kiểm tra xem chiến lược có phải là cách sửa kiến trúc thực sự hay chỉ là băng dính.
        pub fn is_architectural(self) -> bool {
            !matches!(
                self,
                Self::MechanicalCloneBandAid | Self::MechanicalSuppression
            )
        }
    }

    /// Cấu trúc biểu diễn một thông điệp chẩn đoán hoàn chỉnh từ `rustc`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RustcDiagnostic {
        pub code: Option<ErrorCode>,
        pub level: DiagnosticLevel,
        pub message: String,
        pub primary_span: Option<SpanLocation>,
        pub notes: Vec<String>,
        pub helps: Vec<String>,
        pub recommended_strategy: FixStrategy,
    }

    impl RustcDiagnostic {
        /// Kiểm tra xem phần `help:` của `rustc` có chứa gợi ý băng dính `.clone()` hay không.
        pub fn has_clone_band_aid_hint(&self) -> bool {
            self.helps.iter().any(|h| {
                let lower = h.to_ascii_lowercase();
                lower.contains("cloning") || lower.contains(".clone()")
            })
        }

        /// Trả về nhóm phân loại của lỗi (nếu không có mã lỗi thì xếp vào `Other`).
        pub fn category(&self) -> DiagnosticCategory {
            self.code
                .as_ref()
                .map_or(DiagnosticCategory::Other, ErrorCode::category)
        }
    }

    fn classify_strategy(
        code: Option<&ErrorCode>,
        notes: &[String],
        helps: &[String],
    ) -> FixStrategy {
        let notes_joined = notes.join(" ").to_ascii_lowercase();
        let helps_joined = helps.join(" ").to_ascii_lowercase();

        // Ưu tiên phân tích `note:` kiến trúc và bản chất mã lỗi trước `help:` máy móc.
        if notes_joined.contains("borrow instead")
            || notes_joined.contains("changing this parameter")
            || notes_joined.contains("take a reference")
        {
            return FixStrategy::ArchitecturalBorrow;
        }
        if let Some(c) = code {
            match c.as_str() {
                "E0515" => return FixStrategy::OwnedReturn,
                "E0502" | "E0499" | "E0505" => return FixStrategy::ScopeSeparation,
                "E0106" | "E0597" | "E0621" | "E0716" => return FixStrategy::LifetimeAnnotation,
                "E0061" | "E0277" | "E0308" | "E0599" => return FixStrategy::ContractAlignment,
                _ => {}
            }
        }
        if notes_joined.contains("lifetime") || helps_joined.contains("lifetime") {
            return FixStrategy::LifetimeAnnotation;
        }
        if helps_joined.contains("cloning") || helps_joined.contains(".clone()") {
            return FixStrategy::MechanicalCloneBandAid;
        }
        if helps_joined.contains("#[allow(")
            || helps_joined.contains("prefix it with an underscore")
        {
            return FixStrategy::MechanicalSuppression;
        }
        FixStrategy::GeneralFix
    }

    fn parse_header_line(line: &str) -> Option<(DiagnosticLevel, Option<ErrorCode>, String)> {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("error[") {
            let close_idx = rest.find(']')?;
            let code_raw = &rest[..close_idx];
            let code = ErrorCode::parse(code_raw).ok()?;
            let after_bracket = rest[close_idx + 1..].trim_start();
            let msg = after_bracket.strip_prefix(':')?.trim().to_string();
            return Some((DiagnosticLevel::Error, Some(code), msg));
        }
        if let Some(rest) = trimmed.strip_prefix("error:") {
            let msg = rest.trim();
            // Bỏ qua dòng tổng kết của rustc như "error: aborting due to N previous errors"
            // hoặc "error: could not compile ..."
            if msg.starts_with("aborting due to") || msg.starts_with("could not compile") {
                return None;
            }
            return Some((DiagnosticLevel::Error, None, msg.to_string()));
        }
        if let Some(rest) = trimmed.strip_prefix("warning:") {
            let msg = rest.trim();
            if msg.ends_with("warning emitted") || msg.ends_with("warnings emitted") {
                return None;
            }
            return Some((DiagnosticLevel::Warning, None, msg.to_string()));
        }
        None
    }

    /// Phân tích toàn bộ luồng văn bản `stderr` của `rustc` thành danh sách [`RustcDiagnostic`].
    pub fn parse_rustc_diagnostics(
        raw_stderr: &str,
    ) -> Result<Vec<RustcDiagnostic>, DiagnosticParseError> {
        if raw_stderr.trim().is_empty() {
            return Err(DiagnosticParseError::EmptyInput);
        }

        struct Builder {
            code: Option<ErrorCode>,
            level: DiagnosticLevel,
            message: String,
            primary_span: Option<SpanLocation>,
            notes: Vec<String>,
            helps: Vec<String>,
        }

        let mut diags = Vec::new();
        let mut current: Option<Builder> = None;

        let flush = |cur: Option<Builder>, out: &mut Vec<RustcDiagnostic>| {
            if let Some(b) = cur {
                let strategy = classify_strategy(b.code.as_ref(), &b.notes, &b.helps);
                out.push(RustcDiagnostic {
                    code: b.code,
                    level: b.level,
                    message: b.message,
                    primary_span: b.primary_span,
                    notes: b.notes,
                    helps: b.helps,
                    recommended_strategy: strategy,
                });
            }
        };

        for line in raw_stderr.lines() {
            if let Some((level, code, message)) = parse_header_line(line) {
                flush(current.take(), &mut diags);
                current = Some(Builder {
                    code,
                    level,
                    message,
                    primary_span: None,
                    notes: Vec::new(),
                    helps: Vec::new(),
                });
                continue;
            }

            if let Some(b) = current.as_mut() {
                let trimmed = line.trim();
                if b.primary_span.is_none()
                    && let Some(span) = SpanLocation::parse_arrow_line(trimmed)
                {
                    b.primary_span = Some(span);
                    continue;
                }
                if let Some(note_body) = trimmed
                    .strip_prefix("note:")
                    .or_else(|| trimmed.strip_prefix("= note:"))
                {
                    b.notes.push(note_body.trim().to_string());
                    continue;
                }
                if let Some(help_body) = trimmed
                    .strip_prefix("help:")
                    .or_else(|| trimmed.strip_prefix("= help:"))
                {
                    b.helps.push(help_body.trim().to_string());
                }
            }
        }
        flush(current.take(), &mut diags);

        if diags.is_empty() {
            return Err(DiagnosticParseError::NoDiagnosticsFound);
        }
        Ok(diags)
    }

    /// Báo cáo phân loại và chọn mục tiêu ưu tiên cho vòng lặp tự sửa lỗi của AI.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TriageReport {
        pub total_errors: usize,
        pub total_warnings: usize,
        pub by_category: BTreeMap<DiagnosticCategory, usize>,
        pub primary_target: Option<RustcDiagnostic>,
    }

    /// Phân loại chẩn đoán và chọn lỗi gốc có bán kính ảnh hưởng lớn nhất để sửa trước.
    pub fn triage_diagnostics(diags: &[RustcDiagnostic]) -> TriageReport {
        let mut total_errors = 0usize;
        let mut total_warnings = 0usize;
        let mut by_category: BTreeMap<DiagnosticCategory, usize> = BTreeMap::new();
        let mut best: Option<(u8, usize, usize, &RustcDiagnostic)> = None;

        for d in diags {
            match d.level {
                DiagnosticLevel::Error => {
                    total_errors += 1;
                    let cat = d.category();
                    *by_category.entry(cat).or_insert(0) += 1;
                    let rank = cat.priority_rank();
                    let (line, col) = d
                        .primary_span
                        .as_ref()
                        .map_or((usize::MAX, usize::MAX), |s| (s.line, s.column));
                    let key = (rank, line, col);
                    let replace = match &best {
                        None => true,
                        Some((br, bl, bc, _)) => key < (*br, *bl, *bc),
                    };
                    if replace {
                        best = Some((rank, line, col, d));
                    }
                }
                DiagnosticLevel::Warning => {
                    total_warnings += 1;
                }
                DiagnosticLevel::Note | DiagnosticLevel::Help => {}
            }
        }

        TriageReport {
            total_errors,
            total_warnings,
            by_category,
            primary_target: best.map(|(_, _, _, d)| d.clone()),
        }
    }
}

pub mod self_correction {
    use super::diagnostic_parser::{
        DiagnosticLevel, RustcDiagnostic, TriageReport, triage_diagnostics,
    };
    use std::collections::BTreeMap;
    use std::fmt::{self, Display};

    /// Chính sách kiểm soát chất lượng cho vòng lặp tự sửa lỗi AI (`PatchGuard` + 3 cổng).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LoopPolicy {
        pub max_iterations: usize,
        pub forbid_unsafe: bool,
        pub forbid_new_unwraps: bool,
        pub forbid_lint_suppression: bool,
        pub max_new_clones: usize,
        pub require_non_decreasing_tests: bool,
        pub require_zero_clippy_warnings: bool,
    }

    impl LoopPolicy {
        /// Chính sách chuẩn sản xuất: cấm `unsafe`, cấm tăng `.clone()` / `.unwrap()` / `#[allow]`,
        /// cấm xóa test và buộc sạch cảnh báo `clippy`.
        pub fn strict_production() -> Self {
            Self {
                max_iterations: 5,
                forbid_unsafe: true,
                forbid_new_unwraps: true,
                forbid_lint_suppression: true,
                max_new_clones: 0,
                require_non_decreasing_tests: true,
                require_zero_clippy_warnings: true,
            }
        }
    }

    impl Default for LoopPolicy {
        fn default() -> Self {
            Self::strict_production()
        }
    }

    /// Chỉ số định lượng rút trích bằng bộ quét từ vựng thuần `std` (bỏ qua chuỗi & bình luận).
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct SourceMetrics {
        pub clone_calls: usize,
        pub unwrap_or_expect_calls: usize,
        pub unsafe_tokens: usize,
        pub allow_suppressions: usize,
        pub test_attributes: usize,
        pub index_loops: usize,
        pub iterator_combinators: usize,
        pub normalized_hash: u64,
    }

    fn fnv1a_64(bytes: &[u8]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    fn strip_comments_and_strings(src: &str) -> String {
        let bytes = src.as_bytes();
        let len = bytes.len();
        let mut out = String::with_capacity(len);
        let mut i = 0usize;
        let mut block_comment_depth = 0usize;
        let mut in_line_comment = false;
        let mut in_string = false;
        let mut escaped = false;

        while i < len {
            let b = bytes[i];
            if in_line_comment {
                if b == b'\n' {
                    in_line_comment = false;
                    out.push('\n');
                }
                i += 1;
                continue;
            }
            if block_comment_depth > 0 {
                if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
                    block_comment_depth += 1;
                    i += 2;
                    continue;
                }
                if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    block_comment_depth -= 1;
                    i += 2;
                    continue;
                }
                i += 1;
                continue;
            }
            if in_string {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_string = false;
                    out.push(' ');
                }
                i += 1;
                continue;
            }

            if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
                in_line_comment = true;
                i += 2;
                continue;
            }
            if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
                block_comment_depth = 1;
                i += 2;
                continue;
            }
            // Hỗ trợ chuỗi thô Rust `r"..."`, `r#"..."#`, ...
            if b == b'r' {
                let mut hashes = 0usize;
                while bytes.get(i + 1 + hashes) == Some(&b'#') {
                    hashes += 1;
                }
                if bytes.get(i + 1 + hashes) == Some(&b'"') {
                    let mut j = i + 2 + hashes;
                    while j < len {
                        if bytes[j] == b'"' && (1..=hashes).all(|k| bytes.get(j + k) == Some(&b'#'))
                        {
                            j += 1 + hashes;
                            break;
                        }
                        j += 1;
                    }
                    out.push(' ');
                    i = j;
                    continue;
                }
            }
            if b == b'"' {
                in_string = true;
                i += 1;
                continue;
            }
            // Xử lý hằng ký tự `'a'` hoặc `'\''` để tránh nhầm với nháy đơn lifetime `'a`.
            if b == b'\'' {
                if bytes.get(i + 1) == Some(&b'\\') && bytes.get(i + 3) == Some(&b'\'') {
                    out.push(' ');
                    i += 4;
                    continue;
                }
                if bytes.get(i + 1).is_some_and(|c| *c != b'\'') && bytes.get(i + 2) == Some(&b'\'')
                {
                    out.push(' ');
                    i += 3;
                    continue;
                }
            }

            let ch = src[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
        out
    }

    fn normalize_token_whitespace(code: &str) -> String {
        let is_ident_char = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let mut out = String::with_capacity(code.len());
        let mut pending_space = false;
        let mut prev_non_ws: Option<char> = None;

        for ch in code.chars() {
            if ch.is_whitespace() {
                if prev_non_ws.is_some() {
                    pending_space = true;
                }
                continue;
            }
            if pending_space
                && let Some(prev) = prev_non_ws
                && is_ident_char(prev)
                && is_ident_char(ch)
            {
                out.push(' ');
            }
            pending_space = false;
            out.push(ch);
            prev_non_ws = Some(ch);
        }
        out
    }

    fn count_word_token(code: &str, word: &str) -> usize {
        let bytes = code.as_bytes();
        let w = word.as_bytes();
        if w.is_empty() || bytes.len() < w.len() {
            return 0;
        }
        let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        let mut count = 0usize;
        let mut i = 0usize;
        while i + w.len() <= bytes.len() {
            if &bytes[i..i + w.len()] == w {
                let left_ok = i == 0 || !is_ident(bytes[i - 1]);
                let right_ok = i + w.len() == bytes.len() || !is_ident(bytes[i + w.len()]);
                if left_ok && right_ok {
                    count += 1;
                    i += w.len();
                    continue;
                }
            }
            i += 1;
        }
        count
    }

    /// Phân tích tĩnh mã nguồn Rust (bỏ qua bình luận & chuỗi) để đo kỷ luật tái cấu trúc.
    pub fn inspect_rust_source(src: &str) -> SourceMetrics {
        let code = strip_comments_and_strings(src);
        let compact = normalize_token_whitespace(&code);
        let normalized_hash = fnv1a_64(compact.as_bytes());

        let clone_calls = code.matches(".clone()").count();
        let unwrap_or_expect_calls =
            code.matches(".unwrap()").count() + code.matches(".expect(").count();
        let unsafe_tokens = count_word_token(&code, "unsafe");
        let allow_suppressions =
            code.matches("#![allow(").count() + code.matches("#[allow(").count();
        let test_attributes = code.matches("#[test]").count();
        let index_loops = code
            .lines()
            .filter(|l| {
                let t = l.trim();
                t.starts_with("for ") && t.contains(" in 0..")
            })
            .count();
        let iterator_combinators = code.matches(".iter()").count()
            + code.matches(".into_iter()").count()
            + code.matches(".filter(").count()
            + code.matches(".map(").count()
            + code.matches(".fold(").count()
            + code.matches(".collect").count();

        SourceMetrics {
            clone_calls,
            unwrap_or_expect_calls,
            unsafe_tokens,
            allow_suppressions,
            test_attributes,
            index_loops,
            iterator_combinators,
            normalized_hash,
        }
    }

    /// Kết quả kiểm tra 3 cổng của Trọng tài (`rustc` + `clippy` + `cargo test`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CompilerCheckResult {
        pub diagnostics: Vec<RustcDiagnostic>,
        pub clippy_warnings: usize,
        pub tests_passed: usize,
        pub tests_total: usize,
    }

    impl CompilerCheckResult {
        /// Số lượng thông báo `Error` từ trình biên dịch.
        pub fn error_count(&self) -> usize {
            self.diagnostics
                .iter()
                .filter(|d| d.level == DiagnosticLevel::Error)
                .count()
        }

        /// Trích danh sách mã lỗi theo thứ tự xuất hiện để theo dõi trạng thái vòng lặp.
        pub fn error_codes(&self) -> Vec<String> {
            self.diagnostics
                .iter()
                .filter(|d| d.level == DiagnosticLevel::Error)
                .map(|d| {
                    d.code
                        .as_ref()
                        .map_or_else(|| "E????".to_string(), |c| c.as_str().to_string())
                })
                .collect()
        }

        /// Trạng thái biên dịch sạch lỗi (nhưng CHƯA chắc đúng nghiệp vụ hay sạch lint).
        pub fn is_compiler_green(&self) -> bool {
            self.error_count() == 0
        }

        /// Trạng thái chấp nhận cuối cùng: 0 lỗi `rustc`, 0 cảnh báo `clippy`, và toàn bộ test xanh.
        pub fn is_fully_verified(&self, require_zero_clippy: bool) -> bool {
            let clippy_ok = !require_zero_clippy || self.clippy_warnings == 0;
            let tests_ok = self.tests_total > 0 && self.tests_passed == self.tests_total;
            self.is_compiler_green() && clippy_ok && tests_ok
        }
    }

    /// Vi phạm kiến trúc bị [`evaluate_patch_guard`] phát hiện khi AI sửa lỗi theo kiểu đối phó.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum GuardViolation {
        UnsafeIntroduced { count: usize },
        NewUnwrapIntroduced { delta: usize },
        LintSuppressionIntroduced { delta: usize },
        ExcessiveClonesAdded { delta: usize, allowed: usize },
        TestsDeleted { before: usize, after: usize },
    }

    impl Display for GuardViolation {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::UnsafeIntroduced { count } => {
                    write!(
                        f,
                        "bản vá chèn thêm {count} từ khóa `unsafe` trái chính sách"
                    )
                }
                Self::NewUnwrapIntroduced { delta } => {
                    write!(
                        f,
                        "bản vá thêm {delta} lệnh `.unwrap()`/`.expect(` dễ gây panic"
                    )
                }
                Self::LintSuppressionIntroduced { delta } => {
                    write!(
                        f,
                        "bản vá thêm {delta} chỉ thị `#[allow(...)]` để che cảnh báo"
                    )
                }
                Self::ExcessiveClonesAdded { delta, allowed } => {
                    write!(
                        f,
                        "bản vá thêm {delta} lệnh `.clone()` (vượt ngưỡng cho phép {allowed})"
                    )
                }
                Self::TestsDeleted { before, after } => {
                    write!(f, "bản vá làm giảm số test từ {before} xuống {after}")
                }
            }
        }
    }

    /// Kiểm duyệt bản vá đề xuất so với mã nguồn gốc trước khi chấp nhận biên dịch xanh.
    pub fn evaluate_patch_guard(
        baseline: &SourceMetrics,
        candidate: &SourceMetrics,
        policy: &LoopPolicy,
    ) -> Vec<GuardViolation> {
        let mut violations = Vec::new();
        if policy.forbid_unsafe && candidate.unsafe_tokens > baseline.unsafe_tokens {
            violations.push(GuardViolation::UnsafeIntroduced {
                count: candidate.unsafe_tokens - baseline.unsafe_tokens,
            });
        }
        if policy.forbid_new_unwraps
            && candidate.unwrap_or_expect_calls > baseline.unwrap_or_expect_calls
        {
            violations.push(GuardViolation::NewUnwrapIntroduced {
                delta: candidate.unwrap_or_expect_calls - baseline.unwrap_or_expect_calls,
            });
        }
        if policy.forbid_lint_suppression
            && candidate.allow_suppressions > baseline.allow_suppressions
        {
            violations.push(GuardViolation::LintSuppressionIntroduced {
                delta: candidate.allow_suppressions - baseline.allow_suppressions,
            });
        }
        if candidate.clone_calls > baseline.clone_calls {
            let delta = candidate.clone_calls - baseline.clone_calls;
            if delta > policy.max_new_clones {
                violations.push(GuardViolation::ExcessiveClonesAdded {
                    delta,
                    allowed: policy.max_new_clones,
                });
            }
        }
        if policy.require_non_decreasing_tests
            && candidate.test_attributes < baseline.test_attributes
        {
            violations.push(GuardViolation::TestsDeleted {
                before: baseline.test_attributes,
                after: candidate.test_attributes,
            });
        }
        violations
    }

    /// Đề xuất bản vá từ tác tử AI cho một vòng sửa lỗi.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AiPatchProposal {
        pub rationale: String,
        pub patched_source: String,
    }

    /// Giao ước trừu tượng cho bộ kiểm tra `rustc` + `clippy` + `test` (mô phỏng tất định ngoại tuyến).
    pub trait CompilerArbiterBackend {
        fn evaluate(&mut self, source: &str) -> CompilerCheckResult;
    }

    /// Giao ước trừu tượng cho tác tử AI sinh bản vá từ báo cáo chẩn đoán và phản hồi kiểm duyệt.
    pub trait CorrectionAgent {
        fn propose_patch(
            &mut self,
            iteration: usize,
            current_source: &str,
            triage: &TriageReport,
            guard_rejections: &[GuardViolation],
        ) -> AiPatchProposal;
    }

    /// Nhật ký từng vòng lặp trong quá trình tự sửa lỗi.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct IterationTrace {
        pub iteration: usize,
        pub error_codes: Vec<String>,
        pub clippy_warnings: usize,
        pub tests_passed: usize,
        pub tests_total: usize,
        pub guard_violations: Vec<GuardViolation>,
        pub note: String,
    }

    /// Trạng thái kết thúc của vòng lặp AI Self-Correction.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum LoopOutcome {
        Converged {
            iterations: usize,
            final_source: String,
            final_check: CompilerCheckResult,
        },
        OscillationDetected {
            repeated_at_iteration: usize,
            first_seen_at: usize,
            signature_hash: u64,
        },
        MaxIterationsReached {
            iterations: usize,
            last_errors: Vec<String>,
            last_violations: Vec<GuardViolation>,
        },
        InvalidConfiguration(String),
    }

    /// Báo cáo toàn trình của vòng lặp tự sửa lỗi.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CorrectionReport {
        pub outcome: LoopOutcome,
        pub history: Vec<IterationTrace>,
    }

    /// Chạy vòng lặp tự sửa lỗi 3 cổng (`rustc` -> `PatchGuard` -> `clippy` + `tests`) kèm
    /// phát hiện dao động trạng thái bằng mã băm FNV-1a.
    pub fn run_correction_loop(
        initial_source: &str,
        policy: &LoopPolicy,
        backend: &mut dyn CompilerArbiterBackend,
        agent: &mut dyn CorrectionAgent,
    ) -> CorrectionReport {
        if policy.max_iterations == 0 {
            return CorrectionReport {
                outcome: LoopOutcome::InvalidConfiguration(
                    "max_iterations phải lớn hơn 0".to_string(),
                ),
                history: Vec::new(),
            };
        }

        let mut current_source = initial_source.to_string();
        let baseline_metrics = inspect_rust_source(initial_source);
        let mut current_check = backend.evaluate(&current_source);
        let mut history = Vec::new();
        let mut seen_states: BTreeMap<(u64, Vec<String>), usize> = BTreeMap::new();

        seen_states.insert(
            (
                baseline_metrics.normalized_hash,
                current_check.error_codes(),
            ),
            0,
        );
        history.push(IterationTrace {
            iteration: 0,
            error_codes: current_check.error_codes(),
            clippy_warnings: current_check.clippy_warnings,
            tests_passed: current_check.tests_passed,
            tests_total: current_check.tests_total,
            guard_violations: Vec::new(),
            note: "kiểm tra trạng thái ban đầu".to_string(),
        });

        if current_check.is_fully_verified(policy.require_zero_clippy_warnings) {
            return CorrectionReport {
                outcome: LoopOutcome::Converged {
                    iterations: 0,
                    final_source: current_source,
                    final_check: current_check,
                },
                history,
            };
        }

        let mut pending_rejections: Vec<GuardViolation> = Vec::new();

        for iter in 1..=policy.max_iterations {
            let triage = triage_diagnostics(&current_check.diagnostics);
            let proposal = agent.propose_patch(iter, &current_source, &triage, &pending_rejections);
            let cand_metrics = inspect_rust_source(&proposal.patched_source);
            let violations = evaluate_patch_guard(&baseline_metrics, &cand_metrics, policy);
            let cand_check = backend.evaluate(&proposal.patched_source);
            let sig = (cand_metrics.normalized_hash, cand_check.error_codes());

            if let Some(&first_iter) = seen_states.get(&sig) {
                history.push(IterationTrace {
                    iteration: iter,
                    error_codes: cand_check.error_codes(),
                    clippy_warnings: cand_check.clippy_warnings,
                    tests_passed: cand_check.tests_passed,
                    tests_total: cand_check.tests_total,
                    guard_violations: violations,
                    note: format!("phát hiện lặp lại trạng thái từ lượt {first_iter}"),
                });
                return CorrectionReport {
                    outcome: LoopOutcome::OscillationDetected {
                        repeated_at_iteration: iter,
                        first_seen_at: first_iter,
                        signature_hash: sig.0,
                    },
                    history,
                };
            }
            seen_states.insert(sig, iter);

            if !violations.is_empty() {
                history.push(IterationTrace {
                    iteration: iter,
                    error_codes: cand_check.error_codes(),
                    clippy_warnings: cand_check.clippy_warnings,
                    tests_passed: cand_check.tests_passed,
                    tests_total: cand_check.tests_total,
                    guard_violations: violations.clone(),
                    note: format!("PatchGuard từ chối: {}", proposal.rationale),
                });
                pending_rejections = violations;
                continue;
            }

            pending_rejections.clear();
            current_source = proposal.patched_source;
            current_check = cand_check;

            history.push(IterationTrace {
                iteration: iter,
                error_codes: current_check.error_codes(),
                clippy_warnings: current_check.clippy_warnings,
                tests_passed: current_check.tests_passed,
                tests_total: current_check.tests_total,
                guard_violations: Vec::new(),
                note: proposal.rationale,
            });

            if current_check.is_fully_verified(policy.require_zero_clippy_warnings) {
                return CorrectionReport {
                    outcome: LoopOutcome::Converged {
                        iterations: iter,
                        final_source: current_source,
                        final_check: current_check,
                    },
                    history,
                };
            }
        }

        CorrectionReport {
            outcome: LoopOutcome::MaxIterationsReached {
                iterations: policy.max_iterations,
                last_errors: current_check.error_codes(),
                last_violations: pending_rejections,
            },
            history,
        }
    }
}

pub mod refactoring_bench {
    use super::self_correction::inspect_rust_source;
    use std::collections::BTreeMap;

    /// Bản ghi đo hiệu năng giao dịch của một vi dịch vụ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MetricRecord {
        pub service_name: String,
        pub response_time_ms: u32,
        pub is_success: bool,
    }

    impl MetricRecord {
        /// Khởi tạo bản ghi đo hiệu năng chuẩn hóa.
        pub fn new(service: &str, time_ms: u32, success: bool) -> Self {
            Self {
                service_name: service.to_string(),
                response_time_ms: time_ms,
                is_success: success,
            }
        }
    }

    /// Thống kê chi phí bộ nhớ Heap và số lượt quét tuyến tính của cách viết cũ.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct AllocationStats {
        pub string_clones: usize,
        pub heap_bytes_copied: usize,
        pub linear_dedup_scans: usize,
    }

    /// Cách viết cũ (trước tái cấu trúc): nhân bản `String` qua `.clone()` và khử trùng lặp
    /// bằng `Vec::contains` độ phức tạp $O(n^2)$, trả kèm thống kê chi phí đã tiêu tốn.
    pub fn filter_slow_services_naive(
        records: &[MetricRecord],
        threshold_ms: u32,
    ) -> (Vec<String>, AllocationStats) {
        let mut slow_services: Vec<String> = Vec::new();
        let mut stats = AllocationStats::default();

        for r in records {
            if r.is_success && r.response_time_ms > threshold_ms {
                let name_copy = r.service_name.clone();
                stats.string_clones += 1;
                stats.heap_bytes_copied += name_copy.len();
                stats.linear_dedup_scans += slow_services.len();
                if !slow_services.contains(&name_copy) {
                    slow_services.push(name_copy);
                }
            }
        }

        (slow_services, stats)
    }

    /// Cách viết chuẩn Rust 2024 (Zero-Copy + Iterator + `sort_unstable` / `dedup`):
    /// Không phát sinh bất kỳ lệnh `.clone()` chuỗi nào trên Heap và khử trùng lặp trong $O(n \log n)$.
    pub fn filter_slow_services_idiomatic<'a>(
        records: &'a [MetricRecord],
        threshold_ms: u32,
    ) -> Vec<&'a str> {
        let mut results: Vec<&'a str> = records
            .iter()
            .filter(|r| r.is_success && r.response_time_ms > threshold_ms)
            .map(|r| r.service_name.as_str())
            .collect();

        results.sort_unstable();
        results.dedup();
        results
    }

    /// Chứng minh an toàn (100% Safe Rust) rằng mọi lát cắt `&str` đầu ra đều trỏ thẳng vào
    /// vùng đệm Heap của chính `records` gốc (không tạo chuỗi sở hữu mới).
    pub fn verify_zero_copy_slices(records: &[MetricRecord], slices: &[&str]) -> bool {
        slices.iter().all(|&slice| {
            let ptr = slice.as_ptr() as usize;
            let len = slice.len();
            records.iter().any(|r| {
                let base = r.service_name.as_ptr() as usize;
                let end = base + r.service_name.len();
                ptr >= base && ptr + len <= end && slice == r.service_name.as_str()
            })
        })
    }

    /// Tổng hợp thống kê theo từng dịch vụ không sao chép tên khóa.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ServiceSummary {
        pub total_requests: usize,
        pub success_requests: usize,
        pub total_success_ms: u64,
        pub max_latency_ms: u32,
    }

    impl ServiceSummary {
        /// Thời gian phản hồi trung bình của các yêu cầu thành công (`None` nếu chưa có yêu cầu thành công).
        pub fn average_success_ms(&self) -> Option<u32> {
            self.total_success_ms
                .checked_div(self.success_requests as u64)
                .and_then(|avg| u32::try_from(avg).ok())
        }
    }

    /// Bộ phân tích thống kê hiệu năng vận hành hoàn toàn bằng tham chiếu mượn `'a`.
    #[derive(Debug, Clone, Copy)]
    pub struct MetricsAnalyzer<'a> {
        pub records: &'a [MetricRecord],
    }

    impl<'a> MetricsAnalyzer<'a> {
        /// Tạo bộ phân tích mượn trực tiếp lát cắt `&'a [MetricRecord]`.
        pub fn new(records: &'a [MetricRecord]) -> Self {
            Self { records }
        }

        /// Tính trung bình độ trễ (ms) của toàn bộ yêu cầu thành công bằng đường ống `fold` + `checked_div`.
        pub fn calculate_average_success_time(&self) -> Option<u32> {
            let (total_time, count) = self.records.iter().filter(|r| r.is_success).fold(
                (0u64, 0u64),
                |(acc_time, acc_count), r| {
                    (acc_time + u64::from(r.response_time_ms), acc_count + 1)
                },
            );

            total_time
                .checked_div(count)
                .and_then(|avg| u32::try_from(avg).ok())
        }

        /// Tính phân vị P95 tất định theo phương pháp nearest-rank mà không nhân bản `MetricRecord`.
        pub fn p95_latency_ms(&self, only_success: bool) -> Option<u32> {
            let mut latencies: Vec<u32> = self
                .records
                .iter()
                .filter(|r| !only_success || r.is_success)
                .map(|r| r.response_time_ms)
                .collect();
            if latencies.is_empty() {
                return None;
            }
            latencies.sort_unstable();
            let rank = (latencies.len() * 95).div_ceil(100).saturating_sub(1);
            latencies.get(rank).copied()
        }

        /// Tổng hợp bản đồ thống kê theo từng dịch vụ bằng `BTreeMap<&'a str, ...>` (0-copy khóa,
        /// thứ tự khóa tất định theo bảng chữ cái).
        pub fn summarize_by_service(&self) -> BTreeMap<&'a str, ServiceSummary> {
            let mut map: BTreeMap<&'a str, ServiceSummary> = BTreeMap::new();
            for r in self.records {
                let entry = map
                    .entry(r.service_name.as_str())
                    .or_insert(ServiceSummary {
                        total_requests: 0,
                        success_requests: 0,
                        total_success_ms: 0,
                        max_latency_ms: 0,
                    });
                entry.total_requests += 1;
                if r.response_time_ms > entry.max_latency_ms {
                    entry.max_latency_ms = r.response_time_ms;
                }
                if r.is_success {
                    entry.success_requests += 1;
                    entry.total_success_ms += u64::from(r.response_time_ms);
                }
            }
            map
        }
    }

    /// Báo cáo kiểm toán chất lượng tái cấu trúc giữa bản trước (`before`) và bản sau (`after`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RefactorAudit {
        pub clone_reduction: isize,
        pub unwrap_reduction: isize,
        pub index_loop_reduction: isize,
        pub iterator_adoption_gain: isize,
        pub allow_suppression_delta: isize,
        pub passed_hygiene: bool,
    }

    /// So sánh chỉ số vệ sinh mã nguồn trước và sau khi AI tái cấu trúc.
    pub fn audit_refactor_diff(before_src: &str, after_src: &str) -> RefactorAudit {
        let before = inspect_rust_source(before_src);
        let after = inspect_rust_source(after_src);

        let clone_reduction = before.clone_calls as isize - after.clone_calls as isize;
        let unwrap_reduction =
            before.unwrap_or_expect_calls as isize - after.unwrap_or_expect_calls as isize;
        let index_loop_reduction = before.index_loops as isize - after.index_loops as isize;
        let iterator_adoption_gain =
            after.iterator_combinators as isize - before.iterator_combinators as isize;
        let allow_suppression_delta =
            after.allow_suppressions as isize - before.allow_suppressions as isize;

        let passed_hygiene = after.unsafe_tokens <= before.unsafe_tokens
            && allow_suppression_delta <= 0
            && unwrap_reduction >= 0
            && clone_reduction >= 0;

        RefactorAudit {
            clone_reduction,
            unwrap_reduction,
            index_loop_reduction,
            iterator_adoption_gain,
            allow_suppression_delta,
            passed_hygiene,
        }
    }
}

pub use diagnostic_parser::*;
pub use refactoring_bench::*;
pub use self_correction::*;

// ============================================================================
// MINH HỌA TÍCH HỢP NGOẠI TUYẾN TẤT ĐỊNH CHO CHƯƠNG 46
// ============================================================================

struct DemoArbiterBackend;

impl CompilerArbiterBackend for DemoArbiterBackend {
    fn evaluate(&mut self, source: &str) -> CompilerCheckResult {
        if source.contains("register_user(user_name);") {
            let stderr = "\
error[E0382]: borrow of moved value: `user_name`
  --> src/main.rs:5:25
   |
 3 |     register_user(user_name);
   |                   --------- value moved here
 5 |     println!(\"{user_name}\");
   |                         ^^^^^^^^^ value borrowed here after move
   |
note: consider changing this parameter type in function `register_user` to borrow instead
  --> src/main.rs:1:18
   |
 1 | fn register_user(name: String) {}
   |                  ^^^^
help: consider cloning the value if the performance cost is acceptable
   |
 3 |     register_user(user_name.clone());
   |                            ++++++++";
            let diagnostics = parse_rustc_diagnostics(stderr).unwrap_or_default();
            CompilerCheckResult {
                diagnostics,
                clippy_warnings: 1,
                tests_passed: 0,
                tests_total: 2,
            }
        } else if source.contains("register_user(&") {
            CompilerCheckResult {
                diagnostics: Vec::new(),
                clippy_warnings: 0,
                tests_passed: 2,
                tests_total: 2,
            }
        } else {
            CompilerCheckResult {
                diagnostics: Vec::new(),
                clippy_warnings: 0,
                tests_passed: 1,
                tests_total: 2,
            }
        }
    }
}

struct DemoAiAgent;

impl CorrectionAgent for DemoAiAgent {
    fn propose_patch(
        &mut self,
        iteration: usize,
        _current_source: &str,
        _triage: &TriageReport,
        guard_rejections: &[GuardViolation],
    ) -> AiPatchProposal {
        if iteration == 1 && guard_rejections.is_empty() {
            AiPatchProposal {
                rationale: "Áp dụng nhanh gợi ý `help:` bằng `.clone()`".to_string(),
                patched_source: "\
fn register_user(name: String) { let _ = name.len(); }
fn run() {
    let user_name = String::from(\"Alice\");
    register_user(user_name.clone());
    println!(\"{user_name}\");
}
#[test]
fn t1() {}
#[test]
fn t2() {}"
                    .to_string(),
            }
        } else {
            AiPatchProposal {
                rationale: "Theo `note:` đổi `register_user` sang mượn `&str` (Zero-Copy)"
                    .to_string(),
                patched_source: "\
fn register_user(name: &str) { let _ = name.len(); }
fn run() {
    let user_name = String::from(\"Alice\");
    register_user(&user_name);
    println!(\"{user_name}\");
}
#[test]
fn t1() {}
#[test]
fn t2() {}"
                    .to_string(),
            }
        }
    }
}

fn main() {
    println!("=== CHƯƠNG 46: TRÌNH BIÊN DỊCH LÀ TRỌNG TÀI TỐI CAO ===");

    let initial_buggy = "\
fn register_user(name: String) { let _ = name.len(); }
fn run() {
    let user_name = String::from(\"Alice\");
    register_user(user_name);
    println!(\"{user_name}\");
}
#[test]
fn t1() {}
#[test]
fn t2() {}";

    let policy = LoopPolicy::strict_production();
    let mut backend = DemoArbiterBackend;
    let mut agent = DemoAiAgent;
    let report = run_correction_loop(initial_buggy, &policy, &mut backend, &mut agent);

    match &report.outcome {
        LoopOutcome::Converged {
            iterations,
            final_check,
            ..
        } => {
            println!(
                "[1. Vòng lặp Self-Correction] Hội tụ sau {iterations} lượt sửa (tests: {}/{}).",
                final_check.tests_passed, final_check.tests_total
            );
        }
        other => println!("[1. Vòng lặp Self-Correction] Kết thúc với trạng thái: {other:?}"),
    }

    let metrics = vec![
        MetricRecord::new("AuthService", 120, true),
        MetricRecord::new("PaymentGateway", 450, true),
        MetricRecord::new("EmailNotifier", 80, true),
        MetricRecord::new("OrderProcessor", 620, true),
        MetricRecord::new("PaymentGateway", 510, true),
        MetricRecord::new("AnalyticsService", 990, false),
    ];

    let (slow_old, stats) = filter_slow_services_naive(&metrics, 300);
    let slow_idiomatic = filter_slow_services_idiomatic(&metrics, 300);
    assert!(verify_zero_copy_slices(&metrics, &slow_idiomatic));

    println!(
        "[2. Tái cấu trúc Zero-Copy] Naive clones: {} ({}B) -> Idiomatic 0-copy: {:?}",
        stats.string_clones, stats.heap_bytes_copied, slow_idiomatic
    );
    assert_eq!(slow_old.len(), slow_idiomatic.len());

    let analyzer = MetricsAnalyzer::new(&metrics);
    if let (Some(avg), Some(p95)) = (
        analyzer.calculate_average_success_time(),
        analyzer.p95_latency_ms(true),
    ) {
        println!("[3. MetricsAnalyzer] Trung bình thành công: {avg} ms | P95: {p95} ms");
    }
    let summary = analyzer.summarize_by_service();
    println!(
        "[4. Tóm tắt dịch vụ] Đã tổng hợp {} dịch vụ bằng khóa `&str` không sao chép.",
        summary.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_E0382_STDERR: &str = "\
error[E0382]: borrow of moved value: `user_name`
  --> src/main.rs:18:30
   |
15 |     let user_name = String::from(\"Alice\");
16 |     register_user(user_name);
   |                   --------- value moved here
18 |     println!(\"Chào, {}\", user_name);
   |                              ^^^^^^^^^ value borrowed here after move
   |
note: consider changing this parameter type in function `register_user` to borrow instead if owning the value isn't necessary
  --> src/main.rs:3:24
   |
 3 | fn register_user(name: String) {
   |                  ^^^^
help: consider cloning the value if the performance cost is acceptable
   |
16 |     register_user(user_name.clone());
   |                            ++++++++
error: aborting due to 1 previous error";

    // --- Nhóm 1: diagnostic_parser ---

    #[test]
    fn error_code_validates_format_and_category() {
        let e382 = ErrorCode::parse("E0382").unwrap();
        assert_eq!(e382.as_str(), "E0382");
        assert_eq!(e382.category(), DiagnosticCategory::OwnershipMove);

        let e502 = ErrorCode::parse(" E0502 ").unwrap();
        assert_eq!(e502.category(), DiagnosticCategory::BorrowConflict);

        assert!(matches!(
            ErrorCode::parse("E382"),
            Err(DiagnosticParseError::InvalidErrorCode(_))
        ));
        assert!(matches!(
            ErrorCode::parse("X0382"),
            Err(DiagnosticParseError::InvalidErrorCode(_))
        ));
    }

    #[test]
    fn span_location_parses_unix_and_windows_paths() {
        let unix = SpanLocation::parse_arrow_line("  --> src/engine/mod.rs:42:17").unwrap();
        assert_eq!(unix.file, "src/engine/mod.rs");
        assert_eq!(unix.line, 42);
        assert_eq!(unix.column, 17);

        let win = SpanLocation::parse_arrow_line("--> C:\\work\\src\\main.rs:9:5").unwrap();
        assert_eq!(win.file, "C:\\work\\src\\main.rs");
        assert_eq!(win.line, 9);
        assert_eq!(win.column, 5);
    }

    #[test]
    fn parser_prefers_architectural_note_over_clone_help_for_e0382() {
        let diags = parse_rustc_diagnostics(SAMPLE_E0382_STDERR).unwrap();
        assert_eq!(diags.len(), 1);
        let d = &diags[0];
        assert_eq!(d.code.as_ref().map(ErrorCode::as_str), Some("E0382"));
        assert_eq!(d.level, DiagnosticLevel::Error);
        assert_eq!(
            d.primary_span.as_ref().map(|s| (s.line, s.column)),
            Some((18, 30))
        );
        assert!(d.has_clone_band_aid_hint());
        assert_eq!(d.recommended_strategy, FixStrategy::ArchitecturalBorrow);
        assert!(d.recommended_strategy.is_architectural());
    }

    #[test]
    fn parser_detects_mechanical_clone_when_no_architectural_note_exists() {
        let stderr = "\
error[E0382]: use of moved value: `cfg`
  --> src/lib.rs:10:9
help: consider cloning the value if the performance cost is acceptable
   |
 8 |     consume(cfg.clone());";
        let diags = parse_rustc_diagnostics(stderr).unwrap();
        assert_eq!(
            diags[0].recommended_strategy,
            FixStrategy::MechanicalCloneBandAid
        );
        assert!(!diags[0].recommended_strategy.is_architectural());
    }

    #[test]
    fn parser_rejects_empty_and_non_diagnostic_inputs() {
        assert_eq!(
            parse_rustc_diagnostics("   \n  "),
            Err(DiagnosticParseError::EmptyInput)
        );
        assert_eq!(
            parse_rustc_diagnostics("Compiling ch46 v0.1.0\nFinished dev target"),
            Err(DiagnosticParseError::NoDiagnosticsFound)
        );
    }

    #[test]
    fn parser_handles_multiple_diagnostics_and_ignores_summary_footers() {
        let stderr = "\
error[E0502]: cannot borrow `v` as mutable because it is also borrowed as immutable
  --> src/main.rs:25:5
error[E0061]: this function takes 2 arguments but 1 argument was supplied
  --> src/main.rs:40:12
warning: unused variable: `tmp`
  --> src/main.rs:50:9
  = help: if this is intentional, prefix it with an underscore: `_tmp`
error: aborting due to 2 previous errors; 1 warning emitted";

        let diags = parse_rustc_diagnostics(stderr).unwrap();
        assert_eq!(diags.len(), 3);
        let report = triage_diagnostics(&diags);
        assert_eq!(report.total_errors, 2);
        assert_eq!(report.total_warnings, 1);
        // E0061 (TypeOrTraitContract rank=0) được ưu tiên sửa trước E0502 (BorrowConflict rank=2)!
        assert_eq!(
            report
                .primary_target
                .as_ref()
                .and_then(|d| d.code.as_ref())
                .map(ErrorCode::as_str),
            Some("E0061")
        );
    }

    #[test]
    fn parser_classifies_lifetime_and_owned_return_strategies() {
        let stderr = "\
error[E0515]: cannot return value referencing local variable `s`
  --> src/main.rs:12:5
error[E0106]: missing lifetime specifier
  --> src/main.rs:20:33";
        let diags = parse_rustc_diagnostics(stderr).unwrap();
        assert_eq!(diags[0].recommended_strategy, FixStrategy::OwnedReturn);
        assert_eq!(
            diags[1].recommended_strategy,
            FixStrategy::LifetimeAnnotation
        );
    }

    #[test]
    fn triage_picks_earlier_line_within_same_category() {
        let stderr = "\
error[E0502]: conflict B
  --> src/main.rs:30:1
error[E0499]: conflict A
  --> src/main.rs:12:1";
        let diags = parse_rustc_diagnostics(stderr).unwrap();
        let report = triage_diagnostics(&diags);
        assert_eq!(
            report
                .primary_target
                .as_ref()
                .and_then(|d| d.code.as_ref())
                .map(ErrorCode::as_str),
            Some("E0499")
        );
    }

    // --- Nhóm 2: self_correction ---

    #[test]
    fn source_inspector_ignores_comments_and_string_literals() {
        let src = r#"
// Trong bình luận không đếm: .clone() .unwrap() unsafe #[allow(unused_variables)] #[test]
/* Khối lồng /* .clone() unsafe */ vẫn là bình luận */
fn safe_fn() -> char {
    let msg = ".clone() .unwrap() unsafe #[allow(unused)]";
    let ch = '{';
    let _q = '\'';
    ch
}
#[test]
fn real_test() {}
"#;
        let m = inspect_rust_source(src);
        assert_eq!(m.clone_calls, 0);
        assert_eq!(m.unwrap_or_expect_calls, 0);
        assert_eq!(m.unsafe_tokens, 0);
        assert_eq!(m.allow_suppressions, 0);
        assert_eq!(m.test_attributes, 1);
    }

    #[test]
    fn source_inspector_counts_real_code_patterns_accurately() {
        let src = r#"
#[allow(clippy::ptr_arg)]
fn ugly(v: &Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..v.len() {
        out.push(v[i].clone());
    }
    let _x = out.first().unwrap();
    out
}
"#;
        let m = inspect_rust_source(src);
        assert_eq!(m.allow_suppressions, 1);
        assert_eq!(m.index_loops, 1);
        assert_eq!(m.clone_calls, 1);
        assert_eq!(m.unwrap_or_expect_calls, 1);
    }

    #[test]
    fn patch_guard_blocks_all_five_cheating_patterns() {
        let base = inspect_rust_source("fn f() {}\n#[test]\nfn t1() {}\n#[test]\nfn t2() {}");
        let cheat = inspect_rust_source(
            "#[allow(clippy::ptr_arg)]\nfn f(s: String) { unsafe { let _ = s.clone().len(); } Option::Some(1).unwrap(); }\n#[test]\nfn t1() {}",
        );
        let policy = LoopPolicy::strict_production();
        let violations = evaluate_patch_guard(&base, &cheat, &policy);
        assert_eq!(violations.len(), 5);
        assert!(
            violations
                .iter()
                .any(|v| matches!(v, GuardViolation::UnsafeIntroduced { count: 1 }))
        );
        assert!(
            violations
                .iter()
                .any(|v| matches!(v, GuardViolation::NewUnwrapIntroduced { delta: 1 }))
        );
        assert!(
            violations
                .iter()
                .any(|v| matches!(v, GuardViolation::LintSuppressionIntroduced { delta: 1 }))
        );
        assert!(violations.iter().any(|v| matches!(
            v,
            GuardViolation::ExcessiveClonesAdded {
                delta: 1,
                allowed: 0
            }
        )));
        assert!(violations.iter().any(|v| matches!(
            v,
            GuardViolation::TestsDeleted {
                before: 2,
                after: 1
            }
        )));
    }

    #[test]
    fn correction_loop_rejects_band_aid_and_converges_on_clean_borrow() {
        let initial = "\
fn register_user(name: String) { let _ = name.len(); }
fn run() {
    let user_name = String::from(\"Alice\");
    register_user(user_name);
    println!(\"{user_name}\");
}
#[test]
fn t1() {}
#[test]
fn t2() {}";
        let mut backend = DemoArbiterBackend;
        let mut agent = DemoAiAgent;
        let report = run_correction_loop(
            initial,
            &LoopPolicy::strict_production(),
            &mut backend,
            &mut agent,
        );

        assert_eq!(report.history.len(), 3); // lượt 0 + lượt 1 (bị guard chặn) + lượt 2 (hội tụ)
        assert!(!report.history[1].guard_violations.is_empty());
        assert!(matches!(
            report.outcome,
            LoopOutcome::Converged { iterations: 2, .. }
        ));
    }

    #[test]
    fn correction_loop_does_not_accept_compiler_green_when_tests_fail() {
        struct CompileGreenButWrongLogic;
        impl CompilerArbiterBackend for CompileGreenButWrongLogic {
            fn evaluate(&mut self, _source: &str) -> CompilerCheckResult {
                CompilerCheckResult {
                    diagnostics: Vec::new(), // 0 lỗi biên dịch!
                    clippy_warnings: 0,
                    tests_passed: 1,
                    tests_total: 2, // Còn 1 test nghiệp vụ thất bại!
                }
            }
        }
        struct StaticAgent;
        impl CorrectionAgent for StaticAgent {
            fn propose_patch(
                &mut self,
                iter: usize,
                _cur: &str,
                _triage: &TriageReport,
                _rej: &[GuardViolation],
            ) -> AiPatchProposal {
                AiPatchProposal {
                    rationale: format!("thử lần {iter}"),
                    patched_source: format!("fn ok_{iter}() {{}}\n#[test]\nfn t() {{}}"),
                }
            }
        }

        let mut policy = LoopPolicy::strict_production();
        policy.max_iterations = 2;
        let mut backend = CompileGreenButWrongLogic;
        let mut agent = StaticAgent;
        let report = run_correction_loop(
            "fn init() {}\n#[test]\nfn t() {}",
            &policy,
            &mut backend,
            &mut agent,
        );
        assert!(matches!(
            report.outcome,
            LoopOutcome::MaxIterationsReached { iterations: 2, .. }
        ));
    }

    #[test]
    fn correction_loop_does_not_accept_dirty_clippy_warnings() {
        struct DirtyClippyBackend;
        impl CompilerArbiterBackend for DirtyClippyBackend {
            fn evaluate(&mut self, _source: &str) -> CompilerCheckResult {
                CompilerCheckResult {
                    diagnostics: Vec::new(),
                    clippy_warnings: 3,
                    tests_passed: 2,
                    tests_total: 2,
                }
            }
        }
        struct UniquePatchAgent;
        impl CorrectionAgent for UniquePatchAgent {
            fn propose_patch(
                &mut self,
                iter: usize,
                _cur: &str,
                _triage: &TriageReport,
                _rej: &[GuardViolation],
            ) -> AiPatchProposal {
                AiPatchProposal {
                    rationale: "vẫn còn warning clippy".to_string(),
                    patched_source: format!("fn attempt_{iter}() {{}}"),
                }
            }
        }

        let mut policy = LoopPolicy::strict_production();
        policy.max_iterations = 2;
        let mut backend = DirtyClippyBackend;
        let mut agent = UniquePatchAgent;
        let report = run_correction_loop("fn start() {}", &policy, &mut backend, &mut agent);
        assert!(matches!(
            report.outcome,
            LoopOutcome::MaxIterationsReached { .. }
        ));
    }

    #[test]
    fn correction_loop_detects_oscillation_early() {
        struct AlwaysErrBackend;
        impl CompilerArbiterBackend for AlwaysErrBackend {
            fn evaluate(&mut self, source: &str) -> CompilerCheckResult {
                let code = if source.contains("state_b") {
                    "E0502"
                } else {
                    "E0382"
                };
                let stderr = format!("error[{code}]: simulated error\n  --> src/main.rs:1:1");
                CompilerCheckResult {
                    diagnostics: parse_rustc_diagnostics(&stderr).unwrap(),
                    clippy_warnings: 0,
                    tests_passed: 0,
                    tests_total: 1,
                }
            }
        }
        struct OscillatingAgent;
        impl CorrectionAgent for OscillatingAgent {
            fn propose_patch(
                &mut self,
                iter: usize,
                _cur: &str,
                _triage: &TriageReport,
                _rej: &[GuardViolation],
            ) -> AiPatchProposal {
                let body = if iter % 2 == 1 {
                    "fn state_b() {}"
                } else {
                    "fn state_a() {}"
                };
                AiPatchProposal {
                    rationale: "dao động".to_string(),
                    patched_source: body.to_string(),
                }
            }
        }

        let mut backend = AlwaysErrBackend;
        let mut agent = OscillatingAgent;
        let report = run_correction_loop(
            "fn state_a() {}",
            &LoopPolicy::strict_production(),
            &mut backend,
            &mut agent,
        );
        assert!(matches!(
            report.outcome,
            LoopOutcome::OscillationDetected {
                repeated_at_iteration: 2,
                first_seen_at: 0,
                ..
            }
        ));
    }

    #[test]
    fn correction_loop_rejects_zero_max_iterations_and_handles_already_green() {
        let mut backend = DemoArbiterBackend;
        let mut agent = DemoAiAgent;

        let mut bad_policy = LoopPolicy::strict_production();
        bad_policy.max_iterations = 0;
        let bad_report = run_correction_loop("fn x() {}", &bad_policy, &mut backend, &mut agent);
        assert!(matches!(
            bad_report.outcome,
            LoopOutcome::InvalidConfiguration(_)
        ));

        let already_ok = "fn register_user(name: &str) { let _ = name; } fn main() { register_user(&String::new()); }";
        let ok_report = run_correction_loop(
            already_ok,
            &LoopPolicy::strict_production(),
            &mut backend,
            &mut agent,
        );
        assert!(matches!(
            ok_report.outcome,
            LoopOutcome::Converged { iterations: 0, .. }
        ));
    }

    #[test]
    fn source_hash_ignores_whitespace_formatting_differences() {
        let a = inspect_rust_source("fn sum(x: u32, y: u32) -> u32 { x + y }");
        let b = inspect_rust_source("fn   sum(\n  x: u32,\n  y: u32\n) -> u32 {\n  x + y\n}");
        assert_eq!(a.normalized_hash, b.normalized_hash);
    }

    // --- Nhóm 3: refactoring_bench ---

    #[test]
    fn old_and_idiomatic_agree_as_sets_and_prove_zero_copy() {
        let metrics = vec![
            MetricRecord::new("B", 500, true),
            MetricRecord::new("A", 400, true),
            MetricRecord::new("B", 600, true),
            MetricRecord::new("C", 900, false),
        ];
        let (mut old, stats) = filter_slow_services_naive(&metrics, 300);
        old.sort();
        assert_eq!(old, vec!["A", "B"]);
        assert_eq!(stats.string_clones, 3);
        assert_eq!(stats.heap_bytes_copied, 3);

        let idiomatic = filter_slow_services_idiomatic(&metrics, 300);
        assert_eq!(idiomatic, vec!["A", "B"]);
        assert!(verify_zero_copy_slices(&metrics, &idiomatic));

        // Một lát cắt ngoài vùng nhớ của `metrics` (từ Heap riêng hoặc hằng tĩnh) phải trả về false!
        let external = String::from("A");
        assert!(!verify_zero_copy_slices(&metrics, &[external.as_str()]));
    }

    #[test]
    fn filter_slow_services_handles_threshold_boundary_strictly() {
        let metrics = vec![
            MetricRecord::new("Exact", 300, true),
            MetricRecord::new("Above", 301, true),
        ];
        assert_eq!(filter_slow_services_idiomatic(&metrics, 300), vec!["Above"]);
        assert!(filter_slow_services_idiomatic(&[], 300).is_empty());
    }

    #[test]
    fn analyzer_average_none_when_empty_or_no_success_and_overflow_safe() {
        assert_eq!(
            MetricsAnalyzer::new(&[]).calculate_average_success_time(),
            None
        );

        let failed_only = vec![MetricRecord::new("X", 100, false)];
        assert_eq!(
            MetricsAnalyzer::new(&failed_only).calculate_average_success_time(),
            None
        );

        let max_vals = vec![
            MetricRecord::new("X", u32::MAX, true),
            MetricRecord::new("Y", u32::MAX, true),
        ];
        assert_eq!(
            MetricsAnalyzer::new(&max_vals).calculate_average_success_time(),
            Some(u32::MAX)
        );
    }

    #[test]
    fn analyzer_p95_latency_calculates_nearest_rank() {
        assert_eq!(MetricsAnalyzer::new(&[]).p95_latency_ms(true), None);

        let single = vec![MetricRecord::new("S", 42, true)];
        assert_eq!(MetricsAnalyzer::new(&single).p95_latency_ms(true), Some(42));

        let mut twenty: Vec<MetricRecord> = (1..=20)
            .map(|ms| MetricRecord::new("API", ms * 10, true))
            .collect();
        twenty.push(MetricRecord::new("API", 9999, false));
        // Với 20 bản ghi thành công: 20 * 95 / 100 = 19 -> index 18 -> giá trị 190ms
        assert_eq!(
            MetricsAnalyzer::new(&twenty).p95_latency_ms(true),
            Some(190)
        );
        // Bao gồm cả bản ghi lỗi (21 bản ghi): (21 * 95).div_ceil(100) = 20 -> index 19 -> 200ms
        assert_eq!(
            MetricsAnalyzer::new(&twenty).p95_latency_ms(false),
            Some(200)
        );
    }

    #[test]
    fn analyzer_summarize_by_service_aggregates_deterministically() {
        let metrics = vec![
            MetricRecord::new("Billing", 200, true),
            MetricRecord::new("Auth", 100, true),
            MetricRecord::new("Billing", 800, false),
            MetricRecord::new("Billing", 400, true),
        ];
        let summary = MetricsAnalyzer::new(&metrics).summarize_by_service();
        let keys: Vec<&str> = summary.keys().copied().collect();
        assert_eq!(keys, vec!["Auth", "Billing"]);

        let billing = summary.get("Billing").unwrap();
        assert_eq!(billing.total_requests, 3);
        assert_eq!(billing.success_requests, 2);
        assert_eq!(billing.total_success_ms, 600);
        assert_eq!(billing.max_latency_ms, 800);
        assert_eq!(billing.average_success_ms(), Some(300));
    }

    #[test]
    fn refactor_audit_approves_zero_copy_iterator_and_rejects_band_aid() {
        let before = r#"
#[allow(clippy::ptr_arg)]
fn slow(v: &Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..v.len() {
        out.push(v[i].clone());
    }
    out
}
"#;
        let clean_after = r#"
fn slow(v: &[String]) -> Vec<&str> {
    v.iter().map(|s| s.as_str()).collect()
}
"#;
        let clean_report = audit_refactor_diff(before, clean_after);
        assert!(clean_report.passed_hygiene);
        assert_eq!(clean_report.clone_reduction, 1);
        assert_eq!(clean_report.index_loop_reduction, 1);
        assert!(clean_report.iterator_adoption_gain >= 3);
        assert_eq!(clean_report.allow_suppression_delta, -1);

        let sloppy_after = r#"
#[allow(clippy::ptr_arg, clippy::needless_range_loop)]
fn slow(v: &Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for s in v {
        out.push(s.clone());
        let _ = out.first().unwrap();
    }
    out
}
"#;
        let sloppy_report = audit_refactor_diff(before, sloppy_after);
        assert!(!sloppy_report.passed_hygiene);
        assert!(sloppy_report.unwrap_reduction < 0);
    }

    #[test]
    fn service_summary_average_returns_none_when_all_failed() {
        let metrics = vec![MetricRecord::new("Worker", 550, false)];
        let summary = MetricsAnalyzer::new(&metrics).summarize_by_service();
        let worker = summary.get("Worker").unwrap();
        assert_eq!(worker.total_requests, 1);
        assert_eq!(worker.success_requests, 0);
        assert_eq!(worker.average_success_ms(), None);
    }

    #[test]
    fn parser_extracts_multiple_notes_and_helps_in_order() {
        let stderr = "\
error[E0382]: borrow of moved value: `x`
  --> src/lib.rs:8:5
   = note: move occurs because `x` has type `String`
   = note: consider changing this parameter type in `use_it` to borrow instead
   = help: consider cloning the value";
        let diags = parse_rustc_diagnostics(stderr).unwrap();
        assert_eq!(diags[0].notes.len(), 2);
        assert_eq!(diags[0].helps.len(), 1);
        assert_eq!(
            diags[0].recommended_strategy,
            FixStrategy::ArchitecturalBorrow
        );
    }
}
