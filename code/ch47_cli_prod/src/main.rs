#![forbid(unsafe_code)]

use clap::{Parser, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
pub enum OutputFormat {
    Table,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpStatusFilter(u16);

impl HttpStatusFilter {
    pub fn new(code: u16) -> Result<Self, CliError> {
        if (100..=599).contains(&code) {
            Ok(Self(code))
        } else {
            Err(CliError::InvalidStatusCode(code))
        }
    }

    pub fn get(self) -> u16 {
        self.0
    }
}

impl FromStr for HttpStatusFilter {
    type Err = CliError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let code: u16 = s
            .trim()
            .parse()
            .map_err(|_| CliError::InvalidLine(format!("mã HTTP không phải số nguyên: {s}")))?;
        Self::new(code)
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "logpulse",
    version,
    about = "Công cụ dòng lệnh phân tích log & kiểm định ngưỡng SLA (Companion Ch47)"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Phân tích luồng log theo O(1) bộ nhớ và lọc theo mã HTTP tối thiểu
    Inspect {
        /// Tệp log đầu vào (bỏ trống hoặc `-` để đọc stdin)
        #[arg(short, long)]
        input: Option<PathBuf>,

        /// Mã HTTP tối thiểu cần báo cáo (100..=599)
        #[arg(long, default_value = "500")]
        min_status: HttpStatusFilter,

        /// Số đường dẫn lỗi nhiều nhất cần thống kê
        #[arg(long, default_value = "5")]
        top: NonZeroUsize,

        /// Ngưỡng % lỗi tối đa cho phép (vượt ngưỡng -> mã thoát 1)
        #[arg(long, default_value = "5.0")]
        max_error_pct: f64,

        /// Định dạng kết xuất
        #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
        format: OutputFormat,
    },
    /// Kiểm tra hợp lệ trực tiếp một danh sách bản ghi tổng hợp từ CLI
    Validate {
        /// Các dòng `<method> <path> <status> <latency_ms>`
        #[arg(required = true)]
        records: Vec<String>,

        /// Định dạng kết xuất
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
}

#[derive(Debug, Error)]
pub enum CliError {
    #[error("lỗi I/O: {0}")]
    Io(#[from] io::Error),
    #[error("mã HTTP ngoài dải hợp lệ [100..=599]: {0}")]
    InvalidStatusCode(u16),
    #[error("dòng dữ liệu không hợp lệ: {0}")]
    InvalidLine(String),
    #[error("không có dòng log hợp lệ nào trong đầu vào")]
    EmptyInput,
    #[error("tỷ lệ lỗi {actual_pct:.2}% vượt ngưỡng SLA {max_pct:.2}%")]
    SlaExceeded { actual_pct: f64, max_pct: f64 },
}

impl CliError {
    pub fn exit_code(&self) -> ExitCode {
        match self {
            CliError::InvalidStatusCode(_) | CliError::InvalidLine(_) => ExitCode::from(2),
            CliError::Io(_) | CliError::EmptyInput | CliError::SlaExceeded { .. } => {
                ExitCode::from(1)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedLogLine {
    pub method: String,
    pub path: String,
    pub status: u16,
    pub latency_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathHit {
    pub path: String,
    pub hits: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditSummary {
    pub total_lines: usize,
    pub skipped_corrupt_lines: usize,
    pub matched_errors: usize,
    pub error_pct: f64,
    pub max_latency_ms: u32,
    pub top_error_paths: Vec<PathHit>,
}

pub fn parse_log_line(raw: &str) -> Result<ParsedLogLine, CliError> {
    let mut parts = raw.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| CliError::InvalidLine("thiếu phương thức HTTP".to_string()))?;
    let path = parts
        .next()
        .ok_or_else(|| CliError::InvalidLine("thiếu đường dẫn".to_string()))?;
    let status_s = parts
        .next()
        .ok_or_else(|| CliError::InvalidLine("thiếu mã trạng thái".to_string()))?;
    let lat_s = parts
        .next()
        .ok_or_else(|| CliError::InvalidLine("thiếu độ trễ ms".to_string()))?;
    if parts.next().is_some() {
        return Err(CliError::InvalidLine(format!(
            "dư trường trong dòng: {raw}"
        )));
    }
    let status = HttpStatusFilter::from_str(status_s)?.get();
    let latency_ms: u32 = lat_s
        .parse()
        .map_err(|_| CliError::InvalidLine(format!("độ trễ không hợp lệ: {lat_s}")))?;
    Ok(ParsedLogLine {
        method: method.to_string(),
        path: path.to_string(),
        status,
        latency_ms,
    })
}

pub fn analyze_reader<R: BufRead>(
    mut reader: R,
    min_status: HttpStatusFilter,
    top: NonZeroUsize,
) -> Result<AuditSummary, CliError> {
    let mut buf = Vec::with_capacity(256);
    let mut total_lines = 0usize;
    let mut skipped_corrupt_lines = 0usize;
    let mut matched_errors = 0usize;
    let mut max_latency_ms = 0u32;
    let mut path_counts: HashMap<String, usize> = HashMap::new();

    loop {
        buf.clear();
        let bytes = reader.read_until(b'\n', &mut buf)?;
        if bytes == 0 {
            break;
        }
        let lossy = String::from_utf8_lossy(&buf);
        let line = lossy.trim();
        if line.is_empty() {
            continue;
        }
        if buf.contains(&0xFF) {
            skipped_corrupt_lines += 1;
            continue;
        }
        match parse_log_line(line) {
            Ok(rec) => {
                total_lines += 1;
                if rec.latency_ms > max_latency_ms {
                    max_latency_ms = rec.latency_ms;
                }
                if rec.status >= min_status.get() {
                    matched_errors += 1;
                    *path_counts.entry(rec.path).or_insert(0) += 1;
                }
            }
            Err(_) => {
                skipped_corrupt_lines += 1;
            }
        }
    }

    if total_lines == 0 && skipped_corrupt_lines == 0 {
        return Err(CliError::EmptyInput);
    }

    let error_pct = if total_lines == 0 {
        0.0
    } else {
        (matched_errors as f64 / total_lines as f64) * 100.0
    };

    let mut top_error_paths: Vec<PathHit> = path_counts
        .into_iter()
        .map(|(path, hits)| PathHit { path, hits })
        .collect();
    top_error_paths.sort_by(|a, b| b.hits.cmp(&a.hits).then_with(|| a.path.cmp(&b.path)));
    top_error_paths.truncate(top.get());

    Ok(AuditSummary {
        total_lines,
        skipped_corrupt_lines,
        matched_errors,
        error_pct,
        max_latency_ms,
        top_error_paths,
    })
}

pub fn render_summary<W: Write>(
    summary: &AuditSummary,
    format: OutputFormat,
    mut out: W,
) -> Result<(), CliError> {
    match format {
        OutputFormat::Json => {
            serde_json::to_writer_pretty(&mut out, summary)
                .map_err(|e| io::Error::other(e.to_string()))?;
            writeln!(out)?;
        }
        OutputFormat::Table => {
            writeln!(
                out,
                "total={} errors={} ({:.2}%) skipped={} max_latency={}ms",
                summary.total_lines,
                summary.matched_errors,
                summary.error_pct,
                summary.skipped_corrupt_lines,
                summary.max_latency_ms
            )?;
            for hit in &summary.top_error_paths {
                writeln!(out, "  {:>5}  {}", hit.hits, hit.path)?;
            }
        }
    }
    Ok(())
}

pub fn execute<R: BufRead, W: Write>(
    cli: Cli,
    stdin_reader: R,
    mut out: W,
) -> Result<(), CliError> {
    match cli.command {
        Command::Inspect {
            input,
            min_status,
            top,
            max_error_pct,
            format,
        } => {
            let summary = match input {
                Some(path) if path.as_os_str() != "-" => {
                    let f = File::open(&path)?;
                    analyze_reader(BufReader::new(f), min_status, top)?
                }
                _ => analyze_reader(stdin_reader, min_status, top)?,
            };
            render_summary(&summary, format, &mut out)?;
            if summary.error_pct > max_error_pct {
                return Err(CliError::SlaExceeded {
                    actual_pct: summary.error_pct,
                    max_pct: max_error_pct,
                });
            }
            Ok(())
        }
        Command::Validate { records, format } => {
            let mut parsed = Vec::with_capacity(records.len());
            for raw in &records {
                parsed.push(parse_log_line(raw)?);
            }
            match format {
                OutputFormat::Json => {
                    serde_json::to_writer_pretty(&mut out, &parsed)
                        .map_err(|e| io::Error::other(e.to_string()))?;
                    writeln!(out)?;
                }
                OutputFormat::Table => {
                    for p in &parsed {
                        writeln!(
                            out,
                            "{} {} {} {}ms",
                            p.method, p.path, p.status, p.latency_ms
                        )?;
                    }
                }
            }
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    let sample = concat!(
        "GET /api/health 200 4\n",
        "POST /api/pay 503 1820\n",
        "GET /api/\"quoted\" 500 910\n",
        "POST /api/pay 200 18\n",
    );
    if std::env::args_os().len() <= 1 {
        let cli = Cli::parse_from([
            "logpulse",
            "inspect",
            "--min-status",
            "500",
            "--max-error-pct",
            "60.0",
            "--format",
            "json",
        ]);
        let mut out = Vec::new();
        if let Err(err) = execute(cli, io::Cursor::new(sample.as_bytes()), &mut out) {
            eprintln!("error: {err}");
            return err.exit_code();
        }
        let _ = io::stdout().write_all(&out);
        return ExitCode::SUCCESS;
    }

    let cli = Cli::parse();
    let stdin = io::stdin();
    let stdout = io::stdout();
    match execute(cli, BufReader::new(stdin.lock()), stdout.lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            err.exit_code()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clap_parses_inspect_defaults() {
        let cli = Cli::try_parse_from(["logpulse", "inspect"]).expect("valid parse");
        match cli.command {
            Command::Inspect {
                input,
                min_status,
                top,
                max_error_pct,
                format,
            } => {
                assert!(input.is_none());
                assert_eq!(min_status.get(), 500);
                assert_eq!(top.get(), 5);
                assert!((max_error_pct - 5.0).abs() < 1e-9);
                assert_eq!(format, OutputFormat::Table);
            }
            _ => panic!("expected Inspect"),
        }
    }

    #[test]
    fn clap_rejects_out_of_range_status() {
        let err = Cli::try_parse_from(["logpulse", "inspect", "--min-status", "999"])
            .expect_err("999 must fail");
        assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
    }

    #[test]
    fn clap_rejects_zero_top() {
        let err = Cli::try_parse_from(["logpulse", "inspect", "--top", "0"])
            .expect_err("0 must fail NonZeroUsize");
        assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
    }

    #[test]
    fn clap_handles_dash_prefixed_filename_after_double_dash_or_flag() {
        let cli = Cli::try_parse_from(["logpulse", "inspect", "--input=-access.log"])
            .expect("flag assignment accepts hyphen file");
        match cli.command {
            Command::Inspect { input, .. } => {
                assert_eq!(input, Some(PathBuf::from("-access.log")));
            }
            _ => panic!("expected Inspect"),
        }
    }

    #[test]
    fn clap_parses_validate_subcommand() {
        let cli =
            Cli::try_parse_from(["logpulse", "validate", "GET /ok 200 5", "POST /err 502 90"])
                .expect("validate parse");
        match cli.command {
            Command::Validate { records, format } => {
                assert_eq!(records.len(), 2);
                assert_eq!(format, OutputFormat::Json);
            }
            _ => panic!("expected Validate"),
        }
    }

    #[test]
    fn parse_line_valid_and_escaped_quotes() {
        let rec = parse_log_line(r#"GET /api/"test" 503 120"#).expect("valid line");
        assert_eq!(rec.method, "GET");
        assert_eq!(rec.path, r#"/api/"test""#);
        assert_eq!(rec.status, 503);
        assert_eq!(rec.latency_ms, 120);
    }

    #[test]
    fn parse_line_rejects_missing_or_extra_fields() {
        assert!(parse_log_line("GET /only_two").is_err());
        assert!(parse_log_line("GET /a 200 10 extra").is_err());
        assert!(parse_log_line("GET /a 99 10").is_err());
        assert!(parse_log_line("GET /a 200 not_a_num").is_err());
    }

    #[test]
    fn analyze_reader_skips_binary_corrupt_bytes_without_panicking() {
        let mut raw = b"GET /ok 200 12\n".to_vec();
        raw.extend_from_slice(b"BROKEN\xffLINE\n");
        raw.extend_from_slice(b"POST /pay 503 800\n");

        let summary = analyze_reader(
            io::Cursor::new(raw),
            HttpStatusFilter::new(500).unwrap(),
            NonZeroUsize::new(3).unwrap(),
        )
        .expect("must not panic on invalid UTF-8");

        assert_eq!(summary.total_lines, 2);
        assert_eq!(summary.skipped_corrupt_lines, 1);
        assert_eq!(summary.matched_errors, 1);
        assert_eq!(summary.max_latency_ms, 800);
    }

    #[test]
    fn analyze_reader_ranks_top_paths_deterministically() {
        let input = "\
GET /a 500 10
GET /b 503 20
GET /c 502 30
GET /b 500 25
GET /a 500 15
GET /ok 200 5
";
        let summary = analyze_reader(
            io::Cursor::new(input.as_bytes()),
            HttpStatusFilter::new(500).unwrap(),
            NonZeroUsize::new(2).unwrap(),
        )
        .unwrap();

        assert_eq!(summary.total_lines, 6);
        assert_eq!(summary.matched_errors, 5);
        assert_eq!(
            summary.top_error_paths,
            vec![
                PathHit {
                    path: "/a".to_string(),
                    hits: 2
                },
                PathHit {
                    path: "/b".to_string(),
                    hits: 2
                },
            ]
        );
    }

    #[test]
    fn analyze_reader_empty_input_returns_empty_error() {
        let err = analyze_reader(
            io::Cursor::new(b"   \n\n"),
            HttpStatusFilter::new(500).unwrap(),
            NonZeroUsize::new(5).unwrap(),
        )
        .unwrap_err();
        assert!(matches!(err, CliError::EmptyInput));
        assert_eq!(err.exit_code(), ExitCode::from(1));
    }

    #[test]
    fn json_render_escapes_special_quotes_validly() {
        let input = "GET /api/\"quoted\" 500 123\n";
        let cli = Cli::try_parse_from([
            "logpulse",
            "inspect",
            "--format",
            "json",
            "--max-error-pct",
            "100",
        ])
        .unwrap();
        let mut out = Vec::new();
        execute(cli, io::Cursor::new(input.as_bytes()), &mut out).unwrap();

        let decoded: AuditSummary = serde_json::from_slice(&out).expect("must be valid JSON");
        assert_eq!(decoded.top_error_paths[0].path, r#"/api/"quoted""#);
    }

    #[test]
    fn table_render_formats_counts_and_top_paths() {
        let input = "GET /boom 503 44\nGET /ok 200 4\n";
        let cli = Cli::try_parse_from([
            "logpulse",
            "inspect",
            "--format",
            "table",
            "--max-error-pct",
            "80",
        ])
        .unwrap();
        let mut out = Vec::new();
        execute(cli, io::Cursor::new(input.as_bytes()), &mut out).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("total=2 errors=1 (50.00%)"));
        assert!(s.contains("/boom"));
    }

    #[test]
    fn execute_enforces_sla_threshold_with_exit_code_1() {
        let input = "GET /boom 503 44\nGET /ok 200 4\n";
        let cli = Cli::try_parse_from([
            "logpulse",
            "inspect",
            "--max-error-pct",
            "10",
            "--format",
            "json",
        ])
        .unwrap();
        let mut out = Vec::new();
        let err = execute(cli, io::Cursor::new(input.as_bytes()), &mut out).unwrap_err();
        assert!(matches!(err, CliError::SlaExceeded { .. }));
        assert_eq!(err.exit_code(), ExitCode::from(1));
        assert!(!out.is_empty());
    }

    #[test]
    fn error_exit_codes_distinguish_usage_and_runtime() {
        assert_eq!(
            CliError::InvalidStatusCode(700).exit_code(),
            ExitCode::from(2)
        );
        assert_eq!(
            CliError::InvalidLine("bad".into()).exit_code(),
            ExitCode::from(2)
        );
        assert_eq!(
            CliError::Io(io::Error::from(io::ErrorKind::NotFound)).exit_code(),
            ExitCode::from(1)
        );
    }

    #[test]
    fn validate_subcommand_outputs_json_array() {
        let cli = Cli::try_parse_from(["logpulse", "validate", "PUT /item 201 11"]).unwrap();
        let mut out = Vec::new();
        execute(cli, io::Cursor::new(b""), &mut out).unwrap();
        let items: Vec<ParsedLogLine> = serde_json::from_slice(&out).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].method, "PUT");
        assert_eq!(items[0].status, 201);
    }

    #[test]
    fn validate_subcommand_rejects_bad_record_with_exit_2() {
        let cli = Cli::try_parse_from(["logpulse", "validate", "BAD RECORD"]).unwrap();
        let mut out = Vec::new();
        let err = execute(cli, io::Cursor::new(b""), &mut out).unwrap_err();
        assert_eq!(err.exit_code(), ExitCode::from(2));
    }

    #[test]
    fn validate_subcommand_table_mode() {
        let cli = Cli::try_parse_from([
            "logpulse",
            "validate",
            "--format",
            "table",
            "DELETE /v1/x 204 7",
        ])
        .unwrap();
        let mut out = Vec::new();
        execute(cli, io::Cursor::new(b""), &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap().trim(),
            "DELETE /v1/x 204 7ms"
        );
    }

    #[test]
    fn missing_file_returns_io_error_exit_1() {
        let cli = Cli::try_parse_from([
            "logpulse",
            "inspect",
            "--input",
            "/nonexistent/logpulse_missing_path.log",
        ])
        .unwrap();
        let mut out = Vec::new();
        let err = execute(cli, io::Cursor::new(b""), &mut out).unwrap_err();
        assert!(matches!(err, CliError::Io(_)));
        assert_eq!(err.exit_code(), ExitCode::from(1));
    }

    #[test]
    fn help_flag_terminates_cleanly_as_display_help() {
        let err =
            Cli::try_parse_from(["logpulse", "--help"]).expect_err("help exits via DisplayHelp");
        assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp);
    }

    #[test]
    fn inspect_with_min_status_below_default_captures_4xx() {
        let input = "GET /nf 404 9\nGET /ok 200 3\n";
        let cli = Cli::try_parse_from([
            "logpulse",
            "inspect",
            "--min-status",
            "400",
            "--max-error-pct",
            "60",
        ])
        .unwrap();
        let mut out = Vec::new();
        execute(cli, io::Cursor::new(input.as_bytes()), &mut out).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("total=2 errors=1 (50.00%)"));
    }

    #[test]
    fn status_filter_boundary_100_and_599() {
        assert_eq!(HttpStatusFilter::new(100).unwrap().get(), 100);
        assert_eq!(HttpStatusFilter::new(599).unwrap().get(), 599);
        assert!(HttpStatusFilter::new(99).is_err());
        assert!(HttpStatusFilter::new(600).is_err());
    }
}
