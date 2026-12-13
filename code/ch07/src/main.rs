#![forbid(unsafe_code)]

//! Chương 07: Vay mượn & Tham chiếu — Chia sẻ an toàn tuyệt đối.
//! Mô hình: kiểm toán tham chiếu đọc/sửa (`&T` / `&mut T`), toán tử giải tham chiếu (`*`),
//! giải phẫu con trỏ béo `&str`/`&[T]`, cắt lát an toàn ranh giới UTF-8 không cấp phát Heap,
//! tách mượn rời rạc qua `split_at_mut`, và Vòng đời không từ vựng (NLL).

use std::mem::{size_of, size_of_val};

/// Đo độ dài byte của chuỗi qua tham chiếu lát cắt `&str` (không nhận quyền sở hữu).
/// Chấp nhận cả `&String` (qua *Deref coercion*) lẫn chuỗi tĩnh `&'static str`.
pub fn string_length(text: &str) -> usize {
    text.len()
}

/// Mượn khả biến `&mut String` để nối thêm lời chúc trực tiếp vào vùng Heap của chủ sở hữu.
pub fn add_greeting(text: &mut String) {
    text.push_str(" - Chúc bạn một ngày tràn đầy năng lượng!");
}

/// Minh họa giải tham chiếu tường minh (`*`) khi nhân đôi số nguyên tại chỗ (tránh tràn bằng bão hòa).
pub fn double(n: &mut i32) {
    *n = (*n).saturating_mul(2);
}

/// Áp dụng biến đổi tuyến tính tại chỗ `value = value * factor + bias` qua `*value`.
pub fn scale_and_bias(value: &mut i32, factor: i32, bias: i32) -> i32 {
    *value = (*value).saturating_mul(factor).saturating_add(bias);
    *value
}

/// Hoán đổi hai giá trị thuộc hai vị trí ô nhớ tách biệt qua hai tham chiếu khả biến rời rạc.
pub fn swap_values(left: &mut i32, right: &mut i32) {
    std::mem::swap(left, right);
}

/// Báo cáo giải phẫu kích thước Stack của các dạng tham chiếu và thẻ điều khiển `String`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorrowMemoryLayout {
    pub word_bytes: usize,
    pub shared_ref_bytes: usize,
    pub mut_ref_bytes: usize,
    pub option_ref_bytes: usize,
    pub str_slice_bytes: usize,
    pub mut_slice_bytes: usize,
    pub owned_string_bytes: usize,
    pub heap_len_bytes: usize,
    pub heap_capacity_bytes: usize,
}

/// Đo trực tiếp kích thước trên Stack cho con trỏ mỏng, tối ưu NPO `Option<&T>`,
/// con trỏ béo (`&str`, `&mut [u8]`) và thẻ sở hữu `String` (luôn di động giữa 64-bit và wasm32).
pub fn inspect_borrow_layout(owned: &String) -> BorrowMemoryLayout {
    BorrowMemoryLayout {
        word_bytes: size_of::<usize>(),
        shared_ref_bytes: size_of::<&i32>(),
        mut_ref_bytes: size_of::<&mut i32>(),
        option_ref_bytes: size_of::<Option<&i32>>(),
        str_slice_bytes: size_of::<&str>(),
        mut_slice_bytes: size_of::<&mut [u8]>(),
        owned_string_bytes: size_of_val(owned),
        heap_len_bytes: owned.len(),
        heap_capacity_bytes: owned.capacity(),
    }
}

/// Thống kê `(tổng_byte, số_ký_tự_Unicode, số_ký_tự_đa_byte)` trên `&str` không cấp phát Heap.
pub fn utf8_byte_stats(text: &str) -> (usize, usize, usize) {
    let mut char_count = 0usize;
    let mut multibyte_chars = 0usize;
    for ch in text.chars() {
        char_count += 1;
        if ch.len_utf8() > 1 {
            multibyte_chars += 1;
        }
    }
    (text.len(), char_count, multibyte_chars)
}

