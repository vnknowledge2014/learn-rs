#![forbid(unsafe_code)]

//! Chương 47: Dự Án Thực Chiến — Công Cụ CLI LogPulse Chuẩn Sản Xuất.
//!
//! Kiến trúc 4 tầng thuần thư viện chuẩn (`std`), minh họa tổng hợp Chủ đề 8
//! (Vibe Coding):
//! 1. Tầng ranh giới CLI (`cli`): Phân tích `OsString`, xử lý `--`, cờ ngắn/dài, mã thoát POSIX.
//! 2. Tầng đọc luồng có giới hạn & phân tích Zero-Copy (`io` + `LogEntry<'a>`):
//!    Tái sử dụng bộ đệm, chặn tấn công tràn bộ nhớ trên một dòng dài và phục hồi qua lỗi UTF-8.
//! 3. Động cơ phân tích giới hạn lực lượng (`LogAnalyzer`): Thống kê HTTP, lọc IP,
//!    giới hạn cardinality chống nổ RAM và kiểm định chính sách `--strict`.
//! 4. Tầng trình diễn tiêm phụ thuộc (`ReportPrinter` + `W: io::Write`): Bảng ASCII
//!    chống vỡ khung Unicode và tuần tự hóa JSON chuẩn RFC 8259 không dùng `serde`.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fmt::{self, Display, Write as FmtWrite};
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Cursor, Write};
use std::net::IpAddr;
use std::path::PathBuf;
use std::process::ExitCode;

// ----------------------------------------------------------------------------
// 0. HẰNG SỐ HỆ THỐNG & MÃ THOÁT POSIX
// ----------------------------------------------------------------------------

pub const APP_NAME: &str = "logpulse";
pub const APP_VERSION: &str = "2.0.0";
pub const MAX_LINE_BYTES: usize = 64 * 1024;
pub const DEFAULT_TOP_N: usize = 3;
pub const MAX_TOP_N: usize = 100;
pub const DEFAULT_MAX_TRACKED_IPS: usize = 100_000;
pub const DEFAULT_MAX_ERROR_PATHS: usize = 4_096;
pub const MAX_ERROR_SAMPLES: usize = 5;
const TABLE_VALUE_WIDTH: usize = 37;

pub const EXIT_OK_CODE: u8 = 0;
pub const EXIT_CLI_ERROR_CODE: u8 = 1;
pub const EXIT_IO_ERROR_CODE: u8 = 2;
pub const EXIT_POLICY_BREACH_CODE: u8 = 3;

// ----------------------------------------------------------------------------
// 1. MÔ HÌNH MIỀN (DOMAIN MODELING: PARSE, DON'T VALIDATE)
// ----------------------------------------------------------------------------

/// Phương thức HTTP hợp lệ theo RFC 9110.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
    Patch,
    Head,
    Options,
    Other,
}

impl HttpMethod {
    /// Phân tích phương thức HTTP không cấp phát chuỗi mới và từ chối ký tự rác.
    pub fn parse(raw: &str) -> Result<Self, ParseErrorKind> {
        if raw.is_empty() || raw.len() > 16 || !raw.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Err(ParseErrorKind::InvalidMethod);
        }
        if raw.eq_ignore_ascii_case("GET") {
            Ok(Self::Get)
        } else if raw.eq_ignore_ascii_case("POST") {
            Ok(Self::Post)
        } else if raw.eq_ignore_ascii_case("PUT") {
            Ok(Self::Put)
        } else if raw.eq_ignore_ascii_case("DELETE") {
            Ok(Self::Delete)
        } else if raw.eq_ignore_ascii_case("PATCH") {
            Ok(Self::Patch)
        } else if raw.eq_ignore_ascii_case("HEAD") {
            Ok(Self::Head)
        } else if raw.eq_ignore_ascii_case("OPTIONS") {
            Ok(Self::Options)
        } else {
            Ok(Self::Other)
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
            Self::Patch => "PATCH",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
            Self::Other => "OTHER",
        }
    }
}

impl Display for HttpMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Phân nhóm mã trạng thái HTTP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusClass {
    Informational,
    Success,
    Redirection,
    ClientError,
    ServerError,
}

/// Kiểu bọc (Newtype) bảo chứng mã trạng thái HTTP hợp lệ nằm trong dải `100..=599`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StatusCode(u16);

impl StatusCode {
    pub fn new(code: u16) -> Result<Self, ParseErrorKind> {
        if (100..=599).contains(&code) {
            Ok(Self(code))
        } else {
            Err(ParseErrorKind::InvalidStatusCode)
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ParseErrorKind> {
        let code = raw
            .parse::<u16>()
            .map_err(|_| ParseErrorKind::InvalidStatusCode)?;
        Self::new(code)
    }

    pub fn code(self) -> u16 {
        self.0
    }

    pub fn class(self) -> StatusClass {
        match self.0 {
            100..=199 => StatusClass::Informational,
            200..=299 => StatusClass::Success,
            300..=399 => StatusClass::Redirection,
            400..=499 => StatusClass::ClientError,
            _ => StatusClass::ServerError,
        }
    }

    pub fn is_error(self) -> bool {
        self.0 >= 400
    }
}

impl Display for StatusCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Phân loại chi tiết nguyên nhân dòng nhật ký không hợp lệ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParseErrorKind {
    MissingFields,
    UnexpectedTrailingTokens,
    InvalidIp,
    InvalidMethod,
    InvalidPath,
    InvalidStatusCode,
    InvalidByteCount,
    LineTooLong,
    InvalidUtf8,
}

impl ParseErrorKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::MissingFields => "missing_fields",
            Self::UnexpectedTrailingTokens => "unexpected_trailing_tokens",
            Self::InvalidIp => "invalid_ip",
            Self::InvalidMethod => "invalid_method",
            Self::InvalidPath => "invalid_path",
            Self::InvalidStatusCode => "invalid_status_code",
            Self::InvalidByteCount => "invalid_byte_count",
            Self::LineTooLong => "line_too_long",
            Self::InvalidUtf8 => "invalid_utf8",
        }
    }
}

impl Display for ParseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Một dòng nhật ký đã xác thực.
/// Các lát cắt `&'a str` (`raw_ip`, `path`) mượn trực tiếp từ bộ đệm dòng (Zero-Copy).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogEntry<'a> {
    pub client_ip: IpAddr,
    pub raw_ip: &'a str,
    pub method: HttpMethod,
    pub path: &'a str,
    pub status: StatusCode,
    pub response_bytes: u64,
}

impl<'a> LogEntry<'a> {
    /// Bóc tách một dòng văn bản chuẩn: `<IP> <METHOD> <PATH> <STATUS> <BYTES>`.
    pub fn parse_line(line: &'a str) -> Result<Self, ParseErrorKind> {
        let mut parts = line.split_whitespace();
        let raw_ip = parts.next().ok_or(ParseErrorKind::MissingFields)?;
        let raw_method = parts.next().ok_or(ParseErrorKind::MissingFields)?;
        let path = parts.next().ok_or(ParseErrorKind::MissingFields)?;
        let raw_status = parts.next().ok_or(ParseErrorKind::MissingFields)?;
        let raw_bytes = parts.next().ok_or(ParseErrorKind::MissingFields)?;

        if parts.next().is_some() {
            return Err(ParseErrorKind::UnexpectedTrailingTokens);
        }

        let client_ip = raw_ip
            .parse::<IpAddr>()
            .map_err(|_| ParseErrorKind::InvalidIp)?;
        let method = HttpMethod::parse(raw_method)?;
        if !(path.starts_with('/') || path == "*") || path.bytes().any(|b| b.is_ascii_control()) {
            return Err(ParseErrorKind::InvalidPath);
        }
        let status = StatusCode::parse(raw_status)?;
        let response_bytes = raw_bytes
            .parse::<u64>()
            .map_err(|_| ParseErrorKind::InvalidByteCount)?;

        Ok(Self {
            client_ip,
            raw_ip,
            method,
            path,
            status,
            response_bytes,
        })
    }
}

