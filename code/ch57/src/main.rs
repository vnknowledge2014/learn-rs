#![forbid(unsafe_code)]

//! Chương 57 — OSWE: Bảo mật ứng dụng Web (Web Application Security).
//! Toàn bộ phòng thí nghiệm chạy thuần `std`, tất định và ngoại tuyến:
//! 1. SQL Injection: bộ tách từ/AST chứng minh tiêm cú pháp vs truy vấn tham số hóa.
//! 2. XSS: thoát ký tự theo ngữ cảnh, chặn scheme nguy hiểm, escape JSON trong `<script>`, CSP.
//! 3. IDOR & Kiểm soát truy cập: kiểm quyền sở hữu, cách ly tenant, Typestate capability, chống Mass Assignment.
//! 4. SSRF: danh sách trắng host/port, chặn IP nội bộ/CGNAT/IPv6-mapped/obfuscated, ghim IP chống DNS Rebinding & kiểm tra Redirect.
//! 5. Xác thực & Mật mã web: so sánh hằng thời gian, SHA-256/HMAC-SHA256 chuẩn giáo khoa, token ký số (chống `alg:none`), CSRF dùng một lần, Cookie flags.
//! 6. Path Traversal: giải mã phần trăm đơn lượt chống mã hóa kép, `Path::components()`, VFS chống thoát symlink & lỗi tiền tố thư mục anh em.
//! 7. Cổng kiểm toán tổng hợp ánh xạ trực tiếp sang OWASP Top 10 (2021) & CWE.

use std::collections::{BTreeMap, HashSet};
use std::error::Error;
use std::fmt;
use std::hint::black_box;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Component, Path, PathBuf};

// ============================================================================
// 0. TẦNG KIỂM TOÁN OWASP TOP 10 (2021)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OwaspCategory {
    A01BrokenAccessControl,
    A02CryptographicFailures,
    A03Injection,
    A04InsecureDesign,
    A05SecurityMisconfiguration,
    A07IdentificationAuthFailures,
    A10ServerSideRequestForgery,
}

impl OwaspCategory {
    pub const fn code(self) -> &'static str {
        match self {
            Self::A01BrokenAccessControl => "A01:2021",
            Self::A02CryptographicFailures => "A02:2021",
            Self::A03Injection => "A03:2021",
            Self::A04InsecureDesign => "A04:2021",
            Self::A05SecurityMisconfiguration => "A05:2021",
            Self::A07IdentificationAuthFailures => "A07:2021",
            Self::A10ServerSideRequestForgery => "A10:2021",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::A01BrokenAccessControl => "Broken Access Control",
            Self::A02CryptographicFailures => "Cryptographic Failures",
            Self::A03Injection => "Injection",
            Self::A04InsecureDesign => "Insecure Design",
            Self::A05SecurityMisconfiguration => "Security Misconfiguration",
            Self::A07IdentificationAuthFailures => "Identification & Authentication Failures",
            Self::A10ServerSideRequestForgery => "Server-Side Request Forgery (SSRF)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityFinding {
    pub category: OwaspCategory,
    pub cwe: &'static str,
    pub blocked: bool,
    pub detail: String,
}

// ============================================================================
// 1. SQL INJECTION — Cú pháp vs Giá trị & Bộ thực thi SQL mô phỏng
// ============================================================================

/// ❌ DÍNH LỖI: ghép chuỗi thẳng vào câu SQL. Kẻ tấn công gửi
/// `' OR '1'='1` để vượt qua điều kiện hoặc `--` để cắt phần sau.
pub fn build_vulnerable_sql(username: &str) -> String {
    format!("SELECT * FROM users WHERE username = '{username}'")
}

/// ❌ DÍNH LỖI (mẫu đăng nhập thực tế): nối chuỗi khiến `' --` cắt bỏ kiểm tra `active = 1`.
pub fn build_vulnerable_active_user_sql(username: &str) -> String {
    format!("SELECT * FROM users WHERE username = '{username}' AND active = 1")
}

/// ✅ SỬA: dùng tham số hóa (placeholder). Dữ liệu người dùng KHÔNG BAO GIỜ
/// trở thành một phần cú pháp SQL — nó chỉ là *giá trị* điền vào chỗ `?`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeSql {
    pub template: String,
    pub param: Vec<String>,
}

pub fn build_safe_sql(username: &str) -> SafeSql {
    SafeSql {
        template: "SELECT * FROM users WHERE username = ?".to_string(),
        param: vec![username.to_string()],
    }
}

/// Kiểm tra một câu đã tham số hóa đúng cách: có chỗ trống `?` và số tham số
/// khớp số chỗ trống.
pub fn is_parameterized(query: &SafeSql) -> bool {
    query.template.matches('?').count() == query.param.len() && query.template.contains('?')
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlValue {
    Text(String),
    Int(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlError {
    SyntaxError(String),
    PlaceholderMismatch { expected: usize, provided: usize },
    MultipleStatementsRejected,
    InvalidColumnOrDirection(String),
}

impl fmt::Display for SqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SyntaxError(msg) => write!(f, "lỗi cú pháp SQL: {msg}"),
            Self::PlaceholderMismatch { expected, provided } => {
                write!(f, "số tham số không khớp: cần {expected}, nhận {provided}")
            }
            Self::MultipleStatementsRejected => {
                write!(f, "từ chối nhiều câu lệnh SQL phân tách bằng ';'")
            }
            Self::InvalidColumnOrDirection(col) => {
                write!(
                    f,
                    "cột hoặc hướng sắp xếp '{col}' không nằm trong danh sách trắng"
                )
            }
        }
    }
}

impl Error for SqlError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlToken {
    Select,
    Star,
    From,
    Where,
    And,
    Or,
    Eq,
    Ident(String),
    StrLit(String),
    IntLit(i64),
    Placeholder,
    Semi,
}

