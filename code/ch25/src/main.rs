#![forbid(unsafe_code)]

//! Chương 25: Độ phức tạp tính toán & Trực quan hóa Big-O (Computational Complexity & Big-O Visualized).
//!
//! Crate thuần `std` cung cấp:
//! - Các thuật toán nền tảng minh họa 6 cấp Big-O: `O(1)`, `O(log N)`, `O(N)`, `O(N log N)`, `O(N^2)`, `O(2^N)`.
//! - Bộ đếm thao tác tất định (`OpProfile`) tách biệt thời gian CPU với số lần đọc/ghi và bộ nhớ phụ trợ.
//! - Bộ mô phỏng chi phí khấu hao (`Vec` nhân đôi vs tăng tuyến tính) và tính cục bộ Cache Line 64 byte.
//! - Bộ phân loại tăng trưởng thực nghiệm và trình vẽ biểu đồ đường cong Big-O dạng ASCII.

use std::collections::{HashSet, VecDeque};
use std::fmt::Write as _;
use std::hint::black_box;
use std::time::Instant;

/// Sáu lớp độ phức tạp tiệm cận cốt lõi từ hằng số tới hàm mũ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplexityClass {
    Constant,
    Logarithmic,
    Linear,
    Linearithmic,
    Quadratic,
    Exponential,
}

impl ComplexityClass {
    /// Ký hiệu Big-O chuẩn dùng trong báo cáo và biểu đồ.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Constant => "O(1)",
            Self::Logarithmic => "O(log N)",
            Self::Linear => "O(N)",
            Self::Linearithmic => "O(N log N)",
            Self::Quadratic => "O(N^2)",
            Self::Exponential => "O(2^N)",
        }
    }

    /// Mô tả trực quan bằng tiếng Việt về tốc độ phình to khối lượng công việc.
    pub const fn description_vi(self) -> &'static str {
        match self {
            Self::Constant => "Thời gian hằng số: giữ nguyên chi phí bất chấp N phình to",
            Self::Logarithmic => "Thời gian logarit: chặt đôi không gian tìm kiếm ở mỗi bước",
            Self::Linear => "Thời gian tuyến tính: N tăng gấp đôi thì số bước tăng gấp đôi",
            Self::Linearithmic => "Thời gian tuyến tính-logarit: chuẩn mực của sắp xếp chia để trị",
            Self::Quadratic => "Thời gian bậc hai: N tăng gấp đôi thì công việc gấp bốn",
            Self::Exponential => {
                "Thời gian hàm mũ: tăng thêm 1 phần tử có thể làm công việc gấp đôi"
            }
        }
    }

    /// Hành vi dự kiến khi kích thước đầu vào tăng gấp đôi (`N -> 2N`).
    pub const fn doubling_behavior(self) -> &'static str {
        match self {
            Self::Constant => "1.0x (không đổi)",
            Self::Logarithmic => "+1 bước (tăng cộng tính)",
            Self::Linear => "2.0x (tăng tuyến tính)",
            Self::Linearithmic => "~2.1x-2.3x (hơi lớn hơn 2x)",
            Self::Quadratic => "4.0x (tăng bình phương)",
            Self::Exponential => "Bình phương số bước (bùng nổ)",
        }
    }

    /// Ước lượng số bước lý thuyết theo `n`, trả về `None` nếu vượt ngưỡng `u128`.
    pub fn expected_ops(self, n: usize) -> Option<u128> {
        let n_u128 = u128::try_from(n).ok()?;
        match self {
            Self::Constant => Some(1),
            Self::Logarithmic => {
                if n <= 1 {
                    Some(1)
                } else {
                    Some(u128::from(n.ilog2()) + 1)
                }
            }
            Self::Linear => Some(n_u128),
            Self::Linearithmic => {
                if n <= 1 {
                    Some(n_u128)
                } else {
                    let log_n = u128::from(n.ilog2()) + 1;
                    n_u128.checked_mul(log_n)
                }
            }
            Self::Quadratic => n_u128.checked_mul(n_u128),
            Self::Exponential => {
                let exp = u32::try_from(n).ok()?;
                if exp >= 128 {
                    None
                } else {
                    Some(1_u128 << exp)
                }
            }
        }
    }
}

/// Hồ sơ đếm thao tác tất định cho một lần chạy thuật toán.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpProfile {
    pub comparisons: usize,
    pub memory_ops: usize,
    pub calls: usize,
    pub peak_aux_elements: usize,
    pub peak_stack_depth: usize,
}

impl OpProfile {
    /// Tổng số thao tác tính toán (so sánh + đọc/ghi bộ nhớ + lời gọi hàm).
    pub fn total_ops(&self) -> usize {
        self.comparisons
            .saturating_add(self.memory_ops)
            .saturating_add(self.calls)
    }
}

/// Kết quả thuật toán kèm hồ sơ chi phí thời gian và không gian.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepReport<T> {
    pub result: T,
    pub profile: OpProfile,
}

/// Một điểm đo trên chuỗi kích thước đầu vào tăng dần.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScalePoint {
    pub n: usize,
    pub ops: usize,
    pub peak_aux_elements: usize,
    pub elapsed_ns: u128,
}

/// Báo cáo mô phỏng chi phí khấu hao khi đẩy liên tiếp phần tử vào vùng đệm động.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VecDoublingReport {
    pub pushes: usize,
    pub reallocations: usize,
    pub total_copies: usize,
    pub final_capacity: usize,
    pub amortized_copies_per_push: f64,
}

/// Thống kê truy xuất Cache Line mô phỏng hiệu ứng cục bộ không gian.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheAccessStats {
    pub touches: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub cache_line_elems: usize,
}

