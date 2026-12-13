#![forbid(unsafe_code)]

//! Chương 08: Vòng đời dữ liệu (Lifetimes), Mô hình tư duy và Tham chiếu an toàn.
//!
//! Crate thực hành kiến trúc Zero-Copy Config & Telemetry Parser:
//! - Tham số vòng đời rõ ràng (`'a`, `'b`), quan hệ bao hàm (`'long: 'short`).
//! - Ba quy tắc lược bỏ vòng đời (Elision) so với vòng đời tách rời (`&self` vs `'a`).
//! - Bộ quét trạng thái `ConfigScanner<'a>` (`Iterator`) trả về các lát cắt `'a` song song.
//! - Tính bất biến (invariance) của `&mut &'a str`, `'static` và kiểm chứng 0 cấp phát Heap phụ.

use std::fmt;

/// Chuỗi hằng tĩnh nằm trong phân vùng `.rodata` với vòng đời `'static`.
pub const DEFAULT_FALLBACK_ENDPOINT: &str = "127.0.0.1";

/// Thông điệp chứng nhận tĩnh có vòng đời `'static` suốt thời gian chạy chương trình.
pub const CERTIFIED_BANNER: &str = "PHẦN MỀM ĐÃ ĐƯỢC CHỨNG NHẬN AN TOÀN TUYỆT ĐỐI";

/// So sánh hai lát cắt chuỗi và trả về lát cắt có độ dài byte lớn hơn (hoặc bằng).
/// Ký hiệu `<'a>` tuyên bố vòng đời kết quả bằng phần giao nhau của `x` và `y`.
pub fn pick_longer_message<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() >= y.len() { x } else { y }
}

/// Loại bỏ tiền tố `prefix` (nếu khớp) và khoảng trắng đầu dòng từ `line`.
/// Vòng đời của `prefix` hoàn toàn tách biệt với `'a`, nên `prefix` có thể bị hủy sớm.
pub fn strip_tag<'a>(line: &'a str, prefix: &str) -> &'a str {
    line.strip_prefix(prefix).unwrap_or(line).trim_start()
}

/// Chọn lát cắt dài hơn khi biết chắc `'long` sống ít nhất bằng `'short` (`'long: 'short`).
pub fn select_longer_with_outlives<'short, 'long: 'short>(
    short_ref: &'short str,
    long_ref: &'long str,
) -> &'short str {
    if short_ref.len() >= long_ref.len() {
        short_ref
    } else {
        long_ref
    }
}

/// Ghi đè `*slot` bằng `candidate` nếu `candidate` dài hơn theo số byte.
/// Tham số `&mut &'a str` bất biến theo `'a`, ngăn việc gán tham chiếu ngắn hạn vào ô `'static`.
pub fn replace_if_longer<'a>(slot: &mut &'a str, candidate: &'a str) -> bool {
    if candidate.len() > slot.len() {
        *slot = candidate;
        true
    } else {
        false
    }
}

/// Kiểm tra bằng địa chỉ bộ nhớ thực tế xem `needle` có phải là lát cắt mượn trực tiếp
/// bên trong vùng nhớ của `haystack` (zero-copy) hay không.
pub fn is_borrowed_from(haystack: &str, needle: &str) -> bool {
    let h_start = haystack.as_ptr().addr();
    let h_end = h_start + haystack.len();
    let n_start = needle.as_ptr().addr();
    let n_end = n_start + needle.len();
    (h_start..=h_end).contains(&n_start) && (h_start..=h_end).contains(&n_end)
}

/// Một cặp `key = value` được cắt zero-copy trực tiếp từ bộ đệm cấu hình nguồn `'a`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfigEntry<'a> {
    pub line_no: usize,
    pub key: &'a str,
    pub value: &'a str,
}

