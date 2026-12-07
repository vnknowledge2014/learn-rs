#![forbid(unsafe_code)]

//! # Chương 118 — Xây Dựng OpenSEO Từ Đầu (`ch118`)
//!
//! Mô hình kiến trúc clean-room chưng cất từ `every-app/open-seo` v0.1.34
//! (`67c22388ece0ed8a7cdc0ea99120875263459a53`) và đối chiếu Rust phụ
//! `TahaHachana/OpenSEO` (`dc68a977c781ebcc1d068d8a2b9f793e9db3e8cf`) bằng
//! 100% Rust 2024 thuần `std` theo kiến trúc Lõi Thuần Hàm / Vỏ Mệnh Lệnh:
//! - Bước 1: `SafePublicUrl` chống SSRF từng hop, chuẩn hóa URL, phạm vi credential,
//!   `robots.txt` RFC 9309 và bộ phân tích sitemap XML đệ quy có giới hạn.
//! - Bước 2: Bộ tách HTML không DOM một lượt (`Iterator::fold`) và `SourceMap`
//!   ánh xạ dòng/cột ký tự UTF-8.
//! - Bước 3: Đại số `AuditIssueType` (37 biến thể = 33 + 4), vị nhóm giao hoán `AuditReport`
//!   và `RenderDiff` đối chiếu HTML thô vs DOM đã chạy JavaScript.
//! - Bước 4: Bộ phân tích đồ thị `SiteGraph` thuần túy (trùng lặp, chuỗi & chu trình
//!   redirect có đầu/không đầu, liên kết nội bộ gãy, trang mồ côi).
//! - Bước 5: Máy trạng thái `FrontierState` (chống đói sitemap) & `ThrottleState` 429.
//! - Bước 6: So khớp thương hiệu GEO giữ nguyên offset (`ai_mention_spans`) và
//!   vị nhóm `NullableSum` cho `compute_share_of_voice`.
//! - Bước 7: Bộ định tuyến MCP JSON-RPC định kiểu, trình kết xuất Markdown/HTML,
//!   kiểm toán 8 trang tổng hợp qua `MockSiteFixture` và 48 bài kiểm thử đơn vị.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

// ============================================================================
// NỀN TẢNG TẤT ĐỊNH & CẤU TRÚC ĐẠI SỐ CHUNG
// ============================================================================

/// Đồng hồ ảo tất định tính bằng mili-giây, thay cho đồng hồ tường.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualClock {
    now_ms: u64,
}

impl VirtualClock {
    /// Tạo đồng hồ ảo bắt đầu tại mốc `start_ms`.
    pub const fn new(start_ms: u64) -> Self {
        Self { now_ms: start_ms }
    }

    /// Trả về thời điểm hiện tại theo mili-giây.
    pub const fn now_ms(self) -> u64 {
        self.now_ms
    }

    /// Tịnh tiến đồng hồ thêm `delta_ms` mili-giây.
    pub fn advance(&mut self, delta_ms: u64) {
        self.now_ms = self.now_ms.saturating_add(delta_ms);
    }
}

/// Hàm băm FNV-1a 64-bit tất định đa nền tảng dùng để đối chiếu nội dung trang.
pub fn fnv1a_hex(input: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Giao ước vị nhóm (Monoid): có phần tử đơn vị `empty` và phép ghép kết hợp `combine`.
pub trait Monoid: Sized + Eq {
    /// Phần tử đơn vị sao cho `empty.combine(x) == x` và `x.combine(empty) == x`.
    fn empty() -> Self;
    /// Phép ghép đóng kín có tính kết hợp.
    fn combine(&self, other: &Self) -> Self;
}

/// Gấp một dãy phần tử thỏa `Monoid` từ trái sang phải.
pub fn fold_monoid<M: Monoid>(items: impl IntoIterator<Item = M>) -> M {
    items
        .into_iter()
        .fold(M::empty(), |acc, item| acc.combine(&item))
}

// ============================================================================
// BƯỚC 1: SAFEPUBLICURL CHỐNG SSRF TỪNG HOP, ROBOTS.TXT & SITEMAP XML ĐỆ QUY
// ============================================================================

/// Giới hạn kích thước `robots.txt` theo RFC 9309 (500 KiB).
pub const MAX_ROBOTS_TXT_BYTES: usize = 500 * 1024;
/// Tên tác tử mặc định của OpenSEO dùng để ưu tiên nhóm trong `robots.txt`.
pub const CRAWL_USER_AGENT: &str = "OpenSEO-Audit";
/// Số hop chuyển hướng tối đa khi dò URL gốc hoặc discovery.
pub const MAX_DISCOVERY_REDIRECT_HOPS: usize = 5;
/// Độ sâu tối đa khi mở đệ quy `<sitemapindex>`.
pub const MAX_SITEMAP_DEPTH: usize = 3;
/// Số tài liệu sitemap tối đa được tải trong một lượt discovery.
pub const MAX_SITEMAP_DOCS: usize = 300;
/// Kích thước tối đa một shard XML sitemap (10 MiB).
pub const MAX_SITEMAP_BYTES: usize = 10 * 1024 * 1024;

const BLOCKED_HOSTS: &[&str] = &[
    "localhost",
    "metadata.google.internal",
    "metadata",
    "169.254.169.254",
    "100.100.100.200",
];

const BLOCKED_HOST_SUFFIXES: &[&str] = &[
    ".localhost",
    ".local",
    ".localdomain",
    ".internal",
    ".home.arpa",
];

const TRACKING_PARAMS: &[&str] = &[
    "_pos", "_sid", "_ss", "_kx", "srsltid", "fbclid", "gclid", "gbraid", "wbraid", "dclid",
    "msclkid", "mc_cid", "mc_eid",
];

const NON_DOCUMENT_EXTENSIONS: &[&str] = &[
    ".jpg", ".jpeg", ".png", ".gif", ".webp", ".avif", ".svg", ".ico", ".bmp", ".tif", ".tiff",
    ".heic", ".woff", ".woff2", ".ttf", ".otf", ".eot", ".mp4", ".webm", ".m4v", ".mov", ".avi",
    ".mp3", ".wav", ".ogg", ".m4a", ".flac", ".css", ".js", ".mjs", ".json", ".xml", ".txt",
    ".map", ".zip", ".gz", ".tgz", ".tar", ".rar", ".7z", ".dmg", ".exe", ".pdf",
];

/// Thành phần đã phân tích của một URL HTTP(S).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUrl {
    /// Giao thức viết thường (`http` hoặc `https`).
    pub scheme: String,
    /// Tên máy chủ đã chuẩn hóa (viết thường, bỏ ngoặc IPv6 và dấu chấm cuối).
    pub host: String,
    /// Cổng tường minh nếu khác mặc định hoặc được khai báo rõ.
    pub port: Option<u16>,
    /// Đường dẫn bắt đầu bằng `/`, luôn giữ nguyên dấu `/` cuối nếu có.
    pub path: String,
    /// Chuỗi truy vấn (không gồm `?`), đã sắp xếp tham số theo thứ tự từ điển.
    pub query: String,
}

impl ParsedUrl {
    /// Cổng hiệu dụng theo giao thức (80 cho HTTP, 443 cho HTTPS).
    pub fn effective_port(&self) -> u16 {
        self.port
            .unwrap_or(if self.scheme == "https" { 443 } else { 80 })
    }

    /// Chuỗi origin dạng `scheme://host[:port]`.
    pub fn origin(&self) -> String {
        let host_fmt = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        match self.port {
            Some(p)
                if !((self.scheme == "http" && p == 80)
                    || (self.scheme == "https" && p == 443)) =>
            {
                format!("{}://{host_fmt}:{p}", self.scheme)
            }
            _ => format!("{}://{host_fmt}", self.scheme),
        }
    }

    /// Ghép lại URL hoàn chỉnh (giữ nguyên `/` cuối, bỏ `#fragment`).
    pub fn to_url_string(&self) -> String {
        if self.query.is_empty() {
            format!("{}{}", self.origin(), self.path)
        } else {
            format!("{}{}?{}", self.origin(), self.path, self.query)
        }
    }
}

/// Chuẩn hóa hostname: viết thường, cắt `[...]`, bỏ zone ID `%...` và dấu chấm cuối.
pub fn normalize_host(hostname: &str) -> String {
    let mut host = hostname.trim().to_ascii_lowercase();
    if host.starts_with('[') && host.ends_with(']') && host.len() >= 2 {
        host = host[1..host.len() - 1].to_string();
    }
    if let Some((before_zone, _)) = host.split_once('%') {
        host = before_zone.to_string();
    }
    while host.ends_with('.') {
        host.pop();
    }
    host
}

fn split_host_port(authority: &str) -> Result<(String, Option<u16>), UrlPolicyError> {
    if authority.is_empty() {
        return Err(UrlPolicyError::InvalidSyntax);
    }
    if authority.contains('@') {
        return Err(UrlPolicyError::HasUserInfo);
    }
    if let Some(after_bracket) = authority.strip_prefix('[') {
        let close = after_bracket
            .find(']')
            .ok_or(UrlPolicyError::InvalidSyntax)?;
        let raw_host = &after_bracket[..close];
        let rest = &after_bracket[close + 1..];
        let port = if rest.is_empty() {
            None
        } else if let Some(port_str) = rest.strip_prefix(':') {
            let p = port_str
                .parse::<u16>()
                .map_err(|_| UrlPolicyError::InvalidSyntax)?;
            if p == 0 {
                return Err(UrlPolicyError::InvalidSyntax);
            }
            Some(p)
        } else {
            return Err(UrlPolicyError::InvalidSyntax);
        };
        let host = normalize_host(raw_host);
        if host.is_empty() {
            return Err(UrlPolicyError::InvalidSyntax);
        }
        return Ok((host, port));
    }

    if let Some((raw_host, port_str)) = authority.rsplit_once(':')
        && !raw_host.contains(':')
    {
        let p = port_str
            .parse::<u16>()
            .map_err(|_| UrlPolicyError::InvalidSyntax)?;
        if p == 0 {
            return Err(UrlPolicyError::InvalidSyntax);
        }
        let host = normalize_host(raw_host);
        if host.is_empty() {
            return Err(UrlPolicyError::InvalidSyntax);
        }
        return Ok((host, Some(p)));
    }

    let host = normalize_host(authority);
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err(UrlPolicyError::InvalidSyntax);
    }
    Ok((host, None))
}

fn normalize_dot_segments(path: &str) -> String {
    let trailing_slash = path.ends_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    if stack.is_empty() {
        return "/".to_string();
    }
    let mut out = String::new();
    for seg in stack {
        out.push('/');
        out.push_str(seg);
    }
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

fn normalize_query(raw_query: &str, keep_tracking: bool) -> String {
    if raw_query.is_empty() {
        return String::new();
    }
    let mut pairs: Vec<(String, String)> = Vec::new();
    for item in raw_query.split('&') {
        if item.is_empty() {
            continue;
        }
        let (k, v) = match item.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (item, None),
        };
        let lower_k = k.to_ascii_lowercase();
        if !keep_tracking
            && (TRACKING_PARAMS.contains(&lower_k.as_str()) || lower_k.starts_with("utm_"))
        {
            continue;
        }
        let pair = match v {
            Some(val) => format!("{k}={val}"),
            None => k.to_string(),
        };
        pairs.push((k.to_string(), pair));
    }
    pairs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    pairs
        .into_iter()
        .map(|(_, full)| full)
        .collect::<Vec<_>>()
        .join("&")
}

/// Phân tích URL tuyệt đối `http://` hoặc `https://`, chuẩn hóa query & giữ `/` cuối.
pub fn parse_http_url(raw: &str, keep_tracking: bool) -> Result<ParsedUrl, UrlPolicyError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(UrlPolicyError::InvalidSyntax);
    }
    let (scheme_raw, rest) = trimmed
        .split_once("://")
        .ok_or(UrlPolicyError::UnsupportedScheme)?;
    let scheme = scheme_raw.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(UrlPolicyError::UnsupportedScheme);
    }
    let without_frag = rest.split('#').next().unwrap_or(rest);
    let (authority, path_and_query) = match without_frag.find(['/', '?']) {
        Some(idx) => (&without_frag[..idx], &without_frag[idx..]),
        None => (without_frag, "/"),
    };
    let (host, port) = split_host_port(authority)?;
    let (raw_path, raw_query) = match path_and_query.split_once('?') {
        Some((p, q)) => (if p.is_empty() { "/" } else { p }, q),
        None => (
            if path_and_query.is_empty() {
                "/"
            } else {
                path_and_query
            },
            "",
        ),
    };
    let path = normalize_dot_segments(raw_path);
    let query = normalize_query(raw_query, keep_tracking);
    Ok(ParsedUrl {
        scheme,
        host,
        port,
        path,
        query,
    })
}

/// Phân giải URL tương đối hoặc tuyệt đối dựa trên `base` (bỏ `javascript:`, `mailto:`, `tel:`, `#`).
pub fn resolve_url(raw: &str, base: Option<&str>, keep_tracking: bool) -> Option<String> {
    let href = raw.trim();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("mailto:")
        || lower.starts_with("tel:")
        || lower.starts_with("data:")
    {
        return None;
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return parse_http_url(href, keep_tracking)
            .ok()
            .map(|u| u.to_url_string());
    }
    // Khác scheme nhưng có dạng `scheme:` thì từ chối.
    if !href.starts_with("//")
        && let Some(colon) = href.find(':')
        && !href[..colon].contains('/')
        && !href[..colon].contains('?')
    {
        return None;
    }

    let base_parsed = parse_http_url(base?, keep_tracking).ok()?;
    if let Some(proto_rel) = href.strip_prefix("//") {
        let abs = format!("{}:{}", base_parsed.scheme, format_args!("//{proto_rel}"));
        return parse_http_url(&abs, keep_tracking)
            .ok()
            .map(|u| u.to_url_string());
    }

    let no_frag = href.split('#').next().unwrap_or(href);
    let combined = if no_frag.starts_with('/') {
        format!("{}{}", base_parsed.origin(), no_frag)
    } else if no_frag.starts_with('?') {
        format!("{}{}{}", base_parsed.origin(), base_parsed.path, no_frag)
    } else {
        let dir = match base_parsed.path.rfind('/') {
            Some(idx) => &base_parsed.path[..=idx],
            None => "/",
        };
        format!("{}{}{}", base_parsed.origin(), dir, no_frag)
    };
    parse_http_url(&combined, keep_tracking)
        .ok()
        .map(|u| u.to_url_string())
}

fn are_equivalent_hosts(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    a == format!("www.{b}") || b == format!("www.{a}")
}

/// Kiểm tra hai URL có cùng biên thu thập hay không (cho phép `www.` tương đương và `http:80 -> https:443`).
pub fn is_same_origin(url: &str, origin: &str) -> bool {
    let Ok(u) = parse_http_url(url, false) else {
        return false;
    };
    let Ok(o) = parse_http_url(origin, false) else {
        return false;
    };
    if !are_equivalent_hosts(&u.host, &o.host) {
        return false;
    }
    let u_port = u.effective_port();
    let o_port = o.effective_port();
    if u.scheme == o.scheme {
        u_port == o_port
    } else {
        o.scheme == "http" && u.scheme == "https" && o_port == 80 && u_port == 443
    }
}

/// Bỏ qua các tệp tài nguyên tĩnh (ảnh, font, JS/CSS, PDF) và đường dẫn `/cdn-cgi/` của Cloudflare.
pub fn is_auditable_page_url(url: &str) -> bool {
    let Ok(parsed) = parse_http_url(url, false) else {
        return false;
    };
    let lower_path = parsed.path.to_ascii_lowercase();
    if lower_path.starts_with("/cdn-cgi/") {
        return false;
    }
    !NON_DOCUMENT_EXTENSIONS
        .iter()
        .any(|ext| lower_path.ends_with(ext))
}

/// Lỗi khi phân tích hoặc kiểm chứng chính sách an toàn SSRF cho URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlPolicyError {
    /// Cú pháp URL không hợp lệ.
    InvalidSyntax,
    /// Chỉ cho phép giao thức `http` và `https`.
    UnsupportedScheme,
    /// Từ chối URL nhúng `user:pass@host`.
    HasUserInfo,
    /// Hostname nằm trong danh sách chặn hoặc hậu tố nội bộ (`.internal`, `.local`, ...).
    BlockedHost,
    /// Địa chỉ IP thuộc dải riêng tư, loopback, CGNAT, link-local hoặc IPv4-mapped.
    PrivateIp,
    /// Tên miền phân giải DNS ra địa chỉ IP nội bộ.
    DnsResolvedPrivateIp,
    /// Vượt quá số hop redirect tối đa.
    TooManyRedirects,
    /// Phản hồi 3xx thiếu header `location`.
    RedirectMissingLocation,
    /// Chuyển hướng dẫn sang đích không hợp lệ hoặc ngoài vùng an toàn.
    RedirectOutOfPolicy,
}

impl fmt::Display for UrlPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSyntax => "cú pháp URL không hợp lệ",
            Self::UnsupportedScheme => "chỉ hỗ trợ giao thức http hoặc https",
            Self::HasUserInfo => "không chấp nhận thông tin xác thực trong URL",
            Self::BlockedHost => "tên miền bị chặn theo chính sách nội bộ",
            Self::PrivateIp => "từ chối địa chỉ IP nội bộ/loopback/CGNAT/link-local",
            Self::DnsResolvedPrivateIp => "DNS phân giải về địa chỉ IP nội bộ",
            Self::TooManyRedirects => "vượt quá số hop chuyển hướng cho phép",
            Self::RedirectMissingLocation => "phản hồi 3xx thiếu header location",
            Self::RedirectOutOfPolicy => "mục tiêu chuyển hướng vi phạm chính sách SSRF",
        };
        f.write_str(msg)
    }
}

impl Error for UrlPolicyError {}

/// Kiểm tra một địa chỉ IPv4 có thuộc dải riêng tư/dành riêng (RFC1918, loopback, CGNAT, link-local, multicast).
pub fn is_private_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 0
        || a == 10
        || a == 127
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 198 && (b == 18 || b == 19))
        || a >= 224
}

/// Kiểm tra một địa chỉ IPv6 có thuộc dải loopback, ULA (`fc00::/7`), link-local (`fe80::/10`) hoặc IPv4-mapped riêng tư.
pub fn is_private_ipv6(ip: Ipv6Addr) -> bool {
    if ip.is_unspecified() || ip.is_loopback() {
        return true;
    }
    let seg = ip.segments();
    if (seg[0] & 0xfe00) == 0xfc00 || (seg[0] & 0xffc0) == 0xfe80 || (seg[0] & 0xff00) == 0xff00 {
        return true;
    }
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_private_ipv4(mapped);
    }
    if let Some(compat) = ip.to_ipv4() {
        return is_private_ipv4(compat);
    }
    false
}

/// Kiểm tra chuỗi IP (v4 hoặc v6 kể cả `::ffff:127.0.0.1`) có phải địa chỉ riêng tư hay không.
pub fn is_private_ip_literal(host: &str) -> bool {
    let norm = normalize_host(host);
    if let Ok(v4) = Ipv4Addr::from_str(&norm) {
        return is_private_ipv4(v4);
    }
    if let Ok(v6) = Ipv6Addr::from_str(&norm) {
        return is_private_ipv6(v6);
    }
    false
}

/// Giao ước phân giải DNS tổng hợp phục vụ kiểm thử SSRF không cần mạng thật.
pub trait DnsResolver {
    /// Trả về danh sách IP chuỗi (A/AAAA) gắn với tên miền `host`.
    fn resolve(&self, host: &str) -> Vec<String>;
}

/// Bộ phân giải DNS giả lập tất định bằng `BTreeMap`.
#[derive(Debug, Clone, Default)]
pub struct MockDnsResolver {
    records: BTreeMap<String, Vec<String>>,
}

impl MockDnsResolver {
    /// Tạo bộ phân giải DNS rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Đăng ký danh sách địa chỉ IP cho tên miền `host`.
    pub fn insert(&mut self, host: &str, ips: impl IntoIterator<Item = impl Into<String>>) {
        self.records.insert(
            normalize_host(host),
            ips.into_iter().map(Into::into).collect(),
        );
    }
}

impl DnsResolver for MockDnsResolver {
    fn resolve(&self, host: &str) -> Vec<String> {
        self.records
            .get(&normalize_host(host))
            .cloned()
            .unwrap_or_default()
    }
}

fn check_host_policy(host: &str) -> Result<(), UrlPolicyError> {
    if host.is_empty() {
        return Err(UrlPolicyError::InvalidSyntax);
    }
    if BLOCKED_HOSTS.contains(&host)
        || BLOCKED_HOST_SUFFIXES
            .iter()
            .any(|suffix| host.ends_with(suffix))
    {
        return Err(UrlPolicyError::BlockedHost);
    }
    if Ipv4Addr::from_str(host).is_ok() || Ipv6Addr::from_str(host).is_ok() {
        if is_private_ip_literal(host) {
            return Err(UrlPolicyError::PrivateIp);
        }
        return Ok(());
    }
    Ok(())
}

/// Kiểu bọc bất biến (Newtype) chỉ xây dựng được qua Smart Constructor đã vượt qua kiểm tra SSRF.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SafePublicUrl {
    canonical: String,
    scheme: String,
    host: String,
    origin: String,
}

impl SafePublicUrl {
    /// Phân tích và kiểm tra SSRF đầy đủ cả DNS (dùng cho URL khởi đầu và từng hop redirect).
    pub fn parse(raw: &str, dns: &dyn DnsResolver) -> Result<Self, UrlPolicyError> {
        let mut candidate = raw.trim().to_string();
        if !candidate.is_empty() && !candidate.contains("://") {
            candidate = format!("https://{candidate}");
        }
        let parsed = parse_http_url(&candidate, false)?;
        check_host_policy(&parsed.host)?;

        if Ipv4Addr::from_str(&parsed.host).is_err() && Ipv6Addr::from_str(&parsed.host).is_err() {
            for ip in dns.resolve(&parsed.host) {
                if is_private_ip_literal(&ip) {
                    return Err(UrlPolicyError::DnsResolvedPrivateIp);
                }
            }
        }

        Ok(Self {
            canonical: parsed.to_url_string(),
            scheme: parsed.scheme.clone(),
            host: parsed.host.clone(),
            origin: parsed.origin(),
        })
    }

    /// Kiểm tra SSRF đồng bộ (không tra DNS) cho liên kết/sitemap phát hiện giữa phiên crawl.
    pub fn parse_crawlable(raw: &str) -> Result<Self, UrlPolicyError> {
        let parsed = parse_http_url(raw, false)?;
        check_host_policy(&parsed.host)?;
        Ok(Self {
            canonical: parsed.to_url_string(),
            scheme: parsed.scheme.clone(),
            host: parsed.host.clone(),
            origin: parsed.origin(),
        })
    }

    /// Chuỗi URL đã chuẩn hóa.
    pub fn as_str(&self) -> &str {
        &self.canonical
    }

    /// Giao thức (`http` hoặc `https`).
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Tên máy chủ đã chuẩn hóa.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Origin `scheme://host[:port]`.
    pub fn origin(&self) -> &str {
        &self.origin
    }
}

/// Thông tin xác thực crawler (ví dụ Shopify Crawler Access) gắn chặt với một host cụ thể.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrawlerAccess {
    /// Tên miền được phép nhận header xác thực (khớp chính xác, không mở rộng `www.`).
    pub host: String,
    /// Các header chữ ký cần đính kèm.
    pub headers: BTreeMap<String, String>,
    /// Thời điểm hết hạn tính theo mili-giây trên đồng hồ ảo.
    pub expires_at_ms: Option<u64>,
}

/// Chỉ đính kèm credential khi là HTTPS, khớp chính xác host được cấp phép và chưa hết hạn.
pub fn crawler_headers_for(
    url: &SafePublicUrl,
    access: Option<&CrawlerAccess>,
    now_ms: u64,
) -> BTreeMap<String, String> {
    let mut headers = BTreeMap::new();
    headers.insert("user-agent".to_string(), format!("{CRAWL_USER_AGENT}/1.0"));
    let Some(cred) = access else {
        return headers;
    };
    if let Some(exp) = cred.expires_at_ms
        && exp <= now_ms
    {
        return headers;
    }
    if url.scheme() == "https" && url.host() == cred.host.to_ascii_lowercase() {
        for (k, v) in &cred.headers {
            headers.insert(k.clone(), v.clone());
        }
    }
    headers
}

/// Phân loại trạng thái tải trang của crawler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FetchClass {
    /// Máy chủ phản hồi nội dung bình thường (kể cả 4xx/5xx ứng dụng).
    Ok,
    /// Bị tường lửa WAF/bot protection chặn (ví dụ 403 challenge).
    Blocked,
    /// Bị giới hạn tốc độ (`429 Too Many Requests`).
    RateLimited,
    /// Lỗi vận chuyển/mạng giả lập.
    Error,
}

/// Phản hồi HTTP tổng hợp từ `PageFetcher`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// Mã trạng thái HTTP.
    pub status: u16,
    /// Header viết thường khóa.
    pub headers: BTreeMap<String, String>,
    /// Nội dung thân phản hồi.
    pub body: String,
    /// Thời gian phản hồi tính bằng mili-giây.
    pub response_time_ms: u64,
    /// Phân loại kết quả fetch.
    pub fetch_class: FetchClass,
}

/// Vỏ mệnh lệnh trừu tượng hóa thao tác tải HTTP (chạy trên fixture trong unit test).
pub trait PageFetcher {
    /// Tải một `SafePublicUrl` với tập header đã giới hạn phạm vi host.
    fn fetch(&self, url: &SafePublicUrl, headers: &BTreeMap<String, String>) -> HttpResponse;
}

/// Kết quả dò redirect URL khởi đầu qua tối đa `MAX_DISCOVERY_REDIRECT_HOPS` hop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStart {
    /// URL đích cuối cùng đã qua kiểm tra SSRF tại mỗi hop.
    pub final_url: SafePublicUrl,
    /// Chuỗi URL đã đi qua.
    pub hops: Vec<String>,
    /// Header `powered-by` nếu máy chủ trả về.
    pub powered_by: Option<String>,
    /// Cờ ghi nhận hop cuối có gửi credential (không phải header `user-agent`) hay không.
    pub sent_credentials_on_last_hop: bool,
}

/// Theo dõi chuyển hướng từng hop, kiểm tra lại SSRF và phạm vi credential ở mọi bước.
pub fn resolve_start_url_redirects(
    start_url: &str,
    fetcher: &dyn PageFetcher,
    dns: &dyn DnsResolver,
    access: Option<&CrawlerAccess>,
    now_ms: u64,
) -> Result<ResolvedStart, UrlPolicyError> {
    let mut current = SafePublicUrl::parse(start_url, dns)?;
    let mut hops = vec![current.as_str().to_string()];

    for _hop in 0..MAX_DISCOVERY_REDIRECT_HOPS {
        let headers = crawler_headers_for(&current, access, now_ms);
        let has_cred = headers.len() > 1;
        let resp = fetcher.fetch(&current, &headers);
        if !(300..400).contains(&resp.status) {
            return Ok(ResolvedStart {
                final_url: current,
                hops,
                powered_by: resp.headers.get("powered-by").cloned(),
                sent_credentials_on_last_hop: has_cred,
            });
        }
        let location = resp
            .headers
            .get("location")
            .ok_or(UrlPolicyError::RedirectMissingLocation)?;
        let next_raw = resolve_redirect_target(location, current.as_str())
            .ok_or(UrlPolicyError::RedirectOutOfPolicy)?;
        current = SafePublicUrl::parse(&next_raw, dns)?;
        hops.push(current.as_str().to_string());
    }
    Err(UrlPolicyError::TooManyRedirects)
}

fn resolve_redirect_target(location: &str, current: &str) -> Option<String> {
    let loc = location.trim();
    let lower = loc.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(loc.to_string());
    }
    resolve_url(loc, Some(current), true)
}

/// Khớp mẫu đường dẫn kiểu `robots.txt` / `exclude_paths` (hỗ trợ `*` và neo cuối `$`).
pub fn match_path_pattern(pattern: &str, target: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    let (core, anchored) = match pattern.strip_suffix('$') {
        Some(p) => (p, true),
        None => (pattern, false),
    };
    let parts: Vec<&str> = core.split('*').collect();
    let Some(first) = parts.first() else {
        return false;
    };
    if !target.starts_with(first) {
        return false;
    }
    let mut pos = first.len();
    for (idx, part) in parts.iter().enumerate().skip(1) {
        if anchored && idx == parts.len() - 1 {
            return target.len() >= pos + part.len() && target.ends_with(part);
        }
        match target[pos..].find(part) {
            Some(rel) => pos += rel + part.len(),
            None => return false,
        }
    }
    !anchored || pos == target.len()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RobotRule {
    allow: bool,
    pattern: String,
}

/// Bộ quy tắc `robots.txt` RFC 9309 kèm `exclude_paths` của người dùng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RobotsRules {
    rules: Vec<RobotRule>,
    sitemap_urls: Vec<String>,
    exclude_paths: Vec<String>,
}

