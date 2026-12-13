#![forbid(unsafe_code)]

//! Chương 01: Giải phẫu bit, byte, Two's Complement, Endianness,
//! IEEE 754 `f64`, UTF-8 và căn chỉnh bộ nhớ (`#[repr(C)]` vs `#[repr(Rust)]`).

use std::mem::{align_of, offset_of, size_of};

/// Định dạng 1 byte thành chuỗi 8 bit dạng `"0100_0001"` (nhóm theo nibble 4 bit).
pub fn format_bits_u8(byte: u8) -> String {
    let mut out = String::with_capacity(9);
    for bit_pos in (0..8).rev() {
        out.push(if (byte >> bit_pos) & 1 == 1 { '1' } else { '0' });
        if bit_pos == 4 {
            out.push('_');
        }
    }
    out
}

/// Phân tích chuỗi nhị phân 8 bit (bỏ qua dấu `_`) thành `u8`.
pub fn byte_from_bits(bits: &str) -> Result<u8, String> {
    let mut acc: u8 = 0;
    let mut count: usize = 0;
    for ch in bits.chars() {
        match ch {
            '_' => {}
            '0' => {
                acc <<= 1;
                count += 1;
            }
            '1' => {
                acc = (acc << 1) | 1;
                count += 1;
            }
            other => {
                return Err(format!(
                    "ký tự không hợp lệ '{other}': chỉ chấp nhận '0', '1', '_'"
                ));
            }
        }
    }
    if count != 8 {
        return Err(format!(
            "cần đúng 8 bit để tạo 1 byte, nhận được {count} bit"
        ));
    }
    Ok(acc)
}

/// Hai góc nhìn trên CÙNG một mẫu 8 bit trong RAM: `u8` không dấu và `i8` bù 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwosComplementView {
    pub raw_u8: u8,
    pub as_i8: i8,
    pub bits: String,
    pub is_negative_msb: bool,
}

/// Diễn giải cùng một byte `raw` đồng thời dưới dạng `u8` (`0..=255`) và `i8` (`-128..=127`).
pub fn inspect_twos_complement(raw: u8) -> TwosComplementView {
    TwosComplementView {
        raw_u8: raw,
        as_i8: i8::from_be_bytes([raw]),
        bits: format_bits_u8(raw),
        is_negative_msb: (raw & 0x80) != 0,
    }
}

/// Thứ tự sắp xếp các byte trong RAM cho số 32-bit `u32`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndianView {
    pub value: u32,
    pub little_endian: [u8; 4],
    pub big_endian: [u8; 4],
}

/// Trả về cách CPU trải 4 byte của `value` theo Little-Endian và Big-Endian.
pub fn inspect_endianness(value: u32) -> EndianView {
    EndianView {
        value,
        little_endian: value.to_le_bytes(),
        big_endian: value.to_be_bytes(),
    }
}

/// Giải phẫu 64 bit của một số dấu phẩy động chuẩn IEEE 754 `f64`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Float64Anatomy {
    pub sign_bit: u8,
    pub exponent_bits: u16,
    pub unbiased_exponent: i16,
    pub mantissa_bits: u64,
    pub raw_bits: u64,
    pub bits_hex: String,
}

/// Tách `f64` thành 1 bit dấu, 11 bit mũ (đã lệch bias 1023) và 52 bit định trị.
pub fn inspect_f64(value: f64) -> Float64Anatomy {
    let raw_bits = value.to_bits();
    let sign_bit = ((raw_bits >> 63) & 1) as u8;
    let exponent_bits = ((raw_bits >> 52) & 0x7FF) as u16;
    let mantissa_bits = raw_bits & 0x000F_FFFF_FFFF_FFFF;
    let unbiased_exponent = (exponent_bits as i16) - 1023;

    Float64Anatomy {
        sign_bit,
        exponent_bits,
        unbiased_exponent,
        mantissa_bits,
        raw_bits,
        bits_hex: format!("0x{raw_bits:016X}"),
    }
}

