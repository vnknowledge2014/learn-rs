#![forbid(unsafe_code)]

//! Chương 05: Hàm & chữ ký rõ ràng, khung Ngăn xếp (Stack Frame), vùng nhớ tự do (Heap),
//! giải phẫu `String` vs `&str`, chiến lược `with_capacity`, và `BufRead`/`Write` kiểm thử được.

use std::io::{self, BufRead, Cursor, Write};
use std::mem::{size_of, size_of_val};

/// Tính chỉ số khối cơ thể BMI = weight_kg / (height_m ^ 2) hoàn toàn trên Stack (`f64`).
/// Từ chối đầu vào không hữu hạn (`NaN`, `Infinity`) hoặc không dương (`<= 0.0`).
pub fn compute_bmi(weight_kg: f64, height_m: f64) -> Result<f64, String> {
    if !weight_kg.is_finite() || weight_kg <= 0.0 {
        return Err(format!("cân nặng không hợp lệ: {weight_kg}"));
    }
    if !height_m.is_finite() || height_m <= 0.0 {
        return Err(format!("chiều cao không hợp lệ: {height_m}"));
    }
    let bmi = weight_kg / (height_m * height_m);
    if !bmi.is_finite() {
        return Err("kết quả BMI tràn dải số thực hữu hạn".to_string());
    }
    Ok(bmi)
}

/// Phân loại trạng thái thể lực chuẩn WHO (không hở khoảng biên: `<18.5`, `<25.0`, `<30.0`, `>=30.0`).
pub fn body_status(bmi: f64) -> &'static str {
    if bmi < 18.5 {
        "Thiếu cân (cần bổ sung dinh dưỡng)"
    } else if bmi < 25.0 {
        "Thể trạng lý tưởng (cân đối)"
    } else if bmi < 30.0 {
        "Thừa cân (nên tăng cường vận động)"
    } else {
        "Béo phì (cần điều chỉnh chế độ sinh hoạt)"
    }
}

/// Trạng thái một bước theo dõi tăng trưởng bộ đệm `String` trên Heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeapGrowthStep {
    pub step: usize,
    pub len: usize,
    pub capacity: usize,
    pub reallocated: bool,
}

/// Ghi lại dấu vết cấp phát lại trên Heap khi nối từng đoạn chuỗi (so sánh `new` vs `with_capacity`).
pub fn trace_string_growth(chunks: &[&str], preallocate: usize) -> Vec<HeapGrowthStep> {
    let mut s = if preallocate == 0 {
        String::new()
    } else {
        String::with_capacity(preallocate)
    };
    let mut steps = Vec::with_capacity(chunks.len());

    for (idx, chunk) in chunks.iter().enumerate() {
        let prev_cap = s.capacity();
        s.push_str(chunk);
        let new_cap = s.capacity();
        steps.push(HeapGrowthStep {
            step: idx + 1,
            len: s.len(),
            capacity: new_cap,
            reallocated: new_cap > prev_cap,
        });
    }
    steps
}

/// Giải phẫu kích thước Stack và Heap của một đối tượng `String` vs lát cắt `&str`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringMemoryAnatomy {
    pub stack_string_bytes: usize,
    pub stack_str_slice_bytes: usize,
    pub heap_len: usize,
    pub heap_capacity: usize,
    pub spare_capacity: usize,
}

/// Đo trực tiếp kích thước thẻ điều khiển trên Stack (`ptr|len|cap` vs `ptr|len`) và bộ đệm Heap.
pub fn inspect_string_vs_slice(s: &String) -> StringMemoryAnatomy {
    StringMemoryAnatomy {
        stack_string_bytes: size_of_val(s),
        stack_str_slice_bytes: size_of::<&str>(),
        heap_len: s.len(),
        heap_capacity: s.capacity(),
        spare_capacity: s.capacity().saturating_sub(s.len()),
    }
}

/// Kết quả hoàn chỉnh của một phiên tính BMI qua I/O chuẩn.
#[derive(Debug, Clone, PartialEq)]
pub struct BmiReport {
    pub weight_kg: f64,
    pub height_m: f64,
    pub bmi: f64,
    pub status: &'static str,
    pub summary_line: String,
}

