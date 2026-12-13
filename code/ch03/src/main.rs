#![forbid(unsafe_code)]

//! Chương 03: Bất biến mặc định, che khuất (Shadowing), chính sách tràn số,
//! chuyển đổi an toàn kiêm chống lỗi Ariane 5 (`TryFrom`), FinOps số nguyên và kiểu ghép.

/// Chính sách xử lý tràn số học cho kiểu nguyên `u8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowPolicy {
    Checked,
    Saturating,
    Wrapping,
}

/// Cộng hai số `u8` theo chính sách tràn số tường minh thay vì phó mặc cho Debug/Release.
pub fn apply_u8_add(a: u8, b: u8, policy: OverflowPolicy) -> Result<u8, String> {
    match policy {
        OverflowPolicy::Checked => a
            .checked_add(b)
            .ok_or_else(|| format!("tràn số u8: {a} + {b} vượt quá {}", u8::MAX)),
        OverflowPolicy::Saturating => Ok(a.saturating_add(b)),
        OverflowPolicy::Wrapping => Ok(a.wrapping_add(b)),
    }
}

/// Chuyển đổi vận tốc ngang `f64` sang `i16` an toàn (loại bỏ lỗi tràn Ariane 5 Flight 501).
///
/// Từ chối `NaN`, `Infinity` và mọi giá trị nằm ngoài dải `[-32768.0, 32767.0]`
/// thay vì để phép ép `as i16` cắt/bão hòa âm thầm.
pub fn ariane_safe_f64_to_i16(horizontal_velocity: f64) -> Result<i16, String> {
    if !horizontal_velocity.is_finite() {
        return Err(format!(
            "vận tốc không hữu hạn (NaN/Infinity): {horizontal_velocity}"
        ));
    }
    let min = f64::from(i16::MIN);
    let max = f64::from(i16::MAX);
    if horizontal_velocity < min || horizontal_velocity > max {
        return Err(format!(
            "vượt dải i16 [{min}, {max}]: nhận {horizontal_velocity}"
        ));
    }
    Ok(horizontal_velocity.trunc() as i16)
}

/// Đơn vị tiền tệ tuyệt đối tính bằng cent nguyên có dấu (`1 USD = 100 cent`), tránh `f64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MoneyCents(pub i64);

impl MoneyCents {
    /// Cộng hai khoản tiền với kiểm tra tràn `checked_add`.
    pub fn checked_add(self, rhs: MoneyCents) -> Result<MoneyCents, String> {
        self.0
            .checked_add(rhs.0)
            .map(MoneyCents)
            .ok_or_else(|| format!("tràn i64 khi cộng {} + {}", self.0, rhs.0))
    }

    /// Trừ hai khoản tiền với kiểm tra tràn `checked_sub`.
    pub fn checked_sub(self, rhs: MoneyCents) -> Result<MoneyCents, String> {
        self.0
            .checked_sub(rhs.0)
            .map(MoneyCents)
            .ok_or_else(|| format!("tràn i64 khi trừ {} - {}", self.0, rhs.0))
    }

    /// Áp dụng mức giảm giá theo điểm cơ bản (`bps`: 0..=10_000, trong đó 100 bps = 1%).
    /// Tính trung gian trên `i128` để tránh tràn số khi nhân đơn giá lớn.
    pub fn checked_apply_discount_bps(self, bps: u16) -> Result<MoneyCents, String> {
        if bps > 10_000 {
            return Err(format!("tỷ lệ giảm giá vượt quá 10000 bps (100%): {bps}"));
        }
        let remain_bps = i128::from(10_000 - bps);
        let scaled = i128::from(self.0) * remain_bps / 10_000;
        let narrowed = i64::try_from(scaled).map_err(|_| format!("kết quả vượt i64: {scaled}"))?;
        Ok(MoneyCents(narrowed))
    }
}

/// Phân loại 4 trạng thái IEEE 754 của một giá trị `f64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatClass {
    Zero,
    Finite,
    Infinite,
    NaN,
}