/// Thống kê kích thước UTF-8 theo từng ký tự Unicode (`char`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Utf8GlyphReport {
    pub ch: char,
    pub codepoint: u32,
    pub byte_len: usize,
    pub hex_bytes: Vec<String>,
}

/// Kiểm tra chuỗi `&str`: trả về `(tổng byte UTF-8, số ký tự Unicode, chi tiết từng ký tự)`.
pub fn inspect_utf8(text: &str) -> (usize, usize, Vec<Utf8GlyphReport>) {
    let mut reports = Vec::new();
    for ch in text.chars() {
        let mut buf = [0u8; 4];
        let encoded = ch.encode_utf8(&mut buf);
        let hex_bytes = encoded
            .as_bytes()
            .iter()
            .map(|b| format!("0x{b:02X}"))
            .collect();
        reports.push(Utf8GlyphReport {
            ch,
            codepoint: ch as u32,
            byte_len: encoded.len(),
            hex_bytes,
        });
    }
    (text.len(), reports.len(), reports)
}

/// Bố cục kiểu C (`#[repr(C)]`) sắp trường xấu: chen 14 byte padding -> tốn 24 byte.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnpackedHeader {
    pub tag: u8,
    pub sequence: u64,
    pub flags: u8,
}

/// Bố cục kiểu C khi lập trình viên tự xếp trường từ lớn xuống nhỏ -> còn 16 byte.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReorderedCHeader {
    pub sequence: u64,
    pub tag: u8,
    pub flags: u8,
}

/// Bố cục mặc định của Rust (`#[repr(Rust)]`): trình biên dịch tự sắp xếp lại còn 16 byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RustAutoHeader {
    pub tag: u8,
    pub sequence: u64,
    pub flags: u8,
}

/// Tóm tắt kích thước, căn chỉnh và độ lệch byte (offset) của các header mẫu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutSummary {
    pub unpacked_size: usize,
    pub unpacked_align: usize,
    pub unpacked_seq_offset: usize,
    pub reordered_c_size: usize,
    pub rust_auto_size: usize,
    pub rust_auto_align: usize,
    pub bytes_saved_per_item: usize,
}

/// Tính bản đồ bộ nhớ thực tế của các cấu trúc header bằng `std::mem`.
pub fn measure_header_layouts() -> LayoutSummary {
    let unpacked_size = size_of::<UnpackedHeader>();
    let reordered_c_size = size_of::<ReorderedCHeader>();
    let rust_auto_size = size_of::<RustAutoHeader>();
    LayoutSummary {
        unpacked_size,
        unpacked_align: align_of::<UnpackedHeader>(),
        unpacked_seq_offset: offset_of!(UnpackedHeader, sequence),
        reordered_c_size,
        rust_auto_size,
        rust_auto_align: align_of::<RustAutoHeader>(),
        bytes_saved_per_item: unpacked_size.saturating_sub(rust_auto_size),
    }
}

/// Tính tổng kiểm chứng đơn giản từ header nhằm minh hoạ thao tác trường thực tế.
pub fn packet_tag_digest(h: &RustAutoHeader) -> u64 {
    h.sequence ^ (((h.tag as u64) << 8) | (h.flags as u64))
}

/// Cắt tiền tố tối đa `max_bytes` sao cho luôn dừng tại ranh giới ký tự UTF-8 hợp lệ (không panic).
pub fn safe_utf8_prefix(text: &str, max_bytes: usize) -> &str {
    let mut boundary = max_bytes.min(text.len());
    while boundary > 0 && !text.is_char_boundary(boundary) {
        boundary -= 1;
    }
    &text[..boundary]
}

/// Tính `(số phần tử khớp 1 Cache Line 64B, tổng số Cache Line cần đọc)` cho mảng `total_items`.
pub fn cache_line_fit_report(item_size: usize, total_items: usize) -> (usize, usize) {
    if item_size == 0 {
        return (usize::MAX, 0);
    }
    if item_size > 64 {
        return (0, total_items.saturating_mul(item_size).div_ceil(64));
    }
    let per_line = 64 / item_size;
    let lines_needed = total_items.div_ceil(per_line);
    (per_line, lines_needed)
}