/// Trích xuất tiền tố tối đa `max_bytes` mà không bao giờ cắt ngang giữa ký tự UTF-8 nhiều byte.
pub fn safe_utf8_prefix(text: &str, max_bytes: usize) -> &str {
    let mut end = max_bytes.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Lấy từ đầu tiên ngăn cách bởi khoảng trắng dưới dạng lát cắt `&str` không sao chép (*zero-copy*).
pub fn first_word(text: &str) -> &str {
    let trimmed = text.trim_start();
    match trimmed.find(char::is_whitespace) {
        Some(idx) => &trimmed[..idx],
        None => trimmed,
    }
}

/// Phân tách bản ghi log `"LEVEL|SERVICE|MESSAGE"` thành 3 lát cắt mượn trực tiếp từ `line`.
/// Không cấp phát Heap và tự động kiểm chứng định dạng thông qua suy luận vòng đời ngầm định.
pub fn split_log_record(line: &str) -> Result<(&str, &str, &str), &'static str> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err("dòng log rỗng");
    }
    let (level, rest) = trimmed
        .split_once('|')
        .ok_or("thiếu dấu '|' phân tách LEVEL")?;
    let (service, msg) = rest
        .split_once('|')
        .ok_or("thiếu dấu '|' phân tách SERVICE")?;
    if msg.contains('|') {
        return Err("dư dấu '|' phân tách trường log");
    }
    let level = level.trim();
    let service = service.trim();
    let msg = msg.trim();
    if level.is_empty() || service.is_empty() || msg.is_empty() {
        return Err("trường log không được rỗng");
    }
    Ok((level, service, msg))
}

/// Chuẩn hóa điểm số tại chỗ trong đoạn `[min_val, max_val]` qua lát cắt khả biến `&mut [i32]`.
/// Trả về số phần tử đã bị kẹp biên.
pub fn normalize_scores_in_place(
    scores: &mut [i32],
    min_val: i32,
    max_val: i32,
) -> Result<usize, &'static str> {
    if min_val > max_val {
        return Err("khoảng biên không hợp lệ (min_val > max_val)");
    }
    let mut modified = 0usize;
    for slot in scores.iter_mut() {
        let clamped = (*slot).clamp(min_val, max_val);
        if clamped != *slot {
            *slot = clamped;
            modified += 1;
        }
    }
    Ok(modified)
}

/// Tách một lát cắt khả biến thành hai nửa rời rạc bằng `split_at_mut` để chuyển lượng `transfer`
/// từ phần tử cuối nửa trái sang phần tử đầu nửa phải, chứng minh hai `&mut` song song an toàn.
pub fn rebalance_halves(buckets: &mut [i32], transfer: i32) -> Result<(i64, i64), &'static str> {
    if buckets.len() < 2 {
        return Err("cần ít nhất 2 ngăn để tách mượn hai nửa");
    }
    if transfer < 0 {
        return Err("lượng điều chuyển không được âm");
    }
    let mid = buckets.len() / 2;
    let (left, right) = buckets.split_at_mut(mid);
    let donor = &mut left[left.len() - 1];
    let receiver = &mut right[0];
    if *donor < transfer {
        return Err("ngăn nguồn không đủ số dư để chuyển");
    }
    *donor -= transfer;
    *receiver = receiver
        .checked_add(transfer)
        .ok_or("tràn số nguyên khi cộng vào ngăn nhận")?;
    let left_sum: i64 = left.iter().map(|&v| i64::from(v)).sum();
    let right_sum: i64 = right.iter().map(|&v| i64::from(v)).sum();
    Ok((left_sum, right_sum))
}

/// Minh họa Non-Lexical Lifetimes (NLL): mượn đọc đồng thời qua hai `&str` để kiểm tra,
/// ngay sau lần dùng cuối cùng của chúng thì mượn sửa `&mut String` để che dấu bí mật tại chỗ.
pub fn nll_inspect_and_redact(log_buf: &mut String, secret_tag: &str) -> (usize, bool, usize) {
    const MASK: &str = "[REDACTED]";
    let reader_a: &str = log_buf.as_str();
    let reader_b: &str = log_buf.as_str();
    let before_len = reader_a.len();
    let has_secret = !secret_tag.is_empty() && reader_b.contains(secret_tag);

    if has_secret {
        let buf_mut: &mut String = log_buf;
        let mut cursor = 0usize;
        while let Some(rel_idx) = buf_mut[cursor..].find(secret_tag) {
            let start = cursor + rel_idx;
            let end = start + secret_tag.len();
            buf_mut.replace_range(start..end, MASK);
            cursor = start + MASK.len();
        }
    }

    (before_len, has_secret, log_buf.len())
}