// ----------------------------------------------------------------------------
// 2. TẦNG GIAO DIỆN DÒNG LỆNH (CLI INTERFACE LAYER)
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputSource {
    Demo,
    Stdin,
    File(PathBuf),
}

impl InputSource {
    pub fn display_label(&self) -> String {
        match self {
            Self::Demo => "<du_lieu_mau>".to_string(),
            Self::Stdin => "<stdin>".to_string(),
            Self::File(path) => path.to_string_lossy().into_owned(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    #[default]
    Table,
    Json,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliConfig {
    pub source: InputSource,
    pub verbose: bool,
    pub error_only: bool,
    pub strict: bool,
    pub format: OutputFormat,
    pub ip_filter: Option<IpAddr>,
    pub top_n: usize,
}

impl CliConfig {
    pub fn demo_default() -> Self {
        Self {
            source: InputSource::Demo,
            verbose: true,
            error_only: false,
            strict: false,
            format: OutputFormat::Table,
            ip_filter: None,
            top_n: DEFAULT_TOP_N,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    ShowHelp,
    ShowVersion,
    Run(CliConfig),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    InvalidUtf8Flag(String),
    UnknownFlag(String),
    MissingFlagValue(&'static str),
    InvalidFlagValue {
        flag: &'static str,
        value: String,
        reason: &'static str,
    },
    UnexpectedPositional(String),
    MissingInputSource,
}

impl Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8Flag(raw) => {
                write!(f, "cờ dòng lệnh chứa byte không phải UTF-8 hợp lệ: {raw}")
            }
            Self::UnknownFlag(flag) => write!(f, "cờ dòng lệnh không xác định: {flag}"),
            Self::MissingFlagValue(flag) => write!(f, "cờ {flag} yêu cầu một giá trị đi kèm"),
            Self::InvalidFlagValue {
                flag,
                value,
                reason,
            } => {
                write!(f, "giá trị '{value}' không hợp lệ cho cờ {flag}: {reason}")
            }
            Self::UnexpectedPositional(arg) => {
                write!(f, "đối số vị trí dư thừa (chỉ nhận 1 nguồn đầu vào): {arg}")
            }
            Self::MissingInputSource => {
                write!(
                    f,
                    "thiếu đường dẫn tệp đầu vào (truyền '-' để đọc từ stdin hoặc chạy không đối số để xem demo)"
                )
            }
        }
    }
}

impl std::error::Error for CliError {}

pub fn usage_text() -> &'static str {
    "Sử dụng: logpulse [<file_path> | -] [TÙY CHỌN]\n\
     \n\
     Chạy không đối số để phân tích dữ liệu mẫu tích hợp sẵn.\n\
     \n\
     Tùy chọn:\n\
       -h, --help                Hiển thị hướng dẫn sử dụng và thoát (mã 0)\n\
       -V, --version             Hiển thị phiên bản chương trình và thoát (mã 0)\n\
       -v, --verbose             Hiển thị chi tiết phân loại lỗi cú pháp và IP bỏ qua\n\
       -e, --error-only          Chỉ thống kê phản hồi lỗi (4xx và 5xx)\n\
       -s, --strict              Trả về mã thoát 3 nếu có lỗi 5xx hoặc dòng dị dạng\n\
       -j, --json                Xuất báo cáo định dạng JSON (tương đương --format json)\n\
       -f, --format <table|json> Chọn định dạng đầu ra (mặc định: table)\n\
           --ip-filter <IP>      Chỉ giữ lại các yêu cầu từ địa chỉ IP chỉ định\n\
       -n, --top <N>             Số lượng IP/đường dẫn đứng đầu hiển thị (1..=100)\n\
           --                    Đánh dấu hết cờ; đối số sau được coi là tên tệp\n"
}

pub fn version_text() -> String {
    format!("{APP_NAME} {APP_VERSION}")
}

fn parse_format_value(raw: &str) -> Result<OutputFormat, CliError> {
    match raw {
        "table" => Ok(OutputFormat::Table),
        "json" => Ok(OutputFormat::Json),
        _ => Err(CliError::InvalidFlagValue {
            flag: "--format",
            value: raw.to_string(),
            reason: "chỉ chấp nhận 'table' hoặc 'json'",
        }),
    }
}

fn parse_ip_value(raw: &str) -> Result<IpAddr, CliError> {
    raw.parse::<IpAddr>()
        .map_err(|_| CliError::InvalidFlagValue {
            flag: "--ip-filter",
            value: raw.to_string(),
            reason: "phải là địa chỉ IPv4 hoặc IPv6 hợp lệ",
        })
}

fn parse_top_n_value(raw: &str) -> Result<usize, CliError> {
    let n = raw
        .parse::<usize>()
        .map_err(|_| CliError::InvalidFlagValue {
            flag: "--top",
            value: raw.to_string(),
            reason: "phải là số nguyên dương",
        })?;
    if !(1..=MAX_TOP_N).contains(&n) {
        return Err(CliError::InvalidFlagValue {
            flag: "--top",
            value: raw.to_string(),
            reason: "giá trị phải nằm trong khoảng 1..=100",
        });
    }
    Ok(n)
}

fn next_flag_value<S: AsRef<OsStr>>(
    args: &[S],
    idx: &mut usize,
    flag_name: &'static str,
) -> Result<String, CliError> {
    *idx += 1;
    let raw = args
        .get(*idx)
        .ok_or(CliError::MissingFlagValue(flag_name))?;
    raw.as_ref()
        .to_str()
        .map(ToOwned::to_owned)
        .ok_or_else(|| CliError::InvalidUtf8Flag(raw.as_ref().to_string_lossy().into_owned()))
}

/// Phân tích an toàn lát cắt đối số hệ điều hành (hỗ trợ cả tên tệp không phải UTF-8 trên Unix).
pub fn parse_cli_args<S: AsRef<OsStr>>(args: &[S]) -> Result<CliAction, CliError> {
    if args.len() <= 1 {
        return Ok(CliAction::Run(CliConfig::demo_default()));
    }

    let mut source: Option<InputSource> = None;
    let mut verbose = false;
    let mut error_only = false;
    let mut strict = false;
    let mut format = OutputFormat::Table;
    let mut ip_filter: Option<IpAddr> = None;
    let mut top_n = DEFAULT_TOP_N;
    let mut end_of_options = false;
    let mut idx = 1usize;

    while idx < args.len() {
        let os_arg = args[idx].as_ref();
        if end_of_options {
            assign_positional(&mut source, os_arg)?;
            idx += 1;
            continue;
        }

        if os_arg == OsStr::new("--") {
            end_of_options = true;
            idx += 1;
            continue;
        }
        if os_arg == OsStr::new("-") {
            if source.is_some() {
                return Err(CliError::UnexpectedPositional("-".to_string()));
            }
            source = Some(InputSource::Stdin);
            idx += 1;
            continue;
        }

        let Some(text) = os_arg.to_str() else {
            if os_arg.to_string_lossy().starts_with('-') {
                return Err(CliError::InvalidUtf8Flag(
                    os_arg.to_string_lossy().into_owned(),
                ));
            }
            assign_positional(&mut source, os_arg)?;
            idx += 1;
            continue;
        };

        if !text.starts_with('-') {
            assign_positional(&mut source, os_arg)?;
            idx += 1;
            continue;
        }

        if let Some((flag, val)) = text.split_once('=') {
            match flag {
                "--format" => format = parse_format_value(val)?,
                "--ip-filter" | "--ip" => ip_filter = Some(parse_ip_value(val)?),
                "--top" => top_n = parse_top_n_value(val)?,
                _ => return Err(CliError::UnknownFlag(flag.to_string())),
            }
            idx += 1;
            continue;
        }

        match text {
            "-h" | "--help" => return Ok(CliAction::ShowHelp),
            "-V" | "--version" => return Ok(CliAction::ShowVersion),
            "-v" | "--verbose" => verbose = true,
            "-e" | "--error-only" => error_only = true,
            "-s" | "--strict" => strict = true,
            "-j" | "--json" => format = OutputFormat::Json,
            "-f" | "--format" => {
                let val = next_flag_value(args, &mut idx, "--format")?;
                format = parse_format_value(&val)?;
            }
            "--ip-filter" | "--ip" => {
                let val = next_flag_value(args, &mut idx, "--ip-filter")?;
                ip_filter = Some(parse_ip_value(&val)?);
            }
            "-n" | "--top" => {
                let val = next_flag_value(args, &mut idx, "--top")?;
                top_n = parse_top_n_value(&val)?;
            }
            unknown => return Err(CliError::UnknownFlag(unknown.to_string())),
        }
        idx += 1;
    }

    let source = source.ok_or(CliError::MissingInputSource)?;
    Ok(CliAction::Run(CliConfig {
        source,
        verbose,
        error_only,
        strict,
        format,
        ip_filter,
        top_n,
    }))
}

fn assign_positional(slot: &mut Option<InputSource>, os_arg: &OsStr) -> Result<(), CliError> {
    if slot.is_some() {
        return Err(CliError::UnexpectedPositional(
            os_arg.to_string_lossy().into_owned(),
        ));
    }
    *slot = Some(InputSource::File(PathBuf::from(os_arg)));
    Ok(())
}

// ----------------------------------------------------------------------------
// 3. TẦNG ĐỌC LUỒNG CÓ GIỚI HẠN BỘ NHỚ (BOUNDED STREAMING I/O)
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundedLineStatus {
    Line,
    Oversized,
    InvalidUtf8,
    Eof,
}

/// Đọc từng dòng từ `BufRead` với trần `max_bytes` cho mỗi dòng, tái sử dụng `raw_buf`
/// và `line_buf`. Nếu gặp dòng vượt `max_bytes` hoặc chứa byte UTF-8 hỏng, hàm xả hết
/// phần còn lại tới `\n` mà không làm tràn RAM hay dừng ngang tiến trình phân tích.
pub fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    raw_buf: &mut Vec<u8>,
    line_buf: &mut String,
    max_bytes: usize,
) -> io::Result<BoundedLineStatus> {
    raw_buf.clear();
    line_buf.clear();
    let mut oversized = false;

    loop {
        let chunk = match reader.fill_buf() {
            Ok(buf) => buf,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        };
        if chunk.is_empty() {
            if !oversized && raw_buf.is_empty() {
                return Ok(BoundedLineStatus::Eof);
            }
            break;
        }

        if let Some(newline_pos) = chunk.iter().position(|&b| b == b'\n') {
            let take_len = newline_pos + 1;
            if !oversized {
                if raw_buf.len() + take_len <= max_bytes {
                    raw_buf.extend_from_slice(&chunk[..take_len]);
                } else {
                    oversized = true;
                    raw_buf.clear();
                }
            }
            reader.consume(take_len);
            break;
        }

        let chunk_len = chunk.len();
        if !oversized {
            if raw_buf.len() + chunk_len <= max_bytes {
                raw_buf.extend_from_slice(chunk);
            } else {
                oversized = true;
                raw_buf.clear();
            }
        }
        reader.consume(chunk_len);
    }

    if oversized {
        return Ok(BoundedLineStatus::Oversized);
    }
    match std::str::from_utf8(raw_buf) {
        Ok(valid_utf8) => {
            line_buf.push_str(valid_utf8);
            Ok(BoundedLineStatus::Line)
        }
        Err(_) => Ok(BoundedLineStatus::InvalidUtf8),
    }
}

// ----------------------------------------------------------------------------
// 4. ĐỘNG CƠ PHÂN TÍCH NHẬT KÝ (CORE ANALYTICS ENGINE)
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalyzerConfig {
    pub error_only: bool,
    pub ip_filter: Option<IpAddr>,
    pub top_n: usize,
    pub max_tracked_ips: usize,
    pub max_tracked_error_paths: usize,
    pub max_line_bytes: usize,
}

impl Default for AnalyzerConfig {
    fn default() -> Self {
        Self {
            error_only: false,
            ip_filter: None,
            top_n: DEFAULT_TOP_N,
            max_tracked_ips: DEFAULT_MAX_TRACKED_IPS,
            max_tracked_error_paths: DEFAULT_MAX_ERROR_PATHS,
            max_line_bytes: MAX_LINE_BYTES,
        }
    }
}

impl AnalyzerConfig {
    pub fn from_cli(cli: &CliConfig) -> Self {
        Self {
            error_only: cli.error_only,
            ip_filter: cli.ip_filter,
            top_n: cli.top_n,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StatusBuckets {
    pub info_1xx: usize,
    pub ok_2xx: usize,
    pub redirect_3xx: usize,
    pub client_4xx: usize,
    pub server_5xx: usize,
}

impl StatusBuckets {
    fn record(&mut self, status: StatusCode) {
        match status.class() {
            StatusClass::Informational => self.info_1xx += 1,
            StatusClass::Success => self.ok_2xx += 1,
            StatusClass::Redirection => self.redirect_3xx += 1,
            StatusClass::ClientError => self.client_4xx += 1,
            StatusClass::ServerError => self.server_5xx += 1,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MethodCounts {
    pub get: usize,
    pub post: usize,
    pub put: usize,
    pub delete: usize,
    pub patch: usize,
    pub head: usize,
    pub options: usize,
    pub other: usize,
}

impl MethodCounts {
    fn record(&mut self, method: HttpMethod) {
        match method {
            HttpMethod::Get => self.get += 1,
            HttpMethod::Post => self.post += 1,
            HttpMethod::Put => self.put += 1,
            HttpMethod::Delete => self.delete += 1,
            HttpMethod::Patch => self.patch += 1,
            HttpMethod::Head => self.head += 1,
            HttpMethod::Options => self.options += 1,
            HttpMethod::Other => self.other += 1,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParseErrorStats {
    pub missing_fields: usize,
    pub unexpected_trailing_tokens: usize,
    pub invalid_ip: usize,
    pub invalid_method: usize,
    pub invalid_path: usize,
    pub invalid_status_code: usize,
    pub invalid_byte_count: usize,
    pub line_too_long: usize,
    pub invalid_utf8: usize,
}

impl ParseErrorStats {
    pub fn record(&mut self, kind: ParseErrorKind) {
        match kind {
            ParseErrorKind::MissingFields => self.missing_fields += 1,
            ParseErrorKind::UnexpectedTrailingTokens => self.unexpected_trailing_tokens += 1,
            ParseErrorKind::InvalidIp => self.invalid_ip += 1,
            ParseErrorKind::InvalidMethod => self.invalid_method += 1,
            ParseErrorKind::InvalidPath => self.invalid_path += 1,
            ParseErrorKind::InvalidStatusCode => self.invalid_status_code += 1,
            ParseErrorKind::InvalidByteCount => self.invalid_byte_count += 1,
            ParseErrorKind::LineTooLong => self.line_too_long += 1,
            ParseErrorKind::InvalidUtf8 => self.invalid_utf8 += 1,
        }
    }

    pub fn total_skipped(&self) -> usize {
        self.missing_fields
            + self.unexpected_trailing_tokens
            + self.invalid_ip
            + self.invalid_method
            + self.invalid_path
            + self.invalid_status_code
            + self.invalid_byte_count
            + self.line_too_long
            + self.invalid_utf8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseFailureSample {
    pub line_number: usize,
    pub kind: ParseErrorKind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClientIpStat {
    pub requests: usize,
    pub error_requests: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicyViolation {
    pub server_errors: usize,
    pub skipped_lines: usize,
}

impl Display for PolicyViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "vi phạm chế độ --strict: phát hiện {} lỗi 5xx và {} dòng dị dạng",
            self.server_errors, self.skipped_lines
        )
    }
}

/// Ảnh chụp kết quả phân tích bất biến sẵn sàng cho tầng kết xuất Bảng/JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisReport {
    pub lines_processed: usize,
    pub ignored_lines: usize,
    pub matched_requests: usize,
    pub filtered_out_requests: usize,
    pub status: StatusBuckets,
    pub methods: MethodCounts,
    pub total_bytes: u64,
    pub parse_errors: ParseErrorStats,
    pub error_samples: Vec<ParseFailureSample>,
    pub dropped_new_ips: usize,
    pub dropped_new_error_paths: usize,
    pub top_ips: Vec<(IpAddr, ClientIpStat)>,
    pub top_error_paths: Vec<(String, usize)>,
}

impl AnalysisReport {
    pub fn error_rate_percent(&self) -> f64 {
        if self.matched_requests == 0 {
            return 0.0;
        }
        let errors = self.status.client_4xx + self.status.server_5xx;
        (errors as f64 / self.matched_requests as f64) * 100.0
    }

    pub fn to_json_string(&self, source_label: &str, verbose: bool) -> String {
        let mut out = String::with_capacity(512);
        out.push('{');
        out.push_str("\"source\":\"");
        escape_json_str(source_label, &mut out);
        out.push_str("\",");
        let _ = write!(
            out,
            "\"lines_processed\":{},\"ignored_lines\":{},\"matched_requests\":{},\"filtered_out_requests\":{},\"status\":{{\"info_1xx\":{},\"ok_2xx\":{},\"redirect_3xx\":{},\"client_4xx\":{},\"server_5xx\":{}}},\"methods\":{{\"get\":{},\"post\":{},\"put\":{},\"delete\":{},\"patch\":{},\"head\":{},\"options\":{},\"other\":{}}},\"total_bytes\":{},\"error_rate_percent\":{:.2},\"skipped_lines\":{}",
            self.lines_processed,
            self.ignored_lines,
            self.matched_requests,
            self.filtered_out_requests,
            self.status.info_1xx,
            self.status.ok_2xx,
            self.status.redirect_3xx,
            self.status.client_4xx,
            self.status.server_5xx,
            self.methods.get,
            self.methods.post,
            self.methods.put,
            self.methods.delete,
            self.methods.patch,
            self.methods.head,
            self.methods.options,
            self.methods.other,
            self.total_bytes,
            self.error_rate_percent(),
            self.parse_errors.total_skipped(),
        );

        out.push_str(",\"top_ips\":[");
        for (idx, (ip, stat)) in self.top_ips.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"ip\":\"{}\",\"requests\":{},\"error_requests\":{},\"bytes\":{}}}",
                ip, stat.requests, stat.error_requests, stat.bytes
            );
        }
        out.push(']');

        out.push_str(",\"top_error_paths\":[");
        for (idx, (path, hits)) in self.top_error_paths.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"path\":\"");
            escape_json_str(path, &mut out);
            let _ = write!(out, "\",\"hits\":{hits}}}");
        }
        out.push(']');

        if verbose {
            let _ = write!(
                out,
                ",\"cardinality_dropped\":{{\"ips\":{},\"error_paths\":{}}}",
                self.dropped_new_ips, self.dropped_new_error_paths
            );
            out.push_str(",\"error_samples\":[");
            for (idx, sample) in self.error_samples.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                let _ = write!(
                    out,
                    "{{\"line\":{},\"kind\":\"{}\"}}",
                    sample.line_number,
                    sample.kind.label()
                );
            }
            out.push(']');
        }
        out.push('}');
        out
    }
}

/// Động cơ tổng hợp chỉ số nhật ký theo luồng với bộ nhớ có giới hạn.
#[derive(Debug)]
pub struct LogAnalyzer {
    config: AnalyzerConfig,
    lines_processed: usize,
    ignored_lines: usize,
    matched_requests: usize,
    filtered_out_requests: usize,
    status: StatusBuckets,
    methods: MethodCounts,
    total_bytes: u64,
    parse_errors: ParseErrorStats,
    error_samples: Vec<ParseFailureSample>,
    ip_stats: HashMap<IpAddr, ClientIpStat>,
    error_paths: HashMap<String, usize>,
    dropped_new_ips: usize,
    dropped_new_error_paths: usize,
}

impl LogAnalyzer {
    pub fn new(error_only: bool) -> Self {
        Self::with_config(AnalyzerConfig {
            error_only,
            ..AnalyzerConfig::default()
        })
    }

    pub fn with_config(config: AnalyzerConfig) -> Self {
        Self {
            config,
            lines_processed: 0,
            ignored_lines: 0,
            matched_requests: 0,
            filtered_out_requests: 0,
            status: StatusBuckets::default(),
            methods: MethodCounts::default(),
            total_bytes: 0,
            parse_errors: ParseErrorStats::default(),
            error_samples: Vec::new(),
            ip_stats: HashMap::new(),
            error_paths: HashMap::new(),
            dropped_new_ips: 0,
            dropped_new_error_paths: 0,
        }
    }

    pub fn parse_line(line: &str) -> Result<LogEntry<'_>, ParseErrorKind> {
        LogEntry::parse_line(line)
    }

    pub fn record_stream_error(&mut self, line_number: usize, kind: ParseErrorKind) {
        self.lines_processed += 1;
        self.parse_errors.record(kind);
        if self.error_samples.len() < MAX_ERROR_SAMPLES {
            self.error_samples
                .push(ParseFailureSample { line_number, kind });
        }
    }

    pub fn ingest_line(&mut self, line_number: usize, line: &str) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            self.ignored_lines += 1;
            return;
        }
        self.lines_processed += 1;

        let entry = match Self::parse_line(trimmed) {
            Ok(entry) => entry,
            Err(kind) => {
                self.parse_errors.record(kind);
                if self.error_samples.len() < MAX_ERROR_SAMPLES {
                    self.error_samples
                        .push(ParseFailureSample { line_number, kind });
                }
                return;
            }
        };

        if let Some(target_ip) = self.config.ip_filter
            && entry.client_ip != target_ip
        {
            self.filtered_out_requests += 1;
            return;
        }
        if self.config.error_only && !entry.status.is_error() {
            self.filtered_out_requests += 1;
            return;
        }

        self.matched_requests += 1;
        self.total_bytes = self.total_bytes.saturating_add(entry.response_bytes);
        self.status.record(entry.status);
        self.methods.record(entry.method);

        if let Some(stat) = self.ip_stats.get_mut(&entry.client_ip) {
            stat.requests += 1;
            if entry.status.is_error() {
                stat.error_requests += 1;
            }
            stat.bytes = stat.bytes.saturating_add(entry.response_bytes);
        } else if self.ip_stats.len() < self.config.max_tracked_ips {
            self.ip_stats.insert(
                entry.client_ip,
                ClientIpStat {
                    requests: 1,
                    error_requests: usize::from(entry.status.is_error()),
                    bytes: entry.response_bytes,
                },
            );
        } else {
            self.dropped_new_ips += 1;
        }

        if entry.status.is_error() {
            if let Some(hits) = self.error_paths.get_mut(entry.path) {
                *hits += 1;
            } else if self.error_paths.len() < self.config.max_tracked_error_paths {
                self.error_paths.insert(entry.path.to_string(), 1);
            } else {
                self.dropped_new_error_paths += 1;
            }
        }
    }

    pub fn load_from_reader<R: BufRead>(&mut self, mut reader: R) -> io::Result<()> {
        let mut raw_buf = Vec::with_capacity(256);
        let mut line_buf = String::with_capacity(256);
        let mut line_number = 0usize;

        loop {
            match read_bounded_line(
                &mut reader,
                &mut raw_buf,
                &mut line_buf,
                self.config.max_line_bytes,
            )? {
                BoundedLineStatus::Eof => return Ok(()),
                BoundedLineStatus::Oversized => {
                    line_number += 1;
                    self.record_stream_error(line_number, ParseErrorKind::LineTooLong);
                }
                BoundedLineStatus::InvalidUtf8 => {
                    line_number += 1;
                    self.record_stream_error(line_number, ParseErrorKind::InvalidUtf8);
                }
                BoundedLineStatus::Line => {
                    line_number += 1;
                    self.ingest_line(line_number, &line_buf);
                }
            }
        }
    }

    pub fn top_client_ips(&self, limit: usize) -> Vec<(IpAddr, ClientIpStat)> {
        let mut items: Vec<(IpAddr, ClientIpStat)> =
            self.ip_stats.iter().map(|(&ip, &st)| (ip, st)).collect();
        items.sort_by(|a, b| b.1.requests.cmp(&a.1.requests).then_with(|| a.0.cmp(&b.0)));
        items.truncate(limit);
        items
    }

    pub fn top_error_paths(&self, limit: usize) -> Vec<(String, usize)> {
        let mut items: Vec<(String, usize)> = self
            .error_paths
            .iter()
            .map(|(path, &hits)| (path.clone(), hits))
            .collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        items.truncate(limit);
        items
    }

    pub fn check_strict_policy(&self) -> Result<(), PolicyViolation> {
        let skipped = self.parse_errors.total_skipped();
        if self.status.server_5xx > 0 || skipped > 0 {
            return Err(PolicyViolation {
                server_errors: self.status.server_5xx,
                skipped_lines: skipped,
            });
        }
        Ok(())
    }

    pub fn build_report(&self) -> AnalysisReport {
        AnalysisReport {
            lines_processed: self.lines_processed,
            ignored_lines: self.ignored_lines,
            matched_requests: self.matched_requests,
            filtered_out_requests: self.filtered_out_requests,
            status: self.status,
            methods: self.methods,
            total_bytes: self.total_bytes,
            parse_errors: self.parse_errors,
            error_samples: self.error_samples.clone(),
            dropped_new_ips: self.dropped_new_ips,
            dropped_new_error_paths: self.dropped_new_error_paths,
            top_ips: self.top_client_ips(self.config.top_n),
            top_error_paths: self.top_error_paths(self.config.top_n),
        }
    }
}

// ----------------------------------------------------------------------------
// 5. TẦNG TRÌNH DIỄN & ĐỊNH DẠNG (PRESENTATION LAYER)
// ----------------------------------------------------------------------------

/// Thoát ký tự chuỗi theo chuẩn RFC 8259 để tuần tự hóa JSON an toàn không cần `serde`.
pub fn escape_json_str(input: &str, out: &mut String) {
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
}

/// Cắt gọn chuỗi theo ranh giới ký tự UTF-8 và căn lề đúng `width` ký tự để không vỡ khung bảng.
pub fn fit_table_cell(text: &str, width: usize) -> String {
    let char_count = text.chars().count();
    if char_count <= width {
        let mut s = String::with_capacity(text.len() + (width - char_count));
        s.push_str(text);
        for _ in 0..(width - char_count) {
            s.push(' ');
        }
        return s;
    }
    if width <= 3 {
        return text.chars().take(width).collect();
    }
    let mut clipped: String = text.chars().take(width - 3).collect();
    clipped.push_str("...");
    clipped
}

pub struct ReportPrinter;

impl ReportPrinter {
    pub fn write_report<W: Write>(
        report: &AnalysisReport,
        config: &CliConfig,
        out: &mut W,
    ) -> io::Result<()> {
        match config.format {
            OutputFormat::Table => Self::write_table(report, config, out),
            OutputFormat::Json => Self::write_json(report, config, out),
        }
    }

    pub fn write_json<W: Write>(
        report: &AnalysisReport,
        config: &CliConfig,
        out: &mut W,
    ) -> io::Result<()> {
        let label = config.source.display_label();
        let json = report.to_json_string(&label, config.verbose);
        writeln!(out, "{json}")?;
        out.flush()
    }

    pub fn write_table<W: Write>(
        report: &AnalysisReport,
        config: &CliConfig,
        out: &mut W,
    ) -> io::Result<()> {
        let border = "+----------------------------------------------------------------+";
        let write_row = |out: &mut W, label: &str, val: &str| -> io::Result<()> {
            let label_col = fit_table_cell(label, 23);
            let val_col = fit_table_cell(val, TABLE_VALUE_WIDTH);
            writeln!(out, "| {label_col}: {val_col} |")
        };

        writeln!(out, "{border}")?;
        writeln!(
            out,
            "| {:<62} |",
            format!("LOGPULSE v{APP_VERSION} - BÁO CÁO PHÂN TÍCH NHẬT KÝ")
        )?;
        writeln!(out, "{border}")?;
        write_row(out, "Nguồn dữ liệu", &config.source.display_label())?;
        write_row(
            out,
            "Yêu cầu khớp bộ lọc",
            &report.matched_requests.to_string(),
        )?;
        write_row(
            out,
            "Phản hồi 2xx / 3xx",
            &format!("{} / {}", report.status.ok_2xx, report.status.redirect_3xx),
        )?;
        write_row(
            out,
            "Lỗi 4xx / 5xx",
            &format!(
                "{} / {} ({:.2}%)",
                report.status.client_4xx,
                report.status.server_5xx,
                report.error_rate_percent()
            ),
        )?;
        write_row(
            out,
            "Tổng dung lượng",
            &format!(
                "{:.2} KB ({} B)",
                report.total_bytes as f64 / 1024.0,
                report.total_bytes
            ),
        )?;

        if let Some((top_ip, stat)) = report.top_ips.first() {
            write_row(
                out,
                "IP truy cập nhiều nhất",
                &format!(
                    "{top_ip} ({} lượt, {} lỗi)",
                    stat.requests, stat.error_requests
                ),
            )?;
        } else {
            write_row(out, "IP truy cập nhiều nhất", "(không có)")?;
        }

        if let Some((err_path, hits)) = report.top_error_paths.first() {
            write_row(
                out,
                "Đường dẫn lỗi top 1",
                &format!("{err_path} ({hits} lần)"),
            )?;
        }

        if config.verbose {
            write_row(
                out,
                "Dòng dị dạng bỏ qua",
                &report.parse_errors.total_skipped().to_string(),
            )?;
            write_row(
                out,
                "Phương thức GET/POST",
                &format!("{} / {}", report.methods.get, report.methods.post),
            )?;
            if !report.error_samples.is_empty() {
                let sample = report.error_samples[0];
                write_row(
                    out,
                    "Mẫu lỗi đầu tiên",
                    &format!("dòng {}: {}", sample.line_number, sample.kind),
                )?;
            }
        }
        writeln!(out, "{border}")?;
        out.flush()
    }
}

// ----------------------------------------------------------------------------
// 6. KỊCH BẢN THỰC THI TOÀN DIỆN (TIÊM I/O ĐỂ KIỂM THỬ END-TO-END)
// ----------------------------------------------------------------------------

pub const SAMPLE_ACCESS_LOG: &str = "\
# Dữ liệu nhật ký tổng hợp mẫu của LogPulse
192.168.1.100 GET /index.html 200 4096
192.168.1.101 POST /api/v1/auth/login 200 1024
192.168.1.102 GET /secret/admin 403 512
192.168.1.100 GET /images/logo.png 200 12048
10.0.0.50 POST /api/v1/payment/checkout 500 256
192.168.1.100 POST /api/v1/comments 201 1024
10.0.0.51 GET /non-existent-page 404 128
10.0.0.50 POST /api/v1/payment/checkout 503 256
dong-rac-khong-dung-dinh-dang
";

fn ignore_broken_pipe(res: io::Result<()>) -> io::Result<()> {
    match res {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(err) => Err(err),
    }
}

pub fn run_with_io<R: BufRead, W: Write, E: Write>(
    args: &[OsString],
    stdin_reader: R,
    stdout_writer: &mut W,
    stderr_writer: &mut E,
) -> ExitCode {
    let action = match parse_cli_args(args) {
        Ok(action) => action,
        Err(err) => {
            let _ = writeln!(stderr_writer, "[Lỗi tham số] {err}");
            let _ = writeln!(stderr_writer, "Chạy `logpulse --help` để xem hướng dẫn.");
            return ExitCode::from(EXIT_CLI_ERROR_CODE);
        }
    };

    let config = match action {
        CliAction::ShowHelp => {
            let _ = ignore_broken_pipe(write!(stdout_writer, "{}", usage_text()));
            let _ = ignore_broken_pipe(stdout_writer.flush());
            return ExitCode::from(EXIT_OK_CODE);
        }
        CliAction::ShowVersion => {
            let _ = ignore_broken_pipe(writeln!(stdout_writer, "{}", version_text()));
            let _ = ignore_broken_pipe(stdout_writer.flush());
            return ExitCode::from(EXIT_OK_CODE);
        }
        CliAction::Run(cfg) => cfg,
    };

    let mut analyzer = LogAnalyzer::with_config(AnalyzerConfig::from_cli(&config));
    let load_res = match &config.source {
        InputSource::Demo => analyzer.load_from_reader(Cursor::new(SAMPLE_ACCESS_LOG.as_bytes())),
        InputSource::Stdin => analyzer.load_from_reader(stdin_reader),
        InputSource::File(path) => {
            File::open(path).and_then(|file| analyzer.load_from_reader(BufReader::new(file)))
        }
    };

    if let Err(err) = load_res {
        let _ = writeln!(
            stderr_writer,
            "[Lỗi I/O] Không đọc được '{}': {err}",
            config.source.display_label()
        );
        return ExitCode::from(EXIT_IO_ERROR_CODE);
    }

    let report = analyzer.build_report();
    if let Err(err) =
        ignore_broken_pipe(ReportPrinter::write_report(&report, &config, stdout_writer))
    {
        let _ = writeln!(stderr_writer, "[Lỗi xuất dữ liệu] {err}");
        return ExitCode::from(EXIT_IO_ERROR_CODE);
    }

    if config.strict
        && let Err(violation) = analyzer.check_strict_policy()
    {
        let _ = writeln!(stderr_writer, "[Cảnh báo chính sách] {violation}");
        return ExitCode::from(EXIT_POLICY_BREACH_CODE);
    }

    ExitCode::from(EXIT_OK_CODE)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().collect();
    let stdin = io::stdin();
    let stdout = io::stdout();
    let stderr = io::stderr();
    let mut out_buf = BufWriter::new(stdout.lock());
    let mut err_lock = stderr.lock();
    run_with_io(&args, stdin.lock(), &mut out_buf, &mut err_lock)
}

// ----------------------------------------------------------------------------
// 7. BỘ KIỂM THỬ ĐƠN VỊ TOÀN DIỆN (24 UNIT TESTS TẤT ĐỊNH)
// ----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    struct BrokenPipeWriter;

    impl Write for BrokenPipeWriter {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"))
        }
    }

    struct InterruptedOnceReader<'a> {
        inner: Cursor<&'a [u8]>,
        interrupted_once: bool,
    }