impl CacheAccessStats {
    /// Tỷ lệ trúng bộ nhớ đệm (%) trên tổng số lượt đọc phần tử.
    pub fn hit_rate_percent(&self) -> f64 {
        if self.touches == 0 {
            0.0
        } else {
            (self.cache_hits as f64 / self.touches as f64) * 100.0
        }
    }
}

/// Truy cập phần tử qua chỉ số mảng — độ phức tạp `O(1)` thời gian và `O(1)` không gian.
///
/// Bất kể lát cắt có 10 phần tử hay 10 triệu phần tử, CPU chỉ cần 1 phép kiểm tra biên
/// và 1 phép tính cộng địa chỉ để lấy giá trị an toàn.
pub fn index_access_o1(list: &[i32], index: usize) -> Option<i32> {
    list.get(index).copied()
}

/// Tìm kiếm tuyến tính — độ phức tạp `O(N)` thời gian và `O(1)` không gian phụ.
///
/// Trường hợp xấu nhất (giá trị ở cuối hoặc không tồn tại) phải quét toàn bộ `N` phần tử.
pub fn linear_search_on(list: &[i32], target: i32) -> Option<usize> {
    for (index, &value) in list.iter().enumerate() {
        if value == target {
            return Some(index);
        }
    }
    None
}

/// Tìm kiếm nhị phân an toàn tràn số — độ phức tạp `O(log N)` thời gian và `O(1)` không gian.
///
/// Điều kiện tiên quyết: `list` phải được sắp xếp tăng dần.
pub fn binary_search_ologn(list: &[i32], target: i32) -> Option<usize> {
    if list.is_empty() {
        return None;
    }

    let mut left: usize = 0;
    let mut right: usize = list.len() - 1;

    while left <= right {
        let mid = left + (right - left) / 2;
        let value_mid = list[mid];

        if value_mid == target {
            return Some(mid);
        } else if value_mid < target {
            left = mid + 1;
        } else {
            if mid == 0 {
                break;
            }
            right = mid - 1;
        }
    }

    None
}

/// Tính tổng tích lũy tại chỗ — `O(N)` thời gian, `O(1)` không gian trên Stack.
pub fn sum_in_place_o1(list: &[i32]) -> i64 {
    let mut sum: i64 = 0;
    for &x in list {
        sum += i64::from(x);
    }
    sum
}

/// Tạo mảng nhân đôi giá trị — `O(N)` thời gian, `O(N)` không gian trên Heap.
pub fn grow_doubling(list: &[i32]) -> Vec<i32> {
    let mut result = Vec::with_capacity(list.len());
    for &x in list {
        result.push(x * 2);
    }
    result
}

/// Tìm kiếm tuyến tính có đếm chính xác số phép so sánh và truy xuất.
pub fn linear_search_profiled(list: &[i32], target: i32) -> StepReport<Option<usize>> {
    let mut profile = OpProfile {
        calls: 1,
        peak_aux_elements: 0,
        peak_stack_depth: 1,
        ..OpProfile::default()
    };

    for (index, &value) in list.iter().enumerate() {
        profile.memory_ops += 1;
        profile.comparisons += 1;
        if value == target {
            return StepReport {
                result: Some(index),
                profile,
            };
        }
    }

    StepReport {
        result: None,
        profile,
    }
}

/// Tìm kiếm nhị phân có đếm số bước chia đôi không gian tìm kiếm.
pub fn binary_search_profiled(list: &[i32], target: i32) -> StepReport<Option<usize>> {
    let mut profile = OpProfile {
        calls: 1,
        peak_aux_elements: 0,
        peak_stack_depth: 1,
        ..OpProfile::default()
    };

    if list.is_empty() {
        return StepReport {
            result: None,
            profile,
        };
    }

    let mut left: usize = 0;
    let mut right: usize = list.len() - 1;

    while left <= right {
        let mid = left + (right - left) / 2;
        profile.memory_ops += 1;
        let value_mid = list[mid];
        profile.comparisons += 1;

        if value_mid == target {
            return StepReport {
                result: Some(mid),
                profile,
            };
        } else if value_mid < target {
            left = mid + 1;
        } else {
            if mid == 0 {
                break;
            }
            right = mid - 1;
        }
    }

    StepReport {
        result: None,
        profile,
    }
}

/// Sắp xếp trộn (Merge Sort) với một vùng đệm phụ duy nhất — `O(N log N)` thời gian, `O(N)` Heap.
pub fn merge_sort_profiled(list: &[i32]) -> StepReport<Vec<i32>> {
    let mut data = list.to_vec();
    let mut profile = OpProfile {
        calls: 0,
        memory_ops: list.len(),
        peak_aux_elements: if list.len() <= 1 { 0 } else { list.len() },
        peak_stack_depth: 1,
        comparisons: 0,
    };

    if data.len() <= 1 {
        profile.calls = 1;
        return StepReport {
            result: data,
            profile,
        };
    }

    let mut scratch = vec![0; data.len()];
    merge_sort_rec(&mut data, &mut scratch, 1, &mut profile);

    StepReport {
        result: data,
        profile,
    }
}

