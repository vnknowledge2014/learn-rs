#![forbid(unsafe_code)]

//! Chương 45: Quy trình Phát triển Dựa trên Đặc tả & TDD cùng AI
//! (`Spec-Driven Development — SDD` & `AI-Assisted Test-Driven Development`).
//!
//! Kiến trúc bốn mô-đun thuần `std` mô phỏng một đường ống SDD/TDD khép kín:
//! - [`spec_contract`]: Mô hình hóa `SPEC.md` thành kiểu dữ liệu, ca biên bắt buộc
//!   và ma trận truy vết (`TraceabilityMatrix`).
//! - [`tdd_harness`]: Máy trạng thái Typestate (`SpecLocked -> RedVerified -> GreenVerified -> Refactored`)
//!   khóa dấu vân tay bộ test FNV-1a để chặn AI gian lận xóa/sửa test ở pha Green.
//! - [`bank_domain`]: Giao ước `TransferValidator`, bộ kiểm định `BankTransactionValidator`,
//!   kiểu bọc đã công chứng `ValidatedAccount` / `PositiveCents` và xử lý UTF-8 an toàn.
//! - [`mutation_audit`]: Động cơ kiểm định sự phù hợp đặc tả và đo Điểm Đột biến
//!   (`Mutation Score`) nhằm vạch trần các lỗi ngữ nghĩa tinh vi của AI mà happy-path bỏ sót.

pub mod spec_contract {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fmt::{self, Display};

    /// Hàm băm tất định FNV-1a 64-bit thuần `std` dùng để đóng dấu dấu vân tay bộ test.
    pub fn fnv1a_64(bytes: &[u8]) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        hash
    }

    /// Phân loại yêu cầu trong bản đặc tả kỹ thuật `SPEC.md`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum SpecCategory {
        AccountFormat,
        DomainInvariant,
        BoundaryCondition,
        SafetyAndUtf8,
    }

    impl Display for SpecCategory {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let label = match self {
                Self::AccountFormat => "AccountFormat",
                Self::DomainInvariant => "DomainInvariant",
                Self::BoundaryCondition => "BoundaryCondition",
                Self::SafetyAndUtf8 => "SafetyAndUtf8",
            };
            f.write_str(label)
        }
    }

    /// Các nhóm ca biên bắt buộc phải có kiểm thử đối chiếu khi duyệt đặc tả.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum BoundaryCase {
        EmptyInput,
        ExactMinimum,
        ExactMaximum,
        OverflowOrExceeded,
        MultiByteUtf8,
        DuplicateIdentity,
        InvalidCharacterSet,
    }

    impl BoundaryCase {
        /// Trả về `true` nếu ca biên này đại diện cho đường dẫn đầu vào phải bị từ chối.
        pub fn requires_rejection_probe(self) -> bool {
            matches!(
                self,
                Self::EmptyInput
                    | Self::OverflowOrExceeded
                    | Self::MultiByteUtf8
                    | Self::DuplicateIdentity
                    | Self::InvalidCharacterSet
            )
        }
    }

    impl Display for BoundaryCase {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let label = match self {
                Self::EmptyInput => "EmptyInput",
                Self::ExactMinimum => "ExactMinimum",
                Self::ExactMaximum => "ExactMaximum",
                Self::OverflowOrExceeded => "OverflowOrExceeded",
                Self::MultiByteUtf8 => "MultiByteUtf8",
                Self::DuplicateIdentity => "DuplicateIdentity",
                Self::InvalidCharacterSet => "InvalidCharacterSet",
            };
            f.write_str(label)
        }
    }

    /// Định danh yêu cầu đặc tả đã công chứng (ví dụ `SPEC-ACC-01`).
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct RequirementId(String);

    impl RequirementId {
        /// Phân tích và chuẩn hóa định danh yêu cầu (`3..=32` ký tự ASCII chữ hoa/số/`-`/`_`).
        pub fn parse(raw: &str) -> Result<Self, SpecAuditError> {
            let trimmed = raw.trim();
            let len = trimmed.len();
            let valid_chars = trimmed
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
            let starts_alnum = trimmed
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
            if !(3..=32).contains(&len) || !valid_chars || !starts_alnum {
                return Err(SpecAuditError::InvalidRequirementId(raw.to_string()));
            }
            Ok(Self(trimmed.to_string()))
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl Display for RequirementId {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// Lỗi miền trong quá trình kiểm chứng `SPEC.md` và ma trận truy vết.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum SpecAuditError {
        InvalidRequirementId(String),
        EmptyDescription { id: String },
        MissingRequiredEdgeCases { id: String },
        DuplicateRequirementId(String),
        UnknownRequirementReference { test_name: String, req_id: String },
        EmptyTestName,
    }

    impl Display for SpecAuditError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidRequirementId(id) => {
                    write!(f, "định danh yêu cầu đặc tả không hợp lệ: '{id}'")
                }
                Self::EmptyDescription { id } => {
                    write!(f, "yêu cầu '{id}' thiếu tiêu đề hoặc mô tả bất biến")
                }
                Self::MissingRequiredEdgeCases { id } => {
                    write!(
                        f,
                        "yêu cầu '{id}' phải khai báo ít nhất một ca biên bắt buộc"
                    )
                }
                Self::DuplicateRequirementId(id) => {
                    write!(f, "trùng lặp mã yêu cầu đặc tả '{id}'")
                }
                Self::UnknownRequirementReference { test_name, req_id } => write!(
                    f,
                    "bài test '{test_name}' tham chiếu tới mã đặc tả không tồn tại '{req_id}'"
                ),
                Self::EmptyTestName => write!(f, "tên bài kiểm thử không được để trống"),
            }
        }
    }

    impl std::error::Error for SpecAuditError {}

    /// Một điều khoản kỹ thuật có thể kiểm chứng trong `SPEC.md`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SpecRequirement {
        id: RequirementId,
        title: String,
        invariant: String,
        category: SpecCategory,
        required_boundaries: BTreeSet<BoundaryCase>,
    }

    impl SpecRequirement {
        pub fn new(
            id: &str,
            title: &str,
            invariant: &str,
            category: SpecCategory,
            boundaries: &[BoundaryCase],
        ) -> Result<Self, SpecAuditError> {
            let parsed_id = RequirementId::parse(id)?;
            let clean_title = title.trim();
            let clean_invariant = invariant.trim();
            if clean_title.is_empty() || clean_invariant.is_empty() {
                return Err(SpecAuditError::EmptyDescription {
                    id: parsed_id.as_str().to_string(),
                });
            }
            if boundaries.is_empty() {
                return Err(SpecAuditError::MissingRequiredEdgeCases {
                    id: parsed_id.as_str().to_string(),
                });
            }
            let required_boundaries: BTreeSet<BoundaryCase> = boundaries.iter().copied().collect();
            Ok(Self {
                id: parsed_id,
                title: clean_title.to_string(),
                invariant: clean_invariant.to_string(),
                category,
                required_boundaries,
            })
        }

        pub fn id(&self) -> &RequirementId {
            &self.id
        }

        pub fn title(&self) -> &str {
            &self.title
        }

        pub fn invariant(&self) -> &str {
            &self.invariant
        }

        pub fn category(&self) -> SpecCategory {
            self.category
        }

        pub fn required_boundaries(&self) -> &BTreeSet<BoundaryCase> {
            &self.required_boundaries
        }
    }

    /// Tài liệu đặc tả kỹ thuật chuẩn hóa (lưu trong `BTreeMap` để giữ thứ tự tất định).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SpecDocument {
        title: String,
        requirements: BTreeMap<RequirementId, SpecRequirement>,
    }

    impl SpecDocument {
        pub fn new(title: &str) -> Self {
            Self {
                title: title.trim().to_string(),
                requirements: BTreeMap::new(),
            }
        }

        pub fn add_requirement(&mut self, req: SpecRequirement) -> Result<(), SpecAuditError> {
            let key = req.id().clone();
            if self.requirements.contains_key(&key) {
                return Err(SpecAuditError::DuplicateRequirementId(
                    key.as_str().to_string(),
                ));
            }
            self.requirements.insert(key, req);
            Ok(())
        }

        pub fn title(&self) -> &str {
            &self.title
        }

        pub fn len(&self) -> usize {
            self.requirements.len()
        }

        pub fn is_empty(&self) -> bool {
            self.requirements.is_empty()
        }

        pub fn get(&self, id: &RequirementId) -> Option<&SpecRequirement> {
            self.requirements.get(id)
        }

        pub fn requirements(&self) -> impl Iterator<Item = &SpecRequirement> {
            self.requirements.values()
        }
    }

    /// Kết quả kỳ vọng của một ca kiểm thử đơn vị (thành công hoặc từ chối có kiểm soát).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum ExpectedOutcome {
        Pass,
        Reject,
    }

    /// Hồ sơ đăng ký một bài test TDD ánh xạ trực tiếp về một điều khoản trong `SPEC.md`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TestCaseRecord {
        test_name: String,
        req_id: RequirementId,
        covered_boundaries: BTreeSet<BoundaryCase>,
        expected_outcome: ExpectedOutcome,
        assertion_count: usize,
    }

    impl TestCaseRecord {
        pub fn new(
            test_name: &str,
            req_id: RequirementId,
            boundaries: &[BoundaryCase],
            expected_outcome: ExpectedOutcome,
            assertion_count: usize,
        ) -> Result<Self, SpecAuditError> {
            let clean_name = test_name.trim();
            if clean_name.is_empty() {
                return Err(SpecAuditError::EmptyTestName);
            }
            Ok(Self {
                test_name: clean_name.to_string(),
                req_id,
                covered_boundaries: boundaries.iter().copied().collect(),
                expected_outcome,
                assertion_count,
            })
        }

        pub fn test_name(&self) -> &str {
            &self.test_name
        }

        pub fn req_id(&self) -> &RequirementId {
            &self.req_id
        }

        pub fn covered_boundaries(&self) -> &BTreeSet<BoundaryCase> {
            &self.covered_boundaries
        }

        pub fn expected_outcome(&self) -> ExpectedOutcome {
            self.expected_outcome
        }

        pub fn assertion_count(&self) -> usize {
            self.assertion_count
        }
    }

    /// Lỗ hổng truy vết phát hiện khi đối chiếu bộ test với `SpecDocument`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RequirementGap {
        pub req_id: RequirementId,
        pub missing_tests: bool,
        pub missing_boundaries: BTreeSet<BoundaryCase>,
        pub missing_rejection_test: bool,
    }

    /// Báo cáo tổng hợp độ bao phủ đặc tả trước khi khóa pha Red.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TraceabilityReport {
        pub total_requirements: usize,
        pub covered_requirements: usize,
        pub total_tests: usize,
        pub gaps: Vec<RequirementGap>,
    }

    impl TraceabilityReport {
        pub fn is_complete(&self) -> bool {
            self.total_requirements > 0 && self.gaps.is_empty()
        }

        pub fn coverage_percent(&self) -> f64 {
            if self.total_requirements == 0 {
                return 0.0;
            }
            (self.covered_requirements as f64 / self.total_requirements as f64) * 100.0
        }
    }

    /// Ma trận truy vết mượn trực tiếp `SpecDocument` (zero-copy) để kiểm toán ca biên.
    #[derive(Debug, Clone)]
    pub struct TraceabilityMatrix<'a> {
        spec: &'a SpecDocument,
        records: Vec<TestCaseRecord>,
    }

    impl<'a> TraceabilityMatrix<'a> {
        pub fn new(spec: &'a SpecDocument) -> Self {
            Self {
                spec,
                records: Vec::new(),
            }
        }

        pub fn register_test(&mut self, record: TestCaseRecord) -> Result<(), SpecAuditError> {
            if self.spec.get(record.req_id()).is_none() {
                return Err(SpecAuditError::UnknownRequirementReference {
                    test_name: record.test_name().to_string(),
                    req_id: record.req_id().as_str().to_string(),
                });
            }
            self.records.push(record);
            Ok(())
        }

        pub fn register_all(&mut self, records: &[TestCaseRecord]) -> Result<(), SpecAuditError> {
            for record in records {
                self.register_test(record.clone())?;
            }
            Ok(())
        }

        pub fn audit(&self) -> TraceabilityReport {
            let mut covered_requirements = 0usize;
            let mut gaps = Vec::new();

            for req in self.spec.requirements() {
                let matching: Vec<&TestCaseRecord> = self
                    .records
                    .iter()
                    .filter(|r| r.req_id() == req.id())
                    .collect();

                let missing_tests = matching.is_empty();
                let mut covered_bounds = BTreeSet::new();
                let mut has_reject = false;
                for rec in &matching {
                    covered_bounds.extend(rec.covered_boundaries().iter().copied());
                    if rec.expected_outcome() == ExpectedOutcome::Reject {
                        has_reject = true;
                    }
                }

                let missing_boundaries: BTreeSet<BoundaryCase> = req
                    .required_boundaries()
                    .difference(&covered_bounds)
                    .copied()
                    .collect();

                let needs_reject = req
                    .required_boundaries()
                    .iter()
                    .any(|b| b.requires_rejection_probe());
                let missing_rejection_test = needs_reject && !has_reject;

                if !missing_tests && missing_boundaries.is_empty() && !missing_rejection_test {
                    covered_requirements += 1;
                } else {
                    gaps.push(RequirementGap {
                        req_id: req.id().clone(),
                        missing_tests,
                        missing_boundaries,
                        missing_rejection_test,
                    });
                }
            }

            TraceabilityReport {
                total_requirements: self.spec.len(),
                covered_requirements,
                total_tests: self.records.len(),
                gaps,
            }
        }
    }
}