/// Bộ tách từ SQL tối giản hỗ trợ chuỗi nháy đơn (`''`), số nguyên, `?`, `=`, `*`, `;`,
/// từ khóa `SELECT/FROM/WHERE/AND/OR` và chú thích dòng `--`.
pub fn tokenize_sql(sql: &str) -> Result<Vec<SqlToken>, SqlError> {
    let bytes = sql.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            // Chú thích `--` nuốt hết phần còn lại của dòng (kẻ tấn công lợi dụng để cắt mệnh đề sau!)
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        match b {
            b'*' => {
                tokens.push(SqlToken::Star);
                i += 1;
            }
            b'=' => {
                tokens.push(SqlToken::Eq);
                i += 1;
            }
            b'?' => {
                tokens.push(SqlToken::Placeholder);
                i += 1;
            }
            b';' => {
                tokens.push(SqlToken::Semi);
                i += 1;
            }
            b'\'' => {
                i += 1;
                let mut literal = String::new();
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == b'\'' {
                        if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                            literal.push('\'');
                            i += 2;
                        } else {
                            closed = true;
                            i += 1;
                            break;
                        }
                    } else {
                        let ch = sql[i..]
                            .chars()
                            .next()
                            .ok_or_else(|| SqlError::SyntaxError("UTF-8 không hợp lệ".into()))?;
                        literal.push(ch);
                        i += ch.len_utf8();
                    }
                }
                if !closed {
                    return Err(SqlError::SyntaxError("chuỗi SQL thiếu dấu đóng '".into()));
                }
                tokens.push(SqlToken::StrLit(literal));
            }
            b'0'..=b'9' => {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let num: i64 = sql[start..i]
                    .parse()
                    .map_err(|_| SqlError::SyntaxError("số nguyên SQL tràn".into()))?;
                tokens.push(SqlToken::IntLit(num));
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &sql[start..i];
                let tok = match word.to_ascii_uppercase().as_str() {
                    "SELECT" => SqlToken::Select,
                    "FROM" => SqlToken::From,
                    "WHERE" => SqlToken::Where,
                    "AND" => SqlToken::And,
                    "OR" => SqlToken::Or,
                    _ => SqlToken::Ident(word.to_ascii_lowercase()),
                };
                tokens.push(tok);
            }
            other => {
                return Err(SqlError::SyntaxError(format!(
                    "ký tự không hợp lệ trong SQL: {:?}",
                    other as char
                )));
            }
        }
    }
    Ok(tokens)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SqlOperand {
    Column(String),
    StrLit(String),
    IntLit(i64),
    Param(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SqlExpr {
    Eq(SqlOperand, SqlOperand),
    And(Box<SqlExpr>, Box<SqlExpr>),
    Or(Box<SqlExpr>, Box<SqlExpr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedSelect {
    table: String,
    where_clause: Option<SqlExpr>,
    param_count: usize,
}

struct SqlParser<'a> {
    tokens: &'a [SqlToken],
    pos: usize,
    param_count: usize,
}

impl<'a> SqlParser<'a> {
    fn new(tokens: &'a [SqlToken]) -> Self {
        Self {
            tokens,
            pos: 0,
            param_count: 0,
        }
    }

    fn peek(&self) -> Option<&SqlToken> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<&SqlToken> {
        let tok = self.tokens.get(self.pos);
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn expect(&mut self, expected: &SqlToken) -> Result<(), SqlError> {
        match self.next() {
            Some(tok) if tok == expected => Ok(()),
            other => Err(SqlError::SyntaxError(format!(
                "kỳ vọng {expected:?}, gặp {other:?}"
            ))),
        }
    }

    fn parse_select(&mut self) -> Result<ParsedSelect, SqlError> {
        self.expect(&SqlToken::Select)?;
        self.expect(&SqlToken::Star)?;
        self.expect(&SqlToken::From)?;
        let table = match self.next() {
            Some(SqlToken::Ident(t)) => t.clone(),
            other => {
                return Err(SqlError::SyntaxError(format!(
                    "thiếu tên bảng sau FROM, gặp {other:?}"
                )));
            }
        };
        let where_clause = if matches!(self.peek(), Some(SqlToken::Where)) {
            self.next();
            Some(self.parse_or()?)
        } else {
            None
        };
        if matches!(self.peek(), Some(SqlToken::Semi)) {
            self.next();
            if self.peek().is_some() {
                return Err(SqlError::MultipleStatementsRejected);
            }
        }
        if let Some(extra) = self.peek() {
            return Err(SqlError::SyntaxError(format!(
                "dư token ngoài cú pháp ở cuối câu: {extra:?}"
            )));
        }
        Ok(ParsedSelect {
            table,
            where_clause,
            param_count: self.param_count,
        })
    }

    fn parse_or(&mut self) -> Result<SqlExpr, SqlError> {
        let mut lhs = self.parse_and()?;
        while matches!(self.peek(), Some(SqlToken::Or)) {
            self.next();
            let rhs = self.parse_and()?;
            lhs = SqlExpr::Or(Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<SqlExpr, SqlError> {
        let mut lhs = self.parse_eq()?;
        while matches!(self.peek(), Some(SqlToken::And)) {
            self.next();
            let rhs = self.parse_eq()?;
            lhs = SqlExpr::And(Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_eq(&mut self) -> Result<SqlExpr, SqlError> {
        let left = self.parse_operand()?;
        self.expect(&SqlToken::Eq)?;
        let right = self.parse_operand()?;
        Ok(SqlExpr::Eq(left, right))
    }

    fn parse_operand(&mut self) -> Result<SqlOperand, SqlError> {
        match self.next() {
            Some(SqlToken::Ident(name)) => Ok(SqlOperand::Column(name.clone())),
            Some(SqlToken::StrLit(s)) => Ok(SqlOperand::StrLit(s.clone())),
            Some(SqlToken::IntLit(n)) => Ok(SqlOperand::IntLit(*n)),
            Some(SqlToken::Placeholder) => {
                let idx = self.param_count;
                self.param_count += 1;
                Ok(SqlOperand::Param(idx))
            }
            other => Err(SqlError::SyntaxError(format!(
                "toán hạng SQL không hợp lệ: {other:?}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRow {
    pub id: u64,
    pub username: String,
    pub role: String,
    pub active: bool,
}

/// Câu lệnh chuẩn bị sẵn (Prepared Statement): cú pháp đã được biên dịch thành AST
/// trước khi dữ liệu người dùng xuất hiện.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedStatement {
    template: String,
    ast: ParsedSelect,
}

impl PreparedStatement {
    pub fn prepare(template: &str) -> Result<Self, SqlError> {
        let tokens = tokenize_sql(template)?;
        if tokens.iter().any(|t| matches!(t, SqlToken::Semi)) {
            // Mẫu câu truy vấn đơn tuyệt đối không chứa dấu `;` lồng nhiều lệnh.
            let semi_positions = tokens
                .iter()
                .filter(|t| matches!(t, SqlToken::Semi))
                .count();
            if semi_positions > 1 || !matches!(tokens.last(), Some(SqlToken::Semi)) {
                return Err(SqlError::MultipleStatementsRejected);
            }
        }
        let mut parser = SqlParser::new(&tokens);
        let ast = parser.parse_select()?;
        Ok(Self {
            template: template.to_string(),
            ast,
        })
    }

    pub fn placeholder_count(&self) -> usize {
        self.ast.param_count
    }

    pub fn template(&self) -> &str {
        &self.template
    }

    pub fn bind(&self, params: Vec<SqlValue>) -> Result<BoundQuery<'_>, SqlError> {
        if params.len() != self.ast.param_count {
            return Err(SqlError::PlaceholderMismatch {
                expected: self.ast.param_count,
                provided: params.len(),
            });
        }
        Ok(BoundQuery {
            statement: self,
            params,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundQuery<'a> {
    statement: &'a PreparedStatement,
    params: Vec<SqlValue>,
}

/// Cơ sở dữ liệu người dùng mô phỏng trong bộ nhớ để thực thi cả đường ghép chuỗi dính lỗi
/// lẫn đường Prepared Statement an toàn.
#[derive(Debug, Clone)]
pub struct MockUserDb {
    users: Vec<UserRow>,
}

impl MockUserDb {
    pub fn sample() -> Self {
        Self {
            users: vec![
                UserRow {
                    id: 1,
                    username: "admin".to_string(),
                    role: "admin".to_string(),
                    active: true,
                },
                UserRow {
                    id: 2,
                    username: "an".to_string(),
                    role: "user".to_string(),
                    active: true,
                },
                UserRow {
                    id: 3,
                    username: "binh_locked".to_string(),
                    role: "user".to_string(),
                    active: false,
                },
            ],
        }
    }

    /// ❌ Thực thi chuỗi SQL thô do ghép chuỗi: kẻ tấn công đổi được cả cấu trúc cây AST.
    pub fn execute_raw_vulnerable(&self, raw_sql: &str) -> Result<Vec<UserRow>, SqlError> {
        let tokens = tokenize_sql(raw_sql)?;
        let mut parser = SqlParser::new(&tokens);
        let ast = parser.parse_select()?;
        if ast.param_count != 0 {
            return Err(SqlError::PlaceholderMismatch {
                expected: ast.param_count,
                provided: 0,
            });
        }
        self.eval_ast(&ast, &[])
    }

    /// ✅ Thực thi câu lệnh đã chuẩn bị sẵn: tham số KHÔNG bao giờ đi qua bộ tách từ SQL.
    pub fn execute_prepared(&self, bound: &BoundQuery<'_>) -> Result<Vec<UserRow>, SqlError> {
        self.eval_ast(&bound.statement.ast, &bound.params)
    }

    fn eval_ast(&self, ast: &ParsedSelect, params: &[SqlValue]) -> Result<Vec<UserRow>, SqlError> {
        if ast.table != "users" {
            return Err(SqlError::SyntaxError(format!(
                "bảng '{}' không tồn tại",
                ast.table
            )));
        }
        let mut out = Vec::new();
        for row in &self.users {
            let matched = match &ast.where_clause {
                Some(expr) => eval_expr(expr, row, params)?,
                None => true,
            };
            if matched {
                out.push(row.clone());
            }
        }
        Ok(out)
    }
}

fn eval_operand(op: &SqlOperand, row: &UserRow, params: &[SqlValue]) -> Result<SqlValue, SqlError> {
    match op {
        SqlOperand::Column(col) => match col.as_str() {
            "id" => Ok(SqlValue::Int(i64::try_from(row.id).unwrap_or(i64::MAX))),
            "username" => Ok(SqlValue::Text(row.username.clone())),
            "role" => Ok(SqlValue::Text(row.role.clone())),
            "active" => Ok(SqlValue::Int(i64::from(row.active))),
            other => Err(SqlError::SyntaxError(format!(
                "cột '{other}' không tồn tại"
            ))),
        },
        SqlOperand::StrLit(s) => Ok(SqlValue::Text(s.clone())),
        SqlOperand::IntLit(n) => Ok(SqlValue::Int(*n)),
        SqlOperand::Param(idx) => params
            .get(*idx)
            .cloned()
            .ok_or(SqlError::PlaceholderMismatch {
                expected: idx + 1,
                provided: params.len(),
            }),
    }
}

fn eval_expr(expr: &SqlExpr, row: &UserRow, params: &[SqlValue]) -> Result<bool, SqlError> {
    match expr {
        SqlExpr::Eq(l, r) => Ok(eval_operand(l, row, params)? == eval_operand(r, row, params)?),
        SqlExpr::And(a, b) => Ok(eval_expr(a, row, params)? && eval_expr(b, row, params)?),
        SqlExpr::Or(a, b) => Ok(eval_expr(a, row, params)? || eval_expr(b, row, params)?),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Asc,
    Desc,
}

/// ✅ Danh sách trắng định danh cho `ORDER BY` (vì `?` không gắn được cho tên cột/hướng).
pub fn safe_order_by(
    requested_col: &str,
    direction: SortDirection,
    allowed_cols: &[&str],
) -> Result<String, SqlError> {
    let matched = allowed_cols
        .iter()
        .find(|&&c| c.eq_ignore_ascii_case(requested_col))
        .ok_or_else(|| SqlError::InvalidColumnOrDirection(requested_col.to_string()))?;
    let dir_kw = match direction {
        SortDirection::Asc => "ASC",
        SortDirection::Desc => "DESC",
    };
    Ok(format!("ORDER BY {matched} {dir_kw}"))
}

// ============================================================================
// 2. XSS (Cross-Site Scripting) — Thoát theo Ngữ cảnh, Kiểu SafeHtml & CSP
// ============================================================================

/// ✅ Thoát các ký tự nguy hiểm trước khi nhúng dữ liệu người dùng vào thân HTML.
/// Thực hiện trong đúng một lượt duyệt (khởi đầu với `&` là không bao giờ thoát chồng).
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

/// ❌ DÍNH LỖI: nhúng thẳng đầu vào vào HTML.
pub fn render_comment_vulnerable(comment: &str) -> String {
    format!("<div class=\"cmt\">{comment}</div>")
}

/// ✅ SỬA: thoát trước khi nhúng.
pub fn render_comment_safe(comment: &str) -> String {
    format!("<div class=\"cmt\">{}</div>", escape_html(comment))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XssError {
    ControlCharacterInUrl,
    DangerousScheme(String),
}

impl fmt::Display for XssError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ControlCharacterInUrl => {
                write!(
                    f,
                    "URL chứa ký tự điều khiển ẩn (nguy cơ qua mặt bộ lọc scheme)"
                )
            }
            Self::DangerousScheme(s) => write!(f, "scheme URL nguy hiểm bị chặn: {s}"),
        }
    }
}

impl Error for XssError {}

/// ✅ Kiểm chứng và thoát an toàn URL dùng cho thuộc tính `href` / `src`.
/// Chặn `javascript:`, `vbscript:`, `data:`, ký tự điều khiển (`\t`, `\n`, `\r`, `\0`)
/// và protocol-relative `//evil.com`.
pub fn sanitize_href_url(raw: &str) -> Result<String, XssError> {
    let trimmed = raw.trim();
    if trimmed.chars().any(|c| c.is_ascii_control()) {
        return Err(XssError::ControlCharacterInUrl);
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some((scheme, _)) = lower.split_once(':') {
        // Chỉ xét như scheme nếu phần trước `:` hợp lệ theo RFC 3986 (ALPHA *(ALPHA / DIGIT / "+" / "-" / "."))
        let is_valid_scheme_syntax = !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'));
        if is_valid_scheme_syntax && scheme != "http" && scheme != "https" {
            return Err(XssError::DangerousScheme(scheme.to_string()));
        }
    }
    if lower.starts_with("//") {
        return Err(XssError::DangerousScheme("protocol-relative //".into()));
    }
    Ok(escape_html(trimmed))
}

/// ✅ Thoát dữ liệu JSON trước khi nhúng vào `<script type="application/json">...</script>`:
/// ngăn chuỗi `</script>` thoát khỏi thẻ script (kể cả ký tự phân tách dòng JS U+2028/U+2029).
pub fn escape_json_for_script(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for ch in json.chars() {
        match ch {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(ch),
        }
    }
    out
}

/// Kiểu bọc HTML đã được thoát an toàn (trường bên trong riêng tư: bên ngoài không thể
/// tạo `SafeHtml` từ chuỗi thô chưa qua kiểm tra ngữ cảnh).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeHtml(String);

impl SafeHtml {
    pub fn paragraph(text: &str) -> Self {
        Self(format!("<p>{}</p>", escape_html(text)))
    }

    pub fn quoted_attr_badge(title: &str, label: &str) -> Self {
        Self(format!(
            "<span title=\"{}\">{}</span>",
            escape_html(title),
            escape_html(label)
        ))
    }

    pub fn link_anchor(href: &str, label: &str) -> Result<Self, XssError> {
        let safe_href = sanitize_href_url(href)?;
        Ok(Self(format!(
            "<a href=\"{safe_href}\" rel=\"noopener noreferrer\">{}</a>",
            escape_html(label)
        )))
    }

    pub fn json_script_tag(id: &str, raw_json: &str) -> Self {
        let safe_id = escape_html(id);
        let safe_body = escape_json_for_script(raw_json);
        Self(format!(
            "<script id=\"{safe_id}\" type=\"application/json\">{safe_body}</script>"
        ))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SafeHtml {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Tạo tiêu đề Content-Security-Policy (CSP) nghiêm ngặt làm tuyến phòng thủ chiều sâu chống XSS.
/// Fail-closed: nếu nonce chứa ký tự ngoài `[A-Za-z0-9_-]`, thay bằng `invalid-nonce` để chặn tiêm chỉ thị.
pub fn strict_csp_header(nonce: &str) -> String {
    let valid = !nonce.is_empty()
        && nonce
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let safe_nonce = if valid { nonce } else { "invalid-nonce" };
    format!(
        "default-src 'none'; script-src 'nonce-{safe_nonce}' 'strict-dynamic'; \
         style-src 'self'; img-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'"
    )
}

// ============================================================================
// 3. IDOR (BOLA), BFLA, CÁCH LY TENANT & CHỐNG MASS ASSIGNMENT
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct Invoice {
    pub id: u64,
    pub owner: u64,
    pub amount: u64,
}

#[derive(Debug, PartialEq)]
pub enum AccessError {
    NotFound,
    Forbidden,
}

/// ❌ DÍNH LỖI: chỉ tra theo id, KHÔNG kiểm tra người gọi có sở hữu không.
pub fn view_invoice_vulnerable(store: &[Invoice], id: u64) -> Option<&Invoice> {
    store.iter().find(|h| h.id == id)
}

/// ✅ SỬA: bắt buộc truyền id người gọi và kiểm tra quyền sở hữu.
pub fn view_invoice_safe(store: &[Invoice], id: u64, caller: u64) -> Result<&Invoice, AccessError> {
    let invoice = store
        .iter()
        .find(|h| h.id == id)
        .ok_or(AccessError::NotFound)?;
    if invoice.owner != caller {
        return Err(AccessError::Forbidden);
    }
    Ok(invoice)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WebRole {
    Guest = 0,
    Customer = 1,
    Support = 2,
    Admin = 3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionPrincipal {
    pub user_id: u64,
    pub tenant_id: u64,
    pub role: WebRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TenantInvoice {
    pub id: u64,
    pub tenant_id: u64,
    pub owner_id: u64,
    pub amount_cents: u64,
    pub status: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthzError {
    NotFoundOrHidden,
    CrossTenantDenied,
    ForbiddenBola,
    InsufficientRole { required: WebRole, actual: WebRole },
    MassAssignmentRejected(String),
}

impl fmt::Display for AuthzError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFoundOrHidden => write!(f, "không tìm thấy tài nguyên (404)"),
            Self::CrossTenantDenied => write!(f, "từ chối truy cập chéo tenant (403)"),
            Self::ForbiddenBola => write!(f, "không phải chủ sở hữu đối tượng (BOLA/IDOR)"),
            Self::InsufficientRole { required, actual } => write!(
                f,
                "thiếu quyền chức năng (BFLA): cần {required:?}, hiện tại {actual:?}"
            ),
            Self::MassAssignmentRejected(field) => {
                write!(f, "chặn gán hàng loạt trường nhạy cảm: {field}")
            }
        }
    }
}

impl Error for AuthzError {}

/// Chứng từ năng lực (Capability Wrapper): trường bên trong riêng tư nên KHÔNG THỂ
/// tự tạo bên ngoài mô-đun — bắt buộc đi qua `authorize_invoice_access`.
#[derive(Debug, Clone, Copy)]
pub struct AuthorizedInvoice<'a>(&'a TenantInvoice);

impl<'a> AuthorizedInvoice<'a> {
    pub fn invoice(&self) -> &'a TenantInvoice {
        self.0
    }
}

/// ✅ Kiểm soát truy cập đa tầng chống IDOR/BOLA và cách ly Tenant.
/// Khi `anti_enumeration == true`, tài nguyên thuộc tenant/chủ khác trả về `404 NotFoundOrHidden`
/// để kẻ tấn công không dò quét được ID hợp lệ.
pub fn authorize_invoice_access<'a>(
    store: &'a [TenantInvoice],
    invoice_id: u64,
    caller: &SessionPrincipal,
    anti_enumeration: bool,
) -> Result<AuthorizedInvoice<'a>, AuthzError> {
    let inv = store
        .iter()
        .find(|item| item.id == invoice_id)
        .ok_or(AuthzError::NotFoundOrHidden)?;

    if inv.tenant_id != caller.tenant_id {
        return Err(if anti_enumeration {
            AuthzError::NotFoundOrHidden
        } else {
            AuthzError::CrossTenantDenied
        });
    }
    if caller.role < WebRole::Support && inv.owner_id != caller.user_id {
        return Err(if anti_enumeration {
            AuthzError::NotFoundOrHidden
        } else {
            AuthzError::ForbiddenBola
        });
    }
    Ok(AuthorizedInvoice(inv))
}

/// Hàm nghiệp vụ xuất biên lai chỉ nhận `AuthorizedInvoice` — trình biên dịch ngăn gọi trực tiếp với `TenantInvoice` chưa xác thực quyền!
pub fn render_invoice_receipt(cap: AuthorizedInvoice<'_>) -> String {
    let inv = cap.invoice();
    format!(
        "Invoice #{} (tenant {}, owner {}): {} cents [{}]",
        inv.id, inv.tenant_id, inv.owner_id, inv.amount_cents, inv.status
    )
}

/// BFLA: kiểm tra quyền ở cấp chức năng (Function-Level Authorization).
pub fn require_min_role(caller: &SessionPrincipal, required: WebRole) -> Result<(), AuthzError> {
    if caller.role < required {
        return Err(AuthzError::InsufficientRole {
            required,
            actual: caller.role,
        });
    }
    Ok(())
}

/// DTO đầu vào từ client cho phép chỉnh sửa hồ sơ: cố tình tách khỏi thực thể lưu trữ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfilePatchDto {
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeProfilePatch {
    pub display_name: String,
}

/// ✅ Chống Mass Assignment (gán hàng loạt): từ chối thẳng nếu client cố gửi các trường
/// nhạy cảm như `role`, `is_admin`, `tenant_id`, `balance`.
pub fn parse_safe_profile_patch(dto: &ProfilePatchDto) -> Result<SafeProfilePatch, AuthzError> {
    const FORBIDDEN_MASS_FIELDS: [&str; 4] = ["role", "is_admin", "tenant_id", "balance"];
    for key in dto.fields.keys() {
        let lower = key.to_ascii_lowercase();
        if FORBIDDEN_MASS_FIELDS.contains(&lower.as_str()) {
            return Err(AuthzError::MassAssignmentRejected(key.clone()));
        }
    }
    let display_name = dto
        .fields
        .get("display_name")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && s.chars().count() <= 40)
        .ok_or_else(|| AuthzError::MassAssignmentRejected("thiếu hoặc sai display_name".into()))?;
    Ok(SafeProfilePatch {
        display_name: display_name.to_string(),
    })
}

// ============================================================================
// 4. SSRF (Server-Side Request Forgery) — Whitelist, IPv4/IPv6, DNS Pinning & Redirect
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlError {
    NotHttp,
    HasCredentials,
    PointsToPrivateNetwork,
    HostNotAllowed,
    ControlCharsOrBackslash,
    ObfuscatedIpRejected,
    PortNotAllowed(u16),
    DnsResolutionFailed(String),
    TooManyRedirects,
}

impl fmt::Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotHttp => write!(f, "chỉ chấp nhận giao thức http:// hoặc https://"),
            Self::HasCredentials => {
                write!(f, "từ chối thông tin đăng nhập '@' trong authority URL")
            }
            Self::PointsToPrivateNetwork => {
                write!(f, "URL trỏ vào dải mạng nội bộ/loopback/metadata")
            }
            Self::HostNotAllowed => write!(f, "host không nằm trong danh sách trắng"),
            Self::ControlCharsOrBackslash => write!(f, "URL chứa ký tự điều khiển hoặc dấu '\\'"),
            Self::ObfuscatedIpRejected => {
                write!(f, "từ chối biểu diễn IP ngụy trang (decimal/octal/hex)")
            }
            Self::PortNotAllowed(p) => write!(f, "cổng {p} không nằm trong danh sách trắng"),
            Self::DnsResolutionFailed(h) => write!(f, "không phân giải được DNS cho host '{h}'"),
            Self::TooManyRedirects => write!(f, "vượt quá số lần chuyển hướng (redirect) cho phép"),
        }
    }
}

impl Error for UrlError {}

/// ✅ Kiểm tra URL trước khi máy chủ đi lấy nội dung (chống SSRF).
pub fn is_safe_url(url: &str, allowed_hosts: &[&str]) -> Result<(), UrlError> {
    if url.chars().any(|c| c.is_ascii_control()) || url.contains('\\') {
        return Err(UrlError::ControlCharsOrBackslash);
    }
    let lower = url.to_ascii_lowercase();
    let after_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .ok_or(UrlError::NotHttp)?;

    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err(UrlError::HasCredentials);
    }
    let host = match authority.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    let host = host.trim_end_matches('.');
    if host.is_empty() {
        return Err(UrlError::HostNotAllowed);
    }

    if is_internal_address(host) {
        return Err(UrlError::PointsToPrivateNetwork);
    }
    if !allowed_hosts.iter().any(|h| h.eq_ignore_ascii_case(host)) {
        return Err(UrlError::HostNotAllowed);
    }
    Ok(())
}

/// Host có trỏ vào mạng nội bộ / riêng tư / metadata không.
pub fn is_internal_address(host: &str) -> bool {
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => is_internal_v4(v4),
        Ok(IpAddr::V6(v6)) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_internal_v4(v4);
            }
            let segs = v6.segments();
            // NAT64 well-known prefix 64:ff9b::/96 nhúng IPv4 ở 32 bit cuối
            if segs[0] == 0x0064
                && segs[1] == 0xff9b
                && segs[2] == 0
                && segs[3] == 0
                && segs[4] == 0
                && segs[5] == 0
            {
                let embedded = Ipv4Addr::new(
                    (segs[6] >> 8) as u8,
                    (segs[6] & 0xff) as u8,
                    (segs[7] >> 8) as u8,
                    (segs[7] & 0xff) as u8,
                );
                return is_internal_v4(embedded);
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (segs[0] & 0xfe00) == 0xfc00 // fc00::/7 Unique Local
                || (segs[0] & 0xffc0) == 0xfe80 // fe80::/10 Link-local
        }
        Err(_) => false,
    }
}

fn is_internal_v4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    let is_cgnat = a == 100 && (64..=127).contains(&b); // RFC 6598 100.64.0.0/10
    let is_this_network = a == 0; // 0.0.0.0/8
    let is_benchmark = a == 198 && (b == 18 || b == 19); // 198.18.0.0/15
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || is_cgnat
        || is_this_network
        || is_benchmark
}

fn is_obfuscated_ip_notation(host: &str) -> bool {
    if host.is_empty() {
        return false;
    }
    // Dạng số nguyên thập phân trần (ví dụ 2852039166 = 169.254.169.254) hoặc hex trần (0xa9fea9fe)
    if host.bytes().all(|b| b.is_ascii_digit()) || host.starts_with("0x") {
        return true;
    }
    // IPv4 dạng rút gọn hoặc có tiền tố octal/hex từng octet (127.1, 0177.0.0.1, 0x7f.0.0.1)
    let parts: Vec<&str> = host.split('.').collect();
    if (2..=4).contains(&parts.len()) {
        let all_numeric_parts = parts.iter().all(|p| {
            !p.is_empty()
                && (p.starts_with("0x") && p[2..].bytes().all(|b| b.is_ascii_hexdigit())
                    || p.bytes().all(|b| b.is_ascii_digit()))
        });
        if all_numeric_parts
            && (parts.len() < 4
                || parts
                    .iter()
                    .any(|p| p.starts_with("0x") || (p.len() > 1 && p.starts_with('0'))))
        {
            return true;
        }
    }
    false
}

/// Bộ phân giải DNS giả lập tất định để kiểm thử phòng thủ DNS Rebinding ngoại tuyến.
#[derive(Debug, Default, Clone)]
pub struct MockDnsResolver {
    records: BTreeMap<String, Vec<IpAddr>>,
}

impl MockDnsResolver {
    pub fn with_record(mut self, host: &str, ips: Vec<IpAddr>) -> Self {
        self.records.insert(host.to_ascii_lowercase(), ips);
        self
    }

    pub fn resolve(&self, host: &str) -> Option<&[IpAddr]> {
        self.records
            .get(&host.to_ascii_lowercase())
            .map(Vec::as_slice)
    }
}

/// Đích mạng đã kiểm chứng và **ghim chặt IP** (`pinned_ip`) sau bước phân giải DNS,
/// ngăn chặn tấn công TOCTOU DNS Rebinding khi HTTP client kết nối ngay sau đó.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedEndpoint {
    pub scheme: &'static str,
    pub host: String,
    pub port: u16,
    pub pinned_ip: IpAddr,
}

#[derive(Debug, Clone)]
pub struct SsrfGuard {
    allowed_hosts: Vec<String>,
    allowed_ports: Vec<u16>,
    max_redirects: usize,
}

impl SsrfGuard {
    pub fn new(allowed_hosts: &[&str], allowed_ports: &[u16], max_redirects: usize) -> Self {
        Self {
            allowed_hosts: allowed_hosts
                .iter()
                .map(|h| h.to_ascii_lowercase())
                .collect(),
            allowed_ports: allowed_ports.to_vec(),
            max_redirects,
        }
    }

    pub fn validate_and_pin(
        &self,
        url: &str,
        dns: &MockDnsResolver,
    ) -> Result<ValidatedEndpoint, UrlError> {
        if url
            .chars()
            .any(|c| c.is_ascii_control() || c.is_ascii_whitespace())
            || url.contains('\\')
        {
            return Err(UrlError::ControlCharsOrBackslash);
        }
        let lower = url.to_ascii_lowercase();
        let (scheme, default_port, after_scheme) =
            if let Some(rest) = lower.strip_prefix("https://") {
                ("https", 443u16, rest)
            } else if let Some(rest) = lower.strip_prefix("http://") {
                ("http", 80u16, rest)
            } else {
                return Err(UrlError::NotHttp);
            };

        let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
        if authority.contains('@') {
            return Err(UrlError::HasCredentials);
        }

        let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
            let (v6, after_bracket) = rest.split_once(']').ok_or(UrlError::HostNotAllowed)?;
            let port = if let Some(p_str) = after_bracket.strip_prefix(':') {
                p_str
                    .parse::<u16>()
                    .map_err(|_| UrlError::PortNotAllowed(0))?
            } else if after_bracket.is_empty() {
                default_port
            } else {
                return Err(UrlError::HostNotAllowed);
            };
            (v6, port)
        } else if let Some((h, p_str)) = authority.split_once(':') {
            let port = p_str
                .parse::<u16>()
                .map_err(|_| UrlError::PortNotAllowed(0))?;
            (h, port)
        } else {
            (authority, default_port)
        };

        let host = host.trim_end_matches('.');
        if !self.allowed_ports.contains(&port) {
            return Err(UrlError::PortNotAllowed(port));
        }
        if is_obfuscated_ip_notation(host) {
            return Err(UrlError::ObfuscatedIpRejected);
        }
        if is_internal_address(host) {
            return Err(UrlError::PointsToPrivateNetwork);
        }
        if !self.allowed_hosts.iter().any(|h| h == host) {
            return Err(UrlError::HostNotAllowed);
        }

        // Bước phân giải DNS + Ghim IP: mọi bản ghi A/AAAA trả về đều phải là IP công cộng!
        let ips = if let Ok(ip) = host.parse::<IpAddr>() {
            vec![ip]
        } else {
            dns.resolve(host)
                .ok_or_else(|| UrlError::DnsResolutionFailed(host.to_string()))?
                .to_vec()
        };
        if ips.is_empty() {
            return Err(UrlError::DnsResolutionFailed(host.to_string()));
        }
        for ip in &ips {
            if is_internal_address(&ip.to_string()) {
                return Err(UrlError::PointsToPrivateNetwork);
            }
        }

        Ok(ValidatedEndpoint {
            scheme,
            host: host.to_string(),
            port,
            pinned_ip: ips[0],
        })
    }

    /// Kiểm chứng toàn bộ chuỗi chuyển hướng HTTP (Redirect Chain): chặn đòn SSRF nhảy từ
    /// `https://api.good.vn/go` -> `302 Location: http://169.254.169.254/`.
    pub fn validate_redirect_chain(
        &self,
        initial_url: &str,
        redirect_hops: &[&str],
        dns: &MockDnsResolver,
    ) -> Result<ValidatedEndpoint, UrlError> {
        if redirect_hops.len() > self.max_redirects {
            return Err(UrlError::TooManyRedirects);
        }
        let mut current = self.validate_and_pin(initial_url, dns)?;
        for hop in redirect_hops {
            current = self.validate_and_pin(hop, dns)?;
        }
        Ok(current)
    }
}

// ============================================================================
// 5. XÁC THỰC, SO SÁNH HẰNG THỜI GIAN, SHA-256/HMAC, TOKEN KÝ SỐ & CSRF
// ============================================================================

/// ✅ So sánh lát cắt byte theo thời gian bất biến trong mô hình giáo khoa thuần `std`.
/// (Trong sản phẩm thực, luôn dùng `subtle::ConstantTimeEq` để tránh tối ưu hóa của LLVM.)
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (x, y) in a.iter().zip(b) {
        diff |= x ^ y;
    }
    black_box(diff) == 0
}

/// ✅ So sánh độ dài cố định (32 byte HMAC/hash): loại bỏ luôn nhánh kiểm tra độ dài.
pub fn constant_time_eq_fixed<const N: usize>(a: &[u8; N], b: &[u8; N]) -> bool {
    let mut diff: u8 = 0;
    for i in 0..N {
        diff |= a[i] ^ b[i];
    }
    black_box(diff) == 0
}

#[derive(Debug, PartialEq)]
pub enum PasswordError {
    TooShort,
    MissingUppercase,
    MissingDigit,
    MissingSymbol,
}

/// Kiểm tra độ mạnh mật khẩu — chính sách tối thiểu.
pub fn check_strength(password: &str) -> Result<(), Vec<PasswordError>> {
    let mut errors = Vec::new();
    if password.chars().count() < 12 {
        errors.push(PasswordError::TooShort);
    }
    if !password.chars().any(|c| c.is_uppercase()) {
        errors.push(PasswordError::MissingUppercase);
    }
    if !password.chars().any(|c| c.is_ascii_digit()) {
        errors.push(PasswordError::MissingDigit);
    }
    if !password.chars().any(|c| !c.is_alphanumeric()) {
        errors.push(PasswordError::MissingSymbol);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// SHA-256 chuẩn FIPS 180-4 thuần `std` phục vụ kiểm thử chữ ký token/CSRF ngoại tuyến.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let (blocks, _) = padded.as_chunks::<64>();
    for block in blocks {
        let mut w = [0u32; 64];
        let (words, _) = block.as_chunks::<4>();
        for (i, word) in words.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        let next = [a, b, c, d, e, f, g, h];
        for (dst, add) in state.iter_mut().zip(next) {
            *dst = dst.wrapping_add(add);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// HMAC-SHA256 chuẩn RFC 2104 thuần `std` (trong sản phẩm thật dùng crate `hmac` + `sha2`).
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);

    let mut outer = Vec::with_capacity(64 + 32);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

fn hex_decode_32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    let bytes = hex.as_bytes();
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Bản ghi mật khẩu đã băm kèm muối (salt) và số vòng lặp (mô phỏng kéo dãn khóa;
/// trong sản phẩm thật dùng `argon2::Argon2` với bộ nhớ cứng chống GPU/ASIC).
#[derive(Clone, PartialEq, Eq)]
pub struct PasswordDigest {
    pub salt: [u8; 16],
    pub rounds: u32,
    pub digest: [u8; 32],
}

impl fmt::Debug for PasswordDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PasswordDigest(rounds={}, salt={}, digest=[REDACTED])",
            self.rounds,
            hex_encode(&self.salt)
        )
    }
}

impl PasswordDigest {
    pub fn create(password: &str, salt: [u8; 16], rounds: u32) -> Result<Self, &'static str> {
        if password.len() > 128 {
            return Err("mật khẩu vượt 128 byte (chặn DoS hàm băm)");
        }
        check_strength(password).map_err(|_| "mật khẩu không đạt chính sách độ mạnh")?;
        let rounds = rounds.max(1);
        let digest = stretch_password(password.as_bytes(), &salt, rounds);
        Ok(Self {
            salt,
            rounds,
            digest,
        })
    }

    pub fn verify(&self, candidate: &str) -> bool {
        if candidate.len() > 128 {
            return false;
        }
        let computed = stretch_password(candidate.as_bytes(), &self.salt, self.rounds);
        constant_time_eq_fixed(&computed, &self.digest)
    }
}

fn stretch_password(password: &[u8], salt: &[u8; 16], rounds: u32) -> [u8; 32] {
    let mut acc = hmac_sha256(password, salt);
    for round in 1..rounds {
        let mut msg = [0u8; 36];
        msg[..32].copy_from_slice(&acc);
        msg[32..].copy_from_slice(&round.to_be_bytes());
        acc = hmac_sha256(password, &msg);
    }
    acc
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenError {
    MalformedFormat,
    RejectedAlgorithm(String),
    InvalidSignature,
    Expired { exp: u64, now: u64 },
}

impl fmt::Display for TokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedFormat => write!(f, "định dạng token không hợp lệ"),
            Self::RejectedAlgorithm(alg) => {
                write!(
                    f,
                    "thuật toán '{alg}' bị từ chối (chỉ chấp nhận HS256 cố định)"
                )
            }
            Self::InvalidSignature => write!(f, "chữ ký HMAC của token không khớp"),
            Self::Expired { exp, now } => write!(f, "token hết hạn (exp={exp} <= now={now})"),
        }
    }
}

impl Error for TokenError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenClaims {
    pub sub: u64,
    pub tenant_id: u64,
    pub role: WebRole,
    pub exp: u64,
}

fn role_to_str(role: WebRole) -> &'static str {
    match role {
        WebRole::Guest => "guest",
        WebRole::Customer => "customer",
        WebRole::Support => "support",
        WebRole::Admin => "admin",
    }
}

fn str_to_role(s: &str) -> Option<WebRole> {
    match s {
        "guest" => Some(WebRole::Guest),
        "customer" => Some(WebRole::Customer),
        "support" => Some(WebRole::Support),
        "admin" => Some(WebRole::Admin),
        _ => None,
    }
}

/// ✅ Ký token phiên kiểu `header.payload.signature` bằng thuật toán `HS256` cố định.
pub fn sign_session_token(claims: &TokenClaims, secret: &[u8]) -> String {
    let signing_input = format!(
        "alg=HS256.sub={};tenant={};role={};exp={}",
        claims.sub,
        claims.tenant_id,
        role_to_str(claims.role),
        claims.exp
    );
    let mac = hmac_sha256(secret, signing_input.as_bytes());
    format!("{signing_input}.{}", hex_encode(&mac))
}

/// ✅ Xác thực token: khóa cứng thuật toán mong đợi ở phía máy chủ (chặn `alg=none` và
/// lỗi nhầm lẫn khóa `RS256->HS256`), kiểm tra chữ ký bằng thời gian bất biến và hạn dùng.
pub fn verify_session_token(
    token: &str,
    secret: &[u8],
    now_epoch: u64,
) -> Result<TokenClaims, TokenError> {
    let (signing_input, sig_hex) = token.rsplit_once('.').ok_or(TokenError::MalformedFormat)?;
    let (header, payload) = signing_input
        .split_once('.')
        .ok_or(TokenError::MalformedFormat)?;

    let alg = header
        .strip_prefix("alg=")
        .ok_or(TokenError::MalformedFormat)?;
    if alg != "HS256" {
        return Err(TokenError::RejectedAlgorithm(alg.to_string()));
    }

    let provided_mac = hex_decode_32(sig_hex).ok_or(TokenError::InvalidSignature)?;
    let expected_mac = hmac_sha256(secret, signing_input.as_bytes());
    if !constant_time_eq_fixed(&provided_mac, &expected_mac) {
        return Err(TokenError::InvalidSignature);
    }

    let mut sub = None;
    let mut tenant_id = None;
    let mut role = None;
    let mut exp = None;
    for part in payload.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            match k {
                "sub" => sub = v.parse::<u64>().ok(),
                "tenant" => tenant_id = v.parse::<u64>().ok(),
                "role" => role = str_to_role(v),
                "exp" => exp = v.parse::<u64>().ok(),
                _ => {}
            }
        }
    }
    let claims = TokenClaims {
        sub: sub.ok_or(TokenError::MalformedFormat)?,
        tenant_id: tenant_id.ok_or(TokenError::MalformedFormat)?,
        role: role.ok_or(TokenError::MalformedFormat)?,
        exp: exp.ok_or(TokenError::MalformedFormat)?,
    };
    if now_epoch >= claims.exp {
        return Err(TokenError::Expired {
            exp: claims.exp,
            now: now_epoch,
        });
    }
    Ok(claims)
}

