//! Chương 67 — FPGA & Thiết kế phần cứng số bằng Rust:
//! Logic 4 trạng thái (`0`/`1`/`X`/`Z`), bảng tra cứu `LUT-4`/`LUT-6`,
//! bus định chiều rộng lúc biên dịch `Bits<W>`, đánh đổi diện tích–tốc độ
//! (Ripple-Carry vs Kogge–Stone Carry-Lookahead), mạch tuần tự & kiểm soát
//! miền xung nhịp qua Typestate (`TwoFlopSynchronizer`), đường ống kèm bắt tay
//! `Valid`/`Ready`, phân tích thời gian tĩnh (`STA`) và sinh mã Verilog RTL.
//!
//! Lõi thuần `std` (Rust 2024), tất định, `#![forbid(unsafe_code)]`, không cảnh báo mã chết.
//! Tinh thần lấy cảm hứng từ `rust-hdl` / `rhdl`: mô tả phần cứng bằng hệ thống
//! kiểu mạnh của Rust, kiểm chứng bằng `cargo test`, rồi mới sinh Verilog tổng hợp.

#![forbid(unsafe_code)]

use std::collections::{HashMap, VecDeque};
use std::marker::PhantomData;

pub use arithmetic::{
    AdderResult, full_adder, half_adder, lookahead_adder_8bit, ripple_adder_8bit,
};
pub use bits::Bits;
pub use cdc::{ClkFast, ClkSlow, ClockDomain, DomainSignal, TwoFlopSynchronizer};
pub use error::HardwareError;
pub use logic::{
    Lut4, Lut6, Signal, and_gate, mux2, nand_gate, nor_gate, not_gate, or_gate, resolve_bus,
    tri_buf, xor_gate,
};
pub use netlist::{Circuit, GateDelays, Node, TimingReport};
pub use pipeline::{
    HandshakePipeline, HandshakeStep, PipelineResult, run_pipelined, run_unpipelined,
    try_run_pipelined, try_run_unpipelined,
};
pub use sequential::{FlipFlopD, ShiftRegister, TrafficController, TrafficLight};

// ============================================================================
// 1. LỖI MIỀN PHẦN CỨNG CÓ CẤU TRÚC (Structured Hardware Errors)
// ============================================================================

pub mod error {
    use std::fmt;

    /// Các lỗi tường minh trong mô phỏng, kiểm tra bất biến mạch và sinh RTL.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum HardwareError {
        /// Giá trị không vừa độ rộng `W` bit của kiểu `Bits<W>`.
        BitWidthOverflow { value: u64, width: usize },
        /// Chỉ số hoặc lát cắt bit vượt ngoài độ rộng `W`.
        InvalidBitSlice {
            offset: usize,
            slice_width: usize,
            total_width: usize,
        },
        /// Số tầng đường ống bằng `0` không hợp lệ.
        InvalidPipelineStages { stages: usize },
        /// Đọc thanh ghi hoặc flip-flop trước khi reset (còn trạng thái `X`).
        UninitializedRegister { context: &'static str },
        /// Nút netlist tham chiếu tới chỉ số nút không tồn tại.
        InvalidNodeRef {
            node: usize,
            target: usize,
            total_nodes: usize,
        },
        /// Phát hiện vòng lặp tổ hợp (combinational loop) trong netlist.
        CombinationalLoop { cycle_node: usize },
        /// Mạch chưa gắn cổng đầu ra nào khi xuất báo cáo hoặc sinh Verilog.
        EmptyNetlistOutputs,
        /// Tên module Verilog không hợp lệ (rỗng hoặc chứa ký tự không hợp lệ).
        InvalidModuleName,
    }

    impl fmt::Display for HardwareError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::BitWidthOverflow { value, width } => {
                    write!(f, "giá trị {value} vượt quá độ rộng {width} bit")
                }
                Self::InvalidBitSlice {
                    offset,
                    slice_width,
                    total_width,
                } => write!(
                    f,
                    "lát cắt bit (offset={offset}, width={slice_width}) vượt biên {total_width} bit"
                ),
                Self::InvalidPipelineStages { stages } => {
                    write!(f, "số tầng đường ống ({stages}) phải >= 1")
                }
                Self::UninitializedRegister { context } => {
                    write!(f, "thanh ghi `{context}` chưa reset (đang ở trạng thái X)")
                }
                Self::InvalidNodeRef {
                    node,
                    target,
                    total_nodes,
                } => write!(
                    f,
                    "nút {node} tham chiếu tới nút {target} ngoài biên 0..{total_nodes}"
                ),
                Self::CombinationalLoop { cycle_node } => {
                    write!(f, "phát hiện vòng lặp tổ hợp đi qua nút {cycle_node}")
                }
                Self::EmptyNetlistOutputs => {
                    write!(f, "netlist chưa khai báo cổng đầu ra nào")
                }
                Self::InvalidModuleName => {
                    write!(f, "tên module Verilog không hợp lệ")
                }
            }
        }
    }

    impl std::error::Error for HardwareError {}
}

// ============================================================================
// 2. TÍN HIỆU 4 TRẠNG THÁI, CỔNG LOGIC & BẢNG TRA CỨU FPGA (`LUT-4`, `LUT-6`)
// ============================================================================

pub mod logic {
    /// Tín hiệu số chuẩn IEEE 1364 (4 giá trị): `Low` (0), `High` (1),
    /// `X` (không xác định / xung đột hai nguồn lái), và `Z` (trở kháng cao / thả nổi).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum Signal {
        Low,
        High,
        /// Không xác định — thanh ghi chưa reset, dây hở hoặc ngắn mạch bus.
        X,
        /// Trở kháng cao — đầu ra bộ đệm ba trạng thái đang ngắt kết nối khỏi dây.
        Z,
    }

    impl Signal {
        /// Chuyển từ `bool` nhị phân sang `Signal`.
        pub const fn from_bool(b: bool) -> Signal {
            if b { Signal::High } else { Signal::Low }
        }

        /// Trả về `Some(bool)` nếu tín hiệu xác định (`Low`/`High`), `None` nếu `X`/`Z`.
        pub const fn to_bool(self) -> Option<bool> {
            match self {
                Signal::High => Some(true),
                Signal::Low => Some(false),
                Signal::X | Signal::Z => None,
            }
        }

        /// Ký tự chuẩn Verilog-2001 đại diện cho trạng thái logic.
        pub const fn as_verilog_char(self) -> char {
            match self {
                Signal::Low => '0',
                Signal::High => '1',
                Signal::X => 'x',
                Signal::Z => 'z',
            }
        }
    }

    /// Cổng đảo (`NOT`). Đầu vào `X` hoặc `Z` đưa qua cổng CMOS đều cho `X`.
    pub fn not_gate(a: Signal) -> Signal {
        match a {
            Signal::High => Signal::Low,
            Signal::Low => Signal::High,
            Signal::X | Signal::Z => Signal::X,
        }
    }

    /// Cổng `AND` 4 trạng thái: `0` là giá trị điều khiển nên `0 AND X = 0` và `0 AND Z = 0`.
    pub fn and_gate(a: Signal, b: Signal) -> Signal {
        match (a, b) {
            (Signal::Low, _) | (_, Signal::Low) => Signal::Low,
            (Signal::High, Signal::High) => Signal::High,
            _ => Signal::X,
        }
    }

    /// Cổng `OR` 4 trạng thái: `1` là giá trị điều khiển nên `1 OR X = 1` và `1 OR Z = 1`.
    pub fn or_gate(a: Signal, b: Signal) -> Signal {
        match (a, b) {
            (Signal::High, _) | (_, Signal::High) => Signal::High,
            (Signal::Low, Signal::Low) => Signal::Low,
            _ => Signal::X,
        }
    }

    /// Cổng `XOR`: không có giá trị điều khiển nên bất kỳ đầu vào `X`/`Z` nào đều cho `X`.
    pub fn xor_gate(a: Signal, b: Signal) -> Signal {
        match (a.to_bool(), b.to_bool()) {
            (Some(x), Some(y)) => Signal::from_bool(x ^ y),
            _ => Signal::X,
        }
    }

    /// Cổng `NAND` — cổng phổ dụng dựng được mọi hàm tổ hợp (4 transistor CMOS).
    pub fn nand_gate(a: Signal, b: Signal) -> Signal {
        not_gate(and_gate(a, b))
    }

    /// Cổng `NOR` — cổng phổ dụng đối ngẫu của `NAND`.
    pub fn nor_gate(a: Signal, b: Signal) -> Signal {
        not_gate(or_gate(a, b))
    }

    /// Bộ chọn kênh 2-1 (`if sel { when1 } else { when0 }` trong phần cứng).
    pub fn mux2(sel: Signal, when0: Signal, when1: Signal) -> Signal {
        or_gate(and_gate(not_gate(sel), when0), and_gate(sel, when1))
    }

    /// Bộ đệm ba trạng thái (`tri-state buffer`): phát `Z` khi `enable = Low`.
    pub fn tri_buf(enable: Signal, data: Signal) -> Signal {
        match enable {
            Signal::Low => Signal::Z,
            Signal::High => match data {
                Signal::Low => Signal::Low,
                Signal::High => Signal::High,
                Signal::X | Signal::Z => Signal::X,
            },
            Signal::X | Signal::Z => Signal::X,
        }
    }

    /// Hợp nhất nhiều nguồn lái trên một dây chung (phát hiện xung đột bus `High + Low → X`).
    pub fn resolve_bus(drivers: &[Signal]) -> Signal {
        let mut active: Option<Signal> = None;
        for &drv in drivers {
            match drv {
                Signal::Z => continue,
                Signal::X => return Signal::X,
                Signal::Low | Signal::High => match active {
                    None => active = Some(drv),
                    Some(prev) if prev == drv => {}
                    Some(_) => return Signal::X,
                },
            }
        }
        active.unwrap_or(Signal::Z)
    }

    fn eval_lut_table<const K: usize>(table: u64, inputs: &[Signal; K]) -> Signal {
        let num_entries = 1usize << K;
        let mut fixed_mask = 0usize;
        let mut fixed_vals = 0usize;
        for (bit_idx, &sig) in inputs.iter().enumerate() {
            if let Some(v) = sig.to_bool() {
                fixed_mask |= 1 << bit_idx;
                if v {
                    fixed_vals |= 1 << bit_idx;
                }
            }
        }

        let mut seen_low = false;
        let mut seen_high = false;
        for idx in 0..num_entries {
            if (idx & fixed_mask) != fixed_vals {
                continue;
            }
            if ((table >> idx) & 1) == 1 {
                seen_high = true;
            } else {
                seen_low = true;
            }
            if seen_low && seen_high {
                return Signal::X;
            }
        }
        if seen_high { Signal::High } else { Signal::Low }
    }

    /// Bảng tra cứu 4 đầu vào (`LUT-4`, 16 bit SRAM) — phần tử tổ hợp nền của FPGA cổ điển.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Lut4 {
        pub init: u16,
    }

    impl Lut4 {
        /// Tạo `LUT-4` trực tiếp từ giá trị khởi tạo 16 bit.
        pub const fn new(init: u16) -> Self {
            Self { init }
        }

        /// Tổng hợp bảng chân trị 16 bit từ bất kỳ hàm logic 4 biến nào.
        pub fn from_fn<F: Fn(bool, bool, bool, bool) -> bool>(f: F) -> Self {
            let mut init = 0u16;
            for idx in 0..16u16 {
                let i0 = (idx & 1) != 0;
                let i1 = ((idx >> 1) & 1) != 0;
                let i2 = ((idx >> 2) & 1) != 0;
                let i3 = ((idx >> 3) & 1) != 0;
                if f(i0, i1, i2, i3) {
                    init |= 1 << idx;
                }
            }
            Self { init }
        }

        /// Mô phỏng đầu ra của `LUT-4` với xử lý chính xác các tổ hợp chứa `X`/`Z`.
        pub fn eval(&self, inputs: [Signal; 4]) -> Signal {
            eval_lut_table(self.init as u64, &inputs)
        }
    }

    /// Bảng tra cứu 6 đầu vào (`LUT-6`, 64 bit SRAM) — kiến trúc chuẩn của FPGA hiện đại.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Lut6 {
        pub init: u64,
    }

    impl Lut6 {
        /// Tạo `LUT-6` trực tiếp từ giá trị khởi tạo 64 bit.
        pub const fn new(init: u64) -> Self {
            Self { init }
        }

        /// Tổng hợp bảng chân trị 64 bit từ bất kỳ hàm logic 6 biến nào.
        pub fn from_fn<F: Fn([bool; 6]) -> bool>(f: F) -> Self {
            let mut init = 0u64;
            for idx in 0..64u32 {
                let mut bits = [false; 6];
                for (b, slot) in bits.iter_mut().enumerate() {
                    *slot = ((idx >> b) & 1) != 0;
                }
                if f(bits) {
                    init |= 1u64 << idx;
                }
            }
            Self { init }
        }

        /// Mô phỏng đầu ra của `LUT-6` với xử lý lan truyền `X` theo khai triển Shannon.
        pub fn eval(&self, inputs: [Signal; 6]) -> Signal {
            eval_lut_table(self.init, &inputs)
        }
    }
}