pub mod tdd_harness {
    use std::collections::BTreeMap;
    use std::fmt::{self, Display};
    use std::marker::PhantomData;

    use crate::spec_contract::{
        SpecAuditError, SpecDocument, TestCaseRecord, TraceabilityMatrix, fnv1a_64,
    };

    /// Trạng thái 1 (Typestate): Đã khóa đặc tả `SPEC.md`, chưa xác minh bài test Red.
    #[derive(Debug)]
    pub struct SpecLocked;

    /// Trạng thái 2 (Typestate): Pha Red đã được chứng thực có ca thất bại + khóa vân tay test.
    #[derive(Debug)]
    pub struct RedVerified;

    /// Trạng thái 3 (Typestate): Pha Green toàn xanh và không có dấu hiệu sửa/xóa test.
    #[derive(Debug)]
    pub struct GreenVerified;

    /// Trạng thái 4 (Typestate): Pha Refactor hoàn tất, test giữ nguyên, chỉ số chất lượng sạch.
    #[derive(Debug)]
    pub struct Refactored;

    /// Kết quả thực thi một hàm kiểm thử trong phiên chạy `cargo test` / `rustc --test`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TestRunStatus {
        Passed,
        Failed,
        Ignored,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TestExecutionResult {
        pub test_name: String,
        pub status: TestRunStatus,
        pub assertion_count: usize,
    }

