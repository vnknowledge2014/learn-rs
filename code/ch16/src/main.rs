#![forbid(unsafe_code)]

//! Chương 16: Bộ lặp lười biếng & Đường ống Dữ liệu Công nghiệp (IoT Telemetry Pipeline).
//!
//! Minh họa đầy đủ kiến trúc Iterator thuần `std` theo Rust 2024:
//! - Ba chế độ duyệt: `.iter()` (`&T`), `.iter_mut()` (`&mut T`), `.into_iter()` (`T`).
//! - Bộ điều hợp lười biếng: `filter`, `map`, `filter_map`, `enumerate`, `take`, `scan`.
//! - Hàm tiêu thụ một lượt: `fold`, `try_fold`, `collect` (kể cả `Result<TelemetryLog, E>`),
//!   cùng các hàm ngắn mạch `find`, `any`, `all`.
//! - Tự cài đặt `Iterator`, `DoubleEndedIterator`, `ExactSizeIterator`, `FusedIterator`,
//!   `IntoIterator`, `FromIterator` và `Extend`.

pub mod telemetry {
    use std::fmt::{self, Display};

    /// Mức độ nghiêm trọng của cảnh báo nhiệt độ nhà máy.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Severity {
        Warning,
        Critical,
    }

    impl Display for Severity {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Warning => write!(f, "CẢNH BÁO"),
                Self::Critical => write!(f, "KHẨN CẤP"),
            }
        }
    }

    /// Lỗi phân tích và kiểm chứng bất biến của gói tin cảm biến.
    #[derive(Debug, Clone, PartialEq)]
    pub enum TelemetryError {
        EmptySensorId,
        EmptyZone,
        MalformedLine(String),
        InvalidNumber { field: &'static str, raw: String },
        InvalidStatus(String),
        NonFiniteReading { field: &'static str, value: f64 },
        BelowAbsoluteZero(f64),
        NegativePressure(f64),
    }

    impl Display for TelemetryError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptySensorId => write!(f, "mã cảm biến không được rỗng"),
                Self::EmptyZone => write!(f, "tên phân khu không được rỗng"),
                Self::MalformedLine(line) => write!(f, "dòng dữ liệu sai cấu trúc: '{line}'"),
                Self::InvalidNumber { field, raw } => {
                    write!(f, "trường '{field}' không phải số hợp lệ: '{raw}'")
                }
                Self::InvalidStatus(status) => {
                    write!(f, "trạng thái cảm biến không hợp lệ: '{status}'")
                }
                Self::NonFiniteReading { field, value } => {
                    write!(f, "chỉ số '{field}' không hữu hạn: {value}")
                }
                Self::BelowAbsoluteZero(temp) => {
                    write!(f, "nhiệt độ {temp}°C thấp hơn không tuyệt đối (-273.15°C)")
                }
                Self::NegativePressure(bar) => {
                    write!(f, "áp suất {bar} bar không được âm")
                }
            }
        }
    }

    impl std::error::Error for TelemetryError {}

    /// Bản ghi đo lường từ một cảm biến công nghiệp.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SensorRecord {
        pub sensor_id: String,
        pub zone: String,
        pub temp_c: f64,
        pub pressure_bar: f64,
        pub is_valid: bool,
    }

    impl SensorRecord {
        /// Nhiệt độ không tuyệt đối tính theo độ C.
        pub const ABSOLUTE_ZERO_C: f64 = -273.15;

        /// Khởi tạo bản ghi cảm biến có kiểm chứng bất biến.
        ///
        /// Nếu `is_valid == false` (gói báo lỗi phần cứng), các giá trị sentinel hữu hạn
        /// như `-999.0` vẫn được chấp nhận để phục vụ kiểm toán dữ liệu hỏng.
        pub fn new(
            sensor_id: impl Into<String>,
            zone: impl Into<String>,
            temp_c: f64,
            pressure_bar: f64,
            is_valid: bool,
        ) -> Result<Self, TelemetryError> {
            let id = sensor_id.into().trim().to_string();
            if id.is_empty() {
                return Err(TelemetryError::EmptySensorId);
            }
            let zone_clean = zone.into().trim().to_string();
            if zone_clean.is_empty() {
                return Err(TelemetryError::EmptyZone);
            }
            if !temp_c.is_finite() {
                return Err(TelemetryError::NonFiniteReading {
                    field: "temp_c",
                    value: temp_c,
                });
            }
            if !pressure_bar.is_finite() {
                return Err(TelemetryError::NonFiniteReading {
                    field: "pressure_bar",
                    value: pressure_bar,
                });
            }
            if is_valid {
                if temp_c < Self::ABSOLUTE_ZERO_C {
                    return Err(TelemetryError::BelowAbsoluteZero(temp_c));
                }
                if pressure_bar < 0.0 {
                    return Err(TelemetryError::NegativePressure(pressure_bar));
                }
            }
            Ok(Self {
                sensor_id: id,
                zone: zone_clean,
                temp_c,
                pressure_bar,
                is_valid,
            })
        }
    }

    /// Cảnh báo quá nhiệt sinh ra từ đường ống `enumerate().filter_map()`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct DangerAlert {
        pub position: usize,
        pub sensor_id: String,
        pub zone: String,
        pub temp_c: f64,
        pub severity: Severity,
        pub content: String,
    }

    /// Thống kê tổng hợp trong một lượt duyệt duy nhất bằng `.fold()`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct BatchSummary {
        pub valid_count: usize,
        pub total_temp_c: f64,
        pub mean_temp_c: f64,
        pub min_temp_c: f64,
        pub max_temp_c: f64,
        pub max_pressure_bar: f64,
    }

    /// Nhật ký các bản ghi cảm biến hỗ trợ đủ cả ba chế độ `IntoIterator`,
    /// cùng với `FromIterator` và `Extend`.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct TelemetryLog {
        records: Vec<SensorRecord>,
    }

    impl TelemetryLog {
        /// Tạo nhật ký rỗng.
        pub fn new() -> Self {
            Self {
                records: Vec::new(),
            }
        }

        /// Tạo nhật ký cấp phát sẵn sức chứa để tránh tái cấp phát Heap.
        pub fn with_capacity(capacity: usize) -> Self {
            Self {
                records: Vec::with_capacity(capacity),
            }
        }

        /// Thêm một bản ghi vào cuối nhật ký.
        pub fn push(&mut self, record: SensorRecord) {
            self.records.push(record);
        }

        /// Số lượng bản ghi hiện có.
        pub fn len(&self) -> usize {
            self.records.len()
        }

        /// Kiểm tra nhật ký có rỗng hay không.
        pub fn is_empty(&self) -> bool {
            self.records.is_empty()
        }

        /// Trả về lát cắt bất biến để chạy mọi đường ống mượn đọc.
        pub fn as_slice(&self) -> &[SensorRecord] {
            &self.records
        }

        /// Trả về lát cắt khả biến để hiệu chỉnh tại chỗ.
        pub fn as_mut_slice(&mut self) -> &mut [SensorRecord] {
            &mut self.records
        }

        /// Tạo bộ lặp mượn đọc `&SensorRecord`.
        pub fn iter(&self) -> std::slice::Iter<'_, SensorRecord> {
            self.records.iter()
        }

        /// Tạo bộ lặp mượn sửa `&mut SensorRecord`.
        pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, SensorRecord> {
            self.records.iter_mut()
        }
    }

    impl IntoIterator for TelemetryLog {
        type Item = SensorRecord;
        type IntoIter = std::vec::IntoIter<SensorRecord>;

        fn into_iter(self) -> Self::IntoIter {
            self.records.into_iter()
        }
    }

    impl<'a> IntoIterator for &'a TelemetryLog {
        type Item = &'a SensorRecord;
        type IntoIter = std::slice::Iter<'a, SensorRecord>;

        fn into_iter(self) -> Self::IntoIter {
            self.records.iter()
        }
    }

    impl<'a> IntoIterator for &'a mut TelemetryLog {
        type Item = &'a mut SensorRecord;
        type IntoIter = std::slice::IterMut<'a, SensorRecord>;

        fn into_iter(self) -> Self::IntoIter {
            self.records.iter_mut()
        }
    }

    impl FromIterator<SensorRecord> for TelemetryLog {
        fn from_iter<I: IntoIterator<Item = SensorRecord>>(iter: I) -> Self {
            Self {
                records: iter.into_iter().collect(),
            }
        }
    }

    impl Extend<SensorRecord> for TelemetryLog {
        fn extend<I: IntoIterator<Item = SensorRecord>>(&mut self, iter: I) {
            self.records.extend(iter);
        }
    }
}

