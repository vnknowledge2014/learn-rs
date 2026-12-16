#![forbid(unsafe_code)]

//! Chương 12: Giao ước hành vi (`Traits`), Kiểu tổng quát (`Generics`),
//! Bố cục phân phối tĩnh vs động (`&T` vs `&dyn Trait`), Kiểu liên kết (`Associated Types`),
//! Quy tắc mồ côi & Newtype, Chuyển đổi kiểu (`From`/`TryFrom`), RAII `Drop`,
//! và Tổ chức cây mô-đun (`mod`, `pub`, `pub(crate)`, `pub(super)`, `use`).

/// Mô-đun 1: Giao ước hành vi (`Sensor`, `AlertFormatting`), Newtype bảo vệ miền
/// và các thiết bị đo lường với đóng gói trường nội bộ.
pub mod smart_devices {
    use std::fmt::{self, Display};

    /// Lỗi miền thiết bị và giải mã khung dữ liệu cảm biến.
    #[derive(Debug, Clone, PartialEq)]
    pub enum DeviceError {
        EmptyDeviceId,
        EmptyLocation,
        InvalidReading { metric: &'static str, value: f64 },
        InvalidThreshold(f64),
        MalformedFrame(String),
        BlankZoneName,
        ZeroCapacity,
    }

    impl Display for DeviceError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyDeviceId => write!(f, "mã thiết bị không được để trống"),
                Self::EmptyLocation => write!(f, "vị trí lắp đặt không được để trống"),
                Self::InvalidReading { metric, value } => {
                    write!(f, "chỉ số {metric} không hợp lệ: {value}")
                }
                Self::InvalidThreshold(th) => write!(f, "ngưỡng cảnh báo không hợp lệ: {th}"),
                Self::MalformedFrame(raw) => write!(f, "khung dữ liệu sai định dạng: '{raw}'"),
                Self::BlankZoneName => write!(f, "tên phân khu giám sát không được để trống"),
                Self::ZeroCapacity => write!(f, "dung lượng bộ đệm vòng phải lớn hơn 0"),
            }
        }
    }

    impl std::error::Error for DeviceError {}

    impl From<&str> for DeviceError {
        fn from(raw: &str) -> Self {
            Self::MalformedFrame(raw.to_string())
        }
    }

    /// Newtype bảo vệ bất biến mã thiết bị: không bao giờ rỗng hoặc chỉ chứa khoảng trắng.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct DeviceId(String);

    impl DeviceId {
        /// Truy xuất lát cắt chuỗi mã thiết bị.
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl TryFrom<&str> for DeviceId {
        type Error = DeviceError;

        fn try_from(value: &str) -> Result<Self, Self::Error> {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Err(DeviceError::EmptyDeviceId);
            }
            Ok(Self(trimmed.to_string()))
        }
    }

    impl TryFrom<String> for DeviceId {
        type Error = DeviceError;

        fn try_from(value: String) -> Result<Self, Self::Error> {
            Self::try_from(value.as_str())
        }
    }

    impl Display for DeviceId {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    /// Newtype nhiệt độ theo độ C, chặn mọi giá trị dưới không tuyệt đối (`-273.15°C`) và `NaN`.
    #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
    pub struct Celsius(pub f64);

    impl Celsius {
        /// Nhiệt độ không tuyệt đối theo thang Celsius.
        pub const ABSOLUTE_ZERO: f64 = -273.15;
    }

    impl TryFrom<f64> for Celsius {
        type Error = DeviceError;

        fn try_from(value: f64) -> Result<Self, Self::Error> {
            if !value.is_finite() || value < Self::ABSOLUTE_ZERO {
                return Err(DeviceError::InvalidReading {
                    metric: "celsius",
                    value,
                });
            }
            Ok(Self(value))
        }
    }

    impl Default for Celsius {
        fn default() -> Self {
            Self(22.0)
        }
    }

    impl Display for Celsius {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{:.2}°C", self.0)
        }
    }

    /// Newtype nồng độ khói/khí (`PPM >= 0`).
    #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
    pub struct Ppm(pub f64);

    impl TryFrom<f64> for Ppm {
        type Error = DeviceError;

        fn try_from(value: f64) -> Result<Self, Self::Error> {
            if !value.is_finite() || value < 0.0 {
                return Err(DeviceError::InvalidReading {
                    metric: "ppm",
                    value,
                });
            }
            Ok(Self(value))
        }
    }

    impl Default for Ppm {
        fn default() -> Self {
            Self(15.0)
        }
    }

    impl Display for Ppm {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{:.2} PPM", self.0)
        }
    }

    /// Newtype độ ẩm tương đối (`0.0% ..= 100.0%`).
    #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
    pub struct Humidity(pub f64);

    impl TryFrom<f64> for Humidity {
        type Error = DeviceError;

        fn try_from(value: f64) -> Result<Self, Self::Error> {
            if !value.is_finite() || !(0.0..=100.0).contains(&value) {
                return Err(DeviceError::InvalidReading {
                    metric: "humidity",
                    value,
                });
            }
            Ok(Self(value))
        }
    }

    impl Default for Humidity {
        fn default() -> Self {
            Self(55.0)
        }
    }

    impl Display for Humidity {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{:.1}%RH", self.0)
        }
    }

    /// Giao ước hành vi chung cho mọi cảm biến trong tòa nhà.
    /// Thiết kế tương thích `dyn Sensor` (object-safe / dyn-compatible) để dùng cho cả
    /// phân phối tĩnh `<T: Sensor>` lẫn phân phối động `&dyn Sensor` / `Box<dyn Sensor>`.
    pub trait Sensor: Display {
        /// Mã định danh duy nhất của cảm biến.
        fn id(&self) -> &DeviceId;

        /// Tên khu vực lắp đặt cảm biến.
        fn location(&self) -> &str;

        /// Giá trị đo hiện tại sau hiệu chuẩn.
        fn read_value(&self) -> f64;

        /// Đơn vị đo của cảm biến (`"°C"`, `"PPM"`, `"%RH"`).
        fn unit(&self) -> &str;

        /// Ngưỡng kích hoạt cảnh báo mặc định của thiết bị.
        fn threshold(&self) -> f64;

        /// Phương thức mặc định: đánh giá trạng thái vượt ngưỡng.
        fn is_alert(&self) -> bool {
            self.read_value() >= self.threshold()
        }

        /// Phương thức mặc định: nhãn ngắn gọn của trạng thái.
        fn status_badge(&self) -> &'static str {
            if self.is_alert() {
                "CẢNH BÁO"
            } else {
                "AN TOÀN"
            }
        }

        /// Phương thức mặc định: tóm tắt dòng trạng thái chuẩn hóa.
        fn report_line(&self) -> String {
            format!(
                "[{}] {} | {} = {:.2} {} (ngưỡng {:.2} {})",
                self.status_badge(),
                self.id(),
                self,
                self.read_value(),
                self.unit(),
                self.threshold(),
                self.unit()
            )
        }
    }

    /// Extension Trait + Blanket Implementation cho mọi kiểu cài đặt `Sensor` (kể cả `dyn Sensor` nhờ `+ ?Sized`).
    pub trait AlertFormatting {
        /// Sinh thông điệp cảnh báo hoặc ổn định thống nhất.
        fn alert_banner(&self) -> String;
    }

    impl<T: Sensor + ?Sized> AlertFormatting for T {
        fn alert_banner(&self) -> String {
            if self.is_alert() {
                format!(
                    "[CẢNH BÁO] {} tại {}: {:.2} {} >= {:.2} {}",
                    self.id(),
                    self.location(),
                    self.read_value(),
                    self.unit(),
                    self.threshold(),
                    self.unit()
                )
            } else {
                format!(
                    "[AN TOÀN] {} tại {}: {:.2} {} (< {:.2} {})",
                    self.id(),
                    self.location(),
                    self.read_value(),
                    self.unit(),
                    self.threshold(),
                    self.unit()
                )
            }
        }
    }

    /// Cảm biến nhiệt độ phòng với trường đóng gói riêng tư và độ lệch hiệu chuẩn `pub(crate)`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct TempSensor {
        id: DeviceId,
        location: String,
        celsius: Celsius,
        alert_limit: Celsius,
        pub(crate) calibration_offset: f64,
    }

    impl TempSensor {
        /// Khởi tạo cảm biến nhiệt độ hợp lệ qua Smart Constructor.
        pub fn new(
            id: DeviceId,
            location: impl Into<String>,
            celsius: Celsius,
            alert_limit: Celsius,
        ) -> Result<Self, DeviceError> {
            let loc = location.into();
            if loc.trim().is_empty() {
                return Err(DeviceError::EmptyLocation);
            }
            Ok(Self {
                id,
                location: loc.trim().to_string(),
                celsius,
                alert_limit,
                calibration_offset: 0.0,
            })
        }

        /// Đọc giá trị nhiệt độ thô trước khi cộng độ lệch hiệu chuẩn.
        pub fn raw_celsius(&self) -> Celsius {
            self.celsius
        }

        /// Đọc hệ số bù hiệu chuẩn hiện tại.
        pub fn calibration_offset(&self) -> f64 {
            self.calibration_offset
        }
    }

    impl Default for TempSensor {
        fn default() -> Self {
            Self {
                id: DeviceId("TEMP-DEFAULT".to_string()),
                location: "Phòng Kỹ Thuật".to_string(),
                celsius: Celsius::default(),
                alert_limit: Celsius(35.0),
                calibration_offset: 0.0,
            }
        }
    }

    impl Display for TempSensor {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "Cảm biến Nhiệt độ tại {}", self.location)
        }
    }

    impl Sensor for TempSensor {
        fn id(&self) -> &DeviceId {
            &self.id
        }

        fn location(&self) -> &str {
            &self.location
        }

        fn read_value(&self) -> f64 {
            self.celsius.0 + self.calibration_offset
        }

        fn unit(&self) -> &str {
            "°C"
        }

        fn threshold(&self) -> f64 {
            self.alert_limit.0
        }
    }

    /// Cảm biến khói báo cháy với hệ số khuếch đại `pub(crate)`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SmokeSensor {
        id: DeviceId,
        area: String,
        smoke_ppm: Ppm,
        alert_limit_ppm: Ppm,
        pub(crate) sensitivity_gain: f64,
    }

    impl SmokeSensor {
        /// Khởi tạo cảm biến khói hợp lệ.
        pub fn new(
            id: DeviceId,
            area: impl Into<String>,
            smoke_ppm: Ppm,
            alert_limit_ppm: Ppm,
        ) -> Result<Self, DeviceError> {
            let zone = area.into();
            if zone.trim().is_empty() {
                return Err(DeviceError::EmptyLocation);
            }
            Ok(Self {
                id,
                area: zone.trim().to_string(),
                smoke_ppm,
                alert_limit_ppm,
                sensitivity_gain: 1.0,
            })
        }

        /// Trả về hệ số khuếch đại độ nhạy hiện tại.
        pub fn sensitivity_gain(&self) -> f64 {
            self.sensitivity_gain
        }
    }

    impl Default for SmokeSensor {
        fn default() -> Self {
            Self {
                id: DeviceId("SMOKE-DEFAULT".to_string()),
                area: "Hành Lang Tầng 1".to_string(),
                smoke_ppm: Ppm::default(),
                alert_limit_ppm: Ppm(50.0),
                sensitivity_gain: 1.0,
            }
        }
    }

    impl Display for SmokeSensor {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "Cảm biến Khói tại {}", self.area)
        }
    }

    impl Sensor for SmokeSensor {
        fn id(&self) -> &DeviceId {
            &self.id
        }

        fn location(&self) -> &str {
            &self.area
        }

        fn read_value(&self) -> f64 {
            self.smoke_ppm.0 * self.sensitivity_gain
        }

        fn unit(&self) -> &str {
            "PPM"
        }

        fn threshold(&self) -> f64 {
            self.alert_limit_ppm.0
        }
    }

    /// Cảm biến độ ẩm dùng để kiểm tra ngưỡng ngưng tụ hơi nước phòng máy.
    #[derive(Debug, Clone, PartialEq)]
    pub struct HumiditySensor {
        id: DeviceId,
        zone: String,
        humidity: Humidity,
        alert_limit: Humidity,
    }

    impl HumiditySensor {
        /// Khởi tạo cảm biến độ ẩm hợp lệ.
        pub fn new(
            id: DeviceId,
            zone: impl Into<String>,
            humidity: Humidity,
            alert_limit: Humidity,
        ) -> Result<Self, DeviceError> {
            let trimmed = zone.into();
            if trimmed.trim().is_empty() {
                return Err(DeviceError::EmptyLocation);
            }
            Ok(Self {
                id,
                zone: trimmed.trim().to_string(),
                humidity,
                alert_limit,
            })
        }
    }

    impl Default for HumiditySensor {
        fn default() -> Self {
            Self {
                id: DeviceId("HUMID-DEFAULT".to_string()),
                zone: "Kho Linh Kiện".to_string(),
                humidity: Humidity::default(),
                alert_limit: Humidity(75.0),
            }
        }
    }

    impl Display for HumiditySensor {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "Cảm biến Độ ẩm tại {}", self.zone)
        }
    }

    impl Sensor for HumiditySensor {
        fn id(&self) -> &DeviceId {
            &self.id
        }

        fn location(&self) -> &str {
            &self.zone
        }

        fn read_value(&self) -> f64 {
            self.humidity.0
        }

        fn unit(&self) -> &str {
            "%RH"
        }

        fn threshold(&self) -> f64 {
            self.alert_limit.0
        }
    }

    /// Mẫu Newtype vượt qua Quy tắc mồ côi (Orphan Rule): bọc `Vec<String>` vào kiểu cục bộ
    /// để cài đặt trait chuẩn `std::fmt::Display`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SensorSummaryList(pub Vec<String>);

    impl Display for SensorSummaryList {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "[{}]", self.0.join(" | "))
        }
    }
}