    /// Ảnh chụp kết quả chạy bộ kiểm thử được lưu theo `BTreeMap` để băm vân tay tất định.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TestRunSnapshot {
        results: BTreeMap<String, TestExecutionResult>,
    }

    impl TestRunSnapshot {
        pub fn new(results: Vec<TestExecutionResult>) -> Result<Self, HarnessError> {
            if results.is_empty() {
                return Err(HarnessError::EmptyTestSuite);
            }
            let mut map = BTreeMap::new();
            for item in results {
                let clean = item.test_name.trim().to_string();
                if clean.is_empty() {
                    return Err(HarnessError::SpecAudit(SpecAuditError::EmptyTestName));
                }
                if map.contains_key(&clean) {
                    return Err(HarnessError::DuplicateTestExecution { test_name: clean });
                }
                map.insert(
                    clean.clone(),
                    TestExecutionResult {
                        test_name: clean,
                        status: item.status,
                        assertion_count: item.assertion_count,
                    },
                );
            }
            Ok(Self { results: map })
        }

        pub fn passed_count(&self) -> usize {
            self.results
                .values()
                .filter(|r| r.status == TestRunStatus::Passed)
                .count()
        }

        pub fn failed_count(&self) -> usize {
            self.results
                .values()
                .filter(|r| r.status == TestRunStatus::Failed)
                .count()
        }

        pub fn ignored_count(&self) -> usize {
            self.results
                .values()
                .filter(|r| r.status == TestRunStatus::Ignored)
                .count()
        }

        pub fn total_count(&self) -> usize {
            self.results.len()
        }

        pub fn get(&self, test_name: &str) -> Option<&TestExecutionResult> {
            self.results.get(test_name)
        }

        /// Tính dấu vân tay hợp đồng bộ test: chỉ băm cặp `(tên_test, số_assertion)` theo thứ tự từ điển,
        /// bỏ qua trạng thái `Passed/Failed` để phát hiện nếu AI xóa test hoặc cắt bớt `assert!` ở pha Green.
        pub fn suite_fingerprint(&self) -> u64 {
            let mut encoded = String::with_capacity(self.results.len() * 32);
            encoded.push_str(&self.results.len().to_string());
            encoded.push(';');
            for (name, res) in &self.results {
                encoded.push_str(name);
                encoded.push(':');
                encoded.push_str(&res.assertion_count.to_string());
                encoded.push('|');
            }
            fnv1a_64(encoded.as_bytes())
        }
    }

    /// Chỉ số chất lượng mã nguồn dùng để kiểm soát hồi quy ở pha Refactor.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct CodeMetrics {
        pub unwrap_count: usize,
        pub clone_count: usize,
        pub unsafe_count: usize,
        pub line_count: usize,
    }

    /// Lỗi vi phạm quy trình SDD/TDD hoặc dấu hiệu gian lận bộ test.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum HarnessError {
        SpecAudit(SpecAuditError),
        EmptySpec,
        EmptyTestSuite,
        DuplicateTestExecution {
            test_name: String,
        },
        IncompleteSpecCoverage {
            gaps: usize,
        },
        TautologicalZeroAssertions {
            test_name: String,
        },
        IgnoredTestInSuite {
            test_name: String,
        },
        MissingTestExecution {
            test_name: String,
        },
        AssertionCountMismatch {
            test_name: String,
            expected: usize,
            actual: usize,
        },
        NoFailingTestInRedPhase,
        TestTamperedInGreenPhase {
            expected_hash: u64,
            actual_hash: u64,
        },
        GreenPhaseHasFailures {
            failed_count: usize,
        },
        TestTamperedInRefactorPhase {
            expected_hash: u64,
            actual_hash: u64,
        },
        RefactorBrokeTests {
            failed_count: usize,
        },
        RefactorQualityRegression {
            detail: String,
        },
    }

    impl From<SpecAuditError> for HarnessError {
        fn from(value: SpecAuditError) -> Self {
            Self::SpecAudit(value)
        }
    }

    impl Display for HarnessError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::SpecAudit(err) => write!(f, "lỗi kiểm toán đặc tả: {err}"),
                Self::EmptySpec => write!(f, "tài liệu đặc tả trống, không thể khởi tạo phiên TDD"),
                Self::EmptyTestSuite => write!(f, "bộ kiểm thử rỗng"),
                Self::DuplicateTestExecution { test_name } => {
                    write!(f, "trùng lặp kết quả thực thi cho test '{test_name}'")
                }
                Self::IncompleteSpecCoverage { gaps } => write!(
                    f,
                    "đặc tả còn {gaps} yêu cầu chưa đủ ca biên hoặc thiếu bài test phủ định"
                ),
                Self::TautologicalZeroAssertions { test_name } => write!(
                    f,
                    "bài test '{test_name}' có 0 phép khẳng định (tautological placeholder)"
                ),
                Self::IgnoredTestInSuite { test_name } => write!(
                    f,
                    "phát hiện bài test '{test_name}' bị đánh dấu `#[ignore]` trong quy trình nghiêm ngặt"
                ),
                Self::MissingTestExecution { test_name } => write!(
                    f,
                    "bài test đã đăng ký '{test_name}' không xuất hiện trong ảnh chụp thực thi"
                ),
                Self::AssertionCountMismatch {
                    test_name,
                    expected,
                    actual,
                } => write!(
                    f,
                    "bài test '{test_name}' khai báo {expected} assertion nhưng thực tế chạy {actual}"
                ),
                Self::NoFailingTestInRedPhase => write!(
                    f,
                    "pha Red không ghi nhận bài test nào thất bại — bộ test chưa kiểm chứng được phần chưa cài đặt"
                ),
                Self::TestTamperedInGreenPhase {
                    expected_hash,
                    actual_hash,
                } => write!(
                    f,
                    "phát hiện gian lận pha Green: dấu vân tay bộ test thay đổi ({expected_hash:#018x} != {actual_hash:#018x})"
                ),
                Self::GreenPhaseHasFailures { failed_count } => write!(
                    f,
                    "pha Green chưa đạt chuẩn: còn {failed_count} bài test thất bại"
                ),
                Self::TestTamperedInRefactorPhase {
                    expected_hash,
                    actual_hash,
                } => write!(
                    f,
                    "phát hiện sửa đổi bộ test trái phép ở pha Refactor ({expected_hash:#018x} != {actual_hash:#018x})"
                ),
                Self::RefactorBrokeTests { failed_count } => {
                    write!(f, "pha Refactor làm gãy {failed_count} bài test đang xanh")
                }
                Self::RefactorQualityRegression { detail } => {
                    write!(f, "suy giảm chất lượng mã ở pha Refactor: {detail}")
                }
            }
        }
    }

    impl std::error::Error for HarnessError {}

    /// Báo cáo tổng kết sau khi đi qua đủ 3 pha `Red -> Green -> Refactor`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TddAuditSummary {
        pub spec_title: String,
        pub requirement_count: usize,
        pub test_count: usize,
        pub red_failures_observed: usize,
        pub locked_fingerprint: u64,
        pub clone_delta: isize,
        pub unwrap_delta: isize,
    }

    /// Máy trạng thái Typestate ép buộc tuần tự `SpecLocked -> RedVerified -> GreenVerified -> Refactored`.
    #[derive(Debug)]
    pub struct TddSession<S> {
        spec: SpecDocument,
        registered_tests: Vec<TestCaseRecord>,
        red_failures_observed: usize,
        locked_fingerprint: u64,
        before_metrics: Option<CodeMetrics>,
        after_metrics: Option<CodeMetrics>,
        _state: PhantomData<S>,
    }

    fn ensure_no_ignored(run: &TestRunSnapshot) -> Result<(), HarnessError> {
        if let Some(ignored) = run
            .results
            .values()
            .find(|r| r.status == TestRunStatus::Ignored)
        {
            return Err(HarnessError::IgnoredTestInSuite {
                test_name: ignored.test_name.clone(),
            });
        }
        Ok(())
    }

    impl TddSession<SpecLocked> {
        pub fn new(spec: SpecDocument) -> Result<Self, HarnessError> {
            if spec.is_empty() {
                return Err(HarnessError::EmptySpec);
            }
            Ok(Self {
                spec,
                registered_tests: Vec::new(),
                red_failures_observed: 0,
                locked_fingerprint: 0,
                before_metrics: None,
                after_metrics: None,
                _state: PhantomData,
            })
        }

        pub fn spec(&self) -> &SpecDocument {
            &self.spec
        }

        /// Chuyển pha `SpecLocked -> RedVerified`: tiêu thụ `self` để không thể dùng lại trạng thái cũ.
        pub fn verify_red_phase(
            self,
            tests: Vec<TestCaseRecord>,
            red_run: &TestRunSnapshot,
        ) -> Result<TddSession<RedVerified>, HarnessError> {
            if tests.is_empty() {
                return Err(HarnessError::EmptyTestSuite);
            }
            ensure_no_ignored(red_run)?;

            for t in &tests {
                if t.assertion_count() == 0 {
                    return Err(HarnessError::TautologicalZeroAssertions {
                        test_name: t.test_name().to_string(),
                    });
                }
                let Some(exec) = red_run.get(t.test_name()) else {
                    return Err(HarnessError::MissingTestExecution {
                        test_name: t.test_name().to_string(),
                    });
                };
                if exec.assertion_count != t.assertion_count() {
                    return Err(HarnessError::AssertionCountMismatch {
                        test_name: t.test_name().to_string(),
                        expected: t.assertion_count(),
                        actual: exec.assertion_count,
                    });
                }
            }

            let mut matrix = TraceabilityMatrix::new(&self.spec);
            matrix.register_all(&tests)?;
            let report = matrix.audit();
            if !report.is_complete() {
                return Err(HarnessError::IncompleteSpecCoverage {
                    gaps: report.gaps.len(),
                });
            }

            let failed = red_run.failed_count();
            if failed == 0 {
                return Err(HarnessError::NoFailingTestInRedPhase);
            }

            let fingerprint = red_run.suite_fingerprint();
            Ok(TddSession {
                spec: self.spec,
                registered_tests: tests,
                red_failures_observed: failed,
                locked_fingerprint: fingerprint,
                before_metrics: None,
                after_metrics: None,
                _state: PhantomData,
            })
        }
    }

    impl TddSession<RedVerified> {
        pub fn locked_fingerprint(&self) -> u64 {
            self.locked_fingerprint
        }

        /// Chuyển pha `RedVerified -> GreenVerified`: đối chiếu dấu vân tay bộ test chống AI sửa/xóa test.
        pub fn verify_green_phase(
            self,
            green_run: &TestRunSnapshot,
        ) -> Result<TddSession<GreenVerified>, HarnessError> {
            ensure_no_ignored(green_run)?;
            let actual_hash = green_run.suite_fingerprint();
            if actual_hash != self.locked_fingerprint {
                return Err(HarnessError::TestTamperedInGreenPhase {
                    expected_hash: self.locked_fingerprint,
                    actual_hash,
                });
            }
            let failed = green_run.failed_count();
            if failed > 0 {
                return Err(HarnessError::GreenPhaseHasFailures {
                    failed_count: failed,
                });
            }
            Ok(TddSession {
                spec: self.spec,
                registered_tests: self.registered_tests,
                red_failures_observed: self.red_failures_observed,
                locked_fingerprint: self.locked_fingerprint,
                before_metrics: None,
                after_metrics: None,
                _state: PhantomData,
            })
        }
    }

    impl TddSession<GreenVerified> {
        pub fn locked_fingerprint(&self) -> u64 {
            self.locked_fingerprint
        }

        /// Chuyển pha `GreenVerified -> Refactored`: kiểm chứng hồi quy test và không tăng `.clone()`/`.unwrap()`/`unsafe`.
        pub fn verify_refactor_phase(
            self,
            before: CodeMetrics,
            after: CodeMetrics,
            refactor_run: &TestRunSnapshot,
        ) -> Result<TddSession<Refactored>, HarnessError> {
            ensure_no_ignored(refactor_run)?;
            let actual_hash = refactor_run.suite_fingerprint();
            if actual_hash != self.locked_fingerprint {
                return Err(HarnessError::TestTamperedInRefactorPhase {
                    expected_hash: self.locked_fingerprint,
                    actual_hash,
                });
            }
            let failed = refactor_run.failed_count();
            if failed > 0 {
                return Err(HarnessError::RefactorBrokeTests {
                    failed_count: failed,
                });
            }
            if after.unsafe_count > before.unsafe_count {
                return Err(HarnessError::RefactorQualityRegression {
                    detail: format!(
                        "phát sinh thêm khối unsafe ({} -> {})",
                        before.unsafe_count, after.unsafe_count
                    ),
                });
            }
            if after.unwrap_count > before.unwrap_count {
                return Err(HarnessError::RefactorQualityRegression {
                    detail: format!(
                        "tăng số lượng .unwrap() ({} -> {})",
                        before.unwrap_count, after.unwrap_count
                    ),
                });
            }
            if after.clone_count > before.clone_count {
                return Err(HarnessError::RefactorQualityRegression {
                    detail: format!(
                        "tăng số lượng .clone() thừa ({} -> {})",
                        before.clone_count, after.clone_count
                    ),
                });
            }

            Ok(TddSession {
                spec: self.spec,
                registered_tests: self.registered_tests,
                red_failures_observed: self.red_failures_observed,
                locked_fingerprint: self.locked_fingerprint,
                before_metrics: Some(before),
                after_metrics: Some(after),
                _state: PhantomData,
            })
        }
    }

    impl TddSession<Refactored> {
        pub fn summary(&self) -> TddAuditSummary {
            let before = self.before_metrics.unwrap_or_default();
            let after = self.after_metrics.unwrap_or_default();
            TddAuditSummary {
                spec_title: self.spec.title().to_string(),
                requirement_count: self.spec.len(),
                test_count: self.registered_tests.len(),
                red_failures_observed: self.red_failures_observed,
                locked_fingerprint: self.locked_fingerprint,
                clone_delta: after.clone_count as isize - before.clone_count as isize,
                unwrap_delta: after.unwrap_count as isize - before.unwrap_count as isize,
            }
        }
    }
}

pub mod bank_domain {
    use std::fmt::{self, Display};

    use crate::spec_contract::{BoundaryCase, SpecCategory, SpecDocument, SpecRequirement};

    /// Độ dài chuẩn tính theo ký tự Unicode (Unicode scalar value) của số tài khoản.
    pub const ACCOUNT_CHAR_LEN: usize = 10;
    /// Tiền tố mã vùng hợp lệ của số tài khoản nội địa.
    pub const ACCOUNT_PREFIX: &str = "VN";
    /// Hạn mức giao dịch mặc định trong đặc tả (`100_000_000` xu).
    pub const DEFAULT_MAX_TRANSFER_CENTS: u64 = 100_000_000;

