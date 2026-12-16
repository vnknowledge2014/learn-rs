//! Chương 66 — Lập trình nhúng & `no_std`:
//! Thanh ghi ánh xạ bộ nhớ (MMIO, volatile, BSRR và vùng găng RAII),
//! typestate GPIO kèm sealed trait & giao ước `OutputPin`/`InputPin`,
//! mẫu Singleton ngoại vi, số dấu phẩy tĩnh Q16.16 kèm bộ lọc & điều khiển PI,
//! bộ đệm vòng tĩnh, hàng đợi SPSC không khóa (`Acquire`/`Release`),
//! bộ chống rung phím, giải mã khung UART không heap và bộ giám sát Watchdog.
//!
//! Lõi thuần `std` (Rust 2024), tất định, `#![forbid(unsafe_code)]`, kiểm thử đầy đủ.
//! Trên vi điều khiển thật, bạn thêm `#![no_std]` + `#![no_main]`, đặt `#[panic_handler]`,
//! và thay `FakeRegisters` bằng `core::ptr::{read_volatile, write_volatile}` trên địa chỉ thanh ghi thật.

#![forbid(unsafe_code)]

use core::cell::Cell;
use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

pub use containers::{
    Debouncer, FrameStatus, RingBuffer, SpscQueue, UartFrame, UartFrameDecoder, Watchdog,
    crc8_smbus,
};
pub use error::EmbeddedError;
pub use fixed_point::{FixedPiController, MovingAverage, Q16, adc_to_celsius};
pub use gpio::{
    Analog, BoardButton, BoardLed, DeterminedPull, Floating, Input, InputPin, Output, OutputPin,
    Pin, PinMode, PullDown, PullMode, PullUp, Unconfigured,
};
pub use mmio::{
    CriticalSection, FakeRegisters, GpioPortRegs, IrqSimulationReport,
    simulate_bsrr_interrupt_safe, simulate_rmw_interrupt_race, with_critical_section,
};
pub use peripherals::Peripherals;

// ============================================================================
// 1. LỖI MIỀN NHÚNG CÓ CẤU TRÚC (Structured Domain Errors)
// ============================================================================

pub mod error {
    use std::fmt;

    /// Các lỗi tường minh trong mô phỏng vi điều khiển và bộ đệm kích thước tĩnh.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum EmbeddedError {
        /// Chỉ số bit vượt ngoài thanh ghi 32-bit (`0..32`).
        InvalidBitIndex { bit: u8 },
        /// Trường bit có độ rộng `0` hoặc vượt quá biên 32-bit.
        InvalidBitField { offset: u8, width: u8 },
        /// Số hiệu chân GPIO vượt ngoài cổng 16 chân (`0..16`).
        InvalidPinNumber { pin: u8 },
        /// Bộ ngoại vi Singleton đã được sở hữu trước đó.
        PeripheralAlreadyTaken,
        /// Giá trị ADC 12-bit vượt quá ngưỡng tối đa `4095`.
        AdcOutOfRange { raw: u16, max: u16 },
        /// Tràn số trong phép toán số học dấu phẩy tĩnh `Q16.16`.
        FixedPointOverflow { op: &'static str },
        /// Chia cho `0` trong phép toán `Q16.16`.
        DivisionByZero,
        /// Bộ đệm kích thước cố định đã đầy — từ chối cấp phát động và trả lại byte.
        BufferFull { dropped: u8 },
        /// Ngưỡng chống rung phím không hợp lệ (`threshold == 0`).
        InvalidThreshold { threshold: u8 },
        /// Khung UART sai chiều dài hoặc sai mã kiểm tra CRC-8.
        InvalidFrame { reason: &'static str },
        /// Vòng lặp chính không kịp cho ăn Watchdog trước hạn chót.
        WatchdogExpired {
            elapsed_ticks: u64,
            timeout_ticks: u64,
        },
    }

    impl fmt::Display for EmbeddedError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidBitIndex { bit } => {
                    write!(f, "chỉ số bit {bit} vượt ngoài thanh ghi 32-bit (0..32)")
                }
                Self::InvalidBitField { offset, width } => {
                    write!(
                        f,
                        "trường bit (offset={offset}, width={width}) không hợp lệ trên 32-bit"
                    )
                }
                Self::InvalidPinNumber { pin } => {
                    write!(f, "số hiệu chân GPIO {pin} vượt ngoài cổng 16 chân (0..16)")
                }
                Self::PeripheralAlreadyTaken => {
                    write!(f, "bộ ngoại vi Singleton đã bị sở hữu trước đó")
                }
                Self::AdcOutOfRange { raw, max } => {
                    write!(f, "giá trị ADC {raw} vượt ngoài biên 12-bit (0..={max})")
                }
                Self::FixedPointOverflow { op } => {
                    write!(f, "tràn số Q16.16 trong phép toán `{op}`")
                }
                Self::DivisionByZero => write!(f, "chia cho 0 trong số học Q16.16"),
                Self::BufferFull { dropped } => {
                    write!(f, "bộ đệm tĩnh đã đầy, từ chối nhận byte 0x{dropped:02X}")
                }
                Self::InvalidThreshold { threshold } => {
                    write!(f, "ngưỡng chống rung {threshold} phải >= 1")
                }
                Self::InvalidFrame { reason } => {
                    write!(f, "khung UART không hợp lệ: {reason}")
                }
                Self::WatchdogExpired {
                    elapsed_ticks,
                    timeout_ticks,
                } => write!(
                    f,
                    "Watchdog quá hạn: đã trôi {elapsed_ticks} nhịp > ngưỡng {timeout_ticks}"
                ),
            }
        }
    }

    impl std::error::Error for EmbeddedError {}
}

// ============================================================================
// 2. THANH GHI ÁNH XẠ BỘ NHỚ (MMIO), BSRR & VÙNG GĂNG RAII
// ============================================================================

pub mod mmio {
    use super::Cell;
    use super::EmbeddedError;
    use super::PhantomData;

    /// Mô phỏng thanh ghi phần cứng 32-bit ánh xạ bộ nhớ (MMIO).
    ///
    /// Bộ đếm `read_count` và `write_count` phản ánh trực tiếp ngữ nghĩa
    /// `core::ptr::read_volatile` và `core::ptr::write_volatile`: trình biên dịch
    /// không được phép gộp, lưu đệm hay xóa bất kỳ truy cập nào tới phần cứng.
    #[derive(Debug)]
    pub struct FakeRegisters {
        value: Cell<u32>,
        write_count: Cell<u32>,
        read_count: Cell<u32>,
    }

    impl FakeRegisters {
        /// Tạo thanh ghi giả lập với giá trị khởi tạo ban đầu.
        pub fn new(initial: u32) -> Self {
            Self {
                value: Cell::new(initial),
                write_count: Cell::new(0),
                read_count: Cell::new(0),
            }
        }

        /// Tương ứng `core::ptr::read_volatile`: luôn đọc thật từ phần cứng.
        pub fn read(&self) -> u32 {
            self.read_count.set(self.read_count.get() + 1);
            self.value.get()
        }

        /// Tương ứng `core::ptr::write_volatile`: mọi lệnh ghi đều chạm phần cứng.
        pub fn write(&self, value: u32) {
            self.value.set(value);
            self.write_count.set(self.write_count.get() + 1);
        }

        /// Trả về tổng số lần đọc `volatile` đã phát sinh.
        pub fn read_count(&self) -> u32 {
            self.read_count.get()
        }

        /// Trả về tổng số lần ghi `volatile` đã phát sinh.
        pub fn write_count(&self) -> u32 {
            self.write_count.get()
        }

        /// Đọc-Sửa-Ghi: bật một bit trong thanh ghi (cẩn thận tranh chấp ngắt nếu không khóa).
        pub fn set_bit(&self, bit: u8) -> Result<(), EmbeddedError> {
            validate_bit(bit)?;
            self.write(self.read() | (1u32 << bit));
            Ok(())
        }

        /// Đọc-Sửa-Ghi: xóa một bit về `0`.
        pub fn clear_bit(&self, bit: u8) -> Result<(), EmbeddedError> {
            validate_bit(bit)?;
            self.write(self.read() & !(1u32 << bit));
            Ok(())
        }

        /// Đọc-Sửa-Ghi: đảo trạng thái một bit.
        pub fn toggle_bit(&self, bit: u8) -> Result<(), EmbeddedError> {
            validate_bit(bit)?;
            self.write(self.read() ^ (1u32 << bit));
            Ok(())
        }

        /// Kiểm tra trạng thái một bit.
        pub fn test_bit(&self, bit: u8) -> Result<bool, EmbeddedError> {
            validate_bit(bit)?;
            Ok((self.read() & (1u32 << bit)) != 0)
        }

        /// Ghi một trường nhiều bit tại `offset` với độ rộng `width` mà giữ nguyên các bit khác.
        pub fn write_field(&self, offset: u8, width: u8, value: u32) -> Result<(), EmbeddedError> {
            let mask_base = field_mask(offset, width)?;
            let mask = mask_base << offset;
            let shifted = (value & mask_base) << offset;
            self.write((self.read() & !mask) | shifted);
            Ok(())
        }

        /// Đọc giá trị đã dịch chuẩn hóa của một trường bit.
        pub fn read_field(&self, offset: u8, width: u8) -> Result<u32, EmbeddedError> {
            let mask_base = field_mask(offset, width)?;
            Ok((self.read() >> offset) & mask_base)
        }