// ============================================================================
// 3. BUS ĐỊNH CHIỀU RỘNG TĨNH `Bits<const W: usize>` (Compile-Time Width Safety)
// ============================================================================

pub mod bits {
    use super::{HardwareError, Signal};

    /// Dây bus không dấu có độ rộng `W` bit (`1..=64`) được kiểm tra lúc biên dịch.
    ///
    /// Khác với Verilog (tự động cắt cụt âm thầm khi gán bus 8 bit vào bus 4 bit),
    /// `Bits<8>` và `Bits<4>` là hai kiểu khác nhau hoàn toàn trong hệ thống kiểu Rust.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Bits<const W: usize> {
        raw: u64,
    }

    impl<const W: usize> Bits<W> {
        const VALID_WIDTH: () = assert!(W >= 1 && W <= 64, "Bits<W> yêu cầu 1 <= W <= 64");

        /// Mặt nạ `W` bit thấp toàn `1`.
        pub const fn mask() -> u64 {
            let () = Self::VALID_WIDTH;
            if W == 64 { u64::MAX } else { (1u64 << W) - 1 }
        }

        /// Giá trị `0` có độ rộng `W` bit.
        pub const ZERO: Self = {
            let () = Self::VALID_WIDTH;
            Self { raw: 0 }
        };

        /// Tạo bus `W` bit và kiểm tra không vượt quá `2^W - 1`.
        pub const fn checked_new(value: u64) -> Result<Self, HardwareError> {
            if value > Self::mask() {
                return Err(HardwareError::BitWidthOverflow { value, width: W });
            }
            Ok(Self { raw: value })
        }

        /// Tạo bus `W` bit bằng cách cắt cụt tường minh các bit cao hơn `W - 1`.
        pub const fn wrapping_new(value: u64) -> Self {
            Self {
                raw: value & Self::mask(),
            }
        }

        /// Giá trị số nguyên thô đã chuẩn hóa trong phạm vi `W` bit.
        pub const fn value(self) -> u64 {
            self.raw
        }

        /// Đọc giá trị bit thứ `index` (`0` là LSB).
        pub const fn bit(self, index: usize) -> Result<Signal, HardwareError> {
            if index >= W {
                return Err(HardwareError::InvalidBitSlice {
                    offset: index,
                    slice_width: 1,
                    total_width: W,
                });
            }
            Ok(Signal::from_bool(((self.raw >> index) & 1) != 0))
        }

        /// Cộng hai bus `W` bit có tràn vòng tự nhiên giống phần cứng.
        pub const fn wrapping_add(self, rhs: Self) -> Self {
            Self {
                raw: self.raw.wrapping_add(rhs.raw) & Self::mask(),
            }
        }

        /// Cộng hai bus `W` bit trả về `(tổng W bit, cờ nhớ carry_out)`.
        pub const fn add_with_carry(self, rhs: Self) -> (Self, bool) {
            let (sum_u64, overflow_u64) = self.raw.overflowing_add(rhs.raw);
            let masked = sum_u64 & Self::mask();
            let carry = if W == 64 {
                overflow_u64
            } else {
                (sum_u64 >> W) != 0
            };
            (Self { raw: masked }, carry)
        }

        /// Đổi độ rộng sang `M` bit (mở rộng không dấu nếu `M > W`, cắt cụt tường minh nếu `M < W`).
        pub const fn resize<const M: usize>(self) -> Bits<M> {
            Bits::<M>::wrapping_new(self.raw)
        }

        /// Trích một dải bit liên tiếp `[offset .. offset + OUT)` thành bus `Bits<OUT>`.
        pub const fn slice<const OFFSET: usize, const OUT: usize>(
            self,
        ) -> Result<Bits<OUT>, HardwareError> {
            if OFFSET.saturating_add(OUT) > W {
                return Err(HardwareError::InvalidBitSlice {
                    offset: OFFSET,
                    slice_width: OUT,
                    total_width: W,
                });
            }
            Ok(Bits::<OUT>::wrapping_new(self.raw >> OFFSET))
        }

        /// Phép `AND` từng bit trên hai bus cùng độ rộng `W`.
        pub const fn bit_and(self, rhs: Self) -> Self {
            Self {
                raw: self.raw & rhs.raw,
            }
        }

        /// Phép `OR` từng bit trên hai bus cùng độ rộng `W`.
        pub const fn bit_or(self, rhs: Self) -> Self {
            Self {
                raw: self.raw | rhs.raw,
            }
        }

        /// Phép `XOR` từng bit trên hai bus cùng độ rộng `W`.
        pub const fn bit_xor(self, rhs: Self) -> Self {
            Self {
                raw: self.raw ^ rhs.raw,
            }
        }

        /// Phép đảo bit `NOT` giữ nguyên mặt nạ `W` bit.
        pub const fn bit_not(self) -> Self {
            Self {
                raw: (!self.raw) & Self::mask(),
            }
        }

        /// Tính bit chẵn lẻ (`XOR` toàn bộ `W` bit).
        pub const fn parity(self) -> Signal {
            Signal::from_bool(self.raw.count_ones() % 2 == 1)
        }
    }
}

// ============================================================================
// 4. MẠCH TỔ HỢP & ĐÁNH ĐỔI DIỆN TÍCH – TỐC ĐỘ (Ripple vs Kogge–Stone)
// ============================================================================

pub mod arithmetic {
    use super::logic::{Signal, and_gate, or_gate, xor_gate};

    /// Bộ cộng bán phần (`half adder`): cộng 2 bit cho `(sum, carry)`.
    pub fn half_adder(a: Signal, b: Signal) -> (Signal, Signal) {
        (xor_gate(a, b), and_gate(a, b))
    }

    /// Bộ cộng toàn phần (`full adder`): cộng 2 bit và bit nhớ vào `carry_in`.
    pub fn full_adder(a: Signal, b: Signal, carry_in: Signal) -> (Signal, Signal) {
        let (t1, n1) = half_adder(a, b);
        let (sum, n2) = half_adder(t1, carry_in);
        (sum, or_gate(n1, n2))
    }