    impl<'a> io::Read for InterruptedOnceReader<'a> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.inner.read(buf)
        }
    }

    impl<'a> BufRead for InterruptedOnceReader<'a> {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            if !self.interrupted_once {
                self.interrupted_once = true;
                return Err(io::Error::new(io::ErrorKind::Interrupted, "EINTR"));
            }
            self.inner.fill_buf()
        }

        fn consume(&mut self, amt: usize) {
            self.inner.consume(amt);
        }
    }

    fn os_args(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    fn analyze_text(text: &str, cfg: AnalyzerConfig) -> LogAnalyzer {
        let mut analyzer = LogAnalyzer::with_config(cfg);
        analyzer
            .load_from_reader(Cursor::new(text.as_bytes()))
            .unwrap();
        analyzer
    }

    #[test]
    fn cli_demo_default_when_no_args() {
        let action = parse_cli_args(&os_args(&["logpulse"])).unwrap();
        assert_eq!(action, CliAction::Run(CliConfig::demo_default()));
    }

    #[test]
    fn cli_help_and_version_actions() {
        assert_eq!(
            parse_cli_args(&os_args(&["logpulse", "--help"])),
            Ok(CliAction::ShowHelp)
        );
        assert_eq!(
            parse_cli_args(&os_args(&["logpulse", "-h"])),
            Ok(CliAction::ShowHelp)
        );
        assert_eq!(
            parse_cli_args(&os_args(&["logpulse", "--version"])),
            Ok(CliAction::ShowVersion)
        );
        assert_eq!(
            parse_cli_args(&os_args(&["logpulse", "-V"])),
            Ok(CliAction::ShowVersion)
        );
    }

    #[test]
    fn cli_parses_long_short_equals_and_stdin_dash() {
        let action = parse_cli_args(&os_args(&[
            "logpulse",
            "-",
            "-e",
            "--strict",
            "--format=json",
            "--ip-filter",
            "10.0.0.50",
            "-n",
            "5",
        ]))
        .unwrap();

        assert_eq!(
            action,
            CliAction::Run(CliConfig {
                source: InputSource::Stdin,
                verbose: false,
                error_only: true,
                strict: true,
                format: OutputFormat::Json,
                ip_filter: Some(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 50))),
                top_n: 5,
            })
        );
    }

    #[test]
    fn cli_double_dash_allows_leading_hyphen_filename() {
        let action =
            parse_cli_args(&os_args(&["logpulse", "--json", "--", "-access-2026.log"])).unwrap();
        assert_eq!(
            action,
            CliAction::Run(CliConfig {
                source: InputSource::File(PathBuf::from("-access-2026.log")),
                verbose: false,
                error_only: false,
                strict: false,
                format: OutputFormat::Json,
                ip_filter: None,
                top_n: DEFAULT_TOP_N,
            })
        );
    }

    #[test]
    fn cli_rejects_unknown_flag_missing_value_and_invalid_top_n() {
        assert_eq!(
            parse_cli_args(&os_args(&["logpulse", "a.log", "--bogus"])),
            Err(CliError::UnknownFlag("--bogus".to_string()))
        );
        assert_eq!(
            parse_cli_args(&os_args(&["logpulse", "a.log", "--ip-filter"])),
            Err(CliError::MissingFlagValue("--ip-filter"))
        );
        assert!(matches!(
            parse_cli_args(&os_args(&["logpulse", "a.log", "--top=0"])),
            Err(CliError::InvalidFlagValue { flag: "--top", .. })
        ));
        assert!(matches!(
            parse_cli_args(&os_args(&["logpulse", "a.log", "--format=xml"])),
            Err(CliError::InvalidFlagValue {
                flag: "--format",
                ..
            })
        ));
    }

    #[test]
    fn cli_rejects_flags_without_input_source() {
        assert_eq!(
            parse_cli_args(&os_args(&["logpulse", "--verbose", "--error-only"])),
            Err(CliError::MissingInputSource)
        );
    }

    #[test]
    fn cli_rejects_duplicate_positional_file() {
        assert_eq!(
            parse_cli_args(&os_args(&["logpulse", "a.log", "b.log"])),
            Err(CliError::UnexpectedPositional("b.log".to_string()))
        );
    }

    #[test]
    fn http_method_case_insensitive_and_rejects_digits_or_symbols() {
        assert_eq!(HttpMethod::parse("get"), Ok(HttpMethod::Get));
        assert_eq!(HttpMethod::parse("PATCH"), Ok(HttpMethod::Patch));
        assert_eq!(HttpMethod::parse("TRACE"), Ok(HttpMethod::Other));
        assert_eq!(HttpMethod::parse("123"), Err(ParseErrorKind::InvalidMethod));
        assert_eq!(
            HttpMethod::parse("GET_ALL"),
            Err(ParseErrorKind::InvalidMethod)
        );
        assert_eq!(HttpMethod::parse(""), Err(ParseErrorKind::InvalidMethod));
    }

    #[test]
    fn status_code_validates_rfc_range_100_to_599() {
        assert_eq!(StatusCode::new(99), Err(ParseErrorKind::InvalidStatusCode));
        assert_eq!(StatusCode::new(600), Err(ParseErrorKind::InvalidStatusCode));
        let ok = StatusCode::parse("204").unwrap();
        assert_eq!(ok.code(), 204);
        assert_eq!(ok.class(), StatusClass::Success);
        assert!(!ok.is_error());
        let err = StatusCode::parse("503").unwrap();
        assert_eq!(err.class(), StatusClass::ServerError);
        assert!(err.is_error());
    }

    #[test]
    fn parse_line_is_zero_copy_on_path_and_raw_ip() {
        let line = "2001:db8::1 GET /api/v1/health 200 64";
        let entry = LogAnalyzer::parse_line(line).unwrap();
        assert_eq!(
            entry.client_ip,
            IpAddr::V6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 1))
        );
        assert_eq!(entry.raw_ip.as_ptr(), line.as_ptr());
        assert_eq!(entry.path, "/api/v1/health");
        assert!(
            line.as_ptr() as usize <= entry.path.as_ptr() as usize
                && (entry.path.as_ptr() as usize) < (line.as_ptr() as usize + line.len())
        );
    }

    #[test]
    fn parse_line_classifies_all_parse_error_kinds() {
        assert_eq!(
            LogEntry::parse_line("1.1.1.1 GET /"),
            Err(ParseErrorKind::MissingFields)
        );
        assert_eq!(
            LogEntry::parse_line("1.1.1.1 GET / 200 10 extra"),
            Err(ParseErrorKind::UnexpectedTrailingTokens)
        );
        assert_eq!(
            LogEntry::parse_line("not-an-ip GET / 200 10"),
            Err(ParseErrorKind::InvalidIp)
        );
        assert_eq!(
            LogEntry::parse_line("1.1.1.1 999 / 200 10"),
            Err(ParseErrorKind::InvalidMethod)
        );
        assert_eq!(
            LogEntry::parse_line("1.1.1.1 GET relative/path 200 10"),
            Err(ParseErrorKind::InvalidPath)
        );
        assert_eq!(
            LogEntry::parse_line("1.1.1.1 GET / 999 10"),
            Err(ParseErrorKind::InvalidStatusCode)
        );
        assert_eq!(
            LogEntry::parse_line("1.1.1.1 GET / 200 -5"),
            Err(ParseErrorKind::InvalidByteCount)
        );
    }

    #[test]
    fn bounded_line_reader_reuses_buffer_and_rejects_oversized_without_oom() {
        let huge_line = format!("1.1.1.1 GET /{} 200 10\n", "a".repeat(300));
        let payload = format!("{huge_line}192.168.1.1 GET /ok 200 42\n10.0.0.1 POST /fail 500 8");
        let cfg = AnalyzerConfig {
            max_line_bytes: 128,
            ..AnalyzerConfig::default()
        };
        let mut reader = InterruptedOnceReader {
            inner: Cursor::new(payload.as_bytes()),
            interrupted_once: false,
        };
        let mut analyzer = LogAnalyzer::with_config(cfg);
        analyzer.load_from_reader(&mut reader).unwrap();
        let report = analyzer.build_report();

        assert_eq!(report.parse_errors.line_too_long, 1);
        assert_eq!(report.matched_requests, 2);
        assert_eq!(report.status.ok_2xx, 1);
        assert_eq!(report.status.server_5xx, 1);
        assert_eq!(report.total_bytes, 50);
    }

    #[test]
    fn bounded_line_reader_recovers_after_invalid_utf8_line() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"1.1.1.1 GET /first 200 10\n");
        bytes.extend_from_slice(b"1.1.1.1 GET /\xff\xfe 200 10\n");
        bytes.extend_from_slice(b"1.1.1.1 GET /last 404 20\n");

        let mut analyzer = LogAnalyzer::new(false);
        analyzer
            .load_from_reader(Cursor::new(bytes.as_slice()))
            .unwrap();
        let report = analyzer.build_report();

        assert_eq!(report.parse_errors.invalid_utf8, 1);
        assert_eq!(report.matched_requests, 2);
        assert_eq!(report.total_bytes, 30);
        assert_eq!(report.error_samples[0].line_number, 2);
        assert_eq!(report.error_samples[0].kind, ParseErrorKind::InvalidUtf8);
    }

    #[test]
    fn analyzer_sample_log_statistics_exact() {
        let analyzer = analyze_text(SAMPLE_ACCESS_LOG, AnalyzerConfig::default());
        let report = analyzer.build_report();

        assert_eq!(report.ignored_lines, 1);
        assert_eq!(report.matched_requests, 8);
        assert_eq!(report.status.ok_2xx, 4);
        assert_eq!(report.status.client_4xx, 2);
        assert_eq!(report.status.server_5xx, 2);
        assert_eq!(report.total_bytes, 19_344);
        assert_eq!(report.parse_errors.total_skipped(), 1);
        assert_eq!(report.parse_errors.missing_fields, 1);
        assert_eq!(
            report.top_ips.first().map(|(ip, s)| (*ip, s.requests)),
            Some((IpAddr::V4(Ipv4Addr::new(192, 168, 1, 100)), 3))
        );
        assert_eq!(
            report.top_error_paths.first(),
            Some(&("/api/v1/payment/checkout".to_string(), 2))
        );
    }

    #[test]
    fn analyzer_error_only_and_ip_filter_compose_cleanly() {
        let cfg = AnalyzerConfig {
            error_only: true,
            ip_filter: Some(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 50))),
            ..AnalyzerConfig::default()
        };
        let report = analyze_text(SAMPLE_ACCESS_LOG, cfg).build_report();

        assert_eq!(report.matched_requests, 2);
        assert_eq!(report.status.server_5xx, 2);
        assert_eq!(report.status.client_4xx, 0);
        assert_eq!(report.filtered_out_requests, 6);
        assert_eq!(report.total_bytes, 512);
    }

    #[test]
    fn analyzer_top_ips_and_top_error_paths_tie_break_deterministically() {
        let log = "\
10.0.0.2 GET /z 500 10
10.0.0.1 GET /a 404 10
10.0.0.2 GET /a 200 10
10.0.0.1 GET /z 200 10
";
        let report = analyze_text(log, AnalyzerConfig::default()).build_report();
        assert_eq!(report.top_ips[0].0, IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)));
        assert_eq!(report.top_ips[1].0, IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)));
        assert_eq!(report.top_error_paths[0], ("/a".to_string(), 1));
        assert_eq!(report.top_error_paths[1], ("/z".to_string(), 1));
    }

    #[test]
    fn analyzer_respects_ip_and_error_path_cardinality_caps() {
        let log = "\
10.0.0.1 GET /e1 500 10
10.0.0.2 GET /e2 500 10
10.0.0.3 GET /e3 500 10
10.0.0.1 GET /e1 500 10
";
        let cfg = AnalyzerConfig {
            max_tracked_ips: 2,
            max_tracked_error_paths: 2,
            ..AnalyzerConfig::default()
        };
        let report = analyze_text(log, cfg).build_report();
        assert_eq!(report.matched_requests, 4);
        assert_eq!(report.dropped_new_ips, 1);
        assert_eq!(report.dropped_new_error_paths, 1);
        assert_eq!(report.top_ips[0].1.requests, 2);
    }

    #[test]
    fn analyzer_saturating_bytes_does_not_overflow() {
        let log = format!("1.1.1.1 GET /a 200 {}\n1.1.1.1 GET /b 200 100\n", u64::MAX);
        let report = analyze_text(&log, AnalyzerConfig::default()).build_report();
        assert_eq!(report.total_bytes, u64::MAX);
    }

    #[test]
    fn report_table_keeps_uniform_border_width_on_long_unicode_paths() {
        let cfg = CliConfig {
            source: InputSource::File(PathBuf::from(
                "/var/log/nhật-ký-hệ-thống-sản-xuất-rất-dài-2026-12-14.access.log",
            )),
            verbose: true,
            error_only: false,
            strict: false,
            format: OutputFormat::Table,
            ip_filter: None,
            top_n: 3,
        };
        let report = analyze_text(SAMPLE_ACCESS_LOG, AnalyzerConfig::default()).build_report();
        let mut buf = Vec::new();
        ReportPrinter::write_table(&report, &cfg, &mut buf).unwrap();
        let rendered = String::from_utf8(buf).unwrap();

        let lines: Vec<&str> = rendered.lines().collect();
        assert!(lines.len() >= 10);
        let expected_chars = lines[0].chars().count();
        for line in &lines {
            assert_eq!(line.chars().count(), expected_chars);
        }
    }

    #[test]
    fn report_json_escapes_control_chars_quotes_and_backslashes() {
        let log = "10.0.0.1 GET /api/\"v1\"\\test 500 42\n";
        let report = analyze_text(log, AnalyzerConfig::default()).build_report();
        let json = report.to_json_string("dir\\\"name\"\nline", true);

        assert!(json.contains(r#""source":"dir\\\"name\"\nline""#));
        assert!(json.contains(r#""path":"/api/\"v1\"\\test""#));
        assert!(!json.contains(",}"));
        assert!(!json.contains(",]"));
    }

    #[test]
    fn strict_mode_returns_exit_code_3_on_5xx_or_malformed_lines() {
        let stdin_data = "192.168.1.1 GET /ok 200 10\n192.168.1.2 POST /boom 502 10\n";
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_with_io(
            &os_args(&["logpulse", "-", "--strict", "--json"]),
            Cursor::new(stdin_data.as_bytes()),
            &mut out,
            &mut err,
        );
        assert_eq!(code, ExitCode::from(EXIT_POLICY_BREACH_CODE));
        assert!(String::from_utf8(out).unwrap().contains("\"server_5xx\":1"));
        assert!(String::from_utf8(err).unwrap().contains("--strict"));
    }

    #[test]
    fn run_with_io_handles_stdin_streaming_and_missing_file_exit_2() {
        let stdin_data = "127.0.0.1 GET /ping 200 16\n";
        let mut out = Vec::new();
        let mut err = Vec::new();
        let ok_code = run_with_io(
            &os_args(&["logpulse", "-", "--strict"]),
            Cursor::new(stdin_data.as_bytes()),
            &mut out,
            &mut err,
        );
        assert_eq!(ok_code, ExitCode::from(EXIT_OK_CODE));
        assert!(err.is_empty());

        let mut err_missing = Vec::new();
        let missing_code = run_with_io(
            &os_args(&["logpulse", "/khong/ton/tai/ch47_missing_file.log"]),
            Cursor::new(&b""[..]),
            &mut Vec::new(),
            &mut err_missing,
        );
        assert_eq!(missing_code, ExitCode::from(EXIT_IO_ERROR_CODE));
        assert!(
            String::from_utf8(err_missing)
                .unwrap()
                .contains("[Lỗi I/O]")
        );
    }

    #[test]
    fn run_with_io_swallows_broken_pipe_cleanly() {
        let mut broken = BrokenPipeWriter;
        let mut err = Vec::new();
        let code = run_with_io(
            &os_args(&["logpulse"]),
            Cursor::new(&b""[..]),
            &mut broken,
            &mut err,
        );
        assert_eq!(code, ExitCode::from(EXIT_OK_CODE));
        assert!(err.is_empty());
    }

    #[cfg(all(test, unix))]
    #[test]
    fn unix_non_utf8_os_args_preserves_file_path_without_panic() {
        use std::os::unix::ffi::OsStringExt;

        let raw_path = OsString::from_vec(b"/tmp/log-\xff\xfe.access".to_vec());
        let args = vec![
            OsString::from("logpulse"),
            OsString::from("--error-only"),
            raw_path.clone(),
        ];
        let action = parse_cli_args(&args).unwrap();
        match action {
            CliAction::Run(cfg) => {
                assert!(cfg.error_only);
                assert_eq!(cfg.source, InputSource::File(PathBuf::from(raw_path)));
            }
            other => panic!("kỳ vọng CliAction::Run, nhận {other:?}"),
        }
    }
}