        /// Mô phỏng phần cứng silicon cập nhật chốt đầu ra ngay khi ghi `BSRR`
        /// mà CPU không cần thực hiện bất kỳ thao tác đọc hay Đọc-Sửa-Ghi nào lên `ODR`.
        pub(crate) fn hw_latch_set_reset(&self, set_mask: u32, reset_mask: u32) {
            let cur = self.value.get();
            self.value.set((cur & !reset_mask) | set_mask);
        }
    }

    fn validate_bit(bit: u8) -> Result<(), EmbeddedError> {
        if bit >= 32 {
            return Err(EmbeddedError::InvalidBitIndex { bit });
        }
        Ok(())
    }

    fn field_mask(offset: u8, width: u8) -> Result<u32, EmbeddedError> {
        if width == 0 || width > 32 || (offset as u16 + width as u16) > 32 {
            return Err(EmbeddedError::InvalidBitField { offset, width });
        }
        Ok(if width == 32 {
            u32::MAX
        } else {
            (1u32 << width) - 1
        })
    }

    /// Cụm thanh ghi tiêu chuẩn của một cổng GPIO 16 chân theo phong cách STM32.
    #[derive(Debug)]
    pub struct GpioPortRegs {
        /// Mode register: 2 bit mỗi chân (`00` Input, `01` Output, `10` Alternate, `11` Analog).
        pub moder: FakeRegisters,
        /// Pull-up/Pull-down register: 2 bit mỗi chân (`00` Floating, `01` PullUp, `10` PullDown).
        pub pupdr: FakeRegisters,
        /// Input Data Register (chỉ đọc từ phần cứng).
        pub idr: FakeRegisters,
        /// Output Data Register (đọc-sửa-ghi có thể gặp đua ngắt).
        pub odr: FakeRegisters,
        /// Bit Set/Reset Register (ghi đơn lẻ nguyên tử: bit `0..15` bật, bit `16..31` tắt).
        pub bsrr: FakeRegisters,
    }

    impl Default for GpioPortRegs {
        fn default() -> Self {
            Self::new()
        }
    }

    impl GpioPortRegs {
        pub fn new() -> Self {
            Self {
                moder: FakeRegisters::new(0),
                pupdr: FakeRegisters::new(0),
                idr: FakeRegisters::new(0),
                odr: FakeRegisters::new(0),
                bsrr: FakeRegisters::new(0),
            }
        }

        /// Ghi một lần duy nhất vào `BSRR` để bật/tắt chân mà không đọc `ODR`.
        /// Theo đặc tả phần cứng STM32, nếu cả bit Set (`0..15`) lẫn Reset (`16..31`)
        /// cùng lên `1`, bit Set được ưu tiên cao hơn.
        pub fn write_bsrr(&self, mask: u32) {
            self.bsrr.write(mask);
            let set_mask = mask & 0xFFFF;
            let reset_mask = (mask >> 16) & 0xFFFF;
            self.odr.hw_latch_set_reset(set_mask, reset_mask);
        }
    }

    /// Chứng từ năng lực (capability token) chứng minh CPU đang nằm trong vùng găng
    /// đã tắt ngắt. Trường riêng tư ngăn mã ngoài tự tạo token giả.
    pub struct CriticalSection<'a> {
        _marker: PhantomData<&'a ()>,
    }

    struct IrqGuard<'a> {
        irq_masked: &'a Cell<bool>,
        prev_masked: bool,
    }

    impl Drop for IrqGuard<'_> {
        fn drop(&mut self) {
            self.irq_masked.set(self.prev_masked);
        }
    }

    /// Thực thi hàm `f` bên trong vùng găng tắt ngắt, bảo vệ khôi phục cờ ngắt bằng RAII `Drop`.
    /// Tương ứng mẫu `critical_section::with` dùng trên ARMv6-M (Cortex-M0/M0+).
    pub fn with_critical_section<R>(
        irq_masked: &Cell<bool>,
        f: impl FnOnce(&CriticalSection<'_>) -> R,
    ) -> R {
        let prev_masked = irq_masked.get();
        irq_masked.set(true);
        let _guard = IrqGuard {
            irq_masked,
            prev_masked,
        };
        let cs = CriticalSection {
            _marker: PhantomData,
        };
        f(&cs)
    }

    /// Kết quả mô phỏng hiện tượng tranh chấp Đọc-Sửa-Ghi giữa vòng lặp chính và ngắt (ISR).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct IrqSimulationReport {
        pub final_odr: u32,
        pub main_bit_preserved: bool,
        pub isr_bit_preserved: bool,
        pub odr_reads: u32,
    }

    /// Mô phỏng lỗi kinh điển: vòng lặp chính đọc `ODR`, bị ngắt chen giữa sửa bit khác,
    /// rồi vòng lặp chính ghi đè giá trị cũ làm mất thay đổi của ngắt.
    pub fn simulate_rmw_interrupt_race(
        main_pin: u8,
        isr_pin: u8,
    ) -> Result<IrqSimulationReport, EmbeddedError> {
        if main_pin >= 16 {
            return Err(EmbeddedError::InvalidPinNumber { pin: main_pin });
        }
        if isr_pin >= 16 {
            return Err(EmbeddedError::InvalidPinNumber { pin: isr_pin });
        }
        let port = GpioPortRegs::new();
        // Bước 1: Vòng lặp chính đọc giá trị ODR hiện tại (= 0).
        let stale_snapshot = port.odr.read();
        // Bước 2: Ngắt phần cứng xen vào đúng lúc này và bật `isr_pin`.
        port.odr.set_bit(isr_pin)?;
        // Bước 3: Vòng lặp chính tiếp tục bằng `stale_snapshot`, vô tình xóa `isr_pin`!
        port.odr.write(stale_snapshot | (1u32 << main_pin));
        let final_odr = port.odr.read();
        Ok(IrqSimulationReport {
            final_odr,
            main_bit_preserved: (final_odr & (1u32 << main_pin)) != 0,
            isr_bit_preserved: (final_odr & (1u32 << isr_pin)) != 0,
            odr_reads: port.odr.read_count(),
        })
    }

    /// Mô phỏng cách sửa an toàn bằng thanh ghi `BSRR`: mỗi bên ghi một lệnh đơn lẻ,
    /// không đọc `ODR`, không bao giờ mất cập nhật của ngắt.
    pub fn simulate_bsrr_interrupt_safe(
        main_pin: u8,
        isr_pin: u8,
    ) -> Result<IrqSimulationReport, EmbeddedError> {
        if main_pin >= 16 {
            return Err(EmbeddedError::InvalidPinNumber { pin: main_pin });
        }
        if isr_pin >= 16 {
            return Err(EmbeddedError::InvalidPinNumber { pin: isr_pin });
        }
        let port = GpioPortRegs::new();
        port.write_bsrr(1u32 << main_pin);
        port.write_bsrr(1u32 << isr_pin);
        let reads_before_inspect = port.odr.read_count();
        let final_odr = port.odr.read();
        Ok(IrqSimulationReport {
            final_odr,
            main_bit_preserved: (final_odr & (1u32 << main_pin)) != 0,
            isr_bit_preserved: (final_odr & (1u32 << isr_pin)) != 0,
            odr_reads: reads_before_inspect,
        })
    }
}

// ============================================================================
// 3. TYPESTATE GPIO, SEALED TRAITS & GIAO ƯỚC `embedded-hal`
// ============================================================================

pub mod gpio {
    use super::EmbeddedError;
    use super::PhantomData;
    use super::mmio::{CriticalSection, GpioPortRegs};

    mod sealed {
        pub trait PinMode {}
        pub trait PullMode {}
        pub trait DeterminedPull {}
    }

    /// Trait niêm phong (sealed): chỉ các trạng thái chân GPIO do HAL định nghĩa mới hợp lệ.
    pub trait PinMode: sealed::PinMode {}

    /// Trait niêm phong cho cấu hình điện trở kéo của chân đầu vào.
    pub trait PullMode: sealed::PullMode {}

    /// Trait niêm phong chỉ các cấu hình đầu vào có mức điện áp nghỉ xác định (`PullUp`, `PullDown`).
    pub trait DeterminedPull: PullMode + sealed::DeterminedPull {}

    /// Nhãn chân chưa cấu hình sau khi chip reset.
    pub struct Unconfigured;
    /// Nhãn chân đầu ra push-pull.
    pub struct Output;
    /// Nhãn chân đầu vào analog (cho bộ chuyển đổi ADC).
    pub struct Analog;

    /// Nhãn đầu vào thả nổi (nguy hiểm nếu mạch ngoài không có điện trở kéo).
    pub struct Floating;
    /// Nhãn đầu vào kéo lên nguồn (Pull-Up).
    pub struct PullUp;
    /// Nhãn đầu vào kéo xuống đất (Pull-Down).
    pub struct PullDown;

    /// Trạng thái đầu vào tham số hóa theo kiểu điện trở kéo.
    pub struct Input<Pull: PullMode = Floating>(PhantomData<Pull>);

    impl sealed::PinMode for Unconfigured {}
    impl PinMode for Unconfigured {}

    impl sealed::PinMode for Output {}
    impl PinMode for Output {}

    impl sealed::PinMode for Analog {}
    impl PinMode for Analog {}

    impl sealed::PullMode for Floating {}
    impl PullMode for Floating {}