/// Đọc một số thực dương hữu hạn từ `reader` bằng cách tái sử dụng duy nhất 1 `String` buffer
/// (`buf.clear()`), flush lời nhắc ra `writer`, tự động thử lại nếu nhập sai và dừng sạch ở EOF.
pub fn read_positive_f64<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    prompt: &str,
) -> Result<f64, String> {
    let mut line_buf = String::with_capacity(32);
    loop {
        write!(writer, "{prompt}").map_err(|e| format!("lỗi ghi prompt: {e}"))?;
        writer.flush().map_err(|e| format!("lỗi flush: {e}"))?;

        line_buf.clear();
        let bytes_read = reader
            .read_line(&mut line_buf)
            .map_err(|e| format!("lỗi đọc I/O: {e}"))?;
        if bytes_read == 0 {
            return Err("hết dữ liệu nhập (EOF) trước khi nhận số dương hợp lệ".to_string());
        }

        let trimmed = line_buf.trim();
        if let Ok(val) = trimmed.parse::<f64>()
            && val.is_finite()
            && val > 0.0
        {
            return Ok(val);
        }

        writeln!(
            writer,
            "  [!] '{trimmed}' không phải số thực dương hợp lệ, vui lòng nhập lại."
        )
        .map_err(|e| format!("lỗi ghi cảnh báo: {e}"))?;
    }
}

/// Chạy một phiên tính BMI đầy đủ qua `BufRead` + `Write` (tiêm I/O để kiểm thử tự động 100%).
pub fn run_bmi_session<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
) -> Result<BmiReport, String> {
    let weight_kg = read_positive_f64(reader, writer, "Nhập cân nặng (kg): ")?;
    let height_m = read_positive_f64(reader, writer, "Nhập chiều cao (m): ")?;
    let bmi = compute_bmi(weight_kg, height_m)?;
    let status = body_status(bmi);

    let summary_line = format!("BMI={bmi:.2} | {status}");
    writeln!(writer, "=> Kết quả: {summary_line}").map_err(|e| format!("lỗi ghi báo cáo: {e}"))?;

    Ok(BmiReport {
        weight_kg,
        height_m,
        bmi,
        status,
        summary_line,
    })
}