/// Token CSRF dùng một lần theo mô hình Affine Type: `.consume(self)` tiêu thụ luôn giá trị,
/// ngăn chặn tái sử dụng token trên nhiều yêu cầu ngay lúc biên dịch.
#[derive(Clone, PartialEq, Eq)]
pub struct OneTimeCsrfToken {
    value: String,
}

impl fmt::Debug for OneTimeCsrfToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OneTimeCsrfToken([REDACTED])")
    }
}

impl OneTimeCsrfToken {
    pub fn issue(csrf_key: &[u8], session_id: &str, nonce: &str) -> Self {
        let msg = format!("{session_id}:{nonce}");
        let mac = hmac_sha256(csrf_key, msg.as_bytes());
        Self {
            value: format!("{nonce}.{}", hex_encode(&mac)),
        }
    }

    pub fn token_str(&self) -> &str {
        &self.value
    }

    pub fn consume_and_verify(
        self,
        csrf_key: &[u8],
        session_id: &str,
        submitted: &str,
    ) -> Result<(), TokenError> {
        let (nonce, sig_hex) = submitted
            .split_once('.')
            .ok_or(TokenError::MalformedFormat)?;
        let expected_mac = hmac_sha256(csrf_key, format!("{session_id}:{nonce}").as_bytes());
        let provided_mac = hex_decode_32(sig_hex).ok_or(TokenError::InvalidSignature)?;
        let expected_token_bytes = self.value.as_bytes();
        let submitted_bytes = submitted.as_bytes();
        if !constant_time_eq_fixed(&expected_mac, &provided_mac)
            || !constant_time_eq(expected_token_bytes, submitted_bytes)
        {
            return Err(TokenError::InvalidSignature);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameSiteMode {
    Strict,
    Lax,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardenedCookieSpec {
    pub name: String,
    pub http_only: bool,
    pub secure: bool,
    pub same_site: SameSiteMode,
    pub path: String,
}

impl HardenedCookieSpec {
    pub fn host_session_cookie(name: &str) -> Result<Self, &'static str> {
        if !name.starts_with("__Host-") {
            return Err("cookie phiên nhạy cảm nên dùng tiền tố __Host-");
        }
        Ok(Self {
            name: name.to_string(),
            http_only: true,
            secure: true,
            same_site: SameSiteMode::Strict,
            path: "/".to_string(),
        })
    }

    pub fn to_set_cookie_header(&self, redacted_value: &str) -> String {
        let ss = match self.same_site {
            SameSiteMode::Strict => "Strict",
            SameSiteMode::Lax => "Lax",
        };
        format!(
            "{}={}; Path={}; {}; {}; SameSite={ss}",
            self.name,
            redacted_value,
            self.path,
            if self.http_only { "HttpOnly" } else { "" },
            if self.secure { "Secure" } else { "" }
        )
    }
}

// ============================================================================
// 6. PATH TRAVERSAL — Giải mã trước khi kiểm tra, Components & Chống Symlink
// ============================================================================

/// ✅ Kiểm tra đường dẫn tệp do người dùng cung cấp theo từng thành phần (`Path::components`).
pub fn safe_path(root: &str, requested: &str) -> Result<PathBuf, String> {
    let blocked = || format!("Đường dẫn nguy hiểm bị chặn: {requested:?}");
    if requested.is_empty()
        || requested.contains('\0')
        || requested.contains('\\')
        || has_windows_drive_prefix(requested)
    {
        return Err(blocked());
    }
    let mut result = PathBuf::from(root);
    for component in Path::new(requested).components() {
        match component {
            Component::Normal(part) => result.push(part),
            Component::CurDir => {}
            _ => return Err(blocked()),
        }
    }
    Ok(result)
}

fn has_windows_drive_prefix(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    EmptyPath,
    NullByte,
    BackslashOrDrivePrefix,
    TraversalSegment,
    MalformedPercentEncoding,
    DoubleEncodingDetected,
    NotFound,
    SymlinkLoopDetected,
    EscapedRootAfterCanonicalize,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPath => write!(f, "đường dẫn rỗng"),
            Self::NullByte => write!(f, "phát hiện byte NUL trong đường dẫn"),
            Self::BackslashOrDrivePrefix => write!(f, "chặn dấu '\\' hoặc tiền tố ổ đĩa"),
            Self::TraversalSegment => write!(f, "chặn thành phần '..' hoặc đường dẫn tuyệt đối"),
            Self::MalformedPercentEncoding => write!(f, "mã hóa phần trăm %XX không hợp lệ"),
            Self::DoubleEncodingDetected => write!(f, "phát hiện mã hóa phần trăm kép (%25..)"),
            Self::NotFound => write!(f, "tệp không tồn tại trong kho lưu trữ"),
            Self::SymlinkLoopDetected => write!(f, "vòng lặp liên kết tượng trưng vượt giới hạn"),
            Self::EscapedRootAfterCanonicalize => {
                write!(
                    f,
                    "đường dẫn thoát khỏi thư mục gốc sau khi giải quyết symlink"
                )
            }
        }
    }
}

impl Error for PathError {}

/// ✅ Giải mã phần trăm URL **đúng một lượt** và chặn mã hóa kép (như `%252e%252e%252f`
/// hay lỗ hổng CVE-2021-41773 / CVE-2021-42013 khi chuẩn hóa sau kiểm tra).
pub fn decode_percent_strict(raw: &str) -> Result<String, PathError> {
    if raw.is_empty() {
        return Err(PathError::EmptyPath);
    }
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(PathError::MalformedPercentEncoding);
            }
            let hi = hex_nibble(bytes[i + 1]).ok_or(PathError::MalformedPercentEncoding)?;
            let lo = hex_nibble(bytes[i + 2]).ok_or(PathError::MalformedPercentEncoding)?;
            let decoded = (hi << 4) | lo;
            if decoded == b'%' {
                return Err(PathError::DoubleEncodingDetected);
            }
            out.push(decoded);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let s = String::from_utf8(out).map_err(|_| PathError::MalformedPercentEncoding)?;
    if s.contains('\0') {
        return Err(PathError::NullByte);
    }
    if s.contains('\\') || has_windows_drive_prefix(&s) {
        return Err(PathError::BackslashOrDrivePrefix);
    }
    Ok(s)
}