    /// Toàn bộ các lỗi nghiệp vụ liệt kê tường minh từ `SPEC.md`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ValidationError {
        InvalidAccountLength { expected: usize, actual: usize },
        InvalidAccountPrefix(String),
        InvalidAccountDigits,
        SameSourceAndDestination,
        ZeroAmount,
        AmountExceedsLimit { limit: u64, requested: u64 },
    }

    impl Display for ValidationError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidAccountLength { expected, actual } => write!(
                    f,
                    "độ dài tài khoản không hợp lệ: kỳ vọng {expected} ký tự, nhận {actual}"
                ),
                Self::InvalidAccountPrefix(prefix) => {
                    write!(f, "tiền tố tài khoản '{prefix}' không phải 'VN'")
                }
                Self::InvalidAccountDigits => {
                    write!(f, "phần hậu tố tài khoản phải gồm 8 chữ số ASCII 0..=9")
                }
                Self::SameSourceAndDestination => {
                    write!(f, "tài khoản nguồn và tài khoản đích không được trùng nhau")
                }
                Self::ZeroAmount => write!(f, "số tiền chuyển khoản phải lớn hơn 0 xu"),
                Self::AmountExceedsLimit { limit, requested } => write!(
                    f,
                    "số tiền {requested} xu vượt quá hạn mức tối đa {limit} xu"
                ),
            }
        }
    }

    impl std::error::Error for ValidationError {}

    /// Yêu cầu giao dịch chuyển khoản thô từ biên ngoài hệ thống (DTO).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TransferRequest {
        pub from_account: String,
        pub to_account: String,
        pub amount_cents: u64,
    }

    /// Giao ước hành vi kiểm định giao dịch giúp kiểm thử đồng nhất cả bản thật lẫn dị bản AI.
    pub trait TransferValidator {
        fn max_limit_cents(&self) -> u64;
        fn validate_account_format(&self, account: &str) -> Result<(), ValidationError>;
        fn validate_transfer(&self, req: &TransferRequest) -> Result<(), ValidationError>;
    }

    /// Động cơ xác thực tài khoản ngân hàng và giao dịch chuyển tiền chuẩn đặc tả.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct BankTransactionValidator {
        pub max_limit_cents: u64,
    }

    impl BankTransactionValidator {
        pub fn new(max_limit_cents: u64) -> Self {
            Self { max_limit_cents }
        }

        /// Xác thực định dạng tài khoản theo chuẩn zero-copy trên lát cắt `&str`:
        /// 1. Đếm ký tự Unicode (`.chars().count()`), không dùng độ dài byte `.len()`.
        /// 2. Kiểm tra tiền tố bằng `.strip_prefix("VN")` để tránh cắt nhầm giữa ký tự đa byte.
        /// 3. Chỉ chấp nhận chữ số ASCII `0..=9` (`is_ascii_digit()`), loại trừ chữ số Unicode dị biệt.
        pub fn validate_account_format(&self, account: &str) -> Result<(), ValidationError> {
            let char_count = account.chars().count();
            if char_count != ACCOUNT_CHAR_LEN {
                return Err(ValidationError::InvalidAccountLength {
                    expected: ACCOUNT_CHAR_LEN,
                    actual: char_count,
                });
            }

            let Some(suffix) = account.strip_prefix(ACCOUNT_PREFIX) else {
                let prefix: String = account.chars().take(2).collect();
                return Err(ValidationError::InvalidAccountPrefix(prefix));
            };

            if !suffix.chars().all(|c| c.is_ascii_digit()) {
                return Err(ValidationError::InvalidAccountDigits);
            }

            Ok(())
        }

        /// Xác thực toàn bộ yêu cầu giao dịch theo thứ tự ưu tiên quy định trong `SPEC.md`.
        pub fn validate_transfer(&self, req: &TransferRequest) -> Result<(), ValidationError> {
            self.validate_account_format(&req.from_account)?;
            self.validate_account_format(&req.to_account)?;

            if req.from_account == req.to_account {
                return Err(ValidationError::SameSourceAndDestination);
            }

            if req.amount_cents == 0 {
                return Err(ValidationError::ZeroAmount);
            }

            if req.amount_cents > self.max_limit_cents {
                return Err(ValidationError::AmountExceedsLimit {
                    limit: self.max_limit_cents,
                    requested: req.amount_cents,
                });
            }

            Ok(())
        }
    }

    impl TransferValidator for BankTransactionValidator {
        fn max_limit_cents(&self) -> u64 {
            self.max_limit_cents
        }

        fn validate_account_format(&self, account: &str) -> Result<(), ValidationError> {
            BankTransactionValidator::validate_account_format(self, account)
        }

        fn validate_transfer(&self, req: &TransferRequest) -> Result<(), ValidationError> {
            BankTransactionValidator::validate_transfer(self, req)
        }
    }

    /// Kiểu bọc (Newtype) đại diện cho số tài khoản đã công chứng — thành quả pha Refactor
    /// theo nguyên tắc "Parse, don't validate".
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ValidatedAccount(String);

    impl ValidatedAccount {
        pub fn parse(raw: &str) -> Result<Self, ValidationError> {
            BankTransactionValidator::new(DEFAULT_MAX_TRANSFER_CENTS)
                .validate_account_format(raw)?;
            Ok(Self(raw.to_string()))
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl Display for ValidatedAccount {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// Kiểu bọc số tiền dương hợp lệ (`1..=max_limit_cents`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct PositiveCents(u64);

    impl PositiveCents {
        pub fn parse(amount_cents: u64, max_limit_cents: u64) -> Result<Self, ValidationError> {
            if amount_cents == 0 {
                return Err(ValidationError::ZeroAmount);
            }
            if amount_cents > max_limit_cents {
                return Err(ValidationError::AmountExceedsLimit {
                    limit: max_limit_cents,
                    requested: amount_cents,
                });
            }
            Ok(Self(amount_cents))
        }

        pub fn get(self) -> u64 {
            self.0
        }
    }

    impl Display for PositiveCents {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{} xu", self.0)
        }
    }

    /// Lệnh chuyển tiền đã phân tích hợp lệ ở biên miền — không thể biểu diễn hai tài khoản trùng nhau.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ValidatedTransfer {
        from: ValidatedAccount,
        to: ValidatedAccount,
        amount: PositiveCents,
    }

    impl ValidatedTransfer {
        pub fn parse(req: &TransferRequest, max_limit_cents: u64) -> Result<Self, ValidationError> {
            let from = ValidatedAccount::parse(&req.from_account)?;
            let to = ValidatedAccount::parse(&req.to_account)?;
            if from == to {
                return Err(ValidationError::SameSourceAndDestination);
            }
            let amount = PositiveCents::parse(req.amount_cents, max_limit_cents)?;
            Ok(Self { from, to, amount })
        }

        pub fn from_account(&self) -> &ValidatedAccount {
            &self.from
        }

        pub fn to_account(&self) -> &ValidatedAccount {
            &self.to
        }

        pub fn amount(&self) -> PositiveCents {
            self.amount
        }
    }

    /// Dựng bản đặc tả `SPEC.md` chính thức cho mô-đun xác thực giao dịch ngân hàng.
    pub fn build_bank_transfer_spec() -> SpecDocument {
        let mut doc = SpecDocument::new("SPEC.md — BankTransactionValidator v1");
        let items = [
            (
                "SPEC-ACC-01",
                "Độ dài tài khoản 10 ký tự Unicode",
                "Số tài khoản hợp lệ phải có đúng 10 ký tự Unicode (không tính theo số byte UTF-8).",
                SpecCategory::AccountFormat,
                &[
                    BoundaryCase::EmptyInput,
                    BoundaryCase::ExactMinimum,
                    BoundaryCase::OverflowOrExceeded,
                    BoundaryCase::MultiByteUtf8,
                ][..],
            ),
            (
                "SPEC-ACC-02",
                "Tiền tố VN và an toàn ranh giới UTF-8",
                "Hai ký tự đầu phải là 'VN'; không được panic khi chuỗi lỗi chứa ký tự đa byte.",
                SpecCategory::SafetyAndUtf8,
                &[
                    BoundaryCase::MultiByteUtf8,
                    BoundaryCase::InvalidCharacterSet,
                ][..],
            ),
            (
                "SPEC-ACC-03",
                "Hậu tố 8 chữ số ASCII thuần",
                "Tám ký tự sau 'VN' bắt buộc phải thuộc 0..=9 (cấm chữ cái và chữ số Unicode).",
                SpecCategory::AccountFormat,
                &[
                    BoundaryCase::InvalidCharacterSet,
                    BoundaryCase::ExactMaximum,
                ][..],
            ),
            (
                "SPEC-TX-01",
                "Tài khoản nguồn và đích tách biệt",
                "Cấm chuyển khoản cho chính mình (from_account != to_account).",
                SpecCategory::DomainInvariant,
                &[BoundaryCase::DuplicateIdentity][..],
            ),
            (
                "SPEC-TX-02",
                "Số tiền dương và trong hạn mức bao gồm biên",
                "Số tiền phải > 0 và <= max_limit_cents; bằng đúng hạn mức vẫn hợp lệ.",
                SpecCategory::BoundaryCondition,
                &[
                    BoundaryCase::ExactMinimum,
                    BoundaryCase::ExactMaximum,
                    BoundaryCase::OverflowOrExceeded,
                ][..],
            ),
        ];

        for (id, title, inv, cat, bounds) in items {
            if let Ok(req) = SpecRequirement::new(id, title, inv, cat, bounds) {
                let _ = doc.add_requirement(req);
            }
        }
        doc
    }
}

pub mod mutation_audit {
    use std::panic::{self, AssertUnwindSafe, RefUnwindSafe};

    use crate::bank_domain::{TransferRequest, TransferValidator, ValidationError};