impl RobotsRules {
    /// Phân tích văn bản `robots.txt` (giới hạn 500 KiB), ưu tiên nhóm `OpenSEO-Audit` trên `*`.
    pub fn parse(origin: &str, raw_text: Option<&str>, exclude_paths: &[String]) -> Self {
        let mut sitemap_urls = Vec::new();
        let Some(text) = raw_text else {
            return Self {
                rules: Vec::new(),
                sitemap_urls,
                exclude_paths: exclude_paths.to_vec(),
            };
        };
        let capped = if text.len() > MAX_ROBOTS_TXT_BYTES {
            let mut end = MAX_ROBOTS_TXT_BYTES;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            &text[..end]
        } else {
            text
        };

        #[derive(Default)]
        struct Group {
            agents: Vec<String>,
            rules: Vec<RobotRule>,
        }

        let mut groups: Vec<Group> = Vec::new();
        let mut current = Group::default();
        let mut seen_rule_in_group = false;

        for raw_line in capped.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                if !current.agents.is_empty() || !current.rules.is_empty() {
                    groups.push(current);
                    current = Group::default();
                    seen_rule_in_group = false;
                }
                continue;
            }
            let Some((field_raw, value_raw)) = line.split_once(':') else {
                continue;
            };
            let field = field_raw.trim().to_ascii_lowercase();
            let value = value_raw.trim();
            match field.as_str() {
                "user-agent" => {
                    if seen_rule_in_group {
                        groups.push(current);
                        current = Group::default();
                        seen_rule_in_group = false;
                    }
                    if !value.is_empty() {
                        current.agents.push(value.to_ascii_lowercase());
                    }
                }
                "allow" => {
                    seen_rule_in_group = true;
                    if !value.is_empty() {
                        current.rules.push(RobotRule {
                            allow: true,
                            pattern: value.to_string(),
                        });
                    }
                }
                "disallow" => {
                    seen_rule_in_group = true;
                    if !value.is_empty() {
                        current.rules.push(RobotRule {
                            allow: false,
                            pattern: value.to_string(),
                        });
                    }
                }
                "sitemap" => {
                    if let Some(resolved) = resolve_url(value, Some(origin), true)
                        && !sitemap_urls.contains(&resolved)
                    {
                        sitemap_urls.push(resolved);
                    }
                }
                _ => {}
            }
        }
        if !current.agents.is_empty() || !current.rules.is_empty() {
            groups.push(current);
        }

        let ua_lower = CRAWL_USER_AGENT.to_ascii_lowercase();
        let mut specific_rules = Vec::new();
        let mut wildcard_rules = Vec::new();

        for g in groups {
            let matches_specific = g
                .agents
                .iter()
                .any(|a| a != "*" && ua_lower.starts_with(a.as_str()));
            let matches_wildcard = g.agents.iter().any(|a| a == "*");
            if matches_specific {
                specific_rules.extend(g.rules);
            } else if matches_wildcard {
                wildcard_rules.extend(g.rules);
            }
        }

        let active_rules = if !specific_rules.is_empty() {
            specific_rules
        } else {
            wildcard_rules
        };

        Self {
            rules: active_rules,
            sitemap_urls,
            exclude_paths: exclude_paths.to_vec(),
        }
    }

    /// Danh sách URL sitemap trích được từ chỉ thị `Sitemap:`.
    pub fn sitemap_urls(&self) -> &[String] {
        &self.sitemap_urls
    }

    /// Kiểm tra URL có được phép thu thập theo cả `exclude_paths` và quy tắc RFC 9309 không.
    pub fn is_allowed(&self, url: &str) -> bool {
        let Ok(parsed) = parse_http_url(url, true) else {
            return false;
        };
        let path_and_query = if parsed.query.is_empty() {
            parsed.path
        } else {
            format!("{}?{}", parsed.path, parsed.query)
        };
        if self
            .exclude_paths
            .iter()
            .any(|pat| match_path_pattern(pat, &path_and_query))
        {
            return false;
        }
        let mut best: Option<(usize, bool)> = None;
        for rule in &self.rules {
            if match_path_pattern(&rule.pattern, &path_and_query) {
                let len = rule.pattern.len();
                match best {
                    None => best = Some((len, rule.allow)),
                    Some((best_len, best_allow)) => {
                        if len > best_len || (len == best_len && rule.allow && !best_allow) {
                            best = Some((len, rule.allow));
                        }
                    }
                }
            }
        }
        best.is_none_or(|(_, allow)| allow)
    }
}

/// Kết quả phân tích một tệp XML sitemap (`<sitemapindex>` hoặc `<urlset>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedSitemap {
    /// Các sitemap con bên trong `<sitemapindex>`.
    pub nested_sitemaps: Vec<String>,
    /// Các URL trang web bên trong `<urlset>`.
    pub page_urls: Vec<String>,
}

fn extract_xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let lower = xml.to_ascii_lowercase();
    let mut blocks = Vec::new();
    let mut cursor = 0;
    while let Some(rel_start) = lower[cursor..].find(&open) {
        let start = cursor + rel_start;
        let after_name = start + open.len();
        let Some(next_ch) = lower.as_bytes().get(after_name).copied() else {
            break;
        };
        if next_ch != b'>' && !next_ch.is_ascii_whitespace() {
            cursor = after_name;
            continue;
        }
        let Some(rel_gt) = lower[after_name..].find('>') else {
            break;
        };
        let content_start = after_name + rel_gt + 1;
        let Some(rel_close) = lower[content_start..].find(&close) else {
            break;
        };
        let content_end = content_start + rel_close;
        blocks.push(&xml[content_start..content_end]);
        cursor = content_end + close.len();
    }
    blocks
}

fn extract_loc(block: &str) -> Option<String> {
    let locs = extract_xml_blocks(block, "loc");
    let raw = locs.first()?.trim();
    let inner = raw
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw)
        .trim();
    let decoded = decode_html_entities(inner);
    if decoded.is_empty() {
        None
    } else {
        Some(decoded)
    }
}

/// Phân tích tài liệu XML sitemap (hỗ trợ cả `<sitemapindex>` và `<urlset>`).
pub fn parse_sitemap_xml(xml: &str, base_url: &str) -> ParsedSitemap {
    let mut out = ParsedSitemap::default();
    for index_block in extract_xml_blocks(xml, "sitemapindex") {
        for sm in extract_xml_blocks(index_block, "sitemap") {
            if let Some(loc) = extract_loc(sm)
                && let Some(norm) = resolve_url(&loc, Some(base_url), false)
            {
                out.nested_sitemaps.push(norm);
            }
        }
    }
    for urlset_block in extract_xml_blocks(xml, "urlset") {
        for entry in extract_xml_blocks(urlset_block, "url") {
            if let Some(loc) = extract_loc(entry)
                && let Some(norm) = resolve_url(&loc, Some(base_url), false)
            {
                out.page_urls.push(norm);
            }
        }
    }
    out
}

/// Tham số giới hạn ngân sách khi đệ quy đọc sitemap XML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SitemapLimits {
    /// Độ sâu tối đa cho `<sitemapindex>`.
    pub max_depth: usize,
    /// Số tài liệu XML tối đa được đọc.
    pub max_docs: usize,
    /// Giới hạn byte tối đa cho mỗi tệp XML.
    pub max_bytes: usize,
}

impl Default for SitemapLimits {
    fn default() -> Self {
        Self {
            max_depth: MAX_SITEMAP_DEPTH,
            max_docs: MAX_SITEMAP_DOCS,
            max_bytes: MAX_SITEMAP_BYTES,
        }
    }
}

/// Kết quả khám phá URL từ `robots.txt` và chuỗi sitemap đệ quy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryReport {
    /// Tập URL cùng origin hợp lệ tìm thấy trong các sitemap.
    pub urls: BTreeSet<String>,
    /// Số tài liệu sitemap đã đọc.
    pub fetched_docs: usize,
    /// Số URL khác origin bị từ chối để ngăn rò rỉ phạm vi crawl.
    pub skipped_cross_origin: usize,
    /// Bị dừng do chạm trần độ sâu, số tài liệu hoặc kích thước byte.
    pub stopped_by_limit: bool,
}

/// Khám phá URL đệ quy từ `robots.txt` và `/sitemap.xml` dưới ràng buộc SSRF, origin và giới hạn byte/độ sâu.
pub fn discover_urls(
    origin: &SafePublicUrl,
    robots: &RobotsRules,
    fetcher: &dyn PageFetcher,
    dns: &dyn DnsResolver,
    limits: SitemapLimits,
) -> DiscoveryReport {
    let mut queue: Vec<(String, usize)> = Vec::new();
    for sm in robots.sitemap_urls() {
        if is_same_origin(sm, origin.as_str()) {
            queue.push((sm.clone(), limits.max_depth));
        }
    }
    let default_sm = format!("{}/sitemap.xml", origin.origin());
    if !queue.iter().any(|(u, _)| u == &default_sm) {
        queue.push((default_sm, limits.max_depth));
    }

    let mut seen_docs = BTreeSet::new();
    let mut urls = BTreeSet::new();
    let mut fetched_docs = 0usize;
    let mut skipped_cross_origin = 0usize;
    let mut stopped_by_limit = false;

    while !queue.is_empty() {
        if fetched_docs >= limits.max_docs {
            stopped_by_limit = true;
            break;
        }
        let (sm_url, depth) = queue.remove(0);
        if depth == 0 || !seen_docs.insert(sm_url.clone()) {
            continue;
        }
        let Ok(safe_sm) = SafePublicUrl::parse(&sm_url, dns) else {
            continue;
        };
        let headers = crawler_headers_for(&safe_sm, None, 0);
        let resp = fetcher.fetch(&safe_sm, &headers);
        fetched_docs += 1;
        if !(200..300).contains(&resp.status) {
            continue;
        }
        if resp.body.len() > limits.max_bytes {
            stopped_by_limit = true;
            continue;
        }
        let parsed = parse_sitemap_xml(&resp.body, safe_sm.as_str());
        for page_url in parsed.page_urls {
            if !is_same_origin(&page_url, origin.as_str())
                || SafePublicUrl::parse_crawlable(&page_url).is_err()
            {
                skipped_cross_origin += 1;
                continue;
            }
            if robots.is_allowed(&page_url) {
                urls.insert(page_url);
            }
        }
        if depth <= 1 {
            if !parsed.nested_sitemaps.is_empty() {
                stopped_by_limit = true;
            }
            continue;
        }
        for nested in parsed.nested_sitemaps {
            if !is_same_origin(&nested, origin.as_str()) {
                skipped_cross_origin += 1;
                continue;
            }
            if !seen_docs.contains(&nested) {
                queue.push((nested, depth - 1));
            }
        }
    }

    DiscoveryReport {
        urls,
        fetched_docs,
        skipped_cross_origin,
        stopped_by_limit,
    }
}

// ============================================================================
// BƯỚC 2: BỘ TÁCH HTML KHÔNG DOM (ITERATOR::FOLD) & SOURCEMAP LINE/COL
// ============================================================================

/// Số liên kết tối đa thu thập trên mỗi trang (ngăn OOM với bẫy mega-menu).
pub const MAX_EXTRACTED_LINKS: usize = 1_000;
/// Số ảnh tối đa thu thập trên mỗi trang.
pub const MAX_EXTRACTED_IMAGES: usize = 1_000;
/// Độ dài văn bản anchor tối đa được giữ lại.
pub const MAX_ANCHOR_CHARS: usize = 200;

/// Tọa độ dòng và cột tính theo ký tự (bắt đầu từ 1), trích từ `TahaHachana/OpenSEO`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// Số dòng (1-based).
    pub line: usize,
    /// Số cột tính theo ký tự Unicode (1-based).
    pub column: usize,
}

/// Ánh xạ byte offset trong HTML thô sang tọa độ dòng/cột chính xác theo ký tự UTF-8.
#[derive(Debug, Clone)]
pub struct SourceMap<'a> {
    src: &'a str,
    line_starts: Vec<usize>,
}

impl<'a> SourceMap<'a> {
    /// Xây dựng chỉ mục đầu dòng cho mã nguồn HTML `src`.
    pub fn new(src: &'a str) -> Self {
        let mut line_starts = vec![0];
        for (idx, _) in src.match_indices('\n') {
            line_starts.push(idx + 1);
        }
        Self { src, line_starts }
    }

    /// Chuyển đổi byte offset thành `Position { line, column }` an toàn trên UTF-8.
    pub fn position(&self, offset: usize) -> Position {
        let clamped = offset.min(self.src.len());
        let safe_offset = if self.src.is_char_boundary(clamped) {
            clamped
        } else {
            (0..=clamped)
                .rev()
                .find(|&i| self.src.is_char_boundary(i))
                .unwrap_or(0)
        };
        let line = self.line_starts.partition_point(|&s| s <= safe_offset);
        let start = self.line_starts[line.saturating_sub(1)];
        let column = self.src[start..safe_offset].chars().count() + 1;
        Position { line, column }
    }

    /// Tìm toàn bộ byte offset của thẻ mở `<name`, bỏ qua comment và thân `<script>`/`<style>`.
    pub fn tag_offsets(&self, name: &str) -> Vec<usize> {
        let mut offsets = Vec::new();
        for ev in HtmlTokenIter::new(self.src) {
            if let HtmlEvent::OpenTag {
                name: tag_name,
                offset,
                ..
            } = ev
                && tag_name.eq_ignore_ascii_case(name)
            {
                offsets.push(offset);
            }
        }
        offsets
    }
}

/// Giải mã các thực thể HTML phổ biến và thực thể số thập phân/thập lục phân.
pub fn decode_html_entities(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    let bytes = raw.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'&'
            && let Some(rel_semi) = raw[i + 1..].find(';')
            && rel_semi <= 12
        {
            let entity = &raw[i + 1..i + 1 + rel_semi];
            if let Some(decoded) = decode_single_entity(entity) {
                out.push_str(&decoded);
                i += 1 + rel_semi + 1;
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn decode_single_entity(entity: &str) -> Option<String> {
    let ch = match entity {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" | "#39" => "'",
        "nbsp" => " ",
        "eacute" => "é",
        "Eacute" => "É",
        "mdash" => "—",
        "ndash" => "–",
        "hellip" => "…",
        _ => {
            if let Some(hex) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                let code = u32::from_str_radix(hex, 16).ok()?;
                return char::from_u32(code).map(|c| c.to_string());
            }
            if let Some(dec) = entity.strip_prefix('#') {
                let code = dec.parse::<u32>().ok()?;
                return char::from_u32(code).map(|c| c.to_string());
            }
            return None;
        }
    };
    Some(ch.to_string())
}

/// Sự kiện streaming phát ra bởi `HtmlTokenIter` mà không dựng cây DOM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HtmlEvent<'a> {
    /// Thẻ mở `<tag ...>` kèm thuộc tính viết thường và byte offset gốc.
    OpenTag {
        name: String,
        attrs: BTreeMap<String, Option<String>>,
        self_closing: bool,
        offset: usize,
    },
    /// Thẻ đóng `</tag>`.
    CloseTag { name: String, offset: usize },
    /// Đoạn văn bản thô giữa các thẻ.
    Text { text: &'a str, offset: usize },
}

/// Bộ tách token HTML một lượt không cấp phát cây DOM.
pub struct HtmlTokenIter<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    raw_mode: Option<&'static str>,
}

impl<'a> HtmlTokenIter<'a> {
    /// Khởi tạo trình lặp token HTML trên lát cắt `&str`.
    pub fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            raw_mode: None,
        }
    }
}

fn find_ci_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle))
}

fn find_tag_end(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return i,
            None => {}
        }
        i += 1;
    }
    bytes.len()
}

fn parse_attrs(raw: &str) -> BTreeMap<String, Option<String>> {
    let mut attrs = BTreeMap::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let name = raw[name_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let v_start = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let v_end = i;
                if i < bytes.len() {
                    i += 1;
                }
                Some(decode_html_entities(&raw[v_start..v_end]))
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                Some(decode_html_entities(&raw[v_start..i]))
            }
        } else {
            None
        };
        if !name.is_empty() {
            attrs.entry(name).or_insert(val);
        }
    }
    attrs
}

impl<'a> Iterator for HtmlTokenIter<'a> {
    type Item = HtmlEvent<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.pos >= self.bytes.len() {
                return None;
            }
            if let Some(raw_tag) = self.raw_mode {
                let needle = format!("</{raw_tag}");
                let rest = &self.bytes[self.pos..];
                if let Some(rel_close) = find_ci_bytes(rest, needle.as_bytes()) {
                    if rel_close > 0 {
                        let start = self.pos;
                        self.pos += rel_close;
                        return Some(HtmlEvent::Text {
                            text: &self.src[start..self.pos],
                            offset: start,
                        });
                    }
                    let close_offset = self.pos;
                    let gt = find_tag_end(self.bytes, self.pos + 2);
                    self.pos = (gt + 1).min(self.bytes.len());
                    self.raw_mode = None;
                    return Some(HtmlEvent::CloseTag {
                        name: raw_tag.to_string(),
                        offset: close_offset,
                    });
                } else {
                    let start = self.pos;
                    self.pos = self.bytes.len();
                    self.raw_mode = None;
                    return Some(HtmlEvent::Text {
                        text: &self.src[start..self.pos],
                        offset: start,
                    });
                }
            }

            if self.bytes[self.pos] != b'<' {
                let start = self.pos;
                let rel_lt = self.bytes[self.pos..]
                    .iter()
                    .position(|&b| b == b'<')
                    .unwrap_or(self.bytes.len() - self.pos);
                self.pos += rel_lt;
                return Some(HtmlEvent::Text {
                    text: &self.src[start..self.pos],
                    offset: start,
                });
            }

            let tag_offset = self.pos;
            let rest = &self.bytes[self.pos + 1..];
            if rest.starts_with(b"!--") {
                if let Some(rel_end) = find_ci_bytes(&self.bytes[self.pos + 4..], b"-->") {
                    self.pos = self.pos + 4 + rel_end + 3;
                } else {
                    self.pos = self.bytes.len();
                }
                continue;
            }
            if rest.starts_with(b"!") || rest.starts_with(b"?") {
                let gt = find_tag_end(self.bytes, self.pos + 1);
                self.pos = (gt + 1).min(self.bytes.len());
                continue;
            }
            if rest.starts_with(b"/") {
                let gt = find_tag_end(self.bytes, self.pos + 2);
                let name = self.src[self.pos + 2..gt]
                    .trim()
                    .split(|c: char| c.is_ascii_whitespace())
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                self.pos = (gt + 1).min(self.bytes.len());
                if !name.is_empty() {
                    return Some(HtmlEvent::CloseTag {
                        name,
                        offset: tag_offset,
                    });
                }
                continue;
            }

            let gt = find_tag_end(self.bytes, self.pos + 1);
            let inside = &self.src[self.pos + 1..gt];
            let trimmed = inside.trim();
            if trimmed.is_empty() {
                self.pos = (gt + 1).min(self.bytes.len());
                continue;
            }
            let self_closing = trimmed.ends_with('/');
            let no_slash = if self_closing {
                trimmed[..trimmed.len() - 1].trim_end()
            } else {
                trimmed
            };
            let (raw_name, attr_str) = match no_slash.find(|c: char| c.is_ascii_whitespace()) {
                Some(idx) => (&no_slash[..idx], &no_slash[idx..]),
                None => (no_slash, ""),
            };
            let name = raw_name.to_ascii_lowercase();
            let attrs = parse_attrs(attr_str);
            self.pos = (gt + 1).min(self.bytes.len());
            if !self_closing {
                if name == "script" {
                    self.raw_mode = Some("script");
                } else if name == "style" {
                    self.raw_mode = Some("style");
                }
            }
            return Some(HtmlEvent::OpenTag {
                name,
                attrs,
                self_closing,
                offset: tag_offset,
            });
        }
    }
}

/// Một liên kết đi ra thu được từ trang HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageLink {
    /// URL đích đã chuẩn hóa.
    pub target_url: String,
    /// Văn bản anchor đã thu gọn khoảng trắng (tối đa 200 ký tự).
    pub anchor: Option<String>,
    /// Liên kết nội bộ (cùng origin với trang nguồn).
    pub is_internal: bool,
    /// Mang thuộc tính `rel="nofollow"`.
    pub is_nofollow: bool,
}

/// Thông tin ảnh trích từ thẻ `<img>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageImage {
    /// Thuộc tính `src` nếu có.
    pub src: Option<String>,
    /// Thuộc tính `alt` (`Some("")` hợp lệ cho ảnh trang trí; `None` là thiếu `alt`).
    pub alt: Option<String>,
    /// Có khai báo đủ `width` và `height`.
    pub has_dimensions: bool,
    /// Đánh dấu `loading="lazy"`.
    pub loading_lazy: bool,
    /// Vị trí dòng/cột của thẻ `<img>` đầu nguồn.
    pub position: Position,
}

/// Kết quả phân tích thuần hàm cho một tài liệu HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageAnalysis {
    /// URL trang đã phân tích.
    pub url: String,
    /// Mã trạng thái HTTP.
    pub status_code: u16,
    /// URL chuyển hướng nếu có.
    pub redirect_url: Option<String>,
    /// Thời gian phản hồi (ms).
    pub response_time_ms: u64,
    /// Nội dung thẻ `<title>` ngoài `<svg>`.
    pub title: String,
    /// Vị trí của thẻ `<title>` nếu có.
    pub title_pos: Option<Position>,
    /// Nội dung `meta[name="description"]`.
    pub meta_description: String,
    /// URL từ `<link rel="canonical">`.
    pub canonical: Option<String>,
    /// Chỉ thị `meta[name="robots"]`.
    pub robots_meta: Option<String>,
    /// Thẻ OpenGraph `og:title`.
    pub og_title: Option<String>,
    /// Thẻ OpenGraph `og:description`.
    pub og_description: Option<String>,
    /// Thẻ OpenGraph `og:image`.
    pub og_image: Option<String>,
    /// Thuộc tính `lang` trên `<html>`.
    pub lang: Option<String>,
    /// Nội dung `meta[name="viewport"]`.
    pub viewport: Option<String>,
    /// Danh sách văn bản các thẻ `<h1>`.
    pub h1s: Vec<String>,
    /// Tọa độ dòng/cột của từng `<h1>`.
    pub h1_positions: Vec<Position>,
    /// Thứ tự cấp độ tiêu đề `1..=6`.
    pub heading_order: Vec<u8>,
    /// Tổng số từ đếm được (có xử lý văn bản CJK/Đông Nam Á không dấu cách).
    pub word_count: usize,
    /// Văn bản hiển thị đã thu gọn khoảng trắng.
    pub body_text: String,
    /// Phát hiện vỏ ứng dụng SPA chưa render nội dung (`#root`, `#__next`, `#__nuxt`, `<app-root>`).
    pub javascript_shell: bool,
    /// Danh sách ảnh (tối đa 1.000).
    pub images: Vec<PageImage>,
    /// Danh sách liên kết khử trùng lặp theo URL đích (tối đa 1.000).
    pub links: Vec<PageLink>,
    /// Có JSON-LD (`application/ld+json`) hay không.
    pub has_structured_data: bool,
    /// Danh sách mã ngôn ngữ `hreflang`.
    pub hreflang_tags: Vec<String>,
}

fn is_spaceless_script_char(ch: char) -> bool {
    let c = ch as u32;
    (0x4E00..=0x9FFF).contains(&c) // Han / CJK
        || (0x3400..=0x4DBF).contains(&c)
        || (0x3040..=0x309F).contains(&c) // Hiragana
        || (0x30A0..=0x30FF).contains(&c) // Katakana
        || (0x0E00..=0x0E7F).contains(&c) // Thai
        || (0x0E80..=0x0EFF).contains(&c) // Lao
        || (0x1780..=0x17FF).contains(&c) // Khmer
        || (0x1000..=0x109F).contains(&c) // Myanmar
}

/// Đếm từ đa ngôn ngữ: giữ nguyên tiếng Việt/Latin tách theo khoảng trắng và phân đoạn CJK/SEA không khoảng trắng.
pub fn count_words_multilingual(text: &str) -> usize {
    let mut total = 0usize;
    for token in text.split_whitespace() {
        if token.is_empty() {
            continue;
        }
        if !token.chars().any(is_spaceless_script_char) {
            total += 1;
            continue;
        }
        // Tách cụm chữ không khoảng trắng thành từ 2 ký tự (C-J-K bigram ước lượng thuần std)
        // và giữ các chuỗi Latin/số xen kẽ thành từ riêng.
        let mut spaceless_run = 0usize;
        let mut ascii_word = false;
        for ch in token.chars() {
            if is_spaceless_script_char(ch) {
                if ascii_word {
                    total += 1;
                    ascii_word = false;
                }
                spaceless_run += 1;
            } else {
                if spaceless_run > 0 {
                    total += spaceless_run.div_ceil(2);
                    spaceless_run = 0;
                }
                if ch.is_alphanumeric() {
                    ascii_word = true;
                } else if ascii_word {
                    total += 1;
                    ascii_word = false;
                }
            }
        }
        if ascii_word {
            total += 1;
        }
        if spaceless_run > 0 {
            total += spaceless_run.div_ceil(2);
        }
    }
    total
}

fn is_non_content_tag(name: &str) -> bool {
    matches!(name, "script" | "style" | "noscript" | "svg")
}

fn is_block_tag(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "br"
            | "caption"
            | "dd"
            | "details"
            | "dialog"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "li"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "summary"
            | "table"
            | "td"
            | "th"
            | "tr"
            | "ul"
    )
}

fn heading_level(name: &str) -> Option<u8> {
    match name {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        "h4" => Some(4),
        "h5" => Some(5),
        "h6" => Some(6),
        _ => None,
    }
}

fn is_void_tag(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

#[derive(Debug, Clone)]
struct OpenAnchor {
    href: String,
    rel: String,
    text: String,
}

struct AnalyzerAcc<'a> {
    page_url: &'a str,
    src_map: &'a SourceMap<'a>,
    title: Option<String>,
    title_pos: Option<Position>,
    title_depth: usize,
    title_done: bool,
    noscript_depth: usize,
    suppress_depth: usize,
    head_depth: usize,
    body_depth: usize,
    saw_body: bool,
    meta_description: Option<String>,
    canonical: Option<String>,
    robots_meta: Option<String>,
    og_title: Option<String>,
    og_description: Option<String>,
    og_image: Option<String>,
    lang: Option<String>,
    viewport: Option<String>,
    has_structured_data: bool,
    has_app_root: bool,
    has_executable_script: bool,
    hreflang_tags: Vec<String>,
    h1s: Vec<String>,
    h1_positions: Vec<Position>,
    heading_order: Vec<u8>,
    open_h1: Option<String>,
    images: Vec<PageImage>,
    links_by_target: BTreeMap<String, PageLink>,
    link_order: Vec<String>,
    open_anchor: Option<OpenAnchor>,
    body_parts: String,
    fallback_parts: String,
}

impl<'a> AnalyzerAcc<'a> {
    fn new(page_url: &'a str, src_map: &'a SourceMap<'a>) -> Self {
        Self {
            page_url,
            src_map,
            title: None,
            title_pos: None,
            title_depth: 0,
            title_done: false,
            noscript_depth: 0,
            suppress_depth: 0,
            head_depth: 0,
            body_depth: 0,
            saw_body: false,
            meta_description: None,
            canonical: None,
            robots_meta: None,
            og_title: None,
            og_description: None,
            og_image: None,
            lang: None,
            viewport: None,
            has_structured_data: false,
            has_app_root: false,
            has_executable_script: false,
            hreflang_tags: Vec::new(),
            h1s: Vec::new(),
            h1_positions: Vec::new(),
            heading_order: Vec::new(),
            open_h1: None,
            images: Vec::new(),
            links_by_target: BTreeMap::new(),
            link_order: Vec::new(),
            open_anchor: None,
            body_parts: String::new(),
            fallback_parts: String::new(),
        }
    }

    fn add_visible_text(&mut self, text: &str) {
        if self.suppress_depth > 0 {
            return;
        }
        if self.body_depth > 0 {
            self.body_parts.push_str(text);
        } else if self.head_depth == 0 {
            self.fallback_parts.push_str(text);
        }
    }

    fn close_anchor(&mut self) {
        let Some(open) = self.open_anchor.take() else {
            return;
        };
        if self.links_by_target.len() >= MAX_EXTRACTED_LINKS {
            return;
        }
        let Some(resolved) = resolve_url(&open.href, Some(self.page_url), false) else {
            return;
        };
        if self.links_by_target.contains_key(&resolved) {
            return;
        }
        let collapsed: String = open.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let anchor: String = collapsed.chars().take(MAX_ANCHOR_CHARS).collect();
        let is_nofollow = open.rel.split_whitespace().any(|r| r == "nofollow");
        let link = PageLink {
            target_url: resolved.clone(),
            anchor: if anchor.is_empty() {
                None
            } else {
                Some(anchor)
            },
            is_internal: is_same_origin(&resolved, self.page_url),
            is_nofollow,
        };
        self.link_order.push(resolved.clone());
        self.links_by_target.insert(resolved, link);
    }