/// Mô-đun 2: Chuyển đổi đơn vị (`From`/`TryFrom`), giải mã qua Kiểu liên kết (`TelemetryDecoder`),
/// hiệu chuẩn `pub(crate)` và bảo vệ nhật ký RAII bằng `Drop`.
pub mod calibration {
    use super::smart_devices::{Celsius, DeviceError, Ppm, SmokeSensor, TempSensor};

    /// Đơn vị nhiệt độ Kelvin (`>= 0.0`).
    #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
    pub struct Kelvin(pub f64);

    /// Đơn vị nhiệt độ Fahrenheit.
    #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
    pub struct Fahrenheit(pub f64);

    impl From<Celsius> for Kelvin {
        fn from(c: Celsius) -> Self {
            Self(c.0 + 273.15)
        }
    }

    impl From<Celsius> for Fahrenheit {
        fn from(c: Celsius) -> Self {
            Self(c.0 * 9.0 / 5.0 + 32.0)
        }
    }

    impl TryFrom<Kelvin> for Celsius {
        type Error = DeviceError;

        fn try_from(k: Kelvin) -> Result<Self, Self::Error> {
            if !k.0.is_finite() || k.0 < 0.0 {
                return Err(DeviceError::InvalidReading {
                    metric: "kelvin",
                    value: k.0,
                });
            }
            Self::try_from(k.0 - 273.15)
        }
    }

