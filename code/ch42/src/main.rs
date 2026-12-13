#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::error::Error;
use std::fmt;
use std::hint::black_box;

/// Giới hạn độ dài tối đa cho chuỗi lệnh đầu vào nhằm ngăn tấn công tràn bộ đệm và DoS CPU.
pub const MAX_COMMAND_LEN: usize = 64;

/// Khóa lỗi thống nhất cho toàn bộ động cơ mô hình hóa mối đe dọa, gia cố và kiểm soát truy cập.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityError {
    InvalidInput {
        reason: &'static str,
    },
    InvalidRiskScore {
        field: &'static str,
        value: u8,
    },
    DuplicateThreatId {
        id: String,
    },
    UnknownThreatId {
        id: String,
    },
    AccountLocked {
        retry_after_secs: u64,
    },
    RateLimiterCapacityReached {
        max_entries: usize,
    },
    AuthenticationFailed,
    InsufficientPrivilege {
        current: UserRole,
        required: UserRole,
    },
    StackSmashingDetected {
        expected: u64,
        observed: u64,
    },
    AuditChainTampered {
        record_index: usize,
    },
    #[cfg(unix)]
    EntropySourceUnavailable {
        detail: String,
    },
}

impl fmt::Display for SecurityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput { reason } => write!(f, "đầu vào không hợp lệ: {reason}"),
            Self::InvalidRiskScore { field, value } => {
                write!(
                    f,
                    "điểm rủi ro '{field}' = {value} nằm ngoài dải hợp lệ 1..=5"
                )
            }
            Self::DuplicateThreatId { id } => write!(f, "mã mối đe dọa '{id}' đã tồn tại"),
            Self::UnknownThreatId { id } => write!(f, "không tìm thấy mã mối đe dọa '{id}'"),
            Self::AccountLocked { retry_after_secs } => {
                write!(
                    f,
                    "tài khoản/IP đang bị khóa tạm thời, thử lại sau {retry_after_secs} giây"
                )
            }
            Self::RateLimiterCapacityReached { max_entries } => {
                write!(
                    f,
                    "bộ giới hạn tần suất đã đạt trần {max_entries} IP đang theo dõi"
                )
            }
            Self::AuthenticationFailed => write!(f, "xác thực thất bại: token không hợp lệ"),
            Self::InsufficientPrivilege { current, required } => write!(
                f,
                "từ chối truy cập: vai trò {current:?} không đáp ứng mức tối thiểu {required:?}"
            ),
            Self::StackSmashingDetected { expected, observed } => write!(
                f,
                "phát hiện tràn ngăn xếp (__stack_chk_fail): canary kỳ vọng 0x{expected:016x}, thực tế 0x{observed:016x}"
            ),
            Self::AuditChainTampered { record_index } => {
                write!(
                    f,
                    "chuỗi nhật ký kiểm toán bị sai lệch toàn vẹn tại bản ghi #{record_index}"
                )
            }
            #[cfg(unix)]
            Self::EntropySourceUnavailable { detail } => {
                write!(f, "không thể đọc nguồn entropy hệ điều hành: {detail}")
            }
        }
    }
}

impl Error for SecurityError {}

// ============================================================================
// TẦNG 1: NGUYÊN THỦY HẰNG THỜI GIAN, BÍ MẬT & BĂM TOÀN VẸN SHA-256 / HMAC
// ============================================================================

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

/// Tính hàm băm SHA-256 chuẩn FIPS 180-4 bằng Rust thuần `std` phục vụ kiểm toán toàn vẹn.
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

        let vals = [a, b, c, d, e, f, g, h];
        for (s, v) in state.iter_mut().zip(vals) {
            *s = s.wrapping_add(v);
        }
    }

    let mut out = [0u8; 32];
    let (out_words, _) = out.as_chunks_mut::<4>();
    for (chunk, word) in out_words.iter_mut().zip(state) {
        *chunk = word.to_be_bytes();
    }
    out
}

/// Tính mã xác thực thông điệp HMAC-SHA256 theo RFC 2104 chống giả mạo và sai lệch dữ liệu.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut inner = Vec::with_capacity(64 + message.len());
    for b in k_block {
        inner.push(b ^ 0x36);
    }
    inner.extend_from_slice(message);
    let inner_hash = sha256(&inner);

    let mut outer = Vec::with_capacity(64 + 32);
    for b in k_block {
        outer.push(b ^ 0x5c);
    }
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

/// Chuyển mảng byte sang chuỗi thập lục phân chữ thường phục vụ xuất báo cáo kiểm toán.
pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// So sánh hai lát cắt byte theo nguyên lý thời gian bất biến (Constant-Time Comparison).
///
/// Không kết thúc sớm khi gặp byte sai nên không để lộ vị trí byte sai qua độ trễ.
/// Nếu hai lát cắt khác độ dài, hàm trả `false` ngay (độ dài token thường là tham số công khai,
/// nhưng để ẩn cả độ dài, hãy xác thực qua thẻ MAC độ dài cố định với `constant_time_eq_fixed`).
///
/// GIỚI HẠN QUAN TRỌNG: Đây là mã minh họa giáo dục thuần `std`. Rust và LLVM không bảo đảm
/// giữ nguyên tính hằng thời gian trong mã máy sinh ra (`black_box` chỉ là gợi ý tối ưu).
/// Hệ thống sản xuất phải dùng crate đã kiểm định như `subtle` (`ConstantTimeEq`) hoặc `ring`.
pub fn constant_time_compare(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }

    let mut difference_accumulator: u8 = 0;
    for (byte_a, byte_b) in a.iter().zip(b.iter()) {
        difference_accumulator |= byte_a ^ byte_b;
    }
    black_box(difference_accumulator) == 0
}

/// So sánh hai mảng byte độ dài cố định `N` không có bất kỳ nhánh rẽ thoát sớm nào.
pub fn constant_time_eq_fixed<const N: usize>(a: &[u8; N], b: &[u8; N]) -> bool {
    let mut acc: u8 = 0;
    for i in 0..N {
        acc |= a[i] ^ b[i];
    }
    black_box(acc) == 0
}

/// Kiểu bọc dữ liệu bí mật: tự che giấu khi in log `Debug` và xóa trắng bộ nhớ khi `Drop`.
///
/// Lưu ý: Xóa bằng `fill(0)` + `black_box` là minh họa thuần Safe Rust nhằm hạn chế tối ưu
/// Dead-Store Elimination (DSE); trong mã sản xuất nên dùng crate `zeroize` chuyên dụng.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretBytes {
    bytes: Vec<u8>,
}

impl SecretBytes {
    pub fn new(raw: &[u8]) -> Self {
        Self {
            bytes: raw.to_vec(),
        }
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SecretBytes([REDACTED; {} bytes])", self.bytes.len())
    }
}

impl Drop for SecretBytes {
    fn drop(&mut self) {
        self.bytes.fill(0);
        black_box(self.bytes.as_slice());
    }
}

/// Đếm số lượng giá trị byte phân biệt trong một mẫu token (thước đo đa dạng entropy tối thiểu).
pub fn entropy_byte_diversity(sample: &[u8]) -> usize {
    let mut seen = [false; 256];
    let mut count = 0usize;
    for &b in sample {
        if !seen[b as usize] {
            seen[b as usize] = true;
            count += 1;
        }
    }
    count
}