    fn handle_meta(&mut self, attrs: &BTreeMap<String, Option<String>>) {
        let content = attrs.get("content").and_then(|v| v.as_deref());
        let meta_name = attrs
            .get("name")
            .and_then(|v| v.as_deref())
            .map(str::to_ascii_lowercase);
        let property = attrs
            .get("property")
            .and_then(|v| v.as_deref())
            .map(str::to_ascii_lowercase);

        match meta_name.as_deref() {
            Some("description") if self.meta_description.is_none() => {
                self.meta_description = Some(content.unwrap_or("").trim().to_string());
            }
            Some("robots") if self.robots_meta.is_none() => {
                self.robots_meta = content.map(str::to_string);
            }
            Some("viewport") if self.viewport.is_none() => {
                self.viewport = content.map(str::to_string);
            }
            _ => {}
        }
        match property.as_deref() {
            Some("og:title") if self.og_title.is_none() => {
                self.og_title = content.map(str::to_string);
            }
            Some("og:description") if self.og_description.is_none() => {
                self.og_description = content.map(str::to_string);
            }
            Some("og:image") if self.og_image.is_none() => {
                self.og_image = content.map(str::to_string);
            }
            _ => {}
        }
    }

    fn handle_link(&mut self, attrs: &BTreeMap<String, Option<String>>) {
        let rel = attrs
            .get("rel")
            .and_then(|v| v.as_deref())
            .map(str::to_ascii_lowercase);
        let href = attrs.get("href").and_then(|v| v.as_deref());
        let hreflang = attrs.get("hreflang").and_then(|v| v.as_deref());

        if rel.as_deref() == Some("canonical") && self.canonical.is_none() {
            if let Some(h) = href {
                self.canonical =
                    resolve_url(h, Some(self.page_url), true).or_else(|| Some(h.to_string()));
            }
        } else if rel.as_deref() == Some("alternate")
            && let Some(hl) = hreflang
            && !hl.is_empty()
        {
            self.hreflang_tags.push(hl.to_string());
        }
    }

    fn step(mut self, ev: HtmlEvent<'a>) -> Self {
        match ev {
            HtmlEvent::OpenTag {
                name,
                attrs,
                self_closing,
                offset,
            } => {
                let effective_sc = self_closing || is_void_tag(&name);
                if !effective_sc && is_non_content_tag(&name) {
                    self.suppress_depth += 1;
                }
                if !effective_sc && name == "noscript" {
                    self.noscript_depth += 1;
                }
                if self.noscript_depth > 0 {
                    return self;
                }
                if is_block_tag(&name) {
                    self.add_visible_text(" ");
                }
                if self.head_depth == 0 && self.suppress_depth == 0 {
                    let id_match = attrs
                        .get("id")
                        .and_then(|v| v.as_deref())
                        .is_some_and(|id| matches!(id, "root" | "app" | "__next" | "__nuxt"));
                    if id_match || name == "app-root" {
                        self.has_app_root = true;
                    }
                }
                match name.as_str() {
                    "html" if self.lang.is_none() => {
                        self.lang = attrs
                            .get("lang")
                            .and_then(|v| v.as_deref())
                            .map(str::to_string);
                    }
                    "title" if !self.title_done && self.suppress_depth == 0 => {
                        if !effective_sc {
                            self.title_depth += 1;
                        }
                        if self.title.is_none() {
                            self.title = Some(String::new());
                            self.title_pos = Some(self.src_map.position(offset));
                        }
                    }
                    "head" if !effective_sc => self.head_depth += 1,
                    "body" if !effective_sc => {
                        self.body_depth += 1;
                        self.saw_body = true;
                    }
                    "meta" => self.handle_meta(&attrs),
                    "link" => self.handle_link(&attrs),
                    "img" if self.images.len() < MAX_EXTRACTED_IMAGES => {
                        let src = attrs
                            .get("src")
                            .and_then(|v| v.as_deref())
                            .map(str::to_string);
                        let alt = attrs
                            .get("alt")
                            .and_then(|v| v.as_deref())
                            .map(str::to_string);
                        let has_dimensions =
                            attrs.contains_key("width") && attrs.contains_key("height");
                        let loading_lazy = attrs
                            .get("loading")
                            .and_then(|v| v.as_deref())
                            .is_some_and(|v| v.eq_ignore_ascii_case("lazy"));
                        self.images.push(PageImage {
                            src,
                            alt,
                            has_dimensions,
                            loading_lazy,
                            position: self.src_map.position(offset),
                        });
                    }
                    "script" => {
                        let script_type = attrs
                            .get("type")
                            .and_then(|v| v.as_deref())
                            .map(str::to_ascii_lowercase)
                            .unwrap_or_default();
                        if matches!(
                            script_type.as_str(),
                            "" | "module" | "text/javascript" | "application/javascript"
                        ) {
                            self.has_executable_script = true;
                        }
                        if script_type == "application/ld+json" {
                            self.has_structured_data = true;
                        }
                    }
                    "a" => {
                        // Đóng ngầm thẻ <a> lồng nhau giống trình duyệt mà không cần cây DOM.
                        self.close_anchor();
                        if let Some(href) = attrs.get("href").and_then(|v| v.as_deref()) {
                            let lower = href.trim().to_ascii_lowercase();
                            if !lower.is_empty()
                                && !lower.starts_with("javascript:")
                                && !lower.starts_with("mailto:")
                                && !lower.starts_with("tel:")
                                && !lower.starts_with('#')
                            {
                                let rel = attrs
                                    .get("rel")
                                    .and_then(|v| v.as_deref())
                                    .map(str::to_ascii_lowercase)
                                    .unwrap_or_default();
                                self.open_anchor = Some(OpenAnchor {
                                    href: href.to_string(),
                                    rel,
                                    text: String::new(),
                                });
                            }
                        }
                    }
                    _ => {}
                }
                if let Some(lvl) = heading_level(&name) {
                    self.heading_order.push(lvl);
                    if lvl == 1 {
                        self.h1_positions.push(self.src_map.position(offset));
                        if self.open_h1.is_none() {
                            self.open_h1 = Some(String::new());
                        }
                    }
                }
                if effective_sc && name == "a" {
                    self.close_anchor();
                }
                self
            }
            HtmlEvent::Text { text, .. } => {
                if self.suppress_depth > 0 {
                    return self;
                }
                let decoded = decode_html_entities(text);
                if self.title_depth > 0 {
                    if let Some(t) = &mut self.title {
                        t.push_str(&decoded);
                    }
                    return self;
                }
                if let Some(h1) = &mut self.open_h1 {
                    h1.push_str(&decoded);
                }
                if let Some(a) = &mut self.open_anchor {
                    a.text.push_str(&decoded);
                }
                self.add_visible_text(&decoded);
                self
            }
            HtmlEvent::CloseTag { name, .. } => {
                if is_non_content_tag(&name) && self.suppress_depth > 0 {
                    self.suppress_depth -= 1;
                }
                if name == "noscript" && self.noscript_depth > 0 {
                    self.noscript_depth -= 1;
                    return self;
                }
                if self.noscript_depth > 0 {
                    return self;
                }
                if is_block_tag(&name) {
                    self.add_visible_text(" ");
                }
                if name == "title" && self.title_depth > 0 {
                    self.title_depth -= 1;
                    if self.title_depth == 0 {
                        self.title_done = true;
                    }
                }
                if name == "head" && self.head_depth > 0 {
                    self.head_depth -= 1;
                }
                if name == "body" && self.body_depth > 0 {
                    self.body_depth -= 1;
                }
                if name == "a" {
                    self.close_anchor();
                }
                if name == "h1"
                    && let Some(h1_text) = self.open_h1.take()
                {
                    let collapsed = h1_text.split_whitespace().collect::<Vec<_>>().join(" ");
                    self.h1s.push(collapsed);
                }
                self
            }
        }
    }

    fn finish(
        mut self,
        status_code: u16,
        response_time_ms: u64,
        redirect_url: Option<&str>,
    ) -> PageAnalysis {
        self.close_anchor();
        if let Some(h1_text) = self.open_h1.take() {
            let collapsed = h1_text.split_whitespace().collect::<Vec<_>>().join(" ");
            self.h1s.push(collapsed);
        }
        let raw_text = if self.saw_body {
            self.body_parts
        } else {
            self.fallback_parts
        };
        let body_text = raw_text.split_whitespace().collect::<Vec<_>>().join(" ");
        let word_count = count_words_multilingual(&body_text);
        let title_clean = self
            .title
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let links: Vec<PageLink> = self
            .link_order
            .iter()
            .filter_map(|k| self.links_by_target.remove(k))
            .collect();
        let javascript_shell = self.has_app_root
            && self.has_executable_script
            && word_count < 20
            && self.heading_order.is_empty()
            && links.is_empty()
            && self.images.is_empty();

        PageAnalysis {
            url: self.page_url.to_string(),
            status_code,
            redirect_url: redirect_url.map(str::to_string),
            response_time_ms,
            title: title_clean,
            title_pos: self.title_pos,
            meta_description: self.meta_description.unwrap_or_default(),
            canonical: self.canonical,
            robots_meta: self.robots_meta,
            og_title: self.og_title,
            og_description: self.og_description,
            og_image: self.og_image,
            lang: self.lang,
            viewport: self.viewport,
            h1s: self.h1s,
            h1_positions: self.h1_positions,
            heading_order: self.heading_order,
            word_count,
            body_text,
            javascript_shell,
            images: self.images,
            links,
            has_structured_data: self.has_structured_data,
            hreflang_tags: self.hreflang_tags,
        }
    }
}

/// Phân tích HTML một lượt bằng `Iterator::fold` mà không dựng cây DOM.
pub fn analyze_html(
    html: &str,
    page_url: &str,
    status_code: u16,
    response_time_ms: u64,
    redirect_url: Option<&str>,
) -> PageAnalysis {
    let src_map = SourceMap::new(html);
    HtmlTokenIter::new(html)
        .fold(AnalyzerAcc::new(page_url, &src_map), |acc, ev| acc.step(ev))
        .finish(status_code, response_time_ms, redirect_url)
}

// ============================================================================
// BƯỚC 3: AUDITISSUETYPE ADT (37 LOẠI = 33 + 4), AUDITREPORT MONOID & RENDERDIFF
// ============================================================================

/// Mức độ nghiêm trọng của phát hiện kiểm toán (xếp Critical < Warning < Info).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueSeverity {
    Critical,
    Warning,
    Info,
}

/// Mô tả tĩnh của từng loại lỗi kiểm toán SEO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssueDescriptor {
    pub id: &'static str,
    pub severity: IssueSeverity,
    pub title: &'static str,
    pub penalty: u32,
}

/// 33 biến thể từ `every-app/open-seo` kết hợp 4 quy tắc chuyên sâu từ `TahaHachana/OpenSEO` (tổng 37 biến thể).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditIssueType {
    BlockedPage,
    ServerError,
    BrokenInternalLink,
    MissingTitle,
    JavascriptRenderingSuspected,
    RateLimitedPage,
    CrawlRateLimited,
    CrawlTimeLimit,
    CrawlCreditsExhausted,
    CrawlPageLimit,
    BrokenPage,
    DuplicateTitle,
    DuplicateMetaDescription,
    DuplicateContent,
    MissingMetaDescription,
    MissingH1,
    MultipleH1,
    RedirectChain,
    RedirectLoop,
    CanonicalConflict,
    ThinContent,
    ImagesMissingAlt,
    OrphanPage,
    NoOutgoingLinks,
    TitleTooLong,
    TitleTooShort,
    MetaDescriptionTooLong,
    MetaDescriptionTooShort,
    HeadingOrderSkip,
    SlowResponse,
    NoindexPage,
    CanonicalizedPage,
    DeepPage,
    ViewportMissing,
    ZoomDisabled,
    HstsMissing,
    LazyFirstImage,
}

impl AuditIssueType {
    /// Bảng mô tả hằng biên dịch `const fn` ánh xạ biến thể ADT sang mã quy tắc và trọng số phạt.
    pub const fn descriptor(self) -> IssueDescriptor {
        match self {
            Self::BlockedPage => IssueDescriptor {
                id: "blocked-page",
                severity: IssueSeverity::Critical,
                title: "Crawler bị chặn",
                penalty: 15,
            },
            Self::ServerError => IssueDescriptor {
                id: "server-error",
                severity: IssueSeverity::Critical,
                title: "Lỗi máy chủ (5xx)",
                penalty: 15,
            },
            Self::BrokenInternalLink => IssueDescriptor {
                id: "broken-internal-link",
                severity: IssueSeverity::Critical,
                title: "Liên kết nội bộ bị gãy",
                penalty: 12,
            },
            Self::MissingTitle => IssueDescriptor {
                id: "missing-title",
                severity: IssueSeverity::Critical,
                title: "Thiếu thẻ title",
                penalty: 12,
            },
            Self::JavascriptRenderingSuspected => IssueDescriptor {
                id: "javascript-rendering-suspected",
                severity: IssueSeverity::Warning,
                title: "Trang phụ thuộc JavaScript để hiển thị nội dung",
                penalty: 5,
            },
            Self::RateLimitedPage => IssueDescriptor {
                id: "rate-limited-page",
                severity: IssueSeverity::Warning,
                title: "Trang bị giới hạn tốc độ (429)",
                penalty: 4,
            },
            Self::CrawlRateLimited => IssueDescriptor {
                id: "crawl-rate-limited",
                severity: IssueSeverity::Warning,
                title: "Phiên crawl dừng sớm do 429",
                penalty: 4,
            },
            Self::CrawlTimeLimit => IssueDescriptor {
                id: "crawl-time-limit",
                severity: IssueSeverity::Warning,
                title: "Phiên crawl chạm giới hạn thời gian",
                penalty: 4,
            },
            Self::CrawlCreditsExhausted => IssueDescriptor {
                id: "crawl-credits-exhausted",
                severity: IssueSeverity::Warning,
                title: "Phiên crawl hết ngân sách render",
                penalty: 4,
            },
            Self::CrawlPageLimit => IssueDescriptor {
                id: "crawl-page-limit",
                severity: IssueSeverity::Warning,
                title: "Phiên crawl chạm giới hạn số trang",
                penalty: 4,
            },
            Self::BrokenPage => IssueDescriptor {
                id: "broken-page",
                severity: IssueSeverity::Warning,
                title: "Trang trả về lỗi khách (4xx)",
                penalty: 6,
            },
            Self::DuplicateTitle => IssueDescriptor {
                id: "duplicate-title",
                severity: IssueSeverity::Warning,
                title: "Trùng lặp thẻ title",
                penalty: 4,
            },
            Self::DuplicateMetaDescription => IssueDescriptor {
                id: "duplicate-meta-description",
                severity: IssueSeverity::Warning,
                title: "Trùng lặp meta description",
                penalty: 4,
            },
            Self::DuplicateContent => IssueDescriptor {
                id: "duplicate-content",
                severity: IssueSeverity::Warning,
                title: "Trùng lặp nội dung trang",
                penalty: 5,
            },
            Self::MissingMetaDescription => IssueDescriptor {
                id: "missing-meta-description",
                severity: IssueSeverity::Warning,
                title: "Thiếu meta description",
                penalty: 4,
            },
            Self::MissingH1 => IssueDescriptor {
                id: "missing-h1",
                severity: IssueSeverity::Warning,
                title: "Thiếu tiêu đề H1",
                penalty: 4,
            },
            Self::MultipleH1 => IssueDescriptor {
                id: "multiple-h1",
                severity: IssueSeverity::Warning,
                title: "Có nhiều hơn một thẻ H1",
                penalty: 3,
            },
            Self::RedirectChain => IssueDescriptor {
                id: "redirect-chain",
                severity: IssueSeverity::Warning,
                title: "Chuỗi chuyển hướng nhiều bước",
                penalty: 4,
            },
            Self::RedirectLoop => IssueDescriptor {
                id: "redirect-loop",
                severity: IssueSeverity::Warning,
                title: "Vòng lặp chuyển hướng",
                penalty: 8,
            },
            Self::CanonicalConflict => IssueDescriptor {
                id: "canonical-conflict",
                severity: IssueSeverity::Warning,
                title: "Xung đột tín hiệu canonical HTML và HTTP",
                penalty: 5,
            },
            Self::ThinContent => IssueDescriptor {
                id: "thin-content",
                severity: IssueSeverity::Warning,
                title: "Nội dung mỏng (< 150 từ)",
                penalty: 4,
            },
            Self::ImagesMissingAlt => IssueDescriptor {
                id: "images-missing-alt",
                severity: IssueSeverity::Warning,
                title: "Ảnh thiếu thuộc tính alt",
                penalty: 3,
            },
            Self::OrphanPage => IssueDescriptor {
                id: "orphan-page",
                severity: IssueSeverity::Warning,
                title: "Trang mồ côi không có liên kết trỏ tới",
                penalty: 4,
            },
            Self::NoOutgoingLinks => IssueDescriptor {
                id: "no-outgoing-links",
                severity: IssueSeverity::Warning,
                title: "Trang ngõ cụt không có liên kết đi ra",
                penalty: 3,
            },
            Self::TitleTooLong => IssueDescriptor {
                id: "title-too-long",
                severity: IssueSeverity::Info,
                title: "Thẻ title quá dài (> 60 ký tự)",
                penalty: 1,
            },
            Self::TitleTooShort => IssueDescriptor {
                id: "title-too-short",
                severity: IssueSeverity::Info,
                title: "Thẻ title quá ngắn (< 10 ký tự)",
                penalty: 1,
            },
            Self::MetaDescriptionTooLong => IssueDescriptor {
                id: "meta-description-too-long",
                severity: IssueSeverity::Info,
                title: "Meta description quá dài (> 160 ký tự)",
                penalty: 1,
            },
            Self::MetaDescriptionTooShort => IssueDescriptor {
                id: "meta-description-too-short",
                severity: IssueSeverity::Info,
                title: "Meta description quá ngắn (< 70 ký tự)",
                penalty: 1,
            },
            Self::HeadingOrderSkip => IssueDescriptor {
                id: "heading-order-skip",
                severity: IssueSeverity::Info,
                title: "Cấp độ heading nhảy cóc",
                penalty: 1,
            },
            Self::SlowResponse => IssueDescriptor {
                id: "slow-response",
                severity: IssueSeverity::Info,
                title: "Phản hồi máy chủ chậm (> 1.5s)",
                penalty: 1,
            },
            Self::NoindexPage => IssueDescriptor {
                id: "noindex-page",
                severity: IssueSeverity::Info,
                title: "Trang đặt chỉ thị noindex",
                penalty: 0,
            },
            Self::CanonicalizedPage => IssueDescriptor {
                id: "canonicalized-page",
                severity: IssueSeverity::Info,
                title: "Trang trỏ canonical sang URL khác",
                penalty: 0,
            },
            Self::DeepPage => IssueDescriptor {
                id: "deep-page",
                severity: IssueSeverity::Info,
                title: "Trang nằm sâu (>= 5 bước nhấn)",
                penalty: 1,
            },
            Self::ViewportMissing => IssueDescriptor {
                id: "viewport-missing",
                severity: IssueSeverity::Warning,
                title: "Thiếu meta viewport di động",
                penalty: 3,
            },
            Self::ZoomDisabled => IssueDescriptor {
                id: "zoom-disabled",
                severity: IssueSeverity::Warning,
                title: "Cấm người dùng phóng to trên viewport",
                penalty: 3,
            },
            Self::HstsMissing => IssueDescriptor {
                id: "hsts-missing",
                severity: IssueSeverity::Info,
                title: "HTTPS thiếu header Strict-Transport-Security",
                penalty: 1,
            },
            Self::LazyFirstImage => IssueDescriptor {
                id: "lazy-first-image",
                severity: IssueSeverity::Info,
                title: "Ảnh đầu trang (LCP) đặt loading=lazy",
                penalty: 1,
            },
        }
    }
}

/// Một phát hiện kiểm toán cụ thể gắn với URL, khóa khử trùng lặp và vị trí nguồn.
#[derive(Debug, Clone)]
pub struct Finding {
    pub issue_type: AuditIssueType,
    pub severity: IssueSeverity,
    pub page_url: String,
    pub dedupe_key: String,
    pub message: String,
    pub position: Option<Position>,
}

impl Finding {
    /// Khởi tạo phát hiện kiểm toán gắn sẵn severity từ `AuditIssueType::descriptor`.
    pub fn new(
        issue_type: AuditIssueType,
        page_url: impl Into<String>,
        dedupe_key: impl Into<String>,
        message: impl Into<String>,
        position: Option<Position>,
    ) -> Self {
        Self {
            severity: issue_type.descriptor().severity,
            issue_type,
            page_url: page_url.into(),
            dedupe_key: dedupe_key.into(),
            message: message.into(),
            position,
        }
    }
}

impl PartialEq for Finding {
    fn eq(&self, other: &Self) -> bool {
        (
            self.severity,
            self.issue_type,
            &self.page_url,
            &self.dedupe_key,
        ) == (
            other.severity,
            other.issue_type,
            &other.page_url,
            &other.dedupe_key,
        )
    }
}

impl Eq for Finding {}

impl PartialOrd for Finding {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Finding {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (
            self.severity,
            self.issue_type,
            &self.page_url,
            &self.dedupe_key,
        )
            .cmp(&(
                other.severity,
                other.issue_type,
                &other.page_url,
                &other.dedupe_key,
            ))
    }
}

/// Bộ đếm cộng tính theo mức độ nghiêm trọng (thỏa Monoid cộng).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeverityCounts {
    pub critical: usize,
    pub warning: usize,
    pub info: usize,
}

impl SeverityCounts {
    /// Tổng số phát hiện trên cả 3 mức.
    pub const fn total(self) -> usize {
        self.critical + self.warning + self.info
    }
}

impl Monoid for SeverityCounts {
    fn empty() -> Self {
        Self {
            critical: 0,
            warning: 0,
            info: 0,
        }
    }

    fn combine(&self, other: &Self) -> Self {
        Self {
            critical: self.critical.saturating_add(other.critical),
            warning: self.warning.saturating_add(other.warning),
            info: self.info.saturating_add(other.info),
        }
    }
}

/// Tổng điểm phạt bão hòa để suy ra điểm sức khỏe trang/site trong `0..=100`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PenaltySum(pub u32);

impl PenaltySum {
    /// Tính điểm sức khỏe `100 - min(100, sum)`.
    pub const fn health_score(self) -> u8 {
        let clamped = if self.0 > 100 { 100 } else { self.0 };
        (100 - clamped) as u8
    }
}

impl Monoid for PenaltySum {
    fn empty() -> Self {
        Self(0)
    }

    fn combine(&self, other: &Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// Báo cáo kiểm toán bất biến tạo thành Vị nhóm giao hoán và lũy đẳng (`BTreeSet` dedup + đồng cấu `SeverityCounts`/`PenaltySum`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    findings: BTreeSet<Finding>,
    counts: SeverityCounts,
    penalty: PenaltySum,
}

impl AuditReport {
    /// Dựng báo cáo từ một phát hiện đơn lẻ.
    pub fn from_finding(finding: Finding) -> Self {
        Self::from_findings(std::iter::once(finding))
    }

    /// Dựng báo cáo từ tập các phát hiện (tự khử trùng lặp và đồng bộ bộ đếm).
    pub fn from_findings(iter: impl IntoIterator<Item = Finding>) -> Self {
        let findings: BTreeSet<Finding> = iter.into_iter().collect();
        Self::from_set(findings)
    }

    fn from_set(findings: BTreeSet<Finding>) -> Self {
        let mut counts = SeverityCounts::empty();
        let mut penalty = PenaltySum::empty();
        for f in &findings {
            let desc = f.issue_type.descriptor();
            let c = match desc.severity {
                IssueSeverity::Critical => SeverityCounts {
                    critical: 1,
                    warning: 0,
                    info: 0,
                },
                IssueSeverity::Warning => SeverityCounts {
                    critical: 0,
                    warning: 1,
                    info: 0,
                },
                IssueSeverity::Info => SeverityCounts {
                    critical: 0,
                    warning: 0,
                    info: 1,
                },
            };
            counts = counts.combine(&c);
            penalty = penalty.combine(&PenaltySum(desc.penalty));
        }
        Self {
            findings,
            counts,
            penalty,
        }
    }

    /// Tập phát hiện đã sắp thứ tự tất định.
    pub fn findings(&self) -> &BTreeSet<Finding> {
        &self.findings
    }

    /// Bộ đếm theo mức độ nghiêm trọng.
    pub const fn counts(&self) -> SeverityCounts {
        self.counts
    }

    /// Tổng điểm phạt đã cộng dồn từ các phát hiện duy nhất.
    pub const fn penalty(&self) -> PenaltySum {
        self.penalty
    }

    /// Điểm sức khỏe SEO tổng hợp `0..=100`.
    pub const fn health_score(&self) -> u8 {
        self.penalty.health_score()
    }
}

impl Monoid for AuditReport {
    fn empty() -> Self {
        Self {
            findings: BTreeSet::new(),
            counts: SeverityCounts::empty(),
            penalty: PenaltySum::empty(),
        }
    }

    fn combine(&self, other: &Self) -> Self {
        let merged: BTreeSet<Finding> = self.findings.union(&other.findings).cloned().collect();
        Self::from_set(merged)
    }
}

/// Dữ liệu đầy đủ của một trang đã crawl xong để chạy bộ kiểm toán từng trang thuần hàm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrawledPage {
    pub url: String,
    pub fetch_class: FetchClass,
    pub is_html: bool,
    pub is_indexable: bool,
    pub x_robots_tag: Option<String>,
    pub header_canonical: Option<String>,
    pub has_hsts: bool,
    pub crawl_depth: Option<u32>,
    pub in_sitemap: bool,
    pub analysis: PageAnalysis,
}

fn has_heading_level_skip(heading_order: &[u8]) -> bool {
    heading_order.windows(2).any(|w| w[1] > w[0] + 1)
}

fn issue_when(
    cond: bool,
    issue_type: AuditIssueType,
    url: &str,
    msg: impl FnOnce() -> String,
    pos: Option<Position>,
) -> AuditReport {
    if cond {
        AuditReport::from_finding(Finding::new(issue_type, url, "", msg(), pos))
    } else {
        AuditReport::empty()
    }
}