fn main() {
    println!("=============================================================");
    println!("CHƯƠNG 01 — BỘ NHỚ CPU, BIT, BYTE, IEEE 754, UTF-8 & ALIGN");
    println!("=============================================================\n");

    // 1. Hai góc nhìn trên cùng mẫu bit (u8 vs i8 bù 2)
    println!("1) Bù 2 (Two's Complement) — Cùng mẫu bit trong RAM:");
    for sample in [
        0b0100_0001_u8,
        0b0111_1111_u8,
        0b1000_0000_u8,
        0b1111_1111_u8,
    ] {
        let view = inspect_twos_complement(sample);
        println!(
            "   bits={} | u8={:>3} | i8={:>4} | msb_neg={}",
            view.bits, view.raw_u8, view.as_i8, view.is_negative_msb
        );
    }

    // 2. Endianness
    let magic = 0x1234_5678_u32;
    let end = inspect_endianness(magic);
    println!("\n2) Thứ tự byte cho 0x{:08X}:", end.value);
    println!("   Little-Endian (x86/ARM) : {:02X?}", end.little_endian);
    println!("   Big-Endian (mạng TCP/IP): {:02X?}", end.big_endian);

    // 3. Giải phẫu IEEE 754 f64 (0.1 + 0.2 vs 0.3)
    let sum = 0.1_f64 + 0.2_f64;
    let exact = 0.3_f64;
    let sum_anat = inspect_f64(sum);
    let exact_anat = inspect_f64(exact);
    println!("\n3) Giải phẫu IEEE 754 f64 (vì sao 0.1 + 0.2 != 0.3):");
    println!(
        "   0.1 + 0.2 = {:.17} | hex={} (mũ={}, mantissa=0x{:X})",
        sum, sum_anat.bits_hex, sum_anat.unbiased_exponent, sum_anat.mantissa_bits
    );
    println!(
        "   0.3       = {:.17} | hex={} (lệch {} ULP)",
        exact,
        exact_anat.bits_hex,
        sum_anat.raw_bits.abs_diff(exact_anat.raw_bits)
    );

    // 4. UTF-8 đa byte
    let greeting = "Việt🦀";
    let (byte_len, char_count, glyphs) = inspect_utf8(greeting);
    println!(
        "\n4) UTF-8 cho \"{}\": {} byte trên RAM, {} ký tự Unicode:",
        greeting, byte_len, char_count
    );
    for g in glyphs {
        println!(
            "   '{}' (U+{:04X}) -> {} byte: {}",
            g.ch,
            g.codepoint,
            g.byte_len,
            g.hex_bytes.join(" ")
        );
    }

    // 5. Alignment & #[repr(C)] vs #[repr(Rust)]
    let unpacked = UnpackedHeader {
        tag: 1,
        sequence: 9001,
        flags: 0x0F,
    };
    let reordered_c = ReorderedCHeader {
        sequence: 9001,
        tag: 1,
        flags: 0x0F,
    };
    let rust_auto = RustAutoHeader {
        tag: 1,
        sequence: 9001,
        flags: 0x0F,
    };
    let lay = measure_header_layouts();
    println!("\n5) Căn chỉnh bộ nhớ & tiết kiệm Cache Line (64 byte):");
    println!(
        "   #[repr(C)] chưa sắp (tag={}, seq={}, flags={}): {} byte (align={}, seq ở offset {})",
        unpacked.tag,
        unpacked.sequence,
        unpacked.flags,
        lay.unpacked_size,
        lay.unpacked_align,
        lay.unpacked_seq_offset
    );
    println!(
        "   #[repr(C)] đã sắp  (seq={}, tag={})          : {} byte",
        reordered_c.sequence, reordered_c.tag, lay.reordered_c_size
    );
    println!(
        "   #[repr(Rust)] tự động (digest=0x{:X})          : {} byte (tiết kiệm {} byte/bản ghi)",
        packet_tag_digest(&rust_auto),
        lay.rust_auto_size,
        lay.bytes_saved_per_item
    );

    let (before_per_line, before_lines) = cache_line_fit_report(lay.unpacked_size, 100);
    let (after_per_line, after_lines) = cache_line_fit_report(lay.rust_auto_size, 100);
    println!(
        "   100 bản ghi: {} item/64B ({} dòng) -> {} item/64B ({} dòng) | Tiền tố an toàn 4B: \"{}\"",
        before_per_line,
        before_lines,
        after_per_line,
        after_lines,
        safe_utf8_prefix(greeting, 4)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_format_bits_nibble_boundaries() {
        assert_eq!(format_bits_u8(0x00), "0000_0000");
        assert_eq!(format_bits_u8(0x41), "0100_0001");
        assert_eq!(format_bits_u8(0xFF), "1111_1111");
    }

    #[test]
    fn test_02_byte_from_bits_roundtrip() {
        for b in [0_u8, 1, 42, 65, 127, 128, 254, 255] {
            let formatted = format_bits_u8(b);
            assert_eq!(byte_from_bits(&formatted), Ok(b));
        }
    }

    #[test]
    fn test_03_byte_from_bits_without_underscore() {
        assert_eq!(byte_from_bits("10100101"), Ok(0xA5));
    }

    #[test]
    fn test_04_byte_from_bits_rejects_wrong_length() {
        assert!(byte_from_bits("0101").is_err());
        assert!(byte_from_bits("0101_0101_1").is_err());
    }

    #[test]
    fn test_05_byte_from_bits_rejects_invalid_digit() {
        assert!(byte_from_bits("0102_0000").is_err());
        assert!(byte_from_bits("010a_0000").is_err());
    }

    #[test]
    fn test_06_twos_complement_max_positive_and_min_negative() {
        let max_pos = inspect_twos_complement(0b0111_1111);
        assert_eq!(max_pos.raw_u8, 127);
        assert_eq!(max_pos.as_i8, 127);
        assert!(!max_pos.is_negative_msb);

        let min_neg = inspect_twos_complement(0b1000_0000);
        assert_eq!(min_neg.raw_u8, 128);
        assert_eq!(min_neg.as_i8, -128);
        assert!(min_neg.is_negative_msb);
    }

    #[test]
    fn test_07_twos_complement_all_ones_is_minus_one() {
        let view = inspect_twos_complement(0xFF);
        assert_eq!(view.raw_u8, 255);
        assert_eq!(view.as_i8, -1);
        assert_eq!(view.bits, "1111_1111");
    }

    #[test]
    fn test_08_endianness_splits_bytes_in_opposite_order() {
        let ev = inspect_endianness(0x1234_5678);
        assert_eq!(ev.little_endian, [0x78, 0x56, 0x34, 0x12]);
        assert_eq!(ev.big_endian, [0x12, 0x34, 0x56, 0x78]);
    }

    #[test]
    fn test_09_endianness_symmetric_bytes_match() {
        let ev = inspect_endianness(0xAB00_00AB);
        assert_eq!(ev.little_endian, ev.big_endian);
    }

    #[test]
    fn test_10_ieee754_one_and_minus_two_point_five() {
        let one = inspect_f64(1.0);
        assert_eq!(one.sign_bit, 0);
        assert_eq!(one.exponent_bits, 1023);
        assert_eq!(one.unbiased_exponent, 0);
        assert_eq!(one.mantissa_bits, 0);

        let neg = inspect_f64(-2.5);
        assert_eq!(neg.sign_bit, 1);
        assert_eq!(neg.unbiased_exponent, 1); // -2.5 = -1.25 * 2^1
        assert_eq!(neg.mantissa_bits, 1_u64 << 50); // phần thập phân 0.25
    }

    #[test]
    fn test_11_ieee754_zero_point_one_plus_two_is_one_ulp_above() {
        let sum = inspect_f64(0.1_f64 + 0.2_f64);
        let target = inspect_f64(0.3_f64);
        assert_ne!(sum.raw_bits, target.raw_bits);
        assert_eq!(sum.raw_bits - target.raw_bits, 1);
    }

    #[test]
    fn test_12_utf8_ascii_vs_vietnamese_vs_emoji() {
        let (bytes, chars, glyphs) = inspect_utf8("Việt🦀");
        assert_eq!(chars, 5);
        assert_eq!(bytes, 1 + 1 + 3 + 1 + 4);
        assert_eq!(glyphs[0].byte_len, 1); // 'V'
        assert_eq!(glyphs[2].ch, 'ệ');
        assert_eq!(glyphs[2].byte_len, 3);
        assert_eq!(glyphs[4].ch, '🦀');
        assert_eq!(glyphs[4].byte_len, 4);
    }

    #[test]
    fn test_13_utf8_empty_string_has_zero_bytes_and_chars() {
        let (bytes, chars, glyphs) = inspect_utf8("");
        assert_eq!(bytes, 0);
        assert_eq!(chars, 0);
        assert!(glyphs.is_empty());
    }

    #[test]
    fn test_14_unpacked_c_layout_wastes_fourteen_bytes() {
        let lay = measure_header_layouts();
        assert_eq!(lay.unpacked_size, 24);
        assert_eq!(lay.unpacked_align, 8);
        // tag ở byte 0, 7 byte đệm, rồi sequence bắt đầu ở byte 8
        assert_eq!(lay.unpacked_seq_offset, 8);
    }

    #[test]
    fn test_15_rust_auto_reorders_without_user_intervention() {
        let lay = measure_header_layouts();
        assert_eq!(lay.reordered_c_size, 16);
        assert_eq!(lay.rust_auto_size, 16);
        assert_eq!(lay.rust_auto_align, 8);
        assert_eq!(lay.bytes_saved_per_item, 8);
    }

    #[test]
    fn test_16_sixty_four_byte_cache_line_capacity_gain() {
        let lay = measure_header_layouts();
        let before_per_line = 64 / lay.unpacked_size;
        let after_per_line = 64 / lay.rust_auto_size;
        assert_eq!(before_per_line, 2); // 24*2 = 48B (còn 16B thừa không đủ 1 struct thứ 3)
        assert_eq!(after_per_line, 4); // 16*4 = 64B khớp khít 1 Cache Line
    }

    #[test]
    fn test_17_packet_tag_digest_reads_every_field() {
        let h = RustAutoHeader {
            tag: 0x0A,
            sequence: 0x1000_0000,
            flags: 0x05,
        };
        assert_eq!(packet_tag_digest(&h), 0x1000_0000 ^ 0x0A05);
    }

    #[test]
    fn test_18_twos_complement_plus_one_wraps_from_max() {
        let max_signed: i8 = 127;
        assert_eq!(max_signed.wrapping_add(1), -128);
        assert_eq!(u8::MAX.wrapping_add(1), 0);
    }

    #[test]
    fn test_19_safe_utf8_prefix_backs_off_from_mid_glyph() {
        let s = "Việt🦀";
        // Byte 0='V', 1='i', 2..5='ệ' (3 byte) -> cắt 4 byte phải lùi về 2 ("Vi")
        assert_eq!(safe_utf8_prefix(s, 4), "Vi");
        assert_eq!(safe_utf8_prefix(s, 5), "Việ");
        // Byte 6..10='🦀' -> cắt 8 byte phải lùi về 6 ("Việt")
        assert_eq!(safe_utf8_prefix(s, 8), "Việt");
    }

    #[test]
    fn test_20_safe_utf8_prefix_caps_above_len_and_zero() {
        let s = "Việt🦀";
        assert_eq!(safe_utf8_prefix(s, 0), "");
        assert_eq!(safe_utf8_prefix(s, 999), s);
    }

    #[test]
    fn test_21_cache_line_fit_report_exact_packing() {
        assert_eq!(cache_line_fit_report(24, 100), (2, 50));
        assert_eq!(cache_line_fit_report(16, 100), (4, 25));
    }

    #[test]
    fn test_22_cache_line_fit_report_large_or_empty() {
        assert_eq!(cache_line_fit_report(0, 10), (usize::MAX, 0));
        assert_eq!(cache_line_fit_report(16, 0), (4, 0));
        assert_eq!(cache_line_fit_report(80, 2), (0, 3));
    }
}