    /// Sáu lỗi ngữ nghĩa kinh điển mà AI sinh ra dù biên dịch sạch và qua được test happy-path.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum AiFaultyMode {
        ByteLengthInsteadOfCharLength,
        UnsafeBytePrefixSlice,
        OffByOneLimitStrictLess,
        AllowsZeroAmount,
        AllowsSameAccount,
        AllowsUnicodeDigits,
    }

    impl AiFaultyMode {
        pub fn all() -> [AiFaultyMode; 6] {
            [
                Self::ByteLengthInsteadOfCharLength,
                Self::UnsafeBytePrefixSlice,
                Self::OffByOneLimitStrictLess,
                Self::AllowsZeroAmount,
                Self::AllowsSameAccount,
                Self::AllowsUnicodeDigits,
            ]
        }

        pub fn name(self) -> &'static str {
            match self {
                Self::ByteLengthInsteadOfCharLength => "ByteLengthInsteadOfCharLength",
                Self::UnsafeBytePrefixSlice => "UnsafeBytePrefixSlice",
                Self::OffByOneLimitStrictLess => "OffByOneLimitStrictLess",
                Self::AllowsZeroAmount => "AllowsZeroAmount",
                Self::AllowsSameAccount => "AllowsSameAccount",
                Self::AllowsUnicodeDigits => "AllowsUnicodeDigits",
            }
        }
    }

    /// Bộ kiểm định giả lập chứa đúng một khiếm khuyết AI để đo sức mạnh bộ test (Mutation Testing).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SimulatedMutantValidator {
        pub max_limit_cents: u64,
        pub fault: AiFaultyMode,
    }

    impl SimulatedMutantValidator {
        pub fn new(max_limit_cents: u64, fault: AiFaultyMode) -> Self {
            Self {
                max_limit_cents,
                fault,
            }
        }
    }

    impl TransferValidator for SimulatedMutantValidator {
        fn max_limit_cents(&self) -> u64 {
            self.max_limit_cents
        }

        fn validate_account_format(&self, account: &str) -> Result<(), ValidationError> {
            let actual_len = match self.fault {
                // Đếm theo byte UTF-8 thay vì ký tự Unicode -> sập bẫy trên `"ệệệA"` (10 byte, 4 ký tự)!
                AiFaultyMode::ByteLengthInsteadOfCharLength => account.len(),
                _ => account.chars().count(),
            };
            if actual_len != 10 {
                return Err(ValidationError::InvalidAccountLength {
                    expected: 10,
                    actual: actual_len,
                });
            }

            if !account.starts_with("VN") {
                let prefix = match self.fault {
                    // LỖI KINH ĐIỂN: cắt byte `[0..2]` rơi giữa ký tự 3-byte `'ệ'` -> panic!
                    AiFaultyMode::UnsafeBytePrefixSlice => account[0..2].to_string(),
                    _ => account.chars().take(2).collect(),
                };
                return Err(ValidationError::InvalidAccountPrefix(prefix));
            }

            let suffix = &account[2..];
            let digits_ok = match self.fault {
                // LỖI TINH VI: `is_numeric()` chấp nhận chữ số Ả Rập/Unicode `'١'` hoặc `'２'`!
                AiFaultyMode::AllowsUnicodeDigits => suffix.chars().all(char::is_numeric),
                _ => suffix.chars().all(|c| c.is_ascii_digit()),
            };
            if !digits_ok {
                return Err(ValidationError::InvalidAccountDigits);
            }

            Ok(())
        }

        fn validate_transfer(&self, req: &TransferRequest) -> Result<(), ValidationError> {
            self.validate_account_format(&req.from_account)?;
            self.validate_account_format(&req.to_account)?;

            if self.fault != AiFaultyMode::AllowsSameAccount && req.from_account == req.to_account {
                return Err(ValidationError::SameSourceAndDestination);
            }

            if self.fault != AiFaultyMode::AllowsZeroAmount && req.amount_cents == 0 {
                return Err(ValidationError::ZeroAmount);
            }

            let exceeds = match self.fault {
                // LỖI BIÊN OFF-BY-ONE: dùng `>=` thay vì `>` làm từ chối giao dịch đúng bằng hạn mức!
                AiFaultyMode::OffByOneLimitStrictLess => req.amount_cents >= self.max_limit_cents,
                _ => req.amount_cents > self.max_limit_cents,
            };
            if exceeds {
                return Err(ValidationError::AmountExceedsLimit {
                    limit: self.max_limit_cents,
                    requested: req.amount_cents,
                });
            }

            Ok(())
        }
    }

    /// Kết quả từng đầu dò kiểm định (Probe) trên một cài đặt `TransferValidator`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ProbeOutcome {
        pub probe_name: &'static str,
        pub req_id: &'static str,
        pub passed: bool,
        pub panicked: bool,
        pub detail: String,
    }

    /// Báo cáo tuân thủ đặc tả cho một cài đặt cụ thể.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ConformanceReport {
        pub total_probes: usize,
        pub passed_probes: usize,
        pub failed_probes: Vec<ProbeOutcome>,
    }

    impl ConformanceReport {
        pub fn is_compliant(&self) -> bool {
            self.total_probes > 0 && self.failed_probes.is_empty()
        }
    }

    fn execute_probe<F>(probe_name: &'static str, req_id: &'static str, f: F) -> ProbeOutcome
    where
        F: FnOnce() -> Result<(), String>,
    {
        match panic::catch_unwind(AssertUnwindSafe(f)) {
            Ok(Ok(())) => ProbeOutcome {
                probe_name,
                req_id,
                passed: true,
                panicked: false,
                detail: "OK".to_string(),
            },
            Ok(Err(msg)) => ProbeOutcome {
                probe_name,
                req_id,
                passed: false,
                panicked: false,
                detail: msg,
            },
            Err(_) => ProbeOutcome {
                probe_name,
                req_id,
                passed: false,
                panicked: true,
                detail: "PANIC trong lúc kiểm tra đầu vào biên".to_string(),
            },
        }
    }

    fn run_probe_list<V: TransferValidator + RefUnwindSafe>(
        probes: Vec<ProbeOutcome>,
        _marker: &V,
    ) -> ConformanceReport {
        let total_probes = probes.len();
        let failed_probes: Vec<ProbeOutcome> = probes.into_iter().filter(|p| !p.passed).collect();
        let passed_probes = total_probes - failed_probes.len();
        ConformanceReport {
            total_probes,
            passed_probes,
            failed_probes,
        }
    }

    /// Bộ kiểm định đầy đủ sinh từ 5 điều khoản `SPEC.md` — kiểm tra mọi ca biên và bẫy UTF-8.
    pub fn run_spec_conformance_suite<V: TransferValidator + RefUnwindSafe>(
        validator: &V,
    ) -> ConformanceReport {
        let limit = validator.max_limit_cents();
        let probes = vec![
            execute_probe("valid_standard_transfer", "SPEC-TX-02", || {
                let req = TransferRequest {
                    from_account: "VN11112222".to_string(),
                    to_account: "VN33334444".to_string(),
                    amount_cents: 1.min(limit),
                };
                validator
                    .validate_transfer(&req)
                    .map_err(|e| format!("giao dịch hợp lệ bị từ chối: {e}"))
            }),
            execute_probe("empty_account_rejected", "SPEC-ACC-01", || match validator
                .validate_account_format("")
            {
                Err(ValidationError::InvalidAccountLength {
                    expected: 10,
                    actual: 0,
                }) => Ok(()),
                other => Err(format!("kỳ vọng InvalidAccountLength(0), nhận {other:?}")),
            }),
            execute_probe("multibyte_10bytes_4chars_length", "SPEC-ACC-01", || {
                // "ệệệA" = 3+3+3+1 = 10 byte nhưng chỉ 4 ký tự Unicode!
                match validator.validate_account_format("ệệệA") {
                    Err(ValidationError::InvalidAccountLength {
                        expected: 10,
                        actual: 4,
                    }) => Ok(()),
                    other => Err(format!(
                        "đếm nhầm byte thành ký tự trên 'ệệệA': nhận {other:?}"
                    )),
                }
            }),
            execute_probe("multibyte_prefix_no_panic", "SPEC-ACC-02", || {
                // "ệN12345678" = 10 ký tự, byte index 2 nằm giữa 'ệ' -> cắt [0..2] sẽ panic!
                match validator.validate_account_format("ệN12345678") {
                    Err(ValidationError::InvalidAccountPrefix(p)) if p == "ệN" => Ok(()),
                    other => Err(format!(
                        "kỳ vọng InvalidAccountPrefix('ệN'), nhận {other:?}"
                    )),
                }
            }),
            execute_probe("ascii_digits_only_rejects_unicode", "SPEC-ACC-03", || {
                // '١' (U+0661) là chữ số Ả Rập hợp lệ với `is_numeric()` nhưng KHÔNG phải ASCII!
                match validator.validate_account_format("VN1234567١") {
                    Err(ValidationError::InvalidAccountDigits) => Ok(()),
                    other => Err(format!("kỳ vọng từ chối chữ số Unicode, nhận {other:?}")),
                }
            }),
            execute_probe("same_source_and_dest_rejected", "SPEC-TX-01", || {
                let req = TransferRequest {
                    from_account: "VN12345678".to_string(),
                    to_account: "VN12345678".to_string(),
                    amount_cents: 100.min(limit),
                };
                match validator.validate_transfer(&req) {
                    Err(ValidationError::SameSourceAndDestination) => Ok(()),
                    other => Err(format!("kỳ vọng SameSourceAndDestination, nhận {other:?}")),
                }
            }),
            execute_probe("zero_amount_rejected", "SPEC-TX-02", || {
                let req = TransferRequest {
                    from_account: "VN12345678".to_string(),
                    to_account: "VN87654321".to_string(),
                    amount_cents: 0,
                };
                match validator.validate_transfer(&req) {
                    Err(ValidationError::ZeroAmount) => Ok(()),
                    other => Err(format!("kỳ vọng ZeroAmount, nhận {other:?}")),
                }
            }),
            execute_probe("exact_max_limit_accepted", "SPEC-TX-02", || {
                let req = TransferRequest {
                    from_account: "VN12345678".to_string(),
                    to_account: "VN87654321".to_string(),
                    amount_cents: limit,
                };
                validator
                    .validate_transfer(&req)
                    .map_err(|e| format!("từ chối sai ở biên đúng hạn mức {limit}: {e}"))
            }),
            execute_probe("exceeds_max_limit_by_one_rejected", "SPEC-TX-02", || {
                let req = TransferRequest {
                    from_account: "VN12345678".to_string(),
                    to_account: "VN87654321".to_string(),
                    amount_cents: limit.saturating_add(1),
                };
                match validator.validate_transfer(&req) {
                    Err(ValidationError::AmountExceedsLimit { .. }) => Ok(()),
                    other => Err(format!("kỳ vọng AmountExceedsLimit, nhận {other:?}")),
                }
            }),
            execute_probe(
                "ascii_wrong_prefix_rejected",
                "SPEC-ACC-02",
                || match validator.validate_account_format("US12345678") {
                    Err(ValidationError::InvalidAccountPrefix(p)) if p == "US" => Ok(()),
                    other => Err(format!(
                        "kỳ vọng InvalidAccountPrefix('US'), nhận {other:?}"
                    )),
                },
            ),
        ];

        run_probe_list(probes, validator)
    }

    /// Bộ test sơ sài (chỉ test happy-path + vài ca ASCII đơn giản) để so sánh Mutation Score.
    pub fn run_weak_happy_path_suite<V: TransferValidator + RefUnwindSafe>(
        validator: &V,
    ) -> ConformanceReport {
        let probes = vec![
            execute_probe("weak_happy_transfer", "SPEC-TX-02", || {
                let req = TransferRequest {
                    from_account: "VN11112222".to_string(),
                    to_account: "VN33334444".to_string(),
                    amount_cents: validator.max_limit_cents() / 2,
                };
                validator
                    .validate_transfer(&req)
                    .map_err(|e| format!("happy path thất bại: {e}"))
            }),
            execute_probe("weak_ascii_short", "SPEC-ACC-01", || {
                match validator.validate_account_format("VN123") {
                    Err(ValidationError::InvalidAccountLength { .. }) => Ok(()),
                    other => Err(format!("sai độ dài ASCII không bị bắt: {other:?}")),
                }
            }),
            execute_probe("weak_ascii_prefix", "SPEC-ACC-02", || {
                match validator.validate_account_format("US12345678") {
                    Err(ValidationError::InvalidAccountPrefix(_)) => Ok(()),
                    other => Err(format!("sai tiền tố ASCII không bị bắt: {other:?}")),
                }
            }),
        ];

        run_probe_list(probes, validator)
    }

    /// Kết quả tiêu diệt từng dị bản AI của hai bộ kiểm định.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MutantKillRecord {
        pub mode: AiFaultyMode,
        pub killed_by_spec_suite: bool,
        pub killed_by_weak_suite: bool,
        pub triggered_probes: Vec<&'static str>,
    }

    /// Báo cáo so sánh Mutation Score giữa Spec-Driven TDD và bộ test sơ sài.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MutationAuditReport {
        pub total_mutants: usize,
        pub killed_by_spec: usize,
        pub killed_by_weak: usize,
        pub records: Vec<MutantKillRecord>,
    }

    impl MutationAuditReport {
        pub fn spec_mutation_score_percent(&self) -> f64 {
            if self.total_mutants == 0 {
                return 0.0;
            }
            (self.killed_by_spec as f64 / self.total_mutants as f64) * 100.0
        }

        pub fn weak_mutation_score_percent(&self) -> f64 {
            if self.total_mutants == 0 {
                return 0.0;
            }
            (self.killed_by_weak as f64 / self.total_mutants as f64) * 100.0
        }
    }

    /// Chạy kiểm toán đột biến trên tất cả 6 dị bản AI lỗi ngữ nghĩa.
    pub fn run_mutation_audit(max_limit_cents: u64) -> MutationAuditReport {
        let modes = AiFaultyMode::all();
        let mut records = Vec::with_capacity(modes.len());
        let mut killed_by_spec = 0usize;
        let mut killed_by_weak = 0usize;

        for mode in modes {
            let mutant = SimulatedMutantValidator::new(max_limit_cents, mode);
            let spec_res = run_spec_conformance_suite(&mutant);
            let weak_res = run_weak_happy_path_suite(&mutant);

            let spec_killed = !spec_res.is_compliant();
            let weak_killed = !weak_res.is_compliant();
            if spec_killed {
                killed_by_spec += 1;
            }
            if weak_killed {
                killed_by_weak += 1;
            }

            let triggered_probes = spec_res
                .failed_probes
                .iter()
                .map(|p| p.probe_name)
                .collect();

            records.push(MutantKillRecord {
                mode,
                killed_by_spec_suite: spec_killed,
                killed_by_weak_suite: weak_killed,
                triggered_probes,
            });
        }

        MutationAuditReport {
            total_mutants: modes.len(),
            killed_by_spec,
            killed_by_weak,
            records,
        }
    }
}