/// Kiểm tra từ góc độ từ vựng (sau giải mã phần trăm): chỉ nhận đường dẫn tương đối sạch bên trong `root`.
pub fn safe_decoded_path(root: &str, raw_url_segment: &str) -> Result<PathBuf, PathError> {
    let decoded = decode_percent_strict(raw_url_segment)?;
    let mut result = PathBuf::from(root);
    let mut has_normal = false;
    for comp in Path::new(&decoded).components() {
        match comp {
            Component::Normal(p) => {
                has_normal = true;
                result.push(p);
            }
            Component::CurDir => {}
            _ => return Err(PathError::TraversalSegment),
        }
    }
    if !has_normal {
        return Err(PathError::EmptyPath);
    }
    Ok(result)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VfsNode {
    Dir,
    File(Vec<u8>),
    Symlink(String),
}

/// Hệ thống tệp ảo tất định mô phỏng cả thư mục anh em (`/srv/uploads_secret`) và symlink
/// thoát khỏi thư mục gốc (`/srv/uploads/evil -> /etc/passwd`).
#[derive(Debug, Default, Clone)]
pub struct VirtualVfs {
    nodes: BTreeMap<String, VfsNode>,
}

impl VirtualVfs {
    pub fn new() -> Self {
        let mut nodes = BTreeMap::new();
        nodes.insert("/".to_string(), VfsNode::Dir);
        Self { nodes }
    }

    pub fn add_dir(&mut self, abs_path: &str) {
        self.nodes
            .insert(normalize_posix_lexical(abs_path), VfsNode::Dir);
    }

    pub fn add_file(&mut self, abs_path: &str, data: &[u8]) {
        self.nodes.insert(
            normalize_posix_lexical(abs_path),
            VfsNode::File(data.to_vec()),
        );
    }

    pub fn add_symlink(&mut self, abs_path: &str, target: &str) {
        self.nodes.insert(
            normalize_posix_lexical(abs_path),
            VfsNode::Symlink(target.to_string()),
        );
    }

    /// Giải quyết symlink từng chặng (tối đa 16 bước) tương tự `realpath` / `fs::canonicalize`.
    pub fn canonicalize(&self, abs_path: &str) -> Result<String, PathError> {
        let mut current = normalize_posix_lexical(abs_path);
        for _hop in 0..16 {
            let parts: Vec<&str> = current.split('/').filter(|s| !s.is_empty()).collect();
            let mut built = String::new();
            let mut redirected = None;

            for (idx, seg) in parts.iter().enumerate() {
                built.push('/');
                built.push_str(seg);
                if let Some(VfsNode::Symlink(target)) = self.nodes.get(&built) {
                    let rest = parts[idx + 1..].join("/");
                    let next = if target.starts_with('/') {
                        if rest.is_empty() {
                            target.clone()
                        } else {
                            format!("{target}/{rest}")
                        }
                    } else {
                        let parent = built.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
                        let joined = if parent.is_empty() {
                            format!("/{target}")
                        } else {
                            format!("{parent}/{target}")
                        };
                        if rest.is_empty() {
                            joined
                        } else {
                            format!("{joined}/{rest}")
                        }
                    };
                    redirected = Some(normalize_posix_lexical(&next));
                    break;
                }
            }

            if let Some(next_path) = redirected {
                current = next_path;
            } else if self.nodes.contains_key(&current) {
                return Ok(current);
            } else {
                return Err(PathError::NotFound);
            }
        }
        Err(PathError::SymlinkLoopDetected)
    }

    /// ✅ Đọc tệp an toàn: giải mã URL -> kiểm tra `components()` -> `canonicalize` ->
    /// kiểm tra biên theo **thành phần/dấu `/`** (tránh lọt `/srv/uploads_secret` khi root là `/srv/uploads`).
    pub fn read_contained(&self, root: &str, raw_url_segment: &str) -> Result<&[u8], PathError> {
        let joined = safe_decoded_path(root, raw_url_segment)?;
        let joined_str = joined.to_string_lossy().replace('\\', "/");
        let canonical_root = self.canonicalize(root)?;
        let canonical_target = self.canonicalize(&joined_str)?;

        let prefix = if canonical_root == "/" {
            "/".to_string()
        } else {
            format!("{canonical_root}/")
        };
        if !canonical_target.starts_with(&prefix) {
            return Err(PathError::EscapedRootAfterCanonicalize);
        }

        match self.nodes.get(&canonical_target) {
            Some(VfsNode::File(bytes)) => Ok(bytes.as_slice()),
            _ => Err(PathError::NotFound),
        }
    }
}

fn normalize_posix_lexical(path: &str) -> String {
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }
    if stack.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", stack.join("/"))
    }
}