pub mod pipeline {
    use std::collections::BTreeMap;
    use std::iter::FusedIterator;
    use std::num::NonZeroUsize;

    use crate::telemetry::{
        BatchSummary, DangerAlert, SensorRecord, Severity, TelemetryError, TelemetryLog,
    };

    /// Phân tích một dòng cảm biến định dạng `ID | ZONE | TEMP_C | PRESSURE_BAR | OK|FAULT`.
    pub fn parse_sensor_line(line: &str) -> Result<SensorRecord, TelemetryError> {
        let mut parts = line.split('|').map(str::trim);
        let id = parts
            .next()
            .ok_or_else(|| TelemetryError::MalformedLine(line.to_string()))?;
        let zone = parts
            .next()
            .ok_or_else(|| TelemetryError::MalformedLine(line.to_string()))?;
        let temp_raw = parts
            .next()
            .ok_or_else(|| TelemetryError::MalformedLine(line.to_string()))?;
        let pressure_raw = parts
            .next()
            .ok_or_else(|| TelemetryError::MalformedLine(line.to_string()))?;
        let status_raw = parts
            .next()
            .ok_or_else(|| TelemetryError::MalformedLine(line.to_string()))?;
        if parts.next().is_some() {
            return Err(TelemetryError::MalformedLine(line.to_string()));
        }

        let temp_c = temp_raw
            .parse::<f64>()
            .map_err(|_| TelemetryError::InvalidNumber {
                field: "temp_c",
                raw: temp_raw.to_string(),
            })?;
        let pressure_bar =
            pressure_raw
                .parse::<f64>()
                .map_err(|_| TelemetryError::InvalidNumber {
                    field: "pressure_bar",
                    raw: pressure_raw.to_string(),
                })?;
        let is_valid = match status_raw {
            "OK" => true,
            "FAULT" => false,
            other => return Err(TelemetryError::InvalidStatus(other.to_string())),
        };

        SensorRecord::new(id, zone, temp_c, pressure_bar, is_valid)
    }

