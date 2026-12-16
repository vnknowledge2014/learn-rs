#![forbid(unsafe_code)]

//! Chương 02: Hệ sinh thái Cargo, quy tắc phiên bản SemVer (^),
//! kiểm định `Cargo.toml` / `Cargo.lock`, cấu hình Debug vs Release và định dạng chuẩn.

use std::fmt;

/// Đại diện một phiên bản chuẩn Semantic Versioning (`major.minor.patch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl SemVer {
    /// Tạo `SemVer` trực tiếp từ 3 thành phần số.
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Phân tích chuỗi `"1.2.3"` (cho phép bỏ tiền tố `^` nếu có) thành `SemVer`.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim().strip_prefix('^').unwrap_or(raw.trim());
        let mut parts = trimmed.split('.');
        let major_s = parts
            .next()
            .ok_or_else(|| format!("phiên bản rỗng: '{raw}'"))?;
        let minor_s = parts
            .next()
            .ok_or_else(|| format!("thiếu thành phần minor trong '{raw}'"))?;
        let patch_s = parts
            .next()
            .ok_or_else(|| format!("thiếu thành phần patch trong '{raw}'"))?;
        if parts.next().is_some() {
            return Err(format!(
                "phiên bản có quá 3 phần phân tách bởi '.': '{raw}'"
            ));
        }

        let parse_part = |s: &str, label: &str| -> Result<u32, String> {
            if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("{label} không hợp lệ trong '{raw}': '{s}'"));
            }
            s.parse::<u32>()
                .map_err(|_| format!("{label} tràn dải u32 trong '{raw}'"))
        };

        Ok(Self {
            major: parse_part(major_s, "major")?,
            minor: parse_part(minor_s, "minor")?,
            patch: parse_part(patch_s, "patch")?,
        })
    }

    /// Kiểm tra xem `self` (phiên bản cài đặt) có thỏa yêu cầu caret (`^req`) của Cargo hay không.
    ///
    /// Quy tắc Cargo SemVer caret:
    /// - `major > 0`: chấp nhận `[M.m.p, (M+1).0.0)`
    /// - `major == 0 && minor > 0`: chấp nhận `[0.m.p, 0.(m+1).0)`
    /// - `major == 0 && minor == 0`: chỉ khớp chính xác `0.0.p`
    pub fn matches_caret(&self, req: &SemVer) -> bool {
        if self < req {
            return false;
        }
        if req.major > 0 {
            self.major == req.major
        } else if req.minor > 0 {
            self.major == 0 && self.minor == req.minor
        } else {
            self.major == 0 && self.minor == 0 && self.patch == req.patch
        }
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Ba cấu hình biên dịch tiêu chuẩn trong hệ sinh thái Cargo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildProfile {
    Debug,
    Release,
    ReleaseSmall,
}

/// Thông số kỹ thuật cụ thể do Cargo truyền xuống `rustc` và LLVM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileSpec {
    pub name: &'static str,
    pub opt_level: &'static str,
    pub overflow_checks: bool,
    pub debug_assertions: bool,
    pub target_dir: &'static str,
}

impl BuildProfile {
    /// Trả về bộ tham số biên dịch của từng hồ sơ Cargo.
    pub const fn spec(self) -> ProfileSpec {
        match self {
            BuildProfile::Debug => ProfileSpec {
                name: "dev (debug)",
                opt_level: "0",
                overflow_checks: true,
                debug_assertions: true,
                target_dir: "target/debug/",
            },
            BuildProfile::Release => ProfileSpec {
                name: "release",
                opt_level: "3",
                overflow_checks: false,
                debug_assertions: false,
                target_dir: "target/release/",
            },
            BuildProfile::ReleaseSmall => ProfileSpec {
                name: "release-small",
                opt_level: "z",
                overflow_checks: false,
                debug_assertions: false,
                target_dir: "target/release/",
            },
        }
    }
}