// ============================================================================
// 7. CỔNG KIỂM TOÁN WEB TỔNG HỢP (OWASP TOP 10 AUDIT PIPELINE)
// ============================================================================

pub struct WebSecurityGateway {
    pub db: MockUserDb,
    pub invoices: Vec<TenantInvoice>,
    pub ssrf_guard: SsrfGuard,
    pub dns: MockDnsResolver,
    pub vfs: VirtualVfs,
    pub token_secret: Vec<u8>,
    pub csrf_key: Vec<u8>,
    pub allowed_sort_cols: Vec<&'static str>,
    pub findings: Vec<SecurityFinding>,
}

impl WebSecurityGateway {
    pub fn demo_environment() -> Self {
        let mut vfs = VirtualVfs::new();
        vfs.add_dir("/srv");
        vfs.add_dir("/srv/uploads");
        vfs.add_dir("/srv/uploads_secret");
        vfs.add_dir("/etc");
        vfs.add_file("/srv/uploads/avatar.png", b"PNG_DATA_OK");
        vfs.add_file("/srv/uploads_secret/keys.txt", b"TOP_SECRET_KEYS");
        vfs.add_file("/etc/passwd", b"root:x:0:0:root:/root:/bin/sh");
        vfs.add_symlink("/srv/uploads/evil_link", "/etc/passwd");
        vfs.add_symlink("/srv/uploads/sibling_link", "../uploads_secret/keys.txt");

        let dns = MockDnsResolver::default()
            .with_record("api.partner.vn", vec!["203.113.10.20".parse().unwrap()])
            .with_record("cdn.company.vn", vec!["198.51.100.44".parse().unwrap()])
            .with_record(
                "rebind.partner.vn",
                vec!["169.254.169.254".parse().unwrap()],
            );

        Self {
            db: MockUserDb::sample(),
            invoices: vec![
                TenantInvoice {
                    id: 100,
                    tenant_id: 10,
                    owner_id: 1,
                    amount_cents: 50_000,
                    status: "paid",
                },
                TenantInvoice {
                    id: 101,
                    tenant_id: 10,
                    owner_id: 2,
                    amount_cents: 99_900,
                    status: "pending",
                },
                TenantInvoice {
                    id: 102,
                    tenant_id: 20,
                    owner_id: 1,
                    amount_cents: 75_000,
                    status: "paid",
                },
            ],
            ssrf_guard: SsrfGuard::new(
                &["api.partner.vn", "cdn.company.vn", "rebind.partner.vn"],
                &[80, 443],
                2,
            ),
            dns,
            vfs,
            token_secret: b"ch57-super-secret-hmac-key-2026!".to_vec(),
            csrf_key: b"ch57-csrf-binding-secret-2026!".to_vec(),
            allowed_sort_cols: vec!["id", "username", "active"],
            findings: Vec::new(),
        }
    }