fn merge_sort_rec(data: &mut [i32], scratch: &mut [i32], depth: usize, profile: &mut OpProfile) {
    profile.calls += 1;
    profile.peak_stack_depth = profile.peak_stack_depth.max(depth);

    let len = data.len();
    if len <= 1 {
        return;
    }

    let mid = len / 2;
    merge_sort_rec(&mut data[..mid], &mut scratch[..mid], depth + 1, profile);
    merge_sort_rec(&mut data[mid..], &mut scratch[mid..], depth + 1, profile);

    let (left, right) = data.split_at(mid);
    let mut i = 0;
    let mut j = 0;
    let mut k = 0;

    while i < left.len() && j < right.len() {
        profile.comparisons += 1;
        profile.memory_ops += 1;
        if left[i] <= right[j] {
            scratch[k] = left[i];
            i += 1;
        } else {
            scratch[k] = right[j];
            j += 1;
        }
        k += 1;
    }

    while i < left.len() {
        profile.memory_ops += 1;
        scratch[k] = left[i];
        i += 1;
        k += 1;
    }

    while j < right.len() {
        profile.memory_ops += 1;
        scratch[k] = right[j];
        j += 1;
        k += 1;
    }

    data.copy_from_slice(&scratch[..len]);
    profile.memory_ops += len;
}

/// Phát hiện phần tử trùng lặp bằng vòng lặp lồng nhau — `O(N^2)` thời gian, `O(1)` không gian.
///
/// Trả về giá trị trùng đầu tiên tính theo chỉ số ngoài nhỏ nhất (`i`).
pub fn find_first_duplicate_on2(list: &[i32]) -> StepReport<Option<i32>> {
    let mut profile = OpProfile {
        calls: 1,
        peak_aux_elements: 0,
        peak_stack_depth: 1,
        ..OpProfile::default()
    };

    for i in 0..list.len() {
        for j in (i + 1)..list.len() {
            profile.memory_ops += 2;
            profile.comparisons += 1;
            if list[i] == list[j] {
                return StepReport {
                    result: Some(list[i]),
                    profile,
                };
            }
        }
    }

    StepReport {
        result: None,
        profile,
    }
}

/// Phát hiện phần tử trùng lặp bằng `HashSet` — `O(N)` thời gian kỳ vọng, `O(N)` không gian Heap.
///
/// Trả về giá trị xuất hiện lần thứ hai sớm nhất trong quá trình duyệt từ trái sang phải.
pub fn find_first_duplicate_on(list: &[i32]) -> StepReport<Option<i32>> {
    let mut seen = HashSet::with_capacity(list.len());
    let mut profile = OpProfile {
        calls: 1,
        peak_aux_elements: 0,
        peak_stack_depth: 1,
        ..OpProfile::default()
    };

    for &val in list {
        profile.memory_ops += 1;
        profile.comparisons += 1;
        if !seen.insert(val) {
            profile.peak_aux_elements = seen.len();
            return StepReport {
                result: Some(val),
                profile,
            };
        }
        profile.peak_aux_elements = seen.len();
    }

    StepReport {
        result: None,
        profile,
    }
}

/// Tính Fibonacci bằng đệ quy ngây thơ — bùng nổ `O(2^N)` thời gian, `O(N)` độ sâu Stack.
///
/// Giới hạn an toàn `n <= 32` để giữ thực thi tất định và không treo máy.
pub fn fib_naive_profiled(n: u32) -> Result<StepReport<u64>, &'static str> {
    if n > 32 {
        return Err("n vượt quá giới hạn an toàn 32 cho đệ quy mũ O(2^N)");
    }
    let mut profile = OpProfile::default();
    let result = fib_naive_rec(n, 1, &mut profile);
    Ok(StepReport { result, profile })
}

fn fib_naive_rec(n: u32, depth: usize, profile: &mut OpProfile) -> u64 {
    profile.calls += 1;
    profile.peak_stack_depth = profile.peak_stack_depth.max(depth);
    profile.comparisons += 1;
    if n <= 1 {
        return u64::from(n);
    }
    fib_naive_rec(n - 1, depth + 1, profile) + fib_naive_rec(n - 2, depth + 1, profile)
}

/// Tính Fibonacci lặp tại chỗ — `O(N)` thời gian và `O(1)` bộ nhớ Stack.
///
/// Giới hạn `n <= 93` để kết quả không tràn `u64`.
pub fn fib_iterative_profiled(n: u32) -> Result<StepReport<u64>, &'static str> {
    if n > 93 {
        return Err("n vượt quá 93 sẽ gây tràn số u64");
    }
    let mut profile = OpProfile {
        calls: 1,
        peak_aux_elements: 0,
        peak_stack_depth: 1,
        ..OpProfile::default()
    };

    if n <= 1 {
        profile.comparisons += 1;
        return Ok(StepReport {
            result: u64::from(n),
            profile,
        });
    }

    let mut prev = 0_u64;
    let mut curr = 1_u64;
    for _ in 2..=n {
        profile.comparisons += 1;
        profile.memory_ops += 2;
        let next = prev + curr;
        prev = curr;
        curr = next;
    }

    Ok(StepReport {
        result: curr,
        profile,
    })
}

/// Mô phỏng chiến lược nhân đôi sức chứa của `Vec::push` (`O(1)` khấu hao).
pub fn simulate_vec_doubling_amortized(pushes: usize) -> VecDoublingReport {
    let mut cap = 0_usize;
    let mut reallocations = 0_usize;
    let mut total_copies = 0_usize;

    for len in 0..pushes {
        if len == cap {
            let next_cap = if cap == 0 { 4 } else { cap * 2 };
            total_copies += len;
            reallocations += 1;
            cap = next_cap;
        }
    }

    let amortized = if pushes == 0 {
        0.0
    } else {
        (total_copies + pushes) as f64 / pushes as f64
    };

    VecDoublingReport {
        pushes,
        reallocations,
        total_copies,
        final_capacity: cap,
        amortized_copies_per_push: amortized,
    }
}