/// Bộ quy tắc kiểm toán thuần hàm chạy trên một trang đã phân tích mà không đụng DOM hay mạng.
pub fn run_page_reporters(page: &CrawledPage) -> AuditReport {
    let url = &page.url;
    let a = &page.analysis;

    match page.fetch_class {
        FetchClass::Blocked => {
            return AuditReport::from_finding(Finding::new(
                AuditIssueType::BlockedPage,
                url,
                "",
                format!("HTTP {} bị tường lửa bot chặn", a.status_code),
                None,
            ));
        }
        FetchClass::RateLimited => {
            return AuditReport::from_finding(Finding::new(
                AuditIssueType::RateLimitedPage,
                url,
                "",
                "Máy chủ trả về 429 quá số lần thử lại",
                None,
            ));
        }
        FetchClass::Error => return AuditReport::empty(),
        FetchClass::Ok => {}
    }

    if a.status_code >= 500 {
        return AuditReport::from_finding(Finding::new(
            AuditIssueType::ServerError,
            url,
            "",
            format!("HTTP {}", a.status_code),
            None,
        ));
    }
    if a.status_code >= 400 {
        return AuditReport::from_finding(Finding::new(
            AuditIssueType::BrokenPage,
            url,
            "",
            format!("HTTP {}", a.status_code),
            None,
        ));
    }
    if a.status_code >= 300 {
        return AuditReport::empty();
    }

    let mut report = issue_when(
        a.response_time_ms > 1_500,
        AuditIssueType::SlowResponse,
        url,
        || format!("TTFB {} ms > 1500 ms", a.response_time_ms),
        None,
    );

    if url.starts_with("https://") && !page.has_hsts {
        report = report.combine(&AuditReport::from_finding(Finding::new(
            AuditIssueType::HstsMissing,
            url,
            "",
            "Thiếu header Strict-Transport-Security trên HTTPS",
            None,
        )));
    }

    if !page.is_html {
        return report;
    }

    let effective_canonical = a.canonical.as_deref().or(page.header_canonical.as_deref());

    report = fold_monoid([
        report,
        issue_when(
            !page.is_indexable,
            AuditIssueType::NoindexPage,
            url,
            || {
                format!(
                    "robots={:?}, x-robots={:?}",
                    a.robots_meta, page.x_robots_tag
                )
            },
            None,
        ),
        issue_when(
            matches!(
                (&a.canonical, &page.header_canonical),
                (Some(h), Some(hdr)) if h != hdr
            ),
            AuditIssueType::CanonicalConflict,
            url,
            || {
                format!(
                    "HTML canonical ({}) ≠ HTTP Link ({})",
                    a.canonical.as_deref().unwrap_or(""),
                    page.header_canonical.as_deref().unwrap_or("")
                )
            },
            None,
        ),
        issue_when(
            effective_canonical.is_some_and(|c| c != url),
            AuditIssueType::CanonicalizedPage,
            url,
            || format!("Canonical trỏ tới {}", effective_canonical.unwrap_or("")),
            None,
        ),
        issue_when(
            page.crawl_depth.is_some_and(|d| d >= 5),
            AuditIssueType::DeepPage,
            url,
            || format!("Độ sâu nhấp chuột = {}", page.crawl_depth.unwrap_or(0)),
            None,
        ),
    ]);

    if a.javascript_shell {
        return report.combine(&AuditReport::from_finding(Finding::new(
            AuditIssueType::JavascriptRenderingSuspected,
            url,
            "",
            format!("Vỏ ứng dụng SPA với {} từ", a.word_count),
            None,
        )));
    }

    let title_report = if a.title.is_empty() {
        AuditReport::from_finding(Finding::new(
            AuditIssueType::MissingTitle,
            url,
            "",
            "Trang HTML không có thẻ <title>",
            a.title_pos,
        ))
    } else if a.title.chars().count() > 60 {
        AuditReport::from_finding(Finding::new(
            AuditIssueType::TitleTooLong,
            url,
            "",
            format!("Độ dài title = {} > 60", a.title.chars().count()),
            a.title_pos,
        ))
    } else if a.title.chars().count() < 10 {
        AuditReport::from_finding(Finding::new(
            AuditIssueType::TitleTooShort,
            url,
            "",
            format!("Độ dài title = {} < 10", a.title.chars().count()),
            a.title_pos,
        ))
    } else {
        AuditReport::empty()
    };

    let desc_report = if a.meta_description.is_empty() {
        AuditReport::from_finding(Finding::new(
            AuditIssueType::MissingMetaDescription,
            url,
            "",
            "Thiếu meta description",
            None,
        ))
    } else if a.meta_description.chars().count() > 160 {
        AuditReport::from_finding(Finding::new(
            AuditIssueType::MetaDescriptionTooLong,
            url,
            "",
            format!(
                "Độ dài meta description = {} > 160",
                a.meta_description.chars().count()
            ),
            None,
        ))
    } else if a.meta_description.chars().count() < 70 {
        AuditReport::from_finding(Finding::new(
            AuditIssueType::MetaDescriptionTooShort,
            url,
            "",
            format!(
                "Độ dài meta description = {} < 70",
                a.meta_description.chars().count()
            ),
            None,
        ))
    } else {
        AuditReport::empty()
    };

    let h1_report = if a.h1s.is_empty() {
        AuditReport::from_finding(Finding::new(
            AuditIssueType::MissingH1,
            url,
            "",
            "Thiếu tiêu đề <h1>",
            None,
        ))
    } else if a.h1s.len() > 1 {
        AuditReport::from_finding(Finding::new(
            AuditIssueType::MultipleH1,
            url,
            "",
            format!("Có {} thẻ <h1>", a.h1s.len()),
            a.h1_positions.get(1).copied(),
        ))
    } else {
        AuditReport::empty()
    };

    let missing_alt_pos = a
        .images
        .iter()
        .find(|img| img.alt.is_none())
        .map(|img| img.position);
    let lazy_first = a.images.first().filter(|img| img.loading_lazy);
    let viewport_lower = a
        .viewport
        .as_deref()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let zoom_disabled =
        viewport_lower.contains("user-scalable=no") || viewport_lower.contains("maximum-scale=1");

    fold_monoid([
        report,
        title_report,
        desc_report,
        h1_report,
        issue_when(
            has_heading_level_skip(&a.heading_order),
            AuditIssueType::HeadingOrderSkip,
            url,
            || format!("Thứ tự heading: {:?}", a.heading_order),
            None,
        ),
        issue_when(
            page.is_indexable && a.word_count < 150,
            AuditIssueType::ThinContent,
            url,
            || format!("Số từ = {} < 150", a.word_count),
            None,
        ),
        issue_when(
            missing_alt_pos.is_some(),
            AuditIssueType::ImagesMissingAlt,
            url,
            || {
                let count = a.images.iter().filter(|i| i.alt.is_none()).count();
                format!("{count}/{} ảnh thiếu alt", a.images.len())
            },
            missing_alt_pos,
        ),
        issue_when(
            page.is_indexable && a.links.is_empty(),
            AuditIssueType::NoOutgoingLinks,
            url,
            || "Trang có 0 liên kết đi ra".to_string(),
            None,
        ),
        issue_when(
            a.viewport.is_none(),
            AuditIssueType::ViewportMissing,
            url,
            || "Thiếu <meta name=\"viewport\">".to_string(),
            None,
        ),
        issue_when(
            zoom_disabled,
            AuditIssueType::ZoomDisabled,
            url,
            || format!("Viewport chặn zoom: {viewport_lower}"),
            None,
        ),
        issue_when(
            lazy_first.is_some(),
            AuditIssueType::LazyFirstImage,
            url,
            || "Ảnh đầu tiên đặt loading=lazy làm chậm LCP".to_string(),
            lazy_first.map(|i| i.position),
        ),
    ])
}

/// Trường dữ liệu có thể thay đổi sau khi trình duyệt chạy JavaScript (`TahaHachana/OpenSEO`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiffField {
    Url,
    Title,
    MetaDescription,
    Canonical,
    Robots,
    H1,
}

/// Khác biệt của từng trường giữa HTML thô và DOM đã render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDiff {
    pub field: DiffField,
    pub raw: Vec<String>,
    pub rendered: Vec<String>,
    pub changed: bool,
}

/// Kết quả đối chiếu HTML thô vs DOM đã chạy JavaScript (`RenderDiff`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderDiff {
    pub fields: Vec<FieldDiff>,
    pub links_added: Vec<String>,
    pub links_removed: Vec<String>,
}

impl RenderDiff {
    fn same_squashed(a: &[String], b: &[String]) -> bool {
        let squash = |list: &[String]| -> Vec<String> {
            list.iter()
                .map(|s| s.split_whitespace().collect::<String>())
                .collect()
        };
        squash(a) == squash(b)
    }

    fn opt_list(opt: &Option<String>) -> Vec<String> {
        opt.iter().cloned().collect()
    }

    fn str_list(val: &str) -> Vec<String> {
        if val.is_empty() {
            Vec::new()
        } else {
            vec![val.to_string()]
        }
    }

    fn strip_fragment(url: &str) -> String {
        resolve_url(url, None, true)
            .unwrap_or_else(|| url.split('#').next().unwrap_or(url).to_string())
    }

    /// So sánh HTML thô với kết quả DOM đã chạy JavaScript (bỏ qua khác biệt khoảng trắng thuần túy và `#fragment`).
    pub fn compare(
        raw: &PageAnalysis,
        raw_url: &str,
        rendered: &PageAnalysis,
        rendered_url: &str,
    ) -> Self {
        let make_field = |field: DiffField, raw_v: Vec<String>, rend_v: Vec<String>| FieldDiff {
            field,
            changed: !Self::same_squashed(&raw_v, &rend_v),
            raw: raw_v,
            rendered: rend_v,
        };

        let fields = vec![
            make_field(
                DiffField::Url,
                vec![Self::strip_fragment(raw_url)],
                vec![Self::strip_fragment(rendered_url)],
            ),
            make_field(
                DiffField::Title,
                Self::str_list(&raw.title),
                Self::str_list(&rendered.title),
            ),
            make_field(
                DiffField::MetaDescription,
                Self::str_list(&raw.meta_description),
                Self::str_list(&rendered.meta_description),
            ),
            make_field(
                DiffField::Canonical,
                Self::opt_list(&raw.canonical),
                Self::opt_list(&rendered.canonical),
            ),
            make_field(
                DiffField::Robots,
                Self::opt_list(&raw.robots_meta),
                Self::opt_list(&rendered.robots_meta),
            ),
            make_field(DiffField::H1, raw.h1s.clone(), rendered.h1s.clone()),
        ];

        let raw_links: BTreeSet<&str> = raw.links.iter().map(|l| l.target_url.as_str()).collect();
        let rend_links: BTreeSet<&str> = rendered
            .links
            .iter()
            .map(|l| l.target_url.as_str())
            .collect();

        let links_added = rend_links
            .difference(&raw_links)
            .map(|s| (*s).to_string())
            .collect();
        let links_removed = raw_links
            .difference(&rend_links)
            .map(|s| (*s).to_string())
            .collect();

        Self {
            fields,
            links_added,
            links_removed,
        }
    }

    /// Có bất kỳ thay đổi nào về trường hoặc liên kết sau khi JS chạy hay không.
    pub fn has_changes(&self) -> bool {
        self.fields.iter().any(|f| f.changed)
            || !self.links_added.is_empty()
            || !self.links_removed.is_empty()
    }
}

// ============================================================================
// BƯỚC 4: SITEGRAPH — TRÙNG LẶP, CHUỖI/VÒNG REDIRECT, GÃY LINK & TRANG MỒ CÔI
// ============================================================================

/// Bản ghi gọn của một trang để kiểm tra liên kết và trùng lặp toàn site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlimPage {
    pub url: String,
    pub status_code: u16,
    pub fetch_class: FetchClass,
    pub title: String,
    pub meta_description: String,
    pub content_hash: String,
    pub redirect_url: Option<String>,
    pub word_count: usize,
    pub is_indexable: bool,
    pub canonical_url: Option<String>,
    pub header_canonical_url: Option<String>,
}

impl SlimPage {
    /// Tạo bản ghi gọn từ một trang đã crawl xong.
    pub fn from_crawled(page: &CrawledPage) -> Self {
        let content_hash = if page.analysis.word_count > 0 {
            fnv1a_hex(&page.analysis.body_text)
        } else {
            String::new()
        };
        Self {
            url: page.url.clone(),
            status_code: page.analysis.status_code,
            fetch_class: page.fetch_class,
            title: page.analysis.title.clone(),
            meta_description: page.analysis.meta_description.clone(),
            content_hash,
            redirect_url: page.analysis.redirect_url.clone(),
            word_count: page.analysis.word_count,
            is_indexable: page.is_indexable,
            canonical_url: page.analysis.canonical.clone(),
            header_canonical_url: page.header_canonical.clone(),
        }
    }

    fn is_ok_2xx(&self) -> bool {
        self.fetch_class == FetchClass::Ok && (200..300).contains(&self.status_code)
    }

    /// Loại trừ các trang `noindex` hoặc đã tự chuẩn hóa canonical sang URL khác.
    fn is_duplicate_candidate(&self) -> bool {
        if !self.is_ok_2xx() || !self.is_indexable {
            return false;
        }
        let eff = self
            .canonical_url
            .as_deref()
            .or(self.header_canonical_url.as_deref());
        eff.is_none_or(|c| c == self.url)
    }
}

/// Đồ thị liên kết bất biến toàn trang dùng `BTreeMap`/`BTreeSet` tất định.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteGraph {
    pub pages: BTreeMap<String, SlimPage>,
    pub out_links: BTreeMap<String, BTreeSet<String>>,
    pub crawl_complete: bool,
    pub link_graph_complete: bool,
}

impl SiteGraph {
    /// Xây dựng đồ thị liên kết từ danh sách các trang đã thu thập.
    pub fn from_crawled(
        crawled: &[CrawledPage],
        crawl_complete: bool,
        link_graph_complete: bool,
    ) -> Self {
        let mut pages = BTreeMap::new();
        let mut out_links = BTreeMap::new();
        for p in crawled {
            pages.insert(p.url.clone(), SlimPage::from_crawled(p));
            let targets: BTreeSet<String> = p
                .analysis
                .links
                .iter()
                .filter(|l| l.is_internal)
                .map(|l| l.target_url.clone())
                .collect();
            out_links.insert(p.url.clone(), targets);
        }
        Self {
            pages,
            out_links,
            crawl_complete,
            link_graph_complete,
        }
    }

    /// Nhóm trùng lặp title, meta description và nội dung (bỏ qua trang `noindex` và trang canonicalized).
    pub fn find_duplicates(&self) -> AuditReport {
        let candidates: Vec<&SlimPage> = self
            .pages
            .values()
            .filter(|p| p.is_duplicate_candidate())
            .collect();

        let group_emit =
            |key_fn: fn(&SlimPage) -> Option<&str>, issue: AuditIssueType| -> AuditReport {
                let mut groups: BTreeMap<&str, Vec<&SlimPage>> = BTreeMap::new();
                for p in &candidates {
                    if let Some(k) = key_fn(p)
                        && !k.is_empty()
                    {
                        groups.entry(k).or_default().push(p);
                    }
                }
                let mut findings = Vec::new();
                for group in groups.values() {
                    if group.len() < 2 {
                        continue;
                    }
                    for p in group {
                        let peers: Vec<&str> = group
                            .iter()
                            .filter(|o| o.url != p.url)
                            .take(3)
                            .map(|o| o.url.as_str())
                            .collect();
                        findings.push(Finding::new(
                            issue,
                            &p.url,
                            "",
                            format!(
                                "Nhóm {} trang trùng; ví dụ: {}",
                                group.len(),
                                peers.join(", ")
                            ),
                            None,
                        ));
                    }
                }
                AuditReport::from_findings(findings)
            };

        fold_monoid([
            group_emit(
                |p| {
                    if p.title.is_empty() {
                        None
                    } else {
                        Some(&p.title)
                    }
                },
                AuditIssueType::DuplicateTitle,
            ),
            group_emit(
                |p| {
                    if p.meta_description.is_empty() {
                        None
                    } else {
                        Some(&p.meta_description)
                    }
                },
                AuditIssueType::DuplicateMetaDescription,
            ),
            group_emit(
                |p| {
                    if p.word_count > 0 && !p.content_hash.is_empty() {
                        Some(&p.content_hash)
                    } else {
                        None
                    }
                },
                AuditIssueType::DuplicateContent,
            ),
        ])
    }

    /// Phát hiện chuỗi redirect (lượt 1 từ đầu bậc vào 0) và vòng lặp không đầu (`a<->b`, `a->a` ở lượt 2).
    pub fn find_redirect_chains_and_loops(&self) -> AuditReport {
        let mut redirects: BTreeMap<&str, &str> = BTreeMap::new();
        for (url, page) in &self.pages {
            if (300..400).contains(&page.status_code)
                && let Some(target) = &page.redirect_url
            {
                redirects.insert(url.as_str(), target.as_str());
            }
        }
        let redirect_targets: BTreeSet<&str> = redirects.values().copied().collect();
        let mut walked: BTreeSet<&str> = BTreeSet::new();
        let mut findings = Vec::new();

        // Lượt 1: duyệt từ các đỉnh đầu chuỗi (bậc vào = 0) để chuỗi N-hop chỉ phát đúng 1 lỗi.
        for (&head, &first_target) in &redirects {
            if redirect_targets.contains(head) {
                continue;
            }
            let mut hops: Vec<&str> = vec![head];
            let mut seen: BTreeSet<&str> = BTreeSet::from([head]);
            walked.insert(head);
            let mut current = Some(first_target);
            let mut is_loop = false;

            while let Some(cur) = current {
                if seen.contains(cur) {
                    hops.push(cur);
                    is_loop = true;
                    break;
                }
                hops.push(cur);
                seen.insert(cur);
                if redirects.contains_key(cur) {
                    walked.insert(cur);
                }
                current = redirects.get(cur).copied();
            }

            if is_loop {
                findings.push(Finding::new(
                    AuditIssueType::RedirectLoop,
                    head,
                    "",
                    format!("Vòng lặp chuyển hướng: {}", hops.join(" -> ")),
                    None,
                ));
            } else if hops.len() > 2 {
                findings.push(Finding::new(
                    AuditIssueType::RedirectChain,
                    head,
                    "",
                    format!("Chuỗi {} bước: {}", hops.len() - 1, hops.join(" -> ")),
                    None,
                ));
            }
        }

        // Lượt 2: bắt các chu trình thuần túy không có đỉnh đầu (mọi đỉnh đều có bậc vào >= 1).
        for &url in redirects.keys() {
            if walked.contains(url) {
                continue;
            }
            let mut cycle = Vec::new();
            let mut cur = Some(url);
            while let Some(node) = cur
                && !walked.contains(node)
            {
                walked.insert(node);
                cycle.push(node);
                cur = redirects.get(node).copied();
            }
            cycle.push(url);
            findings.push(Finding::new(
                AuditIssueType::RedirectLoop,
                url,
                "",
                format!("Chu trình không đầu: {}", cycle.join(" -> ")),
                None,
            ));
        }

        AuditReport::from_findings(findings)
    }

    /// Tìm liên kết nội bộ trỏ tới trang đã crawl bị lỗi `>= 400`, loại trừ mục tiêu WAF-blocked (`403`).
    pub fn find_broken_internal_links(&self, issue_cap: usize) -> AuditReport {
        let mut findings = Vec::new();
        'outer: for (source_url, targets) in &self.out_links {
            for target_url in targets {
                let Some(target_page) = self.pages.get(target_url) else {
                    continue;
                };
                if target_page.fetch_class == FetchClass::Ok && target_page.status_code >= 400 {
                    findings.push(Finding::new(
                        AuditIssueType::BrokenInternalLink,
                        source_url,
                        target_url,
                        format!(
                            "Liên kết tới {target_url} trả HTTP {}",
                            target_page.status_code
                        ),
                        None,
                    ));
                    if findings.len() >= issue_cap {
                        break 'outer;
                    }
                }
            }
        }
        AuditReport::from_findings(findings)
    }

    /// Phép trừ tập (anti-join) tìm trang 2xx mồ côi không có liên kết hay redirect đi vào, khóa bởi `crawl_complete && link_graph_complete`.
    pub fn find_orphan_pages(&self, start_url: &str) -> AuditReport {
        if !self.crawl_complete || !self.link_graph_complete {
            return AuditReport::empty();
        }
        let mut inbound: BTreeSet<&str> = BTreeSet::new();
        for (source_url, targets) in &self.out_links {
            for target in targets {
                if target != source_url {
                    inbound.insert(target.as_str());
                }
            }
        }
        for page in self.pages.values() {
            if let Some(target) = &page.redirect_url {
                inbound.insert(target.as_str());
            }
        }

        let mut findings = Vec::new();
        for page in self.pages.values() {
            if page.url != start_url && page.is_ok_2xx() && !inbound.contains(page.url.as_str()) {
                findings.push(Finding::new(
                    AuditIssueType::OrphanPage,
                    &page.url,
                    "",
                    "Trang 2xx chỉ xuất hiện trong sitemap, không có liên kết nội bộ trỏ vào",
                    None,
                ));
            }
        }
        AuditReport::from_findings(findings)
    }

    /// Gộp toàn bộ 4 phép kiểm toán liên trang bằng vị nhóm `AuditReport`.
    pub fn analyze_all(&self, start_url: &str, broken_cap: usize) -> AuditReport {
        fold_monoid([
            self.find_duplicates(),
            self.find_redirect_chains_and_loops(),
            self.find_broken_internal_links(broken_cap),
            self.find_orphan_pages(start_url),
        ])
    }
}

// ============================================================================
// BƯỚC 5: BỘ ĐIỀU PHỐI FRONTIER ƯU TIÊN CHỐNG ĐÓI SITEMAP & THROTTLE 429
// ============================================================================

/// Số lần thử lại tối đa cho một URL gặp `429 Too Many Requests`.
pub const MAX_429_RETRIES: u32 = 1;
/// Số URL liên tiếp bị từ chối hẳn (không có trang 2xx/ok xen giữa) trước khi dừng phiên crawl.
pub const MAX_REFUSED_URLS: u32 = 3;
/// Thời gian chờ mặc định ban đầu khi 429 không có header `Retry-After` (30 giây).
pub const FIRST_429_DELAY_MS: u64 = 30_000;
/// Khoảng cách tối thiểu giữa hai request tới cùng origin (1 giây).
pub const MIN_INTERVAL_MS: u64 = 1_000;
/// Khoảng cách tối đa khi giảm tốc tự động (10 giây).
pub const MAX_INTERVAL_MS: u64 = 10_000;
/// Số trang phục hồi liên tiếp để quay lại tốc độ bình thường.
pub const RECOVERY_PAGES: u32 = 20;
/// Tổng thời gian chờ 429 cộng dồn tối đa trong một lần kiểm toán (2 giờ, không reset).
pub const MAX_COOLDOWN_MS: u64 = 2 * 60 * 60 * 1_000;

/// Phân tích `Retry-After` dạng giây nguyên hoặc HTTP-date IMF-fixdate thành mili-giây chờ.
pub fn parse_retry_after_ms(header: Option<&str>, now_ms: u64) -> Option<u64> {
    let raw = header?.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.chars().all(|c| c.is_ascii_digit()) {
        let secs = raw.parse::<u64>().ok()?;
        return Some(secs.saturating_mul(1_000).min(MAX_COOLDOWN_MS + 1));
    }
    let at_ms = parse_imf_fixdate_ms(raw)?;
    Some(at_ms.saturating_sub(now_ms))
}

fn parse_imf_fixdate_ms(s: &str) -> Option<u64> {
    // Dạng chuẩn RFC 9110: "Wed, 21 Oct 2026 07:28:00 GMT"
    let after_comma = s.split_once(',').map(|x| x.1.trim()).unwrap_or(s.trim());
    let parts: Vec<&str> = after_comma.split_whitespace().collect();
    if parts.len() != 5 || parts[4] != "GMT" {
        return None;
    }
    let day: i64 = parts[0].parse().ok()?;
    let month: i64 = match parts[1] {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year: i64 = parts[2].parse().ok()?;
    let hms: Vec<&str> = parts[3].split(':').collect();
    if hms.len() != 3 {
        return None;
    }
    let hour: i64 = hms[0].parse().ok()?;
    let min: i64 = hms[1].parse().ok()?;
    let sec: i64 = hms[2].parse().ok()?;
    if !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&min)
        || !(0..=59).contains(&sec)
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + hour * 3_600 + min * 60 + sec;
    u64::try_from(secs).ok().map(|v| v.saturating_mul(1_000))
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Trạng thái điều tiết tốc độ và xử lý 429 có thể checkpoint giữa các chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottleState {
    pub interval_ms: u64,
    pub next_request_at: u64,
    pub paused_until: u64,
    pub refusals: BTreeMap<String, u32>,
    pub given_up_run: u32,
    pub served: u32,
    pub cooldown_ms: u64,
    pub stopped: bool,
}

impl Default for ThrottleState {
    fn default() -> Self {
        Self {
            interval_ms: MIN_INTERVAL_MS,
            next_request_at: 0,
            paused_until: 0,
            refusals: BTreeMap::new(),
            given_up_run: 0,
            served: 0,
            cooldown_ms: 0,
            stopped: false,
        }
    }
}

impl ThrottleState {
    /// Thời điểm sớm nhất được phép phát yêu cầu tiếp theo (hoặc `None` nếu đã dừng hoặc quá hạn).
    pub fn next_ready_at(&self, now_ms: u64, deadline_ms: u64) -> Option<u64> {
        if self.stopped {
            return None;
        }
        let ready_at = self.paused_until.max(self.next_request_at).max(now_ms);
        if ready_at >= deadline_ms {
            None
        } else {
            Some(ready_at)
        }
    }

    /// Cập nhật thuần hàm khi một URL trả `429`: trả `(trạng_thái_mới, được_phép_thử_lại)`.
    pub fn on_429(mut self, url: &str, retry_after: Option<&str>, now_ms: u64) -> (Self, bool) {
        let count = self.refusals.get(url).copied().unwrap_or(0) + 1;
        self.served = 0;
        if count == 1 {
            self.interval_ms = MAX_INTERVAL_MS.min(self.interval_ms.saturating_mul(2));
        }
        if count > MAX_429_RETRIES {
            self.refusals.remove(url);
            self.given_up_run = self.given_up_run.saturating_add(1);
        } else {
            self.refusals.insert(url.to_string(), count);
        }
        let shift = self.given_up_run.min(10);
        let default_delay = FIRST_429_DELAY_MS.saturating_mul(1u64 << shift);
        let parsed_delay = parse_retry_after_ms(retry_after, now_ms).unwrap_or(default_delay);
        let delay_ms = self.interval_ms.max(parsed_delay);
        let target_until = now_ms.saturating_add(delay_ms);
        let new_paused = self.paused_until.max(target_until);
        let baseline = now_ms.max(self.paused_until);
        self.cooldown_ms = self
            .cooldown_ms
            .saturating_add(new_paused.saturating_sub(baseline));
        self.paused_until = new_paused;
        self.stopped = self.given_up_run >= MAX_REFUSED_URLS || self.cooldown_ms > MAX_COOLDOWN_MS;
        let retry_allowed = !self.stopped && count <= MAX_429_RETRIES;
        (self, retry_allowed)
    }

    /// Cập nhật thuần hàm khi một URL nhận phản hồi non-429 thành công.
    pub fn on_recovered(mut self, url: &str) -> Self {
        self.served = self.served.saturating_add(1);
        self.refusals.remove(url);
        self.given_up_run = 0;
        if self.served >= RECOVERY_PAGES && self.interval_ms > MIN_INTERVAL_MS {
            self.interval_ms = MIN_INTERVAL_MS;
        }
        self
    }
}

/// Nguồn phát hiện đầu tiên của một URL trong hàng đợi frontier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrontierSource {
    Link,
    Sitemap,
}

/// Vòng đời một URL trong hàng đợi `FrontierState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontierEntryState {
    Pending,
    Leased { chunk_no: u32 },
    Crawled,
}

/// Bản ghi một URL trong frontier kèm cờ `in_sitemap` và độ sâu nhấp chuột.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontierEntry {
    pub url: String,
    pub seq: u64,
    pub depth: Option<u32>,
    pub source: FrontierSource,
    pub in_sitemap: bool,
    pub state: FrontierEntryState,
}

/// Trạng thái bất biến của hàng đợi ưu tiên + bộ điều tiết crawl.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontierState {
    pub max_pages: usize,
    pub entries: BTreeMap<String, FrontierEntry>,
    pub next_seq: u64,
    pub completed_chunks: BTreeSet<u32>,
    pub throttle: ThrottleState,
    pub stop_reason: Option<AuditIssueType>,
}

impl FrontierState {
    /// Tạo hàng đợi mới với giới hạn ngân sách `max_pages`.
    pub fn new(max_pages: usize) -> Self {
        Self {
            max_pages,
            entries: BTreeMap::new(),
            next_seq: 0,
            completed_chunks: BTreeSet::new(),
            throttle: ThrottleState::default(),
            stop_reason: None,
        }
    }

    /// Số URL đã lấy thành công hoặc đang lease.
    pub fn committed_count(&self) -> usize {
        self.entries
            .values()
            .filter(|e| !matches!(e.state, FrontierEntryState::Pending))
            .count()
    }

    /// Số URL đang chờ thuộc sitemap.
    pub fn pending_sitemap_count(&self) -> usize {
        self.entries
            .values()
            .filter(|e| matches!(e.state, FrontierEntryState::Pending) && e.in_sitemap)
            .count()
    }

    /// Số URL đang chờ trong hàng đợi.
    pub fn pending_count(&self) -> usize {
        self.entries
            .values()
            .filter(|e| matches!(e.state, FrontierEntryState::Pending))
            .count()
    }
}

/// Sự kiện đầu vào cho bộ chuyển trạng thái thuần hàm `step_frontier`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontierEvent {
    SeedStart {
        url: String,
    },
    SeedSitemap {
        urls: Vec<String>,
    },
    ClaimChunk {
        chunk_no: u32,
        limit: usize,
    },
    RecordSuccess {
        chunk_no: u32,
        url: String,
        depth: Option<u32>,
        discovered_links: Vec<String>,
    },
    RecordRateLimited {
        chunk_no: u32,
        url: String,
        retry_after: Option<String>,
        now_ms: u64,
    },
    ReleaseLeased {
        urls: Vec<String>,
    },
}

/// Hiệu ứng mệnh lệnh phát ra từ `step_frontier` để vỏ thực thi I/O xử lý.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontierEffect {
    FetchUrls { chunk_no: u32, urls: Vec<String> },
    RequeueForRetry { url: String, wait_until_ms: u64 },
    PauseOrigin { until_ms: u64 },
    HaltCrawl { reason: AuditIssueType },
}

fn enqueue_link(state: &mut FrontierState, url: String, depth: Option<u32>) {
    if let Some(existing) = state.entries.get_mut(&url) {
        if matches!(existing.state, FrontierEntryState::Pending)
            && existing.depth.is_none()
            && depth.is_some()
        {
            existing.source = FrontierSource::Link;
            existing.depth = depth;
        }
        return;
    }
    let seq = state.next_seq;
    state.next_seq += 1;
    state.entries.insert(
        url.clone(),
        FrontierEntry {
            url,
            seq,
            depth,
            source: FrontierSource::Link,
            in_sitemap: false,
            state: FrontierEntryState::Pending,
        },
    );
}