    pub fn query_user_safe(
        &mut self,
        username: &str,
        sort_col: &str,
    ) -> Result<Vec<UserRow>, SqlError> {
        let order = safe_order_by(sort_col, SortDirection::Asc, &self.allowed_sort_cols);
        if let Err(e) = &order {
            self.findings.push(SecurityFinding {
                category: OwaspCategory::A03Injection,
                cwe: "CWE-89",
                blocked: true,
                detail: format!("Chặn tiêm ORDER BY: {e}"),
            });
            return Err(order.unwrap_err());
        }
        let stmt = PreparedStatement::prepare("SELECT * FROM users WHERE username = ?")?;
        let bound = stmt.bind(vec![SqlValue::Text(username.to_string())])?;
        let rows = self.db.execute_prepared(&bound)?;
        if username.contains('\'') || username.contains("--") {
            self.findings.push(SecurityFinding {
                category: OwaspCategory::A03Injection,
                cwe: "CWE-89",
                blocked: true,
                detail: format!(
                    "Tham số hóa vô hiệu hóa payload SQLi: {username:?} ({})",
                    order.unwrap()
                ),
            });
        }
        Ok(rows)
    }

    pub fn audit_ssrf_request(
        &mut self,
        url: &str,
        redirect_hops: &[&str],
    ) -> Result<ValidatedEndpoint, UrlError> {
        let res = self
            .ssrf_guard
            .validate_redirect_chain(url, redirect_hops, &self.dns);
        if let Err(e) = &res {
            self.findings.push(SecurityFinding {
                category: OwaspCategory::A10ServerSideRequestForgery,
                cwe: "CWE-918",
                blocked: true,
                detail: format!("Chặn SSRF '{url}': {e}"),
            });
        }
        res
    }

    pub fn audit_file_download(&mut self, root: &str, req: &str) -> Result<Vec<u8>, PathError> {
        match self.vfs.read_contained(root, req) {
            Ok(bytes) => Ok(bytes.to_vec()),
            Err(e) => {
                self.findings.push(SecurityFinding {
                    category: OwaspCategory::A01BrokenAccessControl,
                    cwe: "CWE-22",
                    blocked: true,
                    detail: format!("Chặn Path Traversal '{req}': {e}"),
                });
                Err(e)
            }
        }
    }

    pub fn unique_owasp_categories(&self) -> HashSet<OwaspCategory> {
        self.findings.iter().map(|f| f.category).collect()
    }
}

// ============================================================================
// MAIN — TRÌNH DIỄN TẤT ĐỊNH NGOẠI TUYẾN TOÀN BỘ 7 TẦNG PHÒNG THỦ WEB
// ============================================================================