/// Tính tổng trượt theo cửa sổ kích thước `window` trên lát cắt đọc `&[i64]` không sao chép đầu vào.
pub fn sliding_window_sums(samples: &[i64], window: usize) -> Result<Vec<i64>, &'static str> {
    if window == 0 {
        return Err("kích thước cửa sổ phải lớn hơn 0");
    }
    if window > samples.len() {
        return Err("cửa sổ lớn hơn độ dài lát cắt dữ liệu");
    }
    let mut out = Vec::with_capacity(samples.len() - window + 1);
    for win in samples.windows(window) {
        let sum = win
            .iter()
            .try_fold(0_i64, |acc, &x| acc.checked_add(x))
            .ok_or("tràn số i64 khi tính tổng cửa sổ")?;
        out.push(sum);
    }
    Ok(out)
}

fn main() {
    println!("============================================================");
    println!("   CHƯƠNG 07: VAY MƯỢN, THAM CHIẾU, NLL & CẮT LÁT ZERO-COPY ");
    println!("============================================================");

    // 1. Tham chiếu đọc (&T) và Deref coercion từ &String -> &str
    let bike_info = String::from("Xe máy Honda SH 150i");
    let length = string_length(&bike_info);
    let r1 = &bike_info;
    let r2 = &bike_info;
    println!("\n1) Mượn đọc nhiều nơi cùng lúc:");
    println!("   - Chuỗi gốc : '{bike_info}' ({length} byte)");
    println!("   - Độc giả 1 : {r1}");
    println!("   - Độc giả 2 : {r2}");

    // 2. Tham chiếu sửa (&mut T) & toán tử giải tham chiếu (*)
    let mut letter = String::from("Xin chào bạn thân mến");
    add_greeting(&mut letter);
    let mut coins = 500;
    double(&mut coins);
    let scaled = scale_and_bias(&mut coins, 3, 25);
    let (mut a, mut b) = (10, 99);
    swap_values(&mut a, &mut b);
    println!("\n2) Mượn sửa tại chỗ & giải tham chiếu (*):");
    println!("   - Thư sau cập nhật: '{letter}'");
    println!("   - Xu sau double & scale_and_bias: {scaled}");
    println!("   - Sau swap_values(10, 99): a={a}, b={b}");

    // 3. Giải phẫu kích thước Stack của con trỏ mỏng, NPO và con trỏ béo
    let layout = inspect_borrow_layout(&bike_info);
    println!(
        "\n3) Kích thước con trỏ trên Stack (word = {}B):",
        layout.word_bytes
    );
    println!(
        "   - &i32={}B | &mut i32={}B | Option<&i32>={}B (NPO)",
        layout.shared_ref_bytes, layout.mut_ref_bytes, layout.option_ref_bytes
    );
    println!(
        "   - &str={}B | &mut [u8]={}B | String={}B (Heap len={}, cap={})",
        layout.str_slice_bytes,
        layout.mut_slice_bytes,
        layout.owned_string_bytes,
        layout.heap_len_bytes,
        layout.heap_capacity_bytes
    );

    // 4. Lát cắt chuỗi UTF-8 an toàn & tách bản ghi log Zero-Copy
    let sentence = String::from("Rust an toàn tuyệt đối");
    let (bytes, chars, multi) = utf8_byte_stats(&sentence);
    let prefix = safe_utf8_prefix(&sentence, 11);
    let first = first_word(&sentence);
    let (lvl, svc, msg) = split_log_record("WARN | auth-gw | Phiên hết hạn").expect("log hợp lệ");
    println!("\n4) Lát cắt UTF-8 & phân tích log Zero-Copy:");
    println!("   - '{sentence}': {bytes} byte, {chars} ký tự ({multi} ký tự đa byte)");
    println!("   - safe_utf8_prefix(11B) = '{prefix}' | first_word = '{first}'");
    println!("   - Log fields -> level={lvl}, service={svc}, msg='{msg}'");

    // 5. Cập nhật lát cắt tại chỗ, tách mượn split_at_mut, NLL & cửa sổ đọc
    let mut scores = [-5, 42, 120, 88];
    let clamped = normalize_scores_in_place(&mut scores, 0, 100).expect("biên hợp lệ");
    let mut buckets = [20, 50, 10, 30];
    let (left_sum, right_sum) = rebalance_halves(&mut buckets, 15).expect("đủ số dư");
    let mut audit_log = String::from("user=an token=TOK_9981 action=login");
    let (before_b, redacted, after_b) = nll_inspect_and_redact(&mut audit_log, "TOK_9981");
    let samples = [10_i64, 20, 30, 40, 50];
    let sums = sliding_window_sums(&samples, 3).expect("cửa sổ hợp lệ");
    println!("\n5) Mượn lát cắt khả biến, split_at_mut, NLL & cửa sổ đọc:");
    println!("   - Điểm sau kẹp biên ({clamped} phần tử đổi): {scores:?}");
    println!("   - Sau rebalance_halves(15): {buckets:?} (left={left_sum}, right={right_sum})");
    println!("   - NLL redact ({redacted}): '{audit_log}' ({before_b}B -> {after_b}B)");
    println!("   - Tổng trượt cửa sổ 3: {sums:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_string_length_accepts_borrowed_string_and_literal() {
        let owned = String::from("Rust 2024");
        assert_eq!(string_length(&owned), 9);
        assert_eq!(string_length("an toàn"), 8);
        assert_eq!(owned, "Rust 2024");
    }

    #[test]
    fn test_02_add_greeting_mutates_in_place_without_moving_ownership() {
        let mut msg = String::from("Xin chào");
        add_greeting(&mut msg);
        assert_eq!(msg, "Xin chào - Chúc bạn một ngày tràn đầy năng lượng!");
    }

    #[test]
    fn test_03_double_and_scale_and_bias_deref_correctly() {
        let mut x = 15;
        double(&mut x);
        assert_eq!(x, 30);
        let out = scale_and_bias(&mut x, -2, 5);
        assert_eq!(x, -55);
        assert_eq!(out, -55);

        let mut max_val = i32::MAX;
        double(&mut max_val);
        assert_eq!(max_val, i32::MAX);
    }

    #[test]
    fn test_04_reborrow_allows_caller_to_keep_using_mut_ref() {
        let mut score = 10;
        let r: &mut i32 = &mut score;
        double(r);
        *r += 5;
        assert_eq!(score, 25);
    }

    #[test]
    fn test_05_swap_values_exchanges_disjoint_mutable_locations() {
        let mut left = -42;
        let mut right = 1337;
        swap_values(&mut left, &mut right);
        assert_eq!((left, right), (1337, -42));
    }

    #[test]
    fn test_06_borrow_memory_layout_matches_pointer_width_and_npo() {
        let owned = String::from("Borrow Checker");
        let layout = inspect_borrow_layout(&owned);
        let w = layout.word_bytes;
        assert_eq!(layout.shared_ref_bytes, w);
        assert_eq!(layout.mut_ref_bytes, w);
        assert_eq!(layout.option_ref_bytes, w);
        assert_eq!(layout.str_slice_bytes, 2 * w);
        assert_eq!(layout.mut_slice_bytes, 2 * w);
        assert_eq!(layout.owned_string_bytes, 3 * w);
        assert_eq!(layout.heap_len_bytes, 14);
        assert!(layout.heap_capacity_bytes >= layout.heap_len_bytes);
    }

    #[test]
    fn test_07_utf8_byte_stats_distinguishes_bytes_from_chars() {
        assert_eq!(utf8_byte_stats("ASCII"), (5, 5, 0));
        assert_eq!(utf8_byte_stats("an toàn"), (8, 7, 1));
        assert_eq!(utf8_byte_stats("🦀"), (4, 1, 1));
        assert_eq!(utf8_byte_stats(""), (0, 0, 0));
    }

    #[test]
    fn test_08_safe_utf8_prefix_never_panics_mid_multibyte_char() {
        let s = "Rust an toàn";
        assert_eq!(safe_utf8_prefix(s, 0), "");
        assert_eq!(safe_utf8_prefix(s, 4), "Rust");
        // Byte 11 nằm giữa ký tự 'à' (bytes 10..12), phải lùi sạch về byte 10
        assert_eq!(safe_utf8_prefix(s, 11), "Rust an to");
        assert_eq!(safe_utf8_prefix(s, 12), "Rust an toà");
        assert_eq!(safe_utf8_prefix(s, 999), s);

        let emoji = "🦀Rust";
        assert_eq!(safe_utf8_prefix(emoji, 3), "");
        assert_eq!(safe_utf8_prefix(emoji, 4), "🦀");
    }

    #[test]
    fn test_09_first_word_extracts_zero_copy_slice_from_origin() {
        let line = String::from("   Xin_chào Rust 2024");
        let w = first_word(&line);
        assert_eq!(w, "Xin_chào");
        let base = line.as_ptr() as usize;
        let ptr = w.as_ptr() as usize;
        assert!(ptr >= base && ptr + w.len() <= base + line.len());
    }

    #[test]
    fn test_10_first_word_handles_single_word_and_whitespace_only() {
        assert_eq!(first_word("single"), "single");
        assert_eq!(first_word("   \t\n  "), "");
        assert_eq!(first_word(""), "");
    }

    #[test]
    fn test_11_split_log_record_borrows_three_fields_zero_copy() {
        let line = "  ERROR | db-pool | Mất kết nối tại nút 3  ";
        let (lvl, svc, msg) = split_log_record(line).unwrap();
        assert_eq!(lvl, "ERROR");
        assert_eq!(svc, "db-pool");
        assert_eq!(msg, "Mất kết nối tại nút 3");

        let base = line.as_ptr() as usize;
        let end = base + line.len();
        for part in [lvl, svc, msg] {
            let p = part.as_ptr() as usize;
            assert!(p >= base && p + part.len() <= end);
        }
    }

    #[test]
    fn test_12_split_log_record_rejects_malformed_lines() {
        assert!(split_log_record("").is_err());
        assert!(split_log_record("   ").is_err());
        assert!(split_log_record("INFO|only_two").is_err());
        assert!(split_log_record("INFO|svc|msg|extra").is_err());
        assert!(split_log_record("INFO| |msg").is_err());
        assert!(split_log_record("|svc|msg").is_err());
    }

    #[test]
    fn test_13_normalize_scores_in_place_clamps_and_counts_edits() {
        let mut scores = [-10, 0, 50, 100, 145];
        let edited = normalize_scores_in_place(&mut scores, 0, 100).unwrap();
        assert_eq!(edited, 2);
        assert_eq!(scores, [0, 0, 50, 100, 100]);
    }

    #[test]
    fn test_14_normalize_scores_in_place_handles_empty_and_invalid_bounds() {
        let mut empty: [i32; 0] = [];
        assert_eq!(normalize_scores_in_place(&mut empty, 0, 10).unwrap(), 0);
        let mut nums = [5];
        assert!(normalize_scores_in_place(&mut nums, 10, 5).is_err());
    }

    #[test]
    fn test_15_rebalance_halves_conserves_total_sum_across_even_and_odd_slices() {
        let mut even = [10, 40, 5, 15];
        let total_before: i64 = even.iter().map(|&v| i64::from(v)).sum();
        let (l, r) = rebalance_halves(&mut even, 25).unwrap();
        assert_eq!(even, [10, 15, 30, 15]);
        assert_eq!((l, r), (25, 45));
        assert_eq!(l + r, total_before);

        let mut odd = [100, 20, 30];
        let (lo, ro) = rebalance_halves(&mut odd, 30).unwrap();
        assert_eq!(odd, [70, 50, 30]);
        assert_eq!((lo, ro), (70, 80));
    }

    #[test]
    fn test_16_rebalance_halves_validates_bounds_balance_and_overflow() {
        let mut one = [10];
        assert!(rebalance_halves(&mut one, 1).is_err());

        let mut pair = [10, 20];
        assert!(rebalance_halves(&mut pair, -5).is_err());
        assert!(rebalance_halves(&mut pair, 11).is_err());
        assert_eq!(pair, [10, 20]);

        let mut near_max = [50, i32::MAX];
        assert!(rebalance_halves(&mut near_max, 1).is_err());
    }

    #[test]
    fn test_17_nll_inspect_and_redact_masks_multiple_occurrences() {
        let mut log = String::from("a=KEY b=KEY c=ok");
        let (before, found, after) = nll_inspect_and_redact(&mut log, "KEY");
        assert!(found);
        assert_eq!(before, 16);
        assert_eq!(log, "a=[REDACTED] b=[REDACTED] c=ok");
        assert_eq!(after, log.len());
    }

    #[test]
    fn test_18_nll_inspect_and_redact_handles_absent_empty_and_mask_tag() {
        let mut clean = String::from("status=ok");
        assert_eq!(nll_inspect_and_redact(&mut clean, "SECRET"), (9, false, 9));
        assert_eq!(clean, "status=ok");

        assert_eq!(nll_inspect_and_redact(&mut clean, ""), (9, false, 9));

        let mut already_masked = String::from("val=[REDACTED]");
        let (_, found, _) = nll_inspect_and_redact(&mut already_masked, "[REDACTED]");
        assert!(found);
        assert_eq!(already_masked, "val=[REDACTED]");
    }

    #[test]
    fn test_19_sliding_window_sums_computes_windows_via_shared_slice() {
        let vec_data = vec![2_i64, 4, 6, 8, 10];
        // Deref coercion từ &Vec<i64> -> &[i64]
        assert_eq!(sliding_window_sums(&vec_data, 3).unwrap(), vec![12, 18, 24]);
        assert_eq!(sliding_window_sums(&vec_data, 1).unwrap(), vec_data);
        assert_eq!(sliding_window_sums(&vec_data, 5).unwrap(), vec![30]);
    }

    #[test]
    fn test_20_sliding_window_sums_rejects_invalid_window_and_overflow() {
        let data = [1_i64, 2, 3];
        assert!(sliding_window_sums(&data, 0).is_err());
        assert!(sliding_window_sums(&data, 4).is_err());

        let overflow_data = [i64::MAX, 1];
        assert!(sliding_window_sums(&overflow_data, 2).is_err());
    }

    #[test]
    fn test_21_multiple_immutable_borrows_coexist_on_same_slice() {
        let buf = String::from("Chia sẻ đọc an toàn");
        let a: &str = &buf;
        let b: &str = &buf;
        let c: &[u8] = buf.as_bytes();
        assert_eq!(a.len(), b.len());
        assert_eq!(b.len(), c.len());
        assert_eq!(a, b);
    }

    #[test]
    fn test_22_auto_deref_and_deref_coercion_with_mutable_and_shared_refs() {
        let mut owned = String::from("Rust");
        let r_mut: &mut String = &mut owned;
        r_mut.push_str(" 2024"); // Auto-deref qua dấu chấm
        assert_eq!(string_length(r_mut), 9); // Deref coercion &mut String -> &str
    }

    #[test]
    fn test_23_nll_branch_scoped_borrow_allows_mutation_in_disjoint_branch() {
        let mut cache = vec![10, 20, 30];
        let maybe_first = cache.first();
        if let Some(&v) = maybe_first {
            assert_eq!(v, 10);
        } else {
            cache.push(99);
        }
        // Kết thúc nhánh trên, maybe_first hết hạn -> sửa cache tự do
        cache.push(40);
        assert_eq!(cache, [10, 20, 30, 40]);
    }

    #[test]
    fn test_24_slice_subranges_read_without_heap_allocation() {
        let full = [10_i32, 20, 30, 40, 50];
        let left_view = &full[..2];
        let mid_view = &full[1..4];
        assert_eq!(left_view, &[10, 20]);
        assert_eq!(mid_view, &[20, 30, 40]);
    }
}