/// Mô phỏng chiến lược tăng sức chứa từng ô (`+1`) — thảm họa `O(N^2)` khi tái cấp phát.
pub fn simulate_vec_linear_realloc(pushes: usize) -> VecDoublingReport {
    let mut cap = 0_usize;
    let mut reallocations = 0_usize;
    let mut total_copies = 0_usize;

    for len in 0..pushes {
        if len == cap {
            total_copies += len;
            reallocations += 1;
            cap += 1;
        }
    }

    let amortized = if pushes == 0 {
        0.0
    } else {
        (total_copies + pushes) as f64 / pushes as f64
    };

    VecDoublingReport {
        pushes,
        reallocations,
        total_copies,
        final_capacity: cap,
        amortized_copies_per_push: amortized,
    }
}

/// Mô phỏng cửa sổ Cache Line 4 khe LRU để minh họa cách biệt phần cứng cùng cấp `O(N)`.
pub fn simulate_cache_line_fetches(
    indices: &[usize],
    cache_line_elems: usize,
) -> Result<CacheAccessStats, &'static str> {
    if cache_line_elems == 0 {
        return Err("kích thước cache line phải lớn hơn 0");
    }

    let mut recent_lines: VecDeque<usize> = VecDeque::with_capacity(4);
    let mut cache_hits = 0_usize;
    let mut cache_misses = 0_usize;

    for &idx in indices {
        let line_tag = idx / cache_line_elems;
        if let Some(pos) = recent_lines.iter().position(|&t| t == line_tag) {
            cache_hits += 1;
            if let Some(tag) = recent_lines.remove(pos) {
                recent_lines.push_back(tag);
            }
        } else {
            cache_misses += 1;
            if recent_lines.len() == 4 {
                recent_lines.pop_front();
            }
            recent_lines.push_back(line_tag);
        }
    }

    Ok(CacheAccessStats {
        touches: indices.len(),
        cache_hits,
        cache_misses,
        cache_line_elems,
    })
}

/// Chạy phép đo trên dải kích thước `sizes`, dùng `black_box` để chặn trình tối ưu xóa mã.
pub fn measure_series<F>(sizes: &[usize], mut runner: F) -> Vec<ScalePoint>
where
    F: FnMut(usize) -> OpProfile,
{
    let mut points = Vec::with_capacity(sizes.len());
    for &n in sizes {
        let start = Instant::now();
        let profile = black_box(runner(black_box(n)));
        let elapsed_ns = start.elapsed().as_nanos();
        points.push(ScalePoint {
            n,
            ops: profile.total_ops(),
            peak_aux_elements: profile.peak_aux_elements,
            elapsed_ns,
        });
    }
    points
}

/// Phân loại cấp Big-O thực nghiệm từ tỷ lệ số bước khi kích thước đầu vào nhân đôi (`N -> 2N`).
pub fn classify_doubling_growth(ops_n: usize, ops_2n: usize) -> ComplexityClass {
    if ops_n == 0 {
        return if ops_2n == 0 {
            ComplexityClass::Constant
        } else {
            ComplexityClass::Linear
        };
    }

    if ops_2n <= ops_n {
        return ComplexityClass::Constant;
    }

    let ratio = ops_2n as f64 / ops_n as f64;
    if ratio < 1.35 {
        ComplexityClass::Logarithmic
    } else if ratio < 2.08 {
        ComplexityClass::Linear
    } else if ratio < 3.10 {
        ComplexityClass::Linearithmic
    } else if ratio < 5.50 {
        ComplexityClass::Quadratic
    } else {
        ComplexityClass::Exponential
    }
}

/// Tìm quy mô `N` nhỏ nhất vượt ngưỡng ngân sách thao tác (`budget_ops`) gây sụt giảm SLA.
pub fn detect_latency_cliff(points: &[ScalePoint], budget_ops: usize) -> Option<usize> {
    points.iter().find(|p| p.ops > budget_ops).map(|p| p.n)
}

/// Định dạng bảng đối chiếu số bước, hệ số tăng trưởng và không gian phụ trợ.
pub fn format_complexity_table(name: &str, points: &[ScalePoint]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "=== Bảng đo tăng trưởng: {name} ===");
    let _ = writeln!(
        out,
        "{:>10} | {:>12} | {:>10} | {:>10} | {:>12}",
        "N", "Ops", "Tỷ lệ", "Aux(elem)", "Time(ns)"
    );
    let _ = writeln!(out, "{}", "-".repeat(66));

    let mut prev_ops: Option<usize> = None;
    for p in points {
        let ratio_str = match prev_ops {
            Some(prev) if prev > 0 => format!("{:.2}x", p.ops as f64 / prev as f64),
            _ => String::from("-"),
        };
        let _ = writeln!(
            out,
            "{:>10} | {:>12} | {:>10} | {:>10} | {:>12}",
            p.n, p.ops, ratio_str, p.peak_aux_elements, p.elapsed_ns
        );
        prev_ops = Some(p.ops);
    }
    out
}