/// Đọc `N` byte ngẫu nhiên an toàn mật mã từ `/dev/urandom` trên hệ điều hành Unix.
#[cfg(unix)]
pub fn read_os_entropy<const N: usize>() -> Result<[u8; N], SecurityError> {
    use std::fs::File;
    use std::io::Read;

    let mut buf = [0u8; N];
    let mut file =
        File::open("/dev/urandom").map_err(|e| SecurityError::EntropySourceUnavailable {
            detail: e.to_string(),
        })?;
    file.read_exact(&mut buf)
        .map_err(|e| SecurityError::EntropySourceUnavailable {
            detail: e.to_string(),
        })?;
    Ok(buf)
}

// ============================================================================
// TẦNG 2: MÔ HÌNH HÓA MỐI ĐE DỌA STRIDE & CHU TRÌNH TẤN CÔNG OSCP
// ============================================================================

/// Bốn giai đoạn tác chiến kinh điển trong phương pháp luận thâm nhập OSCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscpPhase {
    Reconnaissance,
    ScanningAndEnumeration,
    InitialFoothold,
    PrivilegeEscalation,
}

/// Sáu lớp mối đe dọa trong mô hình STRIDE của Microsoft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrideCategory {
    Spoofing,
    Tampering,
    Repudiation,
    InformationDisclosure,
    DenialOfService,
    ElevationOfPrivilege,
}

impl StrideCategory {
    pub const ALL: [Self; 6] = [
        Self::Spoofing,
        Self::Tampering,
        Self::Repudiation,
        Self::InformationDisclosure,
        Self::DenialOfService,
        Self::ElevationOfPrivilege,
    ];
}

/// Mức độ nghiêm trọng suy ra từ điểm rủi ro `likelihood * impact` (1..=25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

/// Newtype kiểm chứng hợp lệ điểm xác suất/tác động trong khoảng `1..=5` (*Parse, don't validate*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RiskRating(u8);

impl RiskRating {
    pub fn new(field: &'static str, value: u8) -> Result<Self, SecurityError> {
        if (1..=5).contains(&value) {
            Ok(Self(value))
        } else {
            Err(SecurityError::InvalidRiskScore { field, value })
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// Một mục mối đe dọa cụ thể gắn với giai đoạn OSCP và lớp STRIDE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreatEntry {
    pub id: String,
    pub title: String,
    pub oscp_phase: OscpPhase,
    pub stride: StrideCategory,
    pub likelihood: RiskRating,
    pub impact: RiskRating,
    pub mitigation_control: String,
    pub mitigated: bool,
}

impl ThreatEntry {
    pub fn new(
        id: &str,
        title: &str,
        oscp_phase: OscpPhase,
        stride: StrideCategory,
        likelihood: u8,
        impact: u8,
        mitigation_control: &str,
    ) -> Result<Self, SecurityError> {
        if id.trim().is_empty() || title.trim().is_empty() {
            return Err(SecurityError::InvalidInput {
                reason: "mã và tiêu đề mối đe dọa không được để trống",
            });
        }
        Ok(Self {
            id: id.trim().to_string(),
            title: title.trim().to_string(),
            oscp_phase,
            stride,
            likelihood: RiskRating::new("likelihood", likelihood)?,
            impact: RiskRating::new("impact", impact)?,
            mitigation_control: mitigation_control.trim().to_string(),
            mitigated: false,
        })
    }

    /// Điểm rủi ro định lượng trong khoảng `1..=25`.
    pub fn risk_score(&self) -> u8 {
        self.likelihood.get() * self.impact.get()
    }

    /// Phân loại mức độ nghiêm trọng từ điểm rủi ro.
    pub fn severity(&self) -> Severity {
        match self.risk_score() {
            1..=4 => Severity::Low,
            5..=9 => Severity::Medium,
            10..=15 => Severity::High,
            _ => Severity::Critical,
        }
    }
}

/// Báo cáo tổng hợp độ phủ và rủi ro tồn dư của mô hình mối đe dọa STRIDE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrideCoverageSummary {
    pub total_threats: usize,
    pub mitigated_threats: usize,
    pub unmitigated_high_or_critical: usize,
    pub residual_risk_score: u32,
    pub unaddressed_categories: Vec<StrideCategory>,
}

/// Sổ đăng ký quản lý và đo lường mối đe dọa theo chuẩn STRIDE + OSCP.
#[derive(Debug, Default)]
pub struct ThreatModel {
    entries: Vec<ThreatEntry>,
}

impl ThreatModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, entry: ThreatEntry) -> Result<(), SecurityError> {
        if self.entries.iter().any(|e| e.id == entry.id) {
            return Err(SecurityError::DuplicateThreatId { id: entry.id });
        }
        self.entries.push(entry);
        Ok(())
    }

    pub fn mark_mitigated(&mut self, id: &str) -> Result<(), SecurityError> {
        let found = self
            .entries
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or_else(|| SecurityError::UnknownThreatId { id: id.to_string() })?;
        found.mitigated = true;
        Ok(())
    }

    pub fn entries(&self) -> &[ThreatEntry] {
        &self.entries
    }

    pub fn assess_coverage(&self) -> StrideCoverageSummary {
        let mut counts_by_cat: BTreeMap<StrideCategory, usize> = BTreeMap::new();
        let mut mitigated_threats = 0usize;
        let mut unmitigated_high_or_critical = 0usize;
        let mut residual_risk_score = 0u32;

        for e in &self.entries {
            *counts_by_cat.entry(e.stride).or_insert(0) += 1;
            if e.mitigated {
                mitigated_threats += 1;
            } else {
                residual_risk_score += u32::from(e.risk_score());
                if matches!(e.severity(), Severity::High | Severity::Critical) {
                    unmitigated_high_or_critical += 1;
                }
            }
        }

        let unaddressed_categories = StrideCategory::ALL
            .iter()
            .copied()
            .filter(|cat| !counts_by_cat.contains_key(cat))
            .collect();

        StrideCoverageSummary {
            total_threats: self.entries.len(),
            mitigated_threats,
            unmitigated_high_or_critical,
            residual_risk_score,
            unaddressed_categories,
        }
    }
}

// ============================================================================
// TẦNG 3: KIỂM TOÁN GIA CỐ OS/NHỊ PHÂN (W^X, ASLR, CARGO, STACK CANARY)
// ============================================================================

/// Quyền truy cập trang bộ nhớ phần cứng (`R / W / X`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PagePermissions {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

impl PagePermissions {
    pub const fn new(read: bool, write: bool, execute: bool) -> Self {
        Self {
            read,
            write,
            execute,
        }
    }

    /// Trả về `true` nếu trang vi phạm chính sách `W^X` (vừa có quyền Ghi, vừa có quyền Thực thi).
    pub const fn violates_wx(self) -> bool {
        self.write && self.execute
    }
}

impl fmt::Display for PagePermissions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}{}",
            if self.read { 'R' } else { '-' },
            if self.write { 'W' } else { '-' },
            if self.execute { 'X' } else { '-' }
        )
    }
}

/// Phân vùng bộ nhớ tiến trình cần kiểm toán theo chính sách DEP / NX (`W^X`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryRegion {
    pub name: String,
    pub perm: PagePermissions,
}

impl MemoryRegion {
    pub fn new(name: &str, perm: PagePermissions) -> Self {
        Self {
            name: name.to_string(),
            perm,
        }
    }
}

/// Kiểm tra toàn bộ phân vùng nhớ để phát hiện lỗ hổng DEP/NX (`W^X` hoặc Stack/Heap thực thi).
pub fn audit_wx_policy(regions: &[MemoryRegion]) -> Vec<String> {
    let mut violations = Vec::new();
    for region in regions {
        if region.perm.violates_wx() {
            violations.push(format!(
                "phân vùng '{}' có quyền {} vi phạm W^X (DEP/NX)",
                region.name, region.perm
            ));
        } else if matches!(region.name.as_str(), "stack" | "heap") && region.perm.execute {
            violations.push(format!(
                "phân vùng dữ liệu '{}' bật quyền thực thi ({})",
                region.name, region.perm
            ));
        }
    }
    violations
}