/// Hàm chuyển trạng thái thuần hàm `(FrontierState, FrontierEvent) -> (FrontierState, Vec<FrontierEffect>)`.
pub fn step_frontier(
    mut state: FrontierState,
    event: FrontierEvent,
) -> (FrontierState, Vec<FrontierEffect>) {
    let mut effects = Vec::new();
    match event {
        FrontierEvent::SeedStart { url } => {
            if !state.entries.contains_key(&url) {
                let seq = state.next_seq;
                state.next_seq += 1;
                state.entries.insert(
                    url.clone(),
                    FrontierEntry {
                        url,
                        seq,
                        depth: Some(0),
                        source: FrontierSource::Link,
                        in_sitemap: false,
                        state: FrontierEntryState::Pending,
                    },
                );
            }
        }
        FrontierEvent::SeedSitemap { urls } => {
            for url in urls {
                if let Some(existing) = state.entries.get_mut(&url) {
                    existing.in_sitemap = true;
                } else {
                    let seq = state.next_seq;
                    state.next_seq += 1;
                    state.entries.insert(
                        url.clone(),
                        FrontierEntry {
                            url,
                            seq,
                            depth: None,
                            source: FrontierSource::Sitemap,
                            in_sitemap: true,
                            state: FrontierEntryState::Pending,
                        },
                    );
                }
            }
        }
        FrontierEvent::ClaimChunk { chunk_no, limit } => {
            let mut existing_leased: Vec<(u64, String)> = state
                .entries
                .values()
                .filter_map(|e| match e.state {
                    FrontierEntryState::Leased { chunk_no: c } if c == chunk_no => {
                        Some((e.seq, e.url.clone()))
                    }
                    _ => None,
                })
                .collect();
            if !existing_leased.is_empty() {
                existing_leased.sort_by_key(|(seq, _)| *seq);
                let urls = existing_leased.into_iter().map(|(_, u)| u).collect();
                effects.push(FrontierEffect::FetchUrls { chunk_no, urls });
                return (state, effects);
            }
            if state.completed_chunks.contains(&chunk_no) || state.stop_reason.is_some() {
                return (state, effects);
            }
            let pages_left = state.max_pages.saturating_sub(state.committed_count());
            let effective_limit = limit.min(pages_left);
            if effective_limit == 0 {
                if state.pending_count() > 0 {
                    state.stop_reason = Some(AuditIssueType::CrawlPageLimit);
                    effects.push(FrontierEffect::HaltCrawl {
                        reason: AuditIssueType::CrawlPageLimit,
                    });
                }
                return (state, effects);
            }

            let pages_left_after = pages_left.saturating_sub(effective_limit);
            let pending_sitemap = state.pending_sitemap_count();

            // Đúng quy tắc `FRONTIER_CLAIM_SQL`: ưu tiên liên kết để đo click depth,
            // nhưng giữ lại ngân sách còn lại khi số sitemap đang chờ >= số chỗ còn dư.
            let mut candidates: Vec<(FrontierSource, u64, String)> = state
                .entries
                .values()
                .filter(|e| {
                    matches!(e.state, FrontierEntryState::Pending)
                        && (e.in_sitemap
                            || e.depth == Some(0)
                            || pending_sitemap <= pages_left_after)
                })
                .map(|e| (e.source, e.seq, e.url.clone()))
                .collect();

            candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            candidates.truncate(effective_limit);
            let mut claimed_urls = Vec::with_capacity(candidates.len());
            for (_, _, url) in candidates {
                if let Some(entry) = state.entries.get_mut(&url) {
                    entry.state = FrontierEntryState::Leased { chunk_no };
                    claimed_urls.push(url);
                }
            }
            if !claimed_urls.is_empty() {
                effects.push(FrontierEffect::FetchUrls {
                    chunk_no,
                    urls: claimed_urls,
                });
            }
        }
        FrontierEvent::RecordSuccess {
            chunk_no,
            url,
            depth,
            discovered_links,
        } => {
            if let Some(entry) = state.entries.get_mut(&url) {
                entry.state = FrontierEntryState::Crawled;
                if entry.depth.is_none() {
                    entry.depth = depth;
                }
            }
            state.completed_chunks.insert(chunk_no);
            state.throttle = state.throttle.on_recovered(&url);
            let child_depth = depth.map(|d| d.saturating_add(1));
            for link in discovered_links {
                enqueue_link(&mut state, link, child_depth);
            }
        }
        FrontierEvent::RecordRateLimited {
            chunk_no,
            url,
            retry_after,
            now_ms,
        } => {
            let (next_throttle, retry_allowed) =
                state.throttle.on_429(&url, retry_after.as_deref(), now_ms);
            let wait_until_ms = next_throttle.paused_until;
            state.throttle = next_throttle;
            effects.push(FrontierEffect::PauseOrigin {
                until_ms: wait_until_ms,
            });
            if retry_allowed {
                if let Some(entry) = state.entries.get_mut(&url) {
                    entry.state = FrontierEntryState::Pending;
                }
                effects.push(FrontierEffect::RequeueForRetry { url, wait_until_ms });
            } else {
                if let Some(entry) = state.entries.get_mut(&url) {
                    entry.state = FrontierEntryState::Crawled;
                }
                state.completed_chunks.insert(chunk_no);
                if state.throttle.stopped {
                    state.stop_reason = Some(AuditIssueType::CrawlRateLimited);
                    effects.push(FrontierEffect::HaltCrawl {
                        reason: AuditIssueType::CrawlRateLimited,
                    });
                }
            }
        }
        FrontierEvent::ReleaseLeased { urls } => {
            for url in urls {
                if let Some(entry) = state.entries.get_mut(&url)
                    && matches!(entry.state, FrontierEntryState::Leased { .. })
                {
                    entry.state = FrontierEntryState::Pending;
                }
            }
        }
    }
    (state, effects)
}

// ============================================================================
// BƯỚC 6: GEO / AI VISIBILITY & VỊ NHÓM NULLABLESUM CHO SHARE OF VOICE
// ============================================================================

/// Khoảng byte `[start, end)` trong chuỗi văn bản gốc dùng làm bằng chứng trích dẫn GEO.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextSpan {
    pub start: usize,
    pub end: usize,
}

fn is_email_local_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '.' | '_' | '%' | '+' | '-')
}

fn is_email_domain_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '.' | '-')
}

/// Che toàn bộ URL (`https://...`, `www....`) và email bằng dấu cách có cùng độ dài byte UTF-8.
pub fn mask_urls_and_emails(text: &str) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        let slice_prefix: String = chars[i..(i + 8).min(len)].iter().collect();
        let lower_prefix = slice_prefix.to_ascii_lowercase();
        if lower_prefix.starts_with("http://")
            || lower_prefix.starts_with("https://")
            || lower_prefix.starts_with("www.")
        {
            while i < len && !chars[i].is_whitespace() && chars[i] != '<' && chars[i] != '>' {
                // Thay ký tự bằng khoảng trắng cùng kích thước ASCII/space (URL thực tế là ASCII)
                if chars[i].len_utf8() == 1 {
                    chars[i] = ' ';
                }
                i += 1;
            }
            continue;
        }
        if chars[i] == '@' && i > 0 && is_email_local_char(chars[i - 1]) {
            let mut left = i;
            while left > 0 && is_email_local_char(chars[left - 1]) {
                left -= 1;
            }
            let mut right = i + 1;
            while right < len && is_email_domain_char(chars[right]) {
                right += 1;
            }
            while right > i + 1 && chars[right - 1] == '.' {
                right -= 1;
            }
            let domain_str: String = chars[i + 1..right].iter().collect();
            let valid_tld = domain_str.rsplit_once('.').is_some_and(|(h, tld)| {
                !h.is_empty() && tld.len() >= 2 && tld.chars().all(char::is_alphabetic)
            });
            if valid_tld {
                for ch in &mut chars[left..right] {
                    if ch.len_utf8() == 1 {
                        *ch = ' ';
                    }
                }
                i = right;
                continue;
            }
        }
        i += 1;
    }

    chars.into_iter().collect()
}

fn fold_latin_char(ch: char) -> Option<char> {
    if ch.is_ascii() {
        return Some(ch.to_ascii_lowercase());
    }
    let mapped = match ch {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ'
        | 'ẫ' | 'ậ' | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ' | 'Â'
        | 'Ầ' | 'Ấ' | 'Ẩ' | 'Ẫ' | 'Ậ' | 'ä' | 'å' | 'Ä' | 'Å' => 'a',
        'đ' | 'Đ' => 'd',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'È' | 'É' | 'Ẻ' | 'Ẽ'
        | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' | 'ë' | 'Ë' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' | 'î' | 'ï' | 'Î' | 'Ï' => {
            'i'
        }
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở'
        | 'ỡ' | 'ợ' | 'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ' | 'Ơ'
        | 'Ờ' | 'Ớ' | 'Ở' | 'Ỡ' | 'Ợ' | 'ö' | 'ø' | 'Ö' | 'Ø' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'Ù' | 'Ú' | 'Ủ' | 'Ũ'
        | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' | 'ü' | 'û' | 'Ü' | 'Û' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' | 'ÿ' => 'y',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        _ => return None,
    };
    Some(mapped)
}

fn is_combining_mark(ch: char) -> bool {
    let c = ch as u32;
    (0x0300..=0x036F).contains(&c)
}

/// Chuẩn hóa chữ thường + gập dấu (hỗ trợ cả NFC tiếng Việt và NFD) kèm bảng ánh xạ byte offset gốc.
pub fn fold_diacritics_with_offsets(text: &str) -> (String, Vec<usize>, Vec<usize>) {
    let mut folded = String::with_capacity(text.len());
    let mut starts = Vec::with_capacity(text.len());
    let mut ends = Vec::with_capacity(text.len());

    for (byte_start, ch) in text.char_indices() {
        let byte_end = byte_start + ch.len_utf8();
        if is_combining_mark(ch) {
            if let Some(last_end) = ends.last_mut() {
                *last_end = byte_end;
            }
            continue;
        }
        if let Some(ascii_ch) = fold_latin_char(ch) {
            folded.push(ascii_ch);
            starts.push(byte_start);
            ends.push(byte_end);
        } else {
            for lc in ch.to_lowercase() {
                let mut buf = [0u8; 4];
                let encoded = lc.encode_utf8(&mut buf);
                folded.push_str(encoded);
                for _ in 0..encoded.len() {
                    starts.push(byte_start);
                    ends.push(byte_end);
                }
            }
        }
    }

    (folded, starts, ends)
}

fn is_word_boundary_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || is_combining_mark(ch)
}

fn match_tokens_with_flexible_ws(
    haystack: &str,
    from: usize,
    tokens: &[&str],
) -> Option<(usize, usize)> {
    let first = *tokens.first()?;
    let rel = haystack[from..].find(first)?;
    let start = from + rel;
    let mut cursor = start + first.len();
    for tok in &tokens[1..] {
        let ws_start = cursor;
        while cursor < haystack.len() {
            let ch = haystack[cursor..].chars().next()?;
            if ch.is_whitespace() {
                cursor += ch.len_utf8();
            } else {
                break;
            }
        }
        if cursor == ws_start {
            return None;
        }
        if !haystack[cursor..].starts_with(tok) {
            return None;
        }
        cursor += tok.len();
    }
    Some((start, cursor))
}

/// Tìm vị trí xuất hiện hợp lệ của tên thương hiệu trong văn bản AI, loại URL/email và đoạn bị bao trùm.
pub fn ai_mention_spans(text: &str, names: &[&str]) -> Vec<TextSpan> {
    let masked = mask_urls_and_emails(text);
    let (folded, starts, ends) = fold_diacritics_with_offsets(&masked);
    let mut seen_names = BTreeSet::new();
    let mut found = BTreeSet::new();

    for &raw_name in names {
        let trimmed = raw_name.trim();
        if trimmed.chars().count() < 2 {
            continue;
        }
        let (folded_name, _, _) = fold_diacritics_with_offsets(trimmed);
        let tokens: Vec<&str> = folded_name.split_whitespace().collect();
        if tokens.is_empty() || !seen_names.insert(tokens.join(" ")) {
            continue;
        }
        let mut cursor = 0;
        while cursor < folded.len() {
            let Some((m_start, m_end)) = match_tokens_with_flexible_ws(&folded, cursor, &tokens)
            else {
                let Some(next_ch) = folded[cursor..].chars().next() else {
                    break;
                };
                cursor += next_ch.len_utf8();
                continue;
            };
            let prev_ok = folded[..m_start]
                .chars()
                .next_back()
                .is_none_or(|c| !is_word_boundary_char(c));
            let next_ok = folded[m_end..]
                .chars()
                .next()
                .is_none_or(|c| !is_word_boundary_char(c));
            if prev_ok && next_ok && m_start < starts.len() && m_end > 0 && m_end - 1 < ends.len() {
                found.insert(TextSpan {
                    start: starts[m_start],
                    end: ends[m_end - 1],
                });
            }
            let step = folded[m_start..].chars().next().map_or(1, char::len_utf8);
            cursor = m_start + step;
        }
    }

    let mut sorted: Vec<TextSpan> = found.into_iter().collect();
    sorted.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| b.end.cmp(&a.end)));

    // Loại bỏ span bị bao trùm hoàn toàn bởi một span rộng hơn đứng trước.
    let mut pruned: Vec<TextSpan> = Vec::with_capacity(sorted.len());
    for span in sorted {
        let subsumed = pruned
            .iter()
            .any(|other| other.start <= span.start && other.end >= span.end);
        if !subsumed {
            pruned.push(span);
        }
    }
    pruned
}

/// Kiểm tra hostname trích dẫn có thuộc quyền sở hữu của thương hiệu (gồm subdomain).
pub fn owned_ai_domain(hostname: &str, owned: &str) -> bool {
    let host = normalize_host(hostname);
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let dom = normalize_host(owned);
    let dom = dom.strip_prefix("www.").unwrap_or(&dom);
    !dom.is_empty() && (host == dom || host.ends_with(&format!(".{dom}")))
}

/// Kết quả đánh giá thương hiệu trên một câu trả lời của AI (mentioned vs cited).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiBrandMatch {
    pub mentioned: bool,
    pub cited: bool,
    pub first_mention: Option<usize>,
    pub spans: Vec<TextSpan>,
}

/// Đối chiếu sự xuất hiện văn bản và liên kết trích dẫn nguồn cho thương hiệu.
pub fn match_ai_brand(
    answer_text: &str,
    citation_hosts: &[&str],
    brand_name: &str,
    brand_domain: &str,
) -> AiBrandMatch {
    let norm_domain = brand_domain
        .trim()
        .to_ascii_lowercase()
        .strip_prefix("www.")
        .unwrap_or(brand_domain.trim())
        .to_string();
    let stem = norm_domain.split('.').next().unwrap_or("");
    let mut names = vec![brand_name, norm_domain.as_str()];
    if stem.len() >= 2 {
        names.push(stem);
    }
    let spans = ai_mention_spans(answer_text, &names);
    let mentioned = !spans.is_empty();
    let cited = citation_hosts
        .iter()
        .any(|h| owned_ai_domain(h, brand_domain));
    let first_mention = spans.first().map(|s| s.start);
    AiBrandMatch {
        mentioned,
        cited,
        first_mention,
        spans,
    }
}

/// Kiểm tra prompt có nhắc trực tiếp tới thương hiệu/tên miền không (tránh nhầm `openseo.so.evil.example`).
pub fn ai_prompt_is_branded(prompt: &str, brand_name: &str, brand_domain: &str) -> bool {
    if !brand_name.trim().is_empty() && !ai_mention_spans(prompt, &[brand_name]).is_empty() {
        return true;
    }
    let domain = brand_domain
        .trim()
        .to_ascii_lowercase()
        .strip_prefix("www.")
        .unwrap_or(brand_domain.trim())
        .to_string();
    if domain.is_empty() {
        return false;
    }
    let (folded, _, _) = fold_diacritics_with_offsets(prompt);
    let mut cursor = 0;
    while let Some(rel) = folded[cursor..].find(&domain) {
        let start = cursor + rel;
        let end = start + domain.len();
        let prev_ok = folded[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !is_word_boundary_char(c) && c != '-');
        let next_ok = folded[end..]
            .chars()
            .next()
            .is_none_or(|c| !is_word_boundary_char(c) && c != '.' && c != '-');
        if prev_ok && next_ok {
            return true;
        }
        cursor = start + 1;
    }
    false
}

/// Vị nhóm tổng có phân biệt `None` ("không có dữ liệu") với `Some(0)` ("đo được bằng 0").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NullableSum(pub Option<u64>);

impl Monoid for NullableSum {
    fn empty() -> Self {
        Self(None)
    }

    fn combine(&self, other: &Self) -> Self {
        match (self.0, other.0) {
            (None, r) => Self(r),
            (l, None) => Self(l),
            (Some(a), Some(b)) => Self(Some(a.saturating_add(b))),
        }
    }
}

/// Số liệu lượt nhắc của một thương hiệu trên một nền tảng AI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformBrandItem {
    pub key: String,
    pub mentions: Option<u64>,
}

/// Kết quả tổng hợp từ một nền tảng AI (ChatGPT, Claude, Perplexity...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossPlatformOutcome {
    pub platform: String,
    pub success: bool,
    pub items: Vec<PlatformBrandItem>,
}

/// Một dòng trong bảng xếp hạng Thị phần Tiếng nói (Share of Voice).
#[derive(Debug, Clone, PartialEq)]
pub struct ShareOfVoiceEntry {
    pub label: String,
    pub is_target: bool,
    pub mentions: Option<u64>,
    pub share_pct: Option<f64>,
}

/// Báo cáo Share of Voice trên nhiều nền tảng LLM.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareOfVoiceReport {
    pub platforms: Vec<String>,
    pub denominator: u64,
    pub entries: Vec<ShareOfVoiceEntry>,
}

/// Khử trùng lặp danh sách đối thủ không phân biệt hoa thường và loại bỏ trùng với target.
pub fn resolve_competitor_groups(target: &str, competitors: &[&str]) -> Vec<String> {
    let mut seen = BTreeSet::from([target.trim().to_ascii_lowercase()]);
    let mut out = Vec::new();
    for &c in competitors {
        let clean = c.trim();
        let lower = clean.to_ascii_lowercase();
        if clean.is_empty() || !seen.insert(lower) {
            continue;
        }
        out.push(clean.to_string());
    }
    out
}

/// Tính Share of Voice dùng vị nhóm `NullableSum`: `None` bị loại khỏi mẫu số, còn `Some(0)` vẫn tính là đã đo.
pub fn compute_share_of_voice(
    outcomes: &[CrossPlatformOutcome],
    target_key: &str,
    competitor_keys: &[&str],
) -> Option<ShareOfVoiceReport> {
    let deduped_competitors = resolve_competitor_groups(target_key, competitor_keys);
    if deduped_competitors.is_empty() {
        return None;
    }
    let successful: Vec<&CrossPlatformOutcome> = outcomes.iter().filter(|o| o.success).collect();
    if successful.is_empty() {
        return None;
    }

    let mut labels: BTreeMap<String, String> = BTreeMap::new();
    let mut sums: BTreeMap<String, NullableSum> = BTreeMap::new();
    let mut requested = vec![target_key.trim().to_string()];
    requested.extend(deduped_competitors);

    for req in requested {
        let lower = req.to_ascii_lowercase();
        labels.insert(lower.clone(), req);
        sums.insert(lower, NullableSum::empty());
    }

    for outcome in &successful {
        for item in &outcome.items {
            let key = item.key.trim().to_ascii_lowercase();
            let Some(cur) = sums.get_mut(&key) else {
                continue;
            };
            *cur = cur.combine(&NullableSum(item.mentions));
        }
    }

    let denominator = fold_monoid(sums.values().copied()).0.unwrap_or(0);
    let target_lower = target_key.trim().to_ascii_lowercase();

    let mut entries: Vec<ShareOfVoiceEntry> = sums
        .into_iter()
        .map(|(k, sum)| {
            let share_pct = match sum.0 {
                Some(m) if denominator > 0 => Some((m as f64 / denominator as f64) * 100.0),
                _ => None,
            };
            ShareOfVoiceEntry {
                label: labels.get(&k).cloned().unwrap_or_else(|| k.clone()),
                is_target: k == target_lower,
                mentions: sum.0,
                share_pct,
            }
        })
        .collect();

    entries.sort_by(|a, b| {
        let av = a.mentions.map(|v| v as i128).unwrap_or(-1);
        let bv = b.mentions.map(|v| v as i128).unwrap_or(-1);
        bv.cmp(&av).then_with(|| a.label.cmp(&b.label))
    });

    Some(ShareOfVoiceReport {
        platforms: successful.into_iter().map(|o| o.platform.clone()).collect(),
        denominator,
        entries,
    })
}

// ============================================================================
// BƯỚC 7: MCP JSON-RPC DISPATCHER, BÁO CÁO & KIỂM TOÁN TỔNG HỢP 8 TRANG
// ============================================================================

/// Kết quả hoàn chỉnh của một phiên kiểm toán trang web.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteAuditResult {
    pub start_url: String,
    pub crawled_pages: Vec<CrawledPage>,
    pub page_report: AuditReport,
    pub graph_report: AuditReport,
    pub combined_report: AuditReport,
    pub graph: SiteGraph,
    pub discovered_sitemap_urls: usize,
    pub stop_reason: Option<AuditIssueType>,
    pub render_diff: Option<RenderDiff>,
}

/// Thực thi trọn vẹn quy trình kiểm toán 5 bước trên `PageFetcher` + `DnsResolver` + `VirtualClock`.
pub fn run_site_audit(
    start_url: &str,
    max_pages: usize,
    exclude_paths: &[String],
    fetcher: &dyn PageFetcher,
    dns: &dyn DnsResolver,
    clock: &mut VirtualClock,
    access: Option<&CrawlerAccess>,
) -> Result<SiteAuditResult, UrlPolicyError> {
    let resolved = resolve_start_url_redirects(start_url, fetcher, dns, access, clock.now_ms())?;
    let robots_url =
        SafePublicUrl::parse(&format!("{}/robots.txt", resolved.final_url.origin()), dns)?;
    let robots_headers = crawler_headers_for(&robots_url, access, clock.now_ms());
    let robots_resp = fetcher.fetch(&robots_url, &robots_headers);
    let robots_text = if (200..300).contains(&robots_resp.status) {
        Some(robots_resp.body)
    } else {
        None
    };
    let robots = RobotsRules::parse(
        resolved.final_url.origin(),
        robots_text.as_deref(),
        exclude_paths,
    );
    let discovery = discover_urls(
        &resolved.final_url,
        &robots,
        fetcher,
        dns,
        SitemapLimits::default(),
    );

    let mut frontier = FrontierState::new(max_pages);
    let (s, _) = step_frontier(
        frontier,
        FrontierEvent::SeedStart {
            url: resolved.final_url.as_str().to_string(),
        },
    );
    let (s, _) = step_frontier(
        s,
        FrontierEvent::SeedSitemap {
            urls: discovery.urls.iter().cloned().collect(),
        },
    );
    frontier = s;

    let mut crawled_pages = Vec::new();
    let mut chunk_no = 1u32;

    loop {
        let (next_f, effects) =
            step_frontier(frontier, FrontierEvent::ClaimChunk { chunk_no, limit: 4 });
        frontier = next_f;

        let mut claimed = Vec::new();
        for eff in effects {
            match eff {
                FrontierEffect::FetchUrls { urls, .. } => claimed.extend(urls),
                FrontierEffect::HaltCrawl { .. }
                | FrontierEffect::PauseOrigin { .. }
                | FrontierEffect::RequeueForRetry { .. } => {}
            }
        }
        if claimed.is_empty() {
            break;
        }

        for url in claimed {
            let Ok(safe_url) = SafePublicUrl::parse_crawlable(&url) else {
                continue;
            };
            if !robots.is_allowed(safe_url.as_str()) || !is_auditable_page_url(safe_url.as_str()) {
                continue;
            }
            let entry_snapshot = frontier.entries.get(&url).cloned();
            let depth = entry_snapshot.as_ref().and_then(|e| e.depth);
            let in_sitemap = entry_snapshot.is_some_and(|e| e.in_sitemap);

            let req_headers = crawler_headers_for(&safe_url, access, clock.now_ms());
            let resp = fetcher.fetch(&safe_url, &req_headers);
            clock.advance(resp.response_time_ms.max(100));

            if resp.fetch_class == FetchClass::RateLimited || resp.status == 429 {
                let retry_after = resp.headers.get("retry-after").cloned();
                let (next_f, rate_effects) = step_frontier(
                    frontier,
                    FrontierEvent::RecordRateLimited {
                        chunk_no,
                        url: url.clone(),
                        retry_after,
                        now_ms: clock.now_ms(),
                    },
                );
                frontier = next_f;
                let mut requeued = false;
                for eff in rate_effects {
                    if let FrontierEffect::RequeueForRetry { wait_until_ms, .. } = eff {
                        if wait_until_ms > clock.now_ms() {
                            clock.advance(wait_until_ms - clock.now_ms());
                        }
                        requeued = true;
                    }
                }
                if requeued {
                    continue;
                }
                let analysis = analyze_html("", &url, 429, resp.response_time_ms, None);
                crawled_pages.push(CrawledPage {
                    url,
                    fetch_class: FetchClass::RateLimited,
                    is_html: false,
                    is_indexable: false,
                    x_robots_tag: None,
                    header_canonical: None,
                    has_hsts: false,
                    crawl_depth: depth,
                    in_sitemap,
                    analysis,
                });
                continue;
            }

            let redirect_url = if (300..400).contains(&resp.status) {
                resp.headers
                    .get("location")
                    .and_then(|loc| resolve_url(loc, Some(&url), true))
            } else {
                None
            };
            let content_type = resp
                .headers
                .get("content-type")
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "text/html".to_string());
            let is_html = content_type.contains("html");
            let analysis = if is_html && resp.fetch_class == FetchClass::Ok {
                analyze_html(
                    &resp.body,
                    &url,
                    resp.status,
                    resp.response_time_ms,
                    redirect_url.as_deref(),
                )
            } else {
                PageAnalysis {
                    url: url.clone(),
                    status_code: resp.status,
                    redirect_url: redirect_url.clone(),
                    response_time_ms: resp.response_time_ms,
                    title: String::new(),
                    title_pos: None,
                    meta_description: String::new(),
                    canonical: None,
                    robots_meta: None,
                    og_title: None,
                    og_description: None,
                    og_image: None,
                    lang: None,
                    viewport: None,
                    h1s: Vec::new(),
                    h1_positions: Vec::new(),
                    heading_order: Vec::new(),
                    word_count: 0,
                    body_text: String::new(),
                    javascript_shell: false,
                    images: Vec::new(),
                    links: Vec::new(),
                    has_structured_data: false,
                    hreflang_tags: Vec::new(),
                }
            };

            let x_robots = resp.headers.get("x-robots-tag").cloned();
            let robots_noindex = analysis
                .robots_meta
                .as_deref()
                .is_some_and(|r| r.to_ascii_lowercase().contains("noindex"))
                || x_robots
                    .as_deref()
                    .is_some_and(|r| r.to_ascii_lowercase().contains("noindex"));
            let has_hsts = resp.headers.contains_key("strict-transport-security");
            let header_canonical = resp.headers.get("link-canonical").cloned();

            let mut discovered = Vec::new();
            for link in &analysis.links {
                if link.is_internal
                    && !link.is_nofollow
                    && SafePublicUrl::parse_crawlable(&link.target_url).is_ok()
                    && robots.is_allowed(&link.target_url)
                    && is_auditable_page_url(&link.target_url)
                {
                    discovered.push(link.target_url.clone());
                }
            }
            if let Some(redir) = &redirect_url
                && is_same_origin(redir, resolved.final_url.as_str())
                && SafePublicUrl::parse_crawlable(redir).is_ok()
            {
                discovered.push(redir.clone());
            }

            let (next_f, _) = step_frontier(
                frontier,
                FrontierEvent::RecordSuccess {
                    chunk_no,
                    url: url.clone(),
                    depth,
                    discovered_links: discovered,
                },
            );
            frontier = next_f;

            crawled_pages.push(CrawledPage {
                url,
                fetch_class: resp.fetch_class,
                is_html,
                is_indexable: !robots_noindex,
                x_robots_tag: x_robots,
                header_canonical,
                has_hsts,
                crawl_depth: depth,
                in_sitemap,
                analysis,
            });
        }
        chunk_no += 1;
    }

    let crawl_complete = frontier.stop_reason.is_none() && frontier.pending_count() == 0;
    let page_report = fold_monoid(crawled_pages.iter().map(run_page_reporters));
    let graph = SiteGraph::from_crawled(&crawled_pages, crawl_complete, true);
    let graph_report = graph.analyze_all(resolved.final_url.as_str(), 2_000);
    let stop_report = match frontier.stop_reason {
        Some(reason) => AuditReport::from_finding(Finding::new(
            reason,
            resolved.final_url.as_str(),
            "",
            "Phiên crawl dừng sớm do chạm ngưỡng giới hạn",
            None,
        )),
        None => AuditReport::empty(),
    };
    let combined_report = fold_monoid([page_report.clone(), graph_report.clone(), stop_report]);

    Ok(SiteAuditResult {
        start_url: resolved.final_url.as_str().to_string(),
        crawled_pages,
        page_report,
        graph_report,
        combined_report,
        graph,
        discovered_sitemap_urls: discovery.urls.len(),
        stop_reason: frontier.stop_reason,
        render_diff: None,
    })
}