/// Vẽ biểu đồ đường cong Big-O dạng ASCII chuẩn hóa theo `max(N)` và `max(Ops)`.
pub fn render_big_o_ascii_chart(
    series: &[(&str, &[ScalePoint])],
    width: usize,
    height: usize,
) -> String {
    if series.is_empty() || series.iter().all(|(_, pts)| pts.is_empty()) {
        return String::from("[Chưa có dữ liệu điểm đo để vẽ biểu đồ Big-O]");
    }

    let w = width.max(20);
    let h = height.max(6);
    let markers = ['*', '+', '#', '@', 'o', 'x'];

    let max_n = series
        .iter()
        .flat_map(|(_, pts)| pts.iter().map(|p| p.n))
        .max()
        .unwrap_or(1)
        .max(1);
    let max_ops = series
        .iter()
        .flat_map(|(_, pts)| pts.iter().map(|p| p.ops))
        .max()
        .unwrap_or(1)
        .max(1);

    let mut grid = vec![vec![' '; w]; h];
    for (idx, (_, pts)) in series.iter().enumerate() {
        let marker = markers[idx % markers.len()];
        for pt in *pts {
            let col = ((pt.n as u128 * (w - 1) as u128) / max_n as u128) as usize;
            let row_from_bottom = ((pt.ops as u128 * (h - 1) as u128) / max_ops as u128) as usize;
            let row = (h - 1).saturating_sub(row_from_bottom);
            grid[row][col.min(w - 1)] = marker;
        }
    }

    let mut out = String::new();
    let _ = writeln!(
        out,
        "Biểu đồ trực quan hóa số thao tác (Max N = {max_n}, Max Ops = {max_ops})"
    );
    for (r, row) in grid.iter().enumerate() {
        let label = if r == 0 {
            format!("{:>8}", max_ops)
        } else if r == h - 1 {
            format!("{:>8}", 0)
        } else {
            String::from("        ")
        };
        let line: String = row.iter().collect();
        let _ = writeln!(out, "{label} │{line}");
    }
    let _ = writeln!(out, "         └{}", "─".repeat(w));
    let _ = writeln!(out, "          0{:>width$}", max_n, width = w - 1);
    out.push_str("Chú giải: ");
    for (idx, (name, _)) in series.iter().enumerate() {
        let marker = markers[idx % markers.len()];
        if idx > 0 {
            out.push_str(" | ");
        }
        let _ = write!(out, "[{marker}] {name}");
    }
    out.push('\n');
    out
}