fn main() {
    println!("============================================================");
    println!("CHƯƠNG 05 — HÀM, STACK VS HEAP, STRING GROWTH & STD::IO");
    println!("============================================================\n");

    // 1. Phiên nhập liệu BufRead/Write mô phỏng (tất định 100%, không treo trên CI hay WASM)
    let simulated_input = Cursor::new("abc\n-10\n68.5\n1.72\n");
    let mut reader = io::BufReader::new(simulated_input);
    let mut transcript = Vec::new();
    let report = run_bmi_session(&mut reader, &mut transcript).expect("phiên mẫu phải thành công");

    println!("1) Dấu vết phiên I/O kiểm thử được (có tự động thử lại khi nhập sai):");
    for line in String::from_utf8_lossy(&transcript).lines() {
        println!("   {line}");
    }
    println!(
        "   [Report] weight={}kg, height={}m, bmi={:.2}",
        report.weight_kg, report.height_m, report.bmi
    );

    // 2. Giải phẫu Stack vs Heap cho String vs &str
    let sample = String::from("Báo cáo sức khỏe Rust 2024");
    let anatomy = inspect_string_vs_slice(&sample);
    println!(
        "\n2) Giải phẫu bộ nhớ String vs &str (usize = {} byte):",
        size_of::<usize>()
    );
    println!(
        "   String (ptr|len|cap) trên Stack: {}B | &str (ptr|len): {}B | Heap len={}B, cap={}B, spare={}B",
        anatomy.stack_string_bytes,
        anatomy.stack_str_slice_bytes,
        anatomy.heap_len,
        anatomy.heap_capacity,
        anatomy.spare_capacity
    );

    // 3. Đối chiếu tái cấp phát Heap: String::new() vs String::with_capacity()
    let chunks = [
        "[2026]",
        " ",
        "Rust ",
        "Stack/",
        "Heap ",
        "Telemetry ",
        "Trace",
    ];
    let unreserved = trace_string_growth(&chunks, 0);
    let reserved = trace_string_growth(&chunks, 64);
    let reallocs_unreserved = unreserved.iter().filter(|s| s.reallocated).count();
    let reallocs_reserved = reserved.iter().filter(|s| s.reallocated).count();
    println!("\n3) Tái cấp phát Heap qua {} lần push_str:", chunks.len());
    println!("   - String::new()             : {reallocs_unreserved} lần mở rộng vùng Heap");
    println!("   - String::with_capacity(64) : {reallocs_reserved} lần mở rộng vùng Heap");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_compute_bmi_valid_case() {
        let bmi = compute_bmi(68.5, 1.72).unwrap();
        assert!((bmi - 23.1544).abs() < 0.01);
    }

    #[test]
    fn test_02_compute_bmi_rejects_zero_or_negative_inputs() {
        assert!(compute_bmi(0.0, 1.70).is_err());
        assert!(compute_bmi(-50.0, 1.70).is_err());
        assert!(compute_bmi(60.0, 0.0).is_err());
        assert!(compute_bmi(60.0, -1.70).is_err());
    }

    #[test]
    fn test_03_compute_bmi_rejects_nan_and_infinity() {
        assert!(compute_bmi(f64::NAN, 1.7).is_err());
        assert!(compute_bmi(60.0, f64::NAN).is_err());
        assert!(compute_bmi(f64::INFINITY, 1.7).is_err());
        // Chiều cao quá bé gây chia ra INFINITY -> phải báo lỗi
        assert!(compute_bmi(1e308, 1e-20).is_err());
    }

    #[test]
    fn test_04_body_status_all_who_thresholds_have_no_gaps() {
        assert!(body_status(18.49).starts_with("Thiếu cân"));
        assert!(body_status(18.5).starts_with("Thể trạng lý tưởng"));
        assert!(body_status(24.99).starts_with("Thể trạng lý tưởng"));
        assert!(body_status(25.0).starts_with("Thừa cân"));
        assert!(body_status(29.99).starts_with("Thừa cân"));
        assert!(body_status(30.0).starts_with("Béo phì"));
    }

    #[test]
    fn test_05_string_new_does_not_allocate_heap_until_push() {
        let empty = String::new();
        let anatomy = inspect_string_vs_slice(&empty);
        assert_eq!(anatomy.heap_len, 0);
        assert_eq!(anatomy.heap_capacity, 0);
        assert_eq!(anatomy.spare_capacity, 0);
    }

    #[test]
    fn test_06_string_and_str_slice_stack_word_sizes_match_pointer_width() {
        let s = String::from("Rust 2024");
        let anatomy = inspect_string_vs_slice(&s);
        let w = size_of::<usize>();
        assert_eq!(anatomy.stack_string_bytes, 3 * w); // ptr + len + capacity
        assert_eq!(anatomy.stack_str_slice_bytes, 2 * w); // fat pointer: ptr + len
        assert_eq!(anatomy.heap_len, 9);
        assert!(anatomy.heap_capacity >= anatomy.heap_len);
    }

    #[test]
    fn test_07_trace_string_growth_without_preallocation_reallocates_repeatedly() {
        let chunks = [
            "a",
            "bbbb",
            "cccccccc",
            "dddddddddddddddd",
            "eeeeeeeeeeeeeeee",
        ];
        let steps = trace_string_growth(&chunks, 0);
        assert_eq!(steps.len(), chunks.len());
        let realloc_count = steps.iter().filter(|s| s.reallocated).count();
        assert!(realloc_count >= 2);
        assert_eq!(steps.last().unwrap().len, 45);
    }

    #[test]
    fn test_08_trace_string_growth_with_capacity_achieves_zero_reallocations() {
        let chunks = [
            "a",
            "bbbb",
            "cccccccc",
            "dddddddddddddddd",
            "eeeeeeeeeeeeeeee",
        ];
        let steps = trace_string_growth(&chunks, 64);
        assert!(steps.iter().all(|s| !s.reallocated));
        assert_eq!(steps.last().unwrap().capacity, 64);
    }

    #[test]
    fn test_09_read_positive_f64_accepts_first_valid_trimmed_line() {
        let mut reader = Cursor::new("  72.25 \n");
        let mut out = Vec::new();
        let v = read_positive_f64(&mut reader, &mut out, "Weight: ").unwrap();
        assert!((v - 72.25).abs() < 1e-9);
        assert_eq!(String::from_utf8(out).unwrap(), "Weight: ");
    }

    #[test]
    fn test_10_read_positive_f64_retries_after_non_numeric_and_non_positive() {
        let mut reader = Cursor::new("hello\n0\n-5.5\nNaN\ninf\n65.0\n");
        let mut out = Vec::new();
        let v = read_positive_f64(&mut reader, &mut out, "kg? ").unwrap();
        assert!((v - 65.0).abs() < 1e-9);
        let printed = String::from_utf8(out).unwrap();
        assert!(printed.contains("'hello' không phải số thực dương hợp lệ"));
        assert!(printed.contains("'-5.5' không phải số thực dương hợp lệ"));
    }

    #[test]
    fn test_11_read_positive_f64_errors_cleanly_on_eof() {
        let mut reader = Cursor::new("invalid\n");
        let mut out = Vec::new();
        let err = read_positive_f64(&mut reader, &mut out, "kg? ").unwrap_err();
        assert!(err.contains("EOF"));
    }

    #[test]
    fn test_12_run_bmi_session_end_to_end() {
        let mut reader = Cursor::new("70.0\n1.75\n");
        let mut out = Vec::new();
        let report = run_bmi_session(&mut reader, &mut out).unwrap();
        // 70 / (1.75 * 1.75) = 70 / 3.0625 = 22.857...
        assert!((report.bmi - 22.8571).abs() < 0.01);
        assert!(report.status.starts_with("Thể trạng lý tưởng"));
        assert!(report.summary_line.contains("BMI=22.86"));
        let log = String::from_utf8(out).unwrap();
        assert!(log.contains("Nhập cân nặng (kg): "));
        assert!(log.contains("=> Kết quả: BMI=22.86"));
    }

    #[test]
    fn test_13_run_bmi_session_fails_on_incomplete_input() {
        let mut reader = Cursor::new("70.0\n"); // thiếu chiều cao
        let mut out = Vec::new();
        assert!(run_bmi_session(&mut reader, &mut out).is_err());
    }

    #[test]
    fn test_14_string_clear_preserves_heap_capacity_for_buffer_reuse() {
        let mut buf = String::with_capacity(64);
        buf.push_str("dòng 1");
        let cap_before = buf.capacity();
        buf.clear();
        assert_eq!(buf.len(), 0);
        assert_eq!(buf.capacity(), cap_before);
    }

    #[test]
    fn test_15_string_shrink_to_fit_releases_unused_tail_when_oversized() {
        let mut buf = String::with_capacity(512);
        buf.push_str("hi");
        buf.shrink_to_fit();
        assert!(buf.capacity() < 512);
        assert_eq!(buf, "hi");
    }

    #[test]
    fn test_16_expression_return_vs_early_return_parity() {
        fn with_early(x: i32) -> i32 {
            if x < 0 {
                return 0;
            }
            x * 2
        }
        fn pure_expr(x: i32) -> i32 {
            if x < 0 { 0 } else { x * 2 }
        }
        for n in [-5, 0, 7] {
            assert_eq!(with_early(n), pure_expr(n));
        }
    }

    #[test]
    fn test_17_stack_array_vs_vec_heap_control_header() {
        let on_stack = [1_u64, 2, 3, 4]; // 32 byte toàn bộ trên Stack
        let on_heap = vec![1_u64, 2, 3, 4]; // 3 * usize trên Stack, 32 byte nằm trên Heap
        assert_eq!(size_of_val(&on_stack), 32);
        assert_eq!(size_of_val(&on_heap), 3 * size_of::<usize>());
    }

    #[test]
    fn test_18_push_empty_str_to_empty_string_keeps_zero_capacity() {
        let steps = trace_string_growth(&[""], 0);
        assert_eq!(steps[0].len, 0);
        assert_eq!(steps[0].capacity, 0);
        assert!(!steps[0].reallocated);
    }

    #[test]
    fn test_19_utf8_byte_length_vs_char_count_inside_string() {
        let s = String::from("Sức khỏe 💪");
        assert_eq!(s.chars().count(), 10);
        assert!(s.len() > s.chars().count());
    }

    #[test]
    fn test_20_read_positive_f64_handles_crlf_line_endings() {
        let mut reader = Cursor::new("55.5\r\n");
        let mut out = Vec::new();
        let val = read_positive_f64(&mut reader, &mut out, "").unwrap();
        assert!((val - 55.5).abs() < 1e-9);
    }

    #[test]
    fn test_21_stack_frame_recursion_base_case_terminates_cleanly() {
        fn sum_down(n: u32, acc: u32) -> u32 {
            if n == 0 {
                acc
            } else {
                sum_down(n - 1, acc + n)
            }
        }
        assert_eq!(sum_down(10, 0), 55);
    }

    #[test]
    fn test_22_static_str_reference_has_zero_spare_capacity_overhead() {
        let lit: &'static str = "RODATA";
        assert_eq!(size_of::<&str>(), 2 * size_of::<usize>());
        assert_eq!(lit.len(), 6);
    }

    #[test]
    fn test_23_diverging_function_coerces_to_expected_type() {
        fn fail_now() -> ! {
            panic!("intentional diverge test")
        }
        let ok = true;
        let x: i32 = if ok { 99 } else { fail_now() };
        assert_eq!(x, 99);
    }

    #[test]
    fn test_24_writer_error_is_propagated_cleanly() {
        struct AlwaysFailWriter;
        impl Write for AlwaysFailWriter {
            fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("broken pipe"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut reader = Cursor::new("10.0\n");
        let mut writer = AlwaysFailWriter;
        assert!(read_positive_f64(&mut reader, &mut writer, "in: ").is_err());
    }
}