/// Lỗi phân tích cấu hình. Thiết kế kiểu sở hữu / `&'static str` (`ConfigError: 'static`)
/// giúp truyền lỗi vượt ra khỏi phạm vi sống của chuỗi đầu vào một cách thuận tiện.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    EmptyInput,
    MissingEquals { line_no: usize },
    EmptyKey { line_no: usize },
    EmptyValue { line_no: usize, key: &'static str },
    DuplicateKey { line_no: usize, key: &'static str },
    UnknownKey { line_no: usize, key: String },
    InvalidNumber { line_no: usize, key: &'static str },
    MissingRequiredField(&'static str),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "nguồn cấu hình trống hoặc chỉ chứa ghi chú"),
            Self::MissingEquals { line_no } => {
                write!(f, "dòng {line_no}: thiếu dấu '=' phân tách khóa và giá trị")
            }
            Self::EmptyKey { line_no } => write!(f, "dòng {line_no}: tên khóa bị bỏ trống"),
            Self::EmptyValue { line_no, key } => {
                write!(f, "dòng {line_no}: giá trị của '{key}' không được rỗng")
            }
            Self::DuplicateKey { line_no, key } => {
                write!(f, "dòng {line_no}: khóa '{key}' bị khai báo trùng lặp")
            }
            Self::UnknownKey { line_no, key } => {
                write!(f, "dòng {line_no}: khóa '{key}' không thuộc lược đồ hợp lệ")
            }
            Self::InvalidNumber { line_no, key } => {
                write!(f, "dòng {line_no}: giá trị số cho '{key}' không hợp lệ")
            }
            Self::MissingRequiredField(field) => {
                write!(f, "thiếu trường cấu hình bắt buộc '{field}'")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// Bộ quét từng dòng zero-copy giữ lát cắt còn lại `remaining: &'a str`.
/// Phương thức `next_entry(&mut self)` trả về `ConfigEntry<'a>` gắn với nguồn `'a`
/// thay vì gắn vào thời gian mượn `&mut self`.
#[derive(Debug, Clone)]
pub struct ConfigScanner<'a> {
    remaining: &'a str,
    next_line: usize,
}

impl<'a> ConfigScanner<'a> {
    /// Khởi tạo bộ quét bắt đầu từ dòng 1 trên lát cắt nguồn `source`.
    pub fn new(source: &'a str) -> Self {
        Self {
            remaining: source,
            next_line: 0,
        }
    }

    /// Trả về phần nguồn chưa quét, gắn vào vòng đời mượn `&self` (Quy tắc Elision 3).
    pub fn remaining(&self) -> &str {
        self.remaining
    }

    /// Trả về phần nguồn chưa quét với vòng đời gốc `'a` (sống độc lập với `self`).
    pub fn remaining_source(&self) -> &'a str {
        self.remaining
    }

    /// Đọc mục `key = value` hợp lệ kế tiếp, bỏ qua dòng trống và dòng chú thích `#`.
    pub fn next_entry(&mut self) -> Option<Result<ConfigEntry<'a>, ConfigError>> {
        loop {
            if self.remaining.is_empty() {
                return None;
            }
            self.next_line += 1;
            let line_no = self.next_line;

            let (raw_line, rest) = match self.remaining.split_once('\n') {
                Some((head, tail)) => (head.strip_suffix('\r').unwrap_or(head), tail),
                None => (
                    self.remaining.strip_suffix('\r').unwrap_or(self.remaining),
                    "",
                ),
            };
            self.remaining = rest;

            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((raw_key, raw_val)) = trimmed.split_once('=') else {
                return Some(Err(ConfigError::MissingEquals { line_no }));
            };
            let key = raw_key.trim();
            if key.is_empty() {
                return Some(Err(ConfigError::EmptyKey { line_no }));
            }
            let value = raw_val.trim();
            return Some(Ok(ConfigEntry {
                line_no,
                key,
                value,
            }));
        }
    }

    /// Gom toàn bộ các mục trong `source` thành danh sách các lát cắt zero-copy `'a`.
    pub fn collect_entries(source: &'a str) -> Result<Vec<ConfigEntry<'a>>, ConfigError> {
        Self::new(source).collect()
    }
}

impl<'a> Iterator for ConfigScanner<'a> {
    type Item = Result<ConfigEntry<'a>, ConfigError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_entry()
    }
}

/// Tìm giá trị đầu tiên khớp `target_key` trong danh sách `entries`.
/// Lát cắt trả về mang vòng đời `'doc` của tài liệu gốc, độc lập với mượn `entries` và `target_key`.
pub fn lookup_entry_value<'doc>(
    entries: &[ConfigEntry<'doc>],
    target_key: &str,
) -> Option<&'doc str> {
    entries
        .iter()
        .find(|entry| entry.key == target_key)
        .map(|entry| entry.value)
}

fn check_unique_nonempty<T>(
    slot: &Option<T>,
    entry: ConfigEntry<'_>,
    field: &'static str,
) -> Result<(), ConfigError> {
    if slot.is_some() {
        return Err(ConfigError::DuplicateKey {
            line_no: entry.line_no,
            key: field,
        });
    }
    if entry.value.is_empty() {
        return Err(ConfigError::EmptyValue {
            line_no: entry.line_no,
            key: field,
        });
    }
    Ok(())
}

fn assign_unique_str<'a>(
    slot: &mut Option<&'a str>,
    entry: ConfigEntry<'a>,
    field: &'static str,
) -> Result<(), ConfigError> {
    check_unique_nonempty(slot, entry, field)?;
    *slot = Some(entry.value);
    Ok(())
}