    /// Kết quả cộng kèm số liệu vật lý: độ sâu đường cổng và tổng số cổng 2 đầu vào.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct AdderResult {
        pub sum: u16,
        pub overflow: bool,
        /// Độ sâu chuỗi cổng dài nhất — quyết định tần số xung nhịp tối đa `f_max`.
        pub gate_depth: usize,
        /// Tổng số cổng logic 2 đầu vào — phản ánh trực tiếp diện tích silicon/LUT.
        pub gate_count: usize,
    }

    /// Bộ cộng nhớ nối tiếp 8 bit (`Ripple-Carry Adder`):
    /// Diện tích nhỏ nhất (`5 * 8 = 40` cổng), nhưng bit nhớ chảy tuần tự qua `24` tầng.
    pub fn ripple_adder_8bit(a: u8, b: u8) -> AdderResult {
        let mut carry = Signal::Low;
        let mut sum = 0u16;
        for i in 0..8 {
            let bit_a = Signal::from_bool((a >> i) & 1 == 1);
            let bit_b = Signal::from_bool((b >> i) & 1 == 1);
            let (s, c) = full_adder(bit_a, bit_b, carry);
            if s == Signal::High {
                sum |= 1 << i;
            }
            carry = c;
        }
        AdderResult {
            sum,
            overflow: carry == Signal::High,
            gate_depth: 8 * 3,
            gate_count: 8 * 5,
        }
    }

    /// Bộ cộng nhìn trước nhớ 8 bit dùng cây tiền tố song song **Kogge–Stone**:
    ///
    /// - Tầng 0 (1 tầng cổng): `G = a & b`, `P = a ^ b` (`16` cổng).
    /// - Ba tầng tiền tố khoảng cách `1`, `2`, `4` (mỗi tầng 2 cấp cổng `AND` + `OR`)
    ///   tính toàn bộ bit nhớ song song trong độ sâu $O(\log_2 n)$.
    /// - Tầng tổng cuối (1 tầng cổng): `sum[i] = P[i] ^ carry[i]` (`8` cổng).
    ///
    /// Tổng cộng `68` cổng nhưng độ sâu chỉ còn `8` tầng (nhanh gấp `3×` bản nối tiếp).
    pub fn lookahead_adder_8bit(a: u8, b: u8) -> AdderResult {
        let mut g = [false; 8];
        let mut p = [false; 8];
        for i in 0..8 {
            let ba = ((a >> i) & 1) == 1;
            let bb = ((b >> i) & 1) == 1;
            g[i] = ba && bb;
            p[i] = ba ^ bb;
        }

        let initial_p = p;

        // Tầng tiền tố 1 (bước 1): G1[i] = G0[i] | (P0[i] & G0[i-1])
        let mut g1 = g;
        let mut p1 = p;
        for i in 1..8 {
            g1[i] = g[i] || (p[i] && g[i - 1]);
            if i >= 2 {
                p1[i] = p[i] && p[i - 1];
            }
        }

        // Tầng tiền tố 2 (bước 2): G2[i] = G1[i] | (P1[i] & G1[i-2])
        let mut g2 = g1;
        let mut p2 = p1;
        for i in 2..8 {
            g2[i] = g1[i] || (p1[i] && g1[i - 2]);
            if i >= 4 {
                p2[i] = p1[i] && p1[i - 2];
            }
        }

        // Tầng tiền tố 3 (bước 4): G3[i] = G2[i] | (P2[i] & G2[i-4])
        let mut g3 = g2;
        for i in 4..8 {
            g3[i] = g2[i] || (p2[i] && g2[i - 4]);
        }

        // g3[i] chính là carry-out từ bit i (tức carry-in của bit i + 1)
        let mut sum = 0u16;
        for (i, &pi) in initial_p.iter().enumerate() {
            let carry_in = if i == 0 { false } else { g3[i - 1] };
            if pi ^ carry_in {
                sum |= 1 << i;
            }
        }

        AdderResult {
            sum,
            overflow: g3[7],
            gate_depth: 8,
            gate_count: 68,
        }
    }
}

// ============================================================================
// 5. MẠCH TUẦN TỰ — FLIP-FLOP, THANH GHI DỊCH & MÁY TRẠNG THÁI (FSM)
// ============================================================================

pub mod sequential {
    use super::{HardwareError, Signal};

    /// Flip-flop D: phần tử nhớ cơ bản của mạch tuần tự đồng bộ.
    ///
    /// Khi mới cấp điện chưa reset, giá trị `q` là `Signal::X`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct FlipFlopD {
        q: Signal,
    }

    impl Default for FlipFlopD {
        fn default() -> Self {
            Self::new()
        }
    }

    impl FlipFlopD {
        /// Khởi tạo ở trạng thái chưa xác định `Signal::X` giống silicon thật.
        pub const fn new() -> Self {
            Self { q: Signal::X }
        }

        /// Đọc trạng thái đầu ra hiện tại `Q`.
        pub const fn q(&self) -> Signal {
            self.q
        }

        /// Đọc giá trị `bool` hoặc báo lỗi nếu flip-flop chưa được reset (`X`/`Z`).
        pub const fn try_bool(&self, context: &'static str) -> Result<bool, HardwareError> {
            match self.q.to_bool() {
                Some(b) => Ok(b),
                None => Err(HardwareError::UninitializedRegister { context }),
            }
        }

        /// Chốt giá trị `d` tại sườn lên xung nhịp.
        pub fn rising_edge(&mut self, d: Signal) {
            self.q = d;
        }

        /// Chốt giá trị `d` chỉ khi `enable == Signal::High` (Clock-Enable Flip-Flop).
        pub fn rising_edge_en(&mut self, enable: Signal, d: Signal) {
            match enable {
                Signal::High => self.q = d,
                Signal::Low => {}
                Signal::X | Signal::Z => self.q = Signal::X,
            }
        }

        /// Đưa flip-flop về trạng thái xác định `Signal::Low`.
        pub fn reset(&mut self) {
            self.q = Signal::Low;
        }
    }

    /// Thanh ghi dịch `N` tầng (`N >= 1`) cập nhật đồng thời mọi flip-flop tại sườn xung nhịp.
    #[derive(Debug, Clone)]
    pub struct ShiftRegister<const N: usize> {
        flops: [FlipFlopD; N],
    }

    impl<const N: usize> Default for ShiftRegister<N> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<const N: usize> ShiftRegister<N> {
        const VALID_LEN: () = assert!(N >= 1, "ShiftRegister<N> yêu cầu N >= 1");

        /// Khởi tạo `N` flip-flop đều ở trạng thái `Signal::X`.
        pub fn new() -> Self {
            let () = Self::VALID_LEN;
            Self {
                flops: [FlipFlopD::new(); N],
            }
        }

        /// Đưa toàn bộ `N` tầng về `Signal::Low`.
        pub fn reset(&mut self) {
            for flop in &mut self.flops {
                flop.reset();
            }
        }

        /// Dịch 1 bit vào đầu thanh ghi và trả về bit đầu ra của tầng cuối cùng.
        ///
        /// Bắt buộc chép từ cuối về đầu `(1..N).rev()` để mô phỏng phép gán không chặn
        /// đồng thời (`<=` trong Verilog) thay vì ghi đè chuỗi xuống một flip-flop duy nhất.
        pub fn rising_edge(&mut self, input: Signal) -> Signal {
            for i in (1..N).rev() {
                let prev = self.flops[i - 1].q();
                self.flops[i].rising_edge(prev);
            }
            self.flops[0].rising_edge(input);
            self.flops[N - 1].q()
        }

        /// Ảnh chụp trạng thái hiện tại của cả `N` tầng từ đầu vào tới đầu ra.
        pub fn contents(&self) -> Vec<Signal> {
            self.flops.iter().map(|f| f.q()).collect()
        }
    }

    /// Bốn pha hợp lệ của bộ điều khiển đèn giao thông.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TrafficLight {
        Red,
        RedAmber,
        Green,
        Amber,
    }

    /// Máy trạng thái hữu hạn kiểu Moore điều khiển đèn giao thông tất định.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TrafficController {
        pub state: TrafficLight,
        pub counter: u8,
        pub durations: [u8; 4],
    }

    impl Default for TrafficController {
        fn default() -> Self {
            Self::new()
        }
    }

    impl TrafficController {
        /// Tạo bộ điều khiển với chu kỳ mặc định `[5, 1, 4, 2]`.
        pub const fn new() -> Self {
            Self {
                state: TrafficLight::Red,
                counter: 0,
                durations: [5, 1, 4, 2],
            }
        }

        /// Đưa máy trạng thái về pha `Red` ban đầu.
        pub fn reset(&mut self) {
            self.state = TrafficLight::Red;
            self.counter = 0;
        }

        const fn phase_index(&self) -> usize {
            match self.state {
                TrafficLight::Red => 0,
                TrafficLight::RedAmber => 1,
                TrafficLight::Green => 2,
                TrafficLight::Amber => 3,
            }
        }

        /// Tiến đúng một sườn xung nhịp và trả về trạng thái đèn mới.
        pub fn rising_edge(&mut self) -> TrafficLight {
            self.counter += 1;
            if self.counter >= self.durations[self.phase_index()] {
                self.counter = 0;
                self.state = match self.state {
                    TrafficLight::Red => TrafficLight::RedAmber,
                    TrafficLight::RedAmber => TrafficLight::Green,
                    TrafficLight::Green => TrafficLight::Amber,
                    TrafficLight::Amber => TrafficLight::Red,
                };
            }
            self.state
        }

        /// Bất biến an toàn: cấm tuyệt đối bước nhảy `Green → Red` hay bỏ qua pha đệm.
        pub const fn is_legal_transition(from: TrafficLight, to: TrafficLight) -> bool {
            use TrafficLight::{Amber, Green, Red, RedAmber};
            matches!(
                (from, to),
                (Red, Red)
                    | (Red, RedAmber)
                    | (RedAmber, RedAmber)
                    | (RedAmber, Green)
                    | (Green, Green)
                    | (Green, Amber)
                    | (Amber, Amber)
                    | (Amber, Red)
            )
        }
    }
}

// ============================================================================
// 6. TYPESTATE MIỀN XUNG NHỊP & BỘ ĐỒNG BỘ CDC 2 TẦNG (Clock Domain Crossing)
// ============================================================================

pub mod cdc {
    use super::PhantomData;
    use super::logic::Signal;
    use super::sequential::FlipFlopD;

    mod sealed {
        pub trait Domain {}
    }

    /// Trait niêm phong đại diện cho một miền xung nhịp độc lập.
    pub trait ClockDomain: sealed::Domain {}

    /// Miền xung nhịp nhanh (ví dụ giao diện mạng 250 MHz).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ClkFast;

    /// Miền xung nhịp chậm (ví dụ logic điều khiển 50 MHz).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ClkSlow;

    impl sealed::Domain for ClkFast {}
    impl sealed::Domain for ClkSlow {}
    impl ClockDomain for ClkFast {}
    impl ClockDomain for ClkSlow {}

