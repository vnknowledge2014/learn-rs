#![forbid(unsafe_code)]

//! Chương 04: Biểu thức điều kiện `if`, đối chiếu `match` vét cạn,
//! `loop` trả giá trị, `while`, `for` an toàn không tràn biên, nhãn vòng lặp và nhãn khối.

/// Quyết định điều phối phóng dựa trên gió, mưa và nhiệt độ ngoài trời.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchDecision {
    Go,
    HoldMonitor,
    AbortWeather,
}

/// Đánh giá điều kiện phóng bằng biểu thức `if/else` và đối chiếu dải `match` vét cạn.
pub fn evaluate_launch(wind_kmh: u16, is_raining: bool, temp_c: i16) -> LaunchDecision {
    let temp_unsafe = !(-10..=45).contains(&temp_c);
    if is_raining || temp_unsafe {
        return LaunchDecision::AbortWeather;
    }

    match wind_kmh {
        0..=39 => LaunchDecision::Go,
        40..=59 => LaunchDecision::HoldMonitor,
        _ => LaunchDecision::AbortWeather,
    }
}

/// Trạng thái kết thúc của quy trình bơm áp suất buồng đốt bằng vòng `loop`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressurizeOutcome {
    Locked { psi: u16, cycles: u32 },
    Timeout { last_psi: u16, cycles: u32 },
    InvalidStep,
}

/// Nén áp suất buồng đốt từ `initial` tới ít nhất `target`, trả giá trị ra khỏi `loop`.
pub fn pressurize_chamber(
    initial: u16,
    target: u16,
    step: u16,
    max_cycles: u32,
) -> PressurizeOutcome {
    if step == 0 && initial < target {
        return PressurizeOutcome::InvalidStep;
    }

    let mut psi = initial;
    let mut cycles: u32 = 0;

    loop {
        if psi >= target {
            break PressurizeOutcome::Locked { psi, cycles };
        }
        if cycles >= max_cycles {
            break PressurizeOutcome::Timeout {
                last_psi: psi,
                cycles,
            };
        }
        psi = psi.saturating_add(step);
        cycles += 1;
    }
}

/// Mô tả cảm biến hỏng đầu tiên phát hiện được trong ma trận 3 tầng x 4 cảm biến.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SensorFault {
    pub stage: usize,
    pub sensor: usize,
    pub reading: u8,
}

/// Quét ma trận 3x4 bằng nhãn `'stage_scan: for`; dừng ngay khi gặp chỉ số `>= critical_threshold`.
pub fn scan_sensor_matrix(grid: &[[u8; 4]; 3], critical_threshold: u8) -> Option<SensorFault> {
    let mut first_fault: Option<SensorFault> = None;

    'stage_scan: for (stage_idx, row) in grid.iter().enumerate() {
        for (sensor_idx, &reading) in row.iter().enumerate() {
            if reading >= critical_threshold {
                first_fault = Some(SensorFault {
                    stage: stage_idx + 1,
                    sensor: sensor_idx + 1,
                    reading,
                });
                break 'stage_scan;
            }
        }
    }

    first_fault
}

/// Kiểm định cửa sổ telemetry bằng **nhãn khối biểu thức (`'validate: { ... break 'validate ... }`)**.
pub fn validate_telemetry_window(window: &[u8]) -> Result<u16, &'static str> {
    'validate: {
        if window.is_empty() {
            break 'validate Err("cửa sổ telemetry rỗng");
        }
        let mut total: u16 = 0;
        for &sample in window {
            if sample == 0xFF {
                break 'validate Err("phát hiện mã lỗi phần cứng 0xFF trong cửa sổ");
            }
            total = match total.checked_add(u16::from(sample)) {
                Some(next) => next,
                None => break 'validate Err("tràn tổng u16 trong cửa sổ telemetry"),
            };
        }
        Ok(total)
    }
}

/// Đếm số bước Collatz để `n` hội tụ về `1` bằng `while` (trả `None` nếu `n == 0` hoặc tràn `u64`).
pub fn collatz_steps(n: u64) -> Option<u32> {
    if n == 0 {
        return None;
    }
    let mut cur = n;
    let mut steps: u32 = 0;
    while cur != 1 {
        cur = if cur.is_multiple_of(2) {
            cur / 2
        } else {
            cur.checked_mul(3)?.checked_add(1)?
        };
        steps += 1;
    }
    Some(steps)
}