    /// Nạp khoan dung bằng `filter_map`: cứu mọi dòng hợp lệ, bỏ qua dòng hỏng.
    pub fn ingest_lenient<'a, I>(lines: I) -> TelemetryLog
    where
        I: IntoIterator<Item = &'a str>,
    {
        lines
            .into_iter()
            .filter_map(|line| parse_sensor_line(line).ok())
            .collect()
    }

    /// Nạp nghiêm ngặt kiểu Traversable (`collect::<Result<TelemetryLog, _>>()`):
    /// dừng ngay khi gặp dòng lỗi đầu tiên.
    pub fn ingest_strict<'a, I>(lines: I) -> Result<TelemetryLog, TelemetryError>
    where
        I: IntoIterator<Item = &'a str>,
    {
        lines.into_iter().map(parse_sensor_line).collect()
    }

    /// Hiệu chỉnh độ lệch nhiệt độ trực tiếp tại chỗ trên RAM bằng `.iter_mut()`,
    /// bỏ qua các cảm biến đang ở trạng thái hỏng (`!is_valid`).
    pub fn calibrate_valid_in_place(records: &mut [SensorRecord], offset_c: f64) -> usize {
        if !offset_c.is_finite() {
            return 0;
        }
        let mut calibrated = 0usize;
        records
            .iter_mut()
            .filter(|record| record.is_valid)
            .for_each(|record| {
                record.temp_c += offset_c;
                calibrated += 1;
            });
        calibrated
    }

    /// Trích xuất danh sách nhiệt độ an toàn (`<= max_safe_c`) bằng `.iter().filter().map()`.
    pub fn extract_safe_temps(records: &[SensorRecord], max_safe_c: f64) -> Vec<f64> {
        records
            .iter()
            .filter(|record| record.is_valid && record.temp_c <= max_safe_c)
            .map(|record| record.temp_c)
            .collect()
    }

    /// Tổng hợp toàn bộ thống kê cảm biến hợp lệ chỉ trong **1 lượt duyệt** qua `.fold()`,
    /// không cấp phát bất kỳ bộ đệm trung gian nào. Trả về `None` nếu không có bản ghi hợp lệ.
    pub fn summarize_valid_telemetry(records: &[SensorRecord]) -> Option<BatchSummary> {
        #[derive(Clone, Copy)]
        struct Acc {
            count: usize,
            sum_temp: f64,
            min_temp: f64,
            max_temp: f64,
            max_pressure: f64,
        }

        let acc = records.iter().filter(|record| record.is_valid).fold(
            None,
            |state: Option<Acc>, r| {
                Some(match state {
                    None => Acc {
                        count: 1,
                        sum_temp: r.temp_c,
                        min_temp: r.temp_c,
                        max_temp: r.temp_c,
                        max_pressure: r.pressure_bar,
                    },
                    Some(prev) => Acc {
                        count: prev.count + 1,
                        sum_temp: prev.sum_temp + r.temp_c,
                        min_temp: prev.min_temp.min(r.temp_c),
                        max_temp: prev.max_temp.max(r.temp_c),
                        max_pressure: prev.max_pressure.max(r.pressure_bar),
                    },
                })
            },
        )?;

        Some(BatchSummary {
            valid_count: acc.count,
            total_temp_c: acc.sum_temp,
            mean_temp_c: acc.sum_temp / (acc.count as f64),
            min_temp_c: acc.min_temp,
            max_temp_c: acc.max_temp,
            max_pressure_bar: acc.max_pressure,
        })
    }

    /// Phát hiện cảnh báo quá nhiệt kèm vị trí gốc (`1-based`) bằng `.enumerate().filter_map()`.
    pub fn detect_danger_alerts(
        records: &[SensorRecord],
        warn_c: f64,
        critical_c: f64,
    ) -> Vec<DangerAlert> {
        records
            .iter()
            .enumerate()
            .filter_map(|(index, record)| {
                if !record.is_valid || record.temp_c <= warn_c {
                    return None;
                }
                let severity = if record.temp_c >= critical_c {
                    Severity::Critical
                } else {
                    Severity::Warning
                };
                Some(DangerAlert {
                    position: index + 1,
                    sensor_id: record.sensor_id.clone(),
                    zone: record.zone.clone(),
                    temp_c: record.temp_c,
                    severity,
                    content: format!(
                        "Cảm biến [{}] tại {} vượt ngưỡng: {:.2}°C",
                        record.sensor_id, record.zone, record.temp_c
                    ),
                })
            })
            .collect()
    }