/// Ngân sách tín dụng ước lượng trước khi cho phép chạy kiểm toán có JavaScript rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuditCredits {
    pub available: u32,
    pub per_rendered_page: u32,
}

/// Lệnh gọi công cụ MCP định kiểu tương ứng với `every-app/open-seo/src/server/mcp/server.ts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpToolCall {
    RunSiteAudit {
        start_url: String,
        max_pages: usize,
        exclude_paths: Vec<String>,
        render_js: bool,
    },
    GetAuditIssues {
        severity: Option<IssueSeverity>,
    },
    GetAuditGraph,
    CheckAiVisibility {
        brand_name: String,
        brand_domain: String,
        answer_text: String,
        citations: Vec<String>,
    },
    CompareShareOfVoice {
        target: String,
        competitors: Vec<String>,
        outcomes: Vec<CrossPlatformOutcome>,
    },
    GetReportFormat,
}

/// Yêu cầu JSON-RPC gửi tới bộ điều phối MCP thuần hàm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpRequest {
    pub id: u64,
    pub call: McpToolCall,
}

/// Kết quả trả về của từng công cụ MCP.
#[derive(Debug, Clone, PartialEq)]
pub enum McpPayload {
    AuditSummary {
        health_score: u8,
        pages_crawled: usize,
        critical: usize,
        warning: usize,
        info: usize,
    },
    IssuesList(Vec<String>),
    GraphSummary {
        nodes: usize,
        edges: usize,
        orphans: usize,
        broken_links: usize,
        loops: usize,
    },
    AiVisibility(AiBrandMatch),
    ShareOfVoice(Option<ShareOfVoiceReport>),
    ReportFormat {
        template: String,
    },
}

/// Lỗi có cấu trúc chuẩn JSON-RPC từ bộ điều phối MCP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpError {
    pub code: i32,
    pub message: String,
}

/// Trạng thái phiên làm việc của MCP server trong bộ nhớ.
#[derive(Debug, Clone)]
pub struct McpServerState {
    pub last_audit: Option<SiteAuditResult>,
    pub credits: AuditCredits,
}

impl McpServerState {
    /// Khởi tạo trạng thái MCP mới với số tín dụng ban đầu.
    pub fn new(credits: AuditCredits) -> Self {
        Self {
            last_audit: None,
            credits,
        }
    }
}

/// Điều phối yêu cầu MCP thuần hàm theo mô hình Command/Query ADT.
pub fn dispatch_mcp(
    state: &mut McpServerState,
    req: McpRequest,
    fetcher: &dyn PageFetcher,
    dns: &dyn DnsResolver,
    clock: &mut VirtualClock,
) -> Result<McpPayload, McpError> {
    match req.call {
        McpToolCall::RunSiteAudit {
            start_url,
            max_pages,
            exclude_paths,
            render_js,
        } => {
            if max_pages == 0 || max_pages > 10_000 {
                return Err(McpError {
                    code: -32602,
                    message: "max_pages phải nằm trong khoảng 1..=10000".to_string(),
                });
            }
            if exclude_paths.len() > 20 {
                return Err(McpError {
                    code: -32602,
                    message: "tối đa 20 exclude_paths".to_string(),
                });
            }
            if render_js {
                let needed = (max_pages as u32).saturating_mul(state.credits.per_rendered_page);
                if state.credits.available < needed {
                    return Err(McpError {
                        code: -32001,
                        message: format!(
                            "không đủ credit render JS: cần {needed}, còn {}",
                            state.credits.available
                        ),
                    });
                }
                state.credits.available -= needed;
            }
            let result = run_site_audit(
                &start_url,
                max_pages,
                &exclude_paths,
                fetcher,
                dns,
                clock,
                None,
            )
            .map_err(|e| McpError {
                code: -32002,
                message: e.to_string(),
            })?;
            let counts = result.combined_report.counts();
            let payload = McpPayload::AuditSummary {
                health_score: result.combined_report.health_score(),
                pages_crawled: result.crawled_pages.len(),
                critical: counts.critical,
                warning: counts.warning,
                info: counts.info,
            };
            state.last_audit = Some(result);
            Ok(payload)
        }
        McpToolCall::GetAuditIssues { severity } => {
            let Some(audit) = &state.last_audit else {
                return Err(McpError {
                    code: -32004,
                    message: "Chưa có phiên kiểm toán nào; hãy chạy run_site_audit trước"
                        .to_string(),
                });
            };
            let list = audit
                .combined_report
                .findings()
                .iter()
                .filter(|f| severity.is_none_or(|s| f.severity == s))
                .map(|f| {
                    format!(
                        "[{}] {} @ {} — {}",
                        f.issue_type.descriptor().id,
                        f.page_url,
                        f.dedupe_key,
                        f.message
                    )
                })
                .collect();
            Ok(McpPayload::IssuesList(list))
        }
        McpToolCall::GetAuditGraph => {
            let Some(audit) = &state.last_audit else {
                return Err(McpError {
                    code: -32004,
                    message: "Chưa có dữ liệu đồ thị kiểm toán".to_string(),
                });
            };
            let edges: usize = audit.graph.out_links.values().map(BTreeSet::len).sum();
            let mut orphans = 0;
            let mut broken_links = 0;
            let mut loops = 0;
            for f in audit.graph_report.findings() {
                match f.issue_type {
                    AuditIssueType::OrphanPage => orphans += 1,
                    AuditIssueType::BrokenInternalLink => broken_links += 1,
                    AuditIssueType::RedirectLoop => loops += 1,
                    _ => {}
                }
            }
            Ok(McpPayload::GraphSummary {
                nodes: audit.graph.pages.len(),
                edges,
                orphans,
                broken_links,
                loops,
            })
        }
        McpToolCall::CheckAiVisibility {
            brand_name,
            brand_domain,
            answer_text,
            citations,
        } => {
            let refs: Vec<&str> = citations.iter().map(String::as_str).collect();
            Ok(McpPayload::AiVisibility(match_ai_brand(
                &answer_text,
                &refs,
                &brand_name,
                &brand_domain,
            )))
        }
        McpToolCall::CompareShareOfVoice {
            target,
            competitors,
            outcomes,
        } => {
            let comp_refs: Vec<&str> = competitors.iter().map(String::as_str).collect();
            Ok(McpPayload::ShareOfVoice(compute_share_of_voice(
                &outcomes,
                &target,
                &comp_refs,
            )))
        }
        McpToolCall::GetReportFormat => Ok(McpPayload::ReportFormat {
            template: "1. Verdict (p.verdict)\n2. What to do (ol.plan)\n3. Moves (section.move)\n4. Data & Methodology".to_string(),
        }),
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Kết xuất phản hồi MCP chuẩn JSON-RPC 2.0 tất định.
pub fn render_json_rpc_response(id: u64, result: &Result<McpPayload, McpError>) -> String {
    match result {
        Err(e) => format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":{},\"message\":\"{}\"}}}}",
            e.code,
            json_escape(&e.message)
        ),
        Ok(payload) => {
            let body = match payload {
                McpPayload::AuditSummary {
                    health_score,
                    pages_crawled,
                    critical,
                    warning,
                    info,
                } => format!(
                    "{{\"healthScore\":{health_score},\"pagesCrawled\":{pages_crawled},\"counts\":{{\"critical\":{critical},\"warning\":{warning},\"info\":{info}}}}}"
                ),
                McpPayload::IssuesList(items) => {
                    let joined: Vec<String> = items
                        .iter()
                        .map(|i| format!("\"{}\"", json_escape(i)))
                        .collect();
                    format!("{{\"issues\":[{}]}}", joined.join(","))
                }
                McpPayload::GraphSummary {
                    nodes,
                    edges,
                    orphans,
                    broken_links,
                    loops,
                } => format!(
                    "{{\"nodes\":{nodes},\"edges\":{edges},\"orphans\":{orphans},\"brokenLinks\":{broken_links},\"loops\":{loops}}}"
                ),
                McpPayload::AiVisibility(m) => format!(
                    "{{\"mentioned\":{},\"cited\":{},\"firstMention\":{},\"spanCount\":{}}}",
                    m.mentioned,
                    m.cited,
                    m.first_mention
                        .map_or_else(|| "null".to_string(), |v| v.to_string()),
                    m.spans.len()
                ),
                McpPayload::ShareOfVoice(None) => "{\"shareOfVoice\":null}".to_string(),
                McpPayload::ShareOfVoice(Some(r)) => format!(
                    "{{\"denominator\":{},\"entries\":{}}}",
                    r.denominator,
                    r.entries.len()
                ),
                McpPayload::ReportFormat { template } => {
                    format!("{{\"format\":\"{}\"}}", json_escape(template))
                }
            };
            format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{body}}}")
        }
    }
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Tạo báo cáo Markdown tất định theo bố cục OpenSEO (`Verdict -> Plan -> Data -> GEO`).
pub fn render_markdown_report(
    audit: &SiteAuditResult,
    ai: &AiBrandMatch,
    sov: Option<&ShareOfVoiceReport>,
) -> String {
    let counts = audit.combined_report.counts();
    let score = audit.combined_report.health_score();
    let mut md = String::new();
    md.push_str(&format!("# SEO Audit: {}\n\n", audit.start_url));
    md.push_str(&format!(
        "**Verdict:** Site health score {score}/100 across {} crawled pages ({} critical, {} warning, {} info).\n\n",
        audit.crawled_pages.len(),
        counts.critical,
        counts.warning,
        counts.info
    ));
    md.push_str("## Findings\n\n| Severity | Rule | Page | Detail |\n|---|---|---|---|\n");
    for f in audit.combined_report.findings() {
        let sev = match f.severity {
            IssueSeverity::Critical => "CRITICAL",
            IssueSeverity::Warning => "WARNING",
            IssueSeverity::Info => "INFO",
        };
        let pos_note = f
            .position
            .map(|p| format!(" (L{}:C{})", p.line, p.column))
            .unwrap_or_default();
        md.push_str(&format!(
            "| {sev} | `{}` | {} | {}{} |\n",
            f.issue_type.descriptor().id,
            f.page_url,
            f.message,
            pos_note
        ));
    }
    md.push_str(&format!(
        "\n## GEO AI Visibility\n\n- Mentioned: {}, Cited: {}, First offset: {:?}\n",
        ai.mentioned, ai.cited, ai.first_mention
    ));
    if let Some(report) = sov {
        md.push_str(&format!(
            "- Share of Voice denominator: {} across {}\n",
            report.denominator,
            report.platforms.join(", ")
        ));
        for e in &report.entries {
            md.push_str(&format!(
                "  - {}: mentions={:?}, share={:.1}%\n",
                e.label,
                e.mentions,
                e.share_pct.unwrap_or(0.0)
            ));
        }
    }
    md
}

/// Tạo tài liệu HTML tự chứa khép kín tuân thủ `report-format.md` (không script ngoài, không font CDN).
pub fn render_html_report(
    audit: &SiteAuditResult,
    ai: &AiBrandMatch,
    sov: Option<&ShareOfVoiceReport>,
) -> String {
    let counts = audit.combined_report.counts();
    let score = audit.combined_report.health_score();
    let title = format!("SEO audit: {}", audit.start_url);
    let mut rows = String::new();
    for f in audit.combined_report.findings() {
        rows.push_str(&format!(
            "<tr><td>{}</td><td><code>{}</code></td><td>{}</td><td>{}</td></tr>",
            html_escape(match f.severity {
                IssueSeverity::Critical => "critical",
                IssueSeverity::Warning => "warning",
                IssueSeverity::Info => "info",
            }),
            html_escape(f.issue_type.descriptor().id),
            html_escape(&f.page_url),
            html_escape(&f.message),
        ));
    }
    let sov_note = sov
        .map(|s| {
            format!(
                "SoV denominator: {} ({} entries)",
                s.denominator,
                s.entries.len()
            )
        })
        .unwrap_or_else(|| "SoV: none".to_string());
    format!(
        "<!DOCTYPE html><html lang=\"vi\"><head><meta charset=\"utf-8\"><title>{}</title>\
        <style>body{{font-family:sans-serif;max-width:960px;margin:2rem auto;line-height:1.5}}\
        table{{border-collapse:collapse;width:100%}}th,td{{border:1px solid #ddd;padding:6px;text-align:left}}</style>\
        </head><body><h1>{}</h1><p class=\"verdict\">Health score: {score}/100 \
        ({} critical, {} warning, {} info; AI mentioned={}, cited={}; {}).</p>\
        <table><thead><tr><th>Severity</th><th>Rule</th><th>Page</th><th>Detail</th></tr></thead>\
        <tbody>{rows}</tbody></table></body></html>",
        html_escape(&title),
        html_escape(&title),
        counts.critical,
        counts.warning,
        counts.info,
        ai.mentioned,
        ai.cited,
        html_escape(&sov_note)
    )
}

/// Bộ dữ liệu tổng hợp giả lập 8+ trang của một cửa hàng `.example` để chạy hoàn toàn offline.
#[derive(Debug, Clone)]
pub struct MockSiteFixture {
    pub responses: BTreeMap<String, Vec<HttpResponse>>,
    pub dns: MockDnsResolver,
    call_counts: std::cell::RefCell<BTreeMap<String, usize>>,
}

impl MockSiteFixture {
    /// Tạo kịch bản mẫu 8 trang thực tế gồm redirect chain, headless loop, 404, WAF 403, SPA shell, orphan & 429 retry.
    pub fn standard_8_page() -> Self {
        let mut dns = MockDnsResolver::new();
        dns.insert("shop.example", ["93.184.216.34"]);
        dns.insert("www.shop.example", ["93.184.216.34"]);
        dns.insert("internal-rebind.example", ["10.0.0.42"]);
        dns.insert("evil.example", ["198.51.100.77"]);

        let mut responses: BTreeMap<String, Vec<HttpResponse>> = BTreeMap::new();
        let html_hdr = BTreeMap::from([
            (
                "content-type".to_string(),
                "text/html; charset=utf-8".to_string(),
            ),
            (
                "strict-transport-security".to_string(),
                "max-age=31536000".to_string(),
            ),
        ]);
        let ok_html = |body: &str, time_ms: u64| HttpResponse {
            status: 200,
            headers: html_hdr.clone(),
            body: body.to_string(),
            response_time_ms: time_ms,
            fetch_class: FetchClass::Ok,
        };
        let redir = |loc: &str| HttpResponse {
            status: 301,
            headers: BTreeMap::from([("location".to_string(), loc.to_string())]),
            body: String::new(),
            response_time_ms: 40,
            fetch_class: FetchClass::Ok,
        };

        // 0. Redirect gốc: http://www.shop.example/ -> https://shop.example/
        responses.insert(
            "http://www.shop.example/".to_string(),
            vec![redir("https://shop.example/")],
        );
        // robots.txt + sitemap.xml
        responses.insert(
            "https://shop.example/robots.txt".to_string(),
            vec![HttpResponse {
                status: 200,
                headers: BTreeMap::from([("content-type".to_string(), "text/plain".to_string())]),
                body: "User-agent: *\nDisallow: /\n\nUser-agent: OpenSEO-Audit\nAllow: /\nDisallow: /admin/\nSitemap: https://shop.example/sitemap.xml\n".to_string(),
                response_time_ms: 25,
                fetch_class: FetchClass::Ok,
            }],
        );
        responses.insert(
            "https://shop.example/sitemap.xml".to_string(),
            vec![HttpResponse {
                status: 200,
                headers: BTreeMap::from([(
                    "content-type".to_string(),
                    "application/xml".to_string(),
                )]),
                body: r#"<?xml version="1.0" encoding="UTF-8"?>
<sitemapindex>
  <sitemap><loc>https://shop.example/sitemap-pages.xml</loc></sitemap>
</sitemapindex>"#
                    .to_string(),
                response_time_ms: 30,
                fetch_class: FetchClass::Ok,
            }],
        );
        responses.insert(
            "https://shop.example/sitemap-pages.xml".to_string(),
            vec![HttpResponse {
                status: 200,
                headers: BTreeMap::from([(
                    "content-type".to_string(),
                    "application/xml".to_string(),
                )]),
                body: r#"<urlset>
  <url><loc>https://shop.example/orphan-landing</loc></url>
  <url><loc>https://shop.example/loop-a</loc></url>
</urlset>"#
                    .to_string(),
                response_time_ms: 30,
                fetch_class: FetchClass::Ok,
            }],
        );

        let long_body =
            "Rust systems engineering and technical SEO verification benchmark content ".repeat(26);
        let desc_valid = "Comprehensive guide to deterministic static site auditing, streaming HTML parsing, and structured SEO telemetry.";

        // Trang 1: /
        responses.insert(
            "https://shop.example/".to_string(),
            vec![ok_html(
                &format!(
                    r#"<!DOCTYPE html><html lang="en"><head>
<meta name="viewport" content="width=device-width, initial-scale=1">
<svg><title>Icon Title Must Be Ignored</title></svg>
<title>Shop Example — Rust SEO Platform</title>
<meta name="description" content="{desc_valid}">
<link rel="canonical" href="https://shop.example/">
<script type="application/ld+json">{{"@context":"https://schema.org"}}</script>
</head><body>
<h1>Shop Example Main Platform</h1>
<p>{long_body}</p>
<img src="/hero.png" alt="Hero diagram">
<a href="/products">Products</a>
<a href="/docs">Docs</a>
<a href="/old-promo">Promo</a>
<a href="/missing-page">Broken target</a>
<a href="/waf-protected">Protected</a>
<a href="/spa-app">App</a>
</body></html>"#
                ),
                120,
            )],
        );

        // Trang 2: /products (trùng title & meta description với /docs để kiểm tra find_duplicates)
        responses.insert(
            "https://shop.example/products".to_string(),
            vec![ok_html(
                &format!(
                    r#"<html lang="en"><head>
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Shared Catalog Title For Testing</title>
<meta name="description" content="{desc_valid}">
</head><body>
<h1>Catalog Overview</h1><p>{long_body}</p>
<a href="/rate-flaky">Flaky rate page</a>
<a href="/noindex-copy">Noindex copy</a>
</body></html>"#
                ),
                150,
            )],
        );

        // Trang 3: /docs (trùng title với /products)
        responses.insert(
            "https://shop.example/docs".to_string(),
            vec![ok_html(
                &format!(
                    r#"<html lang="en"><head>
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Shared Catalog Title For Testing</title>
<meta name="description" content="Different description that is long enough to pass the seventy character minimum check easily.">
</head><body><h1>Documentation</h1><p>{long_body}</p><a href="/">Home</a></body></html>"#
                ),
                110,
            )],
        );

        // Trang 4: /noindex-copy (trùng title nhưng đặt noindex -> không bị báo DuplicateTitle!)
        responses.insert(
            "https://shop.example/noindex-copy".to_string(),
            vec![ok_html(
                &format!(
                    r#"<html><head><meta name="robots" content="noindex"><meta name="viewport" content="width=device-width"><title>Shared Catalog Title For Testing</title><meta name="description" content="{desc_valid}"></head><body><h1>Noindex</h1><p>{long_body}</p><a href="/">Home</a></body></html>"#
                ),
                90,
            )],
        );

        // Trang 5: /spa-app (SPA shell chưa SSR)
        responses.insert(
            "https://shop.example/spa-app".to_string(),
            vec![ok_html(
                r#"<html><head><meta name="viewport" content="width=device-width"></head><body><div id="__next">Loading...</div><script src="/app.js"></script></body></html>"#,
                95,
            )],
        );

        // Trang 6: /missing-page (404 -> BrokenPage + BrokenInternalLink từ /)
        responses.insert(
            "https://shop.example/missing-page".to_string(),
            vec![HttpResponse {
                status: 404,
                headers: html_hdr.clone(),
                body: "<h1>Not Found</h1>".to_string(),
                response_time_ms: 40,
                fetch_class: FetchClass::Ok,
            }],
        );

        // Trang 7: /waf-protected (403 Blocked -> BlockedPage nhưng KHÔNG bị tính BrokenInternalLink!)
        responses.insert(
            "https://shop.example/waf-protected".to_string(),
            vec![HttpResponse {
                status: 403,
                headers: html_hdr.clone(),
                body: "Challenge".to_string(),
                response_time_ms: 35,
                fetch_class: FetchClass::Blocked,
            }],
        );

        // Trang 8: /orphan-landing (2xx chỉ có trong sitemap, không có link nội bộ trỏ vào)
        responses.insert(
            "https://shop.example/orphan-landing".to_string(),
            vec![ok_html(
                &format!(
                    r#"<html><head><meta name="viewport" content="width=device-width"><title>Orphan Campaign Landing Page</title><meta name="description" content="{desc_valid}"></head><body><h1>Orphan Campaign</h1><p>{long_body}</p><a href="/">Home</a></body></html>"#
                ),
                130,
            )],
        );

        // Chuỗi redirect 2 bước: /old-promo -> /promo-v1 -> /products
        responses.insert(
            "https://shop.example/old-promo".to_string(),
            vec![redir("https://shop.example/promo-v1")],
        );
        responses.insert(
            "https://shop.example/promo-v1".to_string(),
            vec![redir("https://shop.example/products")],
        );

        // Chu trình không đầu: /loop-a <-> /loop-b
        responses.insert(
            "https://shop.example/loop-a".to_string(),
            vec![redir("https://shop.example/loop-b")],
        );
        responses.insert(
            "https://shop.example/loop-b".to_string(),
            vec![redir("https://shop.example/loop-a")],
        );

        // Trang trả 429 lần đầu và 200 OK ở lần retry
        responses.insert(
            "https://shop.example/rate-flaky".to_string(),
            vec![
                HttpResponse {
                    status: 429,
                    headers: BTreeMap::from([("retry-after".to_string(), "2".to_string())]),
                    body: String::new(),
                    response_time_ms: 20,
                    fetch_class: FetchClass::RateLimited,
                },
                ok_html(
                    &format!(
                        r#"<html><head><meta name="viewport" content="width=device-width"><title>Recovered After Rate Limit</title><meta name="description" content="{desc_valid}"></head><body><h1>Recovered Page</h1><p>{long_body}</p><a href="/">Home</a></body></html>"#
                    ),
                    140,
                ),
            ],
        );

        Self {
            responses,
            dns,
            call_counts: std::cell::RefCell::new(BTreeMap::new()),
        }
    }
}

impl DnsResolver for MockSiteFixture {
    fn resolve(&self, host: &str) -> Vec<String> {
        self.dns.resolve(host)
    }
}

impl PageFetcher for MockSiteFixture {
    fn fetch(&self, url: &SafePublicUrl, _headers: &BTreeMap<String, String>) -> HttpResponse {
        let mut counts = self.call_counts.borrow_mut();
        let idx = *counts.get(url.as_str()).unwrap_or(&0);
        counts.insert(url.as_str().to_string(), idx + 1);
        match self.responses.get(url.as_str()) {
            Some(list) if !list.is_empty() => list[idx.min(list.len() - 1)].clone(),
            _ => HttpResponse {
                status: 404,
                headers: BTreeMap::new(),
                body: String::new(),
                response_time_ms: 15,
                fetch_class: FetchClass::Ok,
            },
        }
    }
}