/// Phân loại số thực `f64` bằng phương thức chuẩn thay vì so sánh `x == f64::NAN`.
pub fn classify_f64(x: f64) -> FloatClass {
    if x.is_nan() {
        FloatClass::NaN
    } else if x.is_infinite() {
        FloatClass::Infinite
    } else if x == 0.0 {
        FloatClass::Zero
    } else {
        FloatClass::Finite
    }
}

/// Mảng cố định 4 cảm biến nằm gọn trên Stack (`[i16; 4]` = 8 byte).
pub type SensorQuad = [i16; 4];

/// Tính `(min, max, tổng_i32)` trên mảng 4 cảm biến Stack mà không sợ tràn `i16`.
pub fn summarize_quad(readings: SensorQuad) -> (i16, i16, i32) {
    let mut min_v = readings[0];
    let mut max_v = readings[0];
    let mut sum: i32 = 0;

    for val in readings {
        if val < min_v {
            min_v = val;
        }
        if val > max_v {
            max_v = val;
        }
        sum += i32::from(val);
    }
    (min_v, max_v, sum)
}

/// Ép hẹp an toàn từ `u16` xuống `u8` dùng `TryFrom`: từ chối nếu vượt `255`.
pub fn narrow_u16_safe(v: u16) -> Result<u8, String> {
    u8::try_from(v).map_err(|_| format!("giá trị {v} vượt dải u8 [0, 255]"))
}

/// Ép hẹp kiểu C bằng toán tử `as`: tự động giữ 8 bit thấp (gây mất bit cao nếu > 255).
pub const fn narrow_u16_truncating(v: u16) -> u8 {
    v as u8
}