/// Tạo chuỗi đếm ngược từ `from` về `1` bằng dải nghịch `(1..=from).rev()`.
pub fn countdown_sequence(from: u32) -> Vec<u32> {
    let mut out = Vec::with_capacity(from as usize);
    for tick in (1..=from).rev() {
        out.push(tick);
    }
    out
}

fn main() {
    println!("============================================================");
    println!("CHƯƠNG 04 — ĐIỀU KHIỂN DÒNG CHẢY, LOOP/LABEL & MATCH VÉT CẠN");
    println!("============================================================\n");

    // 1. Điều phối thời tiết bằng if/match biểu thức
    for (wind, rain, temp) in [
        (25, false, 28),
        (45, false, 22),
        (70, false, 20),
        (10, true, 25),
    ] {
        println!(
            "1) Thời tiết (gió={wind} km/h, mưa={rain}, {temp}°C) -> {:?}",
            evaluate_launch(wind, rain, temp)
        );
    }

    // 2. loop trả kết quả kích áp
    println!("\n2) Kích áp buồng đốt:");
    println!("   - Chuẩn : {:?}", pressurize_chamber(80, 100, 5, 10));
    println!("   - Quá hạn: {:?}", pressurize_chamber(10, 100, 5, 4));

    // 3. Nhãn vòng lặp 'stage_scan và nhãn khối 'validate
    let sensor_grid = [
        [12, 18, 22, 15],
        [30, 41, 95, 20], // cảm biến (tầng 2, số 3) đạt 95 >= 90!
        [10, 12, 99, 14],
    ];
    println!(
        "\n3) Quét ma trận 3x4 (ngưỡng 90): {:?}",
        scan_sensor_matrix(&sensor_grid, 90)
    );
    println!(
        "   Kiểm định cửa sổ [10, 20, 30] : {:?}",
        validate_telemetry_window(&[10, 20, 30])
    );

    // 4. While Collatz & For Range đếm ngược
    println!(
        "\n4) Collatz(27) = {:?} bước | Đếm ngược T-minus: {:?}",
        collatz_steps(27),
        countdown_sequence(5)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_evaluate_launch_go_bounds() {
        assert_eq!(evaluate_launch(0, false, -10), LaunchDecision::Go);
        assert_eq!(evaluate_launch(39, false, 45), LaunchDecision::Go);
    }

    #[test]
    fn test_02_evaluate_launch_hold_wind_band() {
        assert_eq!(evaluate_launch(40, false, 20), LaunchDecision::HoldMonitor);
        assert_eq!(evaluate_launch(59, false, 20), LaunchDecision::HoldMonitor);
    }

    #[test]
    fn test_03_evaluate_launch_abort_on_wind_rain_or_temp() {
        assert_eq!(evaluate_launch(60, false, 20), LaunchDecision::AbortWeather);
        assert_eq!(evaluate_launch(5, true, 20), LaunchDecision::AbortWeather);
        assert_eq!(evaluate_launch(5, false, -11), LaunchDecision::AbortWeather);
        assert_eq!(evaluate_launch(5, false, 46), LaunchDecision::AbortWeather);
    }

    #[test]
    fn test_04_pressurize_reaches_target_within_budget() {
        assert_eq!(
            pressurize_chamber(80, 100, 5, 10),
            PressurizeOutcome::Locked {
                psi: 100,
                cycles: 4
            }
        );
    }

    #[test]
    fn test_05_pressurize_already_at_or_above_target_uses_zero_cycles() {
        assert_eq!(
            pressurize_chamber(110, 100, 0, 0),
            PressurizeOutcome::Locked {
                psi: 110,
                cycles: 0
            }
        );
    }

    #[test]
    fn test_06_pressurize_timeout_stops_at_max_cycles() {
        assert_eq!(
            pressurize_chamber(10, 100, 10, 3),
            PressurizeOutcome::Timeout {
                last_psi: 40,
                cycles: 3
            }
        );
    }

    #[test]
    fn test_07_pressurize_zero_step_returns_invalid_step() {
        assert_eq!(
            pressurize_chamber(50, 100, 0, 5),
            PressurizeOutcome::InvalidStep
        );
    }

    #[test]
    fn test_08_scan_sensor_matrix_breaks_outer_at_first_fault() {
        let grid = [
            [10, 20, 30, 40],
            [50, 91, 99, 60], // phải dừng ở stage=2, sensor=2 (91), KHÔNG nhảy sang 99 hay tầng 3
            [95, 96, 97, 98],
        ];
        assert_eq!(
            scan_sensor_matrix(&grid, 90),
            Some(SensorFault {
                stage: 2,
                sensor: 2,
                reading: 91
            })
        );
    }

    #[test]
    fn test_09_scan_sensor_matrix_returns_none_when_healthy() {
        let grid = [[10; 4]; 3];
        assert_eq!(scan_sensor_matrix(&grid, 50), None);
    }

    #[test]
    fn test_10_validate_telemetry_window_accepts_valid_sum() {
        assert_eq!(validate_telemetry_window(&[10, 20, 30, 40]), Ok(100));
    }

    #[test]
    fn test_11_validate_telemetry_window_rejects_empty_and_sentinel() {
        assert!(validate_telemetry_window(&[]).is_err());
        assert!(validate_telemetry_window(&[10, 0xFF, 20]).is_err());
    }

    #[test]
    fn test_12_validate_telemetry_window_detects_u16_sum_overflow() {
        // 300 * 250 = 75_000 > u16::MAX (65_535)
        let big = [250_u8; 300];
        assert!(validate_telemetry_window(&big).is_err());
    }

    #[test]
    fn test_13_collatz_steps_zero_and_one() {
        assert_eq!(collatz_steps(0), None);
        assert_eq!(collatz_steps(1), Some(0));
    }

    #[test]
    fn test_14_collatz_steps_known_sequences() {
        // 6 -> 3 -> 10 -> 5 -> 16 -> 8 -> 4 -> 2 -> 1 (8 bước)
        assert_eq!(collatz_steps(6), Some(8));
        // 27 mất đúng 111 bước kinh điển
        assert_eq!(collatz_steps(27), Some(111));
    }

    #[test]
    fn test_15_collatz_steps_detects_u64_overflow() {
        assert_eq!(collatz_steps(u64::MAX), None);
    }

    #[test]
    fn test_16_countdown_sequence_normal_and_zero() {
        assert_eq!(countdown_sequence(5), vec![5, 4, 3, 2, 1]);
        assert_eq!(countdown_sequence(0), Vec::<u32>::new());
    }

    #[test]
    fn test_17_if_else_as_expression_requires_same_type() {
        let ready = true;
        let code = if ready { 200 } else { 503 };
        assert_eq!(code, 200);
    }

    #[test]
    fn test_18_never_type_break_and_return_unify_with_any_type() {
        let mut idx = 0;
        let found: i32 = loop {
            idx += 1;
            // Nhánh else trả kiểu `!` (Never) nên khớp được với nhánh `idx * 10` (kiểu i32)!
            let candidate: i32 = if idx < 4 { continue } else { idx * 10 };
            break candidate;
        };
        assert_eq!(found, 40);
    }

    #[test]
    fn test_19_exclusive_vs_inclusive_ranges() {
        let excl: Vec<i32> = (0..3).collect();
        let incl: Vec<i32> = (0..=3).collect();
        assert_eq!(excl, vec![0, 1, 2]);
        assert_eq!(incl, vec![0, 1, 2, 3]);
    }

    #[test]
    fn test_20_range_step_by_pattern() {
        let evens: Vec<u32> = (0..=10).step_by(2).collect();
        assert_eq!(evens, vec![0, 2, 4, 6, 8, 10]);
    }

    #[test]
    fn test_21_match_or_pattern_and_guard() {
        let classify = |n: i32| match n {
            0 => "zero",
            1 | 2 => "tiny",
            x if x < 0 => "negative",
            _ => "positive",
        };
        assert_eq!(classify(0), "zero");
        assert_eq!(classify(2), "tiny");
        assert_eq!(classify(-7), "negative");
        assert_eq!(classify(42), "positive");
    }

    #[test]
    fn test_22_labelled_block_returns_early_cleanly() {
        let result = 'parse: {
            for item in [2, 4, 7, 8] {
                if item % 2 != 0 {
                    break 'parse Err(item);
                }
            }
            Ok(())
        };
        assert_eq!(result, Err(7));
    }

    #[test]
    fn test_23_while_loop_stops_on_boundary_without_off_by_one() {
        let data = [10, 20, 30];
        let mut i = 0;
        let mut sum = 0;
        while i < data.len() {
            sum += data[i];
            i += 1;
        }
        assert_eq!(sum, 60);
    }

    #[test]
    fn test_24_empty_loop_range_is_safe_and_does_zero_iterations() {
        let mut hits = 0;
        #[allow(clippy::reversed_empty_ranges)]
        for _ in 5..2 {
            hits += 1;
        }
        assert_eq!(hits, 0);
    }
}