/// Hồ sơ cấu hình gia cố nhị phân Rust `[profile.release]` và cờ hệ điều hành.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseProfileSpec {
    pub opt_level: u8,
    pub lto: bool,
    pub codegen_units: u32,
    pub panic_abort: bool,
    pub overflow_checks: bool,
    pub strip_symbols: bool,
    pub forbid_unsafe: bool,
    pub pie_enabled: bool,
    pub aslr_entropy_bits: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingLevel {
    Pass,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardeningFinding {
    pub control: &'static str,
    pub level: FindingLevel,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardeningReport {
    pub score: u8,
    pub max_score: u8,
    pub findings: Vec<HardeningFinding>,
}

/// Kiểm toán hồ sơ gia cố nhị phân và chính sách bộ nhớ trang.
pub fn audit_hardening_profile(
    spec: &ReleaseProfileSpec,
    regions: &[MemoryRegion],
) -> HardeningReport {
    let mut findings = Vec::new();
    let mut score: u8 = 0;
    let max_score: u8 = 7;

    if spec.panic_abort {
        score += 1;
        findings.push(HardeningFinding {
            control: "panic = \"abort\"",
            level: FindingLevel::Pass,
            message: "Loại bỏ bảng cuộn ngược ngăn xếp, giảm kích thước và gadget ROP.".to_string(),
        });
    } else {
        findings.push(HardeningFinding {
            control: "panic = \"abort\"",
            level: FindingLevel::Warning,
            message: "Đang giữ panic unwind; nhị phân giữ lại landing pad và bảng DWARF."
                .to_string(),
        });
    }

    if spec.overflow_checks {
        score += 1;
        findings.push(HardeningFinding {
            control: "overflow-checks",
            level: FindingLevel::Pass,
            message: "Bật kiểm tra tràn số nguyên trong bản release.".to_string(),
        });
    } else {
        findings.push(HardeningFinding {
            control: "overflow-checks",
            level: FindingLevel::Critical,
            message: "Tắt overflow-checks trong release có thể gây tràn wraparound âm thầm."
                .to_string(),
        });
    }

    if spec.lto && spec.codegen_units == 1 {
        score += 1;
        findings.push(HardeningFinding {
            control: "lto + codegen-units",
            level: FindingLevel::Pass,
            message: "Tối ưu toàn cục loại bỏ mã chết và thu hẹp diện tích gadget.".to_string(),
        });
    } else {
        findings.push(HardeningFinding {
            control: "lto + codegen-units",
            level: FindingLevel::Warning,
            message: "Chưa bật đồng thời lto=true và codegen-units=1.".to_string(),
        });
    }

    if spec.forbid_unsafe {
        score += 1;
        findings.push(HardeningFinding {
            control: "#![forbid(unsafe_code)]",
            level: FindingLevel::Pass,
            message: "Cấm tuyệt đối mã unsafe trong toàn bộ crate.".to_string(),
        });
    } else {
        findings.push(HardeningFinding {
            control: "#![forbid(unsafe_code)]",
            level: FindingLevel::Warning,
            message: "Crate cho phép unsafe; cần rà soát ranh giới soundness thủ công.".to_string(),
        });
    }

    if spec.pie_enabled && spec.aslr_entropy_bits >= 28 {
        score += 1;
        findings.push(HardeningFinding {
            control: "PIE + ASLR",
            level: FindingLevel::Pass,
            message: format!(
                "PIE bật cùng ASLR {} bit entropy chống đoán địa chỉ cố định.",
                spec.aslr_entropy_bits
            ),
        });
    } else {
        findings.push(HardeningFinding {
            control: "PIE + ASLR",
            level: FindingLevel::Critical,
            message: "Thiếu PIE hoặc ASLR yếu khiến địa chỉ .text/gadget bị cố định.".to_string(),
        });
    }

    let wx_violations = audit_wx_policy(regions);
    if wx_violations.is_empty() {
        score += 1;
        findings.push(HardeningFinding {
            control: "DEP / NX (W^X)",
            level: FindingLevel::Pass,
            message: "Toàn bộ phân vùng tuân thủ nguyên tắc Write XOR Execute.".to_string(),
        });
    } else {
        findings.push(HardeningFinding {
            control: "DEP / NX (W^X)",
            level: FindingLevel::Critical,
            message: wx_violations.join("; "),
        });
    }

    if spec.strip_symbols {
        score += 1;
        findings.push(HardeningFinding {
            control: "strip = true",
            level: FindingLevel::Pass,
            message: "Đã loại bỏ bảng biểu tượng (làm chậm dịch ngược, không thay thế kiểm soát truy cập)."
                .to_string(),
        });
    } else {
        findings.push(HardeningFinding {
            control: "strip = true",
            level: FindingLevel::Warning,
            message: "Nhị phân còn giữ symbol table, lộ tên hàm cho dịch ngược.".to_string(),
        });
    }

    HardeningReport {
        score,
        max_score,
        findings,
    }
}

/// Mô phỏng khung ngăn xếp 64-bit có đặt Stack Canary (Terminator Canary chứa byte `0x00` ở byte thấp).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackCanaryFrame {
    expected_canary: u64,
    buf: [u8; 16],
    canary: u64,
    saved_rbp: u64,
    saved_rip: u64,
}

impl StackCanaryFrame {
    pub fn new(canary_seed: u64, saved_rbp: u64, saved_rip: u64) -> Self {
        // Giả lập Terminator Canary kiểu thực tế: byte thấp nhất = 0x00 để ngắt chuỗi strcpy,
        // 7 byte cao mang entropy khác 0.
        let mut canary = canary_seed & !0xFF;
        if canary == 0 {
            canary = 0xDEAD_BEEF_CAFE_BA00;
        }
        Self {
            expected_canary: canary,
            buf: [0u8; 16],
            canary,
            saved_rbp,
            saved_rip,
        }
    }

    /// Đường ghi an toàn chuẩn Rust: từ chối trước khi tràn khỏi ranh giới 16 byte.
    pub fn write_safe(&mut self, data: &[u8]) -> Result<(), SecurityError> {
        if data.len() > self.buf.len() {
            return Err(SecurityError::InvalidInput {
                reason: "dữ liệu vượt quá sức chứa bộ đệm ngăn xếp 16 byte",
            });
        }
        self.buf[..data.len()].copy_from_slice(data);
        Ok(())
    }

    /// Mô phỏng lỗi `strcpy`/`gets` trong C ghi đè tuyến tính từ `buf[16]` lên `canary`,
    /// `saved_rbp` và `saved_rip` trên ngăn xếp đi lên địa chỉ cao.
    pub fn simulate_c_strcpy_overflow(&mut self, payload: &[u8]) {
        let len_buf = payload.len().min(16);
        self.buf[..len_buf].copy_from_slice(&payload[..len_buf]);

        if payload.len() > 16 {
            let mut canary_bytes = self.canary.to_le_bytes();
            let extra = &payload[16..];
            let c_len = extra.len().min(8);
            canary_bytes[..c_len].copy_from_slice(&extra[..c_len]);
            self.canary = u64::from_le_bytes(canary_bytes);
        }
        if payload.len() > 24 {
            let mut rbp_bytes = self.saved_rbp.to_le_bytes();
            let extra = &payload[24..];
            let b_len = extra.len().min(8);
            rbp_bytes[..b_len].copy_from_slice(&extra[..b_len]);
            self.saved_rbp = u64::from_le_bytes(rbp_bytes);
        }
        if payload.len() > 32 {
            let mut rip_bytes = self.saved_rip.to_le_bytes();
            let extra = &payload[32..];
            let r_len = extra.len().min(8);
            rip_bytes[..r_len].copy_from_slice(&extra[..r_len]);
            self.saved_rip = u64::from_le_bytes(rip_bytes);
        }
    }

    /// Mã epilogue do trình biên dịch chèn ngay trước lệnh `ret`: phát hiện nếu canary bị sửa.
    pub fn epilogue_return_address(&self) -> Result<u64, SecurityError> {
        if self.canary != self.expected_canary {
            return Err(SecurityError::StackSmashingDetected {
                expected: self.expected_canary,
                observed: self.canary,
            });
        }
        Ok(self.saved_rip)
    }
}

// ============================================================================
// TẦNG 4: PHÂN QUYỀN TỐI THIỂU, CHỐNG BRUTE-FORCE & NHẬT KÝ KIỂM TOÁN BẤT BIẾN
// ============================================================================

/// Các mức phân quyền người dùng theo nguyên tắc quyền tối thiểu (Least Privilege).
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub enum UserRole {
    Guest = 0,
    Member = 1,
    Auditor = 2,
    Administrator = 3,
}

/// Các tác vụ hệ thống có ngưỡng đặc quyền bắt buộc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceAction {
    ReadMetrics,
    RunDiagnostics,
    ReadAuditLog,
    RotateKeys,
    ModifyFirewall,
}