    impl sealed::PullMode for PullUp {}
    impl PullMode for PullUp {}
    impl sealed::DeterminedPull for PullUp {}
    impl DeterminedPull for PullUp {}

    impl sealed::PullMode for PullDown {}
    impl PullMode for PullDown {}
    impl sealed::DeterminedPull for PullDown {}
    impl DeterminedPull for PullDown {}

    impl<Pull: PullMode> sealed::PinMode for Input<Pull> {}
    impl<Pull: PullMode> PinMode for Input<Pull> {}

    /// Đại diện một chân GPIO vật lý với trạng thái nằm hoàn toàn trong kiểu `Mode`.
    /// `PhantomData<Mode>` không chiếm byte nào (`size_of::<Pin<Mode>>() == 1`).
    pub struct Pin<Mode: PinMode> {
        number: u8,
        _mode: PhantomData<Mode>,
    }

    impl Pin<Unconfigured> {
        /// Hàm tạo nội bộ crate — người dùng ngoài chỉ nhận `Pin` qua Singleton `Peripherals`.
        pub(crate) fn new(number: u8) -> Result<Self, EmbeddedError> {
            if number >= 16 {
                return Err(EmbeddedError::InvalidPinNumber { pin: number });
            }
            Ok(Self {
                number,
                _mode: PhantomData,
            })
        }
    }

    impl<Mode: PinMode> Pin<Mode> {
        /// Trả về số hiệu chân vật lý (`0..16`).
        pub fn number(&self) -> u8 {
            self.number
        }

        /// Chuyển sang chân đầu ra push-pull (`MODER = 01`), tiêu thụ `self` để tránh trùng lặp.
        pub fn into_output(self, port: &GpioPortRegs) -> Result<Pin<Output>, EmbeddedError> {
            port.moder.write_field(self.number * 2, 2, 0b01)?;
            port.pupdr.write_field(self.number * 2, 2, 0b00)?;
            Ok(Pin {
                number: self.number,
                _mode: PhantomData,
            })
        }

        /// Chuyển sang chân đầu vào kéo lên (`MODER = 00`, `PUPDR = 01`), tiêu thụ `self`.
        pub fn into_pull_up_input(
            self,
            port: &GpioPortRegs,
        ) -> Result<Pin<Input<PullUp>>, EmbeddedError> {
            port.moder.write_field(self.number * 2, 2, 0b00)?;
            port.pupdr.write_field(self.number * 2, 2, 0b01)?;
            Ok(Pin {
                number: self.number,
                _mode: PhantomData,
            })
        }

        /// Chuyển sang chân đầu vào kéo xuống (`MODER = 00`, `PUPDR = 10`), tiêu thụ `self`.
        pub fn into_pull_down_input(
            self,
            port: &GpioPortRegs,
        ) -> Result<Pin<Input<PullDown>>, EmbeddedError> {
            port.moder.write_field(self.number * 2, 2, 0b00)?;
            port.pupdr.write_field(self.number * 2, 2, 0b10)?;
            Ok(Pin {
                number: self.number,
                _mode: PhantomData,
            })
        }

        /// Chuyển sang chân đầu vào thả nổi (`MODER = 00`, `PUPDR = 00`), tiêu thụ `self`.
        pub fn into_floating_input(
            self,
            port: &GpioPortRegs,
        ) -> Result<Pin<Input<Floating>>, EmbeddedError> {
            port.moder.write_field(self.number * 2, 2, 0b00)?;
            port.pupdr.write_field(self.number * 2, 2, 0b00)?;
            Ok(Pin {
                number: self.number,
                _mode: PhantomData,
            })
        }

        /// Chuyển sang chân analog cho ADC (`MODER = 11`), tiêu thụ `self`.
        pub fn into_analog(self, port: &GpioPortRegs) -> Result<Pin<Analog>, EmbeddedError> {
            port.moder.write_field(self.number * 2, 2, 0b11)?;
            port.pupdr.write_field(self.number * 2, 2, 0b00)?;
            Ok(Pin {
                number: self.number,
                _mode: PhantomData,
            })
        }
    }

    impl Pin<Output> {
        /// Bật chân lên mức CAO bằng ghi đơn lẻ nguyên tử vào `BSRR` (không đọc `ODR`).
        pub fn set_high(&mut self, port: &GpioPortRegs) {
            port.write_bsrr(1u32 << self.number);
        }

        /// Kéo chân xuống mức THẤP bằng ghi đơn lẻ nguyên tử vào nửa trên của `BSRR`.
        pub fn set_low(&mut self, port: &GpioPortRegs) {
            port.write_bsrr(1u32 << (self.number + 16));
        }

        /// Đảo mức đầu ra qua RMW trên `ODR` — bắt buộc nộp chứng từ `&CriticalSection`
        /// để chứng minh không thể bị ngắt xen giữa bước đọc và ghi.
        pub fn toggle_in_cs(
            &mut self,
            port: &GpioPortRegs,
            _cs: &CriticalSection<'_>,
        ) -> Result<(), EmbeddedError> {
            port.odr.toggle_bit(self.number)
        }
    }

    impl<Pull: DeterminedPull> Pin<Input<Pull>> {
        /// Chỉ chân đầu vào có điện trở kéo xác định (`PullUp` / `PullDown`) mới có `is_high`.
        pub fn is_high(&self, port: &GpioPortRegs) -> Result<bool, EmbeddedError> {
            port.idr.test_bit(self.number)
        }

        /// Trả `true` khi điện áp ở mức logic THẤP.
        pub fn is_low(&self, port: &GpioPortRegs) -> Result<bool, EmbeddedError> {
            Ok(!self.is_high(port)?)
        }
    }

    impl Pin<Input<Floating>> {
        /// Tên hàm dài có chủ ý: chân thả nổi không có mức nghỉ xác định,
        /// chỉ nên đọc khi bo mạch ngoài đã gắn sẵn điện trở kéo.
        pub fn read_floating_unchecked(&self, port: &GpioPortRegs) -> Result<bool, EmbeddedError> {
            port.idr.test_bit(self.number)
        }
    }

    /// Giao ước tương tự `embedded_hal::digital::OutputPin` để tách trình điều khiển
    /// thiết bị khỏi chi tiết thanh ghi của từng họ vi điều khiển.
    pub trait OutputPin {
        type Error;
        fn set_high(&mut self) -> Result<(), Self::Error>;
        fn set_low(&mut self) -> Result<(), Self::Error>;
    }

    /// Giao ước tương tự `embedded_hal::digital::InputPin`.
    pub trait InputPin {
        type Error;
        fn is_high(&self) -> Result<bool, Self::Error>;
        fn is_low(&self) -> Result<bool, Self::Error>;
    }

    /// Trình điều khiển đèn LED trên bo mạch bọc cặp `(port, Pin<Output>)`.
    pub struct BoardLed<'a> {
        port: &'a GpioPortRegs,
        pin: Pin<Output>,
    }

    impl<'a> BoardLed<'a> {
        pub fn new(port: &'a GpioPortRegs, pin: Pin<Output>) -> Self {
            Self { port, pin }
        }

        pub fn pin_number(&self) -> u8 {
            self.pin.number()
        }

        /// Trả lại quyền sở hữu `Pin<Output>` nếu ứng dụng muốn cấu hình lại chân.
        pub fn release(self) -> Pin<Output> {
            self.pin
        }
    }

    impl OutputPin for BoardLed<'_> {
        type Error = EmbeddedError;

        fn set_high(&mut self) -> Result<(), Self::Error> {
            self.pin.set_high(self.port);
            Ok(())
        }

        fn set_low(&mut self) -> Result<(), Self::Error> {
            self.pin.set_low(self.port);
            Ok(())
        }
    }

    /// Trình điều khiển nút bấm chỉ chấp nhận chân có mức kéo xác định.
    pub struct BoardButton<'a, Pull: DeterminedPull> {
        port: &'a GpioPortRegs,
        pin: Pin<Input<Pull>>,
    }

    impl<'a, Pull: DeterminedPull> BoardButton<'a, Pull> {
        pub fn new(port: &'a GpioPortRegs, pin: Pin<Input<Pull>>) -> Self {
            Self { port, pin }
        }

        pub fn release(self) -> Pin<Input<Pull>> {
            self.pin
        }
    }

    impl<Pull: DeterminedPull> InputPin for BoardButton<'_, Pull> {
        type Error = EmbeddedError;

        fn is_high(&self) -> Result<bool, Self::Error> {
            self.pin.is_high(self.port)
        }

        fn is_low(&self) -> Result<bool, Self::Error> {
            self.pin.is_low(self.port)
        }
    }
}

// ============================================================================
// 4. SINGLETON NGOẠI VI — MỖI CHIP CHỈ CÓ MỘT BỘ PHẦN CỨNG VẬT LÝ
// ============================================================================

pub mod peripherals {
    use super::AtomicBool;
    use super::Cell;
    use super::EmbeddedError;
    use super::Ordering;
    use super::gpio::{Pin, Unconfigured};
    use super::mmio::CriticalSection;

    /// Gói toàn bộ chân ngoại vi của con chip. Chỉ người đầu tiên gọi `take()` sở hữu nó.
    pub struct Peripherals {
        pub pa0: Pin<Unconfigured>,
        pub pa2: Pin<Unconfigured>,
        pub pa5: Pin<Unconfigured>,
        pub pc13: Pin<Unconfigured>,
    }