    /// Tín hiệu mang thẻ kiểu miền xung nhịp `D` (chi phí bộ nhớ `0` byte qua `PhantomData`).
    ///
    /// Hai tín hiệu thuộc hai miền `ClkFast` và `ClkSlow` không thể kết hợp trực tiếp
    /// trong cổng logic tổ hợp mà phải đi qua bộ đồng bộ `TwoFlopSynchronizer`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct DomainSignal<D: ClockDomain, T> {
        value: T,
        _domain: PhantomData<D>,
    }

    impl<D: ClockDomain, T> DomainSignal<D, T> {
        /// Gắn thẻ miền xung nhịp `D` cho tín hiệu.
        pub const fn new(value: T) -> Self {
            Self {
                value,
                _domain: PhantomData,
            }
        }

        /// Đọc tham chiếu giá trị bên trong.
        pub const fn get(&self) -> &T {
            &self.value
        }

        /// Giải bọc lấy giá trị thuần.
        pub fn into_inner(self) -> T {
            self.value
        }

        /// Biến đổi giá trị mà vẫn bảo toàn miền xung nhịp `D`.
        pub fn map<U>(self, f: impl FnOnce(T) -> U) -> DomainSignal<D, U> {
            DomainSignal::new(f(self.value))
        }
    }

    /// Kết hợp hai tín hiệu **bắt buộc cùng một miền xung nhịp `D`** qua cổng logic 2 đầu vào.
    pub fn combine_in_domain<D: ClockDomain>(
        a: DomainSignal<D, Signal>,
        b: DomainSignal<D, Signal>,
        gate: fn(Signal, Signal) -> Signal,
    ) -> DomainSignal<D, Signal> {
        DomainSignal::new(gate(a.into_inner(), b.into_inner()))
    }

    /// Bộ đồng bộ hai tầng flip-flop (`2-FF Synchronizer`) giảm thiểu rủi ro bất ổn định
    /// (*metastability*) khi truyền tín hiệu điều khiển đơn bit từ miền `Src` sang miền `Dst`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TwoFlopSynchronizer<Src: ClockDomain, Dst: ClockDomain> {
        stage1: FlipFlopD,
        stage2: FlipFlopD,
        _domains: PhantomData<(Src, Dst)>,
    }

    impl<Src: ClockDomain, Dst: ClockDomain> Default for TwoFlopSynchronizer<Src, Dst> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<Src: ClockDomain, Dst: ClockDomain> TwoFlopSynchronizer<Src, Dst> {
        /// Khởi tạo bộ đồng bộ với cả hai tầng flip-flop ở trạng thái `Signal::X`.
        pub const fn new() -> Self {
            Self {
                stage1: FlipFlopD::new(),
                stage2: FlipFlopD::new(),
                _domains: PhantomData,
            }
        }

        /// Reset đồng bộ cả hai tầng flip-flop về `Signal::Low`.
        pub fn reset(&mut self) {
            self.stage1.reset();
            self.stage2.reset();
        }

        /// Lấy mẫu tín hiệu miền `Src` tại sườn lên của miền đích `Dst` (độ trễ đúng 2 chu kỳ `Dst`).
        pub fn tick_dst(
            &mut self,
            async_in: DomainSignal<Src, Signal>,
        ) -> DomainSignal<Dst, Signal> {
            let s1 = self.stage1.q();
            self.stage2.rising_edge(s1);
            self.stage1.rising_edge(async_in.into_inner());
            DomainSignal::new(self.stage2.q())
        }
    }
}

// ============================================================================
// 7. ĐƯỜNG ỐNG (PIPELINE) & BẮT TAY ÁP LỰC NGƯỢC (`Valid` / `Ready`)
// ============================================================================

pub mod pipeline {
    use super::HardwareError;

    /// Thống kê thực thi của một mạch tuần tự theo chu kỳ xung nhịp.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PipelineResult {
        pub output: Vec<u32>,
        pub num_cycles: usize,
        /// Độ trễ (chu kỳ): từ khi nạp phần tử đầu tiên tới khi nhận kết quả đầu tiên.
        pub latency: usize,
    }

    /// Thực thi không đường ống: mỗi phần tử đi trọn `stages` bước rồi mới nạp phần tử kế.
    pub fn try_run_unpipelined(
        input: &[u32],
        stages: usize,
        f: impl Fn(u32) -> u32,
    ) -> Result<PipelineResult, HardwareError> {
        if stages == 0 {
            return Err(HardwareError::InvalidPipelineStages { stages });
        }
        let output: Vec<u32> = input.iter().map(|&x| f(x)).collect();
        let latency = if input.is_empty() { 0 } else { stages };
        Ok(PipelineResult {
            num_cycles: input.len() * stages,
            latency,
            output,
        })
    }

    /// Thực thi có đường ống lý tưởng: sau `stages` chu kỳ đổ đầy ống, mỗi chu kỳ ra `1` kết quả.
    pub fn try_run_pipelined(
        input: &[u32],
        stages: usize,
        f: impl Fn(u32) -> u32,
    ) -> Result<PipelineResult, HardwareError> {
        if stages == 0 {
            return Err(HardwareError::InvalidPipelineStages { stages });
        }
        if input.is_empty() {
            return Ok(PipelineResult {
                output: Vec::new(),
                num_cycles: 0,
                latency: 0,
            });
        }
        let mut regs: Vec<Option<u32>> = vec![None; stages];
        let mut output = Vec::with_capacity(input.len());
        let mut next_input = 0usize;
        let mut cycle = 0usize;
        let mut latency = 0usize;

        while output.len() < input.len() {
            if let Some(v) = regs[stages - 1] {
                if output.is_empty() {
                    latency = cycle;
                }
                output.push(v);
            }
            for i in (1..stages).rev() {
                regs[i] = regs[i - 1];
            }
            regs[0] = if next_input < input.len() {
                let v = f(input[next_input]);
                next_input += 1;
                Some(v)
            } else {
                None
            };
            cycle += 1;
        }
        Ok(PipelineResult {
            output,
            num_cycles: cycle,
            latency,
        })
    }

    /// Phiên bản tiện dụng của `try_run_unpipelined` (kẹp `stages >= 1`).
    pub fn run_unpipelined(input: &[u32], stages: usize, f: impl Fn(u32) -> u32) -> PipelineResult {
        try_run_unpipelined(input, stages.max(1), f).expect("stages >= 1 luôn hợp lệ")
    }

    /// Phiên bản tiện dụng của `try_run_pipelined` (kẹp `stages >= 1`).
    pub fn run_pipelined(input: &[u32], stages: usize, f: impl Fn(u32) -> u32) -> PipelineResult {
        try_run_pipelined(input, stages.max(1), f).expect("stages >= 1 luôn hợp lệ")
    }

    /// Kết quả đầu ra trong một chu kỳ của đường ống có bắt tay `Valid`/`Ready`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct HandshakeStep {
        /// Tín hiệu báo ngược về nguồn: tầng đầu sẵn sàng nhận dữ liệu mới.
        pub in_ready: bool,
        /// Dữ liệu hợp lệ ở cổng ra (đã khớp `out_valid && out_ready` nếu bị tiêu thụ).
        pub out_data: Option<u32>,
    }

    /// Đường ống đàn hồi hỗ trợ áp lực ngược (`Valid`/`Ready` theo chuẩn AXI-Stream).
    ///
    /// Khi đầu cuối kéo `out_ready = false` để đình trệ, dữ liệu ở tầng cuối được giữ nguyên
    /// mà không mất gói hay nhân đôi gói; các khoảng trống (`None`) phía sau vẫn tiếp tục
    /// được dồn khít lên phía trước.
    #[derive(Debug, Clone)]
    pub struct HandshakePipeline {
        regs: Vec<Option<u32>>,
    }

    impl HandshakePipeline {
        /// Tạo đường ống rỗng với `stages >= 1` tầng thanh ghi.
        pub fn new(stages: usize) -> Result<Self, HardwareError> {
            if stages == 0 {
                return Err(HardwareError::InvalidPipelineStages { stages });
            }
            Ok(Self {
                regs: vec![None; stages],
            })
        }

        /// Số tầng thanh ghi của đường ống.
        pub fn stages(&self) -> usize {
            self.regs.len()
        }

        /// Kiểm tra đường ống có sẵn sàng nhận dữ liệu đầu vào trước sườn xung hiện tại không.
        pub fn is_in_ready(&self, out_ready: bool) -> bool {
            let n = self.regs.len();
            let mut downstream_can_accept = out_ready || self.regs[n - 1].is_none();
            for i in (0..n - 1).rev() {
                downstream_can_accept = self.regs[i].is_none() || downstream_can_accept;
            }
            downstream_can_accept
        }

        /// Mô phỏng đúng một sườn xung nhịp với dữ liệu đầu vào tùy chọn và tín hiệu `out_ready`.
        pub fn tick(&mut self, in_data: Option<u32>, out_ready: bool) -> HandshakeStep {
            let n = self.regs.len();
            let mut can_move = vec![false; n];
            can_move[n - 1] = out_ready || self.regs[n - 1].is_none();
            for i in (0..n - 1).rev() {
                can_move[i] = self.regs[i].is_none() || can_move[i + 1];
            }
            let in_ready = can_move[0];

            let out_data = if out_ready { self.regs[n - 1] } else { None };

            // Cập nhật đồng thời trạng thái kế tiếp của các tầng
            let mut next = self.regs.clone();
            if can_move[n - 1] {
                next[n - 1] = None;
            }
            for i in (1..n).rev() {
                if can_move[i] && self.regs[i - 1].is_some() {
                    next[i] = self.regs[i - 1];
                    next[i - 1] = None;
                }
            }
            if in_ready && let Some(v) = in_data {
                next[0] = Some(v);
            }
            self.regs = next;

            HandshakeStep { in_ready, out_data }
        }
    }
}

// ============================================================================
// 8. NETLIST ĐỒ THỊ, PHÂN TÍCH THỜI GIAN TĨNH (STA) & SINH MÃ VERILOG RTL
// ============================================================================

pub mod netlist {
    use super::logic::{Signal, and_gate, mux2, nand_gate, not_gate, or_gate, xor_gate};
    use super::{HardwareError, HashMap, VecDeque};
    use std::fmt::Write;