    /// Trait dùng Kiểu liên kết (`Associated Type`) để tách giao thức giải mã khỏi kiểu đích cụ thể.
    pub trait TelemetryDecoder {
        /// Kiểu dữ liệu mẫu đo sau khi giải mã thành công.
        type Sample;
        /// Kiểu lỗi trả về khi khung dữ liệu không hợp lệ.
        type Error;

        /// Tên giao thức giải mã.
        fn protocol_name(&self) -> &'static str;

        /// Giải mã một khung chuỗi thô thành mẫu đo có kiểu.
        fn decode(&self, raw: &str) -> Result<Self::Sample, Self::Error>;
    }

    /// Bộ giải mã khung `"TEMP:<số_thực>"` thành `Celsius`.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct TempFrameDecoder;

    impl TelemetryDecoder for TempFrameDecoder {
        type Sample = Celsius;
        type Error = DeviceError;

        fn protocol_name(&self) -> &'static str {
            "TEMP-ASCII-V1"
        }

        fn decode(&self, raw: &str) -> Result<Self::Sample, Self::Error> {
            let payload = raw
                .trim()
                .strip_prefix("TEMP:")
                .ok_or_else(|| DeviceError::from(raw))?;
            let val: f64 = payload.trim().parse().map_err(|_| DeviceError::from(raw))?;
            Celsius::try_from(val)
        }
    }

    /// Bộ giải mã khung `"PPM:<số_thực>"` thành `Ppm`.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct SmokeFrameDecoder;

    impl TelemetryDecoder for SmokeFrameDecoder {
        type Sample = Ppm;
        type Error = DeviceError;

        fn protocol_name(&self) -> &'static str {
            "PPM-ASCII-V1"
        }

        fn decode(&self, raw: &str) -> Result<Self::Sample, Self::Error> {
            let payload = raw
                .trim()
                .strip_prefix("PPM:")
                .ok_or_else(|| DeviceError::from(raw))?;
            let val: f64 = payload.trim().parse().map_err(|_| DeviceError::from(raw))?;
            Ppm::try_from(val)
        }
    }

    /// Hàm tổng quát giải mã hàng loạt khung dữ liệu bằng bất kỳ `D: TelemetryDecoder`.
    pub fn decode_batch<D>(decoder: &D, frames: &[&str]) -> Result<Vec<D::Sample>, D::Error>
    where
        D: TelemetryDecoder,
    {
        let mut out = Vec::with_capacity(frames.len());
        for &frame in frames {
            out.push(decoder.decode(frame)?);
        }
        Ok(out)
    }

    /// Hiệu chuẩn độ lệch cảm biến nhiệt độ nhờ trường `pub(crate) calibration_offset`.
    pub fn recalibrate_temp(sensor: &mut TempSensor, offset: f64) -> Result<(), DeviceError> {
        if !offset.is_finite() || !(-20.0..=20.0).contains(&offset) {
            return Err(DeviceError::InvalidReading {
                metric: "calibration_offset",
                value: offset,
            });
        }
        sensor.calibration_offset = offset;
        Ok(())
    }

    /// Hiệu chỉnh hệ số khuếch đại cảm biến khói nhờ trường `pub(crate) sensitivity_gain`.
    pub fn tune_smoke_gain(sensor: &mut SmokeSensor, gain: f64) -> Result<(), DeviceError> {
        if !gain.is_finite() || !(0.5..=2.0).contains(&gain) {
            return Err(DeviceError::InvalidReading {
                metric: "sensitivity_gain",
                value: gain,
            });
        }
        sensor.sensitivity_gain = gain;
        Ok(())
    }

    /// Bộ bảo vệ phiên hiệu chuẩn (RAII Guard) cài đặt `Drop`:
    /// luôn tự động ghi nhận kết thúc phiên vào nhật ký ngay cả khi hàm thoát sớm qua `?`.
    pub struct CalibrationSession<'a> {
        label: &'a str,
        audit_log: &'a mut Vec<String>,
    }

    impl<'a> CalibrationSession<'a> {
        /// Mở phiên hiệu chuẩn mới và ghi dấu `[BEGIN]`.
        pub fn begin(label: &'a str, audit_log: &'a mut Vec<String>) -> Self {
            audit_log.push(format!("[BEGIN] {label}"));
            Self { label, audit_log }
        }

        /// Ghi nhận một bước thao tác bên trong phiên.
        pub fn record(&mut self, entry: &str) {
            self.audit_log
                .push(format!("[STEP] {}: {entry}", self.label));
        }
    }

    impl Drop for CalibrationSession<'_> {
        fn drop(&mut self) {
            self.audit_log.push(format!("[END] {}", self.label));
        }
    }
}