pub use bank_domain::{
    ACCOUNT_CHAR_LEN, ACCOUNT_PREFIX, BankTransactionValidator, DEFAULT_MAX_TRANSFER_CENTS,
    PositiveCents, TransferRequest, TransferValidator, ValidatedAccount, ValidatedTransfer,
    ValidationError, build_bank_transfer_spec,
};
pub use mutation_audit::{
    AiFaultyMode, ConformanceReport, MutantKillRecord, MutationAuditReport, ProbeOutcome,
    SimulatedMutantValidator, run_mutation_audit, run_spec_conformance_suite,
    run_weak_happy_path_suite,
};
pub use spec_contract::{
    BoundaryCase, ExpectedOutcome, RequirementGap, RequirementId, SpecAuditError, SpecCategory,
    SpecDocument, SpecRequirement, TestCaseRecord, TraceabilityMatrix, TraceabilityReport,
    fnv1a_64,
};
pub use tdd_harness::{
    CodeMetrics, GreenVerified, HarnessError, RedVerified, Refactored, SpecLocked, TddAuditSummary,
    TddSession, TestExecutionResult, TestRunSnapshot, TestRunStatus,
};

fn make_spec_test_records(spec: &SpecDocument) -> Result<Vec<TestCaseRecord>, SpecAuditError> {
    let items = [
        (
            "test_account_length_boundaries",
            "SPEC-ACC-01",
            &[
                BoundaryCase::EmptyInput,
                BoundaryCase::ExactMinimum,
                BoundaryCase::OverflowOrExceeded,
                BoundaryCase::MultiByteUtf8,
            ][..],
            ExpectedOutcome::Reject,
            3,
        ),
        (
            "test_account_prefix_utf8_safety",
            "SPEC-ACC-02",
            &[
                BoundaryCase::MultiByteUtf8,
                BoundaryCase::InvalidCharacterSet,
            ][..],
            ExpectedOutcome::Reject,
            2,
        ),
        (
            "test_account_ascii_digits_only",
            "SPEC-ACC-03",
            &[
                BoundaryCase::InvalidCharacterSet,
                BoundaryCase::ExactMaximum,
            ][..],
            ExpectedOutcome::Reject,
            2,
        ),
        (
            "test_transfer_distinct_accounts",
            "SPEC-TX-01",
            &[BoundaryCase::DuplicateIdentity][..],
            ExpectedOutcome::Reject,
            1,
        ),
        (
            "test_transfer_amount_bounds",
            "SPEC-TX-02",
            &[
                BoundaryCase::ExactMinimum,
                BoundaryCase::ExactMaximum,
                BoundaryCase::OverflowOrExceeded,
            ][..],
            ExpectedOutcome::Reject,
            3,
        ),
    ];

    let mut out = Vec::with_capacity(items.len());
    for (name, id_str, bounds, outcome, asserts) in items {
        let req_id = RequirementId::parse(id_str)?;
        if spec.get(&req_id).is_none() {
            return Err(SpecAuditError::UnknownRequirementReference {
                test_name: name.to_string(),
                req_id: id_str.to_string(),
            });
        }
        out.push(TestCaseRecord::new(name, req_id, bounds, outcome, asserts)?);
    }
    Ok(out)
}

/// Thực thi trọn vẹn đường ống SDD -> Typestate TDD -> BankTransactionValidator -> Mutation Audit.
pub fn run_demo() -> Result<(TddAuditSummary, MutationAuditReport), Box<dyn std::error::Error>> {
    let spec = build_bank_transfer_spec();
    let records = make_spec_test_records(&spec)?;

    let red_snapshot = TestRunSnapshot::new(vec![
        TestExecutionResult {
            test_name: "test_account_length_boundaries".to_string(),
            status: TestRunStatus::Failed,
            assertion_count: 3,
        },
        TestExecutionResult {
            test_name: "test_account_prefix_utf8_safety".to_string(),
            status: TestRunStatus::Failed,
            assertion_count: 2,
        },
        TestExecutionResult {
            test_name: "test_account_ascii_digits_only".to_string(),
            status: TestRunStatus::Failed,
            assertion_count: 2,
        },
        TestExecutionResult {
            test_name: "test_transfer_distinct_accounts".to_string(),
            status: TestRunStatus::Failed,
            assertion_count: 1,
        },
        TestExecutionResult {
            test_name: "test_transfer_amount_bounds".to_string(),
            status: TestRunStatus::Failed,
            assertion_count: 3,
        },
    ])?;

    let green_snapshot = TestRunSnapshot::new(vec![
        TestExecutionResult {
            test_name: "test_account_length_boundaries".to_string(),
            status: TestRunStatus::Passed,
            assertion_count: 3,
        },
        TestExecutionResult {
            test_name: "test_account_prefix_utf8_safety".to_string(),
            status: TestRunStatus::Passed,
            assertion_count: 2,
        },
        TestExecutionResult {
            test_name: "test_account_ascii_digits_only".to_string(),
            status: TestRunStatus::Passed,
            assertion_count: 2,
        },
        TestExecutionResult {
            test_name: "test_transfer_distinct_accounts".to_string(),
            status: TestRunStatus::Passed,
            assertion_count: 1,
        },
        TestExecutionResult {
            test_name: "test_transfer_amount_bounds".to_string(),
            status: TestRunStatus::Passed,
            assertion_count: 3,
        },
    ])?;

    let before = CodeMetrics {
        unwrap_count: 0,
        clone_count: 3,
        unsafe_count: 0,
        line_count: 95,
    };
    let after = CodeMetrics {
        unwrap_count: 0,
        clone_count: 0,
        unsafe_count: 0,
        line_count: 72,
    };

    let session_locked = TddSession::new(spec)?;
    let session_red = session_locked.verify_red_phase(records, &red_snapshot)?;
    let session_green = session_red.verify_green_phase(&green_snapshot)?;
    let session_refactored = session_green.verify_refactor_phase(before, after, &green_snapshot)?;
    let summary = session_refactored.summary();

    let validator = BankTransactionValidator::new(50_000_000);
    let conformance = run_spec_conformance_suite(&validator);
    if !conformance.is_compliant() {
        return Err("BankTransactionValidator không đạt chuẩn đặc tả".into());
    }

    let mutation_report = run_mutation_audit(50_000_000);
    Ok((summary, mutation_report))
}