    /// Nút trong danh sách nối (`netlist`) mức cổng logic.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Node {
        Input(String),
        Const(Signal),
        Not(usize),
        And(usize, usize),
        Or(usize, usize),
        Xor(usize, usize),
        Nand(usize, usize),
        Mux {
            sel: usize,
            when0: usize,
            when1: usize,
        },
    }

    impl Node {
        fn inputs(&self) -> Vec<usize> {
            match *self {
                Self::Input(_) | Self::Const(_) => Vec::new(),
                Self::Not(a) => vec![a],
                Self::And(a, b) | Self::Or(a, b) | Self::Xor(a, b) | Self::Nand(a, b) => {
                    vec![a, b]
                }
                Self::Mux { sel, when0, when1 } => vec![sel, when0, when1],
            }
        }
    }

    /// Mô hình độ trễ truyền cổng ước lượng (đơn vị pico-giây `ps`) cho phân tích STA.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct GateDelays {
        pub not_ps: u32,
        pub and_or_ps: u32,
        pub xor_ps: u32,
        pub mux_ps: u32,
        /// Tổng `T_clk_to_q + T_setup` của thanh ghi nguồn và đích.
        pub setup_plus_clk_q_ps: u32,
    }

    impl Default for GateDelays {
        fn default() -> Self {
            Self {
                not_ps: 100,
                and_or_ps: 180,
                xor_ps: 240,
                mux_ps: 260,
                setup_plus_clk_q_ps: 420,
            }
        }
    }

    impl GateDelays {
        fn node_delay(&self, node: &Node) -> u32 {
            match node {
                Node::Input(_) | Node::Const(_) => 0,
                Node::Not(_) => self.not_ps,
                Node::And(_, _) | Node::Or(_, _) | Node::Nand(_, _) => self.and_or_ps,
                Node::Xor(_, _) => self.xor_ps,
                Node::Mux { .. } => self.mux_ps,
            }
        }
    }

    /// Báo cáo phân tích thời gian tĩnh (`Static Timing Analysis`) của một netlist.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct TimingReport {
        pub critical_depth: usize,
        pub combinational_ps: u32,
        pub min_period_ps: u32,
        pub max_freq_mhz: f64,
    }

    /// Danh sách nối (`netlist`) biểu diễn mạch tổ hợp dưới dạng đồ thị có hướng.
    #[derive(Debug, Default, Clone)]
    pub struct Circuit {
        pub nodes: Vec<Node>,
        pub outputs: Vec<(String, usize)>,
    }

    impl Circuit {
        /// Tạo netlist rỗng mới.
        pub fn new() -> Self {
            Self::default()
        }

        /// Thêm một nút mới vào netlist và trả về chỉ số định danh của nó.
        pub fn add(&mut self, node: Node) -> usize {
            self.nodes.push(node);
            self.nodes.len() - 1
        }

        /// Gắn một nút làm cổng đầu ra đặt tên (phục vụ kiểm tra và sinh Verilog RTL).
        pub fn add_output(&mut self, name: impl Into<String>, node: usize) {
            self.outputs.push((name.into(), node));
        }

        /// Xác thực biên chỉ số và phát hiện mọi vòng lặp tổ hợp (bằng thuật toán Kahn),
        /// sau đó trả về thứ tự tô-pô hợp lệ (nguồn trước, đích sau).
        pub fn topological_order(&self) -> Result<Vec<usize>, HardwareError> {
            let n = self.nodes.len();
            let mut indegree = vec![0usize; n];
            let mut dependents = vec![Vec::new(); n];

            for (i, node) in self.nodes.iter().enumerate() {
                for src in node.inputs() {
                    if src >= n {
                        return Err(HardwareError::InvalidNodeRef {
                            node: i,
                            target: src,
                            total_nodes: n,
                        });
                    }
                    indegree[i] += 1;
                    dependents[src].push(i);
                }
            }
            for (idx, &(_, out_node)) in self.outputs.iter().enumerate() {
                if out_node >= n {
                    return Err(HardwareError::InvalidNodeRef {
                        node: idx,
                        target: out_node,
                        total_nodes: n,
                    });
                }
            }

            let mut queue: VecDeque<usize> = indegree
                .iter()
                .enumerate()
                .filter_map(|(i, &deg)| (deg == 0).then_some(i))
                .collect();
            let mut order = Vec::with_capacity(n);

            while let Some(u) = queue.pop_front() {
                order.push(u);
                for &v in &dependents[u] {
                    indegree[v] -= 1;
                    if indegree[v] == 0 {
                        queue.push_back(v);
                    }
                }
            }

            if order.len() != n {
                let cycle_node = indegree.iter().position(|&deg| deg > 0).unwrap_or(0);
                return Err(HardwareError::CombinationalLoop { cycle_node });
            }
            Ok(order)
        }

        /// Xác minh netlist là đồ thị có hướng không chu trình (DAG) hợp lệ.
        pub fn assert_acyclic(&self) -> Result<(), HardwareError> {
            self.topological_order().map(|_| ())
        }

        /// Mô phỏng an toàn toàn bộ netlist theo đúng thứ tự tô-pô.
        pub fn try_simulate(
            &self,
            input: &HashMap<String, Signal>,
        ) -> Result<Vec<Signal>, HardwareError> {
            let order = self.topological_order()?;
            let mut values = vec![Signal::X; self.nodes.len()];
            for idx in order {
                values[idx] = match &self.nodes[idx] {
                    Node::Input(name) => *input.get(name).unwrap_or(&Signal::X),
                    Node::Const(sig) => *sig,
                    Node::Not(a) => not_gate(values[*a]),
                    Node::And(a, b) => and_gate(values[*a], values[*b]),
                    Node::Or(a, b) => or_gate(values[*a], values[*b]),
                    Node::Xor(a, b) => xor_gate(values[*a], values[*b]),
                    Node::Nand(a, b) => nand_gate(values[*a], values[*b]),
                    Node::Mux { sel, when0, when1 } => {
                        mux2(values[*sel], values[*when0], values[*when1])
                    }
                };
            }
            Ok(values)
        }

        /// Mô phỏng tiện dụng (trả về toàn `Signal::X` nếu mạch có lỗi cấu trúc).
        pub fn simulate(&self, input: &HashMap<String, Signal>) -> Vec<Signal> {
            self.try_simulate(input)
                .unwrap_or_else(|_| vec![Signal::X; self.nodes.len()])
        }

        /// Tính độ sâu chuỗi cổng dài nhất (số tầng cổng trên đường tới hạn).
        pub fn critical_path(&self) -> usize {
            let Ok(order) = self.topological_order() else {
                return 0;
            };
            let mut depth = vec![0usize; self.nodes.len()];
            for idx in order {
                let d = self.nodes[idx]
                    .inputs()
                    .into_iter()
                    .map(|src| depth[src])
                    .max()
                    .unwrap_or(0);
                depth[idx] = match self.nodes[idx] {
                    Node::Input(_) | Node::Const(_) => 0,
                    _ => d + 1,
                };
            }
            depth.into_iter().max().unwrap_or(0)
        }

        /// Phân tích thời gian tĩnh (`STA`): trả về độ sâu, độ trễ pico-giây và `f_max` (MHz).
        pub fn timing_report(&self, delays: GateDelays) -> Result<TimingReport, HardwareError> {
            let order = self.topological_order()?;
            let mut depth = vec![0usize; self.nodes.len()];
            let mut arrival_ps = vec![0u32; self.nodes.len()];

            for idx in order {
                let (max_d, max_ps) = self.nodes[idx]
                    .inputs()
                    .into_iter()
                    .map(|src| (depth[src], arrival_ps[src]))
                    .fold((0usize, 0u32), |(ad, ap), (d, p)| (ad.max(d), ap.max(p)));
                match self.nodes[idx] {
                    Node::Input(_) | Node::Const(_) => {
                        depth[idx] = 0;
                        arrival_ps[idx] = 0;
                    }
                    ref node => {
                        depth[idx] = max_d + 1;
                        arrival_ps[idx] = max_ps + delays.node_delay(node);
                    }
                }
            }

            let critical_depth = depth.into_iter().max().unwrap_or(0);
            let combinational_ps = arrival_ps.into_iter().max().unwrap_or(0);
            let min_period_ps = combinational_ps + delays.setup_plus_clk_q_ps;
            let max_freq_mhz = 1_000_000.0 / (min_period_ps.max(1) as f64);

            Ok(TimingReport {
                critical_depth,
                combinational_ps,
                min_period_ps,
                max_freq_mhz,
            })
        }

        /// Sinh mã Verilog-2001 tổng hợp được sau khi xác minh mạch không có chu trình.
        pub fn to_verilog(&self, module_name: &str) -> Result<String, HardwareError> {
            if !is_valid_verilog_ident(module_name) {
                return Err(HardwareError::InvalidModuleName);
            }
            if self.outputs.is_empty() {
                return Err(HardwareError::EmptyNetlistOutputs);
            }
            let order = self.topological_order()?;

            let mut ports = Vec::new();
            let mut input_names = Vec::new();
            for node in &self.nodes {
                if let Node::Input(name) = node {
                    if !is_valid_verilog_ident(name) {
                        return Err(HardwareError::InvalidModuleName);
                    }
                    if !input_names.contains(name) {
                        input_names.push(name.clone());
                        ports.push(format!("    input  wire {name}"));
                    }
                }
            }
            for (out_name, _) in &self.outputs {
                if !is_valid_verilog_ident(out_name) {
                    return Err(HardwareError::InvalidModuleName);
                }
                ports.push(format!("    output wire {out_name}"));
            }

            let mut rtl = String::new();
            let _ = writeln!(rtl, "module {module_name} (");
            rtl.push_str(&ports.join(",\n"));
            rtl.push_str("\n);\n");

            for idx in 0..self.nodes.len() {
                let _ = writeln!(rtl, "    wire n{idx};");
            }
            for idx in order {
                match &self.nodes[idx] {
                    Node::Input(name) => {
                        let _ = writeln!(rtl, "    assign n{idx} = {name};");
                    }
                    Node::Const(sig) => {
                        let lit = sig.as_verilog_char();
                        let _ = writeln!(rtl, "    assign n{idx} = 1'b{lit};");
                    }
                    Node::Not(a) => {
                        let _ = writeln!(rtl, "    assign n{idx} = ~n{a};");
                    }
                    Node::And(a, b) => {
                        let _ = writeln!(rtl, "    assign n{idx} = n{a} & n{b};");
                    }
                    Node::Or(a, b) => {
                        let _ = writeln!(rtl, "    assign n{idx} = n{a} | n{b};");
                    }
                    Node::Xor(a, b) => {
                        let _ = writeln!(rtl, "    assign n{idx} = n{a} ^ n{b};");
                    }
                    Node::Nand(a, b) => {
                        let _ = writeln!(rtl, "    assign n{idx} = ~(n{a} & n{b});");
                    }
                    Node::Mux { sel, when0, when1 } => {
                        let _ = writeln!(rtl, "    assign n{idx} = n{sel} ? n{when1} : n{when0};");
                    }
                }
            }
            for (out_name, target) in &self.outputs {
                let _ = writeln!(rtl, "    assign {out_name} = n{target};");
            }
            rtl.push_str("endmodule\n");
            Ok(rtl)
        }
    }

    fn is_valid_verilog_ident(s: &str) -> bool {
        let mut chars = s.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        (first.is_ascii_alphabetic() || first == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    }
}