/// Biểu diễn cấu trúc tối giản của một tệp kê khai `Cargo.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MiniManifest {
    pub name: String,
    pub version: SemVer,
    pub edition: String,
    pub dependencies: Vec<(String, SemVer)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ManifestSection {
    None,
    Package,
    Dependencies,
}

fn unquote_toml_str(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        Ok(trimmed[1..trimmed.len() - 1].to_string())
    } else {
        Err(format!(
            "giá trị chuỗi TOML phải nằm trong ngoặc kép: '{trimmed}'"
        ))
    }
}

fn is_valid_crate_ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl MiniManifest {
    /// Phân tích và kiểm định tính hợp lệ của nội dung `Cargo.toml` tối giản.
    pub fn parse(source: &str) -> Result<Self, String> {
        let mut section = ManifestSection::None;
        let mut name: Option<String> = None;
        let mut version: Option<SemVer> = None;
        let mut edition: Option<String> = None;
        let mut dependencies: Vec<(String, SemVer)> = Vec::new();

        for (line_idx, raw_line) in source.lines().enumerate() {
            let line_no = line_idx + 1;
            let without_comment = raw_line.split('#').next().unwrap_or("").trim();
            if without_comment.is_empty() {
                continue;
            }
            if without_comment.starts_with('[') && without_comment.ends_with(']') {
                match without_comment {
                    "[package]" => section = ManifestSection::Package,
                    "[dependencies]" => section = ManifestSection::Dependencies,
                    other => {
                        return Err(format!("dòng {line_no}: bảng không hỗ trợ '{other}'"));
                    }
                }
                continue;
            }

            let (k_raw, v_raw) = without_comment
                .split_once('=')
                .ok_or_else(|| format!("dòng {line_no}: thiếu dấu '=' trong cặp khóa-giá trị"))?;
            let key = k_raw.trim();
            let val = unquote_toml_str(v_raw)?;

            match section {
                ManifestSection::None => {
                    return Err(format!(
                        "dòng {line_no}: khóa '{key}' phải nằm trong [package] hoặc [dependencies]"
                    ));
                }
                ManifestSection::Package => match key {
                    "name" => {
                        if !is_valid_crate_ident(&val) {
                            return Err(format!("tên crate không hợp lệ: '{val}'"));
                        }
                        name = Some(val);
                    }
                    "version" => {
                        version = Some(SemVer::parse(&val)?);
                    }
                    "edition" => {
                        if !matches!(val.as_str(), "2015" | "2018" | "2021" | "2024") {
                            return Err(format!(
                                "edition '{val}' không tồn tại (chỉ chấp nhận 2015, 2018, 2021, 2024)"
                            ));
                        }
                        edition = Some(val);
                    }
                    other => {
                        return Err(format!(
                            "dòng {line_no}: trường [package] không hỗ trợ '{other}'"
                        ));
                    }
                },
                ManifestSection::Dependencies => {
                    if !is_valid_crate_ident(key) {
                        return Err(format!("tên dependency không hợp lệ: '{key}'"));
                    }
                    if dependencies.iter().any(|(d, _)| d == key) {
                        return Err(format!("trùng khai báo dependency '{key}'"));
                    }
                    let req = SemVer::parse(&val)?;
                    dependencies.push((key.to_string(), req));
                }
            }
        }

        Ok(Self {
            name: name.ok_or_else(|| "thiếu trường bắt buộc package.name".to_string())?,
            version: version.ok_or_else(|| "thiếu trường bắt buộc package.version".to_string())?,
            edition: edition.unwrap_or_else(|| "2024".to_string()),
            dependencies,
        })
    }

    /// Đối chiếu các dependency trong `Cargo.toml` với phiên bản ghim trong `Cargo.lock`.
    pub fn verify_lock_compatibility(
        &self,
        locked: &[(&str, SemVer)],
    ) -> Result<Vec<(String, SemVer, bool)>, String> {
        let mut results = Vec::with_capacity(self.dependencies.len());
        for (dep, req) in &self.dependencies {
            let found = locked
                .iter()
                .find(|(name, _)| name == dep)
                .ok_or_else(|| format!("Cargo.lock thiếu crate '{dep}'"))?;
            results.push((dep.clone(), found.1, found.1.matches_caret(req)));
        }
        Ok(results)
    }
}