impl ResourceAction {
    pub const fn required_role(self) -> UserRole {
        match self {
            Self::ReadMetrics => UserRole::Guest,
            Self::RunDiagnostics => UserRole::Member,
            Self::ReadAuditLog => UserRole::Auditor,
            Self::RotateKeys | Self::ModifyFirewall => UserRole::Administrator,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadMetrics => "read_metrics",
            Self::RunDiagnostics => "run_diagnostics",
            Self::ReadAuditLog => "read_audit_log",
            Self::RotateKeys => "rotate_keys",
            Self::ModifyFirewall => "modify_firewall",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct IpThrottleState {
    failures: u32,
    window_start_secs: u64,
    locked_until_secs: Option<u64>,
}

/// Bộ giới hạn tần suất xác thực chống Brute-Force có giới hạn dung lượng bảng theo dõi (chống DoS RAM).
#[derive(Debug)]
pub struct LoginRateLimiter {
    max_failures: u32,
    window_secs: u64,
    lockout_secs: u64,
    max_tracked_ips: usize,
    tracked: HashMap<String, IpThrottleState>,
    insertion_order: VecDeque<String>,
}

impl LoginRateLimiter {
    pub fn new(
        max_failures: u32,
        window_secs: u64,
        lockout_secs: u64,
        max_tracked_ips: usize,
    ) -> Result<Self, SecurityError> {
        if max_failures == 0 || window_secs == 0 || lockout_secs == 0 || max_tracked_ips == 0 {
            return Err(SecurityError::InvalidInput {
                reason: "tham số bộ giới hạn tần suất phải lớn hơn 0",
            });
        }
        Ok(Self {
            max_failures,
            window_secs,
            lockout_secs,
            max_tracked_ips,
            tracked: HashMap::with_capacity(max_tracked_ips.min(256)),
            insertion_order: VecDeque::with_capacity(max_tracked_ips.min(256)),
        })
    }

    /// Trả về `Some(số_giây_còn_lại)` nếu IP hiện đang bị khóa tại thời điểm `now_secs`.
    pub fn lock_remaining_secs(&self, ip: &str, now_secs: u64) -> Option<u64> {
        match self.tracked.get(ip).and_then(|s| s.locked_until_secs) {
            Some(until) if now_secs < until => Some(until - now_secs),
            _ => None,
        }
    }

    fn reclaim_expired_or_unlocked(&mut self, now_secs: u64) -> bool {
        let len = self.insertion_order.len();
        for _ in 0..len {
            let Some(candidate) = self.insertion_order.pop_front() else {
                break;
            };
            let Some(&state) = self.tracked.get(&candidate) else {
                continue;
            };
            let is_locked = matches!(state.locked_until_secs, Some(until) if now_secs < until);
            if !is_locked {
                // Không bao giờ thu hồi IP đang bị khóa; chỉ thu hồi IP đã hết hạn/chưa khóa
                // để kẻ tấn công không thể dùng IP giả mạo đẩy IP của chính mình ra khỏi bảng khóa.
                self.tracked.remove(&candidate);
                return true;
            }
            self.insertion_order.push_back(candidate);
        }
        false
    }

    fn ensure_slot(&mut self, ip: &str, now_secs: u64) -> Result<(), SecurityError> {
        if self.tracked.contains_key(ip) {
            return Ok(());
        }
        if self.tracked.len() >= self.max_tracked_ips && !self.reclaim_expired_or_unlocked(now_secs)
        {
            return Err(SecurityError::RateLimiterCapacityReached {
                max_entries: self.max_tracked_ips,
            });
        }
        self.insertion_order.push_back(ip.to_string());
        Ok(())
    }

    /// Ghi nhận một lần xác thực sai tại thời điểm đơn điệu `now_secs`.
    /// Trả về `Ok(true)` nếu IP chuyển sang/đang ở trạng thái khóa.
    pub fn record_failure(&mut self, ip: &str, now_secs: u64) -> Result<bool, SecurityError> {
        if ip.trim().is_empty() {
            return Err(SecurityError::InvalidInput {
                reason: "địa chỉ IP theo dõi không được rỗng",
            });
        }
        self.ensure_slot(ip, now_secs)?;

        let entry = self
            .tracked
            .entry(ip.to_string())
            .or_insert(IpThrottleState {
                failures: 0,
                window_start_secs: now_secs,
                locked_until_secs: None,
            });

        if let Some(until) = entry.locked_until_secs {
            if now_secs < until {
                return Ok(true);
            }
            entry.failures = 0;
            entry.window_start_secs = now_secs;
            entry.locked_until_secs = None;
        }

        if now_secs.saturating_sub(entry.window_start_secs) > self.window_secs {
            entry.failures = 1;
            entry.window_start_secs = now_secs;
            return Ok(false);
        }

        entry.failures = entry.failures.saturating_add(1);
        if entry.failures > self.max_failures {
            entry.locked_until_secs = Some(now_secs.saturating_add(self.lockout_secs));
            return Ok(true);
        }
        Ok(false)
    }

    /// Xóa bộ đếm thất bại sau khi xác thực thành công (khi không bị khóa).
    pub fn record_success(&mut self, ip: &str) {
        self.tracked.remove(ip);
    }

    pub fn tracked_count(&self) -> usize {
        self.tracked.len()
    }
}

/// Một bản ghi kiểm toán liên kết chuỗi băm SHA-256 chống chối bỏ và chống sửa đổi hậu kiểm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub seq: u64,
    pub timestamp_secs: u64,
    pub actor: String,
    pub role: UserRole,
    pub action: String,
    pub allowed: bool,
    pub prev_hash: [u8; 32],
    pub entry_hash: [u8; 32],
}

impl AuditRecord {
    fn compute_hash(
        seq: u64,
        timestamp_secs: u64,
        actor: &str,
        role: UserRole,
        action: &str,
        allowed: bool,
        prev_hash: &[u8; 32],
    ) -> [u8; 32] {
        let mut msg = Vec::with_capacity(64 + actor.len() + action.len());
        msg.extend_from_slice(prev_hash);
        msg.extend_from_slice(&seq.to_le_bytes());
        msg.extend_from_slice(&timestamp_secs.to_le_bytes());
        msg.push(role as u8);
        msg.push(u8::from(allowed));
        msg.extend_from_slice(&(actor.len() as u32).to_le_bytes());
        msg.extend_from_slice(actor.as_bytes());
        msg.extend_from_slice(&(action.len() as u32).to_le_bytes());
        msg.extend_from_slice(action.as_bytes());
        sha256(&msg)
    }
}

/// Sổ nhật ký kiểm toán nối chuỗi băm (Tamper-Evident Audit Log) ngăn STRIDE Repudiation & Tampering.
#[derive(Debug, Default)]
pub struct AuditLog {
    records: Vec<AuditRecord>,
}

impl AuditLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append(
        &mut self,
        timestamp_secs: u64,
        actor: &str,
        role: UserRole,
        action: &str,
        allowed: bool,
    ) {
        let seq = self.records.len() as u64;
        let prev_hash = self
            .records
            .last()
            .map_or([0u8; 32], |last| last.entry_hash);
        let entry_hash = AuditRecord::compute_hash(
            seq,
            timestamp_secs,
            actor,
            role,
            action,
            allowed,
            &prev_hash,
        );
        self.records.push(AuditRecord {
            seq,
            timestamp_secs,
            actor: actor.to_string(),
            role,
            action: action.to_string(),
            allowed,
            prev_hash,
            entry_hash,
        });
    }

    pub fn verify_chain(&self) -> Result<(), SecurityError> {
        let mut expected_prev = [0u8; 32];
        for (idx, rec) in self.records.iter().enumerate() {
            if rec.seq != idx as u64 || !constant_time_eq_fixed(&rec.prev_hash, &expected_prev) {
                return Err(SecurityError::AuditChainTampered { record_index: idx });
            }
            let recomputed = AuditRecord::compute_hash(
                rec.seq,
                rec.timestamp_secs,
                &rec.actor,
                rec.role,
                &rec.action,
                rec.allowed,
                &rec.prev_hash,
            );
            if !constant_time_eq_fixed(&rec.entry_hash, &recomputed) {
                return Err(SecurityError::AuditChainTampered { record_index: idx });
            }
            expected_prev = rec.entry_hash;
        }
        Ok(())
    }

    pub fn records(&self) -> &[AuditRecord] {
        &self.records
    }
}

// ============================================================================
// TẦNG 5: ĐỘNG CƠ CỔNG BẢO MẬT TÍCH HỢP (`SecurityGateEngine`)
// ============================================================================

/// Động cơ xác thực, làm sạch đầu vào, kiểm soát truy cập và kiểm toán theo mô hình STRIDE.
#[derive(Debug)]
pub struct SecurityGateEngine {
    secret_master_token: SecretBytes,
    rate_limiter: LoginRateLimiter,
    audit_log: AuditLog,
}

impl SecurityGateEngine {
    pub fn new(master_token: &[u8]) -> Self {
        let rate_limiter = LoginRateLimiter::new(5, 60, 300, 1024)
            .expect("tham số mặc định của bộ giới hạn luôn hợp lệ");
        Self {
            secret_master_token: SecretBytes::new(master_token),
            rate_limiter,
            audit_log: AuditLog::new(),
        }
    }