/// Cấu hình hệ thống zero-copy mượn trực tiếp các trường chuỗi từ bộ đệm nguồn `'a`.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemConfig<'a> {
    pub app_name: &'a str,
    pub env: &'a str,
    pub endpoint: &'a str,
    pub port: u16,
    pub monthly_fee: f64,
}

impl<'a> SystemConfig<'a> {
    /// Phân tích văn bản cấu hình thành `SystemConfig<'a>` với 0 byte sao chép chuỗi lên Heap.
    pub fn parse(raw: &'a str) -> Result<Self, ConfigError> {
        let mut app_name: Option<&'a str> = None;
        let mut env: Option<&'a str> = None;
        let mut endpoint: Option<&'a str> = None;
        let mut port: Option<u16> = None;
        let mut monthly_fee: Option<f64> = None;
        let mut seen = 0usize;

        for item in ConfigScanner::new(raw) {
            let entry = item?;
            seen += 1;
            match entry.key {
                "app_name" => assign_unique_str(&mut app_name, entry, "app_name")?,
                "env" => assign_unique_str(&mut env, entry, "env")?,
                "endpoint" => assign_unique_str(&mut endpoint, entry, "endpoint")?,
                "port" => {
                    check_unique_nonempty(&port, entry, "port")?;
                    let parsed: u16 =
                        entry
                            .value
                            .parse()
                            .map_err(|_| ConfigError::InvalidNumber {
                                line_no: entry.line_no,
                                key: "port",
                            })?;
                    if parsed == 0 {
                        return Err(ConfigError::InvalidNumber {
                            line_no: entry.line_no,
                            key: "port",
                        });
                    }
                    port = Some(parsed);
                }
                "monthly_fee" => {
                    check_unique_nonempty(&monthly_fee, entry, "monthly_fee")?;
                    let parsed: f64 =
                        entry
                            .value
                            .parse()
                            .map_err(|_| ConfigError::InvalidNumber {
                                line_no: entry.line_no,
                                key: "monthly_fee",
                            })?;
                    if !parsed.is_finite() || parsed < 0.0 {
                        return Err(ConfigError::InvalidNumber {
                            line_no: entry.line_no,
                            key: "monthly_fee",
                        });
                    }
                    monthly_fee = Some(parsed);
                }
                other => {
                    return Err(ConfigError::UnknownKey {
                        line_no: entry.line_no,
                        key: other.to_string(),
                    });
                }
            }
        }

        if seen == 0 {
            return Err(ConfigError::EmptyInput);
        }

        Ok(Self {
            app_name: app_name.ok_or(ConfigError::MissingRequiredField("app_name"))?,
            env: env.ok_or(ConfigError::MissingRequiredField("env"))?,
            endpoint: endpoint.ok_or(ConfigError::MissingRequiredField("endpoint"))?,
            port: port.ok_or(ConfigError::MissingRequiredField("port"))?,
            monthly_fee: monthly_fee.ok_or(ConfigError::MissingRequiredField("monthly_fee"))?,
        })
    }