fn main() {
    println!("=== CHƯƠNG 45: SPEC-DRIVEN DEVELOPMENT (SDD) & AI-ASSISTED TDD ===");
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let demo_result = run_demo();
    std::panic::set_hook(prev_hook);

    match demo_result {
        Ok((summary, mutation)) => {
            println!(
                "[1. SDD + Typestate TDD] Spec='{}' | Reqs={} | Tests={} | RedFails={} | Fingerprint={:#018x} | CloneDelta={}",
                summary.spec_title,
                summary.requirement_count,
                summary.test_count,
                summary.red_failures_observed,
                summary.locked_fingerprint,
                summary.clone_delta
            );

            let validator = BankTransactionValidator::new(50_000_000);
            let req_ok = TransferRequest {
                from_account: "VN11112222".to_string(),
                to_account: "VN33334444".to_string(),
                amount_cents: 15_000_000,
            };
            println!(
                "[2. BankTransactionValidator] Giao dịch hợp lệ: {:?} | Trùng tài khoản: {:?}",
                validator.validate_transfer(&req_ok),
                validator.validate_transfer(&TransferRequest {
                    from_account: "VN11112222".to_string(),
                    to_account: "VN11112222".to_string(),
                    amount_cents: 500_000,
                })
            );

            println!(
                "[3. Mutation Audit] SDD Spec Suite giết {}/{} dị bản ({:.1}%) vs Bộ test yếu giết {}/{} dị bản ({:.1}%)",
                mutation.killed_by_spec,
                mutation.total_mutants,
                mutation.spec_mutation_score_percent(),
                mutation.killed_by_weak,
                mutation.total_mutants,
                mutation.weak_mutation_score_percent()
            );
            for rec in &mutation.records {
                println!(
                    "   • {:<32} | SpecKilled={:<5} | WeakKilled={:<5} | Probes={:?}",
                    rec.mode.name(),
                    rec.killed_by_spec_suite,
                    rec.killed_by_weak_suite,
                    rec.triggered_probes
                );
            }
        }
        Err(err) => {
            eprintln!("[LỖI CHƯƠNG TRÌNH] {err}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_red_and_green_snapshots() -> (TestRunSnapshot, TestRunSnapshot) {
        let names = [
            ("test_account_length_boundaries", 3usize),
            ("test_account_prefix_utf8_safety", 2),
            ("test_account_ascii_digits_only", 2),
            ("test_transfer_distinct_accounts", 1),
            ("test_transfer_amount_bounds", 3),
        ];
        let red = TestRunSnapshot::new(
            names
                .iter()
                .map(|(n, c)| TestExecutionResult {
                    test_name: (*n).to_string(),
                    status: TestRunStatus::Failed,
                    assertion_count: *c,
                })
                .collect(),
        )
        .unwrap();
        let green = TestRunSnapshot::new(
            names
                .iter()
                .map(|(n, c)| TestExecutionResult {
                    test_name: (*n).to_string(),
                    status: TestRunStatus::Passed,
                    assertion_count: *c,
                })
                .collect(),
        )
        .unwrap();
        (red, green)
    }

    #[test]
    fn spec_requirement_id_rejects_empty_lowercase_and_whitespace() {
        assert!(RequirementId::parse("").is_err());
        assert!(RequirementId::parse("spec-01").is_err());
        assert!(RequirementId::parse("SPEC 01").is_err());
        assert!(RequirementId::parse("-SPEC01").is_err());
        assert_eq!(
            RequirementId::parse("  SPEC-ACC-01 ").unwrap().as_str(),
            "SPEC-ACC-01"
        );
    }

    #[test]
    fn spec_document_rejects_duplicate_requirement_ids() {
        let mut doc = SpecDocument::new("Test Spec");
        let r1 = SpecRequirement::new(
            "SPEC-01",
            "Title 1",
            "Invariant 1",
            SpecCategory::AccountFormat,
            &[BoundaryCase::EmptyInput],
        )
        .unwrap();
        let r2 = SpecRequirement::new(
            "SPEC-01",
            "Title 2",
            "Invariant 2",
            SpecCategory::DomainInvariant,
            &[BoundaryCase::ExactMaximum],
        )
        .unwrap();
        assert!(doc.add_requirement(r1).is_ok());
        assert_eq!(
            doc.add_requirement(r2),
            Err(SpecAuditError::DuplicateRequirementId(
                "SPEC-01".to_string()
            ))
        );
    }

    #[test]
    fn traceability_matrix_detects_unknown_requirement_and_missing_boundaries() {
        let spec = build_bank_transfer_spec();
        let mut matrix = TraceabilityMatrix::new(&spec);

        let bad_ref = TestCaseRecord::new(
            "test_ghost",
            RequirementId::parse("SPEC-999").unwrap(),
            &[BoundaryCase::EmptyInput],
            ExpectedOutcome::Reject,
            1,
        )
        .unwrap();
        assert!(matches!(
            matrix.register_test(bad_ref),
            Err(SpecAuditError::UnknownRequirementReference { .. })
        ));

        // Chỉ đăng ký 1 ca biên cho SPEC-ACC-01 -> thiếu MultiByteUtf8 & thiếu test cho 4 req khác
        let partial = TestCaseRecord::new(
            "test_acc_len_partial",
            RequirementId::parse("SPEC-ACC-01").unwrap(),
            &[BoundaryCase::EmptyInput],
            ExpectedOutcome::Reject,
            1,
        )
        .unwrap();
        matrix.register_test(partial).unwrap();
        let report = matrix.audit();
        assert!(!report.is_complete());
        assert_eq!(report.total_requirements, 5);
        assert_eq!(report.covered_requirements, 0);
        assert_eq!(report.gaps.len(), 5);
        assert!(
            report.gaps[0]
                .missing_boundaries
                .contains(&BoundaryCase::MultiByteUtf8)
        );
    }

    #[test]
    fn traceability_matrix_flags_missing_negative_test_on_rejection_boundary() {
        let mut doc = SpecDocument::new("Negative Check");
        doc.add_requirement(
            SpecRequirement::new(
                "SPEC-NEG-01",
                "Overflow",
                "Must reject overflow",
                SpecCategory::BoundaryCondition,
                &[BoundaryCase::OverflowOrExceeded],
            )
            .unwrap(),
        )
        .unwrap();

        let mut matrix = TraceabilityMatrix::new(&doc);
        // Che ca biên Overflow nhưng ExpectedOutcome lại ghi Pass -> thiếu test phủ định!
        matrix
            .register_test(
                TestCaseRecord::new(
                    "test_wrong_outcome",
                    RequirementId::parse("SPEC-NEG-01").unwrap(),
                    &[BoundaryCase::OverflowOrExceeded],
                    ExpectedOutcome::Pass,
                    1,
                )
                .unwrap(),
            )
            .unwrap();

        let report = matrix.audit();
        assert!(!report.is_complete());
        assert!(report.gaps[0].missing_rejection_test);
    }

    #[test]
    fn tdd_session_rejects_empty_spec_and_tautological_zero_assertion_test() {
        let empty = SpecDocument::new("Empty");
        assert_eq!(TddSession::new(empty).unwrap_err(), HarnessError::EmptySpec);

        let spec = build_bank_transfer_spec();
        let mut records = make_spec_test_records(&spec).unwrap();
        records[0] = TestCaseRecord::new(
            "test_empty_assert",
            RequirementId::parse("SPEC-ACC-01").unwrap(),
            &[
                BoundaryCase::EmptyInput,
                BoundaryCase::ExactMinimum,
                BoundaryCase::OverflowOrExceeded,
                BoundaryCase::MultiByteUtf8,
            ],
            ExpectedOutcome::Reject,
            0,
        )
        .unwrap();
        let (red, _) = sample_red_and_green_snapshots();
        let err = TddSession::new(spec)
            .unwrap()
            .verify_red_phase(records, &red)
            .unwrap_err();
        assert_eq!(
            err,
            HarnessError::TautologicalZeroAssertions {
                test_name: "test_empty_assert".to_string()
            }
        );
    }

    #[test]
    fn tdd_red_phase_rejects_all_passing_snapshot() {
        let spec = build_bank_transfer_spec();
        let records = make_spec_test_records(&spec).unwrap();
        let (_, green_only) = sample_red_and_green_snapshots();

        let err = TddSession::new(spec)
            .unwrap()
            .verify_red_phase(records, &green_only)
            .unwrap_err();
        assert_eq!(err, HarnessError::NoFailingTestInRedPhase);
    }

    #[test]
    fn tdd_green_phase_detects_ai_deleting_or_weakening_tests_via_fingerprint() {
        let spec = build_bank_transfer_spec();
        let records = make_spec_test_records(&spec).unwrap();
        let (red, _) = sample_red_and_green_snapshots();
        let red_session = TddSession::new(spec)
            .unwrap()
            .verify_red_phase(records, &red)
            .unwrap();

        // AI xóa bớt 1 assertion trong `test_account_length_boundaries` (3 -> 1) để dễ pass!
        let tampered = TestRunSnapshot::new(vec![
            TestExecutionResult {
                test_name: "test_account_length_boundaries".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 1,
            },
            TestExecutionResult {
                test_name: "test_account_prefix_utf8_safety".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 2,
            },
            TestExecutionResult {
                test_name: "test_account_ascii_digits_only".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 2,
            },
            TestExecutionResult {
                test_name: "test_transfer_distinct_accounts".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 1,
            },
            TestExecutionResult {
                test_name: "test_transfer_amount_bounds".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 3,
            },
        ])
        .unwrap();

        let err = red_session.verify_green_phase(&tampered).unwrap_err();
        assert!(matches!(err, HarnessError::TestTamperedInGreenPhase { .. }));
    }

    #[test]
    fn tdd_green_phase_rejects_ignored_test_cheat() {
        let spec = build_bank_transfer_spec();
        let records = make_spec_test_records(&spec).unwrap();
        let (red, _) = sample_red_and_green_snapshots();
        let red_session = TddSession::new(spec)
            .unwrap()
            .verify_red_phase(records, &red)
            .unwrap();

        let ignored_run = TestRunSnapshot::new(vec![
            TestExecutionResult {
                test_name: "test_account_length_boundaries".to_string(),
                status: TestRunStatus::Ignored,
                assertion_count: 3,
            },
            TestExecutionResult {
                test_name: "test_account_prefix_utf8_safety".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 2,
            },
            TestExecutionResult {
                test_name: "test_account_ascii_digits_only".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 2,
            },
            TestExecutionResult {
                test_name: "test_transfer_distinct_accounts".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 1,
            },
            TestExecutionResult {
                test_name: "test_transfer_amount_bounds".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 3,
            },
        ])
        .unwrap();

        let err = red_session.verify_green_phase(&ignored_run).unwrap_err();
        assert_eq!(
            err,
            HarnessError::IgnoredTestInSuite {
                test_name: "test_account_length_boundaries".to_string()
            }
        );
    }

    #[test]
    fn tdd_refactor_phase_rejects_quality_regression_and_broken_tests() {
        let spec = build_bank_transfer_spec();
        let records = make_spec_test_records(&spec).unwrap();
        let (red, green) = sample_red_and_green_snapshots();
        let green_session = TddSession::new(spec)
            .unwrap()
            .verify_red_phase(records, &red)
            .unwrap()
            .verify_green_phase(&green)
            .unwrap();

        let before = CodeMetrics {
            unwrap_count: 0,
            clone_count: 1,
            unsafe_count: 0,
            line_count: 80,
        };
        let bad_after = CodeMetrics {
            unwrap_count: 2,
            clone_count: 1,
            unsafe_count: 0,
            line_count: 75,
        };
        let err = green_session
            .verify_refactor_phase(before, bad_after, &green)
            .unwrap_err();
        assert!(matches!(
            err,
            HarnessError::RefactorQualityRegression { .. }
        ));
    }

    #[test]
    fn tdd_full_typestate_lifecycle_produces_deterministic_summary() {
        let (s1, _) = run_demo().unwrap();
        let (s2, _) = run_demo().unwrap();
        assert_eq!(s1, s2);
        assert_eq!(s1.requirement_count, 5);
        assert_eq!(s1.test_count, 5);
        assert_eq!(s1.red_failures_observed, 5);
        assert_eq!(s1.clone_delta, -3);
        assert_eq!(s1.unwrap_delta, 0);
    }

    #[test]
    fn bank_validator_accepts_valid_account_format() {
        let validator = BankTransactionValidator::new(50_000_000);
        assert!(validator.validate_account_format("VN12345678").is_ok());
        assert!(validator.validate_account_format("VN00000000").is_ok());
    }

    #[test]
    fn bank_validator_rejects_empty_short_and_long_account_lengths() {
        let validator = BankTransactionValidator::new(50_000_000);
        assert_eq!(
            validator.validate_account_format(""),
            Err(ValidationError::InvalidAccountLength {
                expected: 10,
                actual: 0
            })
        );
        assert_eq!(
            validator.validate_account_format("VN123"),
            Err(ValidationError::InvalidAccountLength {
                expected: 10,
                actual: 5
            })
        );
        assert_eq!(
            validator.validate_account_format("VN12345678999"),
            Err(ValidationError::InvalidAccountLength {
                expected: 10,
                actual: 13
            })
        );
    }

    #[test]
    fn bank_validator_rejects_invalid_prefix_without_panicking_on_utf8() {
        let validator = BankTransactionValidator::new(50_000_000);
        assert_eq!(
            validator.validate_account_format("US12345678"),
            Err(ValidationError::InvalidAccountPrefix("US".to_string()))
        );
        assert_eq!(
            validator.validate_account_format("ệN12345678"),
            Err(ValidationError::InvalidAccountPrefix("ệN".to_string()))
        );
        // 10 byte UTF-8 nhưng chỉ 4 ký tự Unicode -> báo lỗi độ dài
        assert_eq!(
            validator.validate_account_format("ệệệA"),
            Err(ValidationError::InvalidAccountLength {
                expected: 10,
                actual: 4
            })
        );
    }

    #[test]
    fn bank_validator_rejects_non_ascii_and_unicode_digits() {
        let validator = BankTransactionValidator::new(50_000_000);
        assert_eq!(
            validator.validate_account_format("VN1234ABCD"),
            Err(ValidationError::InvalidAccountDigits)
        );
        // Chữ số Ả Rập '١' và chữ số fullwidth '２' phải bị chặn bởi is_ascii_digit()
        assert_eq!(
            validator.validate_account_format("VN1234567١"),
            Err(ValidationError::InvalidAccountDigits)
        );
        assert_eq!(
            validator.validate_account_format("VN1234567２"),
            Err(ValidationError::InvalidAccountDigits)
        );
    }

    #[test]
    fn bank_validator_enforces_distinct_accounts_zero_and_exact_limit_boundaries() {
        let validator = BankTransactionValidator::new(10_000_000);
        let same = TransferRequest {
            from_account: "VN12345678".to_string(),
            to_account: "VN12345678".to_string(),
            amount_cents: 1_000,
        };
        assert_eq!(
            validator.validate_transfer(&same),
            Err(ValidationError::SameSourceAndDestination)
        );

        let zero = TransferRequest {
            from_account: "VN12345678".to_string(),
            to_account: "VN87654321".to_string(),
            amount_cents: 0,
        };
        assert_eq!(
            validator.validate_transfer(&zero),
            Err(ValidationError::ZeroAmount)
        );

        let exact = TransferRequest {
            from_account: "VN12345678".to_string(),
            to_account: "VN87654321".to_string(),
            amount_cents: 10_000_000,
        };
        assert!(validator.validate_transfer(&exact).is_ok());

        let over_by_one = TransferRequest {
            from_account: "VN12345678".to_string(),
            to_account: "VN87654321".to_string(),
            amount_cents: 10_000_001,
        };
        assert_eq!(
            validator.validate_transfer(&over_by_one),
            Err(ValidationError::AmountExceedsLimit {
                limit: 10_000_000,
                requested: 10_000_001
            })
        );
    }

    #[test]
    fn bank_validator_error_precedence_checks_from_then_to_then_same_then_amount() {
        let validator = BankTransactionValidator::new(1_000);
        let invalid_both = TransferRequest {
            from_account: "BAD".to_string(),
            to_account: "BAD".to_string(),
            amount_cents: 0,
        };
        assert_eq!(
            validator.validate_transfer(&invalid_both),
            Err(ValidationError::InvalidAccountLength {
                expected: 10,
                actual: 3
            })
        );

        let same_with_zero = TransferRequest {
            from_account: "VN12345678".to_string(),
            to_account: "VN12345678".to_string(),
            amount_cents: 0,
        };
        assert_eq!(
            validator.validate_transfer(&same_with_zero),
            Err(ValidationError::SameSourceAndDestination)
        );
    }

    #[test]
    fn parsed_domain_newtypes_enforce_parse_dont_validate() {
        let acc = ValidatedAccount::parse("VN12345678").unwrap();
        assert_eq!(acc.as_str(), "VN12345678");
        assert!(ValidatedAccount::parse("US12345678").is_err());

        let amt = PositiveCents::parse(500, 1_000).unwrap();
        assert_eq!(amt.get(), 500);
        assert_eq!(
            PositiveCents::parse(0, 1_000),
            Err(ValidationError::ZeroAmount)
        );

        let req = TransferRequest {
            from_account: "VN11112222".to_string(),
            to_account: "VN33334444".to_string(),
            amount_cents: 750,
        };
        let validated = ValidatedTransfer::parse(&req, 1_000).unwrap();
        assert_eq!(validated.from_account().as_str(), "VN11112222");
        assert_eq!(validated.to_account().as_str(), "VN33334444");
        assert_eq!(validated.amount().get(), 750);
    }

    #[test]
    fn conformance_suite_passes_100_percent_on_reference_validator() {
        let validator = BankTransactionValidator::new(50_000_000);
        let report = run_spec_conformance_suite(&validator);
        assert!(report.is_compliant());
        assert_eq!(report.total_probes, 10);
        assert_eq!(report.passed_probes, 10);
    }

    #[test]
    fn mutation_audit_kills_all_six_ai_faults_while_weak_suite_misses_all_six() {
        let report = run_mutation_audit(50_000_000);
        assert_eq!(report.total_mutants, 6);
        assert_eq!(report.killed_by_spec, 6);
        assert_eq!(report.killed_by_weak, 0);
        assert!((report.spec_mutation_score_percent() - 100.0).abs() < f64::EPSILON);
        assert!((report.weak_mutation_score_percent() - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn unsafe_byte_prefix_mutant_panics_and_is_safely_caught_by_conformance_suite() {
        let mutant = SimulatedMutantValidator::new(50_000_000, AiFaultyMode::UnsafeBytePrefixSlice);
        let report = run_spec_conformance_suite(&mutant);
        assert!(!report.is_compliant());
        let panic_probe = report
            .failed_probes
            .iter()
            .find(|p| p.probe_name == "multibyte_prefix_no_panic")
            .unwrap();
        assert!(panic_probe.panicked);
    }

    #[test]
    fn off_by_one_and_unicode_digit_mutants_are_isolated_to_exact_probes() {
        let off_by_one =
            SimulatedMutantValidator::new(10_000, AiFaultyMode::OffByOneLimitStrictLess);
        let r1 = run_spec_conformance_suite(&off_by_one);
        assert_eq!(r1.failed_probes.len(), 1);
        assert_eq!(r1.failed_probes[0].probe_name, "exact_max_limit_accepted");

        let unicode_digit =
            SimulatedMutantValidator::new(10_000, AiFaultyMode::AllowsUnicodeDigits);
        let r2 = run_spec_conformance_suite(&unicode_digit);
        assert_eq!(r2.failed_probes.len(), 1);
        assert_eq!(
            r2.failed_probes[0].probe_name,
            "ascii_digits_only_rejects_unicode"
        );
    }

    #[test]
    fn test_run_snapshot_rejects_duplicates_and_deterministic_fingerprint_ignores_status() {
        let dup = TestRunSnapshot::new(vec![
            TestExecutionResult {
                test_name: "a".to_string(),
                status: TestRunStatus::Failed,
                assertion_count: 2,
            },
            TestExecutionResult {
                test_name: "a".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 2,
            },
        ]);
        assert!(matches!(
            dup,
            Err(HarnessError::DuplicateTestExecution { .. })
        ));

        let (red, green) = sample_red_and_green_snapshots();
        assert_eq!(red.suite_fingerprint(), green.suite_fingerprint());
        assert_eq!(red.failed_count(), 5);
        assert_eq!(green.passed_count(), 5);
    }

    #[test]
    fn tdd_session_rejects_missing_test_execution_and_assertion_count_mismatch() {
        let spec = build_bank_transfer_spec();
        let records = make_spec_test_records(&spec).unwrap();

        let missing_snapshot = TestRunSnapshot::new(vec![TestExecutionResult {
            test_name: "test_account_length_boundaries".to_string(),
            status: TestRunStatus::Failed,
            assertion_count: 3,
        }])
        .unwrap();
        let err_missing = TddSession::new(spec.clone())
            .unwrap()
            .verify_red_phase(records.clone(), &missing_snapshot)
            .unwrap_err();
        assert!(matches!(
            err_missing,
            HarnessError::MissingTestExecution { .. }
        ));

        let mismatch_snapshot = TestRunSnapshot::new(vec![
            TestExecutionResult {
                test_name: "test_account_length_boundaries".to_string(),
                status: TestRunStatus::Failed,
                assertion_count: 1,
            },
            TestExecutionResult {
                test_name: "test_account_prefix_utf8_safety".to_string(),
                status: TestRunStatus::Failed,
                assertion_count: 2,
            },
            TestExecutionResult {
                test_name: "test_account_ascii_digits_only".to_string(),
                status: TestRunStatus::Failed,
                assertion_count: 2,
            },
            TestExecutionResult {
                test_name: "test_transfer_distinct_accounts".to_string(),
                status: TestRunStatus::Failed,
                assertion_count: 1,
            },
            TestExecutionResult {
                test_name: "test_transfer_amount_bounds".to_string(),
                status: TestRunStatus::Failed,
                assertion_count: 3,
            },
        ])
        .unwrap();
        let err_mismatch = TddSession::new(spec)
            .unwrap()
            .verify_red_phase(records, &mismatch_snapshot)
            .unwrap_err();
        assert_eq!(
            err_mismatch,
            HarnessError::AssertionCountMismatch {
                test_name: "test_account_length_boundaries".to_string(),
                expected: 3,
                actual: 1
            }
        );
    }

    #[test]
    fn tdd_refactor_phase_detects_tampering_broken_tests_and_clone_regression() {
        let spec = build_bank_transfer_spec();
        let records = make_spec_test_records(&spec).unwrap();
        let (red, green) = sample_red_and_green_snapshots();

        let green_session_1 = TddSession::new(spec.clone())
            .unwrap()
            .verify_red_phase(records.clone(), &red)
            .unwrap()
            .verify_green_phase(&green)
            .unwrap();

        let mut broken_results = vec![
            TestExecutionResult {
                test_name: "test_account_length_boundaries".to_string(),
                status: TestRunStatus::Failed,
                assertion_count: 3,
            },
            TestExecutionResult {
                test_name: "test_account_prefix_utf8_safety".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 2,
            },
            TestExecutionResult {
                test_name: "test_account_ascii_digits_only".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 2,
            },
            TestExecutionResult {
                test_name: "test_transfer_distinct_accounts".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 1,
            },
            TestExecutionResult {
                test_name: "test_transfer_amount_bounds".to_string(),
                status: TestRunStatus::Passed,
                assertion_count: 3,
            },
        ];
        let broken_snapshot = TestRunSnapshot::new(broken_results.clone()).unwrap();
        let metrics = CodeMetrics::default();
        let err_broken = green_session_1
            .verify_refactor_phase(metrics, metrics, &broken_snapshot)
            .unwrap_err();
        assert_eq!(
            err_broken,
            HarnessError::RefactorBrokeTests { failed_count: 1 }
        );

        let green_session_2 = TddSession::new(spec)
            .unwrap()
            .verify_red_phase(records, &red)
            .unwrap()
            .verify_green_phase(&green)
            .unwrap();
        broken_results[0].status = TestRunStatus::Passed;
        broken_results[0].assertion_count = 2;
        let tampered_snapshot = TestRunSnapshot::new(broken_results).unwrap();
        let err_tamper = green_session_2
            .verify_refactor_phase(metrics, metrics, &tampered_snapshot)
            .unwrap_err();
        assert!(matches!(
            err_tamper,
            HarnessError::TestTamperedInRefactorPhase { .. }
        ));
    }

    #[test]
    fn validated_transfer_and_error_display_cover_rejections_and_messages() {
        let same_req = TransferRequest {
            from_account: "VN11112222".to_string(),
            to_account: "VN11112222".to_string(),
            amount_cents: 500,
        };
        assert_eq!(
            ValidatedTransfer::parse(&same_req, 1_000),
            Err(ValidationError::SameSourceAndDestination)
        );

        let over_req = TransferRequest {
            from_account: "VN11112222".to_string(),
            to_account: "VN33334444".to_string(),
            amount_cents: 2_000,
        };
        let err = ValidatedTransfer::parse(&over_req, 1_000).unwrap_err();
        assert_eq!(
            err,
            ValidationError::AmountExceedsLimit {
                limit: 1_000,
                requested: 2_000
            }
        );
        assert!(err.to_string().contains("2000 xu"));

        let spec_err = SpecAuditError::DuplicateRequirementId("SPEC-01".to_string());
        assert!(spec_err.to_string().contains("SPEC-01"));
        assert!(HarnessError::EmptySpec.to_string().contains("trống"));
    }
}