    pub fn with_rate_limiter(
        master_token: &[u8],
        max_failures: u32,
        window_secs: u64,
        lockout_secs: u64,
        max_tracked_ips: usize,
    ) -> Result<Self, SecurityError> {
        if master_token.is_empty() {
            return Err(SecurityError::InvalidInput {
                reason: "master token không được rỗng",
            });
        }
        Ok(Self {
            secret_master_token: SecretBytes::new(master_token),
            rate_limiter: LoginRateLimiter::new(
                max_failures,
                window_secs,
                lockout_secs,
                max_tracked_ips,
            )?,
            audit_log: AuditLog::new(),
        })
    }

    /// Làm sạch dữ liệu đầu vào theo nguyên tắc Whitelist ASCII hẹp (chặn Tampering & Injection).
    ///
    /// Lưu ý: Cố tình dùng `is_ascii_alphanumeric()` thay cho `is_alphanumeric()` để từ chối
    /// các ký tự đồng hình Unicode (như chữ Kirin `'а'` U+0430 giống `'a'` Latinh).
    pub fn sanitize_command_input(&self, raw_input: &str) -> Result<String, &'static str> {
        if raw_input.trim().is_empty() {
            return Err("Đầu vào trống: Từ chối xử lý!");
        }

        if raw_input.len() > MAX_COMMAND_LEN {
            return Err("Đầu vào quá dài: Nguy cơ DoS bị chặn đứng!");
        }

        let is_safe = raw_input
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ');

        if !is_safe {
            return Err("Phát hiện ký tự nguy hiểm (đã chặn SQL/Shell Injection)!");
        }

        Ok(raw_input.trim().to_string())
    }

    /// Xác thực khóa bí mật theo thời gian bất biến chống Timing Attack.
    pub fn authenticate_token(&self, provided_token: &[u8]) -> bool {
        constant_time_compare(self.secret_master_token.as_slice(), provided_token)
    }

    /// Xác thực token có bảo vệ chống Brute-Force và tự động ghi vết vào nhật ký kiểm toán.
    pub fn authenticate_with_rate_limit(
        &mut self,
        ip: &str,
        provided_token: &[u8],
        now_secs: u64,
    ) -> Result<(), SecurityError> {
        if let Some(rem) = self.rate_limiter.lock_remaining_secs(ip, now_secs) {
            self.audit_log
                .append(now_secs, ip, UserRole::Guest, "auth_locked", false);
            return Err(SecurityError::AccountLocked {
                retry_after_secs: rem,
            });
        }

        if self.authenticate_token(provided_token) {
            self.rate_limiter.record_success(ip);
            self.audit_log
                .append(now_secs, ip, UserRole::Member, "auth_token", true);
            Ok(())
        } else {
            let now_locked = self.rate_limiter.record_failure(ip, now_secs)?;
            self.audit_log
                .append(now_secs, ip, UserRole::Guest, "auth_token", false);
            if now_locked {
                let rem = self
                    .rate_limiter
                    .lock_remaining_secs(ip, now_secs)
                    .unwrap_or(self.rate_limiter.lockout_secs);
                Err(SecurityError::AccountLocked {
                    retry_after_secs: rem,
                })
            } else {
                Err(SecurityError::AuthenticationFailed)
            }
        }
    }

    /// Kiểm tra phân quyền truy cập theo nguyên tắc quyền tối thiểu (Least Privilege).
    pub fn verify_permission(
        &self,
        current_role: UserRole,
        required_role: UserRole,
    ) -> Result<(), &'static str> {
        if current_role >= required_role {
            Ok(())
        } else {
            Err("Từ chối truy cập: Không đủ đặc quyền (đã chặn Elevation of Privilege)!")
        }
    }

    /// Kiểm tra quyền thực hiện tác vụ kèm ghi nhật ký kiểm toán toàn vẹn.
    pub fn authorize_action(
        &mut self,
        actor: &str,
        role: UserRole,
        action: ResourceAction,
        now_secs: u64,
    ) -> Result<(), SecurityError> {
        let required = action.required_role();
        if role >= required {
            self.audit_log
                .append(now_secs, actor, role, action.as_str(), true);
            Ok(())
        } else {
            self.audit_log
                .append(now_secs, actor, role, action.as_str(), false);
            Err(SecurityError::InsufficientPrivilege {
                current: role,
                required,
            })
        }
    }

    /// Ký toàn vẹn thông điệp bằng HMAC-SHA256 sử dụng khóa chủ nội bộ.
    pub fn hmac_sign_command(&self, cmd: &str) -> [u8; 32] {
        hmac_sha256(self.secret_master_token.as_slice(), cmd.as_bytes())
    }

    /// Xác thực thẻ HMAC-SHA256 bằng phép so sánh độ dài cố định hằng thời gian.
    pub fn hmac_verify_command(&self, cmd: &str, tag: &[u8; 32]) -> bool {
        let expected = self.hmac_sign_command(cmd);
        constant_time_eq_fixed(&expected, tag)
    }

    pub fn audit_log(&self) -> &AuditLog {
        &self.audit_log
    }
}