    static TAKEN: AtomicBool = AtomicBool::new(false);

    impl Peripherals {
        fn build() -> Result<Self, EmbeddedError> {
            Ok(Self {
                pa0: Pin::new(0)?,
                pa2: Pin::new(2)?,
                pa5: Pin::new(5)?,
                pc13: Pin::new(13)?,
            })
        }

        /// Lấy quyền sở hữu ngoại vi đúng một lần duy nhất bằng thao tác nguyên tử `swap`.
        /// Lần thứ hai trả `Err(EmbeddedError::PeripheralAlreadyTaken)`.
        pub fn take() -> Result<Self, EmbeddedError> {
            if TAKEN.swap(true, Ordering::SeqCst) {
                return Err(EmbeddedError::PeripheralAlreadyTaken);
            }
            Self::build()
        }

        /// Phiên bản dùng cho target không có CAS phần cứng (ARMv6-M Cortex-M0/M0+):
        /// thực hiện kiểm tra-rồi-đặt bên trong vùng găng tắt ngắt `&CriticalSection`.
        pub fn take_in_cs(
            taken_flag: &Cell<bool>,
            _cs: &CriticalSection<'_>,
        ) -> Result<Self, EmbeddedError> {
            if taken_flag.get() {
                return Err(EmbeddedError::PeripheralAlreadyTaken);
            }
            taken_flag.set(true);
            Self::build()
        }

        #[cfg(test)]
        pub(crate) fn reset_for_test() {
            TAKEN.store(false, Ordering::SeqCst);
        }
    }
}

// ============================================================================
// 5. SỐ HỌC DẤU PHẨY TĨNH Q16.16, BỘ LỌC & BỘ ĐIỀU KHIỂN PI KHÔNG FPU
// ============================================================================

pub mod fixed_point {
    use super::EmbeddedError;

    /// Q16.16: 16 bit phần nguyên có dấu, 16 bit phần thập phân, lưu trong `i32`.
    /// Phạm vi biểu diễn: `[-32768.0, +32767.9999847]`, độ phân giải `1/65536 ≈ 0.0000153`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Q16(pub i32);

    impl Q16 {
        pub const ZERO: Q16 = Q16(0);
        pub const ONE: Q16 = Q16(1 << 16);
        pub const HALF: Q16 = Q16(1 << 15);
        pub const MIN: Q16 = Q16(i32::MIN);
        pub const MAX: Q16 = Q16(i32::MAX);

        /// Chuyển số nguyên `i16` sang `Q16` ở thời gian biên dịch.
        pub const fn from_int(n: i16) -> Self {
            Self((n as i32) << 16)
        }

        /// Tính hằng số `Q16` từ `f64` ngay lúc biên dịch (`const fn`),
        /// nên tệp nhị phân trên vi điều khiển chỉ chứa một hằng số nguyên `i32`.
        pub const fn from_real(x: f64) -> Self {
            let scaled = (x * 65536.0).round();
            if scaled >= i32::MAX as f64 {
                Self(i32::MAX)
            } else if scaled <= i32::MIN as f64 {
                Self(i32::MIN)
            } else {
                Self(scaled as i32)
            }
        }

        /// Chỉ dùng trên máy chủ để kiểm chứng/hiển thị đối chiếu; trên chip tránh dùng `f64`.
        pub fn into_real(self) -> f64 {
            self.0 as f64 / 65536.0
        }

        /// Tách dấu, phần nguyên không dấu và 3 chữ số thập phân (phần nghìn)
        /// bằng 100% số nguyên — cho phép in `25.312` ra UART mà không kéo code `f32`/`f64`.
        pub const fn whole_and_thousandths(self) -> (bool, u32, u16) {
            let neg = self.0 < 0;
            let abs_raw = self.0.unsigned_abs();
            let mut whole = abs_raw >> 16;
            let frac = abs_raw & 0xFFFF;
            let mut millis = ((frac as u64 * 1000 + 32768) >> 16) as u16;
            if millis >= 1000 {
                whole += 1;
                millis -= 1000;
            }
            (neg && (whole > 0 || millis > 0), whole, millis)
        }

        /// Định dạng chuỗi cố định 3 chữ số sau dấu phẩy bằng số nguyên thuần.
        pub fn format_fixed_3(self) -> String {
            let (neg, whole, millis) = self.whole_and_thousandths();
            if neg {
                format!("-{whole}.{millis:03}")
            } else {
                format!("{whole}.{millis:03}")
            }
        }

        pub fn checked_add(self, rhs: Self) -> Result<Self, EmbeddedError> {
            self.0
                .checked_add(rhs.0)
                .map(Self)
                .ok_or(EmbeddedError::FixedPointOverflow { op: "add" })
        }

        pub fn checked_sub(self, rhs: Self) -> Result<Self, EmbeddedError> {
            self.0
                .checked_sub(rhs.0)
                .map(Self)
                .ok_or(EmbeddedError::FixedPointOverflow { op: "sub" })
        }

        pub fn checked_mul(self, rhs: Self) -> Result<Self, EmbeddedError> {
            let wide = (self.0 as i64 * rhs.0 as i64) >> 16;
            i32::try_from(wide)
                .map(Self)
                .map_err(|_| EmbeddedError::FixedPointOverflow { op: "mul" })
        }

        pub fn checked_div(self, rhs: Self) -> Result<Self, EmbeddedError> {
            if rhs.0 == 0 {
                return Err(EmbeddedError::DivisionByZero);
            }
            let wide = ((self.0 as i64) << 16) / (rhs.0 as i64);
            i32::try_from(wide)
                .map(Self)
                .map_err(|_| EmbeddedError::FixedPointOverflow { op: "div" })
        }
    }

    impl core::ops::Add for Q16 {
        type Output = Self;
        fn add(self, rhs: Self) -> Self {
            Self(self.0.saturating_add(rhs.0))
        }
    }

    impl core::ops::Sub for Q16 {
        type Output = Self;
        fn sub(self, rhs: Self) -> Self {
            Self(self.0.saturating_sub(rhs.0))
        }
    }

    impl core::ops::Mul for Q16 {
        type Output = Self;
        fn mul(self, rhs: Self) -> Self {
            let wide = (self.0 as i64 * rhs.0 as i64) >> 16;
            Self(wide.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
        }
    }

    impl core::ops::Div for Q16 {
        type Output = Self;
        fn div(self, rhs: Self) -> Self {
            if rhs.0 == 0 {
                return if self.0 < 0 { Self::MIN } else { Self::MAX };
            }
            let wide = ((self.0 as i64) << 16) / (rhs.0 as i64);
            Self(wide.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
        }
    }

    impl core::ops::Neg for Q16 {
        type Output = Self;
        fn neg(self) -> Self {
            Self(self.0.saturating_neg())
        }
    }

    /// Chuyển giá trị ADC 12-bit (`0..=4095`) sang nhiệt độ °C theo dải tuyến tính `[-40, +125] °C`.
    pub fn adc_to_celsius(adc: u16) -> Result<Q16, EmbeddedError> {
        if adc > 4095 {
            return Err(EmbeddedError::AdcOutOfRange {
                raw: adc,
                max: 4095,
            });
        }
        const SCALE: Q16 = Q16::from_real(165.0 / 4095.0);
        Ok(Q16::from_int(adc as i16) * SCALE - Q16::from_int(40))
    }

    /// Bộ lọc trung bình trượt O(1) không cấp phát dùng cửa sổ cố định `N` mẫu `Q16`.
    pub struct MovingAverage<const N: usize> {
        samples: [Q16; N],
        next: usize,
        filled: usize,
        sum: i64,
    }

    impl<const N: usize> Default for MovingAverage<N> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<const N: usize> MovingAverage<N> {
        const CHECK_CAPACITY: () = assert!(N >= 1, "MovingAverage đòi hỏi N >= 1");

        pub const fn new() -> Self {
            let () = Self::CHECK_CAPACITY;
            Self {
                samples: [Q16::ZERO; N],
                next: 0,
                filled: 0,
                sum: 0,
            }
        }

        /// Cập nhật một mẫu mới trong thời gian hằng số O(1) và trả về trung bình hiện tại.
        pub fn push_sample(&mut self, sample: Q16) -> Q16 {
            self.sum -= self.samples[self.next].0 as i64;
            self.samples[self.next] = sample;
            self.sum += sample.0 as i64;
            self.next = (self.next + 1) % N;
            if self.filled < N {
                self.filled += 1;
            }
            Q16((self.sum / self.filled as i64) as i32)
        }

        pub fn filled_len(&self) -> usize {
            self.filled
        }
    }

    /// Bộ điều khiển PI (Proportional–Integral) chạy hoàn toàn bằng số nguyên `Q16.16`,
    /// có bão hòa đầu ra và chống bão hòa tích phân (anti-windup clamping).
    pub struct FixedPiController {
        kp: Q16,
        ki: Q16,
        integral: Q16,
        out_min: Q16,
        out_max: Q16,
    }

    impl FixedPiController {
        pub const fn new(kp: Q16, ki: Q16, out_min: Q16, out_max: Q16) -> Self {
            Self {
                kp,
                ki,
                integral: Q16::ZERO,
                out_min,
                out_max,
            }
        }