fn main() {
    println!("═══════════════════════════════════════════════════════════════");
    println!("   OSWE — BẢO MẬT ỨNG DỤNG WEB: PHÒNG THỦ CHIỀU SÂU BẰNG RUST  ");
    println!("═══════════════════════════════════════════════════════════════");

    let mut gw = WebSecurityGateway::demo_environment();

    // 1. SQL Injection: AST bị bẻ cong vs Prepared Statement tách AST & Tham số
    let sqli_payload = "admin' OR '1'='1";
    let vuln_sql = build_vulnerable_sql(sqli_payload);
    let vuln_rows = gw.db.execute_raw_vulnerable(&vuln_sql).unwrap();
    let safe_sql = build_safe_sql(sqli_payload);
    let safe_rows = gw.query_user_safe(sqli_payload, "username").unwrap();
    let legit_rows = gw.query_user_safe("an", "id").unwrap();
    println!(
        "\n1. SQL INJECTION (Parameterized={} | ORDER BY Allowlist)",
        is_parameterized(&safe_sql)
    );
    println!(
        "   ❌ Ghép chuỗi  : {} -> lộ {} bản ghi!",
        vuln_sql,
        vuln_rows.len()
    );
    println!(
        "   ✅ Tham số hóa : {} | SQLi trả về {} bản ghi; user hợp lệ 'an' -> {} bản ghi",
        safe_sql.template,
        safe_rows.len(),
        legit_rows.len()
    );

    // 2. XSS theo ngữ cảnh + SafeHtml + CSP
    let xss = "<script>steal(document.cookie)</script>";
    let comment_vuln = render_comment_vulnerable(xss);
    let comment_safe = render_comment_safe(xss);
    let bad_href = SafeHtml::link_anchor("java\tscript:alert(1)", "Bấm");
    let json_tag =
        SafeHtml::json_script_tag("state", "{\"bio\":\"</script><script>x()</script>\"}");
    let csp = strict_csp_header("n0nc3_A1B2");
    println!("\n2. XSS THEO NGỮ CẢNH & CSP");
    println!("   ❌ Bản lỗi     : {}", comment_vuln);
    println!("   ✅ Bản sửa     : {}", comment_safe);
    println!("   ✅ Href chặn   : {:?}", bad_href);
    println!("   ✅ JSON script : {}", json_tag);
    println!("   ✅ CSP Header  : {}", csp);

    // 3. IDOR / BOLA, Tenant Isolation, BFLA & Anti-Mass-Assignment
    let legacy_store = vec![
        Invoice {
            id: 100,
            owner: 1,
            amount: 500,
        },
        Invoice {
            id: 101,
            owner: 2,
            amount: 999,
        },
    ];
    let vuln_inv = view_invoice_vulnerable(&legacy_store, 101).map(|i| i.amount);
    let safe_inv = view_invoice_safe(&legacy_store, 101, 1);
    let caller = SessionPrincipal {
        user_id: 1,
        tenant_id: 10,
        role: WebRole::Customer,
    };
    let cap = authorize_invoice_access(&gw.invoices, 100, &caller, true).unwrap();
    let cross_tenant = authorize_invoice_access(&gw.invoices, 102, &caller, true);
    let bfla = require_min_role(&caller, WebRole::Admin);
    let mut patch_fields = BTreeMap::new();
    patch_fields.insert("display_name".into(), "An Nguyen".into());
    patch_fields.insert("role".into(), "admin".into());
    let mass_assign = parse_safe_profile_patch(&ProfilePatchDto {
        fields: patch_fields,
    });
    println!("\n3. IDOR (BOLA), TENANT ISOLATION, BFLA & MASS ASSIGNMENT");
    println!(
        "   ❌ IDOR cũ     : {:?} | ✅ view_invoice_safe: {:?}",
        vuln_inv, safe_inv
    );
    println!("   ✅ Biên lai    : {}", render_invoice_receipt(cap));
    println!(
        "   ✅ Cross-tenant: {:?} | BFLA Admin: {:?}",
        cross_tenant, bfla
    );
    println!("   ✅ Mass-Assign : {:?}", mass_assign);

    // 4. SSRF, DNS Rebinding Pinning & Redirect Guard
    let legacy_ok = is_safe_url("https://api.partner.vn/v1", &["api.partner.vn"]);
    let rebind_res = gw.audit_ssrf_request("https://rebind.partner.vn/hook", &[]);
    let redirect_res = gw.audit_ssrf_request(
        "https://api.partner.vn/go",
        &["http://169.254.169.254/latest/meta-data/"],
    );
    let pinned = gw
        .audit_ssrf_request("https://api.partner.vn/ok", &[])
        .unwrap();
    println!("\n4. SSRF, DNS REBINDING & REDIRECT HOP CHECK");
    println!("   ✅ is_safe_url : {:?}", legacy_ok);
    println!("   ✅ Rebind DNS  : {:?}", rebind_res);
    println!("   ✅ Redirect302 : {:?}", redirect_res);
    println!(
        "   ✅ Pinned IP   : {}:{} -> {}",
        pinned.host, pinned.port, pinned.pinned_ip
    );

    // 5. Xác thực, Constant-Time, Token ký số (chống alg:none), CSRF & Cookie
    let pwd_digest = PasswordDigest::create("Rust@2026!Secure", *b"0123456789abcdef", 8).unwrap();
    let claims = TokenClaims {
        sub: 1,
        tenant_id: 10,
        role: WebRole::Customer,
        exp: 2_000,
    };
    let signed_tok = sign_session_token(&claims, &gw.token_secret);
    let verified = verify_session_token(&signed_tok, &gw.token_secret, 1_500).unwrap();
    let csrf = OneTimeCsrfToken::issue(&gw.csrf_key, "sess-1", "n99");
    let csrf_submitted = csrf.token_str().to_string();
    let csrf_ok = csrf.consume_and_verify(&gw.csrf_key, "sess-1", &csrf_submitted);
    let cookie = HardenedCookieSpec::host_session_cookie("__Host-sid").unwrap();
    println!("\n5. XÁC THỰC, KÝ TOKEN, CSRF & COOKIE");
    println!(
        "   ✅ Constant-eq : {} | Pwd ok: {}",
        constant_time_eq(b"secret123", b"secret123"),
        pwd_digest.verify("Rust@2026!Secure")
    );
    println!(
        "   ✅ Token valid : sub={}, role={:?}",
        verified.sub, verified.role
    );
    println!(
        "   ✅ CSRF 1-lần  : {:?} | Cookie: {}",
        csrf_ok,
        cookie.to_set_cookie_header("<redacted>")
    );

    // 6. Path Traversal, Double-Encoding & VirtualVfs Symlink Containment
    let lex_ok = safe_path("/var/www/uploads", "avatar.png");
    let lex_bad = safe_path("/var/www/uploads", "../../etc/passwd");
    let dbl_enc = gw.audit_file_download("/srv/uploads", "%252e%252e%252fetc/passwd");
    let sym_esc = gw.audit_file_download("/srv/uploads", "evil_link");
    let sib_esc = gw.audit_file_download("/srv/uploads", "sibling_link");
    let file_ok = gw
        .audit_file_download("/srv/uploads", "avatar.png")
        .unwrap();
    println!("\n6. PATH TRAVERSAL & SYMLINK ESCAPE");
    println!(
        "   ✅ safe_path   : {:?} | blocked={}",
        lex_ok,
        lex_bad.is_err()
    );
    println!("   ✅ Double-enc  : {:?}", dbl_enc);
    println!("   ✅ Symlink esc : {:?} | Sibling: {:?}", sym_esc, sib_esc);
    println!("   ✅ File đọc đc : {} bytes", file_ok.len());

    // 7. Tổng hợp OWASP Findings
    let _ = gw.query_user_safe("an", "1; DROP TABLE users");
    println!(
        "\n7. BÁO CÁO AUDIT: {} sự cố bị chặn trên {} nhóm OWASP.",
        gw.findings.len(),
        gw.unique_owasp_categories().len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t01_parameterized_sql_resists_injection() {
        let payload = "admin' OR '1'='1; DROP TABLE users;--";
        let safe = build_safe_sql(payload);
        assert_eq!(safe.param, vec![payload.to_string()]);
        assert_eq!(safe.template.matches('?').count(), 1);
        assert!(!safe.template.contains("OR"));
        assert!(is_parameterized(&safe));
    }

    #[test]
    fn t02_sql_ast_concat_dumps_all_rows_while_prepared_blocks_tautology() {
        let db = MockUserDb::sample();
        let vuln_sql = build_vulnerable_sql("admin' OR '1'='1");
        let leaked = db.execute_raw_vulnerable(&vuln_sql).unwrap();
        assert_eq!(leaked.len(), 3); // Lộ sạch cả admin, an, binh_locked!

        let stmt = PreparedStatement::prepare("SELECT * FROM users WHERE username = ?").unwrap();
        let bound = stmt
            .bind(vec![SqlValue::Text("admin' OR '1'='1".to_string())])
            .unwrap();
        let safe = db.execute_prepared(&bound).unwrap();
        assert!(safe.is_empty());

        let legit = stmt.bind(vec![SqlValue::Text("an".to_string())]).unwrap();
        assert_eq!(db.execute_prepared(&legit).unwrap().len(), 1);
    }

    #[test]
    fn t03_sql_comment_truncation_bypass_vs_prepared_and_order_by_allowlist() {
        let db = MockUserDb::sample();
        // Kẻ tấn công dùng `--` cắt bỏ `AND active = 1` để đăng nhập bằng tài khoản bị khóa `binh_locked`!
        let vuln = build_vulnerable_active_user_sql("binh_locked' -- ");
        let bypassed = db.execute_raw_vulnerable(&vuln).unwrap();
        assert_eq!(bypassed.len(), 1);
        assert!(!bypassed[0].active);

        let stmt =
            PreparedStatement::prepare("SELECT * FROM users WHERE username = ? AND active = ?")
                .unwrap();
        let bound = stmt
            .bind(vec![
                SqlValue::Text("binh_locked' -- ".to_string()),
                SqlValue::Int(1),
            ])
            .unwrap();
        assert!(db.execute_prepared(&bound).unwrap().is_empty());

        assert_eq!(
            safe_order_by("username", SortDirection::Desc, &["id", "username"]),
            Ok("ORDER BY username DESC".to_string())
        );
        assert!(safe_order_by("id; DROP TABLE users", SortDirection::Asc, &["id"]).is_err());
    }

    #[test]
    fn t04_prepared_statement_rejects_multi_statements_and_param_mismatch() {
        let multi = PreparedStatement::prepare("SELECT * FROM users; SELECT * FROM users");
        assert_eq!(multi, Err(SqlError::MultipleStatementsRejected));

        let stmt = PreparedStatement::prepare("SELECT * FROM users WHERE username = ?").unwrap();
        assert_eq!(
            stmt.bind(vec![]),
            Err(SqlError::PlaceholderMismatch {
                expected: 1,
                provided: 0
            })
        );
        assert_eq!(stmt.placeholder_count(), 1);
    }

    #[test]
    fn t05_xss_escaping_single_pass_prevents_double_escape_and_script_breakout() {
        let out = escape_html("<script>alert('x')</script>");
        assert!(!out.contains('<'));
        assert!(!out.contains('>'));
        assert!(out.contains("&lt;script&gt;"));
        assert!(!render_comment_safe("<img onerror=hack()>").contains("<img"));
        // Kiểm tra bất biến không thoát chồng lên thực thể đã có hoặc do chính nó sinh ra:
        assert_eq!(escape_html("A & B < C"), "A &amp; B &lt; C");
        assert!(!escape_html("<").contains("&amp;lt;"));
    }

    #[test]
    fn t06_xss_context_href_scheme_and_json_script_tag() {
        assert!(SafeHtml::link_anchor("https://learn.rs/docs?a=1&b=2", "Docs").is_ok());
        assert!(SafeHtml::link_anchor("/profile/settings", "Hồ sơ").is_ok());
        // Chặn javascript:, data:, vbscript:, protocol-relative // và ký tự điều khiển \t,\n
        assert!(matches!(
            SafeHtml::link_anchor("javascript:alert(1)", "x"),
            Err(XssError::DangerousScheme(_))
        ));
        assert!(matches!(
            SafeHtml::link_anchor("java\tscript:alert(1)", "x"),
            Err(XssError::ControlCharacterInUrl)
        ));
        assert!(matches!(
            SafeHtml::link_anchor("data:text/html,<script>alert(1)</script>", "x"),
            Err(XssError::DangerousScheme(_))
        ));
        assert!(matches!(
            SafeHtml::link_anchor("//evil.com/phish", "x"),
            Err(XssError::DangerousScheme(_))
        ));

        let tag = SafeHtml::json_script_tag("init", "{\"msg\":\"</script><script>evil()\"}");
        assert!(!tag.as_str().contains("</script><script>"));
        assert!(tag.as_str().contains("\\u003c/script\\u003e"));
    }

    #[test]
    fn t07_csp_sanitizes_nonce_and_locks_directives() {
        let csp = strict_csp_header("abc-123'; script-src 'unsafe-inline");
        assert!(!csp.contains("unsafe-inline"));
        assert!(csp.contains("object-src 'none'"));
        assert!(csp.contains("frame-ancestors 'none'"));
    }

    #[test]
    fn t08_idor_blocks_cross_user_access() {
        let store = vec![
            Invoice {
                id: 100,
                owner: 1,
                amount: 500,
            },
            Invoice {
                id: 101,
                owner: 2,
                amount: 999,
            },
        ];
        assert!(view_invoice_safe(&store, 100, 1).is_ok());
        assert_eq!(
            view_invoice_safe(&store, 101, 1),
            Err(AccessError::Forbidden)
        );
        assert_eq!(
            view_invoice_safe(&store, 999, 1),
            Err(AccessError::NotFound)
        );
    }

    #[test]
    fn t09_tenant_isolation_anti_enumeration_and_capability_wrapper() {
        let gw = WebSecurityGateway::demo_environment();
        let alice = SessionPrincipal {
            user_id: 1,
            tenant_id: 10,
            role: WebRole::Customer,
        };
        let cap = authorize_invoice_access(&gw.invoices, 100, &alice, false).unwrap();
        assert!(render_invoice_receipt(cap).contains("50000 cents"));

        // Cùng user_id=1 nhưng khác tenant_id (20 != 10) -> bị chặn!
        assert_eq!(
            authorize_invoice_access(&gw.invoices, 102, &alice, false).unwrap_err(),
            AuthzError::CrossTenantDenied
        );
        // Với anti_enumeration=true, lỗi 403 được ẩn thành 404 NotFoundOrHidden
        assert_eq!(
            authorize_invoice_access(&gw.invoices, 102, &alice, true).unwrap_err(),
            AuthzError::NotFoundOrHidden
        );
        assert_eq!(
            authorize_invoice_access(&gw.invoices, 101, &alice, false).unwrap_err(),
            AuthzError::ForbiddenBola
        );
        // Support trong cùng tenant được phép hỗ trợ xem hóa đơn của khách
        let support = SessionPrincipal {
            user_id: 99,
            tenant_id: 10,
            role: WebRole::Support,
        };
        assert!(authorize_invoice_access(&gw.invoices, 101, &support, true).is_ok());
    }

    #[test]
    fn t10_bfla_and_mass_assignment_protection() {
        let customer = SessionPrincipal {
            user_id: 1,
            tenant_id: 10,
            role: WebRole::Customer,
        };
        assert_eq!(
            require_min_role(&customer, WebRole::Admin),
            Err(AuthzError::InsufficientRole {
                required: WebRole::Admin,
                actual: WebRole::Customer
            })
        );

        let mut fields = BTreeMap::new();
        fields.insert("display_name".into(), "Minh".into());
        fields.insert("is_admin".into(), "true".into());
        assert_eq!(
            parse_safe_profile_patch(&ProfilePatchDto { fields }),
            Err(AuthzError::MassAssignmentRejected("is_admin".into()))
        );

        let mut clean = BTreeMap::new();
        clean.insert("display_name".into(), "  Minh Le  ".into());
        assert_eq!(
            parse_safe_profile_patch(&ProfilePatchDto { fields: clean })
                .unwrap()
                .display_name,
            "Minh Le"
        );
    }

    #[test]
    fn t11_ssrf_blocks_cloud_metadata_and_private_ranges() {
        let allowed = ["api.good.vn"];
        assert!(is_safe_url("https://api.good.vn/x", &allowed).is_ok());
        assert_eq!(
            is_safe_url("http://169.254.169.254/", &allowed),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            is_safe_url("http://127.0.0.1:8080/admin", &allowed),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            is_safe_url("http://10.0.0.5/", &allowed),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            is_safe_url("http://172.16.0.1/", &allowed),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            is_safe_url("http://100.64.0.1/", &allowed), // CGNAT RFC 6598
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(is_safe_url("http://172.15.0.1/", &["172.15.0.1"]), Ok(()));
        assert_eq!(
            is_safe_url("https://evil.com/", &allowed),
            Err(UrlError::HostNotAllowed)
        );
        assert_eq!(
            is_safe_url("file:///etc/passwd", &allowed),
            Err(UrlError::NotHttp)
        );
    }

    #[test]
    fn t12_ssrf_parser_tricks_ipv6_nat64_and_obfuscated_ips() {
        let allowed = ["api.good.vn"];
        assert_eq!(
            is_safe_url("https://api.good.vn:443@evil.com/", &allowed),
            Err(UrlError::HasCredentials)
        );
        assert_eq!(
            is_safe_url("https://evil.com\\@api.good.vn/", &allowed),
            Err(UrlError::ControlCharsOrBackslash)
        );
        assert_eq!(
            is_safe_url("http://[::1]:8080/", &allowed),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            is_safe_url("http://[::ffff:169.254.169.254]/", &allowed),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            is_safe_url("http://[64:ff9b::169.254.169.254]/", &allowed),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            is_safe_url("http://2852039166/", &allowed),
            Err(UrlError::HostNotAllowed)
        );
        assert!(is_safe_url("HTTPS://API.GOOD.VN/x", &allowed).is_ok());
        assert!(is_safe_url("https://api.good.vn./x", &allowed).is_ok());
    }

    #[test]
    fn t13_ssrf_guard_pins_dns_blocks_rebinding_ports_and_redirects() {
        let dns = MockDnsResolver::default()
            .with_record("api.good.vn", vec!["93.184.216.34".parse().unwrap()])
            .with_record(
                "dual.good.vn",
                vec![
                    "93.184.216.34".parse().unwrap(),
                    "169.254.169.254".parse().unwrap(),
                ],
            )
            .with_record("rebind.good.vn", vec!["127.0.0.1".parse().unwrap()]);
        let guard = SsrfGuard::new(
            &[
                "api.good.vn",
                "dual.good.vn",
                "rebind.good.vn",
                "0177.0.0.1",
            ],
            &[80, 443],
            2,
        );

        let ep = guard
            .validate_and_pin("https://api.good.vn/webhook", &dns)
            .unwrap();
        assert_eq!(ep.pinned_ip, "93.184.216.34".parse::<IpAddr>().unwrap());

        assert_eq!(
            guard.validate_and_pin("https://rebind.good.vn/x", &dns),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            guard.validate_and_pin("https://dual.good.vn/x", &dns),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            guard.validate_and_pin("https://api.good.vn:6379/", &dns),
            Err(UrlError::PortNotAllowed(6379))
        );
        assert_eq!(
            guard.validate_and_pin("http://0177.0.0.1/", &dns),
            Err(UrlError::ObfuscatedIpRejected)
        );
        assert_eq!(
            guard.validate_redirect_chain(
                "https://api.good.vn/go",
                &["http://169.254.169.254/latest/meta-data/"],
                &dns
            ),
            Err(UrlError::PointsToPrivateNetwork)
        );
        assert_eq!(
            guard.validate_redirect_chain(
                "https://api.good.vn/1",
                &[
                    "https://api.good.vn/2",
                    "https://api.good.vn/3",
                    "https://api.good.vn/4"
                ],
                &dns
            ),
            Err(UrlError::TooManyRedirects)
        );
    }

    #[test]
    fn t14_sha256_and_hmac_match_standard_vectors() {
        assert_eq!(
            hex_encode(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // RFC 4231 Test Case 1
        assert_eq!(
            hex_encode(&hmac_sha256(&[0x0bu8; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn t15_constant_time_and_password_digest() {
        assert!(constant_time_eq(b"token-abc", b"token-abc"));
        assert!(!constant_time_eq(b"token-abc", b"token-xyz"));
        assert!(!constant_time_eq(b"ngan", b"dai-hon-nhieu"));
        assert!(constant_time_eq_fixed(&[7u8; 32], &[7u8; 32]));
        assert!(!constant_time_eq_fixed(&[7u8; 32], &[8u8; 32]));

        assert!(check_strength("abc").is_err());
        assert!(check_strength("khongcosohoa!X").is_err());
        assert!(check_strength("Rust@2026!Secure").is_ok());

        let pd = PasswordDigest::create("Rust@2026!Secure", *b"saltsaltsaltsalt", 4).unwrap();
        assert!(pd.verify("Rust@2026!Secure"));
        assert!(!pd.verify("Rust@2026!Wrong!"));
        assert!(format!("{pd:?}").contains("[REDACTED]"));
        assert!(PasswordDigest::create(&"Aa1!".repeat(40), *b"saltsaltsaltsalt", 2).is_err());
    }

    #[test]
    fn t16_session_token_blocks_alg_none_tampering_and_expiry() {
        let secret = b"signing-key-32-bytes-minimum-123";
        let claims = TokenClaims {
            sub: 42,
            tenant_id: 7,
            role: WebRole::Customer,
            exp: 5_000,
        };
        let tok = sign_session_token(&claims, secret);
        assert_eq!(
            verify_session_token(&tok, secret, 4_999),
            Ok(claims.clone())
        );

        // Chặn hết hạn
        assert_eq!(
            verify_session_token(&tok, secret, 5_000),
            Err(TokenError::Expired {
                exp: 5_000,
                now: 5_000
            })
        );

        // Chặn alg=none (kẻ tấn công xóa thuật toán và chữ ký)
        let forged_none = format!(
            "alg=none.sub=42;tenant=7;role=admin;exp=9999.{}",
            "00".repeat(32)
        );
        assert_eq!(
            verify_session_token(&forged_none, secret, 100),
            Err(TokenError::RejectedAlgorithm("none".into()))
        );

        // Chặn leo thang role=admin trong payload dù giữ nguyên chữ ký cũ
        let tampered = tok.replacen("role=customer", "role=admin", 1);
        assert_eq!(
            verify_session_token(&tampered, secret, 100),
            Err(TokenError::InvalidSignature)
        );
    }

    #[test]
    fn t17_csrf_token_and_hardened_cookie_spec() {
        let key = b"csrf-key";
        let csrf = OneTimeCsrfToken::issue(key, "sid-100", "nonce-7");
        let submitted = csrf.token_str().to_string();
        assert!(format!("{csrf:?}").contains("[REDACTED]"));
        // Khác session_id -> bị từ chối!
        let csrf_clone = OneTimeCsrfToken::issue(key, "sid-100", "nonce-7");
        assert_eq!(
            csrf_clone.consume_and_verify(key, "sid-200", &submitted),
            Err(TokenError::InvalidSignature)
        );
        assert!(csrf.consume_and_verify(key, "sid-100", &submitted).is_ok());

        assert!(HardenedCookieSpec::host_session_cookie("sid").is_err());
        let cookie = HardenedCookieSpec::host_session_cookie("__Host-auth").unwrap();
        let hdr = cookie.to_set_cookie_header("abc");
        assert!(
            hdr.contains("HttpOnly") && hdr.contains("Secure") && hdr.contains("SameSite=Strict")
        );
    }

    #[test]
    fn t18_path_traversal_lexical_and_percent_decoding() {
        assert!(safe_path("/uploads", "anh.png").is_ok());
        assert!(safe_path("/uploads", "../../etc/passwd").is_err());
        assert!(safe_path("/uploads", "/etc/passwd").is_err());
        assert!(safe_path("/uploads", "a/../../secret").is_err());
        assert!(safe_path("/uploads", "..\\..\\windows").is_err());
        assert!(safe_path("/uploads", "C:secret.txt").is_err());
        assert_eq!(
            safe_path("/uploads", "a/ban..sao.txt"),
            Ok(PathBuf::from("/uploads/a/ban..sao.txt"))
        );

        // Giải mã phần trăm một lượt phát hiện %2e%2e%2f và mã hóa kép %252e
        assert_eq!(
            safe_decoded_path("/srv/uploads", "%2e%2e%2fetc%2fpasswd"),
            Err(PathError::TraversalSegment)
        );
        assert_eq!(
            safe_decoded_path("/srv/uploads", "%252e%252e%252fetc/passwd"),
            Err(PathError::DoubleEncodingDetected)
        );
        assert_eq!(
            safe_decoded_path("/srv/uploads", "pic%00.png"),
            Err(PathError::NullByte)
        );
    }

    #[test]
    fn t19_virtual_vfs_blocks_symlink_escape_and_sibling_prefix() {
        let mut gw = WebSecurityGateway::demo_environment();
        assert_eq!(
            gw.audit_file_download("/srv/uploads", "avatar.png")
                .unwrap(),
            b"PNG_DATA_OK"
        );
        // `evil_link` đi qua safe_path từ vựng nhưng trỏ ra `/etc/passwd`!
        assert!(safe_path("/srv/uploads", "evil_link").is_ok());
        assert_eq!(
            gw.audit_file_download("/srv/uploads", "evil_link"),
            Err(PathError::EscapedRootAfterCanonicalize)
        );
        // Thư mục anh em `/srv/uploads_secret` bắt đầu bằng `/srv/uploads` nhưng không cùng gốc!
        assert_eq!(
            gw.audit_file_download("/srv/uploads", "sibling_link"),
            Err(PathError::EscapedRootAfterCanonicalize)
        );
        // Vòng lặp symlink vô hạn bị chặn
        gw.vfs.add_symlink("/srv/uploads/loop_a", "loop_b");
        gw.vfs.add_symlink("/srv/uploads/loop_b", "loop_a");
        assert_eq!(
            gw.audit_file_download("/srv/uploads", "loop_a"),
            Err(PathError::SymlinkLoopDetected)
        );
    }

    #[test]
    fn t20_gateway_end_to_end_audit_records_owasp_categories() {
        let mut gw = WebSecurityGateway::demo_environment();
        let _ = gw.query_user_safe("admin' OR '1'='1", "username");
        let _ = gw.query_user_safe("an", "bad_col");
        let _ = gw.audit_ssrf_request("http://169.254.169.254/latest/meta-data/", &[]);
        let _ = gw.audit_file_download("/srv/uploads", "evil_link");

        let cats = gw.unique_owasp_categories();
        assert!(cats.contains(&OwaspCategory::A03Injection));
        assert!(cats.contains(&OwaspCategory::A10ServerSideRequestForgery));
        assert!(cats.contains(&OwaspCategory::A01BrokenAccessControl));
        assert_eq!(OwaspCategory::A03Injection.code(), "A03:2021");
        assert_eq!(
            OwaspCategory::A10ServerSideRequestForgery.title(),
            "Server-Side Request Forgery (SSRF)"
        );
    }

    #[test]
    fn t21_token_claims_and_error_display_coverage() {
        let claims = TokenClaims {
            sub: 7,
            tenant_id: 9,
            role: WebRole::Support,
            exp: 1234,
        };
        assert_eq!(claims.sub, 7);
        assert_eq!(claims.tenant_id, 9);
        assert_eq!(claims.role, WebRole::Support);
        assert_eq!(claims.exp, 1234);

        assert!(
            SqlError::MultipleStatementsRejected
                .to_string()
                .contains(';')
        );
        assert!(
            XssError::ControlCharacterInUrl
                .to_string()
                .contains("điều khiển")
        );
        assert!(AuthzError::ForbiddenBola.to_string().contains("BOLA"));
        assert!(UrlError::HasCredentials.to_string().contains('@'));
        assert!(TokenError::InvalidSignature.to_string().contains("HMAC"));
        assert!(
            PathError::DoubleEncodingDetected
                .to_string()
                .contains("%25")
        );
    }

    #[test]
    fn t22_safe_html_attribute_and_paragraph_escape_quotes_and_angles() {
        let badge = SafeHtml::quoted_attr_badge("\" onmouseover=\"hack()", "<b>hi</b>");
        let s = badge.to_string();
        assert!(!s.contains("onmouseover=\"hack"));
        assert!(s.contains("&quot;"));
        assert!(s.contains("&lt;b&gt;hi&lt;/b&gt;"));
        assert_eq!(
            SafeHtml::paragraph("1 < 2 & 3 > 0").as_str(),
            "<p>1 &lt; 2 &amp; 3 &gt; 0</p>"
        );
    }

    #[test]
    fn t23_password_policy_boundary_and_strength_errors() {
        let errs = check_strength("short").unwrap_err();
        assert!(errs.contains(&PasswordError::TooShort));
        assert!(errs.contains(&PasswordError::MissingUppercase));
        assert!(errs.contains(&PasswordError::MissingDigit));
        assert!(errs.contains(&PasswordError::MissingSymbol));

        // Đúng 12 ký tự đạt đủ 4 nhóm -> hợp lệ
        let exact_12 = "Abcdef12!@#x";
        assert!(check_strength(exact_12).is_ok());
        let pd = PasswordDigest::create(exact_12, [9u8; 16], 0).unwrap();
        assert_eq!(pd.rounds, 1);
        assert!(pd.verify(exact_12));
        assert!(!pd.verify(&"A".repeat(200)));
    }

    #[test]
    fn t24_internal_addresses_and_owasp_metadata() {
        assert!(is_internal_address("db.internal"));
        assert!(is_internal_address("printer.local"));
        assert!(is_internal_address("sub.localhost"));
        assert!(is_internal_address("fc00::1"));
        assert!(is_internal_address("fe80::1"));
        assert!(is_internal_address("::"));
        assert!(is_internal_address("198.18.0.1"));
        assert!(is_internal_address("0.0.0.0"));
        assert!(!is_internal_address("2001:4860:4860::8888"));
        assert!(!is_internal_address("8.8.8.8"));

        let all = [
            OwaspCategory::A01BrokenAccessControl,
            OwaspCategory::A02CryptographicFailures,
            OwaspCategory::A03Injection,
            OwaspCategory::A04InsecureDesign,
            OwaspCategory::A05SecurityMisconfiguration,
            OwaspCategory::A07IdentificationAuthFailures,
            OwaspCategory::A10ServerSideRequestForgery,
        ];
        for cat in all {
            assert!(cat.code().ends_with(":2021"));
            assert!(!cat.title().is_empty());
        }
    }

    #[test]
    fn t25_sql_parser_rejects_unclosed_quotes_unknown_tables_and_columns() {
        let db = MockUserDb::sample();
        assert!(
            db.execute_raw_vulnerable("SELECT * FROM users WHERE username = 'unclosed")
                .is_err()
        );
        assert!(
            db.execute_raw_vulnerable("SELECT * FROM secrets WHERE id = 1")
                .is_err()
        );
        assert!(
            db.execute_raw_vulnerable("SELECT * FROM users WHERE unknown_col = 'x'")
                .is_err()
        );
        let stmt = PreparedStatement::prepare("SELECT * FROM users WHERE id = ?").unwrap();
        assert_eq!(stmt.template(), "SELECT * FROM users WHERE id = ?");
        let bound = stmt.bind(vec![SqlValue::Int(2)]).unwrap();
        assert_eq!(db.execute_prepared(&bound).unwrap()[0].username, "an");
    }
}