/// Định dạng một số nguyên trên 4 hệ cơ số (thập phân, nhị phân 8+ bit, hex, bát phân).
pub fn format_number_bases(n: u64) -> String {
    format!("dec={n} | bin={n:08b} | hex=0x{n:X} | oct=0o{n:o}")
}

/// Dựng bảng căn lề cột cố định bằng ngôn ngữ định dạng của macro `format!`.
pub fn render_aligned_table(rows: &[(&str, &str, &str)]) -> String {
    let mut out = String::new();
    let rule = "------------------------------------------------------------\n";
    out.push_str(rule);
    out.push_str(&format!(
        "| {:<14} | {:<22} | {:>14} |\n",
        "HẠNG MỤC", "MỤC TIÊU", "TRẠNG THÁI"
    ));
    out.push_str(rule);
    for (col1, col2, col3) in rows {
        out.push_str(&format!("| {:<14} | {:<22} | {:>14} |\n", col1, col2, col3));
    }
    out.push_str(rule);
    out
}

fn main() {
    println!("============================================================");
    println!("CHƯƠNG 02 — BỘ CÔNG CỤ CARGO, SEMVER & CẤU HÌNH BIÊN DỊCH");
    println!("============================================================\n");

    let sample_toml = r#"
[package]
name = "telemetry_cli"
version = "0.2.0"
edition = "2024"

[dependencies]
serde = "1.0.219"
miniflag = "0.2.3"
nano_hash = "0.0.4"
"#;

    let manifest = MiniManifest::parse(sample_toml).expect("Cargo.toml mẫu phải hợp lệ");
    println!(
        "1) Kê khai gói: {} v{} (Rust {} edition)",
        manifest.name, manifest.version, manifest.edition
    );

    let lockfile = [
        ("serde", SemVer::new(1, 0, 225)),
        ("miniflag", SemVer::new(0, 3, 0)), // 0.3.0 phá tương thích với ^0.2.3!
        ("nano_hash", SemVer::new(0, 0, 4)),
    ];
    println!("\n2) Đối chiếu SemVer (^) giữa Cargo.toml và Cargo.lock:");
    for (dep, locked_ver, ok) in manifest
        .verify_lock_compatibility(&lockfile)
        .expect("Cargo.lock đủ phụ thuộc")
    {
        println!(
            "   - {dep:<10} : lock={locked_ver} -> {}",
            if ok {
                "KHỚP CARET"
            } else {
                "LỆCH TƯƠNG THÍCH"
            }
        );
    }

    println!("\n3) So sánh cấu hình Cargo Profile (Debug vs Release):");
    for profile in [
        BuildProfile::Debug,
        BuildProfile::Release,
        BuildProfile::ReleaseSmall,
    ] {
        let s = profile.spec();
        println!(
            "   - {:<14} | opt={} | overflow_checks={} | debug_assert={} | dir={}",
            s.name, s.opt_level, s.overflow_checks, s.debug_assertions, s.target_dir
        );
    }

    println!("\n4) Bảng định dạng căn lề & hệ cơ số:");
    print!(
        "{}",
        render_aligned_table(&[
            ("Chương 01", "CPU, RAM & Bits", "Hoàn thành"),
            ("Chương 02", "Cargo & SemVer", "Đang học"),
            ("Chương 03", "Biến & Bất biến", "Sắp tới"),
        ])
    );
    println!("   Mẫu 255 -> {}", format_number_bases(255));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_semver_parse_valid_and_caret_prefix() {
        assert_eq!(SemVer::parse("1.2.3"), Ok(SemVer::new(1, 2, 3)));
        assert_eq!(SemVer::parse("^0.4.12"), Ok(SemVer::new(0, 4, 12)));
    }

    #[test]
    fn test_02_semver_parse_rejects_malformed_inputs() {
        assert!(SemVer::parse("").is_err());
        assert!(SemVer::parse("1.2").is_err());
        assert!(SemVer::parse("1.2.3.4").is_err());
        assert!(SemVer::parse("1.2.alpha").is_err());
        assert!(SemVer::parse("-1.0.0").is_err());
    }

    #[test]
    fn test_03_caret_major_nonzero_allows_minor_and_patch() {
        let req = SemVer::new(1, 2, 3);
        assert!(SemVer::new(1, 2, 3).matches_caret(&req));
        assert!(SemVer::new(1, 2, 99).matches_caret(&req));
        assert!(SemVer::new(1, 9, 0).matches_caret(&req));
    }

    #[test]
    fn test_04_caret_major_nonzero_rejects_lower_or_next_major() {
        let req = SemVer::new(1, 2, 3);
        assert!(!SemVer::new(1, 2, 2).matches_caret(&req));
        assert!(!SemVer::new(0, 9, 9).matches_caret(&req));
        assert!(!SemVer::new(2, 0, 0).matches_caret(&req));
    }

    #[test]
    fn test_05_caret_zero_major_fixes_minor() {
        let req = SemVer::new(0, 2, 3);
        assert!(SemVer::new(0, 2, 3).matches_caret(&req));
        assert!(SemVer::new(0, 2, 8).matches_caret(&req));
        assert!(!SemVer::new(0, 3, 0).matches_caret(&req));
        assert!(!SemVer::new(0, 2, 2).matches_caret(&req));
    }

    #[test]
    fn test_06_caret_zero_zero_requires_exact_patch() {
        let req = SemVer::new(0, 0, 4);
        assert!(SemVer::new(0, 0, 4).matches_caret(&req));
        assert!(!SemVer::new(0, 0, 5).matches_caret(&req));
        assert!(!SemVer::new(0, 1, 0).matches_caret(&req));
    }

    #[test]
    fn test_07_build_profile_specs_differ_as_documented() {
        let dbg = BuildProfile::Debug.spec();
        assert_eq!(dbg.opt_level, "0");
        assert!(dbg.overflow_checks);
        assert!(dbg.debug_assertions);
        assert_eq!(dbg.target_dir, "target/debug/");

        let rel = BuildProfile::Release.spec();
        assert_eq!(rel.opt_level, "3");
        assert!(!rel.overflow_checks);
        assert!(!rel.debug_assertions);
        assert_eq!(rel.target_dir, "target/release/");
    }

    #[test]
    fn test_08_release_small_profile_uses_size_opt() {
        let spec = BuildProfile::ReleaseSmall.spec();
        assert_eq!(spec.opt_level, "z");
        assert!(!spec.overflow_checks);
    }

    #[test]
    fn test_09_manifest_parse_full_package_and_deps() {
        let raw = r#"
# Comment trước bảng
[package]
name = "hello_cargo"
version = "0.1.0"
edition = "2024"

[dependencies]
core_util = "1.4.0" # comment cuối dòng
"#;
        let m = MiniManifest::parse(raw).expect("manifest hợp lệ");
        assert_eq!(m.name, "hello_cargo");
        assert_eq!(m.version, SemVer::new(0, 1, 0));
        assert_eq!(m.edition, "2024");
        assert_eq!(
            m.dependencies,
            vec![("core_util".into(), SemVer::new(1, 4, 0))]
        );
    }

    #[test]
    fn test_10_manifest_defaults_edition_when_omitted_or_accepts_legacy() {
        let minimal = "[package]\nname = \"app\"\nversion = \"1.0.0\"\n";
        let m = MiniManifest::parse(minimal).expect("thiếu edition dùng mặc định");
        assert_eq!(m.edition, "2024");

        let e2021 = "[package]\nname = \"app\"\nversion = \"1.0.0\"\nedition = \"2021\"\n";
        assert_eq!(MiniManifest::parse(e2021).unwrap().edition, "2021");
    }

    #[test]
    fn test_11_manifest_rejects_invalid_edition() {
        let bad = "[package]\nname = \"app\"\nversion = \"1.0.0\"\nedition = \"2025\"\n";
        let err = MiniManifest::parse(bad).unwrap_err();
        assert!(err.contains("2025"));
    }

    #[test]
    fn test_12_manifest_rejects_missing_package_fields() {
        assert!(MiniManifest::parse("[package]\nname = \"x\"\n").is_err());
        assert!(MiniManifest::parse("[package]\nversion = \"1.0.0\"\n").is_err());
    }

    #[test]
    fn test_13_manifest_rejects_unquoted_or_key_outside_section() {
        assert!(MiniManifest::parse("name = \"oops\"\n").is_err());
        assert!(MiniManifest::parse("[package]\nname = bare\nversion = \"1.0.0\"\n").is_err());
    }

    #[test]
    fn test_14_manifest_rejects_invalid_crate_ident_and_duplicate_dep() {
        let bad_name = "[package]\nname = \"bad crate\"\nversion = \"1.0.0\"\n";
        assert!(MiniManifest::parse(bad_name).is_err());

        let dup_dep = "[package]\nname = \"ok\"\nversion = \"1.0.0\"\n[dependencies]\nlog = \"0.4.0\"\nlog = \"0.4.1\"\n";
        assert!(MiniManifest::parse(dup_dep).is_err());
    }

    #[test]
    fn test_15_lock_compatibility_detects_compatible_and_breaking_versions() {
        let m = MiniManifest::parse(
            "[package]\nname = \"ok\"\nversion = \"1.0.0\"\n[dependencies]\na = \"1.0.0\"\nb = \"0.2.1\"\n",
        )
        .unwrap();
        let locked = [("a", SemVer::new(1, 5, 0)), ("b", SemVer::new(0, 3, 0))];
        let report = m.verify_lock_compatibility(&locked).unwrap();
        assert_eq!(report[0], ("a".into(), SemVer::new(1, 5, 0), true));
        assert_eq!(report[1], ("b".into(), SemVer::new(0, 3, 0), false));
    }

    #[test]
    fn test_16_lock_compatibility_fails_when_dependency_missing() {
        let m = MiniManifest::parse(
            "[package]\nname = \"ok\"\nversion = \"1.0.0\"\n[dependencies]\nmissing = \"1.0.0\"\n",
        )
        .unwrap();
        assert!(m.verify_lock_compatibility(&[]).is_err());
    }

    #[test]
    fn test_17_format_number_bases_renders_all_four_radices() {
        let out = format_number_bases(255);
        assert!(out.contains("dec=255"));
        assert!(out.contains("bin=11111111"));
        assert!(out.contains("hex=0xFF"));
        assert!(out.contains("oct=0o377"));
    }

    #[test]
    fn test_18_format_number_bases_pads_zero_to_eight_bits() {
        let out = format_number_bases(5);
        assert!(out.contains("bin=00000101"));
        assert!(out.contains("hex=0x5"));
    }

    #[test]
    fn test_19_render_aligned_table_keeps_header_and_rows() {
        let tbl = render_aligned_table(&[("Ch 02", "Cargo & SemVer", "OK")]);
        assert!(tbl.contains("HẠNG MỤC"));
        assert!(tbl.contains("Ch 02"));
        assert!(tbl.contains("Cargo & SemVer"));
        assert!(tbl.contains("OK"));
    }

    #[test]
    fn test_20_semver_display_formatting() {
        let v = SemVer::new(2024, 1, 9);
        assert_eq!(format!("{v}"), "2024.1.9");
    }

    #[test]
    fn test_21_semver_ord_prefers_major_then_minor_then_patch() {
        assert!(SemVer::new(1, 9, 9) < SemVer::new(2, 0, 0));
        assert!(SemVer::new(1, 2, 9) < SemVer::new(1, 3, 0));
        assert!(SemVer::new(0, 0, 1) < SemVer::new(0, 0, 2));
    }

    #[test]
    fn test_22_manifest_rejects_unknown_section_and_missing_equals() {
        assert!(MiniManifest::parse("[features]\ndefault = []\n").is_err());
        assert!(MiniManifest::parse("[package]\nname_without_eq\n").is_err());
    }
}