    /// Đọc tên ứng dụng theo Quy tắc Elision 3: vòng đời trả về gắn với `&self`.
    pub fn name(&self) -> &str {
        self.app_name
    }

    /// Trả về tên ứng dụng mang vòng đời gốc `'a` (tách rời khỏi thời gian sống của `self`).
    pub fn app_name_detached(&self) -> &'a str {
        self.app_name
    }

    /// Trả về nhãn dài hơn giữa `app_name` và `endpoint` dùng `pick_longer_message`.
    pub fn longest_label(&self) -> &str {
        pick_longer_message(self.app_name, self.endpoint)
    }

    /// Định dạng chuỗi tóm tắt thông số vận hành.
    pub fn format_summary(&self) -> String {
        format!(
            "Ứng dụng '{}' [{}] @ {}:{} | Phí: {:.2} USD/tháng",
            self.app_name, self.env, self.endpoint, self.port, self.monthly_fee
        )
    }
}

fn main() {
    println!("==================================================================");
    println!("  CHƯƠNG 08 — ZERO-COPY CONFIG PARSER & LIFETIMES TRONG RUST 2024 ");
    println!("==================================================================");

    // 1. Giao vùng vòng đời qua hàm nhận 2 tham chiếu
    let msg_a = String::from("Hệ thống khởi động an toàn tuyệt đối");
    let msg_b = String::from("Cảnh báo bộ nhớ");
    let chosen = pick_longer_message(&msg_a, &msg_b);
    println!("\n1) pick_longer_message: '{chosen}'");

    // 2. Tách biệt vòng đời đầu vào độc lập ('a vs '_) & quan hệ 'long: 'short
    let raw_line = String::from("TAG::   telemetry-node-01");
    let stripped = {
        let ephemeral_prefix = String::from("TAG::");
        strip_tag(&raw_line, &ephemeral_prefix)
    }; // ephemeral_prefix đã Drop tại đây, nhưng `stripped` vẫn hợp lệ!
    let best_endpoint = select_longer_with_outlives(stripped, DEFAULT_FALLBACK_ENDPOINT);
    println!("2) strip_tag + outlives: stripped='{stripped}', selected='{best_endpoint}'");

    // 3. Phân tích cấu hình Zero-Copy & chứng minh bằng địa chỉ bộ nhớ
    let config_doc = String::from(
        "# Cấu hình cụm dịch vụ RustCloud\n\
         app_name = RustCloud-Gateway\n\
         env = production\n\
         endpoint = gateway.internal\n\
         port = 8443\n\
         monthly_fee = 49.99\n",
    );

    let scanner = ConfigScanner::new(&config_doc);
    let preview = scanner.remaining();
    println!("\n3) ConfigScanner trước khi quét: {} byte", preview.len());
    let entries = ConfigScanner::collect_entries(&config_doc).expect("entries hợp lệ");
    let found_env = {
        let query = String::from("env");
        lookup_entry_value(&entries, &query)
    };
    println!("   Tra cứu env độc lập với query tạm: {:?}", found_env);

    // Chứng minh detached lifetime 'a sống dài hơn bản thân struct
    let parsed_cfg = SystemConfig::parse(&config_doc).expect("cấu hình hợp lệ");
    assert!(is_borrowed_from(&config_doc, parsed_cfg.app_name));
    assert!(is_borrowed_from(&config_doc, parsed_cfg.endpoint));
    println!("4) {}", parsed_cfg.format_summary());
    println!(
        "   name()='{}', longest_label()='{}'",
        parsed_cfg.name(),
        parsed_cfg.longest_label()
    );
    let detached_app = parsed_cfg.app_name_detached();
    let tail_after_first = {
        let mut s = ConfigScanner::new(&config_doc);
        let _ = s.next_entry();
        s.remaining_source()
    };
    let _ = parsed_cfg.app_name;
    println!(
        "   Khi hết NLL của parsed_cfg, app_name_detached vẫn sống: '{detached_app}' ({}B đuôi quét)",
        tail_after_first.len()
    );

    // 5. Tính bất biến của &mut &'a str và vòng đời 'static
    let mut longest_slot = DEFAULT_FALLBACK_ENDPOINT;
    let updated = replace_if_longer(&mut longest_slot, detached_app);
    println!("\n5) replace_if_longer -> updated={updated}, slot='{longest_slot}'");
    println!("   Chứng nhận 'static: '{CERTIFIED_BANNER}'");
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_DOC: &str = "\
# Production Cluster Config
app_name = RustCloudServer
env = staging
endpoint = api.rustcloud.local
port = 8080
monthly_fee = 49.99
";

    #[test]
    fn test_01_pick_longer_message_selects_longer_or_first_on_tie() {
        let a = String::from("Rust 2024");
        let b = String::from("Borrow Checker");
        assert_eq!(pick_longer_message(&a, &b), "Borrow Checker");
        assert_eq!(pick_longer_message("abcd", "wxyz"), "abcd");
    }

    #[test]
    fn test_02_pick_longer_message_respects_nested_intersection_scope() {
        let outer = String::from("outer-long-message");
        let inner_len = {
            let inner = String::from("short");
            let res = pick_longer_message(&outer, &inner);
            assert!(is_borrowed_from(&outer, res));
            res.len()
        };
        assert_eq!(inner_len, outer.len());
    }

    #[test]
    fn test_03_strip_tag_decouples_prefix_lifetime_from_line() {
        let line = String::from("ERR::   timeout reached");
        let cleaned = {
            let temp_prefix = String::from("ERR::");
            strip_tag(&line, &temp_prefix)
        };
        assert_eq!(cleaned, "timeout reached");
        assert!(is_borrowed_from(&line, cleaned));
    }

    #[test]
    fn test_04_strip_tag_returns_trimmed_line_when_prefix_absent() {
        let line = String::from("   plain-message");
        assert_eq!(strip_tag(&line, "WARN:"), "plain-message");
    }

    #[test]
    fn test_05_select_longer_with_outlives_accepts_static_and_local() {
        let local = String::from("local-node");
        let chosen_long = select_longer_with_outlives(&local, "very-long-static-fallback-host");
        assert_eq!(chosen_long, "very-long-static-fallback-host");

        let chosen_short = select_longer_with_outlives(&local, "127.0.0.1");
        assert_eq!(chosen_short, "local-node");
    }

    #[test]
    fn test_06_replace_if_longer_updates_only_when_strictly_longer() {
        let a = String::from("alpha");
        let b = String::from("omega");
        let c = String::from("telemetry-gateway");
        let mut slot: &str = &a;
        assert!(!replace_if_longer(&mut slot, &b));
        assert_eq!(slot, "alpha");
        assert!(replace_if_longer(&mut slot, &c));
        assert_eq!(slot, "telemetry-gateway");
    }

    #[test]
    fn test_07_is_borrowed_from_detects_zero_copy_vs_separate_allocation() {
        let source = String::from("AppName: RustCloudServer");
        let slice = &source[9..24];
        let copy = slice.to_string();
        assert!(is_borrowed_from(&source, slice));
        assert!(!is_borrowed_from(&source, &copy));
        assert!(!is_borrowed_from(&source, "RustCloudServer"));
    }

    #[test]
    fn test_08_scanner_skips_comments_blank_lines_and_handles_crlf() {
        let doc = "\r\n# header\r\n   \r\napp_name = NodeA\r\n# mid\r\nport = 9000";
        let entries = ConfigScanner::collect_entries(doc).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].line_no, 4);
        assert_eq!(entries[0].key, "app_name");
        assert_eq!(entries[0].value, "NodeA");
        assert_eq!(entries[1].line_no, 6);
        assert_eq!(entries[1].key, "port");
        assert_eq!(entries[1].value, "9000");
        assert!(is_borrowed_from(doc, entries[0].value));
    }

    #[test]
    fn test_09_scanner_yields_independent_slices_across_mutable_next_calls() {
        let doc = "k1 = v1\nk2 = v2\n";
        let mut scanner = ConfigScanner::new(doc);
        let first = scanner.next_entry().unwrap().unwrap();
        assert_eq!(scanner.remaining(), "k2 = v2\n");
        let second = scanner.next_entry().unwrap().unwrap();
        // Cả `first` và `second` đồng thời còn sống dù `scanner` đã bị mượn &mut ở bước 2!
        assert_eq!(first.key, "k1");
        assert_eq!(second.value, "v2");
        assert!(scanner.next_entry().is_none());
    }

    #[test]
    fn test_10_scanner_remaining_source_outlives_dropped_scanner() {
        let doc = String::from("a = 1\nb = 2\nc = 3\n");
        let tail = {
            let mut scanner = ConfigScanner::new(&doc);
            let _ = scanner.next_entry();
            scanner.remaining_source()
        };
        assert_eq!(tail, "b = 2\nc = 3\n");
        assert!(is_borrowed_from(&doc, tail));
    }

    #[test]
    fn test_11_lookup_entry_value_decouples_query_and_slice_borrows() {
        let doc = String::from("app_name = ServiceX\nenv = prod\n");
        let found = {
            let entries = ConfigScanner::collect_entries(&doc).unwrap();
            let query = String::from("env");
            lookup_entry_value(&entries, &query)
        };
        assert_eq!(found, Some("prod"));
        assert!(is_borrowed_from(&doc, found.unwrap()));
    }

    #[test]
    fn test_12_system_config_parse_valid_zero_copy() {
        let doc = SAMPLE_DOC.to_string();
        let cfg = SystemConfig::parse(&doc).unwrap();
        assert_eq!(cfg.name(), "RustCloudServer");
        assert_eq!(cfg.env, "staging");
        assert_eq!(cfg.endpoint, "api.rustcloud.local");
        assert_eq!(cfg.port, 8080);
        assert!((cfg.monthly_fee - 49.99).abs() < 1e-9);
        assert_eq!(cfg.longest_label(), "api.rustcloud.local");
        assert!(is_borrowed_from(&doc, cfg.app_name));
        assert!(is_borrowed_from(&doc, cfg.env));
        assert!(is_borrowed_from(&doc, cfg.endpoint));
    }

    #[test]
    fn test_13_system_config_detached_field_outlives_config_struct() {
        let doc = SAMPLE_DOC.to_string();
        let detached = {
            let cfg = SystemConfig::parse(&doc).unwrap();
            cfg.app_name_detached()
        };
        assert_eq!(detached, "RustCloudServer");
        assert!(is_borrowed_from(&doc, detached));
    }

    #[test]
    fn test_14_system_config_supports_utf8_vietnamese_values() {
        let doc = "app_name = Máy chủ Việt Nam 🦀\nenv = thử-nghiệm\nendpoint = vn.local\nport = 443\nmonthly_fee = 0.0";
        let cfg = SystemConfig::parse(doc).unwrap();
        assert_eq!(cfg.app_name, "Máy chủ Việt Nam 🦀");
        assert_eq!(cfg.env, "thử-nghiệm");
        assert!(cfg.format_summary().contains("Máy chủ Việt Nam 🦀"));
        assert!(is_borrowed_from(doc, cfg.app_name));
    }

    #[test]
    fn test_15_parse_rejects_empty_or_comments_only_input() {
        assert_eq!(SystemConfig::parse(""), Err(ConfigError::EmptyInput));
        assert_eq!(
            SystemConfig::parse("# only comments\n   \n"),
            Err(ConfigError::EmptyInput)
        );
    }

    #[test]
    fn test_16_parse_rejects_missing_equals_and_empty_key() {
        let err1 = SystemConfig::parse("app_name RustCloud\n").unwrap_err();
        assert_eq!(err1, ConfigError::MissingEquals { line_no: 1 });

        let err2 = SystemConfig::parse("   = value\n").unwrap_err();
        assert_eq!(err2, ConfigError::EmptyKey { line_no: 1 });
    }

    #[test]
    fn test_17_parse_rejects_empty_value_for_known_fields() {
        let err = SystemConfig::parse("app_name = \nenv = prod\n").unwrap_err();
        assert_eq!(
            err,
            ConfigError::EmptyValue {
                line_no: 1,
                key: "app_name"
            }
        );
    }

    #[test]
    fn test_18_parse_rejects_duplicate_and_unknown_keys() {
        let dup = SystemConfig::parse("env = dev\nenv = prod\n").unwrap_err();
        assert_eq!(
            dup,
            ConfigError::DuplicateKey {
                line_no: 2,
                key: "env"
            }
        );

        let unk = SystemConfig::parse("app_name = X\nsecret_token = abc\n").unwrap_err();
        assert_eq!(
            unk,
            ConfigError::UnknownKey {
                line_no: 2,
                key: "secret_token".to_string()
            }
        );
    }

    #[test]
    fn test_19_parse_rejects_invalid_port_and_monthly_fee() {
        let zero_port =
            "app_name = A\nenv = dev\nendpoint = x\nport = 0\nmonthly_fee = 10.0".to_string();
        assert_eq!(
            SystemConfig::parse(&zero_port),
            Err(ConfigError::InvalidNumber {
                line_no: 4,
                key: "port"
            })
        );

        let neg_fee =
            "app_name = A\nenv = dev\nendpoint = x\nport = 80\nmonthly_fee = -1.5".to_string();
        assert_eq!(
            SystemConfig::parse(&neg_fee),
            Err(ConfigError::InvalidNumber {
                line_no: 5,
                key: "monthly_fee"
            })
        );

        let nan_fee =
            "app_name = A\nenv = dev\nendpoint = x\nport = 80\nmonthly_fee = NaN".to_string();
        assert_eq!(
            SystemConfig::parse(&nan_fee),
            Err(ConfigError::InvalidNumber {
                line_no: 5,
                key: "monthly_fee"
            })
        );
    }

    #[test]
    fn test_20_parse_reports_missing_required_fields() {
        let partial = "app_name = A\nenv = dev\nendpoint = localhost\nport = 8080\n";
        assert_eq!(
            SystemConfig::parse(partial),
            Err(ConfigError::MissingRequiredField("monthly_fee"))
        );
    }

    #[test]
    fn test_21_config_error_is_static_and_implements_std_error() {
        fn assert_static_error<E: std::error::Error + 'static>(e: &E) -> String {
            e.to_string()
        }
        let err = SystemConfig::parse("bad_line").unwrap_err();
        let msg = assert_static_error(&err);
        assert!(msg.contains("dòng 1"));
    }

    #[test]
    fn test_22_static_constants_coerce_to_local_lifetimes() {
        let local = String::from("node");
        // &'static str có thể tự thu hẹp (covariant) về vòng đời cục bộ của `local`
        let res = pick_longer_message(CERTIFIED_BANNER, &local);
        assert_eq!(res, CERTIFIED_BANNER);
        assert_eq!(DEFAULT_FALLBACK_ENDPOINT, "127.0.0.1");
    }
}