fn main() {
    println!("====================================================================");
    println!("CHƯƠNG 25 — ĐỘ PHỨC TẠP TÍNH TOÁN & TRỰC QUAN HÓA BIG-O");
    println!("====================================================================\n");

    // 1. So sánh trực diện O(1), O(log N), O(N) trên 1.000.000 phần tử + kiểm chứng bộ đếm
    let scale: usize = 1_000_000;
    let sorted: Vec<i32> = (0..scale as i32).collect();
    let target: i32 = 999_999;

    let t_o1 = Instant::now();
    let r_o1 = black_box(index_access_o1(black_box(&sorted), scale - 1));
    let ns_o1 = t_o1.elapsed().as_nanos();

    let t_bin = Instant::now();
    let r_bin = black_box(binary_search_ologn(black_box(&sorted), black_box(target)));
    let ns_bin = t_bin.elapsed().as_nanos();

    let t_lin = Instant::now();
    let r_lin = black_box(linear_search_on(black_box(&sorted), black_box(target)));
    let ns_lin = t_lin.elapsed().as_nanos();

    assert_eq!(r_o1, Some(target));
    assert_eq!(r_bin, Some(scale - 1));
    assert_eq!(r_lin, Some(scale - 1));

    let prof_bin = binary_search_profiled(&sorted, target);
    let prof_lin = linear_search_profiled(&sorted, target);
    println!("[1] Đối chiếu Tìm kiếm trên N = {scale} (target ở cuối mảng):");
    println!("    - O(1) index_access : {ns_o1} ns");
    println!(
        "    - O(log N) binary   : {} so sánh ({ns_bin} ns)",
        prof_bin.profile.comparisons
    );
    println!(
        "    - O(N) linear       : {} so sánh ({ns_lin} ns)",
        prof_lin.profile.comparisons
    );

    // 2. Đo chuỗi tăng trưởng và tự động phân loại lớp Big-O
    let sizes = [64, 128, 256, 512, 1024];
    let lin_pts = measure_series(&sizes, |n| {
        let data: Vec<i32> = (0..n as i32).collect();
        linear_search_profiled(&data, -1).profile
    });
    let sort_pts = measure_series(&sizes, |n| {
        let rev: Vec<i32> = (0..n as i32).rev().collect();
        merge_sort_profiled(&rev).profile
    });
    let quad_pts = measure_series(&sizes, |n| {
        let unique: Vec<i32> = (0..n as i32).collect();
        find_first_duplicate_on2(&unique).profile
    });

    let lin_class = classify_doubling_growth(lin_pts[3].ops, lin_pts[4].ops);
    let sort_class = classify_doubling_growth(sort_pts[3].ops, sort_pts[4].ops);
    let quad_class = classify_doubling_growth(quad_pts[3].ops, quad_pts[4].ops);
    println!("\n[2] Phân loại lớp tăng trưởng tự động (N = 512 -> 1024):");
    println!(
        "    - linear_search : {} ({})",
        lin_class.label(),
        lin_class.doubling_behavior()
    );
    println!(
        "    - merge_sort    : {} ({})",
        sort_class.label(),
        sort_class.doubling_behavior()
    );
    println!(
        "    - duplicate_on2 : {} ({})",
        quad_class.label(),
        quad_class.doubling_behavior()
    );
    if let Some(cliff) = detect_latency_cliff(&quad_pts, 200_000) {
        println!("    - Ngưỡng cảnh báo SLA (> 200.000 ops) cho O(N^2) xảy ra tại N = {cliff}");
    }

    println!(
        "\n{}",
        format_complexity_table("Merge Sort O(N log N)", &sort_pts)
    );
    println!(
        "{}",
        render_big_o_ascii_chart(
            &[
                ("O(N) Linear", &lin_pts),
                ("O(N log N) MergeSort", &sort_pts),
                ("O(N^2) Pairwise", &quad_pts),
            ],
            52,
            10
        )
    );

    // 3. Đánh đổi Thời gian vs Không gian & Hàm mũ O(2^N) vs Lặp O(N)
    let sample_dup: Vec<i32> = (0..500).collect();
    let dup_on2 = find_first_duplicate_on2(&sample_dup);
    let dup_on = find_first_duplicate_on(&sample_dup);
    let sum_o1 = sum_in_place_o1(&sample_dup);
    let doubled = grow_doubling(&sample_dup[..10]);
    println!(
        "[3] Đánh đổi Thời gian vs Không gian (N = {}):",
        sample_dup.len()
    );
    println!(
        "    - find_first_duplicate_on2 : {} ops | {} aux elems",
        dup_on2.profile.total_ops(),
        dup_on2.profile.peak_aux_elements
    );
    println!(
        "    - find_first_duplicate_on  : {} ops | {} aux elems",
        dup_on.profile.total_ops(),
        dup_on.profile.peak_aux_elements
    );
    println!(
        "    - sum_in_place_o1 = {sum_o1} | grow_doubling(10) len = {}",
        doubled.len()
    );

    let fib_exp = fib_naive_profiled(20).expect("n=20 nằm trong ngưỡng an toàn");
    let fib_lin = fib_iterative_profiled(20).expect("n=20 hợp lệ");
    println!("\n[4] Bùng nổ hàm mũ O(2^N) vs Lặp O(N) tại Fibonacci(20):");
    println!(
        "    - Đệ quy mũ    : fib(20) = {}, calls = {}, max_stack = {}",
        fib_exp.result, fib_exp.profile.calls, fib_exp.profile.peak_stack_depth
    );
    println!(
        "    - Vòng lặp O(N): fib(20) = {}, calls = {}, max_stack = {}",
        fib_lin.result, fib_lin.profile.calls, fib_lin.profile.peak_stack_depth
    );

    // 4. Chi phí khấu hao Vec::push & Cache Line 64-byte
    let rep_double = simulate_vec_doubling_amortized(1_024);
    let rep_linear = simulate_vec_linear_realloc(1_024);
    println!("\n[5] Chi phí khấu hao khi push 1.024 phần tử:");
    println!(
        "    - Nhân đôi (2x): {} lần cấp phát, {} lượt copy ({:.2} writes/push)",
        rep_double.reallocations, rep_double.total_copies, rep_double.amortized_copies_per_push
    );
    println!(
        "    - Tăng từng +1 : {} lần cấp phát, {} lượt copy ({:.2} writes/push)",
        rep_linear.reallocations, rep_linear.total_copies, rep_linear.amortized_copies_per_push
    );

    let seq_indices: Vec<usize> = (0..256).collect();
    let strided_indices: Vec<usize> = (0..256).map(|i| i * 16).collect();
    let seq_cache = simulate_cache_line_fetches(&seq_indices, 16).unwrap();
    let strided_cache = simulate_cache_line_fetches(&strided_indices, 16).unwrap();
    println!("\n[6] Tính cục bộ phần cứng cùng độ phức tạp O(N) (256 lượt đọc):");
    println!(
        "    - Tuần tự (stride=1) : misses = {}, hit-rate = {:.1}%",
        seq_cache.cache_misses,
        seq_cache.hit_rate_percent()
    );
    println!(
        "    - Nhảy cóc (stride=16): misses = {}, hit-rate = {:.1}%",
        strided_cache.cache_misses,
        strided_cache.hit_rate_percent()
    );

    let theoretical = ComplexityClass::Quadratic.expected_ops(1_000).unwrap_or(0);
    println!(
        "\n[7] Dự báo lý thuyết {}: tại N=1.000 cần ~{theoretical} phép tính ({}).",
        ComplexityClass::Quadratic.label(),
        ComplexityClass::Quadratic.description_vi()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_index_access_o1_valid_and_out_of_bounds() {
        let list = [10, 20, 30, 40];
        assert_eq!(index_access_o1(&list, 0), Some(10));
        assert_eq!(index_access_o1(&list, 3), Some(40));
        assert_eq!(index_access_o1(&list, 4), None);
        assert_eq!(index_access_o1(&[], 0), None);
    }

    #[test]
    fn test_02_linear_search_finds_first_match_and_handles_missing() {
        let list = [4, 8, 15, 16, 15, 42];
        assert_eq!(linear_search_on(&list, 15), Some(2));
        assert_eq!(linear_search_on(&list, 42), Some(5));
        assert_eq!(linear_search_on(&list, 99), None);
        assert_eq!(linear_search_on(&[], 4), None);
    }

    #[test]
    fn test_03_binary_search_matches_linear_across_sorted_cases() {
        let list: Vec<i32> = (-50..500).map(|x| x * 3).collect();
        for &target in &[-150, -149, 0, 297, 1497, 1498] {
            assert_eq!(
                binary_search_ologn(&list, target).is_some(),
                linear_search_on(&list, target).is_some(),
                "bất đồng tại target={target}"
            );
        }
        assert_eq!(binary_search_ologn(&list, -150), Some(0));
        assert_eq!(binary_search_ologn(&list, 297), Some(149));
    }

    #[test]
    fn test_04_binary_search_handles_empty_single_and_mid_zero_underflow() {
        assert_eq!(binary_search_ologn(&[], 5), None);
        assert_eq!(binary_search_ologn(&[5], 5), Some(0));
        // Kiểm tra nhánh mid == 0 khi target < list[0] không gây tràn ngược usize
        assert_eq!(binary_search_ologn(&[5], 3), None);
        assert_eq!(binary_search_ologn(&[10, 20], 1), None);
    }

    #[test]
    fn test_05_sum_in_place_o1_prevents_i32_overflow_via_i64() {
        assert_eq!(sum_in_place_o1(&[]), 0);
        assert_eq!(sum_in_place_o1(&[-10, 25, -5]), 10);
        let maxes = [i32::MAX, i32::MAX];
        assert_eq!(sum_in_place_o1(&maxes), i64::from(i32::MAX) * 2);
    }

    #[test]
    fn test_06_grow_doubling_preserves_order_and_allocates_on_heap() {
        assert_eq!(grow_doubling(&[]), Vec::<i32>::new());
        assert_eq!(grow_doubling(&[1, -2, 3]), vec![2, -4, 6]);
    }

    #[test]
    fn test_07_binary_search_profiled_respects_logarithmic_bound() {
        let list: Vec<i32> = (0..1024).collect();
        let best_or_mid = binary_search_profiled(&list, 511);
        let worst = binary_search_profiled(&list, 2000);
        assert_eq!(best_or_mid.result, Some(511));
        assert_eq!(worst.result, None);
        assert!(worst.profile.comparisons <= 11);
        assert_eq!(worst.profile.peak_aux_elements, 0);
    }

    #[test]
    fn test_08_linear_search_profiled_counts_exact_best_and_worst_steps() {
        let list: Vec<i32> = (0..100).collect();
        let best = linear_search_profiled(&list, 0);
        let worst = linear_search_profiled(&list, -1);
        assert_eq!(best.profile.comparisons, 1);
        assert_eq!(worst.profile.comparisons, 100);
        assert_eq!(worst.profile.peak_aux_elements, 0);
    }

    #[test]
    fn test_09_merge_sort_profiled_sorts_all_edge_cases() {
        assert_eq!(merge_sort_profiled(&[]).result, vec![]);
        assert_eq!(merge_sort_profiled(&[7]).result, vec![7]);
        let input = [9, -3, 5, 0, 5, -10, 42, 1];
        let rep = merge_sort_profiled(&input);
        assert_eq!(rep.result, vec![-10, -3, 0, 1, 5, 5, 9, 42]);
        assert_eq!(rep.profile.peak_aux_elements, input.len());
        assert!(rep.profile.peak_stack_depth <= 5);
    }

    #[test]
    fn test_10_merge_sort_matches_std_sort_and_nlogn_bound() {
        let rev: Vec<i32> = (0..256).rev().collect();
        let rep = merge_sort_profiled(&rev);
        let mut expected = rev;
        expected.sort();
        assert_eq!(rep.result, expected);
        assert!(rep.profile.comparisons <= 256 * 8);
    }

    #[test]
    fn test_11_duplicate_detectors_agree_and_trade_space_for_time() {
        let unique: Vec<i32> = (0..120).collect();
        let r2 = find_first_duplicate_on2(&unique);
        let r1 = find_first_duplicate_on(&unique);
        assert_eq!(r2.result, None);
        assert_eq!(r1.result, None);
        assert_eq!(r2.profile.peak_aux_elements, 0);
        assert_eq!(r1.profile.peak_aux_elements, 120);
        assert!(r1.profile.total_ops() < r2.profile.total_ops());

        let with_dup = [10, 20, 30, 40, 20, 50];
        assert_eq!(find_first_duplicate_on2(&with_dup).result, Some(20));
        assert_eq!(find_first_duplicate_on(&with_dup).result, Some(20));
    }

    #[test]
    fn test_12_fib_naive_profiled_tracks_exponential_calls_and_bounds() {
        assert_eq!(fib_naive_profiled(0).unwrap().result, 0);
        assert_eq!(fib_naive_profiled(1).unwrap().result, 1);
        let f10 = fib_naive_profiled(10).unwrap();
        assert_eq!(f10.result, 55);
        // Số lời gọi đệ quy cây nhị phân Fibonacci luôn bằng 2*F(n+1) - 1
        assert_eq!(f10.profile.calls, 2 * 89 - 1);
        assert_eq!(f10.profile.peak_stack_depth, 10);
        assert!(fib_naive_profiled(33).is_err());
    }

    #[test]
    fn test_13_fib_iterative_matches_naive_in_linear_time_o1_space() {
        for n in 0..=16 {
            let exp = fib_naive_profiled(n).unwrap();
            let lin = fib_iterative_profiled(n).unwrap();
            assert_eq!(exp.result, lin.result, "lệch tại n={n}");
            assert_eq!(lin.profile.peak_stack_depth, 1);
            assert_eq!(lin.profile.peak_aux_elements, 0);
        }
        assert_eq!(
            fib_iterative_profiled(93).unwrap().result,
            12_200_160_415_121_876_738
        );
        assert!(fib_iterative_profiled(94).is_err());
    }

    #[test]
    fn test_14_vec_doubling_amortized_is_o1_while_linear_is_quadratic() {
        let dbl = simulate_vec_doubling_amortized(1_000);
        let lin = simulate_vec_linear_realloc(1_000);
        assert!(dbl.amortized_copies_per_push < 2.5);
        assert!(dbl.reallocations <= 10);
        assert_eq!(lin.reallocations, 1_000);
        assert_eq!(lin.total_copies, 1_000 * 999 / 2);
        assert!(lin.total_copies > dbl.total_copies * 100);
    }

    #[test]
    fn test_15_vec_doubling_handles_zero_pushes() {
        let empty = simulate_vec_doubling_amortized(0);
        assert_eq!(empty.pushes, 0);
        assert_eq!(empty.reallocations, 0);
        assert_eq!(empty.total_copies, 0);
        assert_eq!(empty.amortized_copies_per_push, 0.0);
    }

    #[test]
    fn test_16_cache_line_simulation_proves_spatial_locality_gap() {
        let seq: Vec<usize> = (0..64).collect();
        let strided: Vec<usize> = (0..64).map(|i| i * 16).collect();
        let s_stats = simulate_cache_line_fetches(&seq, 16).unwrap();
        let j_stats = simulate_cache_line_fetches(&strided, 16).unwrap();
        assert_eq!(s_stats.cache_misses, 4);
        assert_eq!(s_stats.cache_hits, 60);
        assert_eq!(j_stats.cache_misses, 64);
        assert_eq!(j_stats.cache_hits, 0);
        assert!(s_stats.hit_rate_percent() > 90.0);
        assert!(simulate_cache_line_fetches(&seq, 0).is_err());
    }

    #[test]
    fn test_17_complexity_class_expected_ops_handles_boundaries() {
        assert_eq!(ComplexityClass::Constant.expected_ops(0), Some(1));
        assert_eq!(ComplexityClass::Logarithmic.expected_ops(1024), Some(11));
        assert_eq!(ComplexityClass::Linear.expected_ops(500), Some(500));
        assert_eq!(ComplexityClass::Quadratic.expected_ops(100), Some(10_000));
        assert_eq!(ComplexityClass::Exponential.expected_ops(10), Some(1_024));
        assert_eq!(ComplexityClass::Exponential.expected_ops(128), None);
    }

    #[test]
    fn test_18_classify_doubling_growth_distinguishes_all_classes() {
        assert_eq!(classify_doubling_growth(10, 10), ComplexityClass::Constant);
        assert_eq!(
            classify_doubling_growth(10, 11),
            ComplexityClass::Logarithmic
        );
        assert_eq!(
            classify_doubling_growth(1000, 2000),
            ComplexityClass::Linear
        );
        assert_eq!(
            classify_doubling_growth(1000, 2220),
            ComplexityClass::Linearithmic
        );
        assert_eq!(
            classify_doubling_growth(1000, 4000),
            ComplexityClass::Quadratic
        );
        assert_eq!(
            classify_doubling_growth(1000, 16_000),
            ComplexityClass::Exponential
        );
        assert_eq!(classify_doubling_growth(0, 0), ComplexityClass::Constant);
    }

    #[test]
    fn test_19_empirical_algorithms_match_expected_complexity_classes() {
        let s1 = 512_i32;
        let s2 = 1024_i32;
        let data1: Vec<i32> = (0..s1).rev().collect();
        let data2: Vec<i32> = (0..s2).rev().collect();

        let bin1 = binary_search_profiled(&[0; 512], 1).profile.total_ops();
        let bin2 = binary_search_profiled(&[0; 1024], 1).profile.total_ops();
        assert_eq!(
            classify_doubling_growth(bin1, bin2),
            ComplexityClass::Logarithmic
        );

        let lin1 = linear_search_profiled(&data1, -1).profile.total_ops();
        let lin2 = linear_search_profiled(&data2, -1).profile.total_ops();
        assert_eq!(
            classify_doubling_growth(lin1, lin2),
            ComplexityClass::Linear
        );

        let m1 = merge_sort_profiled(&data1).profile.total_ops();
        let m2 = merge_sort_profiled(&data2).profile.total_ops();
        assert_eq!(
            classify_doubling_growth(m1, m2),
            ComplexityClass::Linearithmic
        );

        let q1 = find_first_duplicate_on2(&data1).profile.total_ops();
        let q2 = find_first_duplicate_on2(&data2).profile.total_ops();
        assert_eq!(classify_doubling_growth(q1, q2), ComplexityClass::Quadratic);
    }

    #[test]
    fn test_20_measure_series_and_latency_cliff_detection() {
        let sizes = [10, 50, 100, 300];
        let pts = measure_series(&sizes, |n| {
            let v: Vec<i32> = (0..n as i32).collect();
            find_first_duplicate_on2(&v).profile
        });
        assert_eq!(pts.len(), 4);
        assert_eq!(pts[0].n, 10);
        assert_eq!(pts[3].n, 300);
        assert_eq!(detect_latency_cliff(&pts, 5_000), Some(100));
        assert_eq!(detect_latency_cliff(&pts, 10_000_000), None);
    }

    #[test]
    fn test_21_render_ascii_chart_handles_empty_and_multi_series() {
        assert!(render_big_o_ascii_chart(&[], 40, 8).contains("Chưa có dữ liệu"));
        let p1 = [
            ScalePoint {
                n: 10,
                ops: 10,
                peak_aux_elements: 0,
                elapsed_ns: 1,
            },
            ScalePoint {
                n: 100,
                ops: 100,
                peak_aux_elements: 0,
                elapsed_ns: 2,
            },
        ];
        let p2 = [
            ScalePoint {
                n: 10,
                ops: 100,
                peak_aux_elements: 0,
                elapsed_ns: 3,
            },
            ScalePoint {
                n: 100,
                ops: 10_000,
                peak_aux_elements: 0,
                elapsed_ns: 40,
            },
        ];
        let chart = render_big_o_ascii_chart(&[("O(N)", &p1), ("O(N^2)", &p2)], 10, 3);
        assert!(chart.contains("Max N = 100"));
        assert!(chart.contains("Max Ops = 10000"));
        assert!(chart.contains("[*] O(N)"));
        assert!(chart.contains("[+] O(N^2)"));
        assert!(chart.contains('└'));
    }

    #[test]
    fn test_22_format_complexity_table_renders_headers_and_ratios() {
        let pts = [
            ScalePoint {
                n: 10,
                ops: 10,
                peak_aux_elements: 0,
                elapsed_ns: 120,
            },
            ScalePoint {
                n: 20,
                ops: 40,
                peak_aux_elements: 0,
                elapsed_ns: 450,
            },
        ];
        let table = format_complexity_table("TestAlg", &pts);
        assert!(table.contains("TestAlg"));
        assert!(table.contains("4.00x"));
        assert!(table.contains("450"));
    }
}