    /// Gom đỉnh nhiệt độ theo từng phân khu bằng `fold` kết hợp `BTreeMap::entry`.
    pub fn peak_temp_by_zone(records: &[SensorRecord]) -> BTreeMap<String, f64> {
        records
            .iter()
            .filter(|record| record.is_valid)
            .fold(BTreeMap::new(), |mut map, record| {
                map.entry(record.zone.clone())
                    .and_modify(|peak| {
                        if record.temp_c > *peak {
                            *peak = record.temp_c;
                        }
                    })
                    .or_insert(record.temp_c);
                map
            })
    }

    /// Tìm bản ghi quá nhiệt đầu tiên theo cơ chế ngắn mạch (`.find()` dừng ngay khi thấy).
    pub fn find_first_overheat(
        records: &[SensorRecord],
        threshold_c: f64,
    ) -> Option<(usize, &SensorRecord)> {
        records
            .iter()
            .enumerate()
            .find(|(_, record)| record.is_valid && record.temp_c > threshold_c)
    }

    /// Kiểm tra ngắn mạch toàn bộ cảm biến hợp lệ có áp suất trong ngưỡng an toàn hay không.
    pub fn all_valid_pressure_safe(records: &[SensorRecord], max_bar: f64) -> bool {
        records
            .iter()
            .filter(|record| record.is_valid)
            .all(|record| record.pressure_bar <= max_bar)
    }

    /// Kiểm tra ngắn mạch xem có cảm biến hỏng nào trong lô hay không.
    pub fn any_faulty_sensor(records: &[SensorRecord]) -> bool {
        records.iter().any(|record| !record.is_valid)
    }

    /// Cộng tổng số nguyên với `try_fold` + `checked_add`, dừng ngay nếu tràn số.
    pub fn sum_checked_millic<I>(values: I) -> Option<i64>
    where
        I: IntoIterator<Item = i64>,
    {
        values
            .into_iter()
            .try_fold(0i64, |acc, val| acc.checked_add(val))
    }

    /// Thu hồi toàn bộ `sensor_id` bằng `.into_iter()` — di chuyển sở hữu `String` không `.clone()`.
    pub fn reclaim_sensor_ids(log: TelemetryLog) -> Vec<String> {
        log.into_iter().map(|record| record.sensor_id).collect()
    }

    /// Bộ lặp lấy mẫu cách quãng tự cài đặt hoàn chỉnh: `Iterator`, `DoubleEndedIterator`,
    /// `ExactSizeIterator` và `FusedIterator`.
    #[derive(Debug, Clone)]
    pub struct StridedWindow<'a, T> {
        slice: &'a [T],
        step: NonZeroUsize,
    }

    impl<'a, T> StridedWindow<'a, T> {
        /// Tạo bộ lấy mẫu bắt đầu từ phần tử `0`, bước nhảy `step` (>= 1).
        pub fn new(slice: &'a [T], step: NonZeroUsize) -> Self {
            Self { slice, step }
        }
    }

    impl<'a, T> Iterator for StridedWindow<'a, T> {
        type Item = &'a T;

        fn next(&mut self) -> Option<Self::Item> {
            let item = self.slice.first()?;
            let advance = self.step.get().min(self.slice.len());
            self.slice = &self.slice[advance..];
            Some(item)
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            let remaining = self.len();
            (remaining, Some(remaining))
        }
    }

    impl<'a, T> DoubleEndedIterator for StridedWindow<'a, T> {
        fn next_back(&mut self) -> Option<Self::Item> {
            if self.slice.is_empty() {
                return None;
            }
            let step = self.step.get();
            let last_idx = ((self.slice.len() - 1) / step) * step;
            let item = &self.slice[last_idx];
            self.slice = &self.slice[..last_idx];
            Some(item)
        }
    }

    impl<'a, T> ExactSizeIterator for StridedWindow<'a, T> {
        fn len(&self) -> usize {
            if self.slice.is_empty() {
                0
            } else {
                (self.slice.len() - 1) / self.step + 1
            }
        }
    }

    impl<'a, T> FusedIterator for StridedWindow<'a, T> {}

    /// Bộ điều hợp lười biếng tự viết: lọc và cộng dồn trung bình trượt trên bất kỳ
    /// `Iterator<Item = f64>` nào mà không cần cấp phát `Vec` trung gian.
    #[derive(Debug, Clone)]
    pub struct RunningMean<I> {
        inner: I,
        count: usize,
        sum: f64,
    }

    impl<I> RunningMean<I> {
        /// Bọc một iterator đầu vào để sinh luồng trung bình tích lũy lười biếng.
        pub fn new(inner: I) -> Self {
            Self {
                inner,
                count: 0,
                sum: 0.0,
            }
        }
    }

    impl<I> Iterator for RunningMean<I>
    where
        I: Iterator<Item = f64>,
    {
        type Item = f64;

        fn next(&mut self) -> Option<Self::Item> {
            let value = self.inner.next()?;
            self.count += 1;
            self.sum += value;
            Some(self.sum / (self.count as f64))
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }

    impl<I> FusedIterator for RunningMean<I> where I: FusedIterator<Item = f64> {}
}