fn main() {
    let fixture = MockSiteFixture::standard_8_page();
    let mut clock = VirtualClock::new(1_700_000_000_000);

    // 1. Minh họa từ chối SSRF và bảo vệ credential qua hop redirect
    let ssrf_err = SafePublicUrl::parse("http://169.254.169.254/latest/meta-data", &fixture)
        .expect_err("link-local metadata phải bị chặn");
    let mapped_err = SafePublicUrl::parse("http://[::ffff:127.0.0.1]/admin", &fixture)
        .expect_err("IPv4-mapped loopback phải bị chặn");
    let rebind_err = SafePublicUrl::parse("https://internal-rebind.example/", &fixture)
        .expect_err("DNS phân giải về 10.0.0.42 phải bị chặn");

    // 2. Chạy kiểm toán đầy đủ qua bộ điều phối MCP JSON-RPC
    let mut mcp = McpServerState::new(AuditCredits {
        available: 50,
        per_rendered_page: 2,
    });
    let audit_resp = dispatch_mcp(
        &mut mcp,
        McpRequest {
            id: 1,
            call: McpToolCall::RunSiteAudit {
                start_url: "http://www.shop.example/".to_string(),
                max_pages: 20,
                exclude_paths: vec!["/admin/".to_string()],
                render_js: false,
            },
        },
        &fixture,
        &fixture,
        &mut clock,
    )
    .expect("kiểm toán tổng hợp thành công");

    let graph_resp = dispatch_mcp(
        &mut mcp,
        McpRequest {
            id: 2,
            call: McpToolCall::GetAuditGraph,
        },
        &fixture,
        &fixture,
        &mut clock,
    )
    .expect("đọc tóm tắt đồ thị");

    let _issues_resp = dispatch_mcp(
        &mut mcp,
        McpRequest {
            id: 3,
            call: McpToolCall::GetAuditIssues {
                severity: Some(IssueSeverity::Critical),
            },
        },
        &fixture,
        &fixture,
        &mut clock,
    );
    let _fmt_resp = dispatch_mcp(
        &mut mcp,
        McpRequest {
            id: 4,
            call: McpToolCall::GetReportFormat,
        },
        &fixture,
        &fixture,
        &mut clock,
    );

    // 3. Đối chiếu RenderDiff giữa SPA shell thô và DOM đã chạy JavaScript
    let raw_spa = analyze_html(
        r#"<html><head><title>Loading...</title></head><body><div id="__next">Loading...</div><script src="/app.js"></script></body></html>"#,
        "https://shop.example/spa-app",
        200,
        95,
        None,
    );
    let rendered_spa = analyze_html(
        r#"<html><head><title>OpenSEO Analytics App</title></head><body><h1><span>Open</span><span>SEO</span></h1><a href="/pricing">Pricing</a></body></html>"#,
        "https://shop.example/spa-app#main",
        200,
        420,
        None,
    );
    let diff = RenderDiff::compare(
        &raw_spa,
        "https://shop.example/spa-app",
        &rendered_spa,
        "https://shop.example/spa-app#main",
    );

    // 4. Đánh giá GEO / AI Visibility và Share of Voice
    let geo_match = match_ai_brand(
        "Xem https://shop.example/spam nhưng Shop Example nổi bật hơn tại Đà Nẵng.",
        &["docs.shop.example"],
        "Shop Example",
        "shop.example",
    );
    let _branded_check =
        ai_prompt_is_branded("So sánh với shop.example", "Shop Example", "shop.example");
    let sov = compute_share_of_voice(
        &[
            CrossPlatformOutcome {
                platform: "chatgpt".to_string(),
                success: true,
                items: vec![
                    PlatformBrandItem {
                        key: "Shop Example".to_string(),
                        mentions: Some(12),
                    },
                    PlatformBrandItem {
                        key: "ZeroBrand".to_string(),
                        mentions: Some(0),
                    },
                ],
            },
            CrossPlatformOutcome {
                platform: "claude".to_string(),
                success: true,
                items: vec![PlatformBrandItem {
                    key: "Shop Example".to_string(),
                    mentions: Some(8),
                }],
            },
        ],
        "Shop Example",
        &["ZeroBrand", "NoDataBrand"],
    );

    let audit = mcp.last_audit.as_ref().expect("audit đã lưu");
    let md_report = render_markdown_report(audit, &geo_match, sov.as_ref());
    let html_report = render_html_report(audit, &geo_match, sov.as_ref());
    let json_rpc = render_json_rpc_response(1, &Ok(audit_resp.clone()));

    println!("OpenSEO Pure Rust 2024 — 100% synthetic deterministic audit");
    println!("ssrf_guards: metadata={ssrf_err}, ipv6_mapped={mapped_err}, dns_rebind={rebind_err}");
    println!("mcp_audit: {audit_resp:?}");
    println!("mcp_graph: {graph_resp:?}");
    println!(
        "render_diff: has_changes={}, links_added={:?}",
        diff.has_changes(),
        diff.links_added
    );
    println!(
        "geo_visibility: mentioned={}, cited={}, first_mention={:?}, sov_denom={}",
        geo_match.mentioned,
        geo_match.cited,
        geo_match.first_mention,
        sov.as_ref().map_or(0, |r| r.denominator)
    );
    println!(
        "reports: md_bytes={}, html_bytes={}, rpc_ok={}",
        md_report.len(),
        html_report.len(),
        json_rpc.contains("\"healthScore\"")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dns() -> MockDnsResolver {
        let mut dns = MockDnsResolver::new();
        dns.insert("public.example", ["93.184.216.34"]);
        dns.insert("rebind.example", ["127.0.0.1"]);
        dns.insert("v6rebind.example", ["::ffff:10.0.0.1"]);
        dns
    }

    // --- Bước 1: SSRF, Chuẩn hóa URL, Credential Scoping, Robots & Sitemap ---

    #[test]
    fn test_01_ssrf_blocks_private_ipv4_ranges_and_metadata() {
        let dns = test_dns();
        for bad in [
            "http://127.0.0.1/",
            "http://0.0.0.0/",
            "http://10.0.0.1/internal",
            "http://172.16.5.4/",
            "http://192.168.1.1/",
            "http://100.64.0.1/",
            "http://169.254.169.254/latest/meta-data",
            "http://198.18.0.1/",
            "http://224.0.0.1/",
            "http://localhost:8080/",
            "http://metadata.google.internal/",
            "https://printer.local/",
            "https://db.internal/",
        ] {
            assert!(SafePublicUrl::parse(bad, &dns).is_err(), "phải chặn {bad}");
        }
    }

    #[test]
    fn test_02_ssrf_blocks_ipv6_and_ipv4_mapped_ipv6() {
        let dns = test_dns();
        for bad in [
            "http://[::1]/",
            "http://[::]/",
            "http://[fc00::1]/",
            "http://[fe80::1%eth0]/",
            "http://[::ffff:127.0.0.1]/",
            "http://[::ffff:7f00:0001]/",
            "http://[::ffff:169.254.169.254]/",
        ] {
            assert!(SafePublicUrl::parse(bad, &dns).is_err(), "phải chặn {bad}");
        }
    }

    #[test]
    fn test_03_ssrf_blocks_dns_rebinding_and_non_http_schemes() {
        let dns = test_dns();
        assert_eq!(
            SafePublicUrl::parse("https://rebind.example/", &dns),
            Err(UrlPolicyError::DnsResolvedPrivateIp)
        );
        assert_eq!(
            SafePublicUrl::parse("https://v6rebind.example/", &dns),
            Err(UrlPolicyError::DnsResolvedPrivateIp)
        );
        assert_eq!(
            SafePublicUrl::parse("file:///etc/passwd", &dns),
            Err(UrlPolicyError::UnsupportedScheme)
        );
        assert_eq!(
            SafePublicUrl::parse("https://user:pass@public.example/", &dns),
            Err(UrlPolicyError::HasUserInfo)
        );
        assert!(SafePublicUrl::parse("https://public.example/guide", &dns).is_ok());
    }

    #[test]
    fn test_04_hop_by_hop_redirect_blocks_ssrf_smuggling_and_scopes_credentials() {
        struct RedirectEvilFetcher;
        impl PageFetcher for RedirectEvilFetcher {
            fn fetch(
                &self,
                url: &SafePublicUrl,
                _headers: &BTreeMap<String, String>,
            ) -> HttpResponse {
                let loc = match url.as_str() {
                    "https://public.example/hop" => "http://169.254.169.254/latest/meta-data",
                    "https://public.example/hop-v6" => "http://[::ffff:127.0.0.1]/admin",
                    _ => "",
                };
                if !loc.is_empty() {
                    HttpResponse {
                        status: 302,
                        headers: BTreeMap::from([("location".to_string(), loc.to_string())]),
                        body: String::new(),
                        response_time_ms: 10,
                        fetch_class: FetchClass::Ok,
                    }
                } else {
                    HttpResponse {
                        status: 200,
                        headers: BTreeMap::new(),
                        body: String::new(),
                        response_time_ms: 10,
                        fetch_class: FetchClass::Ok,
                    }
                }
            }
        }
        let dns = test_dns();
        let err_meta = resolve_start_url_redirects(
            "https://public.example/hop",
            &RedirectEvilFetcher,
            &dns,
            None,
            1_000,
        )
        .expect_err("redirect sang 169.254.169.254 phải bị chặn tại hop");
        assert_eq!(err_meta, UrlPolicyError::BlockedHost);

        let err_mapped = resolve_start_url_redirects(
            "https://public.example/hop-v6",
            &RedirectEvilFetcher,
            &dns,
            None,
            1_000,
        )
        .expect_err("redirect sang ::ffff:127.0.0.1 phải bị chặn tại hop");
        assert_eq!(err_mapped, UrlPolicyError::PrivateIp);

        let access = CrawlerAccess {
            host: "public.example".to_string(),
            headers: BTreeMap::from([("signature".to_string(), "sig123".to_string())]),
            expires_at_ms: Some(5_000),
        };
        let https_exact = SafePublicUrl::parse("https://public.example/a", &dns).unwrap();
        let https_www = SafePublicUrl::parse("https://www.public.example/a", &dns).unwrap();
        let http_downgrade = SafePublicUrl::parse("http://public.example/a", &dns).unwrap();

        assert_eq!(
            crawler_headers_for(&https_exact, Some(&access), 1_000)
                .get("signature")
                .map(String::as_str),
            Some("sig123")
        );
        assert!(!crawler_headers_for(&https_www, Some(&access), 1_000).contains_key("signature"));
        assert!(
            !crawler_headers_for(&http_downgrade, Some(&access), 1_000).contains_key("signature")
        );
        assert!(!crawler_headers_for(&https_exact, Some(&access), 5_000).contains_key("signature"));
    }

    #[test]
    fn test_05_url_normalization_trailing_slash_and_same_origin() {
        assert_eq!(
            resolve_url(
                "/blog/?utm_source=x&b=2&fbclid=123&a=1#sec",
                Some("https://Example.COM/base"),
                false
            ),
            Some("https://example.com/blog/?a=1&b=2".to_string())
        );
        assert_ne!(
            resolve_url("/path", Some("https://example.com/"), false),
            resolve_url("/path/", Some("https://example.com/"), false)
        );
        assert!(is_same_origin(
            "https://www.example.com/a",
            "http://example.com/"
        ));
        assert!(!is_same_origin(
            "http://example.com/a",
            "https://example.com/"
        ));
        assert!(!is_auditable_page_url(
            "https://example.com/cdn-cgi/l/email-protection"
        ));
        assert!(!is_auditable_page_url("https://example.com/img/logo.png"));
        assert!(is_auditable_page_url("https://example.com/products/widget"));
    }

    #[test]
    fn test_06_robots_txt_openseo_ua_precedence_and_exclude_paths() {
        let txt = "\
User-agent: *
Disallow: /

User-agent: OpenSEO-Audit
Allow: /blog/
Disallow: /blog/private/
Sitemap: https://shop.example/sitemap-main.xml
";
        let rules = RobotsRules::parse(
            "https://shop.example",
            Some(txt),
            &["/checkout/*".to_string(), "/preview$".to_string()],
        );
        assert!(rules.is_allowed("https://shop.example/blog/post-1"));
        assert!(!rules.is_allowed("https://shop.example/blog/private/draft"));
        assert!(!rules.is_allowed("https://shop.example/checkout/step1"));
        assert!(!rules.is_allowed("https://shop.example/preview"));
        assert!(rules.is_allowed("https://shop.example/preview/notes"));
        assert_eq!(
            rules.sitemap_urls(),
            &["https://shop.example/sitemap-main.xml".to_string()]
        );
    }

    #[test]
    fn test_07_recursive_sitemap_respects_depth_docs_and_same_origin() {
        struct SitemapFetcher;
        impl PageFetcher for SitemapFetcher {
            fn fetch(&self, url: &SafePublicUrl, _: &BTreeMap<String, String>) -> HttpResponse {
                let body = match url.as_str() {
                    "https://public.example/sitemap.xml" => {
                        r#"<sitemapindex>
                        <sitemap><loc>https://public.example/s1.xml</loc></sitemap>
                        <sitemap><loc>https://evil.example/steal.xml</loc></sitemap>
                    </sitemapindex>"#
                    }
                    "https://public.example/s1.xml" => {
                        r#"<sitemapindex>
                        <sitemap><loc>https://public.example/s2.xml</loc></sitemap>
                    </sitemapindex>"#
                    }
                    "https://public.example/s2.xml" => {
                        r#"<urlset>
                        <url><loc>https://public.example/a</loc></url>
                        <url><loc>https://evil.example/offsite</loc></url>
                    </urlset>"#
                    }
                    _ => "",
                };
                HttpResponse {
                    status: 200,
                    headers: BTreeMap::new(),
                    body: body.to_string(),
                    response_time_ms: 10,
                    fetch_class: FetchClass::Ok,
                }
            }
        }
        let dns = test_dns();
        let origin = SafePublicUrl::parse("https://public.example/", &dns).unwrap();
        let robots = RobotsRules::parse(origin.origin(), None, &[]);
        let report = discover_urls(
            &origin,
            &robots,
            &SitemapFetcher,
            &dns,
            SitemapLimits {
                max_depth: 3,
                max_docs: 10,
                max_bytes: 1024 * 1024,
            },
        );
        assert_eq!(
            report.urls,
            BTreeSet::from(["https://public.example/a".to_string()])
        );
        assert_eq!(report.skipped_cross_origin, 2);
        assert!(!report.stopped_by_limit);

        let shallow = discover_urls(
            &origin,
            &robots,
            &SitemapFetcher,
            &dns,
            SitemapLimits {
                max_depth: 1,
                max_docs: 10,
                max_bytes: 1024 * 1024,
            },
        );
        assert!(shallow.urls.is_empty());
        assert!(shallow.stopped_by_limit);
    }

    // --- Bước 2: Streaming HTML Fold & SourceMap ---

    #[test]
    fn test_08_streaming_html_ignores_svg_title_and_noscript_scripts() {
        let html = r#"<!DOCTYPE html><html><head>
            <svg><title>Icon</title><text>SVG</text></svg>
            <title> Real  Title </title>
            <meta name="Description" content=" First Desc ">
            <meta name="description" content="Second Desc">
        </head><body>
            <noscript><p>Hidden script text</p><img src="/ns.png"></noscript>
            <script>const x = "<title>Fake</title><img src='/bad.png'>";</script>
            <style>.x::before { content: "<p>fake</p>"; }</style>
            <h1>Main</h1>
            <p>Visible text</p>
        </body></html>"#;
        let res = analyze_html(html, "https://shop.example/", 200, 100, None);
        assert_eq!(res.title, "Real Title");
        assert_eq!(res.meta_description, "First Desc");
        assert_eq!(res.body_text, "Main Visible text");
        assert!(res.images.is_empty());
    }

    #[test]
    fn test_09_minified_block_spacing_and_inline_markup_parity() {
        let r1 = analyze_html(
            "<body><p>one</p><p>two</p><table><tr><td>three</td><td>four</td></tr></table></body>",
            "https://shop.example/",
            200,
            10,
            None,
        );
        assert_eq!(r1.body_text, "one two three four");
        assert_eq!(r1.word_count, 4);

        let r2 = analyze_html(
            "<body><p>Open<strong>SEO</strong></p></body>",
            "https://shop.example/",
            200,
            10,
            None,
        );
        assert_eq!(r2.body_text, "OpenSEO");
        assert_eq!(r2.word_count, 1);
    }

    #[test]
    fn test_10_nested_anchor_implicit_close_and_entity_decoding() {
        let html = r#"<body>
            <a href="/one">first <a href="/two" rel="NoFollow sponsored">Two &amp; Three</a>
            <a href="https://shop.example/one">Dup target</a>
        </body>"#;
        let res = analyze_html(html, "https://shop.example/", 200, 10, None);
        assert_eq!(res.links.len(), 2);
        assert_eq!(res.links[0].target_url, "https://shop.example/one");
        assert_eq!(res.links[0].anchor.as_deref(), Some("first"));
        assert_eq!(res.links[1].target_url, "https://shop.example/two");
        assert_eq!(res.links[1].anchor.as_deref(), Some("Two & Three"));
        assert!(res.links[1].is_nofollow);
    }

    #[test]
    fn test_11_multilingual_cjk_and_vietnamese_word_counts() {
        let cjk = analyze_html(
            "<body><p>吉隆坡市中心永久地契公寓投资指南</p></body>",
            "https://shop.example/",
            200,
            10,
            None,
        );
        assert!(cjk.word_count >= 7, "word_count={}", cjk.word_count);

        let mixed = analyze_html(
            "<body><p>KLCC 公寓指南 2026</p></body>",
            "https://shop.example/",
            200,
            10,
            None,
        );
        assert_eq!(mixed.word_count, 4);

        let vi = analyze_html(
            "<body><p>Tối ưu hóa công cụ tìm kiếm bằng Rust</p></body>",
            "https://shop.example/",
            200,
            10,
            None,
        );
        assert_eq!(vi.word_count, 9);
    }

    #[test]
    fn test_12_spa_javascript_shell_detection() {
        for id in ["root", "app", "__next", "__nuxt"] {
            let html = format!(
                r#"<body><div id="{id}">Loading...</div><script src="/a.js"></script></body>"#
            );
            assert!(analyze_html(&html, "https://shop.example/", 200, 10, None).javascript_shell);
        }
        assert!(
            analyze_html(
                r#"<app-root></app-root><script type="module" src="/m.js"></script>"#,
                "https://shop.example/",
                200,
                10,
                None
            )
            .javascript_shell
        );
        // Trang đã SSR có heading thì không phải vỏ SPA rỗng
        assert!(
            !analyze_html(
                r#"<div id="root"><h2>Rendered</h2></div><script src="/a.js"></script>"#,
                "https://shop.example/",
                200,
                10,
                None
            )
            .javascript_shell
        );
    }

    #[test]
    fn test_13_extraction_caps_1000_links_and_images() {
        let mut body = String::from("<body>");
        for i in 0..1_050 {
            body.push_str(&format!(
                r#"<a href="/p/{i}">L{i}</a><img src="/i/{i}.png">"#
            ));
        }
        body.push_str("</body>");
        let res = analyze_html(&body, "https://shop.example/", 200, 10, None);
        assert_eq!(res.links.len(), MAX_EXTRACTED_LINKS);
        assert_eq!(res.images.len(), MAX_EXTRACTED_IMAGES);
    }

    #[test]
    fn test_14_source_map_utf8_char_columns_and_comment_skip() {
        let src = "<IMG src=a>\n<!-- <img> -->\n<script>'<img>'</script>héllo <h1>Tiêu đề</h1>";
        let map = SourceMap::new(src);
        let imgs = map.tag_offsets("img");
        assert_eq!(imgs.len(), 1);
        assert_eq!(map.position(imgs[0]), Position { line: 1, column: 1 });
        let h1s = map.tag_offsets("h1");
        assert_eq!(h1s.len(), 1);
        // Line 3: "<script>'<img>'</script>héllo " -> 24 + 6 = 30 chars -> col 31
        assert_eq!(
            map.position(h1s[0]),
            Position {
                line: 3,
                column: 31
            }
        );
    }

    // --- Bước 3: AuditIssueType ADT, AuditReport Monoid & RenderDiff ---

    #[test]
    fn test_15_audit_report_monoid_laws_and_retry_idempotency() {
        let f1 = Finding::new(
            AuditIssueType::MissingTitle,
            "https://shop.example/a",
            "",
            "missing",
            None,
        );
        let f2 = Finding::new(
            AuditIssueType::BrokenInternalLink,
            "https://shop.example/a",
            "https://shop.example/404",
            "broken",
            None,
        );
        let f3 = Finding::new(
            AuditIssueType::SlowResponse,
            "https://shop.example/b",
            "",
            "slow",
            None,
        );

        let a = AuditReport::from_finding(f1);
        let b = AuditReport::from_finding(f2);
        let c = AuditReport::from_finding(f3);
        let e = AuditReport::empty();

        // Identity
        assert_eq!(e.combine(&a), a);
        assert_eq!(a.combine(&e), a);
        // Associativity
        assert_eq!(a.combine(&b).combine(&c), a.combine(&b.combine(&c)));
        // Commutativity
        assert_eq!(a.combine(&b), b.combine(&a));
        // Idempotency khi replay step không nhân đôi finding hay penalty
        let merged = a.combine(&b);
        assert_eq!(merged.combine(&merged), merged);
        assert_eq!(merged.counts().total(), merged.findings().len());
        assert_eq!(merged.health_score(), 100 - 24);
    }

    #[test]
    fn test_16_severity_counts_and_penalty_sum_monoid_laws() {
        let c1 = SeverityCounts {
            critical: 1,
            warning: 2,
            info: 3,
        };
        let c2 = SeverityCounts {
            critical: 0,
            warning: 1,
            info: 2,
        };
        assert_eq!(SeverityCounts::empty().combine(&c1), c1);
        assert_eq!(c1.combine(&SeverityCounts::empty()), c1);
        assert_eq!(c1.combine(&c2), c2.combine(&c1));

        let p1 = PenaltySum(40);
        let p2 = PenaltySum(80);
        assert_eq!(PenaltySum::empty().combine(&p1), p1);
        assert_eq!(p1.combine(&p2).health_score(), 0);
    }

    #[test]
    fn test_17_page_reporters_short_circuit_and_canonical_conflict() {
        let spa_html = r#"<div id="__next">Loading</div><script src="/a.js"></script>"#;
        let spa_analysis = analyze_html(spa_html, "https://shop.example/spa", 200, 100, None);
        let spa_page = CrawledPage {
            url: "https://shop.example/spa".to_string(),
            fetch_class: FetchClass::Ok,
            is_html: true,
            is_indexable: true,
            x_robots_tag: None,
            header_canonical: None,
            has_hsts: true,
            crawl_depth: Some(1),
            in_sitemap: false,
            analysis: spa_analysis,
        };
        let spa_rep = run_page_reporters(&spa_page);
        let ids: Vec<&str> = spa_rep
            .findings()
            .iter()
            .map(|f| f.issue_type.descriptor().id)
            .collect();
        assert!(ids.contains(&"javascript-rendering-suspected"));
        assert!(!ids.contains(&"thin-content"));
        assert!(!ids.contains(&"missing-title"));

        // Kiểm tra canonical conflict HTML vs HTTP header
        let canon_html = r#"<html lang="en"><head><meta name="viewport" content="width=device-width"><title>Valid Canonical Test Title</title><meta name="description" content="Description long enough to satisfy the seventy character minimum limit easily."><link rel="canonical" href="https://shop.example/a"></head><body><h1>Head</h1><a href="/x">X</a></body></html>"#;
        let canon_analysis = analyze_html(canon_html, "https://shop.example/a", 200, 50, None);
        let canon_page = CrawledPage {
            url: "https://shop.example/a".to_string(),
            fetch_class: FetchClass::Ok,
            is_html: true,
            is_indexable: true,
            x_robots_tag: None,
            header_canonical: Some("https://shop.example/b".to_string()),
            has_hsts: true,
            crawl_depth: Some(6),
            in_sitemap: false,
            analysis: canon_analysis,
        };
        let rep = run_page_reporters(&canon_page);
        assert!(
            rep.findings()
                .iter()
                .any(|f| f.issue_type == AuditIssueType::CanonicalConflict)
        );
        assert!(
            rep.findings()
                .iter()
                .any(|f| f.issue_type == AuditIssueType::DeepPage)
        );
    }

    #[test]
    fn test_18_render_diff_ignores_whitespace_and_fragment() {
        let raw = analyze_html(
            r#"<head><title>Loading...</title><link rel="canonical" href="/shoes"></head><body><h1><span>Spring</span><span>Sale</span></h1><a href="/a">A</a><a href="/old">Old</a></body>"#,
            "https://shop.example/shoes",
            200,
            10,
            None,
        );
        let rendered = analyze_html(
            r#"<head><title>Shoes | Shop</title><link rel="canonical" href="https://shop.example/shoes"></head><body><h1><span>Spring</span> <span>Sale</span></h1><a href="/a">A</a><a href="/new">New</a></body>"#,
            "https://shop.example/shoes#top",
            200,
            50,
            None,
        );
        let diff = RenderDiff::compare(
            &raw,
            "https://shop.example/shoes",
            &rendered,
            "https://shop.example/shoes#top",
        );
        let changed: Vec<DiffField> = diff
            .fields
            .iter()
            .filter(|f| f.changed)
            .map(|f| f.field)
            .collect();
        assert_eq!(changed, vec![DiffField::Title]);
        assert_eq!(
            diff.links_added,
            vec!["https://shop.example/new".to_string()]
        );
        assert_eq!(
            diff.links_removed,
            vec!["https://shop.example/old".to_string()]
        );
        assert!(diff.has_changes());
    }

    // --- Bước 4: SiteGraph Cross-Page Analyzers ---

    fn slim(url: &str, status: u16, title: &str, redirect: Option<&str>) -> SlimPage {
        SlimPage {
            url: url.to_string(),
            status_code: status,
            fetch_class: FetchClass::Ok,
            title: title.to_string(),
            meta_description: String::new(),
            content_hash: if status == 200 {
                fnv1a_hex(url)
            } else {
                String::new()
            },
            redirect_url: redirect.map(str::to_string),
            word_count: if status == 200 { 200 } else { 0 },
            is_indexable: true,
            canonical_url: None,
            header_canonical_url: None,
        }
    }

    #[test]
    fn test_19_find_duplicates_excludes_noindex_and_canonicalized() {
        let mut p1 = slim("https://shop.example/p1", 200, "Same Title", None);
        let mut p2 = slim("https://shop.example/p2", 200, "Same Title", None);
        let mut p3 = slim("https://shop.example/p3", 200, "Same Title", None);
        let mut p4 = slim("https://shop.example/p4", 200, "Same Title", None);
        p1.content_hash = "samehash".to_string();
        p2.content_hash = "samehash".to_string();
        p3.content_hash = "samehash".to_string();
        p3.is_indexable = false; // noindex
        p4.content_hash = "samehash".to_string();
        p4.canonical_url = Some("https://shop.example/p1".to_string()); // canonicalized away

        let graph = SiteGraph {
            pages: BTreeMap::from([
                (p1.url.clone(), p1),
                (p2.url.clone(), p2),
                (p3.url.clone(), p3),
                (p4.url.clone(), p4),
            ]),
            out_links: BTreeMap::new(),
            crawl_complete: true,
            link_graph_complete: true,
        };
        let dup_urls: BTreeSet<String> = graph
            .find_duplicates()
            .findings()
            .iter()
            .map(|f| f.page_url.clone())
            .collect();
        assert_eq!(
            dup_urls,
            BTreeSet::from([
                "https://shop.example/p1".to_string(),
                "https://shop.example/p2".to_string()
            ])
        );
    }

    #[test]
    fn test_20_redirect_chain_emits_one_issue_and_captures_headless_cycles() {
        let pages = BTreeMap::from([
            (
                "https://shop.example/h1".to_string(),
                slim(
                    "https://shop.example/h1",
                    301,
                    "",
                    Some("https://shop.example/h2"),
                ),
            ),
            (
                "https://shop.example/h2".to_string(),
                slim(
                    "https://shop.example/h2",
                    301,
                    "",
                    Some("https://shop.example/h3"),
                ),
            ),
            (
                "https://shop.example/h3".to_string(),
                slim("https://shop.example/h3", 200, "End", None),
            ),
            (
                "https://shop.example/single".to_string(),
                slim(
                    "https://shop.example/single",
                    301,
                    "",
                    Some("https://shop.example/h3"),
                ),
            ),
            (
                "https://shop.example/loop-a".to_string(),
                slim(
                    "https://shop.example/loop-a",
                    302,
                    "",
                    Some("https://shop.example/loop-b"),
                ),
            ),
            (
                "https://shop.example/loop-b".to_string(),
                slim(
                    "https://shop.example/loop-b",
                    302,
                    "",
                    Some("https://shop.example/loop-a"),
                ),
            ),
            (
                "https://shop.example/self".to_string(),
                slim(
                    "https://shop.example/self",
                    301,
                    "",
                    Some("https://shop.example/self"),
                ),
            ),
        ]);
        let graph = SiteGraph {
            pages,
            out_links: BTreeMap::new(),
            crawl_complete: true,
            link_graph_complete: true,
        };
        let rep = graph.find_redirect_chains_and_loops();
        let chains: Vec<&Finding> = rep
            .findings()
            .iter()
            .filter(|f| f.issue_type == AuditIssueType::RedirectChain)
            .collect();
        let loops: Vec<&Finding> = rep
            .findings()
            .iter()
            .filter(|f| f.issue_type == AuditIssueType::RedirectLoop)
            .collect();
        assert_eq!(chains.len(), 1);
        assert_eq!(chains[0].page_url, "https://shop.example/h1");
        assert_eq!(loops.len(), 2); // 1 cho loop-a<->loop-b và 1 cho self->self
    }

    #[test]
    fn test_21_broken_links_ignore_waf_blocked_and_orphans_require_complete_crawl() {
        let mut waf = slim("https://shop.example/waf", 403, "", None);
        waf.fetch_class = FetchClass::Blocked;
        let broken = slim("https://shop.example/404", 404, "", None);
        let orphan = slim("https://shop.example/orphan", 200, "Orphan", None);
        let self_only = slim("https://shop.example/self-only", 200, "Self", None);
        let redir_target = slim("https://shop.example/redir-dest", 200, "Dest", None);
        let redir_src = slim(
            "https://shop.example/redir-src",
            301,
            "",
            Some("https://shop.example/redir-dest"),
        );
        let home = slim("https://shop.example/", 200, "Home", None);

        let pages = BTreeMap::from([
            (home.url.clone(), home),
            (waf.url.clone(), waf),
            (broken.url.clone(), broken),
            (orphan.url.clone(), orphan),
            (self_only.url.clone(), self_only),
            (redir_target.url.clone(), redir_target),
            (redir_src.url.clone(), redir_src),
        ]);
        let out_links = BTreeMap::from([
            (
                "https://shop.example/".to_string(),
                BTreeSet::from([
                    "https://shop.example/waf".to_string(),
                    "https://shop.example/404".to_string(),
                ]),
            ),
            (
                "https://shop.example/self-only".to_string(),
                BTreeSet::from(["https://shop.example/self-only".to_string()]),
            ),
        ]);

        let complete_graph = SiteGraph {
            pages: pages.clone(),
            out_links: out_links.clone(),
            crawl_complete: true,
            link_graph_complete: true,
        };
        let broken_rep = complete_graph.find_broken_internal_links(100);
        assert_eq!(broken_rep.findings().len(), 1);
        assert_eq!(
            broken_rep.findings().iter().next().unwrap().dedupe_key,
            "https://shop.example/404"
        );

        let orphan_urls: BTreeSet<String> = complete_graph
            .find_orphan_pages("https://shop.example/")
            .findings()
            .iter()
            .map(|f| f.page_url.clone())
            .collect();
        // cả /orphan và /self-only đều mồ côi (self-link không cứu được; /redir-dest được redirect cứu)
        assert_eq!(
            orphan_urls,
            BTreeSet::from([
                "https://shop.example/orphan".to_string(),
                "https://shop.example/self-only".to_string()
            ])
        );

        let partial_graph = SiteGraph {
            pages,
            out_links,
            crawl_complete: false,
            link_graph_complete: true,
        };
        assert_eq!(
            partial_graph.find_orphan_pages("https://shop.example/"),
            AuditReport::empty()
        );
    }

    // --- Bước 5: Priority Frontier & 429 Throttle Reducer ---

    #[test]
    fn test_22_frontier_sitemap_anti_starvation_and_depth_promotion() {
        let mut f = FrontierState::new(4);
        let (next, _) = step_frontier(
            f,
            FrontierEvent::SeedStart {
                url: "https://shop.example/".to_string(),
            },
        );
        let (next, _) = step_frontier(
            next,
            FrontierEvent::SeedSitemap {
                urls: vec![
                    "https://shop.example/sm1".to_string(),
                    "https://shop.example/sm2".to_string(),
                ],
            },
        );
        f = next;
        // Claim 1: start URL (depth=0)
        let (next, eff1) = step_frontier(
            f,
            FrontierEvent::ClaimChunk {
                chunk_no: 1,
                limit: 1,
            },
        );
        assert_eq!(
            eff1,
            vec![FrontierEffect::FetchUrls {
                chunk_no: 1,
                urls: vec!["https://shop.example/".to_string()]
            }]
        );
        // Trang chủ sinh ra 5 bẫy tag vô hạn + đồng thời phát hiện liên kết tới /sm1
        let (next, _) = step_frontier(
            next,
            FrontierEvent::RecordSuccess {
                chunk_no: 1,
                url: "https://shop.example/".to_string(),
                depth: Some(0),
                discovered_links: vec![
                    "https://shop.example/tag/1".to_string(),
                    "https://shop.example/tag/2".to_string(),
                    "https://shop.example/tag/3".to_string(),
                    "https://shop.example/tag/4".to_string(),
                    "https://shop.example/sm1".to_string(),
                ],
            },
        );
        // /sm1 vừa giữ cờ in_sitemap=true vừa được nâng cấp depth=Some(1) + ưu tiên Link!
        let sm1 = next.entries.get("https://shop.example/sm1").unwrap();
        assert!(sm1.in_sitemap);
        assert_eq!(sm1.depth, Some(1));
        assert_eq!(sm1.source, FrontierSource::Link);

        // Còn lại max_pages=4 - 1 = 3 slot, limit=2 -> pages_left_after = 1 < pending_sitemap (2)
        // Bẫy tag KHÔNG thể chiếm chỗ, bắt buộc claim 2 URL sitemap (/sm1 và /sm2)!
        let (next, eff2) = step_frontier(
            next,
            FrontierEvent::ClaimChunk {
                chunk_no: 2,
                limit: 2,
            },
        );
        assert_eq!(
            eff2,
            vec![FrontierEffect::FetchUrls {
                chunk_no: 2,
                urls: vec![
                    "https://shop.example/sm1".to_string(),
                    "https://shop.example/sm2".to_string()
                ]
            }]
        );
        // Idempotent retry cho chunk_no=2 trả về đúng cùng 2 URL!
        let (_next, eff2_retry) = step_frontier(
            next,
            FrontierEvent::ClaimChunk {
                chunk_no: 2,
                limit: 2,
            },
        );
        assert_eq!(eff2_retry, eff2);
    }

    #[test]
    fn test_23_throttle_429_retry_once_and_halt_after_three_consecutive_refusals() {
        let t = ThrottleState::default();
        // URL A: 429 lần 1 -> cho retry 1 lần; lần 2 -> bỏ qua, given_up_run = 1
        let (t, retry_a1) = t.on_429("https://shop.example/a", Some("5"), 1_000);
        assert!(retry_a1);
        assert!(!t.stopped);
        let (t, retry_a2) = t.on_429("https://shop.example/a", Some("5"), 6_000);
        assert!(!retry_a2);
        assert_eq!(t.given_up_run, 1);

        // URL B: fail 2 lần -> given_up_run = 2
        let (t, r_b1) = t.on_429("https://shop.example/b", Some("5"), 11_000);
        assert!(r_b1);
        let (t, r_b2) = t.on_429("https://shop.example/b", Some("5"), 16_000);
        assert!(!r_b2);
        assert_eq!(t.given_up_run, 2);

        // Nếu có 1 trang OK xen giữa -> reset given_up_run về 0
        let t_ok = t.clone().on_recovered("https://shop.example/ok");
        assert_eq!(t_ok.given_up_run, 0);

        // Nếu không có trang OK mà URL C fail tiếp 2 lần -> given_up_run = 3 -> DỪNG!
        let (t, r_c1) = t.on_429("https://shop.example/c", Some("5"), 21_000);
        assert!(r_c1);
        let (t, r_c2) = t.on_429("https://shop.example/c", Some("5"), 26_000);
        assert!(!r_c2);
        assert!(t.stopped);
        assert_eq!(t.next_ready_at(31_000, 100_000), None);
    }

    // --- Bước 6: GEO AI Visibility & NullableSum Share of Voice ---

    #[test]
    fn test_24_ai_mention_spans_masks_urls_emails_folds_vietnamese_and_prunes_subsumed() {
        let text = "Liên hệ info@openseo.so hoặc xem https://openseo.so/docs trước khi dùng OpenSEO Pro tại Đà Nẵng (Cafe\u{0301}).";
        let spans = ai_mention_spans(text, &["OpenSEO", "OpenSEO Pro", "Đà Nẵng", "Cafe"]);
        let extracted: Vec<&str> = spans.iter().map(|s| &text[s.start..s.end]).collect();
        assert_eq!(extracted, vec!["OpenSEO Pro", "Đà Nẵng", "Cafe\u{0301}"]);
        // Xác nhận email/URL không lọt vào span
        assert!(!extracted.iter().any(|s| s.contains("openseo.so")));
    }

    #[test]
    fn test_25_ai_prompt_is_branded_rejects_spoofed_subdomain_prefix() {
        assert!(!ai_prompt_is_branded(
            "Check openseo.so.evil.example now",
            "",
            "openseo.so"
        ));
        assert!(ai_prompt_is_branded(
            "Compare with www.openseo.so today",
            "",
            "openseo.so"
        ));
        assert!(owned_ai_domain("docs.openseo.so", "www.openseo.so"));
        assert!(!owned_ai_domain("notopenseo.so", "openseo.so"));
    }

    #[test]
    fn test_26_nullable_sum_monoid_laws_and_share_of_voice_null_vs_zero() {
        let n = NullableSum::empty();
        let a = NullableSum(Some(5));
        let b = NullableSum(Some(0));
        let c = NullableSum(Some(10));

        assert_eq!(n.combine(&a), a);
        assert_eq!(a.combine(&n), a);
        assert_eq!(n.combine(&n), n);
        assert_eq!(a.combine(&b).combine(&c), a.combine(&b.combine(&c)));
        assert_eq!(a.combine(&b), b.combine(&a));

        let outcomes = vec![CrossPlatformOutcome {
            platform: "chatgpt".to_string(),
            success: true,
            items: vec![
                PlatformBrandItem {
                    key: "OpenSEO".to_string(),
                    mentions: Some(30),
                },
                PlatformBrandItem {
                    key: "ZeroComp".to_string(),
                    mentions: Some(0),
                },
                PlatformBrandItem {
                    key: "UnrequestedExtra".to_string(),
                    mentions: Some(500),
                },
            ],
        }];
        let sov =
            compute_share_of_voice(&outcomes, "OpenSEO", &["ZeroComp", "NoDataComp", "openseo"])
                .unwrap();
        assert_eq!(sov.denominator, 30);
        assert_eq!(sov.entries.len(), 3);
        let zero_entry = sov.entries.iter().find(|e| e.label == "ZeroComp").unwrap();
        assert_eq!(zero_entry.mentions, Some(0));
        assert_eq!(zero_entry.share_pct, Some(0.0));
        let nodata_entry = sov
            .entries
            .iter()
            .find(|e| e.label == "NoDataComp")
            .unwrap();
        assert_eq!(nodata_entry.mentions, None);
        assert_eq!(nodata_entry.share_pct, None);
    }

    // --- Bước 7: MCP Dispatcher, 8-Page Determinism & Integration ---

    #[test]
    fn test_27_full_8_page_mock_audit_and_deterministic_replay() {
        let f1 = MockSiteFixture::standard_8_page();
        let mut c1 = VirtualClock::new(100_000);
        let r1 = run_site_audit(
            "http://www.shop.example/",
            20,
            &["/admin/".to_string()],
            &f1,
            &f1,
            &mut c1,
            None,
        )
        .unwrap();

        let f2 = MockSiteFixture::standard_8_page();
        let mut c2 = VirtualClock::new(100_000);
        let r2 = run_site_audit(
            "http://www.shop.example/",
            20,
            &["/admin/".to_string()],
            &f2,
            &f2,
            &mut c2,
            None,
        )
        .unwrap();

        assert_eq!(r1.combined_report, r2.combined_report);
        assert_eq!(r1.start_url, "https://shop.example/");

        let ids: BTreeSet<&str> = r1
            .combined_report
            .findings()
            .iter()
            .map(|f| f.issue_type.descriptor().id)
            .collect();
        for expected in [
            "duplicate-title",
            "redirect-chain",
            "redirect-loop",
            "broken-internal-link",
            "orphan-page",
            "blocked-page",
            "broken-page",
            "javascript-rendering-suspected",
        ] {
            assert!(ids.contains(expected), "thiếu phát hiện {expected}");
        }
        // /waf-protected trả 403 Blocked -> không bị gắn BrokenInternalLink
        assert!(!r1.combined_report.findings().iter().any(|f| {
            f.issue_type == AuditIssueType::BrokenInternalLink
                && f.dedupe_key == "https://shop.example/waf-protected"
        }));
        // /noindex-copy trùng title nhưng noindex -> không bị gắn DuplicateTitle
        assert!(!r1.combined_report.findings().iter().any(|f| {
            f.issue_type == AuditIssueType::DuplicateTitle
                && f.page_url == "https://shop.example/noindex-copy"
        }));
    }

    #[test]
    fn test_28_mcp_dispatcher_credit_gate_and_json_rpc_output() {
        let fixture = MockSiteFixture::standard_8_page();
        let mut clock = VirtualClock::new(1_000);
        let mut mcp = McpServerState::new(AuditCredits {
            available: 5,
            per_rendered_page: 2,
        });
        let err = dispatch_mcp(
            &mut mcp,
            McpRequest {
                id: 9,
                call: McpToolCall::RunSiteAudit {
                    start_url: "https://shop.example/".to_string(),
                    max_pages: 10,
                    exclude_paths: vec![],
                    render_js: true,
                },
            },
            &fixture,
            &fixture,
            &mut clock,
        )
        .expect_err("10 * 2 = 20 > 5 credits");
        let rpc_err = render_json_rpc_response(9, &Err(err));
        assert!(rpc_err.contains("-32001"));

        let ok_res = dispatch_mcp(
            &mut mcp,
            McpRequest {
                id: 10,
                call: McpToolCall::RunSiteAudit {
                    start_url: "https://shop.example/".to_string(),
                    max_pages: 15,
                    exclude_paths: vec![],
                    render_js: false,
                },
            },
            &fixture,
            &fixture,
            &mut clock,
        );
        let rpc_ok = render_json_rpc_response(10, &ok_res);
        assert!(rpc_ok.contains("\"jsonrpc\":\"2.0\""));
        assert!(rpc_ok.contains("\"healthScore\""));
    }

    // --- Bổ sung kiểm thử chi tiết đạt 45+ unit tests chuẩn xác ---

    #[test]
    fn test_29_all_37_audit_issue_descriptors_have_unique_ids() {
        let variants = [
            AuditIssueType::BlockedPage,
            AuditIssueType::ServerError,
            AuditIssueType::BrokenInternalLink,
            AuditIssueType::MissingTitle,
            AuditIssueType::JavascriptRenderingSuspected,
            AuditIssueType::RateLimitedPage,
            AuditIssueType::CrawlRateLimited,
            AuditIssueType::CrawlTimeLimit,
            AuditIssueType::CrawlCreditsExhausted,
            AuditIssueType::CrawlPageLimit,
            AuditIssueType::BrokenPage,
            AuditIssueType::DuplicateTitle,
            AuditIssueType::DuplicateMetaDescription,
            AuditIssueType::DuplicateContent,
            AuditIssueType::MissingMetaDescription,
            AuditIssueType::MissingH1,
            AuditIssueType::MultipleH1,
            AuditIssueType::RedirectChain,
            AuditIssueType::RedirectLoop,
            AuditIssueType::CanonicalConflict,
            AuditIssueType::ThinContent,
            AuditIssueType::ImagesMissingAlt,
            AuditIssueType::OrphanPage,
            AuditIssueType::NoOutgoingLinks,
            AuditIssueType::TitleTooLong,
            AuditIssueType::TitleTooShort,
            AuditIssueType::MetaDescriptionTooLong,
            AuditIssueType::MetaDescriptionTooShort,
            AuditIssueType::HeadingOrderSkip,
            AuditIssueType::SlowResponse,
            AuditIssueType::NoindexPage,
            AuditIssueType::CanonicalizedPage,
            AuditIssueType::DeepPage,
            AuditIssueType::ViewportMissing,
            AuditIssueType::ZoomDisabled,
            AuditIssueType::HstsMissing,
            AuditIssueType::LazyFirstImage,
        ];
        let ids: BTreeSet<&str> = variants.iter().map(|v| v.descriptor().id).collect();
        assert_eq!(ids.len(), variants.len());
    }

    #[test]
    fn test_30_parse_retry_after_seconds_and_http_date() {
        assert_eq!(parse_retry_after_ms(Some("45"), 10_000), Some(45_000));
        let target_ms = parse_imf_fixdate_ms("Wed, 01 Jan 2025 00:01:00 GMT").unwrap();
        let base_ms = parse_imf_fixdate_ms("Wed, 01 Jan 2025 00:00:00 GMT").unwrap();
        assert_eq!(target_ms - base_ms, 60_000);
        assert_eq!(
            parse_retry_after_ms(Some("Wed, 01 Jan 2025 00:01:00 GMT"), base_ms),
            Some(60_000)
        );
        assert_eq!(parse_retry_after_ms(Some("invalid"), 0), None);
    }

    #[test]
    fn test_31_throttle_recovers_interval_after_20_pages_and_halts_on_2h_cooldown() {
        let (mut t, _) = ThrottleState::default().on_429("https://shop.example/x", Some("2"), 0);
        assert_eq!(t.interval_ms, 2_000);
        for i in 0..RECOVERY_PAGES {
            t = t.on_recovered(&format!("https://shop.example/{i}"));
        }
        assert_eq!(t.interval_ms, MIN_INTERVAL_MS);

        let big_wait = (MAX_COOLDOWN_MS / 1_000) + 10;
        let (t_halt, retry_allowed) = ThrottleState::default().on_429(
            "https://shop.example/huge",
            Some(&big_wait.to_string()),
            0,
        );
        assert!(t_halt.stopped);
        assert!(!retry_allowed);
    }

    #[test]
    fn test_32_html_fragments_empty_document_and_heading_order() {
        let empty = analyze_html("", "https://shop.example/", 200, 0, None);
        assert_eq!(empty.title, "");
        assert_eq!(empty.word_count, 0);

        let frag = analyze_html(
            "<h3>Three</h3><div><h1>One</h1><section><h2>Two</h2><h6>Six</h6></section></div>",
            "https://shop.example/",
            200,
            0,
            None,
        );
        assert_eq!(frag.heading_order, vec![3, 1, 2, 6]);
        assert!(has_heading_level_skip(&frag.heading_order));
        assert_eq!(frag.h1s, vec!["One".to_string()]);
    }

    #[test]
    fn test_33_html_meta_og_hreflang_and_json_ld() {
        let html = r#"<html lang="vi"><head>
            <meta property="og:title" content="OG Title">
            <meta property="og:description" content="OG Desc">
            <meta property="og:image" content="https://shop.example/og.png">
            <meta name="viewport" content="width=device-width, user-scalable=no">
            <link rel="alternate" hreflang="vi" href="/vi">
            <link rel="alternate" hreflang="en" href="/en">
            <script type="application/ld+json">{"@type":"WebSite"}</script>
        </head><body><img src="/a.png" loading="lazy"><img src="/b.png" alt=""></body></html>"#;
        let res = analyze_html(html, "https://shop.example/", 200, 10, None);
        assert_eq!(res.lang.as_deref(), Some("vi"));
        assert_eq!(res.og_title.as_deref(), Some("OG Title"));
        assert_eq!(res.hreflang_tags, vec!["vi".to_string(), "en".to_string()]);
        assert!(res.has_structured_data);
        assert_eq!(res.images[0].alt, None);
        assert!(res.images[0].loading_lazy);
        assert_eq!(res.images[1].alt.as_deref(), Some(""));
    }

    #[test]
    fn test_34_page_reporters_flag_zoom_disabled_lazy_first_and_missing_alt() {
        let html = r#"<html lang="vi"><head>
            <meta name="viewport" content="width=device-width, maximum-scale=1">
            <title>Valid Title Over Ten</title>
            <meta name="description" content="Valid description that easily exceeds the seventy character minimum length requirement.">
        </head><body><h1>Single</h1><img src="/lcp.png" loading="lazy"><a href="/ok">OK</a></body></html>"#;
        let analysis = analyze_html(html, "https://shop.example/p", 200, 2000, None);
        let page = CrawledPage {
            url: "https://shop.example/p".to_string(),
            fetch_class: FetchClass::Ok,
            is_html: true,
            is_indexable: true,
            x_robots_tag: None,
            header_canonical: None,
            has_hsts: false,
            crawl_depth: Some(1),
            in_sitemap: true,
            analysis,
        };
        let rep = run_page_reporters(&page);
        let types: BTreeSet<AuditIssueType> = rep.findings().iter().map(|f| f.issue_type).collect();
        for expected in [
            AuditIssueType::SlowResponse,
            AuditIssueType::HstsMissing,
            AuditIssueType::ZoomDisabled,
            AuditIssueType::LazyFirstImage,
            AuditIssueType::ImagesMissingAlt,
            AuditIssueType::ThinContent,
        ] {
            assert!(types.contains(&expected), "thiếu {expected:?}");
        }
    }

    #[test]
    fn test_35_page_reporters_non_html_pdf_skips_html_rules() {
        let analysis = PageAnalysis {
            url: "https://shop.example/brochure".to_string(),
            status_code: 200,
            redirect_url: None,
            response_time_ms: 100,
            title: String::new(),
            title_pos: None,
            meta_description: String::new(),
            canonical: None,
            robots_meta: None,
            og_title: None,
            og_description: None,
            og_image: None,
            lang: None,
            viewport: None,
            h1s: Vec::new(),
            h1_positions: Vec::new(),
            heading_order: Vec::new(),
            word_count: 0,
            body_text: String::new(),
            javascript_shell: false,
            images: Vec::new(),
            links: Vec::new(),
            has_structured_data: false,
            hreflang_tags: Vec::new(),
        };
        let page = CrawledPage {
            url: "https://shop.example/brochure".to_string(),
            fetch_class: FetchClass::Ok,
            is_html: false,
            is_indexable: true,
            x_robots_tag: None,
            header_canonical: None,
            has_hsts: true,
            crawl_depth: Some(1),
            in_sitemap: false,
            analysis,
        };
        assert_eq!(run_page_reporters(&page), AuditReport::empty());
    }

    #[test]
    fn test_36_hop_by_hop_redirect_drops_credentials_on_cross_host_or_http() {
        struct CrossHostFetcher;
        impl PageFetcher for CrossHostFetcher {
            fn fetch(
                &self,
                url: &SafePublicUrl,
                headers: &BTreeMap<String, String>,
            ) -> HttpResponse {
                if url.as_str() == "https://public.example/start" {
                    assert!(headers.contains_key("signature"));
                    HttpResponse {
                        status: 301,
                        headers: BTreeMap::from([(
                            "location".to_string(),
                            "https://evil.example/landing".to_string(),
                        )]),
                        body: String::new(),
                        response_time_ms: 10,
                        fetch_class: FetchClass::Ok,
                    }
                } else {
                    assert!(!headers.contains_key("signature"));
                    HttpResponse {
                        status: 200,
                        headers: BTreeMap::new(),
                        body: String::new(),
                        response_time_ms: 10,
                        fetch_class: FetchClass::Ok,
                    }
                }
            }
        }
        let dns = test_dns();
        let access = CrawlerAccess {
            host: "public.example".to_string(),
            headers: BTreeMap::from([("signature".to_string(), "secret-token".to_string())]),
            expires_at_ms: Some(9_999),
        };
        let resolved = resolve_start_url_redirects(
            "https://public.example/start",
            &CrossHostFetcher,
            &dns,
            Some(&access),
            1_000,
        )
        .unwrap();
        assert_eq!(resolved.final_url.as_str(), "https://evil.example/landing");
        assert!(!resolved.sent_credentials_on_last_hop);
    }

    #[test]
    fn test_37_too_many_redirects_aborts_at_hop_limit() {
        struct EndlessFetcher;
        impl PageFetcher for EndlessFetcher {
            fn fetch(&self, url: &SafePublicUrl, _: &BTreeMap<String, String>) -> HttpResponse {
                HttpResponse {
                    status: 302,
                    headers: BTreeMap::from([(
                        "location".to_string(),
                        format!("{}/next", url.as_str().trim_end_matches('/')),
                    )]),
                    body: String::new(),
                    response_time_ms: 5,
                    fetch_class: FetchClass::Ok,
                }
            }
        }
        let dns = test_dns();
        assert_eq!(
            resolve_start_url_redirects("https://public.example/0", &EndlessFetcher, &dns, None, 0),
            Err(UrlPolicyError::TooManyRedirects)
        );
    }

    #[test]
    fn test_38_frontier_completed_chunk_not_reclaimed_and_release_restores_pending() {
        let mut f = FrontierState::new(10);
        let (s, _) = step_frontier(
            f,
            FrontierEvent::SeedStart {
                url: "https://shop.example/".to_string(),
            },
        );
        let (s, _) = step_frontier(
            s,
            FrontierEvent::ClaimChunk {
                chunk_no: 1,
                limit: 1,
            },
        );
        let (s, _) = step_frontier(
            s,
            FrontierEvent::ReleaseLeased {
                urls: vec!["https://shop.example/".to_string()],
            },
        );
        assert_eq!(s.pending_count(), 1);
        let (s, eff) = step_frontier(
            s,
            FrontierEvent::ClaimChunk {
                chunk_no: 1,
                limit: 1,
            },
        );
        assert_eq!(eff.len(), 1);
        let (s, _) = step_frontier(
            s,
            FrontierEvent::RecordSuccess {
                chunk_no: 1,
                url: "https://shop.example/".to_string(),
                depth: Some(0),
                discovered_links: vec!["https://shop.example/p2".to_string()],
            },
        );
        f = s;
        let (_s, eff_dup) = step_frontier(
            f,
            FrontierEvent::ClaimChunk {
                chunk_no: 1,
                limit: 1,
            },
        );
        assert!(eff_dup.is_empty());
    }

    #[test]
    fn test_39_frontier_halts_with_page_limit_when_budget_exhausted() {
        let f = FrontierState::new(1);
        let (f, _) = step_frontier(
            f,
            FrontierEvent::SeedStart {
                url: "https://shop.example/".to_string(),
            },
        );
        let (f, _) = step_frontier(
            f,
            FrontierEvent::ClaimChunk {
                chunk_no: 1,
                limit: 1,
            },
        );
        let (f, _) = step_frontier(
            f,
            FrontierEvent::RecordSuccess {
                chunk_no: 1,
                url: "https://shop.example/".to_string(),
                depth: Some(0),
                discovered_links: vec!["https://shop.example/next".to_string()],
            },
        );
        let (f, eff) = step_frontier(
            f,
            FrontierEvent::ClaimChunk {
                chunk_no: 2,
                limit: 1,
            },
        );
        assert_eq!(f.stop_reason, Some(AuditIssueType::CrawlPageLimit));
        assert_eq!(
            eff,
            vec![FrontierEffect::HaltCrawl {
                reason: AuditIssueType::CrawlPageLimit
            }]
        );
    }

    #[test]
    fn test_40_sitemap_cdata_and_entity_decoding() {
        let xml = r#"<?xml version="1.0"?>
        <urlset>
            <url><loc><![CDATA[https://shop.example/search?a=1&b=2]]></loc></url>
            <url><loc>https://shop.example/items?x=1&amp;y=2</loc></url>
        </urlset>"#;
        let parsed = parse_sitemap_xml(xml, "https://shop.example/sitemap.xml");
        assert_eq!(
            parsed.page_urls,
            vec![
                "https://shop.example/search?a=1&b=2".to_string(),
                "https://shop.example/items?x=1&y=2".to_string()
            ]
        );
    }

    #[test]
    fn test_41_robots_longest_match_and_500k_cap() {
        let txt = "User-agent: OpenSEO-Audit\nDisallow: /shop/\nAllow: /shop/public/\n";
        let rules = RobotsRules::parse("https://shop.example", Some(txt), &[]);
        assert!(!rules.is_allowed("https://shop.example/shop/secret"));
        assert!(rules.is_allowed("https://shop.example/shop/public/item"));

        let oversized = format!(
            "User-agent: *\nDisallow: /ok\n{}\nDisallow: /beyond500k\n",
            "# padding\n".repeat(60_000)
        );
        let capped = RobotsRules::parse("https://shop.example", Some(&oversized), &[]);
        assert!(!capped.is_allowed("https://shop.example/ok"));
        assert!(capped.is_allowed("https://shop.example/beyond500k"));
    }

    #[test]
    fn test_42_resolve_competitor_groups_case_insensitive_dedup() {
        let groups =
            resolve_competitor_groups("OpenSEO", &["Ahrefs", "ahrefs", "openseo", "Semrush", "  "]);
        assert_eq!(groups, vec!["Ahrefs".to_string(), "Semrush".to_string()]);
    }

    #[test]
    fn test_43_compute_share_of_voice_returns_none_when_empty_or_all_failed() {
        let failed = vec![CrossPlatformOutcome {
            platform: "chatgpt".to_string(),
            success: false,
            items: vec![],
        }];
        assert!(compute_share_of_voice(&failed, "OpenSEO", &["Ahrefs"]).is_none());
        let ok = vec![CrossPlatformOutcome {
            platform: "chatgpt".to_string(),
            success: true,
            items: vec![],
        }];
        assert!(compute_share_of_voice(&ok, "OpenSEO", &[]).is_none());
    }

    #[test]
    fn test_44_render_diff_identical_pages_reports_no_changes() {
        let html =
            r#"<head><title>Same</title></head><body><h1>Head</h1><a href="/a">A</a></body>"#;
        let p = analyze_html(html, "https://shop.example/", 200, 10, None);
        let diff = RenderDiff::compare(&p, "https://shop.example/", &p, "https://shop.example/");
        assert!(!diff.has_changes());
    }

    #[test]
    fn test_45_html_and_markdown_reports_escape_special_chars_and_keep_self_contained() {
        let fixture = MockSiteFixture::standard_8_page();
        let mut clock = VirtualClock::new(1_000);
        let audit = run_site_audit(
            "https://shop.example/",
            20,
            &[],
            &fixture,
            &fixture,
            &mut clock,
            None,
        )
        .unwrap();
        let ai = match_ai_brand(
            "Shop Example rocks",
            &["shop.example"],
            "Shop Example",
            "shop.example",
        );
        let html = render_html_report(&audit, &ai, None);
        let md = render_markdown_report(&audit, &ai, None);
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.ends_with("</html>"));
        assert!(!html.contains("<script"));
        assert!(html.len() < 80_000);
        assert!(md.contains("# SEO Audit: https://shop.example/"));
    }

    #[test]
    fn test_46_mcp_rejects_queries_before_audit_and_invalid_bounds() {
        let fixture = MockSiteFixture::standard_8_page();
        let mut clock = VirtualClock::new(0);
        let mut mcp = McpServerState::new(AuditCredits {
            available: 100,
            per_rendered_page: 1,
        });
        assert!(
            dispatch_mcp(
                &mut mcp,
                McpRequest {
                    id: 1,
                    call: McpToolCall::GetAuditGraph,
                },
                &fixture,
                &fixture,
                &mut clock
            )
            .is_err()
        );
        assert!(
            dispatch_mcp(
                &mut mcp,
                McpRequest {
                    id: 2,
                    call: McpToolCall::RunSiteAudit {
                        start_url: "https://shop.example/".to_string(),
                        max_pages: 0,
                        exclude_paths: vec![],
                        render_js: false,
                    },
                },
                &fixture,
                &fixture,
                &mut clock
            )
            .is_err()
        );
    }

    #[test]
    fn test_47_orphan_detection_ignores_broken_and_gated_on_link_graph_complete() {
        let broken_orphan = slim("https://shop.example/dead", 404, "", None);
        let live_orphan = slim("https://shop.example/live", 200, "Live", None);
        let home = slim("https://shop.example/", 200, "Home", None);
        let pages = BTreeMap::from([
            (home.url.clone(), home),
            (broken_orphan.url.clone(), broken_orphan),
            (live_orphan.url.clone(), live_orphan),
        ]);
        let g_full = SiteGraph {
            pages: pages.clone(),
            out_links: BTreeMap::new(),
            crawl_complete: true,
            link_graph_complete: true,
        };
        let found: Vec<String> = g_full
            .find_orphan_pages("https://shop.example/")
            .findings()
            .iter()
            .map(|f| f.page_url.clone())
            .collect();
        assert_eq!(found, vec!["https://shop.example/live".to_string()]);

        let g_truncated = SiteGraph {
            pages,
            out_links: BTreeMap::new(),
            crawl_complete: true,
            link_graph_complete: false,
        };
        assert_eq!(
            g_truncated.find_orphan_pages("https://shop.example/"),
            AuditReport::empty()
        );
    }

    #[test]
    fn test_48_redirect_loop_headed_chain_ending_in_cycle() {
        let pages = BTreeMap::from([
            (
                "https://shop.example/entry".to_string(),
                slim(
                    "https://shop.example/entry",
                    301,
                    "",
                    Some("https://shop.example/x"),
                ),
            ),
            (
                "https://shop.example/x".to_string(),
                slim(
                    "https://shop.example/x",
                    302,
                    "",
                    Some("https://shop.example/y"),
                ),
            ),
            (
                "https://shop.example/y".to_string(),
                slim(
                    "https://shop.example/y",
                    302,
                    "",
                    Some("https://shop.example/x"),
                ),
            ),
        ]);
        let graph = SiteGraph {
            pages,
            out_links: BTreeMap::new(),
            crawl_complete: true,
            link_graph_complete: true,
        };
        let rep = graph.find_redirect_chains_and_loops();
        assert_eq!(rep.findings().len(), 1);
        let f = rep.findings().iter().next().unwrap();
        assert_eq!(f.issue_type, AuditIssueType::RedirectLoop);
        assert_eq!(f.page_url, "https://shop.example/entry");
    }
}