        /// Tính tín hiệu điều khiển cho bước lấy mẫu kế tiếp với chu kỳ `dt`.
        pub fn step(&mut self, setpoint: Q16, measured: Q16, dt: Q16) -> Q16 {
            let error = setpoint - measured;
            let p_term = self.kp * error;
            let candidate_integral = self.integral + (self.ki * error * dt);
            let clamped_i = clamp_q16(candidate_integral, self.out_min, self.out_max);
            self.integral = clamped_i;
            clamp_q16(p_term + self.integral, self.out_min, self.out_max)
        }

        pub fn integral(&self) -> Q16 {
            self.integral
        }
    }

    fn clamp_q16(v: Q16, min: Q16, max: Q16) -> Q16 {
        if v < min {
            min
        } else if v > max {
            max
        } else {
            v
        }
    }
}

// ============================================================================
// 6. CẤU TRÚC KHÔNG HEAP: RINGBUFFER, SPSC, DEBOUNCER, UART PARSER & WATCHDOG
// ============================================================================

pub mod containers {
    use super::AtomicU8;
    use super::AtomicUsize;
    use super::EmbeddedError;
    use super::Ordering;

    /// Bộ đệm vòng tĩnh kích thước biết lúc biên dịch (`[u8; N]`), không chạm heap.
    pub struct RingBuffer<const N: usize> {
        buf: [u8; N],
        head: usize,
        tail: usize,
        len: usize,
    }

    impl<const N: usize> Default for RingBuffer<N> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<const N: usize> RingBuffer<N> {
        const CHECK_CAPACITY: () = assert!(N >= 1, "RingBuffer đòi hỏi N >= 1");

        pub const fn new() -> Self {
            let () = Self::CHECK_CAPACITY;
            Self {
                buf: [0; N],
                head: 0,
                tail: 0,
                len: 0,
            }
        }

        pub const fn capacity(&self) -> usize {
            N
        }

        pub fn len(&self) -> usize {
            self.len
        }

        pub fn is_empty(&self) -> bool {
            self.len == 0
        }

        pub fn is_full(&self) -> bool {
            self.len == N
        }

        /// Đẩy byte mới; nếu đầy trả `Err(BufferFull)` thay vì cấp phát thêm bộ nhớ.
        pub fn push(&mut self, byte: u8) -> Result<(), EmbeddedError> {
            if self.is_full() {
                return Err(EmbeddedError::BufferFull { dropped: byte });
            }
            self.buf[self.tail] = byte;
            self.tail = (self.tail + 1) % N;
            self.len += 1;
            Ok(())
        }

        /// Lấy byte cũ nhất theo thứ tự FIFO.
        pub fn pop(&mut self) -> Option<u8> {
            if self.is_empty() {
                return None;
            }
            let byte = self.buf[self.head];
            self.head = (self.head + 1) % N;
            self.len -= 1;
            Some(byte)
        }

        /// Chế độ hộp đen (black box): khi đầy thì hy sinh byte cũ nhất để ghi byte mới.
        pub fn push_overwrite(&mut self, byte: u8) -> Option<u8> {
            let dropped = if self.is_full() { self.pop() } else { None };
            let _ = self.push(byte);
            dropped
        }
    }

    /// Hàng đợi Một-Nhà-Sản-Xuất-Một-Người-Tiêu-Thụ (SPSC) không khóa và hoàn toàn an toàn
    /// (`#![forbid(unsafe_code)]`), giao tiếp giữa ngắt ISR và vòng lặp chính qua `Acquire`/`Release`.
    ///
    /// Hy sinh đúng 1 ô trống để phân biệt rỗng (`head == tail`) với đầy (`(tail + 1) % N == head`),
    /// nên sức chứa hữu dụng là `N - 1` phần tử.
    pub struct SpscQueue<const N: usize> {
        buf: [AtomicU8; N],
        head: AtomicUsize,
        tail: AtomicUsize,
    }

    impl<const N: usize> Default for SpscQueue<N> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<const N: usize> SpscQueue<N> {
        const CHECK_CAPACITY: () = assert!(N >= 2, "SpscQueue đòi hỏi N >= 2");

        pub const fn new() -> Self {
            let () = Self::CHECK_CAPACITY;
            Self {
                buf: [const { AtomicU8::new(0) }; N],
                head: AtomicUsize::new(0),
                tail: AtomicUsize::new(0),
            }
        }

        pub const fn capacity(&self) -> usize {
            N - 1
        }

        /// Gọi từ phía sản xuất (ví dụ trình phục vụ ngắt UART RX). Không bao giờ chặn.
        pub fn push(&self, byte: u8) -> Result<(), EmbeddedError> {
            let tail = self.tail.load(Ordering::Relaxed);
            let next_tail = (tail + 1) % N;
            if next_tail == self.head.load(Ordering::Acquire) {
                return Err(EmbeddedError::BufferFull { dropped: byte });
            }
            self.buf[tail].store(byte, Ordering::Relaxed);
            // Release bảo đảm ghi `buf[tail]` hoàn tất trước khi người tiêu thụ thấy `tail` mới.
            self.tail.store(next_tail, Ordering::Release);
            Ok(())
        }

        /// Gọi từ phía tiêu thụ (vòng lặp chính).
        pub fn pop(&self) -> Option<u8> {
            let head = self.head.load(Ordering::Relaxed);
            if head == self.tail.load(Ordering::Acquire) {
                return None;
            }
            let byte = self.buf[head].load(Ordering::Relaxed);
            self.head.store((head + 1) % N, Ordering::Release);
            Some(byte)
        }

        pub fn len(&self) -> usize {
            let head = self.head.load(Ordering::Acquire);
            let tail = self.tail.load(Ordering::Acquire);
            (tail + N - head) % N
        }

        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }
    }

    /// Bộ lọc chống rung phím cơ khí không cấp phát: chỉ đổi trạng thái khi
    /// có đủ `threshold` mẫu liên tiếp giống nhau ở trạng thái mới.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Debouncer {
        is_stable: bool,
        count: u8,
        threshold: u8,
    }

    impl Debouncer {
        pub fn new(threshold: u8) -> Result<Self, EmbeddedError> {
            if threshold == 0 {
                return Err(EmbeddedError::InvalidThreshold { threshold });
            }
            Ok(Self {
                is_stable: false,
                count: 0,
                threshold,
            })
        }

        /// Trả `Some(trạng_thái_mới)` tại đúng nhịp chuyển trạng thái ổn định.
        pub fn update(&mut self, raw_sample: bool) -> Option<bool> {
            if raw_sample == self.is_stable {
                self.count = 0;
                return None;
            }
            self.count += 1;
            if self.count >= self.threshold {
                self.is_stable = raw_sample;
                self.count = 0;
                return Some(self.is_stable);
            }
            None
        }

        pub fn state(&self) -> bool {
            self.is_stable
        }
    }

    /// Tính mã kiểm tra CRC-8 (đa thức SMBus `0x07`) cho khung truyền nhúng.
    pub fn crc8_smbus(data: &[u8]) -> u8 {
        let mut crc = 0u8;
        for &byte in data {
            crc ^= byte;
            for _ in 0..8 {
                crc = if (crc & 0x80) != 0 {
                    (crc << 1) ^ 0x07
                } else {
                    crc << 1
                };
            }
        }
        crc
    }