/// Mô-đun 3: Trung tâm điều khiển hợp nhất phân phối tĩnh (`<T: Sensor>`),
/// phân phối động (`&dyn Sensor` / `Box<dyn Sensor>`), cài đặt có điều kiện và đo bố cục con trỏ.
pub mod control_center {
    use std::fmt::{self, Display};
    use std::mem::size_of;

    use super::smart_devices::{DeviceError, Sensor, SensorSummaryList, TempSensor};

    /// Ảnh chụp kết quả đánh giá một cảm biến tại một thời điểm.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MetricSnapshot {
        pub device_id: String,
        pub label: String,
        pub value: f64,
        pub unit: String,
        pub threshold: f64,
        pub alert: bool,
    }

    fn snapshot_with_threshold<T: Sensor + ?Sized>(sensor: &T, threshold: f64) -> MetricSnapshot {
        let value = sensor.read_value();
        MetricSnapshot {
            device_id: sensor.id().as_str().to_string(),
            label: sensor.to_string(),
            value,
            unit: sensor.unit().to_string(),
            threshold,
            alert: value >= threshold,
        }
    }

    /// Phân phối tĩnh (Monomorphization): trình biên dịch sinh mã máy riêng cho từng kiểu `T`.
    pub fn evaluate_static<T: Sensor>(sensor: &T) -> MetricSnapshot {
        snapshot_with_threshold(sensor, sensor.threshold())
    }

    /// Kiểm tra cảm biến với ngưỡng tùy chỉnh thông qua mệnh đề `where`.
    pub fn monitor_metrics<T>(
        sensor: &T,
        alert_threshold: f64,
    ) -> Result<MetricSnapshot, DeviceError>
    where
        T: Sensor,
    {
        if !alert_threshold.is_finite() {
            return Err(DeviceError::InvalidThreshold(alert_threshold));
        }
        Ok(snapshot_with_threshold(sensor, alert_threshold))
    }

    /// Đánh giá đồng thời hai cảm biến thuộc hai kiểu cụ thể khác nhau (`T` và `U`).
    pub fn evaluate_pair<T, U>(first: &T, second: &U) -> (MetricSnapshot, MetricSnapshot)
    where
        T: Sensor,
        U: Sensor,
    {
        (evaluate_static(first), evaluate_static(second))
    }

    /// Kết hợp tham số vòng đời `'a` và ràng buộc Trait (`T: Sensor + 'a`):
    /// chọn cảm biến có tỷ lệ áp lực sát/vượt ngưỡng cao hơn.
    pub fn highest_utilization_sensor<'a, T>(a: &'a T, b: &'a T) -> &'a T
    where
        T: Sensor + 'a,
    {
        let ratio = |s: &T| {
            let th = s.threshold();
            if th.abs() > f64::EPSILON {
                s.read_value() / th
            } else {
                s.read_value() - th
            }
        };
        if ratio(a) >= ratio(b) { a } else { b }
    }

    /// Phân phối động (`&dyn Sensor`): chỉ một hàm duy nhất nhận Fat Pointer `(data_ptr, vtable_ptr)`.
    pub fn evaluate_dynamic(sensor: &dyn Sensor) -> MetricSnapshot {
        snapshot_with_threshold(sensor, sensor.threshold())
    }

    /// Giá đỡ quản lý cảm biến dị chủng (`Vec<Box<dyn Sensor>>`) trong cùng một phân khu tòa nhà.
    pub struct BuildingRack {
        zone: String,
        sensors: Vec<Box<dyn Sensor>>,
    }

    impl BuildingRack {
        /// Khởi tạo giá đỡ cảm biến cho một phân khu hợp lệ.
        pub fn new(zone: impl Into<String>) -> Result<Self, DeviceError> {
            let name = zone.into();
            if name.trim().is_empty() {
                return Err(DeviceError::BlankZoneName);
            }
            Ok(Self {
                zone: name.trim().to_string(),
                sensors: Vec::new(),
            })
        }

        /// Tên phân khu đang quản lý.
        pub fn zone(&self) -> &str {
            &self.zone
        }

        /// Đăng ký thêm bất kỳ kiểu thiết bị nào cài đặt `Sensor`.
        pub fn register(&mut self, sensor: Box<dyn Sensor>) {
            self.sensors.push(sensor);
        }

        /// Số lượng cảm biến đang gắn trên giá đỡ.
        pub fn len(&self) -> usize {
            self.sensors.len()
        }

        /// Kiểm tra giá đỡ có đang trống hay không.
        pub fn is_empty(&self) -> bool {
            self.sensors.is_empty()
        }

        /// Quét toàn bộ danh sách cảm biến dị chủng qua phân phối động `vtable`.
        pub fn scan_all(&self) -> Vec<MetricSnapshot> {
            self.sensors
                .iter()
                .map(|sensor| evaluate_dynamic(sensor.as_ref()))
                .collect()
        }

        /// Lọc danh sách các cảm biến đang vượt ngưỡng cảnh báo.
        pub fn active_alerts(&self) -> Vec<MetricSnapshot> {
            self.scan_all()
                .into_iter()
                .filter(|snap| snap.alert)
                .collect()
        }

        /// Gom báo cáo các cảm biến thành kiểu Newtype `SensorSummaryList` hỗ trợ `Display`.
        pub fn summary_list(&self) -> SensorSummaryList {
            let lines = self
                .sensors
                .iter()
                .map(|sensor| sensor.report_line())
                .collect();
            SensorSummaryList(lines)
        }
    }

    /// Bộ đệm vòng tổng quát `RingAudit<T>` minh họa cài đặt phương thức có điều kiện.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RingAudit<T> {
        capacity: usize,
        items: Vec<T>,
    }

    // Khối `impl` vô điều kiện: có mặt cho MỌI kiểu `T`.
    impl<T> RingAudit<T> {
        /// Tạo bộ đệm vòng với sức chứa tối đa `capacity > 0`.
        pub fn new(capacity: usize) -> Result<Self, DeviceError> {
            if capacity == 0 {
                return Err(DeviceError::ZeroCapacity);
            }
            Ok(Self {
                capacity,
                items: Vec::with_capacity(capacity),
            })
        }

        /// Đẩy phần tử mới vào bộ đệm; loại bỏ phần tử cũ nhất nếu đầy sức chứa.
        pub fn push(&mut self, item: T) {
            if self.items.len() == self.capacity {
                self.items.remove(0);
            }
            self.items.push(item);
        }

        /// Số phần tử đang lưu trong bộ đệm.
        pub fn len(&self) -> usize {
            self.items.len()
        }

        /// Kiểm tra bộ đệm rỗng.
        pub fn is_empty(&self) -> bool {
            self.items.is_empty()
        }

        /// Truy xuất lát cắt các phần tử hiện có.
        pub fn items(&self) -> &[T] {
            &self.items
        }
    }

    // Khối `impl` CÓ ĐIỀU KIỆN: phương thức `count_alerts` CHỈ tồn tại khi `T: Sensor`!
    impl<T: Sensor> RingAudit<T> {
        /// Đếm số cảm biến đang báo động trong bộ đệm.
        pub fn count_alerts(&self) -> usize {
            self.items.iter().filter(|sensor| sensor.is_alert()).count()
        }
    }

    // Cài đặt trait `Display` CÓ ĐIỀU KIỆN khi và chỉ khi `T: Display`.
    impl<T: Display> Display for RingAudit<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "RingAudit({}/{}) [", self.items.len(), self.capacity)?;
            for (idx, item) in self.items.iter().enumerate() {
                if idx > 0 {
                    write!(f, ", ")?;
                }
                write!(f, "{item}")?;
            }
            write!(f, "]")
        }
    }

    /// Báo cáo kích thước con trỏ mỏng (phân phối tĩnh) vs con trỏ béo `vtable` (phân phối động).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct DispatchLayoutReport {
        pub word_bytes: usize,
        pub thin_ref_bytes: usize,
        pub fat_ref_bytes: usize,
        pub thin_box_bytes: usize,
        pub fat_box_bytes: usize,
    }

    /// Đo kích thước con trỏ tĩnh `&TempSensor` / `Box<TempSensor>` vs động `&dyn Sensor` / `Box<dyn Sensor>`.
    pub fn inspect_dispatch_layout() -> DispatchLayoutReport {
        DispatchLayoutReport {
            word_bytes: size_of::<usize>(),
            thin_ref_bytes: size_of::<&TempSensor>(),
            fat_ref_bytes: size_of::<&dyn Sensor>(),
            thin_box_bytes: size_of::<Box<TempSensor>>(),
            fat_box_bytes: size_of::<Box<dyn Sensor>>(),
        }
    }
}