/// Kiểm tra nhanh mức độ đa dạng entropy (khác nhau hoàn toàn vs mẫu yếu).
pub fn is_non_trivial_entropy(sample: &[u8], min_unique_bytes: usize) -> bool {
    let unique: BTreeSet<u8> = sample.iter().copied().collect();
    unique.len() >= min_unique_bytes
}

fn main() {
    println!("==================================================================");
    println!("   GIA CỐ HỆ THỐNG RUST & MÔ HÌNH HÓA MỐI ĐE DỌA STRIDE / OSCP    ");
    println!("==================================================================");

    // 1. Mô hình hóa mối đe dọa STRIDE theo 4 giai đoạn OSCP
    let mut model = ThreatModel::new();
    let threats = [
        ThreatEntry::new(
            "T-01",
            "Giả mạo API Token bằng tấn công kênh kề thời gian",
            OscpPhase::InitialFoothold,
            StrideCategory::Spoofing,
            4,
            5,
            "So sánh hằng thời gian + khóa IP Brute-Force",
        )
        .unwrap(),
        ThreatEntry::new(
            "T-02",
            "Tiêm lệnh qua đầu vào không lọc và ký tự đồng hình Unicode",
            OscpPhase::InitialFoothold,
            StrideCategory::Tampering,
            4,
            4,
            "Whitelist ASCII hẹp + xác thực HMAC-SHA256",
        )
        .unwrap(),
        ThreatEntry::new(
            "T-03",
            "Kẻ tấn công xóa dấu vết truy cập sau khai thác",
            OscpPhase::PrivilegeEscalation,
            StrideCategory::Repudiation,
            3,
            4,
            "Nhật ký kiểm toán nối chuỗi băm SHA-256",
        )
        .unwrap(),
    ];
    for t in threats {
        model.register(t).unwrap();
    }
    model.mark_mitigated("T-01").unwrap();
    model.mark_mitigated("T-02").unwrap();
    let coverage = model.assess_coverage();
    println!(
        "\n[1] STRIDE Threat Model: {}/{} đã giảm thiểu, rủi ro tồn dư = {}, thiếu {} nhóm.",
        coverage.mitigated_threats,
        coverage.total_threats,
        coverage.residual_risk_score,
        coverage.unaddressed_categories.len()
    );

    // 2. Kiểm toán cấu hình gia cố nhị phân & chính sách W^X + mô phỏng Stack Canary
    let profile = ReleaseProfileSpec {
        opt_level: 3,
        lto: true,
        codegen_units: 1,
        panic_abort: true,
        overflow_checks: true,
        strip_symbols: true,
        forbid_unsafe: true,
        pie_enabled: true,
        aslr_entropy_bits: 28,
    };
    let regions = vec![
        MemoryRegion::new(".text", PagePermissions::new(true, false, true)),
        MemoryRegion::new(".rodata", PagePermissions::new(true, false, false)),
        MemoryRegion::new("heap", PagePermissions::new(true, true, false)),
        MemoryRegion::new("stack", PagePermissions::new(true, true, false)),
    ];
    let hardening = audit_hardening_profile(&profile, &regions);
    println!(
        "[2] Binary & OS Hardening Score: {}/{}",
        hardening.score, hardening.max_score
    );

    let mut frame = StackCanaryFrame::new(0x9A8B_7C6D_5E4F_3A00, 0x7FFF_1000, 0x5555_1234);
    frame.simulate_c_strcpy_overflow(b"AAAAAAAAAAAAAAAA_CANARY_OVERWRITE");
    println!(
        "[3] Stack Canary Check: {:?}",
        frame.epilogue_return_address().unwrap_err()
    );

    // 3. Động cơ cổng bảo mật: Constant-time, Sanitization, HMAC, Least Privilege & Audit Chain
    let mut gate = SecurityGateEngine::new(b"OSCP_RUST_KEY_99");
    let clean = gate.sanitize_command_input("get_system_status").unwrap();
    let tag = gate.hmac_sign_command(&clean);
    assert!(gate.hmac_verify_command(&clean, &tag));

    let auth_res = gate.authenticate_with_rate_limit("10.10.14.5", b"OSCP_RUST_KEY_99", 100);
    assert!(auth_res.is_ok());

    let priv_err = gate.authorize_action(
        "intern_bob",
        UserRole::Member,
        ResourceAction::RotateKeys,
        101,
    );
    assert!(priv_err.is_err());
    assert!(gate.audit_log().verify_chain().is_ok());
    println!(
        "[4] SecurityGateEngine: HMAC hop le={}, số bản ghi kiểm toán = {}, toàn vẹn chuỗi = OK.",
        gate.hmac_verify_command(&clean, &tag),
        gate.audit_log().records().len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_standard_vectors() {
        assert_eq!(
            to_hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            to_hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hmac_sha256_matches_rfc_4231_test_case_1() {
        let key = [0x0bu8; 20];
        let data = b"Hi There";
        assert_eq!(
            to_hex(&hmac_sha256(&key, data)),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn hmac_sha256_handles_keys_longer_than_block_size() {
        let long_key = vec![0xaau8; 131];
        let tag_a = hmac_sha256(&long_key, b"payload");
        let tag_b = hmac_sha256(&long_key, b"payload");
        let tag_c = hmac_sha256(&long_key, b"tampered");
        assert!(constant_time_eq_fixed(&tag_a, &tag_b));
        assert!(!constant_time_eq_fixed(&tag_a, &tag_c));
    }

    #[test]
    fn constant_time_compare_covers_matches_mismatches_and_lengths() {
        assert!(constant_time_compare(b"abc", b"abc"));
        assert!(!constant_time_compare(b"abc", b"abd"));
        assert!(!constant_time_compare(b"abc", b"xbc"));
        assert!(!constant_time_compare(b"abc", b"abcd"));
        assert!(constant_time_compare(b"", b""));
    }

    #[test]
    fn constant_time_eq_fixed_verifies_32_byte_tags() {
        let a = sha256(b"token");
        let mut b = a;
        assert!(constant_time_eq_fixed(&a, &b));
        b[31] ^= 0x01;
        assert!(!constant_time_eq_fixed(&a, &b));
    }

    #[test]
    fn secret_bytes_redacts_debug_output_and_keeps_length() {
        let secret = SecretBytes::new(b"SUPER_SECRET_PASSWORD");
        let dbg = format!("{secret:?}");
        assert!(!dbg.contains("SUPER_SECRET_PASSWORD"));
        assert!(dbg.contains("REDACTED"));
        assert_eq!(secret.len(), 21);
        assert!(!secret.is_empty());
    }

    #[test]
    fn whitelist_is_ascii_only_and_rejects_homoglyphs_and_whitespace() {
        let gate = SecurityGateEngine::new(b"k");
        assert_eq!(
            gate.sanitize_command_input("  get_status-2 now ").unwrap(),
            "get_status-2 now"
        );
        assert!(gate.sanitize_command_input("rm -rf /").is_err());
        // Chữ 'а' Kirin (U+0430) trông giống hệt 'a' Latinh: is_alphanumeric chấp nhận nó,
        // danh sách trắng ASCII thì không.
        assert!(gate.sanitize_command_input("\u{0430}dmin").is_err());
        assert!(gate.sanitize_command_input("").is_err());
        assert!(gate.sanitize_command_input("   \t\n").is_err());
        assert!(
            gate.sanitize_command_input(&"A".repeat(MAX_COMMAND_LEN))
                .is_ok()
        );
        assert!(
            gate.sanitize_command_input(&"A".repeat(MAX_COMMAND_LEN + 1))
                .is_err()
        );
    }

    #[test]
    fn least_privilege_ordering_and_action_requirements() {
        let gate = SecurityGateEngine::new(b"k");
        assert!(
            gate.verify_permission(UserRole::Administrator, UserRole::Auditor)
                .is_ok()
        );
        assert!(
            gate.verify_permission(UserRole::Guest, UserRole::Member)
                .is_err()
        );
        assert_eq!(ResourceAction::ReadMetrics.required_role(), UserRole::Guest);
        assert_eq!(
            ResourceAction::RotateKeys.required_role(),
            UserRole::Administrator
        );
    }

    #[test]
    fn risk_rating_rejects_out_of_range_scores() {
        assert!(RiskRating::new("likelihood", 0).is_err());
        assert!(RiskRating::new("impact", 6).is_err());
        assert_eq!(RiskRating::new("impact", 5).unwrap().get(), 5);
    }

    #[test]
    fn threat_model_tracks_duplicate_ids_and_stride_coverage() {
        let mut model = ThreatModel::new();
        let t1 = ThreatEntry::new(
            "TH-1",
            "Missing constant-time check",
            OscpPhase::InitialFoothold,
            StrideCategory::Spoofing,
            4,
            5,
            "Use subtle",
        )
        .unwrap();
        assert_eq!(t1.risk_score(), 20);
        assert_eq!(t1.severity(), Severity::Critical);
        model.register(t1.clone()).unwrap();
        assert!(matches!(
            model.register(t1),
            Err(SecurityError::DuplicateThreatId { .. })
        ));

        let cov_before = model.assess_coverage();
        assert_eq!(cov_before.unmitigated_high_or_critical, 1);
        assert_eq!(cov_before.residual_risk_score, 20);
        assert_eq!(cov_before.unaddressed_categories.len(), 5);

        model.mark_mitigated("TH-1").unwrap();
        let cov_after = model.assess_coverage();
        assert_eq!(cov_after.mitigated_threats, 1);
        assert_eq!(cov_after.residual_risk_score, 0);
        assert!(matches!(
            model.mark_mitigated("UNKNOWN"),
            Err(SecurityError::UnknownThreatId { .. })
        ));
    }

    #[test]
    fn wx_policy_flags_rwx_and_executable_stack_or_heap() {
        let safe_regions = vec![
            MemoryRegion::new(".text", PagePermissions::new(true, false, true)),
            MemoryRegion::new("stack", PagePermissions::new(true, true, false)),
            MemoryRegion::new("heap", PagePermissions::new(true, true, false)),
        ];
        assert!(audit_wx_policy(&safe_regions).is_empty());

        let unsafe_regions = vec![
            MemoryRegion::new("jit_bad", PagePermissions::new(true, true, true)),
            MemoryRegion::new("stack", PagePermissions::new(true, false, true)),
        ];
        let violations = audit_wx_policy(&unsafe_regions);
        assert_eq!(violations.len(), 2);
        assert!(violations[0].contains("W^X"));
        assert!(violations[1].contains("stack"));
    }

    #[test]
    fn hardening_profile_audit_distinguishes_full_vs_weak_config() {
        let strong = ReleaseProfileSpec {
            opt_level: 3,
            lto: true,
            codegen_units: 1,
            panic_abort: true,
            overflow_checks: true,
            strip_symbols: true,
            forbid_unsafe: true,
            pie_enabled: true,
            aslr_entropy_bits: 28,
        };
        let safe_regions = vec![MemoryRegion::new(
            ".text",
            PagePermissions::new(true, false, true),
        )];
        let rep = audit_hardening_profile(&strong, &safe_regions);
        assert_eq!(rep.score, 7);
        assert_eq!(rep.max_score, 7);

        let weak = ReleaseProfileSpec {
            opt_level: 3,
            lto: false,
            codegen_units: 16,
            panic_abort: false,
            overflow_checks: false,
            strip_symbols: false,
            forbid_unsafe: false,
            pie_enabled: false,
            aslr_entropy_bits: 0,
        };
        let weak_rep = audit_hardening_profile(&weak, &safe_regions);
        assert_eq!(weak_rep.score, 1); // Chỉ đạt điểm W^X từ safe_regions
        assert!(
            weak_rep
                .findings
                .iter()
                .any(|f| f.level == FindingLevel::Critical)
        );
    }

    #[test]
    fn stack_canary_frame_allows_bounded_write_and_catches_overflow() {
        let mut frame = StackCanaryFrame::new(0x1122_3344_5566_7700, 0xAAAA, 0xBBBB);
        assert!(frame.write_safe(b"0123456789ABCDEF").is_ok());
        assert_eq!(frame.epilogue_return_address().unwrap(), 0xBBBB);
        assert!(frame.write_safe(b"0123456789ABCDEFG").is_err());

        // Bơm quá 16 byte làm hỏng byte thấp của Stack Canary trước khi chạm Saved RIP
        frame.simulate_c_strcpy_overflow(b"AAAAAAAAAAAAAAAA\x41");
        assert!(matches!(
            frame.epilogue_return_address(),
            Err(SecurityError::StackSmashingDetected { .. })
        ));
    }

    #[test]
    fn stack_canary_overflow_to_rip_still_stopped_at_epilogue() {
        let mut frame = StackCanaryFrame::new(0xCAFE_BABE_1234_5600, 0x7000, 0x401000);
        let mut payload = vec![b'A'; 32];
        payload.extend_from_slice(&0x4141_4141_4141_4141u64.to_le_bytes());
        frame.simulate_c_strcpy_overflow(&payload);
        assert_eq!(frame.saved_rip, 0x4141_4141_4141_4141);
        assert!(matches!(
            frame.epilogue_return_address(),
            Err(SecurityError::StackSmashingDetected { .. })
        ));
    }

    #[test]
    fn rate_limiter_locks_after_threshold_and_expires_after_lockout() {
        let mut rl = LoginRateLimiter::new(5, 60, 300, 16).unwrap();
        for _ in 0..5 {
            assert!(!rl.record_failure("10.0.0.1", 100).unwrap());
        }
        assert!(rl.record_failure("10.0.0.1", 105).unwrap());
        assert_eq!(rl.lock_remaining_secs("10.0.0.1", 105), Some(300));
        assert_eq!(rl.lock_remaining_secs("10.0.0.1", 404), Some(1));
        assert_eq!(rl.lock_remaining_secs("10.0.0.1", 405), None);
        // Sau khi hết khóa ở giây 405, lần sai đầu tiên bắt đầu cửa sổ mới
        assert!(!rl.record_failure("10.0.0.1", 405).unwrap());
    }

    #[test]
    fn rate_limiter_window_resets_after_60_seconds() {
        let mut rl = LoginRateLimiter::new(5, 60, 300, 16).unwrap();
        for _ in 0..4 {
            assert!(!rl.record_failure("10.0.0.2", 10).unwrap());
        }
        // Nhảy qua cửa sổ 60s -> đếm lại từ 1
        assert!(!rl.record_failure("10.0.0.2", 75).unwrap());
        assert!(rl.lock_remaining_secs("10.0.0.2", 75).is_none());
    }

    #[test]
    fn rate_limiter_never_evicts_locked_ip_under_spoof_flood() {
        let mut rl = LoginRateLimiter::new(2, 60, 300, 2).unwrap();
        // Khóa IP kẻ tấn công thực sự (3 lần sai > 2)
        assert!(!rl.record_failure("attacker", 10).unwrap());
        assert!(!rl.record_failure("attacker", 11).unwrap());
        assert!(rl.record_failure("attacker", 12).unwrap());

        // IP thứ hai chỉ sai 1 lần (chưa khóa)
        assert!(!rl.record_failure("benign", 13).unwrap());
        // IP thứ ba tới -> được phép thu hồi slot chưa khóa "benign", KHÔNG thu hồi "attacker"
        assert!(!rl.record_failure("spoof_1", 14).unwrap());
        assert!(rl.lock_remaining_secs("attacker", 15).is_some());

        // Nếu toàn bộ bảng đều đang khóa (ép spoof_1 vào trạng thái khóa) -> từ chối IP mới chống OOM
        assert!(!rl.record_failure("spoof_1", 15).unwrap());
        assert!(rl.record_failure("spoof_1", 16).unwrap());
        assert!(matches!(
            rl.record_failure("spoof_2", 17),
            Err(SecurityError::RateLimiterCapacityReached { max_entries: 2 })
        ));
    }

    #[test]
    fn gate_authenticate_with_rate_limit_and_audit_chain() {
        let mut gate = SecurityGateEngine::with_rate_limiter(b"SECRET", 2, 60, 120, 8).unwrap();
        assert!(matches!(
            gate.authenticate_with_rate_limit("192.168.1.9", b"BAD1", 1000),
            Err(SecurityError::AuthenticationFailed)
        ));
        assert!(matches!(
            gate.authenticate_with_rate_limit("192.168.1.9", b"BAD2", 1001),
            Err(SecurityError::AuthenticationFailed)
        ));
        // Lần sai thứ 3 vượt ngưỡng 2 -> khóa 120s
        assert!(matches!(
            gate.authenticate_with_rate_limit("192.168.1.9", b"BAD3", 1002),
            Err(SecurityError::AccountLocked {
                retry_after_secs: 120
            })
        ));
        // Kể cả gửi đúng token khi đang bị khóa vẫn phải từ chối để ngăn đoán tiếp
        assert!(matches!(
            gate.authenticate_with_rate_limit("192.168.1.9", b"SECRET", 1050),
            Err(SecurityError::AccountLocked {
                retry_after_secs: 72
            })
        ));
        // Hết khóa tại 1122 -> xác thực thành công
        assert!(
            gate.authenticate_with_rate_limit("192.168.1.9", b"SECRET", 1122)
                .is_ok()
        );
        assert!(gate.audit_log().verify_chain().is_ok());
        assert_eq!(gate.audit_log().records().len(), 5);
    }

    #[test]
    fn audit_log_detects_tampering_in_middle_record() {
        let mut gate = SecurityGateEngine::new(b"KEY");
        gate.authorize_action("alice", UserRole::Auditor, ResourceAction::ReadAuditLog, 10)
            .unwrap();
        let _ = gate.authorize_action("bob", UserRole::Member, ResourceAction::RotateKeys, 11);
        gate.authorize_action(
            "root",
            UserRole::Administrator,
            ResourceAction::ModifyFirewall,
            12,
        )
        .unwrap();
        assert!(gate.audit_log().verify_chain().is_ok());

        // Giả lập kẻ tấn công sửa lén trường `allowed` của bản ghi #1 từ false -> true
        gate.audit_log.records[1].allowed = true;
        assert!(matches!(
            gate.audit_log().verify_chain(),
            Err(SecurityError::AuditChainTampered { record_index: 1 })
        ));
    }

    #[test]
    fn hmac_command_signing_rejects_tampered_message_and_tag() {
        let gate = SecurityGateEngine::new(b"HMAC_MASTER_KEY");
        let tag = gate.hmac_sign_command("restart_worker");
        assert!(gate.hmac_verify_command("restart_worker", &tag));
        assert!(!gate.hmac_verify_command("restart_workes", &tag));

        let mut bad_tag = tag;
        bad_tag[0] ^= 0xff;
        assert!(!gate.hmac_verify_command("restart_worker", &bad_tag));
    }

    #[test]
    fn entropy_diversity_distinguishes_weak_constant_from_varied_bytes() {
        let weak = [0x41u8; 32];
        assert_eq!(entropy_byte_diversity(&weak), 1);
        assert!(!is_non_trivial_entropy(&weak, 16));

        let varied: Vec<u8> = (0..32).map(|i| (i * 7 + 3) as u8).collect();
        assert_eq!(entropy_byte_diversity(&varied), 32);
        assert!(is_non_trivial_entropy(&varied, 16));
    }

    #[test]
    fn security_error_display_and_std_error_trait_work() {
        let err: Box<dyn Error> = Box::new(SecurityError::InsufficientPrivilege {
            current: UserRole::Guest,
            required: UserRole::Administrator,
        });
        assert!(err.to_string().contains("Administrator"));
    }

    #[test]
    fn rate_limiter_validation_and_tracked_count_invariants() {
        assert!(LoginRateLimiter::new(0, 60, 300, 8).is_err());
        assert!(LoginRateLimiter::new(5, 0, 300, 8).is_err());
        assert!(LoginRateLimiter::new(5, 60, 0, 8).is_err());
        assert!(LoginRateLimiter::new(5, 60, 300, 0).is_err());

        let mut rl = LoginRateLimiter::new(3, 60, 300, 4).unwrap();
        assert!(rl.record_failure("   ", 10).is_err());
        assert!(!rl.record_failure("10.0.0.8", 10).unwrap());
        assert_eq!(rl.tracked_count(), 1);
        rl.record_success("10.0.0.8");
        assert_eq!(rl.tracked_count(), 0);
    }

    #[test]
    fn threat_entry_rejects_blank_fields_and_tracks_entries() {
        assert!(
            ThreatEntry::new(
                " ",
                "Valid title",
                OscpPhase::Reconnaissance,
                StrideCategory::Spoofing,
                2,
                2,
                "ctrl"
            )
            .is_err()
        );
        let mut model = ThreatModel::new();
        let low = ThreatEntry::new(
            "T-LOW",
            "Verbose Server Banner",
            OscpPhase::Reconnaissance,
            StrideCategory::InformationDisclosure,
            1,
            2,
            "Strip header",
        )
        .unwrap();
        assert_eq!(low.severity(), Severity::Low);
        model.register(low).unwrap();
        assert_eq!(model.entries().len(), 1);
    }

    #[test]
    fn security_gate_with_rate_limiter_rejects_empty_master_token() {
        assert!(SecurityGateEngine::with_rate_limiter(b"", 5, 60, 300, 10).is_err());
    }

    #[cfg(all(test, unix))]
    #[test]
    fn os_urandom_produces_distinct_high_diversity_tokens() {
        let a: [u8; 32] = read_os_entropy().unwrap();
        let b: [u8; 32] = read_os_entropy().unwrap();
        assert_ne!(a, b);
        assert!(is_non_trivial_entropy(&a, 16));
        assert!(is_non_trivial_entropy(&b, 16));
    }
}