fn main() {
    println!("============================================================");
    println!("CHƯƠNG 03 — BẤT BIẾN, SHADOWING, TRÀN SỐ & ARIANE-SAFE CAST");
    println!("============================================================\n");

    // 1. Che khuất biến (Shadowing) đổi từ chuỗi sang số mà vẫn giữ bất biến
    let raw_count = "  42 ";
    let raw_count: u16 = raw_count.trim().parse().expect("chuỗi phải là số u16");
    println!("1) Shadowing chuyển chuỗi -> u16 bất biến: {raw_count}");

    // 2. Đối chiếu 3 chính sách tràn số u8
    println!("\n2) Chính sách tràn số khi cộng 200 + 100 (dải u8 tối đa 255):");
    for (name, policy) in [
        ("Checked", OverflowPolicy::Checked),
        ("Saturating", OverflowPolicy::Saturating),
        ("Wrapping", OverflowPolicy::Wrapping),
    ] {
        println!("   - {name:<10} -> {:?}", apply_u8_add(200, 100, policy));
    }

    // 3. Phòng thủ lỗi Ariane 5 (f64 -> i16)
    println!("\n3) Kiểm chứng chuyển đổi vận tốc f64 -> i16 (Ariane-5 guard):");
    for v in [125.75_f64, 40_000.0_f64, f64::NAN] {
        println!("   - {v:<10} -> {:?}", ariane_safe_f64_to_i16(v));
    }

    // 4. FinOps bằng MoneyCents & so sánh TryFrom vs `as`
    let subtotal = MoneyCents(19_900);
    let after_discount = subtotal
        .checked_apply_discount_bps(1_500)
        .expect("15% hợp lệ");
    println!(
        "\n4) FinOps MoneyCents: {} cent -> giảm 15% = {} cent | TryFrom(300)={:?} vs as={}",
        subtotal.0,
        after_discount.0,
        narrow_u16_safe(300),
        narrow_u16_truncating(300)
    );

    // 5. Mảng Stack cố định & Bộ (Tuple) + phân loại Float
    let quad: SensorQuad = [-12, 32_000, 1500, 80];
    let (min_v, max_v, total_i32) = summarize_quad(quad);
    println!(
        "\n5) SensorQuad (size={}B): min={min_v}, max={max_v}, sum={total_i32} | NaN={:?}",
        std::mem::size_of::<SensorQuad>(),
        classify_f64(f64::NAN)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_u8_add_checked_happy_and_overflow() {
        assert_eq!(apply_u8_add(100, 155, OverflowPolicy::Checked), Ok(255));
        assert!(apply_u8_add(200, 56, OverflowPolicy::Checked).is_err());
    }

    #[test]
    fn test_02_u8_add_saturating_clamps_at_max() {
        assert_eq!(apply_u8_add(200, 100, OverflowPolicy::Saturating), Ok(255));
        assert_eq!(apply_u8_add(10, 20, OverflowPolicy::Saturating), Ok(30));
    }

    #[test]
    fn test_03_u8_add_wrapping_rotates_modulo_256() {
        // (200 + 100) mod 256 = 44
        assert_eq!(apply_u8_add(200, 100, OverflowPolicy::Wrapping), Ok(44));
        assert_eq!(apply_u8_add(255, 1, OverflowPolicy::Wrapping), Ok(0));
    }

    #[test]
    fn test_04_ariane_safe_accepts_boundaries_and_truncates_fraction() {
        assert_eq!(ariane_safe_f64_to_i16(32_767.0), Ok(i16::MAX));
        assert_eq!(ariane_safe_f64_to_i16(-32_768.0), Ok(i16::MIN));
        assert_eq!(ariane_safe_f64_to_i16(-42.9), Ok(-42));
    }

    #[test]
    fn test_05_ariane_safe_rejects_overflow_above_and_below() {
        assert!(ariane_safe_f64_to_i16(32_768.0).is_err());
        assert!(ariane_safe_f64_to_i16(32_767.1).is_err());
        assert!(ariane_safe_f64_to_i16(-32_768.1).is_err());
    }

    #[test]
    fn test_06_ariane_safe_rejects_nan_and_infinities() {
        assert!(ariane_safe_f64_to_i16(f64::NAN).is_err());
        assert!(ariane_safe_f64_to_i16(f64::INFINITY).is_err());
        assert!(ariane_safe_f64_to_i16(f64::NEG_INFINITY).is_err());
    }

    #[test]
    fn test_07_money_cents_checked_add_and_sub() {
        let a = MoneyCents(1_050);
        let b = MoneyCents(450);
        assert_eq!(a.checked_add(b), Ok(MoneyCents(1_500)));
        assert_eq!(a.checked_sub(b), Ok(MoneyCents(600)));
    }

    #[test]
    fn test_08_money_cents_detects_i64_overflow() {
        let huge = MoneyCents(i64::MAX);
        assert!(huge.checked_add(MoneyCents(1)).is_err());
        let min_m = MoneyCents(i64::MIN);
        assert!(min_m.checked_sub(MoneyCents(1)).is_err());
    }

    #[test]
    fn test_09_money_discount_bps_exact_without_intermediate_overflow() {
        let total = MoneyCents(100_000);
        // Giảm 2500 bps = 25% -> còn 75_000
        assert_eq!(
            total.checked_apply_discount_bps(2_500),
            Ok(MoneyCents(75_000))
        );
        // Số lớn vượt ngưỡng i64 nếu nhân thẳng bằng i64, nhưng an toàn nhờ trung gian i128
        let near_max = MoneyCents(i64::MAX - 10);
        assert_eq!(near_max.checked_apply_discount_bps(0), Ok(near_max));
        assert!(near_max.checked_apply_discount_bps(5_000).is_ok());
    }

    #[test]
    fn test_10_money_discount_rejects_above_hundred_percent() {
        assert!(MoneyCents(1000).checked_apply_discount_bps(10_001).is_err());
    }

    #[test]
    fn test_11_classify_f64_handles_zero_and_neg_zero() {
        assert_eq!(classify_f64(0.0), FloatClass::Zero);
        assert_eq!(classify_f64(-0.0), FloatClass::Zero);
    }

    #[test]
    fn test_12_classify_f64_handles_finite_inf_and_nan() {
        assert_eq!(classify_f64(-15.5), FloatClass::Finite);
        assert_eq!(classify_f64(f64::INFINITY), FloatClass::Infinite);
        assert_eq!(classify_f64(f64::NEG_INFINITY), FloatClass::Infinite);
        assert_eq!(classify_f64(f64::NAN), FloatClass::NaN);
        assert_ne!(f64::NAN, f64::NAN);
    }

    #[test]
    fn test_13_summarize_quad_avoids_i16_sum_overflow() {
        // Tổng 4 * 30_000 = 120_000 sẽ tràn i16, phải trả về i32 chính xác
        let quad = [30_000_i16, 30_000, 30_000, 30_000];
        assert_eq!(summarize_quad(quad), (30_000, 30_000, 120_000));
    }

    #[test]
    fn test_14_summarize_quad_handles_mixed_negative_and_positive() {
        let quad = [-120_i16, 0, 500, -5];
        assert_eq!(summarize_quad(quad), (-120, 500, 375));
    }

    #[test]
    fn test_15_narrow_u16_safe_accepts_bounds() {
        assert_eq!(narrow_u16_safe(0), Ok(0));
        assert_eq!(narrow_u16_safe(255), Ok(255));
    }

    #[test]
    fn test_16_narrow_u16_safe_rejects_256_while_as_truncates() {
        assert!(narrow_u16_safe(256).is_err());
        assert_eq!(narrow_u16_truncating(256), 0);
        // 300 = 256 + 44 -> `as u8` mất bit cao chỉ còn 44
        assert!(narrow_u16_safe(300).is_err());
        assert_eq!(narrow_u16_truncating(300), 44);
    }

    #[test]
    fn test_17_scalar_sizes_on_ram() {
        assert_eq!(std::mem::size_of::<bool>(), 1);
        assert_eq!(std::mem::size_of::<char>(), 4);
        assert_eq!(std::mem::size_of::<()>(), 0);
        assert_eq!(std::mem::size_of::<SensorQuad>(), 8);
    }

    #[test]
    fn test_18_bool_size_vs_option_bool_niche_optimization() {
        // `bool` tốn 1 byte nhưng chỉ dùng 2 trạng thái -> Option<bool> tận dụng niche nên vẫn 1 byte!
        assert_eq!(std::mem::size_of::<Option<bool>>(), 1);
        assert_eq!(std::mem::size_of::<Option<char>>(), 4);
    }

    #[test]
    fn test_19_shadowing_changes_type_across_scopes() {
        let v = "1024";
        let v: usize = v.parse().unwrap();
        let after = {
            let v = v * 2;
            assert_eq!(v, 2048);
            v
        };
        assert_eq!(v, 1024);
        assert_eq!(after, 2048);
    }

    #[test]
    fn test_20_char_unicode_scalar_rejects_invalid_surrogate_codepoints() {
        assert_eq!(char::from_u32(0x1F980), Some('🦀'));
        // Vùng surrogate UTF-16 (0xD800..=0xDFFF) không bao giờ là char hợp lệ trong Rust
        assert_eq!(char::from_u32(0xD800), None);
    }

    #[test]
    fn test_21_tuple_destructuring_and_unit_return() {
        let pair: (&str, u16) = ("HTTPS", 443);
        let (proto, port) = pair;
        assert_eq!(proto, "HTTPS");
        assert_eq!(port, 443);
    }

    #[test]
    fn test_22_array_fixed_repeat_initialization() {
        let zeros = [7_u8; 6];
        assert_eq!(zeros.len(), 6);
        assert!(zeros.iter().all(|&b| b == 7));
    }

    #[test]
    fn test_23_checked_div_by_zero_returns_none() {
        let x: i32 = 100;
        assert_eq!(x.checked_div(0), None);
        assert_eq!(i8::MIN.checked_div(-1), None); // -(-128) = 128 tràn i8!
    }

    #[test]
    fn test_24_widen_from_is_lossless() {
        let small: u8 = 250;
        let wide: u32 = u32::from(small);
        assert_eq!(wide, 250);
    }
}