use calibration::{
    CalibrationSession, Fahrenheit, Kelvin, SmokeFrameDecoder, TelemetryDecoder, TempFrameDecoder,
    decode_batch, recalibrate_temp, tune_smoke_gain,
};
use control_center::{
    BuildingRack, RingAudit, evaluate_pair, highest_utilization_sensor, inspect_dispatch_layout,
    monitor_metrics,
};
use smart_devices::{
    AlertFormatting, Celsius, DeviceId, Humidity, HumiditySensor, Ppm, Sensor, SmokeSensor,
    TempSensor,
};

fn main() {
    println!("============================================================");
    println!("CHƯƠNG 12 — TRAITS, GENERICS, DISPATCH & TỔ CHỨC MÔ-ĐUN");
    println!("============================================================\n");

    // 1. Giải mã khung dữ liệu qua Associated Type (`TelemetryDecoder`) & `TryFrom`
    let temp_decoder = TempFrameDecoder;
    let smoke_decoder = SmokeFrameDecoder;
    let temps =
        decode_batch(&temp_decoder, &["TEMP:28.5", "TEMP:34.0"]).expect("khung nhiệt độ hợp lệ");
    let smokes =
        decode_batch(&smoke_decoder, &["PPM:18.0", "PPM:65.0"]).expect("khung khói hợp lệ");
    println!(
        "1) Giải mã [{}]: {:?} | [{}]: {:?}",
        temp_decoder.protocol_name(),
        temps,
        smoke_decoder.protocol_name(),
        smokes
    );

    // 2. Khởi tạo thiết bị qua Smart Constructors + chuyển đổi `From`/`Into` & `TryFrom`
    let mut server_temp = TempSensor::new(
        DeviceId::try_from("T-SRV-05").unwrap(),
        "Phòng Máy Chủ Tầng 5",
        temps[0],
        Celsius::try_from(35.0).unwrap(),
    )
    .unwrap();
    let backup_temp = TempSensor::default();
    let mut kitchen_smoke = SmokeSensor::new(
        DeviceId::try_from("S-KIT-01").unwrap(),
        "Khu Bếp Nhà Hàng Tầng 1",
        smokes[1],
        Ppm::try_from(50.0).unwrap(),
    )
    .unwrap();
    let storage_humid = HumiditySensor::new(
        DeviceId::try_from("H-STO-02").unwrap(),
        "Kho Lưu Trữ Lạnh",
        Humidity::try_from(78.5).unwrap(),
        Humidity::try_from(75.0).unwrap(),
    )
    .unwrap();

    let k: Kelvin = server_temp.raw_celsius().into();
    let f: Fahrenheit = server_temp.raw_celsius().into();
    let roundtrip = Celsius::try_from(k).expect("Kelvin hợp lệ chuyển ngược sang Celsius");
    println!(
        "2) Chuyển đổi From/TryFrom: {} -> {:.2} K / {:.2}°F -> khôi phục {}",
        server_temp.raw_celsius(),
        k.0,
        f.0,
        roundtrip
    );

    // 3. Hiệu chuẩn `pub(crate)` trong khối bảo vệ RAII `CalibrationSession` (`Drop`)
    let mut audit_log = Vec::new();
    {
        let mut session = CalibrationSession::begin("CAL-T5", &mut audit_log);
        recalibrate_temp(&mut server_temp, 2.5).expect("độ lệch hợp lệ");
        session.record("bù nhiệt +2.5°C cho T-SRV-05");
        tune_smoke_gain(&mut kitchen_smoke, 1.1).expect("hệ số khuếch đại hợp lệ");
        session.record("tinh chỉnh độ nhạy x1.10 cho S-KIT-01");
    } // `session` tự động bị `Drop` tại đây và ghi `[END] CAL-T5`!
    println!(
        "3) RAII Drop nhật ký hiệu chuẩn ({} dòng): {:?}",
        audit_log.len(),
        audit_log
    );

    // 4. Phân phối tĩnh (Monomorphization): `evaluate_pair`, `monitor_metrics`, `'a + Sensor`
    let (snap_a, snap_b) = evaluate_pair(&server_temp, &kitchen_smoke);
    let custom_check = monitor_metrics(&server_temp, 30.0).expect("ngưỡng hợp lệ");
    let hotter = highest_utilization_sensor(&server_temp, &backup_temp);
    println!(
        "4) Phân phối tĩnh: {} ({:.2}{}) | {} ({:.2}{}) | ngưỡng riêng 30°C -> alert={} | áp lực cao hơn: {} (offset={:.1})",
        snap_a.device_id,
        snap_a.value,
        snap_a.unit,
        snap_b.device_id,
        snap_b.value,
        snap_b.unit,
        custom_check.alert,
        hotter.id(),
        server_temp.calibration_offset()
    );
    println!("   Blanket trait banner: {}", kitchen_smoke.alert_banner());
    println!(
        "   Hệ số khói={}, mặc định khói={}, mặc định ẩm={}",
        kitchen_smoke.sensitivity_gain(),
        SmokeSensor::default().id(),
        HumiditySensor::default().id()
    );

    // 5. Bộ đệm vòng tổng quát `RingAudit<T>` với `impl<T: Sensor>` & `Display` có điều kiện
    let mut temp_ring = RingAudit::new(2).unwrap();
    temp_ring.push(backup_temp);
    temp_ring.push(server_temp.clone());
    println!(
        "5) {temp_ring} -> len={}, is_empty={}, alerts={}, items={}",
        temp_ring.len(),
        temp_ring.is_empty(),
        temp_ring.count_alerts(),
        temp_ring.items().len()
    );

    // 6. Phân phối động `Vec<Box<dyn Sensor>>` trong `BuildingRack` & Newtype `Display`
    let mut rack = BuildingRack::new("Tòa nhà Trung tâm").unwrap();
    rack.register(Box::new(server_temp));
    rack.register(Box::new(kitchen_smoke));
    rack.register(Box::new(storage_humid));
    let alerts = rack.active_alerts();
    println!(
        "6) Giá đỡ '{}' (trống={}, số cảm biến={}): phát hiện {} cảnh báo!",
        rack.zone(),
        rack.is_empty(),
        rack.len(),
        alerts.len()
    );
    println!("   Báo cáo Newtype Display: {}", rack.summary_list());
    for snap in &alerts {
        println!(
            "   -> [{}] {} = {:.2} {} (ngưỡng {:.2})",
            snap.device_id, snap.label, snap.value, snap.unit, snap.threshold
        );
    }

    // 7. Đối chiếu kích thước con trỏ mỏng vs con trỏ béo `vtable`
    let layout = inspect_dispatch_layout();
    println!(
        "7) Kích thước con trỏ (1 word = {}B): &T = {}B, &dyn Sensor = {}B | Box<T> = {}B, Box<dyn Sensor> = {}B",
        layout.word_bytes,
        layout.thin_ref_bytes,
        layout.fat_ref_bytes,
        layout.thin_box_bytes,
        layout.fat_box_bytes
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use control_center::{evaluate_dynamic, evaluate_static};
    use smart_devices::{DeviceError, SensorSummaryList};

    fn make_temp(id: &str, loc: &str, c: f64, limit: f64) -> TempSensor {
        TempSensor::new(
            DeviceId::try_from(id).unwrap(),
            loc,
            Celsius::try_from(c).unwrap(),
            Celsius::try_from(limit).unwrap(),
        )
        .unwrap()
    }

    fn make_smoke(id: &str, area: &str, ppm: f64, limit: f64) -> SmokeSensor {
        SmokeSensor::new(
            DeviceId::try_from(id).unwrap(),
            area,
            Ppm::try_from(ppm).unwrap(),
            Ppm::try_from(limit).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn test_01_device_id_try_from_trims_and_rejects_blank() {
        let id = DeviceId::try_from("  SENS-01  ".to_string()).unwrap();
        assert_eq!(id.as_str(), "SENS-01");
        assert_eq!(id.to_string(), "SENS-01");
        assert_eq!(
            DeviceId::try_from("   \t "),
            Err(DeviceError::EmptyDeviceId)
        );
    }

    #[test]
    fn test_02_celsius_try_from_validates_absolute_zero_and_non_finite() {
        assert_eq!(Celsius::try_from(-273.15).unwrap(), Celsius(-273.15));
        assert!(Celsius::try_from(-273.16).is_err());
        assert!(Celsius::try_from(f64::NAN).is_err());
        assert!(Celsius::try_from(f64::INFINITY).is_err());
    }

    #[test]
    fn test_03_ppm_try_from_rejects_negative_and_non_finite() {
        assert_eq!(Ppm::try_from(0.0).unwrap(), Ppm(0.0));
        assert!(Ppm::try_from(-0.01).is_err());
        assert!(Ppm::try_from(f64::NEG_INFINITY).is_err());
    }

    #[test]
    fn test_04_humidity_try_from_enforces_zero_to_hundred_range() {
        assert_eq!(Humidity::try_from(100.0).unwrap(), Humidity(100.0));
        assert!(Humidity::try_from(100.1).is_err());
        assert!(Humidity::try_from(-1.0).is_err());
        assert!(Humidity::try_from(f64::NAN).is_err());
    }

    #[test]
    fn test_05_sensor_constructors_reject_blank_locations_and_have_defaults() {
        let id = DeviceId::try_from("X-1").unwrap();
        assert_eq!(
            TempSensor::new(id.clone(), "  ", Celsius::default(), Celsius(30.0)),
            Err(DeviceError::EmptyLocation)
        );
        assert_eq!(
            SmokeSensor::new(id.clone(), "", Ppm::default(), Ppm(50.0)),
            Err(DeviceError::EmptyLocation)
        );
        assert_eq!(
            HumiditySensor::new(id, "\n", Humidity::default(), Humidity(70.0)),
            Err(DeviceError::EmptyLocation)
        );
        assert!(!TempSensor::default().is_alert());
        assert!(!SmokeSensor::default().is_alert());
        assert!(!HumiditySensor::default().is_alert());
    }

    #[test]
    fn test_06_sensor_default_methods_and_display_supertrait() {
        let safe = make_temp("T-1", "Phòng A", 26.0, 30.0);
        let hot = make_temp("T-2", "Phòng B", 30.0, 30.0);
        assert!(!safe.is_alert());
        assert_eq!(safe.status_badge(), "AN TOÀN");
        assert!(hot.is_alert());
        assert_eq!(hot.status_badge(), "CẢNH BÁO");
        assert!(hot.report_line().contains("[CẢNH BÁO] T-2"));
        assert_eq!(safe.to_string(), "Cảm biến Nhiệt độ tại Phòng A");
    }

    #[test]
    fn test_07_blanket_alert_formatting_works_for_concrete_and_dyn_sensor() {
        let smoke = make_smoke("S-1", "Hầm Xe", 72.0, 50.0);
        let concrete_banner = smoke.alert_banner();
        let dyn_ref: &dyn Sensor = &smoke;
        let dyn_banner = dyn_ref.alert_banner();
        assert_eq!(concrete_banner, dyn_banner);
        assert!(concrete_banner.starts_with("[CẢNH BÁO] S-1"));
    }

    #[test]
    fn test_08_from_celsius_to_kelvin_and_fahrenheit_is_infallible() {
        let freezing = Celsius(0.0);
        let k: Kelvin = freezing.into();
        let f: Fahrenheit = freezing.into();
        assert!((k.0 - 273.15).abs() < 1e-9);
        assert!((f.0 - 32.0).abs() < 1e-9);

        let boiling = Celsius(100.0);
        assert!((Fahrenheit::from(boiling).0 - 212.0).abs() < 1e-9);
    }

    #[test]
    fn test_09_try_from_kelvin_to_celsius_guards_below_absolute_zero() {
        let abs_zero = Celsius::try_from(Kelvin(0.0)).unwrap();
        assert!((abs_zero.0 - (-273.15)).abs() < 1e-9);
        assert!(Celsius::try_from(Kelvin(-0.5)).is_err());
        assert!(Celsius::try_from(Kelvin(f64::NAN)).is_err());
    }

    #[test]
    fn test_10_associated_type_decoders_handle_valid_and_invalid_frames() {
        let td = TempFrameDecoder;
        let sd = SmokeFrameDecoder;
        assert_eq!(td.protocol_name(), "TEMP-ASCII-V1");
        assert_eq!(sd.protocol_name(), "PPM-ASCII-V1");
        assert_eq!(
            decode_batch(&td, &["TEMP:25.5", " TEMP: 31.0 "]).unwrap(),
            vec![Celsius(25.5), Celsius(31.0)]
        );
        assert_eq!(decode_batch(&sd, &["PPM:42.5"]).unwrap(), vec![Ppm(42.5)]);
        assert!(decode_batch(&td, &["PPM:12.0"]).is_err());
        assert!(decode_batch(&sd, &["PPM:abc"]).is_err());
    }

    #[test]
    fn test_11_pub_crate_recalibration_updates_effective_reading() {
        let mut temp = make_temp("T-CAL", "Lab", 33.5, 35.0);
        assert!(!temp.is_alert());
        recalibrate_temp(&mut temp, 2.0).unwrap();
        assert_eq!(temp.calibration_offset(), 2.0);
        assert_eq!(temp.raw_celsius(), Celsius(33.5));
        assert!((temp.read_value() - 35.5).abs() < 1e-9);
        assert!(temp.is_alert());
        assert!(recalibrate_temp(&mut temp, 25.0).is_err());
    }

    #[test]
    fn test_12_tune_smoke_gain_respects_bounds() {
        let mut smoke = make_smoke("S-CAL", "Kho", 40.0, 50.0);
        assert!(!smoke.is_alert());
        tune_smoke_gain(&mut smoke, 1.5).unwrap();
        assert_eq!(smoke.sensitivity_gain(), 1.5);
        assert!((smoke.read_value() - 60.0).abs() < 1e-9);
        assert!(smoke.is_alert());
        assert!(tune_smoke_gain(&mut smoke, 0.2).is_err());
    }

    #[test]
    fn test_13_raii_calibration_session_drop_runs_on_normal_and_early_error_exit() {
        fn fallible_step(fail: bool, log: &mut Vec<String>) -> Result<(), DeviceError> {
            let mut session = CalibrationSession::begin("SESS-01", log);
            session.record("khởi tạo");
            if fail {
                return Err(DeviceError::InvalidThreshold(f64::NAN));
            }
            session.record("hoàn tất");
            Ok(())
        }

        let mut ok_log = Vec::new();
        fallible_step(false, &mut ok_log).unwrap();
        assert_eq!(
            ok_log,
            vec![
                "[BEGIN] SESS-01",
                "[STEP] SESS-01: khởi tạo",
                "[STEP] SESS-01: hoàn tất",
                "[END] SESS-01",
            ]
        );

        let mut err_log = Vec::new();
        assert!(fallible_step(true, &mut err_log).is_err());
        assert_eq!(
            err_log,
            vec![
                "[BEGIN] SESS-01",
                "[STEP] SESS-01: khởi tạo",
                "[END] SESS-01",
            ]
        );
    }

    #[test]
    fn test_14_monitor_metrics_checks_custom_threshold_and_rejects_nan() {
        let temp = make_temp("T-M", "Phòng họp", 29.0, 35.0);
        let snap = monitor_metrics(&temp, 28.0).unwrap();
        assert!(snap.alert);
        assert_eq!(snap.threshold, 28.0);
        assert_eq!(
            monitor_metrics(&temp, f64::INFINITY),
            Err(DeviceError::InvalidThreshold(f64::INFINITY))
        );
    }

    #[test]
    fn test_15_evaluate_pair_handles_distinct_concrete_sensor_types() {
        let temp = make_temp("T-P", "T1", 24.0, 35.0);
        let smoke = make_smoke("S-P", "T1", 60.0, 50.0);
        let (s1, s2) = evaluate_pair(&temp, &smoke);
        assert!(!s1.alert);
        assert_eq!(s1.unit, "°C");
        assert!(s2.alert);
        assert_eq!(s2.unit, "PPM");
    }

    #[test]
    fn test_16_highest_utilization_sensor_combines_lifetime_and_trait_bound() {
        let low = make_temp("T-LOW", "Phòng 1", 25.0, 50.0); // ratio 0.50
        let high = make_temp("T-HIGH", "Phòng 2", 27.0, 30.0); // ratio 0.90
        let chosen = highest_utilization_sensor(&low, &high);
        assert_eq!(chosen.id().as_str(), "T-HIGH");

        let zero_th_a = make_temp("T-Z1", "Kho lạnh A", -5.0, 0.0);
        let zero_th_b = make_temp("T-Z2", "Kho lạnh B", 2.0, 0.0);
        assert_eq!(
            highest_utilization_sensor(&zero_th_a, &zero_th_b)
                .id()
                .as_str(),
            "T-Z2"
        );
    }

    #[test]
    fn test_17_static_and_dynamic_dispatch_produce_identical_snapshots() {
        let humid = HumiditySensor::new(
            DeviceId::try_from("H-1").unwrap(),
            "Kho giấy",
            Humidity::try_from(82.0).unwrap(),
            Humidity::try_from(75.0).unwrap(),
        )
        .unwrap();
        let static_snap = evaluate_static(&humid);
        let dyn_snap = evaluate_dynamic(&humid);
        assert_eq!(static_snap, dyn_snap);
        assert!(dyn_snap.alert);
    }

    #[test]
    fn test_18_building_rack_heterogeneous_dyn_sensor_scan_and_alerts() {
        let mut rack = BuildingRack::new("Khu A").unwrap();
        assert!(rack.is_empty());
        rack.register(Box::new(make_temp("T-1", "A1", 24.0, 35.0)));
        rack.register(Box::new(make_smoke("S-1", "A2", 65.0, 50.0)));
        rack.register(Box::new(
            HumiditySensor::new(
                DeviceId::try_from("H-1").unwrap(),
                "A3",
                Humidity::try_from(80.0).unwrap(),
                Humidity::try_from(70.0).unwrap(),
            )
            .unwrap(),
        ));

        assert_eq!(rack.len(), 3);
        assert_eq!(rack.scan_all().len(), 3);
        let alerts = rack.active_alerts();
        assert_eq!(alerts.len(), 2);
        assert_eq!(alerts[0].device_id, "S-1");
        assert_eq!(alerts[1].device_id, "H-1");
    }

    #[test]
    fn test_19_building_rack_rejects_blank_zone_name() {
        assert_eq!(
            BuildingRack::new("   ").err(),
            Some(DeviceError::BlankZoneName)
        );
    }

    #[test]
    fn test_20_newtype_sensor_summary_list_implements_display() {
        let mut rack = BuildingRack::new("Tầng 2").unwrap();
        rack.register(Box::new(make_temp("T-20", "Phòng Server", 22.0, 35.0)));
        rack.register(Box::new(make_smoke("S-20", "Nhà Bếp", 55.0, 50.0)));
        let summary: SensorSummaryList = rack.summary_list();
        let text = summary.to_string();
        assert!(text.starts_with('[') && text.ends_with(']'));
        assert!(text.contains("T-20"));
        assert!(text.contains("[CẢNH BÁO] S-20"));
    }

    #[test]
    fn test_21_ring_audit_evicts_oldest_when_capacity_exceeded() {
        assert_eq!(RingAudit::<i32>::new(0), Err(DeviceError::ZeroCapacity));
        let mut ring = RingAudit::new(2).unwrap();
        assert!(ring.is_empty());
        ring.push(10);
        ring.push(20);
        ring.push(30);
        assert_eq!(ring.len(), 2);
        assert_eq!(ring.items(), &[20, 30]);
    }

    #[test]
    fn test_22_ring_audit_conditional_sensor_alerts_and_display() {
        let mut ring = RingAudit::new(3).unwrap();
        ring.push(make_temp("T-1", "P1", 22.0, 30.0));
        ring.push(make_temp("T-2", "P2", 31.0, 30.0));
        ring.push(make_temp("T-3", "P3", 35.0, 30.0));
        assert_eq!(ring.count_alerts(), 2);

        let rendered = ring.to_string();
        assert!(rendered.starts_with("RingAudit(3/3) ["));
        assert!(rendered.contains("Cảm biến Nhiệt độ tại P2"));
    }

    #[test]
    fn test_23_dispatch_layout_proves_thin_vs_fat_pointer_widths() {
        let report = inspect_dispatch_layout();
        assert_eq!(report.thin_ref_bytes, report.word_bytes);
        assert_eq!(report.fat_ref_bytes, report.word_bytes * 2);
        assert_eq!(report.thin_box_bytes, report.word_bytes);
        assert_eq!(report.fat_box_bytes, report.word_bytes * 2);
    }

    #[test]
    fn test_24_end_to_end_calibration_flips_rack_alert_deterministically() {
        let mut temp = make_temp("T-E2E", "Phòng Pin", 34.0, 35.0);
        assert!(!temp.is_alert());
        recalibrate_temp(&mut temp, 1.5).unwrap();
        assert!(temp.is_alert());

        let mut rack = BuildingRack::new("Tầng Hầm").unwrap();
        rack.register(Box::new(temp));
        let alerts = rack.active_alerts();
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].device_id, "T-E2E");
        assert!((alerts[0].value - 35.5).abs() < 1e-9);
    }
}