fn main() -> Result<(), HardwareError> {
    println!("══════════════════════════════════════════════════════════════════════");
    println!("   FPGA & THIẾT KẾ PHẦN CỨNG SỐ BẰNG RUST 2024 (PURE STD)             ");
    println!("══════════════════════════════════════════════════════════════════════");

    println!("\n1. TÍN HIỆU 4 TRẠNG THÁI (0/1/X/Z) & NGẮN MẠCH BUS");
    println!(
        "   0 AND X = {:?}  (0 là giá trị điều khiển)",
        and_gate(Signal::Low, Signal::X)
    );
    println!(
        "   0 XOR X = {:?}  (XOR lan truyền X)",
        xor_gate(Signal::Low, Signal::X)
    );
    let bus_ok = resolve_bus(&[Signal::Z, tri_buf(Signal::High, Signal::High)]);
    let bus_conflict = resolve_bus(&[Signal::High, Signal::Low]);
    println!("   Bus 3 trạng thái: hợp lệ={bus_ok:?}, xung đột={bus_conflict:?}");

    println!("\n2. BẢNG TRA CỨU FPGA LUT-4 & BUS ĐỊNH CHIỀU RỘNG Bits<W>");
    let fa_sum_lut = Lut4::from_fn(|a, b, cin, _| a ^ b ^ cin);
    let lut_out = fa_sum_lut.eval([Signal::High, Signal::High, Signal::Low, Signal::X]);
    println!("   LUT-4 FullAdder Sum (1, 1, 0, X) = {lut_out:?} (chỉ dùng 3/4 ngõ vào)");
    let byte_a = Bits::<8>::checked_new(200)?;
    let byte_b = Bits::<8>::checked_new(100)?;
    let (sum8, carry8) = byte_a.add_with_carry(byte_b);
    let low_nibble: Bits<4> = sum8.slice::<0, 4>()?;
    println!(
        "   Bits<8>: {} + {} = {} (carry={carry8}, low4={})",
        byte_a.value(),
        byte_b.value(),
        sum8.value(),
        low_nibble.value()
    );

    println!("\n3. HAI BỘ CỘNG 8 BIT — ĐÁNH ĐỔI DIỆN TÍCH LẤY TỐC ĐỘ");
    for (a, b) in [(200u8, 100u8), (255, 1), (37, 91)] {
        let rc = ripple_adder_8bit(a, b);
        let la = lookahead_adder_8bit(a, b);
        assert_eq!((rc.sum, rc.overflow), (la.sum, la.overflow));
        println!(
            "   {a:>3} + {b:>3} = {:>3} (tràn {:<5}) | Ripple: {} tầng/{} cổng · Kogge–Stone: {} tầng/{} cổng",
            rc.sum, rc.overflow, rc.gate_depth, rc.gate_count, la.gate_depth, la.gate_count
        );
    }

    println!("\n4. THANH GHI DỊCH 4 BIT & MÁY TRẠNG THÁI ĐÈN GIAO THÔNG");
    let mut sr: ShiftRegister<4> = ShiftRegister::new();
    sr.reset();
    let shifted: Vec<Signal> = [true, false, true, true]
        .into_iter()
        .map(|v| sr.rising_edge(Signal::from_bool(v)))
        .collect();
    println!(
        "   Đẩy [1,0,1,1] vào ShiftRegister<4> → ngõ ra={shifted:?}, ruột={:?}",
        sr.contents()
    );

    let mut light = TrafficController::new();
    let seq: String = (0..16)
        .map(|_| match light.rising_edge() {
            TrafficLight::Red => 'Đ',
            TrafficLight::RedAmber => 'v',
            TrafficLight::Green => 'X',
            TrafficLight::Amber => 'V',
        })
        .collect();
    println!("   Chuỗi pha 16 chu kỳ: {seq}");

    println!("\n5. ĐỒNG BỘ MIỀN XUNG NHỊP CDC (ClkFast → ClkSlow)");
    let mut sync: TwoFlopSynchronizer<ClkFast, ClkSlow> = TwoFlopSynchronizer::new();
    sync.reset();
    let fast_req = DomainSignal::<ClkFast, Signal>::new(Signal::High);
    let c1 = sync.tick_dst(fast_req);
    let c2 = sync.tick_dst(fast_req);
    println!(
        "   2-FF Synchronizer: sau 1 chu kỳ={:?}, sau 2 chu kỳ={:?}",
        c1.get(),
        c2.get()
    );

    println!("\n6. ĐƯỜNG ỐNG & BẮT TAY ÁP LỰC NGƯỢC VALID/READY");
    let input: Vec<u32> = (0..100).collect();
    let plain = try_run_unpipelined(&input, 5, |x| x * x)?;
    let piped = try_run_pipelined(&input, 5, |x| x * x)?;
    println!(
        "   100 phần tử × 5 tầng: không ống={} chu kỳ (trễ {}), có ống={} chu kỳ (trễ {})",
        plain.num_cycles, plain.latency, piped.num_cycles, piped.latency
    );

    let mut hs = HandshakePipeline::new(3)?;
    let step = hs.tick(Some(42), true);
    println!(
        "   HandshakePipeline(3) sau 1 nhịp nạp 42: in_ready={}, out={:?}",
        step.in_ready, step.out_data
    );

    println!("\n7. NETLIST, PHÂN TÍCH THỜI GIAN TĨNH (STA) & SINH VERILOG");
    let mut circuit = Circuit::new();
    let a = circuit.add(Node::Input("a".into()));
    let b = circuit.add(Node::Input("b".into()));
    let c = circuit.add(Node::Input("cin".into()));
    let s1 = circuit.add(Node::Xor(a, b));
    let sum_node = circuit.add(Node::Xor(s1, c));
    let c1_n = circuit.add(Node::And(a, b));
    let c2_n = circuit.add(Node::And(s1, c));
    let cout_node = circuit.add(Node::Or(c1_n, c2_n));
    circuit.add_output("sum", sum_node);
    circuit.add_output("cout", cout_node);

    let mut inputs = HashMap::new();
    for (k, v) in [("a", true), ("b", true), ("cin", false)] {
        inputs.insert(k.to_string(), Signal::from_bool(v));
    }
    let sim = circuit.try_simulate(&inputs)?;
    let report = circuit.timing_report(GateDelays::default())?;
    let verilog = circuit.to_verilog("full_adder_1b")?;
    println!(
        "   FullAdder(1,1,0): sum={:?}, cout={:?} | depth={}, f_max={:.1} MHz",
        sim[sum_node], sim[cout_node], report.critical_depth, report.max_freq_mhz
    );
    println!(
        "   Verilog RTL sinh tự động ({} dòng):",
        verilog.lines().count()
    );
    for line in verilog.lines().take(7) {
        println!("     {line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Signal::{High, Low, X, Z};

    // ---------- 1. Tín hiệu 4 trạng thái, cổng logic & LUT ----------

    #[test]
    fn controlling_value_masks_x_and_z() {
        assert_eq!(and_gate(Low, X), Low);
        assert_eq!(and_gate(X, Low), Low);
        assert_eq!(and_gate(Low, Z), Low);
        assert_eq!(or_gate(High, X), High);
        assert_eq!(or_gate(Z, High), High);
        assert_eq!(and_gate(High, X), X);
        assert_eq!(and_gate(High, Z), X);
        assert_eq!(xor_gate(Low, X), X);
        assert_eq!(xor_gate(Low, Z), X);
        assert_eq!(not_gate(Z), X);
    }

    #[test]
    fn nand_and_nor_are_universal() {
        let not_n = |a| nand_gate(a, a);
        let and_n = |a, b| not_n(nand_gate(a, b));
        let or_n = |a, b| nand_gate(not_n(a), not_n(b));
        let not_r = |a| nor_gate(a, a);
        let or_r = |a, b| not_r(nor_gate(a, b));

        for a in [Low, High] {
            assert_eq!(not_n(a), not_gate(a));
            assert_eq!(not_r(a), not_gate(a));
            for b in [Low, High] {
                assert_eq!(and_n(a, b), and_gate(a, b));
                assert_eq!(or_n(a, b), or_gate(a, b));
                assert_eq!(or_r(a, b), or_gate(a, b));
            }
        }
    }

    #[test]
    fn de_morgan_and_mux2_identities_hold() {
        for a in [Low, High] {
            for b in [Low, High] {
                assert_eq!(not_gate(and_gate(a, b)), or_gate(not_gate(a), not_gate(b)));
                assert_eq!(not_gate(or_gate(a, b)), and_gate(not_gate(a), not_gate(b)));
                assert_eq!(mux2(Low, a, b), a);
                assert_eq!(mux2(High, a, b), b);
            }
        }
        // Đầu vào không được chọn là X không làm hỏng đầu ra khi sel xác định
        assert_eq!(mux2(Low, High, X), High);
        assert_eq!(mux2(High, X, Low), Low);
    }

    #[test]
    fn tristate_bus_resolves_hi_z_and_detects_contention() {
        assert_eq!(tri_buf(Low, High), Z);
        assert_eq!(tri_buf(High, Low), Low);
        assert_eq!(tri_buf(X, High), X);

        assert_eq!(resolve_bus(&[Z, Z]), Z);
        assert_eq!(resolve_bus(&[Z, High, Z]), High);
        assert_eq!(resolve_bus(&[High, High]), High);
        assert_eq!(
            resolve_bus(&[High, Low]),
            X,
            "hai nguồn trái dấu tạo xung đột bus"
        );
        assert_eq!(resolve_bus(&[Z, Low, X]), X);
    }

    #[test]
    fn lut4_and_lut6_synthesize_boolean_functions_with_x_masking() {
        let fa_sum = Lut4::from_fn(|a, b, cin, _| a ^ b ^ cin);
        for a in [false, true] {
            for b in [false, true] {
                for cin in [false, true] {
                    // Chân thứ 4 không ảnh hưởng nên ngay cả khi để X/Z vẫn cho đáp số đúng!
                    let got = fa_sum.eval([
                        Signal::from_bool(a),
                        Signal::from_bool(b),
                        Signal::from_bool(cin),
                        X,
                    ]);
                    assert_eq!(got, Signal::from_bool(a ^ b ^ cin));
                }
            }
        }
        // Chân dùng thật là X thì đầu ra phải chuyển sang X
        assert_eq!(fa_sum.eval([X, Low, Low, Low]), X);

        // LUT-6: chọn mux 4-1 (4 đầu vào dữ liệu + 2 bit chọn)
        let mux4 = Lut6::from_fn(|i| match (i[4], i[5]) {
            (false, false) => i[0],
            (true, false) => i[1],
            (false, true) => i[2],
            (true, true) => i[3],
        });
        assert_eq!(mux4.eval([High, X, X, X, Low, Low]), High);
        assert_eq!(mux4.eval([X, Low, X, X, High, Low]), Low);
        assert_eq!(mux4.eval([X, X, High, X, Low, High]), High);
    }

    // ---------- 2. Bus định chiều rộng tĩnh Bits<W> ----------

    #[test]
    fn bits_checked_rejects_overflow_and_supports_wrapping() {
        assert_eq!(Bits::<4>::checked_new(15).unwrap().value(), 15);
        assert_eq!(
            Bits::<4>::checked_new(16),
            Err(HardwareError::BitWidthOverflow {
                value: 16,
                width: 4
            })
        );
        assert_eq!(Bits::<4>::wrapping_new(0xAB).value(), 0x0B);
        assert_eq!(Bits::<64>::checked_new(u64::MAX).unwrap().value(), u64::MAX);
    }

    #[test]
    fn bits_arithmetic_slice_resize_and_bitwise_invariants() {
        let a = Bits::<4>::checked_new(13).unwrap();
        let b = Bits::<4>::checked_new(6).unwrap();
        let (sum, carry) = a.add_with_carry(b);
        assert_eq!(sum.value(), 3);
        assert!(carry);
        assert_eq!(a.wrapping_add(b), sum);

        let wide: Bits<12> = a.resize();
        assert_eq!(wide.value(), 13);
        let narrow: Bits<2> = a.resize();
        assert_eq!(narrow.value(), 1); // 13 = 0b1101 -> 2 bit thấp = 0b01

        let word = Bits::<16>::checked_new(0xA53C).unwrap();
        let mid: Bits<8> = word.slice::<4, 8>().unwrap();
        assert_eq!(mid.value(), 0x53);
        assert_eq!(
            word.slice::<12, 8>(),
            Err(HardwareError::InvalidBitSlice {
                offset: 12,
                slice_width: 8,
                total_width: 16
            })
        );
        assert_eq!(a.bit_not().value(), 2);
        assert_eq!(Bits::<4>::checked_new(0b1011).unwrap().parity(), High);
        assert_eq!(a.bit(3).unwrap(), High);
        assert!(a.bit(4).is_err());
    }

    // ---------- 3. Bộ cộng & đánh đổi diện tích – tốc độ ----------

    #[test]
    fn full_adder_correct_for_all_eight_inputs() {
        for a in [false, true] {
            for b in [false, true] {
                for c in [false, true] {
                    let (s, cout) = full_adder(
                        Signal::from_bool(a),
                        Signal::from_bool(b),
                        Signal::from_bool(c),
                    );
                    let total = a as u8 + b as u8 + c as u8;
                    assert_eq!(s.to_bool(), Some((total & 1) == 1));
                    assert_eq!(cout.to_bool(), Some(total >= 2));
                }
            }
        }
    }

    #[test]
    fn ripple_and_kogge_stone_agree_across_all_65536_inputs() {
        for a in 0u16..256 {
            for b in 0u16..256 {
                let rc = ripple_adder_8bit(a as u8, b as u8);
                let la = lookahead_adder_8bit(a as u8, b as u8);
                let exact = a + b;
                assert_eq!(rc.sum, exact & 0xFF);
                assert_eq!(rc.overflow, exact > 255);
                assert_eq!((rc.sum, rc.overflow), (la.sum, la.overflow), "{a}+{b}");
            }
        }
    }

    #[test]
    fn area_delay_tradeoff_holds_between_adders() {
        let rc = ripple_adder_8bit(0, 0);
        let la = lookahead_adder_8bit(0, 0);
        assert!(
            la.gate_depth < rc.gate_depth,
            "Kogge–Stone phải nông hơn hẳn"
        );
        assert!(
            la.gate_count > rc.gate_count,
            "đánh đổi diện tích cổng lấy tốc độ"
        );
    }

    // ---------- 4. Mạch tuần tự & FSM ----------

    #[test]
    fn flip_flop_requires_reset_and_respects_enable() {
        let mut ff = FlipFlopD::new();
        assert_eq!(ff.q(), X);
        ff.reset();
        assert_eq!(ff.q(), Low);

        ff.rising_edge_en(Low, High);
        assert_eq!(ff.q(), Low, "enable=0 phải giữ nguyên giá trị cũ");

        ff.rising_edge_en(High, High);
        assert_eq!(ff.q(), High);

        ff.rising_edge_en(X, Low);
        assert_eq!(ff.q(), X, "enable không xác định làm hỏng thanh ghi");
    }

    #[test]
    fn shift_register_delays_by_exact_n_cycles() {
        let mut sr: ShiftRegister<4> = ShiftRegister::new();
        assert_eq!(sr.contents(), vec![X, X, X, X]);
        sr.reset();
        assert_eq!(sr.rising_edge(High), Low);
        assert_eq!(sr.rising_edge(Low), Low);
        assert_eq!(sr.rising_edge(Low), Low);
        assert_eq!(sr.rising_edge(Low), High, "bit 1 thoát ra đúng ở chu kỳ 4");
        assert_eq!(sr.rising_edge(Low), Low);
    }

    #[test]
    fn traffic_controller_never_violates_safety_transitions() {
        let mut ctrl = TrafficController::new();
        let mut prev = ctrl.state;
        for _ in 0..200 {
            let next = ctrl.rising_edge();
            assert!(TrafficController::is_legal_transition(prev, next));
            prev = next;
        }
        assert!(!TrafficController::is_legal_transition(
            TrafficLight::Green,
            TrafficLight::Red
        ));
    }

    #[test]
    fn traffic_controller_cycles_deterministically() {
        let mut ctrl = TrafficController::new();
        let period: u32 = ctrl.durations.iter().map(|&d| d as u32).sum();
        let r1: Vec<TrafficLight> = (0..period).map(|_| ctrl.rising_edge()).collect();
        let r2: Vec<TrafficLight> = (0..period).map(|_| ctrl.rising_edge()).collect();
        assert_eq!(r1, r2);
        ctrl.reset();
        assert_eq!(ctrl.state, TrafficLight::Red);
        assert_eq!(ctrl.counter, 0);
    }

    // ---------- 5. Đồng bộ miền xung nhịp CDC ----------

    #[test]
    fn cdc_two_flop_synchronizer_has_two_cycle_latency_and_reset_invariant() {
        let mut sync: TwoFlopSynchronizer<ClkFast, ClkSlow> = TwoFlopSynchronizer::new();
        let req_high = DomainSignal::<ClkFast, Signal>::new(High);
        let req_low = DomainSignal::<ClkFast, Signal>::new(Low);

        // Chưa reset -> tầng 2 xuất ra X ở chu kỳ đầu tiên
        assert_eq!(*sync.tick_dst(req_high).get(), X);
        sync.reset();

        assert_eq!(
            *sync.tick_dst(req_high).get(),
            Low,
            "chu kỳ 1 mới nạp vào stage1"
        );
        assert_eq!(
            *sync.tick_dst(req_low).get(),
            High,
            "chu kỳ 2 mới ra khỏi stage2"
        );
        assert_eq!(*sync.tick_dst(req_low).get(), Low);

        let combined = cdc::combine_in_domain(
            DomainSignal::<ClkSlow, Signal>::new(High),
            DomainSignal::<ClkSlow, Signal>::new(Low),
            xor_gate,
        );
        assert_eq!(*combined.get(), High);
    }

    // ---------- 6. Đường ống & Áp lực ngược Valid/Ready ----------

    #[test]
    fn pipeline_increases_throughput_without_reducing_latency() {
        let input: Vec<u32> = (0..100).collect();
        let plain = run_unpipelined(&input, 5, |x| x * 2 + 1);
        let piped = run_pipelined(&input, 5, |x| x * 2 + 1);
        assert_eq!(plain.output, piped.output);
        assert_eq!(plain.latency, piped.latency);
        assert_eq!(plain.num_cycles, 500);
        assert!(piped.num_cycles <= input.len() + 5);
    }

    #[test]
    fn pipeline_handles_empty_input_and_rejects_zero_stages() {
        assert_eq!(
            try_run_pipelined(&[1, 2], 0, |x| x),
            Err(HardwareError::InvalidPipelineStages { stages: 0 })
        );
        assert_eq!(
            try_run_unpipelined(&[1, 2], 0, |x| x),
            Err(HardwareError::InvalidPipelineStages { stages: 0 })
        );
        let empty = try_run_pipelined(&[], 4, |x| x).unwrap();
        assert_eq!(empty.num_cycles, 0);
        assert_eq!(empty.latency, 0);
        assert!(empty.output.is_empty());
    }

    #[test]
    fn handshake_pipeline_preserves_order_under_backpressure_stalls() {
        assert!(HandshakePipeline::new(0).is_err());
        let mut pipe = HandshakePipeline::new(3).unwrap();
        let payload = [10u32, 20, 30, 40, 50, 60];
        let mut idx = 0usize;
        let mut received = Vec::new();
        // Lịch đình trệ xen kẽ: nhiều chu kỳ đầu cuối kéo `out_ready = false`
        let ready_pattern = [
            true, true, false, false, false, true, false, true, true, true, true, true, true, true,
        ];

        for &out_ready in &ready_pattern {
            let offer = if idx < payload.len() {
                Some(payload[idx])
            } else {
                None
            };
            let will_accept = pipe.is_in_ready(out_ready);
            let step = pipe.tick(offer, out_ready);
            assert_eq!(step.in_ready, will_accept);
            if step.in_ready && offer.is_some() {
                idx += 1;
            }
            if let Some(v) = step.out_data {
                received.push(v);
            }
        }
        assert_eq!(
            received, payload,
            "mọi gói phải thoát đúng thứ tự dù bị đình trệ"
        );
    }

    // ---------- 7. Netlist, STA, Chống vòng lặp & Sinh mã Verilog ----------

    #[test]
    fn netlist_simulates_full_adder_and_x_propagation() {
        let mut c = Circuit::new();
        let a = c.add(Node::Input("a".into()));
        let b = c.add(Node::Input("b".into()));
        let cin = c.add(Node::Input("cin".into()));
        let s1 = c.add(Node::Xor(a, b));
        let sum = c.add(Node::Xor(s1, cin));
        let g1 = c.add(Node::And(a, b));
        let g2 = c.add(Node::And(s1, cin));
        let cout = c.add(Node::Or(g1, g2));

        for va in [false, true] {
            for vb in [false, true] {
                for vc in [false, true] {
                    let mut env = HashMap::new();
                    env.insert("a".into(), Signal::from_bool(va));
                    env.insert("b".into(), Signal::from_bool(vb));
                    env.insert("cin".into(), Signal::from_bool(vc));
                    let vals = c.try_simulate(&env).unwrap();
                    let (es, ec) = full_adder(
                        Signal::from_bool(va),
                        Signal::from_bool(vb),
                        Signal::from_bool(vc),
                    );
                    assert_eq!((vals[sum], vals[cout]), (es, ec));
                }
            }
        }

        // Quên nối chân `cin` -> `sum` biến thành `X`, nhưng nếu `a=1, b=1` thì `cout` vẫn là `High`!
        let mut partial = HashMap::new();
        partial.insert("a".into(), High);
        partial.insert("b".into(), High);
        let vals = c.try_simulate(&partial).unwrap();
        assert_eq!(vals[sum], X);
        assert_eq!(vals[cout], High);
    }

    #[test]
    fn netlist_detects_cycles_and_out_of_bounds_refs() {
        let mut c = Circuit::new();
        let a = c.add(Node::Input("a".into()));
        let n1 = c.add(Node::Not(a));
        let n2 = c.add(Node::And(n1, a));
        assert!(c.assert_acyclic().is_ok());

        // Cố tình sửa để tạo vòng lặp nhiều bước: n1 -> n2 -> n1
        c.nodes[n1] = Node::Not(n2);
        assert!(matches!(
            c.assert_acyclic(),
            Err(HardwareError::CombinationalLoop { .. })
        ));

        // Tham chiếu vượt biên
        c.nodes[n1] = Node::Not(99);
        assert_eq!(
            c.assert_acyclic(),
            Err(HardwareError::InvalidNodeRef {
                node: n1,
                target: 99,
                total_nodes: 3
            })
        );
    }

    #[test]
    fn netlist_supports_non_sequential_topological_order() {
        // Nút 0 phụ thuộc nút 1 — vẫn hợp lệ nếu không tạo chu trình!
        let mut c = Circuit::new();
        c.nodes.push(Node::Not(1));
        c.nodes.push(Node::Input("x".into()));
        let mut env = HashMap::new();
        env.insert("x".into(), High);
        let vals = c.try_simulate(&env).unwrap();
        assert_eq!(vals[0], Low);
        assert_eq!(c.critical_path(), 1);
    }

    #[test]
    fn netlist_timing_report_and_verilog_generation() {
        let mut c = Circuit::new();
        let a = c.add(Node::Input("a".into()));
        let b = c.add(Node::Input("b".into()));
        let sel = c.add(Node::Input("sel".into()));
        let k = c.add(Node::Const(Low));
        let nand_ab = c.add(Node::Nand(a, b));
        let mux = c.add(Node::Mux {
            sel,
            when0: k,
            when1: nand_ab,
        });
        c.add_output("y", mux);

        let report = c.timing_report(GateDelays::default()).unwrap();
        assert_eq!(report.critical_depth, 2);
        assert_eq!(report.combinational_ps, 180 + 260);
        assert!(report.max_freq_mhz > 1000.0);

        let rtl = c.to_verilog("mux_nand_unit").unwrap();
        assert!(rtl.contains("module mux_nand_unit ("));
        assert!(rtl.contains("input  wire a"));
        assert!(rtl.contains("output wire y"));
        assert!(rtl.contains("1'b0"));
        assert!(rtl.contains("~(n0 & n1)"));
        assert!(rtl.contains("n2 ? n4 : n3"));
        assert!(rtl.contains("endmodule"));

        assert_eq!(
            c.to_verilog("123bad"),
            Err(HardwareError::InvalidModuleName)
        );
        let empty = Circuit::new();
        assert_eq!(
            empty.to_verilog("empty_mod"),
            Err(HardwareError::EmptyNetlistOutputs)
        );
    }

    #[test]
    fn signal_verilog_char_and_to_bool_cover_all_four_states() {
        assert_eq!(Low.as_verilog_char(), '0');
        assert_eq!(High.as_verilog_char(), '1');
        assert_eq!(X.as_verilog_char(), 'x');
        assert_eq!(Z.as_verilog_char(), 'z');
        assert_eq!(Low.to_bool(), Some(false));
        assert_eq!(High.to_bool(), Some(true));
        assert_eq!(X.to_bool(), None);
        assert_eq!(Z.to_bool(), None);
    }

    #[test]
    fn flip_flop_try_bool_rejects_uninitialized_register() {
        let mut ff = FlipFlopD::new();
        assert_eq!(
            ff.try_bool("counter_bit0"),
            Err(HardwareError::UninitializedRegister {
                context: "counter_bit0"
            })
        );
        ff.reset();
        assert_eq!(ff.try_bool("counter_bit0"), Ok(false));
        ff.rising_edge(High);
        assert_eq!(ff.try_bool("counter_bit0"), Ok(true));
    }

    #[test]
    fn shift_register_single_and_byte_widths_work_correctly() {
        let mut sr1: ShiftRegister<1> = ShiftRegister::new();
        sr1.reset();
        assert_eq!(sr1.rising_edge(High), High);
        assert_eq!(sr1.rising_edge(Low), Low);

        let mut sr8: ShiftRegister<8> = ShiftRegister::new();
        sr8.reset();
        for bit in [true, false, true, true, false, false, true, false] {
            let _ = sr8.rising_edge(Signal::from_bool(bit));
        }
        let expected: Vec<Signal> = [false, true, false, false, true, true, false, true]
            .into_iter()
            .map(Signal::from_bool)
            .collect();
        assert_eq!(sr8.contents(), expected);
    }

    #[test]
    fn domain_signal_has_zero_size_overhead_and_preserves_domain_on_map() {
        assert_eq!(
            std::mem::size_of::<DomainSignal<ClkFast, Signal>>(),
            std::mem::size_of::<Signal>()
        );
        assert_eq!(
            std::mem::size_of::<DomainSignal<ClkSlow, u32>>(),
            std::mem::size_of::<u32>()
        );
        let fast = DomainSignal::<ClkFast, u32>::new(21);
        let doubled = fast.map(|v| v * 2);
        assert_eq!(doubled.into_inner(), 42);
    }

    #[test]
    fn netlist_simulate_falls_back_to_x_on_cycle_and_custom_delays_scale_fmax() {
        let mut c = Circuit::new();
        let a = c.add(Node::Input("a".into()));
        let b = c.add(Node::Input("b".into()));
        let g = c.add(Node::And(a, b));
        c.add_output("y", g);

        let fast_delays = GateDelays {
            not_ps: 50,
            and_or_ps: 90,
            xor_ps: 120,
            mux_ps: 130,
            setup_plus_clk_q_ps: 210,
        };
        let fast_rep = c.timing_report(fast_delays).unwrap();
        let slow_rep = c.timing_report(GateDelays::default()).unwrap();
        assert!(fast_rep.max_freq_mhz > slow_rep.max_freq_mhz);

        c.nodes[g] = Node::Not(g); // tạo vòng lặp tổ hợp
        let mut env = HashMap::new();
        env.insert("a".into(), High);
        let sim = c.simulate(&env);
        assert_eq!(sim, vec![X, X, X]);
    }

    #[test]
    fn hardware_error_display_and_error_trait_messages_are_clear() {
        let errs: [HardwareError; 8] = [
            HardwareError::BitWidthOverflow {
                value: 300,
                width: 8,
            },
            HardwareError::InvalidBitSlice {
                offset: 4,
                slice_width: 8,
                total_width: 8,
            },
            HardwareError::InvalidPipelineStages { stages: 0 },
            HardwareError::UninitializedRegister { context: "fsm" },
            HardwareError::InvalidNodeRef {
                node: 1,
                target: 9,
                total_nodes: 3,
            },
            HardwareError::CombinationalLoop { cycle_node: 2 },
            HardwareError::EmptyNetlistOutputs,
            HardwareError::InvalidModuleName,
        ];
        for err in errs {
            let msg = err.to_string();
            assert!(!msg.is_empty());
            let _: &dyn std::error::Error = &err;
        }
    }
}