    /// Gói tin UART hoàn chỉnh lưu hoàn toàn trên ngăn xếp (tối đa 32 byte tải).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct UartFrame {
        pub len: usize,
        pub payload: [u8; 32],
    }

    impl UartFrame {
        pub fn as_slice(&self) -> &[u8] {
            &self.payload[..self.len]
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FrameStatus {
        Pending,
        Complete(UartFrame),
        Error(EmbeddedError),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ParserState {
        WaitSync,
        WaitLen,
        ReadPayload { expected_len: usize, idx: usize },
        WaitCrc { expected_len: usize },
    }

    /// Máy trạng thái giải mã từng byte khung UART `[0xAA | len (1..=32) | payload | crc8]`
    /// mà không cần `Vec` hay bộ đệm động.
    pub struct UartFrameDecoder {
        state: ParserState,
        buf: [u8; 32],
    }

    impl Default for UartFrameDecoder {
        fn default() -> Self {
            Self::new()
        }
    }

    impl UartFrameDecoder {
        pub const SYNC_BYTE: u8 = 0xAA;

        pub const fn new() -> Self {
            Self {
                state: ParserState::WaitSync,
                buf: [0; 32],
            }
        }

        /// Đóng gói một payload hợp lệ thành khung byte hoàn chỉnh để truyền đi.
        pub fn encode_frame(payload: &[u8], out: &mut [u8; 35]) -> Result<usize, EmbeddedError> {
            if payload.is_empty() || payload.len() > 32 {
                return Err(EmbeddedError::InvalidFrame {
                    reason: "độ dài payload phải nằm trong 1..=32 byte",
                });
            }
            out[0] = Self::SYNC_BYTE;
            out[1] = payload.len() as u8;
            out[2..2 + payload.len()].copy_from_slice(payload);
            out[2 + payload.len()] = crc8_smbus(&out[1..2 + payload.len()]);
            Ok(payload.len() + 3)
        }

        /// Đẩy từng byte vào máy trạng thái không chặn (non-blocking O(1) mỗi byte).
        pub fn feed_byte(&mut self, byte: u8) -> FrameStatus {
            match self.state {
                ParserState::WaitSync => {
                    if byte == Self::SYNC_BYTE {
                        self.state = ParserState::WaitLen;
                    }
                    FrameStatus::Pending
                }
                ParserState::WaitLen => {
                    let len = byte as usize;
                    if len == 0 || len > 32 {
                        self.state = ParserState::WaitSync;
                        return FrameStatus::Error(EmbeddedError::InvalidFrame {
                            reason: "chiều dài khung ngoài phạm vi 1..=32",
                        });
                    }
                    self.state = ParserState::ReadPayload {
                        expected_len: len,
                        idx: 0,
                    };
                    FrameStatus::Pending
                }
                ParserState::ReadPayload { expected_len, idx } => {
                    self.buf[idx] = byte;
                    if idx + 1 == expected_len {
                        self.state = ParserState::WaitCrc { expected_len };
                    } else {
                        self.state = ParserState::ReadPayload {
                            expected_len,
                            idx: idx + 1,
                        };
                    }
                    FrameStatus::Pending
                }
                ParserState::WaitCrc { expected_len } => {
                    self.state = ParserState::WaitSync;
                    let mut crc_input = [0u8; 33];
                    crc_input[0] = expected_len as u8;
                    crc_input[1..1 + expected_len].copy_from_slice(&self.buf[..expected_len]);
                    let expected_crc = crc8_smbus(&crc_input[..1 + expected_len]);
                    if byte != expected_crc {
                        return FrameStatus::Error(EmbeddedError::InvalidFrame {
                            reason: "sai mã kiểm tra CRC-8",
                        });
                    }
                    FrameStatus::Complete(UartFrame {
                        len: expected_len,
                        payload: self.buf,
                    })
                }
            }
        }
    }

    /// Bộ đếm giám sát phần cứng (Hardware Watchdog Timer): nếu firmware bị treo
    /// quá `timeout_ticks` không gọi `feed()`, chip tự phát hiện quá hạn và khởi động lại.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Watchdog {
        timeout_ticks: u64,
        last_feed_tick: u64,
        feed_count: u64,
    }

    impl Watchdog {
        pub const fn new(timeout_ticks: u64, start_tick: u64) -> Self {
            Self {
                timeout_ticks,
                last_feed_tick: start_tick,
                feed_count: 0,
            }
        }

        pub fn feed(&mut self, current_tick: u64) {
            self.last_feed_tick = current_tick;
            self.feed_count += 1;
        }

        pub fn check(&self, current_tick: u64) -> Result<(), EmbeddedError> {
            let elapsed_ticks = current_tick.saturating_sub(self.last_feed_tick);
            if elapsed_ticks > self.timeout_ticks {
                return Err(EmbeddedError::WatchdogExpired {
                    elapsed_ticks,
                    timeout_ticks: self.timeout_ticks,
                });
            }
            Ok(())
        }

        pub fn feed_count(&self) -> u64 {
            self.feed_count
        }
    }
}

// ============================================================================
// CHƯƠNG TRÌNH MÔ PHỎNG NÚT CẢM BIẾN NHÚNG ĐẦY ĐỦ TRÊN MÁY TÍNH
// ============================================================================

fn main() -> Result<(), EmbeddedError> {
    println!("═══════════════════════════════════════════════════════════════════════");
    println!("  LẬP TRÌNH NHÚNG RUST 2024: MMIO · TYPESTATE · Q16.16 · SPSC · no_std");
    println!("═══════════════════════════════════════════════════════════════════════");

    println!("\n1. MMIO, TRÁNH ĐUA NGẮT RMW BẰNG BSRR & VÙNG GĂNG RAII");
    let race = simulate_rmw_interrupt_race(5, 7)?;
    println!(
        "   ❌ RMW không khóa: ODR=0b{:08b}, pin5={}, pin7={} (bị ghi đè mất!)",
        race.final_odr, race.main_bit_preserved, race.isr_bit_preserved
    );
    let safe = simulate_bsrr_interrupt_safe(5, 7)?;
    println!(
        "   ✅ BSRR đơn lẻ  : ODR=0b{:08b}, pin5={}, pin7={}, số lần đọc ODR={}",
        safe.final_odr, safe.main_bit_preserved, safe.isr_bit_preserved, safe.odr_reads
    );

    println!("\n2. TYPESTATE GPIO, SEALED TRAIT & SINGLETON NGOẠI VI");
    println!(
        "   size_of::<Pin<Output>>() = {} byte (PhantomData = 0 byte!)",
        core::mem::size_of::<Pin<Output>>()
    );
    let peripherals = Peripherals::take()?;
    println!(
        "   Peripherals::take() lần hai bị từ chối? {}",
        matches!(
            Peripherals::take(),
            Err(EmbeddedError::PeripheralAlreadyTaken)
        )
    );
    let irq_masked = Cell::new(false);
    let cs_flag = Cell::new(false);
    let cs_periph = with_critical_section(&irq_masked, |cs| Peripherals::take_in_cs(&cs_flag, cs))?;
    let port = GpioPortRegs::new();
    let _adc_pin = peripherals.pa0.into_analog(&port)?;
    let _uart_pin = peripherals.pa2.into_floating_input(&port)?;
    let pa5_out = peripherals.pa5.into_output(&port)?;
    let pc13_btn = peripherals.pc13.into_pull_up_input(&port)?;
    let _pd_pin = cs_periph.pc13.into_pull_down_input(&port)?;

    let mut led = BoardLed::new(&port, pa5_out);
    led.set_high()?;
    led.set_low()?;
    let mut pa5_out = led.release();
    with_critical_section(&irq_masked, |cs| pa5_out.toggle_in_cs(&port, cs))?;

    port.idr.write(1u32 << 13);
    let btn = BoardButton::new(&port, pc13_btn);
    println!(
        "   LED chân {} ODR=0b{:016b} | Nút chân 13 high={} (low={})",
        pa5_out.number(),
        port.odr.read(),
        btn.is_high()?,
        btn.is_low()?
    );
    let _btn_pin = btn.release();

    println!("\n3. SỐ DẤU PHẨY TĨNH Q16.16, BỘ LỌC TRUNG BÌNH TRƯỢT & ĐIỀU KHIỂN PI");
    let mut avg: MovingAverage<4> = MovingAverage::new();
    let mut pi = FixedPiController::new(
        Q16::from_real(2.5),
        Q16::from_real(0.5),
        Q16::ZERO,
        Q16::from_int(100),
    );
    let setpoint = Q16::from_int(30);
    let dt = Q16::from_real(0.1);
    for adc in [1024u16, 1500, 1800, 2048] {
        let temp = adc_to_celsius(adc)?;
        let smooth = avg.push_sample(temp);
        let pwm = pi.step(setpoint, smooth, dt);
        println!(
            "   ADC {:>4} → T={} °C | T_avg={} °C (n={}) | PWM={}%",
            adc,
            temp.format_fixed_3(),
            smooth.format_fixed_3(),
            avg.filled_len(),
            pwm.format_fixed_3()
        );
    }

    println!("\n4. HÀNG ĐỢI SPSC KHÔNG KHÓA, GIẢI MÃ UART & NHẬT KÝ HỘP ĐEN");
    let rx_queue: SpscQueue<64> = SpscQueue::new();
    let mut raw_frame = [0u8; 35];
    let frame_len = UartFrameDecoder::encode_frame(b"TEMP=32.5C", &mut raw_frame)?;
    for &b in &raw_frame[..frame_len] {
        rx_queue.push(b)?;
    }
    let mut decoder = UartFrameDecoder::new();
    while let Some(b) = rx_queue.pop() {
        if let FrameStatus::Complete(frame) = decoder.feed_byte(b) {
            let text = std::str::from_utf8(frame.as_slice()).unwrap_or("<bin>");
            println!("   UART nhận khung hợp lệ ({} byte): {text}", frame.len);
        }
    }

    let mut black_box: RingBuffer<4> = RingBuffer::new();
    for code in [0x10u8, 0x20, 0x30, 0x40] {
        black_box.push(code)?;
    }
    let dropped = black_box.push_overwrite(0x50);
    println!(
        "   Hộp đen đầy ({}/{}) → ghi đè 0x50, đẩy byte cũ {:?}",
        black_box.len(),
        black_box.capacity(),
        dropped
    );

    println!("\n5. CHỐNG RUNG PHÍM & WATCHDOG");
    let mut debouncer = Debouncer::new(3)?;
    let mut presses = 0usize;
    for &s in &[false, true, false, true, true, true, true] {
        if let Some(true) = debouncer.update(s) {
            presses += 1;
        }
    }
    let mut wdt = Watchdog::new(100, 0);
    wdt.feed(40);
    wdt.check(120)?;
    println!(
        "   Nhấn ổn định: {presses} sự kiện (state={}) | Watchdog feed={} OK ở tick 120",
        debouncer.state(),
        wdt.feed_count()
    );
    Ok(())
}

// ============================================================================
// KIỂM THỬ ĐƠN VỊ TẤT ĐỊNH (30 TESTS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static SINGLETON_LOCK: Mutex<()> = Mutex::new(());

    // ---------- 1. MMIO & Volatile & BSRR ----------
    #[test]
    fn mmio_bit_ops_preserve_neighboring_bits() {
        let reg = FakeRegisters::new(0b1010_0000);
        reg.set_bit(0).unwrap();
        assert_eq!(reg.read(), 0b1010_0001);
        reg.clear_bit(7).unwrap();
        assert_eq!(reg.read(), 0b0010_0001);
        reg.toggle_bit(5).unwrap();
        assert_eq!(reg.read(), 0b0000_0001);
    }

    #[test]
    fn mmio_rejects_out_of_range_bit_and_field() {
        let reg = FakeRegisters::new(0);
        assert_eq!(
            reg.set_bit(32),
            Err(EmbeddedError::InvalidBitIndex { bit: 32 })
        );
        assert_eq!(
            reg.write_field(28, 5, 1),
            Err(EmbeddedError::InvalidBitField {
                offset: 28,
                width: 5
            })
        );
        assert_eq!(
            reg.read_field(0, 0),
            Err(EmbeddedError::InvalidBitField {
                offset: 0,
                width: 0
            })
        );
    }

    #[test]
    fn mmio_full_32bit_field_does_not_shift_overflow() {
        let reg = FakeRegisters::new(0);
        reg.write_field(0, 32, 0xCAFE_BABE).unwrap();
        assert_eq!(reg.read_field(0, 32).unwrap(), 0xCAFE_BABE);
    }

    #[test]
    fn mmio_field_write_truncates_and_isolates() {
        let reg = FakeRegisters::new(0xFFFF_FFFF);
        reg.write_field(4, 3, 0b0111_1010).unwrap();
        assert_eq!(reg.read_field(4, 3).unwrap(), 0b010);
        assert_eq!(reg.read(), 0xFFFF_FFAF);
    }

    #[test]
    fn rmw_interrupt_race_loses_isr_bit_while_bsrr_preserves_both() {
        let race = simulate_rmw_interrupt_race(5, 7).unwrap();
        assert!(race.main_bit_preserved);
        assert!(
            !race.isr_bit_preserved,
            "RMW không khóa bị ghi đè mất bit ISR"
        );

        let safe = simulate_bsrr_interrupt_safe(5, 7).unwrap();
        assert!(safe.main_bit_preserved);
        assert!(safe.isr_bit_preserved);
        assert_eq!(safe.odr_reads, 0, "BSRR không cần đọc ODR");
    }

    #[test]
    fn bsrr_set_has_priority_over_reset_per_stm32_spec() {
        let port = GpioPortRegs::new();
        port.write_bsrr((1 << 5) | (1 << (5 + 16)));
        assert_eq!(port.odr.read(), 1 << 5);
        port.write_bsrr(1 << (5 + 16));
        assert_eq!(port.odr.read(), 0);
    }

    #[test]
    fn critical_section_restores_irq_state_via_raii_drop() {
        let irq_masked = Cell::new(false);
        let result = with_critical_section(&irq_masked, |_cs| {
            assert!(irq_masked.get(), "bên trong vùng găng phải tắt ngắt");
            42
        });
        assert_eq!(result, 42);
        assert!(
            !irq_masked.get(),
            "thoát vùng găng phải trả lại trạng thái cũ"
        );

        // Kiểm tra vùng găng lồng nhau bảo toàn cờ trước đó = true
        irq_masked.set(true);
        with_critical_section(&irq_masked, |_| {
            assert!(irq_masked.get());
        });
        assert!(irq_masked.get());
    }

    // ---------- 2. Typestate GPIO & Singleton ----------
    #[test]
    fn gpio_pin_typestate_is_zero_cost() {
        assert_eq!(core::mem::size_of::<Pin<Unconfigured>>(), 1);
        assert_eq!(core::mem::size_of::<Pin<Output>>(), 1);
        assert_eq!(core::mem::size_of::<Pin<Input<PullUp>>>(), 1);
        assert_eq!(core::mem::size_of::<Pin<Analog>>(), 1);
    }

    #[test]
    fn gpio_mode_transitions_write_moder_and_pupdr() {
        let _guard = SINGLETON_LOCK.lock().unwrap();
        Peripherals::reset_for_test();
        let p = Peripherals::take().unwrap();
        let port = GpioPortRegs::new();

        let out = p.pa5.into_output(&port).unwrap();
        assert_eq!(port.moder.read_field(10, 2).unwrap(), 0b01);
        assert_eq!(port.pupdr.read_field(10, 2).unwrap(), 0b00);

        let pu = out.into_pull_up_input(&port).unwrap();
        assert_eq!(port.moder.read_field(10, 2).unwrap(), 0b00);
        assert_eq!(port.pupdr.read_field(10, 2).unwrap(), 0b01);

        let pd = pu.into_pull_down_input(&port).unwrap();
        assert_eq!(port.pupdr.read_field(10, 2).unwrap(), 0b10);

        let analog = pd.into_analog(&port).unwrap();
        assert_eq!(port.moder.read_field(10, 2).unwrap(), 0b11);
        assert_eq!(analog.number(), 5);
        Peripherals::reset_for_test();
    }

    #[test]
    fn board_led_and_button_implement_hal_traits() {
        let cs_flag = Cell::new(false);
        let irq_masked = Cell::new(false);
        let p =
            with_critical_section(&irq_masked, |cs| Peripherals::take_in_cs(&cs_flag, cs)).unwrap();
        let port = GpioPortRegs::new();

        let mut led = BoardLed::new(&port, p.pa5.into_output(&port).unwrap());
        led.set_high().unwrap();
        assert_eq!(port.odr.read(), 1 << 5);
        led.set_low().unwrap();
        assert_eq!(port.odr.read(), 0);

        let mut raw_led = led.release();
        with_critical_section(&irq_masked, |cs| raw_led.toggle_in_cs(&port, cs)).unwrap();
        assert_eq!(port.odr.read(), 1 << 5);

        port.idr.write(1 << 13);
        let btn = BoardButton::new(&port, p.pc13.into_pull_up_input(&port).unwrap());
        assert!(btn.is_high().unwrap());
        assert!(!btn.is_low().unwrap());
    }

    #[test]
    fn floating_input_uses_explicit_unchecked_read() {
        let cs_flag = Cell::new(false);
        let irq_masked = Cell::new(false);
        let p =
            with_critical_section(&irq_masked, |cs| Peripherals::take_in_cs(&cs_flag, cs)).unwrap();
        let port = GpioPortRegs::new();
        port.idr.write(1 << 2);
        let floating = p.pa2.into_floating_input(&port).unwrap();
        assert!(floating.read_floating_unchecked(&port).unwrap());
    }

    #[test]
    fn singleton_hands_out_peripherals_strictly_once() {
        let _guard = SINGLETON_LOCK.lock().unwrap();
        Peripherals::reset_for_test();
        assert!(Peripherals::take().is_ok());
        assert_eq!(
            Peripherals::take().err(),
            Some(EmbeddedError::PeripheralAlreadyTaken)
        );
        Peripherals::reset_for_test();

        let cs_flag = Cell::new(false);
        let irq = Cell::new(false);
        with_critical_section(&irq, |cs| {
            assert!(Peripherals::take_in_cs(&cs_flag, cs).is_ok());
            assert_eq!(
                Peripherals::take_in_cs(&cs_flag, cs).err(),
                Some(EmbeddedError::PeripheralAlreadyTaken)
            );
        });
    }

    // ---------- 3. Q16.16 Fixed-Point & PI Controller ----------
    #[test]
    fn q16_exact_add_sub_and_checked_overflow() {
        let a = Q16::from_int(12);
        let b = Q16::from_int(5);
        assert_eq!(a + b, Q16::from_int(17));
        assert_eq!(a - b, Q16::from_int(7));
        assert_eq!(
            Q16::MAX.checked_add(Q16::ONE),
            Err(EmbeddedError::FixedPointOverflow { op: "add" })
        );
        assert_eq!(
            Q16::MIN.checked_sub(Q16::ONE),
            Err(EmbeddedError::FixedPointOverflow { op: "sub" })
        );
    }

    #[test]
    fn q16_mul_div_precision_and_div_by_zero() {
        let a = Q16::from_real(3.5);
        let b = Q16::from_real(2.25);
        assert!(((a * b).into_real() - 7.875).abs() < 1.0 / 65536.0);
        assert!(((a / b).into_real() - (3.5 / 2.25)).abs() < 1.0 / 65536.0);
        assert_eq!(a.checked_div(Q16::ZERO), Err(EmbeddedError::DivisionByZero));
        assert_eq!(
            Q16::from_int(1000).checked_mul(Q16::from_int(100)),
            Err(EmbeddedError::FixedPointOverflow { op: "mul" })
        );
    }

    #[test]
    fn q16_integer_formatting_handles_negative_fractions_and_rounding_carry() {
        assert_eq!(Q16::from_real(25.3125).format_fixed_3(), "25.313");
        assert_eq!(Q16::from_real(-0.25).format_fixed_3(), "-0.250");
        assert_eq!(Q16::ZERO.format_fixed_3(), "0.000");
        // 0.999985 làm tròn 3 chữ số -> 1.000 chứ không phải 0.1000
        assert_eq!(Q16(65535).format_fixed_3(), "1.000");
    }

    #[test]
    fn adc_to_celsius_boundaries_monotonicity_and_range_check() {
        assert!((adc_to_celsius(0).unwrap().into_real() - (-40.0)).abs() < 0.01);
        assert!((adc_to_celsius(4095).unwrap().into_real() - 125.0).abs() < 0.05);
        assert_eq!(
            adc_to_celsius(4096),
            Err(EmbeddedError::AdcOutOfRange {
                raw: 4096,
                max: 4095
            })
        );
        let mut prev = adc_to_celsius(0).unwrap();
        for adc in (100..4096).step_by(100) {
            let now = adc_to_celsius(adc as u16).unwrap();
            assert!(now > prev);
            prev = now;
        }
    }

    #[test]
    fn moving_average_warms_up_and_avoids_sum_overflow() {
        let mut avg: MovingAverage<4> = MovingAverage::new();
        assert_eq!(avg.push_sample(Q16::from_int(10)), Q16::from_int(10));
        assert_eq!(avg.push_sample(Q16::from_int(20)), Q16::from_int(15));
        assert_eq!(avg.push_sample(Q16::from_int(30)), Q16::from_int(20));
        assert_eq!(avg.push_sample(Q16::from_int(20)), Q16::from_int(20));
        assert_eq!(avg.push_sample(Q16::from_int(10)), Q16::from_int(20));

        // 4 giá trị lớn 20_000 cộng lại thành 80_000 (tràn i32 Q16 nếu không tích lũy bằng i64)
        let mut big: MovingAverage<4> = MovingAverage::new();
        for _ in 0..4 {
            assert_eq!(
                big.push_sample(Q16::from_int(20_000)),
                Q16::from_int(20_000)
            );
        }
    }

    #[test]
    fn fixed_pi_controller_clamps_output_and_anti_windup() {
        let mut pi = FixedPiController::new(
            Q16::from_int(2),
            Q16::from_int(1),
            Q16::ZERO,
            Q16::from_int(100),
        );
        for _ in 0..20 {
            let out = pi.step(Q16::from_int(50), Q16::from_int(0), Q16::from_int(1));
            assert!(out <= Q16::from_int(100));
            assert!(pi.integral() <= Q16::from_int(100));
        }
        // Khi đo cao hơn điểm đặt, đầu ra không giảm dưới 0
        let cooled = pi.step(Q16::from_int(10), Q16::from_int(120), Q16::from_int(1));
        assert_eq!(cooled, Q16::ZERO);
    }

    // ---------- 4. RingBuffer, SpscQueue, Debouncer, UART, Watchdog ----------
    #[test]
    fn ring_buffer_fifo_backpressure_and_wrap() {
        let mut rb: RingBuffer<3> = RingBuffer::new();
        assert_eq!(rb.capacity(), 3);
        rb.push(10).unwrap();
        rb.push(20).unwrap();
        rb.push(30).unwrap();
        assert_eq!(rb.push(40), Err(EmbeddedError::BufferFull { dropped: 40 }));
        assert_eq!(rb.pop(), Some(10));
        rb.push(40).unwrap();
        assert_eq!(
            [rb.pop(), rb.pop(), rb.pop(), rb.pop()],
            [Some(20), Some(30), Some(40), None]
        );
    }

    #[test]
    fn ring_buffer_overwrite_drops_oldest_only() {
        let mut rb: RingBuffer<3> = RingBuffer::new();
        for b in [1u8, 2, 3] {
            rb.push(b).unwrap();
        }
        assert_eq!(rb.push_overwrite(4), Some(1));
        assert_eq!(rb.push_overwrite(5), Some(2));
        assert_eq!([rb.pop(), rb.pop(), rb.pop()], [Some(3), Some(4), Some(5)]);
    }

    #[test]
    fn spsc_queue_holds_n_minus_one_and_wraps() {
        let q: SpscQueue<4> = SpscQueue::new();
        assert_eq!(q.capacity(), 3);
        assert!(q.is_empty());
        for b in [10u8, 20, 30] {
            q.push(b).unwrap();
        }
        assert_eq!(q.len(), 3);
        assert_eq!(q.push(40), Err(EmbeddedError::BufferFull { dropped: 40 }));
        assert_eq!(q.pop(), Some(10));
        q.push(40).unwrap();
        assert_eq!(
            [q.pop(), q.pop(), q.pop(), q.pop()],
            [Some(20), Some(30), Some(40), None]
        );
    }

    #[test]
    fn spsc_queue_transfers_10000_bytes_across_producer_and_consumer_threads() {
        let q: SpscQueue<64> = SpscQueue::new();
        let total = 10_000usize;
        std::thread::scope(|s| {
            s.spawn(|| {
                for i in 0..total {
                    let byte = (i & 0xFF) as u8;
                    while q.push(byte).is_err() {
                        std::thread::yield_now();
                    }
                }
            });
            let mut received = 0usize;
            while received < total {
                if let Some(byte) = q.pop() {
                    assert_eq!(byte, (received & 0xFF) as u8);
                    received += 1;
                } else {
                    std::thread::yield_now();
                }
            }
        });
        assert!(q.is_empty());
    }

    #[test]
    fn debouncer_rejects_zero_threshold_and_filters_contact_bounce() {
        assert_eq!(
            Debouncer::new(0),
            Err(EmbeddedError::InvalidThreshold { threshold: 0 })
        );
        let mut d = Debouncer::new(3).unwrap();
        for m in [true, false, true, false, true, true] {
            assert_eq!(d.update(m), None);
        }
        assert_eq!(d.update(true), Some(true));
        assert_eq!(d.update(true), None);
        assert!(d.state());
    }

    #[test]
    fn uart_frame_decoder_parses_valid_frame_and_recovers_after_bad_crc() {
        let mut wire = [0u8; 35];
        let n = UartFrameDecoder::encode_frame(b"PING", &mut wire).unwrap();
        let mut dec = UartFrameDecoder::new();

        // Chèn rác trước byte đồng bộ 0xAA
        assert_eq!(dec.feed_byte(0x00), FrameStatus::Pending);
        assert_eq!(dec.feed_byte(0x55), FrameStatus::Pending);

        // Làm hỏng byte CRC cuối khung đầu
        let mut corrupt = wire;
        corrupt[n - 1] ^= 0xFF;
        for &b in &corrupt[..n - 1] {
            assert_eq!(dec.feed_byte(b), FrameStatus::Pending);
        }
        assert!(matches!(
            dec.feed_byte(corrupt[n - 1]),
            FrameStatus::Error(EmbeddedError::InvalidFrame { .. })
        ));

        // Khung kế tiếp hợp lệ phải phục hồi bình thường
        let mut last = FrameStatus::Pending;
        for &b in &wire[..n] {
            last = dec.feed_byte(b);
        }
        match last {
            FrameStatus::Complete(frame) => assert_eq!(frame.as_slice(), b"PING"),
            other => panic!("kỳ vọng Complete, nhận {other:?}"),
        }
    }

    #[test]
    fn uart_frame_rejects_invalid_length() {
        let mut dec = UartFrameDecoder::new();
        assert_eq!(
            dec.feed_byte(UartFrameDecoder::SYNC_BYTE),
            FrameStatus::Pending
        );
        assert!(matches!(
            dec.feed_byte(0),
            FrameStatus::Error(EmbeddedError::InvalidFrame { .. })
        ));
        assert_eq!(
            dec.feed_byte(UartFrameDecoder::SYNC_BYTE),
            FrameStatus::Pending
        );
        assert!(matches!(
            dec.feed_byte(33),
            FrameStatus::Error(EmbeddedError::InvalidFrame { .. })
        ));
    }

    #[test]
    fn watchdog_detects_missed_deadline() {
        let mut wdt = Watchdog::new(50, 100);
        assert!(wdt.check(150).is_ok());
        assert_eq!(
            wdt.check(151),
            Err(EmbeddedError::WatchdogExpired {
                elapsed_ticks: 51,
                timeout_ticks: 50
            })
        );
        wdt.feed(150);
        assert!(wdt.check(200).is_ok());
    }

    #[test]
    fn uart_frame_encoder_validates_payload_bounds() {
        let mut out = [0u8; 35];
        assert!(matches!(
            UartFrameDecoder::encode_frame(&[], &mut out),
            Err(EmbeddedError::InvalidFrame { .. })
        ));
        assert!(matches!(
            UartFrameDecoder::encode_frame(&[1u8; 33], &mut out),
            Err(EmbeddedError::InvalidFrame { .. })
        ));
        let len = UartFrameDecoder::encode_frame(&[0x42; 32], &mut out).unwrap();
        assert_eq!(len, 35);
    }

    #[test]
    fn q16_saturating_and_neg_preserve_bounds() {
        assert_eq!(Q16::MAX + Q16::ONE, Q16::MAX);
        assert_eq!(Q16::MIN - Q16::ONE, Q16::MIN);
        assert_eq!(-Q16::from_int(15), Q16::from_int(-15));
        assert_eq!(-Q16::MIN, Q16::MAX);
    }

    #[test]
    fn mmio_read_write_counts_track_every_volatile_access() {
        let reg = FakeRegisters::new(0);
        reg.write(0xAA);
        reg.write(0x55);
        assert_eq!(reg.write_count(), 2);
        assert_eq!(reg.read(), 0x55);
        assert_eq!(reg.read_count(), 1);
    }

    #[test]
    fn pin_out_of_port_range_returns_error() {
        assert_eq!(
            Pin::<Unconfigured>::new(16).err(),
            Some(EmbeddedError::InvalidPinNumber { pin: 16 })
        );
        assert_eq!(
            simulate_rmw_interrupt_race(16, 0),
            Err(EmbeddedError::InvalidPinNumber { pin: 16 })
        );
        assert_eq!(
            simulate_bsrr_interrupt_safe(0, 16),
            Err(EmbeddedError::InvalidPinNumber { pin: 16 })
        );
    }
}