pub use pipeline::*;
pub use telemetry::*;

fn sample_raw_lines() -> Vec<&'static str> {
    vec![
        "CB-LO-01 | Lò Nung A | 85.5  | 3.2 | OK",
        "CB-LO-02 | Lò Nung A | -999.0| 0.0 | FAULT",
        "DÒNG_NHIỄU_KHÔNG_HỢP_LỆ",
        "CB-LO-03 | Lò Nung B | 125.0 | 4.8 | OK",
        "CB-LO-04 | Kho Lạnh  | 72.0  | 2.9 | OK",
        "CB-LO-05 | Lò Nung B | 110.5 | 5.1 | OK",
    ]
}

fn main() {
    println!("============================================================");
    println!("   HỆ THỐNG XỬ LÝ DÒNG DỮ LIỆU CẢM BIẾN NHÀ MÁY (IOT FP)   ");
    println!("============================================================");

    let raw = sample_raw_lines();
    println!("Số dòng thô đầu vào: {} (bao gồm dòng hỏng)", raw.len());

    // 1. Nạp khoan dung bằng `filter_map`: bỏ dòng hỏng cấu trúc, giữ bản ghi đọc được
    let mut log = ingest_lenient(raw.iter().copied());
    println!(
        "\n1. Nạp khoan dung (filter_map): {} bản ghi hợp cú pháp / {} dòng thô",
        log.len(),
        raw.len()
    );

    // 2. Dùng `.iter_mut()` bù trừ sai số -0.5°C trực tiếp trên RAM
    let calibrated = calibrate_valid_in_place(log.as_mut_slice(), -0.5);
    println!("2. Hiệu chỉnh tại chỗ (.iter_mut()): đã hiệu chuẩn {calibrated} cảm biến hợp lệ.");

    // 3. Dùng `.iter().filter().map().collect()` trích xuất nhiệt độ an toàn (<= 100°C)
    let safe_temps = extract_safe_temps(log.as_slice(), 100.0);
    println!("3. Nhiệt độ an toàn (<= 100°C): {safe_temps:?}");

    // 4. Dùng `.fold()` tổng hợp 5 chỉ số trong một lượt duyệt duy nhất
    if let Some(summary) = summarize_valid_telemetry(log.as_slice()) {
        println!(
            "4. Thống kê 1 lượt (.fold()): count={}, mean={:.2}°C, min={:.2}°C, max={:.2}°C, p_max={:.1} bar",
            summary.valid_count,
            summary.mean_temp_c,
            summary.min_temp_c,
            summary.max_temp_c,
            summary.max_pressure_bar
        );
    }

    // 5. Dùng `.enumerate().filter_map()` xuất danh sách cảnh báo kèm vị trí 1-based
    let alerts = detect_danger_alerts(log.as_slice(), 100.0, 120.0);
    println!("5. Cảnh báo quá nhiệt ({} mục):", alerts.len());
    for alert in &alerts {
        println!(
            "   [!] Vị trí #{}: {} (Mức: {})",
            alert.position, alert.content, alert.severity
        );
    }

    // 6. Đỉnh nhiệt độ theo phân khu qua `fold` + `BTreeMap::entry`
    let zone_peaks = peak_temp_by_zone(log.as_slice());
    println!("6. Đỉnh nhiệt độ theo phân khu: {zone_peaks:?}");

    // 7. Bộ lặp lười biếng tự cài đặt: StridedWindow & RunningMean
    let step = std::num::NonZeroUsize::new(2).unwrap();
    let sampled_ids: Vec<&str> = StridedWindow::new(log.as_slice(), step)
        .map(|r| r.sensor_id.as_str())
        .collect();
    let running_means: Vec<f64> =
        RunningMean::new(log.iter().filter(|r| r.is_valid).map(|r| r.temp_c)).collect();
    println!("7. Lấy mẫu bước 2: {sampled_ids:?} | Trung bình trượt: {running_means:?}");

    // 8. Dùng `.into_iter()` thu hồi quyền sở hữu `sensor_id` không cần `.clone()`
    let all_ids = reclaim_sensor_ids(log);
    println!("8. Thu hồi mã cảm biến (.into_iter()): {all_ids:?}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::num::NonZeroUsize;

    fn valid_record(id: &str, zone: &str, temp_c: f64, pressure_bar: f64) -> SensorRecord {
        SensorRecord::new(id, zone, temp_c, pressure_bar, true).unwrap()
    }

    #[test]
    fn test_01_sensor_record_constructor_validates_invariants() {
        assert_eq!(
            SensorRecord::new("  ", "Zone A", 25.0, 1.0, true),
            Err(TelemetryError::EmptySensorId)
        );
        assert_eq!(
            SensorRecord::new("S-1", "\t", 25.0, 1.0, true),
            Err(TelemetryError::EmptyZone)
        );
        assert!(SensorRecord::new("S-1", "Z", f64::NAN, 1.0, true).is_err());
        assert!(SensorRecord::new("S-1", "Z", 25.0, f64::INFINITY, true).is_err());
        assert_eq!(
            SensorRecord::new("S-1", "Z", -280.0, 1.0, true),
            Err(TelemetryError::BelowAbsoluteZero(-280.0))
        );
        assert_eq!(
            SensorRecord::new("S-1", "Z", 25.0, -0.5, true),
            Err(TelemetryError::NegativePressure(-0.5))
        );
        // Cảm biến FAULT vẫn cho phép lưu sentinel hữu hạn như -999.0
        assert!(SensorRecord::new("S-2", "Z", -999.0, 0.0, false).is_ok());
    }

    #[test]
    fn test_02_parse_sensor_line_accepts_valid_and_rejects_corrupt() {
        let rec = parse_sensor_line("  CB-01 | Lò 1 | 85.5 | 3.2 | OK ").unwrap();
        assert_eq!(rec.sensor_id, "CB-01");
        assert_eq!(rec.zone, "Lò 1");
        assert!((rec.temp_c - 85.5).abs() < 1e-9);
        assert!(rec.is_valid);

        let fault = parse_sensor_line("CB-02 | Lò 1 | -999.0 | 0.0 | FAULT").unwrap();
        assert!(!fault.is_valid);

        assert!(matches!(
            parse_sensor_line("CB-03 | thiếu_cột"),
            Err(TelemetryError::MalformedLine(_))
        ));
        assert!(matches!(
            parse_sensor_line("CB-03 | Z | abc | 1.0 | OK"),
            Err(TelemetryError::InvalidNumber {
                field: "temp_c",
                ..
            })
        ));
        assert!(matches!(
            parse_sensor_line("CB-03 | Z | 20.0 | 1.0 | UNKNOWN"),
            Err(TelemetryError::InvalidStatus(_))
        ));
        assert!(matches!(
            parse_sensor_line("CB-03 | Z | 20.0 | 1.0 | OK | EXTRA"),
            Err(TelemetryError::MalformedLine(_))
        ));
    }

    #[test]
    fn test_03_ingest_lenient_skips_bad_lines_into_telemetry_log() {
        let log = ingest_lenient(sample_raw_lines());
        assert_eq!(log.len(), 5);
        assert!(!log.is_empty());
        assert_eq!(log.as_slice()[0].sensor_id, "CB-LO-01");
        assert!(!log.as_slice()[1].is_valid);
    }

    #[test]
    fn test_04_ingest_strict_short_circuits_on_first_error() {
        let pulls = Cell::new(0usize);
        let lines = [
            "CB-01 | Z | 50.0 | 2.0 | OK",
            "DÒNG_HỎNG",
            "CB-03 | Z | 60.0 | 2.0 | OK",
        ];
        let tracked = lines.iter().copied().inspect(|_| {
            pulls.set(pulls.get() + 1);
        });
        let result = ingest_strict(tracked);
        assert!(result.is_err());
        assert_eq!(
            pulls.get(),
            2,
            "collect::<Result<_, _>>() phải dừng ngay ở phần tử lỗi thứ 2"
        );
    }

    #[test]
    fn test_05_ingest_strict_returns_ok_when_all_lines_valid() {
        let lines = [
            "CB-01 | Z1 | 50.0 | 2.0 | OK",
            "CB-02 | Z2 | 60.0 | 3.0 | OK",
        ];
        let log = ingest_strict(lines).unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log.as_slice()[1].zone, "Z2");
    }

    #[test]
    fn test_06_lazy_pipeline_executes_zero_steps_without_consumer() {
        let counter = Cell::new(0usize);
        let data = [10, 20, 30, 40];
        let pipeline = data
            .iter()
            .inspect(|_| counter.set(counter.get() + 1))
            .map(|x| x * 2)
            .filter(|x| *x > 20);

        assert_eq!(
            counter.get(),
            0,
            "Adapter lười biếng không được chạy trước khi gọi consumer"
        );
        let out: Vec<i32> = pipeline.take(2).collect();
        assert_eq!(out, vec![40, 60]);
        assert_eq!(
            counter.get(),
            3,
            "Chỉ kéo đúng 3 phần tử (10->bỏ, 20->40, 30->60) rồi dừng"
        );
    }

    #[test]
    fn test_07_calibrate_valid_in_place_leaves_fault_records_unchanged() {
        let mut log = ingest_lenient(sample_raw_lines());
        let count = calibrate_valid_in_place(log.as_mut_slice(), -0.5);
        assert_eq!(count, 4);
        assert!((log.as_slice()[0].temp_c - 85.0).abs() < 1e-9);
        assert!(
            (log.as_slice()[1].temp_c - (-999.0)).abs() < 1e-9,
            "Bản ghi hỏng không được hiệu chỉnh"
        );
        assert!((log.as_slice()[2].temp_c - 124.5).abs() < 1e-9);
        assert_eq!(calibrate_valid_in_place(log.as_mut_slice(), f64::NAN), 0);
    }

    #[test]
    fn test_08_extract_safe_temps_filters_valid_and_boundary() {
        let records = vec![
            valid_record("A", "Z", 100.0, 2.0), // Đúng biên <= 100.0
            valid_record("B", "Z", 100.1, 2.0), // Vượt ngưỡng
            SensorRecord::new("C", "Z", 50.0, 0.0, false).unwrap(), // Hỏng
            valid_record("D", "Z", -10.0, 1.0), // Âm nhưng hợp lệ
        ];
        assert_eq!(extract_safe_temps(&records, 100.0), vec![100.0, -10.0]);
    }

    #[test]
    fn test_09_summarize_valid_telemetry_single_pass_and_empty_case() {
        let records = vec![
            valid_record("A", "Z", 80.0, 2.0),
            SensorRecord::new("FAULT", "Z", -999.0, 99.0, false).unwrap(),
            valid_record("B", "Z", 120.0, 5.0),
            valid_record("C", "Z", 100.0, 3.5),
        ];
        let s = summarize_valid_telemetry(&records).unwrap();
        assert_eq!(s.valid_count, 3);
        assert!((s.total_temp_c - 300.0).abs() < 1e-9);
        assert!((s.mean_temp_c - 100.0).abs() < 1e-9);
        assert!((s.min_temp_c - 80.0).abs() < 1e-9);
        assert!((s.max_temp_c - 120.0).abs() < 1e-9);
        assert!((s.max_pressure_bar - 5.0).abs() < 1e-9);

        let all_fault = vec![SensorRecord::new("F", "Z", -999.0, 0.0, false).unwrap()];
        assert_eq!(summarize_valid_telemetry(&all_fault), None);
        assert_eq!(summarize_valid_telemetry(&[]), None);
    }

    #[test]
    fn test_10_detect_danger_alerts_preserves_original_one_based_positions() {
        let mut log = ingest_lenient(sample_raw_lines());
        calibrate_valid_in_place(log.as_mut_slice(), -0.5);
        let alerts = detect_danger_alerts(log.as_slice(), 100.0, 120.0);
        assert_eq!(alerts.len(), 2);
        assert_eq!(alerts[0].position, 3);
        assert_eq!(alerts[0].sensor_id, "CB-LO-03");
        assert_eq!(alerts[0].severity, Severity::Critical); // 124.5 >= 120.0
        assert_eq!(alerts[1].position, 5);
        assert_eq!(alerts[1].sensor_id, "CB-LO-05");
        assert_eq!(alerts[1].severity, Severity::Warning); // 110.0 < 120.0
    }

    #[test]
    fn test_11_peak_temp_by_zone_aggregates_deterministically() {
        let records = vec![
            valid_record("1", "Lò A", 70.0, 1.0),
            valid_record("2", "Lò B", 95.0, 2.0),
            valid_record("3", "Lò A", 88.5, 1.5),
            SensorRecord::new("4", "Lò A", 500.0, 0.0, false).unwrap(),
        ];
        let peaks = peak_temp_by_zone(&records);
        assert_eq!(peaks.len(), 2);
        assert_eq!(peaks.get("Lò A"), Some(&88.5));
        assert_eq!(peaks.get("Lò B"), Some(&95.0));
    }

    #[test]
    fn test_12_short_circuit_find_all_any_stop_early() {
        let records = vec![
            valid_record("S1", "Z", 50.0, 2.0),
            valid_record("S2", "Z", 105.0, 3.0),
            valid_record("S3", "Z", 130.0, 9.0),
        ];
        let first = find_first_overheat(&records, 100.0).unwrap();
        assert_eq!(first.0, 1);
        assert_eq!(first.1.sensor_id, "S2");
        assert!(!all_valid_pressure_safe(&records, 5.0));
        assert!(all_valid_pressure_safe(&records, 10.0));
        assert!(!any_faulty_sensor(&records));
    }

    #[test]
    fn test_13_sum_checked_millic_handles_overflow_without_panic() {
        assert_eq!(sum_checked_millic([100, 250, 50]), Some(400));
        assert_eq!(sum_checked_millic([]), Some(0));
        assert_eq!(sum_checked_millic([i64::MAX, 1, 2]), None);
    }

    #[test]
    fn test_14_reclaim_sensor_ids_consumes_log_and_moves_strings() {
        let log: TelemetryLog = [
            valid_record("ID-1", "Z", 20.0, 1.0),
            valid_record("ID-2", "Z", 21.0, 1.0),
        ]
        .into_iter()
        .collect();
        let ids = reclaim_sensor_ids(log);
        assert_eq!(ids, vec!["ID-1", "ID-2"]);
    }

    #[test]
    fn test_15_telemetry_log_supports_three_into_iter_modes_and_extend() {
        let mut log = TelemetryLog::with_capacity(3);
        log.push(valid_record("A", "Z", 10.0, 1.0));
        log.extend([valid_record("B", "Z", 20.0, 1.0)]);
        assert_eq!(log.len(), 2);

        // &mut TelemetryLog
        for rec in &mut log {
            rec.temp_c += 1.0;
        }
        // &TelemetryLog
        let temps: Vec<f64> = (&log).into_iter().map(|r| r.temp_c).collect();
        assert_eq!(temps, vec![11.0, 21.0]);

        // TelemetryLog (owned)
        let owned_zones: Vec<String> = log.into_iter().map(|r| r.zone).collect();
        assert_eq!(owned_zones, vec!["Z", "Z"]);
    }

    #[test]
    fn test_16_strided_window_forward_and_size_hint() {
        let data = [10, 20, 30, 40, 50];
        let step = NonZeroUsize::new(2).unwrap();
        let mut it = StridedWindow::new(&data, step);
        assert_eq!(it.len(), 3);
        assert_eq!(it.size_hint(), (3, Some(3)));
        assert_eq!(it.next(), Some(&10));
        assert_eq!(it.len(), 2);
        assert_eq!(it.collect::<Vec<_>>(), vec![&30, &50]);

        let empty: [i32; 0] = [];
        let mut empty_it = StridedWindow::new(&empty, step);
        assert_eq!(empty_it.len(), 0);
        assert_eq!(empty_it.next(), None);
    }

    #[test]
    fn test_17_strided_window_double_ended_and_mixed_ends() {
        let data = [10, 20, 30, 40, 50];
        let step = NonZeroUsize::new(2).unwrap();
        let rev_vals: Vec<i32> = StridedWindow::new(&data, step).rev().copied().collect();
        assert_eq!(rev_vals, vec![50, 30, 10]);

        // Kết hợp next() và next_back() xen kẽ phải nhất quán trên hai đầu
        let mut mixed = StridedWindow::new(&data, step);
        assert_eq!(mixed.next(), Some(&10));
        assert_eq!(mixed.next_back(), Some(&50));
        assert_eq!(mixed.len(), 1);
        assert_eq!(mixed.next(), Some(&30));
        assert_eq!(mixed.len(), 0);
        assert_eq!(mixed.next_back(), None);
    }

    #[test]
    fn test_18_strided_window_is_fused_iterator() {
        let data = [1, 2];
        let mut it = StridedWindow::new(&data, NonZeroUsize::new(3).unwrap());
        assert_eq!(it.next(), Some(&1));
        assert_eq!(it.next(), None);
        assert_eq!(it.next(), None);
        assert_eq!(it.next_back(), None);
    }

    #[test]
    fn test_19_running_mean_lazy_adapter_streams_without_vec_buffer() {
        let means: Vec<f64> = RunningMean::new([10.0, 20.0, 30.0, 40.0].into_iter()).collect();
        assert_eq!(RunningMean::new(std::iter::empty::<f64>()).next(), None);
        assert!((means[0] - 10.0).abs() < 1e-9);
        assert!((means[3] - 25.0).abs() < 1e-9);
    }

    #[test]
    fn test_20_running_mean_preserves_fused_guarantee() {
        let mut fused = RunningMean::new([2.0].into_iter());
        assert_eq!(fused.next(), Some(2.0));
        assert_eq!(fused.next(), None);
        assert_eq!(fused.next(), None);
    }

    #[test]
    fn test_21_severity_ordering_and_display() {
        assert!(Severity::Warning < Severity::Critical);
        assert_eq!(Severity::Warning.to_string(), "CẢNH BÁO");
        assert_eq!(Severity::Critical.to_string(), "KHẨN CẤP");
    }

    #[test]
    fn test_22_end_to_end_pipeline_matches_expected_workshop_report() {
        let mut log = ingest_lenient(sample_raw_lines());
        assert!(any_faulty_sensor(log.as_slice()));
        assert_eq!(calibrate_valid_in_place(log.as_mut_slice(), -0.5), 4);
        assert_eq!(extract_safe_temps(log.as_slice(), 100.0), vec![85.0, 71.5]);

        let summary = summarize_valid_telemetry(log.as_slice()).unwrap();
        assert_eq!(summary.valid_count, 4);
        assert!((summary.mean_temp_c - 97.75).abs() < 1e-9);
        assert!((summary.max_pressure_bar - 5.1).abs() < 1e-9);

        let peaks = peak_temp_by_zone(log.as_slice());
        assert_eq!(peaks.get("Lò Nung A").copied(), Some(85.0));
        assert_eq!(peaks.get("Lò Nung B").copied(), Some(124.5));
        assert_eq!(peaks.get("Kho Lạnh").copied(), Some(71.5));
    }
}
