#![forbid(unsafe_code)]

//! Chương 60 — Khoa học máy tính: Quy hoạch động, Quay lui, Tham lam, Lý thuyết số,
//! So khớp chuỗi & Cây Fenwick (`ch60`).
//!
//! Kiến trúc thuần `std` (Rust 2024) tổ chức thành bảy mô-đun có hợp đồng lỗi tường minh:
//! - [`error`]: Kiểu lỗi miền [`AlgoError`] cài đặt `Display` và `std::error::Error`.
//! - [`dp`]: Quy hoạch động (Fibonacci ghi nhớ & bảng dưới lên, đổi tiền có truy vết [`CoinPlan`],
//!   LCS đệm cuộn $O(\min(m, n))$ & dựng lại chuỗi, ba lô 0/1 [`KnapsackPlan`]).
//! - [`backtrack`]: Quay lui (hoán vị, N quân hậu mảng & mặt nạ bit thanh ghi `u64`,
//!   bàn cờ đầu tiên, tổng tập con có cắt tỉa nhánh cận).
//! - [`greedy`]: Tham lam & phản chứng (lập lịch hoạt động EFT, phản ví dụ đổi tiền,
//!   ba lô phân số vs ba lô 0/1).
//! - [`number_theory`]: Euclid & Euclid mở rộng (định danh Bézout, nghịch đảo modulo),
//!   sàng Eratosthenes, lũy thừa modulo `u128` chống tràn, kiểm tra nguyên tố Miller-Rabin tất định cho `u64`.
//! - [`string_match`]: So khớp chuỗi tuyến tính KMP (bảng tiền tố LPS) và băm cuộn Rabin-Karp.
//! - [`fenwick`]: Cây Fenwick (Binary Indexed Tree) dựng $O(N)$, cập nhật/truy vấn $O(\log N)$
//!   có kiểm biên chống treo ở chỉ số `0` và tìm kiếm nhị phân trên cây (`lower_bound`).

pub use crate::backtrack::{
    n_queens, n_queens_bitmask, n_queens_first_board, permutations, subset_sum_exact,
};
pub use crate::dp::{
    CoinPlan, KnapsackPlan, coin_change, coin_change_plan, fib_checked, fib_dp, fib_memo,
    fib_naive, knapsack_01, knapsack_01_plan, lcs_reconstruct, longest_common_subsequence,
};
pub use crate::error::AlgoError;
pub use crate::fenwick::FenwickTree;
pub use crate::greedy::{
    fractional_knapsack, greedy_change, select_activities, select_activities_checked,
};
pub use crate::number_theory::{
    extended_gcd, gcd, is_prime_u64, lcm, lcm_checked, mod_inverse, mod_pow, mod_pow_checked,
    sieve_primes,
};
pub use crate::string_match::{kmp_prefix_table, kmp_search, rabin_karp_search};

pub mod error {
    use std::fmt::{self, Display};

    /// Tập lỗi có cấu trúc cho động cơ thuật toán chương 60.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum AlgoError {
        /// Độ dài hai lát cắt song song không khớp (ví dụ `weights` và `values`).
        LengthMismatch {
            weights_len: usize,
            values_len: usize,
        },
        /// Tham số vượt ngưỡng cấp phát bộ nhớ hoặc giới hạn tìm kiếm an toàn.
        BudgetExceeded { requested: u64, limit: u64 },
        /// Phép tính số nguyên vượt quá miền biểu diễn của kiểu dữ liệu.
        Overflow(&'static str),
        /// Tham số đầu vào không hợp lệ theo bất biến toán học hoặc chỉ số.
        InvalidInput(&'static str),
        /// Không tồn tại nghịch đảo modulo vì `gcd(a, modulo) != 1`.
        NoModularInverse { a: u64, modulo: u64 },
    }

    impl Display for AlgoError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::LengthMismatch {
                    weights_len,
                    values_len,
                } => write!(
                    f,
                    "lệch kích thước mảng: weights có {weights_len} phần tử, values có {values_len}"
                ),
                Self::BudgetExceeded { requested, limit } => write!(
                    f,
                    "vượt ngưỡng an toàn: yêu cầu {requested} vượt giới hạn {limit}"
                ),
                Self::Overflow(op) => write!(f, "tràn số học khi thực hiện: {op}"),
                Self::InvalidInput(msg) => write!(f, "đầu vào không hợp lệ: {msg}"),
                Self::NoModularInverse { a, modulo } => {
                    write!(f, "không tồn tại nghịch đảo của {a} mod {modulo}")
                }
            }
        }
    }

    impl std::error::Error for AlgoError {}
}

// ============================================================================
// 1. QUY HOẠCH ĐỘNG (Dynamic Programming)
// ============================================================================
pub mod dp {
    use crate::error::AlgoError;

    /// Giới hạn tối đa số ô bảng quy hoạch động để chống cạn RAM do đầu vào dị thường.
    pub const MAX_DP_CELLS: u64 = 1_000_000;

    /// Kế hoạch đổi tiền tối ưu kèm danh sách đồng xu đã chọn.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CoinPlan {
        pub coin_count: u64,
        pub coins: Vec<u64>,
    }

    /// Kế hoạch xếp ba lô 0/1 tối ưu kèm danh sách chỉ số món hàng được chọn.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct KnapsackPlan {
        pub max_value: u64,
        pub total_weight: u64,
        pub chosen_indices: Vec<usize>,
    }

    /// Fibonacci đệ quy ngây thơ — độ phức tạp $O(\varphi^n)$, dùng đối chiếu thực nghiệm ở `n` nhỏ.
    pub fn fib_naive(n: u64) -> u64 {
        if n < 2 {
            n
        } else {
            fib_naive(n - 1) + fib_naive(n - 2)
        }
    }

    /// Fibonacci quy hoạch động từ trên xuống có ghi nhớ (*top-down memoization*).
    ///
    /// Chặn `n > 93` vì `fib(94)` vượt `u64::MAX`.
    pub fn fib_memo(n: u64) -> Result<u64, AlgoError> {
        if n > 93 {
            return Err(AlgoError::Overflow("fib(n) vượt giới hạn u64 khi n > 93"));
        }
        let mut cache = vec![None; (n as usize) + 1];
        Ok(fib_memo_inner(n as usize, &mut cache))
    }

    fn fib_memo_inner(n: usize, cache: &mut [Option<u64>]) -> u64 {
        if n < 2 {
            return n as u64;
        }
        if let Some(val) = cache[n] {
            return val;
        }
        let val = fib_memo_inner(n - 1, cache) + fib_memo_inner(n - 2, cache);
        cache[n] = Some(val);
        val
    }

    /// Fibonacci quy hoạch động từ dưới lên kiểm soát tràn số (`n <= 93`).
    pub fn fib_checked(n: u64) -> Result<u64, AlgoError> {
        if n < 2 {
            return Ok(n);
        }
        let (mut a, mut b) = (0u64, 1u64);
        for _ in 2..=n {
            let c = a
                .checked_add(b)
                .ok_or(AlgoError::Overflow("fib(n) tràn u64"))?;
            a = b;
            b = c;
        }
        Ok(b)
    }

    /// Fibonacci quy hoạch động từ dưới lên: $O(n)$ thời gian, $O(1)$ không gian.
    ///
    /// Với `n > 93`, hàm dừng hoảng loạn ở chế độ debug; dùng [`fib_checked`] trong sản xuất.
    pub fn fib_dp(n: u64) -> u64 {
        if n < 2 {
            return n;
        }
        let (mut a, mut b) = (0u64, 1u64);
        for _ in 2..=n {
            let c = a + b;
            a = b;
            b = c;
        }
        b
    }

    /// Đổi tiền (Coin Change — LeetCode 322): trả số đồng xu ít nhất để đạt `amount`.
    pub fn coin_change(denominations: &[u64], amount: u64) -> Option<u64> {
        let Ok(plan_opt) = coin_change_plan(denominations, amount) else {
            return None;
        };
        plan_opt.map(|p| p.coin_count)
    }

    /// Đổi tiền có kiểm tra ngân sách bộ nhớ và dựng lại danh sách từng đồng xu được chọn.
    pub fn coin_change_plan(
        denominations: &[u64],
        amount: u64,
    ) -> Result<Option<CoinPlan>, AlgoError> {
        if amount > MAX_DP_CELLS {
            return Err(AlgoError::BudgetExceeded {
                requested: amount,
                limit: MAX_DP_CELLS,
            });
        }
        let target = amount as usize;
        let mut dp = vec![u64::MAX; target + 1];
        let mut choice = vec![0u64; target + 1];
        dp[0] = 0;

        for total in 1..=target {
            for &coin in denominations {
                if coin == 0 {
                    continue;
                }
                let Ok(c) = usize::try_from(coin) else {
                    continue;
                };
                if c <= total && dp[total - c] != u64::MAX {
                    let cand = dp[total - c].saturating_add(1);
                    if cand < dp[total] {
                        dp[total] = cand;
                        choice[total] = coin;
                    }
                }
            }
        }

        if dp[target] == u64::MAX {
            return Ok(None);
        }

        let mut coins = Vec::with_capacity(dp[target] as usize);
        let mut cur = target;
        while cur > 0 {
            let c = choice[cur];
            coins.push(c);
            cur -= c as usize;
        }
        coins.sort_unstable();
        Ok(Some(CoinPlan {
            coin_count: dp[target],
            coins,
        }))
    }

    /// Dãy con chung dài nhất (Longest Common Subsequence — LeetCode 1143).
    ///
    /// Tối ưu hóa bộ nhớ đệm bằng 2 hàng cuộn kích thước `O(min(m, n))` thay vì cấp phát `Vec<Vec<_>>`.
    pub fn longest_common_subsequence(a: &str, b: &str) -> usize {
        let a_chars: Vec<char> = a.chars().collect();
        let b_chars: Vec<char> = b.chars().collect();
        let (short, long) = if a_chars.len() <= b_chars.len() {
            (&a_chars, &b_chars)
        } else {
            (&b_chars, &a_chars)
        };
        let n = short.len();
        if n == 0 || long.is_empty() {
            return 0;
        }

        let mut prev = vec![0usize; n + 1];
        let mut curr = vec![0usize; n + 1];

        for &lc in long {
            for (j, &sc) in short.iter().enumerate() {
                curr[j + 1] = if lc == sc {
                    prev[j] + 1
                } else {
                    prev[j + 1].max(curr[j])
                };
            }
            std::mem::swap(&mut prev, &mut curr);
        }
        prev[n]
    }

    /// Dựng lại chính chuỗi con chung dài nhất từ bảng phẳng 1 chiều liên tiếp trên Heap.
    pub fn lcs_reconstruct(a: &str, b: &str) -> String {
        let a_chars: Vec<char> = a.chars().collect();
        let b_chars: Vec<char> = b.chars().collect();
        let (m, n) = (a_chars.len(), b_chars.len());
        let cols = n + 1;
        let mut dp = vec![0usize; (m + 1) * cols];

        for (i, &ac) in a_chars.iter().enumerate() {
            for (j, &bc) in b_chars.iter().enumerate() {
                dp[(i + 1) * cols + (j + 1)] = if ac == bc {
                    dp[i * cols + j] + 1
                } else {
                    dp[i * cols + (j + 1)].max(dp[(i + 1) * cols + j])
                };
            }
        }

        let mut rev_out = Vec::with_capacity(dp[m * cols + n]);
        let (mut i, mut j) = (m, n);
        while i > 0 && j > 0 {
            if a_chars[i - 1] == b_chars[j - 1] {
                rev_out.push(a_chars[i - 1]);
                i -= 1;
                j -= 1;
            } else if dp[(i - 1) * cols + j] >= dp[i * cols + (j - 1)] {
                i -= 1;
            } else {
                j -= 1;
            }
        }
        rev_out.into_iter().rev().collect()
    }

    /// Ba lô 0/1 (0/1 Knapsack): giá trị lớn nhất trong giới hạn sức chứa `capacity`.
    ///
    /// Duyệt sức chứa theo chiều **ngược** để mỗi món hàng chỉ được xét tối đa một lần.
    pub fn knapsack_01(weights: &[u64], values: &[u64], capacity: u64) -> u64 {
        let Ok(w) = usize::try_from(capacity) else {
            return 0;
        };
        if u64::try_from(w).unwrap_or(u64::MAX) > MAX_DP_CELLS {
            return 0;
        }
        let mut dp = vec![0u64; w + 1];
        for (&weight, &value) in weights.iter().zip(values.iter()) {
            let Ok(wi) = usize::try_from(weight) else {
                continue;
            };
            if wi > w {
                continue;
            }
            for cap in (wi..=w).rev() {
                dp[cap] = dp[cap].max(dp[cap - wi].saturating_add(value));
            }
        }
        dp[w]
    }

    /// Ba lô 0/1 có kiểm chứng độ dài lát cắt, giới hạn bộ nhớ, chống tràn và truy vết món hàng.
    pub fn knapsack_01_plan(
        weights: &[u64],
        values: &[u64],
        capacity: u64,
    ) -> Result<KnapsackPlan, AlgoError> {
        if weights.len() != values.len() {
            return Err(AlgoError::LengthMismatch {
                weights_len: weights.len(),
                values_len: values.len(),
            });
        }
        let n = weights.len();
        let cols = capacity
            .checked_add(1)
            .ok_or(AlgoError::Overflow("capacity + 1 tràn u64"))?;
        let total_cells = (n as u64 + 1)
            .checked_mul(cols)
            .ok_or(AlgoError::Overflow("kích thước bảng ba lô tràn u64"))?;
        if total_cells > MAX_DP_CELLS {
            return Err(AlgoError::BudgetExceeded {
                requested: total_cells,
                limit: MAX_DP_CELLS,
            });
        }

        let w = capacity as usize;
        let stride = w + 1;
        let mut dp = vec![0u64; (n + 1) * stride];

        for i in 0..n {
            let wi = weights[i];
            let vi = values[i];
            for cap in 0..=w {
                let skip = dp[i * stride + cap];
                let mut best = skip;
                if let Ok(wu) = usize::try_from(wi)
                    && wu <= cap
                {
                    let take = dp[i * stride + (cap - wu)]
                        .checked_add(vi)
                        .ok_or(AlgoError::Overflow("tổng giá trị ba lô tràn u64"))?;
                    if take > best {
                        best = take;
                    }
                }
                dp[(i + 1) * stride + cap] = best;
            }
        }

        let mut chosen_indices = Vec::new();
        let mut rem = w;
        let mut total_weight = 0u64;
        for i in (0..n).rev() {
            if dp[(i + 1) * stride + rem] != dp[i * stride + rem] {
                chosen_indices.push(i);
                rem -= weights[i] as usize;
                total_weight += weights[i];
            }
        }
        chosen_indices.reverse();

        Ok(KnapsackPlan {
            max_value: dp[n * stride + w],
            total_weight,
            chosen_indices,
        })
    }
}

// ============================================================================
// 2. QUAY LUI & CẮT TỈA (Backtracking & Branch-and-Bound)
// ============================================================================
pub mod backtrack {
    use crate::error::AlgoError;

    /// Giới hạn bàn cờ N-Queens dùng để tránh bùng nổ tổ hợp vô hạn.
    pub const MAX_QUEENS_N: usize = 16;

    /// Sinh mọi hoán vị của một lát cắt theo mẫu Thử → Đệ quy → Lùi lại.
    pub fn permutations<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
        let mut results = Vec::new();
        let mut current = Vec::with_capacity(items.len());
        let mut used = vec![false; items.len()];
        backtrack_permutations(items, &mut used, &mut current, &mut results);
        results
    }

    fn backtrack_permutations<T: Clone>(
        items: &[T],
        used: &mut [bool],
        current: &mut Vec<T>,
        results: &mut Vec<Vec<T>>,
    ) {
        if current.len() == items.len() {
            results.push(current.clone());
            return;
        }
        for i in 0..items.len() {
            if used[i] {
                continue;
            }
            used[i] = true;
            current.push(items[i].clone());
            backtrack_permutations(items, used, current, results);
            current.pop();
            used[i] = false;
        }
    }

    struct QueensScratch {
        cols: Vec<bool>,
        diag: Vec<bool>,
        anti_diag: Vec<bool>,
    }

    impl QueensScratch {
        fn new(n: usize) -> Self {
            Self {
                cols: vec![false; n],
                diag: vec![false; 2 * n],
                anti_diag: vec![false; 2 * n],
            }
        }
    }

    /// Đếm số lời giải N quân hậu bằng bảng trạng thái mảng bool truyền thống.
    pub fn n_queens(n: usize) -> usize {
        let mut state = QueensScratch::new(n);
        place_queens(0, n, &mut state)
    }

    fn place_queens(row: usize, n: usize, state: &mut QueensScratch) -> usize {
        if row == n {
            return 1;
        }
        let mut ways = 0;
        for c in 0..n {
            let d1 = row + c;
            let d2 = row + n - 1 - c;
            if state.cols[c] || state.diag[d1] || state.anti_diag[d2] {
                continue;
            }
            state.cols[c] = true;
            state.diag[d1] = true;
            state.anti_diag[d2] = true;
            ways += place_queens(row + 1, n, state);
            state.cols[c] = false;
            state.diag[d1] = false;
            state.anti_diag[d2] = false;
        }
        ways
    }

    /// Đếm số lời giải N quân hậu bằng **mặt nạ bit trên thanh ghi CPU `u64`**.
    ///
    /// Không cấp phát Heap ở tầng tìm kiếm: mọi trạng thái cột và hai đường chéo
    /// nằm trọn trong ba tham số `u64`, khai thác `isolate_lowest_one()`.
    pub fn n_queens_bitmask(n: usize) -> Result<usize, AlgoError> {
        if n > MAX_QUEENS_N {
            return Err(AlgoError::BudgetExceeded {
                requested: n as u64,
                limit: MAX_QUEENS_N as u64,
            });
        }
        if n == 0 {
            return Ok(1);
        }
        let all_cols = (1u64 << n) - 1;
        Ok(solve_bitmask(all_cols, 0, 0, 0))
    }

    fn solve_bitmask(all_cols: u64, cols: u64, diag1: u64, diag2: u64) -> usize {
        if cols == all_cols {
            return 1;
        }
        let mut avail = all_cols & !(cols | diag1 | diag2);
        let mut ways = 0;
        while avail != 0 {
            let bit = avail.isolate_lowest_one();
            avail &= avail - 1;
            ways += solve_bitmask(
                all_cols,
                cols | bit,
                ((diag1 | bit) << 1) & all_cols,
                (diag2 | bit) >> 1,
            );
        }
        ways
    }

    /// Tìm một cấu hình đặt N quân hậu hợp lệ đầu tiên (`board[row] = col`), dừng sớm ngay khi thấy.
    pub fn n_queens_first_board(n: usize) -> Option<Vec<usize>> {
        if n == 0 {
            return Some(Vec::new());
        }
        let mut board = vec![0usize; n];
        let mut state = QueensScratch::new(n);
        if find_first_queen(0, n, &mut state, &mut board) {
            Some(board)
        } else {
            None
        }
    }

    fn find_first_queen(
        row: usize,
        n: usize,
        state: &mut QueensScratch,
        board: &mut [usize],
    ) -> bool {
        if row == n {
            return true;
        }
        for c in 0..n {
            let d1 = row + c;
            let d2 = row + n - 1 - c;
            if state.cols[c] || state.diag[d1] || state.anti_diag[d2] {
                continue;
            }
            state.cols[c] = true;
            state.diag[d1] = true;
            state.anti_diag[d2] = true;
            board[row] = c;
            if find_first_queen(row + 1, n, state, board) {
                return true;
            }
            state.cols[c] = false;
            state.diag[d1] = false;
            state.anti_diag[d2] = false;
        }
        false
    }

    /// Tìm một tập con có tổng đúng bằng `target` bằng quay lui kèm **cắt tỉa cận trên phần còn lại**.
    pub fn subset_sum_exact(nums: &[u64], target: u64) -> Option<Vec<u64>> {
        let mut sorted = nums.to_vec();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        let n = sorted.len();
        let mut suffix = vec![0u128; n + 1];
        for i in (0..n).rev() {
            suffix[i] = suffix[i + 1] + u128::from(sorted[i]);
        }
        let mut chosen = Vec::new();
        if dfs_subset_sum(&sorted, &suffix, 0, 0, u128::from(target), &mut chosen) {
            Some(chosen)
        } else {
            None
        }
    }

    fn dfs_subset_sum(
        sorted: &[u64],
        suffix: &[u128],
        idx: usize,
        cur: u128,
        target: u128,
        chosen: &mut Vec<u64>,
    ) -> bool {
        if cur == target {
            return true;
        }
        if idx == sorted.len() || cur > target || cur + suffix[idx] < target {
            return false;
        }
        let val = u128::from(sorted[idx]);
        if cur + val <= target {
            chosen.push(sorted[idx]);
            if dfs_subset_sum(sorted, suffix, idx + 1, cur + val, target, chosen) {
                return true;
            }
            chosen.pop();
        }
        dfs_subset_sum(sorted, suffix, idx + 1, cur, target, chosen)
    }
}

// ============================================================================
// 3. THAM LAM & PHẢN CHỨNG (Greedy & Counterexamples)
// ============================================================================
pub mod greedy {
    use crate::error::AlgoError;

    /// Chọn hoạt động (Activity Selection): xếp nhiều cuộc họp không chồng lấn nhất.
    ///
    /// Tham lam theo thời điểm kết thúc sớm nhất (*Earliest Finish Time*) được chứng minh tối ưu
    /// bằng lập luận hoán đổi (*Exchange Argument*).
    pub fn select_activities(mut intervals: Vec<(u32, u32)>) -> usize {
        intervals.retain(|&(s, e)| s <= e);
        intervals.sort_by_key(|&(start, end)| (end, start));
        let mut count = 0;
        let mut last_end = 0;
        for (start, end) in intervals {
            if start >= last_end {
                count += 1;
                last_end = end;
            }
        }
        count
    }

    /// Chọn hoạt động có kiểm tra khoảng thời gian hợp lệ (`start <= end`) và trả về lịch tối ưu.
    pub fn select_activities_checked(
        intervals: &[(u32, u32)],
    ) -> Result<Vec<(u32, u32)>, AlgoError> {
        for &(start, end) in intervals {
            if start > end {
                return Err(AlgoError::InvalidInput("khoảng hoạt động có start > end"));
            }
        }
        let mut sorted = intervals.to_vec();
        sorted.sort_by_key(|&(start, end)| (end, start));
        let mut chosen = Vec::new();
        let mut last_end = 0u32;
        for (start, end) in sorted {
            if start >= last_end {
                chosen.push((start, end));
                last_end = end;
            }
        }
        Ok(chosen)
    }

    /// Phản ví dụ kinh điển: đổi tiền tham lam lấy mệnh giá lớn nhất trước.
    ///
    /// Sai với `[1, 3, 4]` cho `6` (cho `3` xu thay vì `2`) và bó tay (`None`) với `[3, 4]` cho `6`.
    pub fn greedy_change(mut denominations: Vec<u64>, mut amount: u64) -> Option<u64> {
        denominations.retain(|&d| d > 0);
        denominations.sort_unstable_by(|a, b| b.cmp(a));
        let mut count = 0;
        for coin in denominations {
            count += amount / coin;
            amount %= coin;
        }
        (amount == 0).then_some(count)
    }

    /// Ba lô phân số (Fractional Knapsack): món hàng có thể cắt nhỏ — tham lam theo `value / weight` **tối ưu tuyệt đối**.
    pub fn fractional_knapsack(
        weights: &[f64],
        values: &[f64],
        capacity: f64,
    ) -> Result<f64, AlgoError> {
        if weights.len() != values.len() {
            return Err(AlgoError::LengthMismatch {
                weights_len: weights.len(),
                values_len: values.len(),
            });
        }
        if !capacity.is_finite() || capacity < 0.0 {
            return Err(AlgoError::InvalidInput(
                "sức chứa ba lô phân số phải hữu hạn và >= 0",
            ));
        }
        let mut items = Vec::with_capacity(weights.len());
        for (&w, &v) in weights.iter().zip(values.iter()) {
            if !w.is_finite() || w <= 0.0 || !v.is_finite() || v < 0.0 {
                return Err(AlgoError::InvalidInput(
                    "trọng lượng phải > 0 và giá trị phải >= 0 hữu hạn",
                ));
            }
            items.push((v / w, w, v));
        }
        items.sort_by(|a, b| b.0.total_cmp(&a.0));

        let mut remaining = capacity;
        let mut total_value = 0.0;
        for (ratio, w, v) in items {
            if remaining <= 0.0 {
                break;
            }
            if w <= remaining {
                total_value += v;
                remaining -= w;
            } else {
                total_value += ratio * remaining;
                remaining = 0.0;
            }
        }
        Ok(total_value)
    }
}

// ============================================================================
// 4. LÝ THUYẾT SỐ & MẬT MÃ (Number Theory)
// ============================================================================
pub mod number_theory {
    use crate::error::AlgoError;

    /// Ước chung lớn nhất — thuật toán Euclid, $O(\log \min(a, b))$.
    pub fn gcd(mut a: u64, mut b: u64) -> u64 {
        while b != 0 {
            let t = b;
            b = a % b;
            a = t;
        }
        a
    }

    /// Bội chung nhỏ nhất (`a / gcd(a, b) * b`).
    pub fn lcm(a: u64, b: u64) -> u64 {
        if a == 0 || b == 0 {
            0
        } else {
            a / gcd(a, b) * b
        }
    }

    /// Bội chung nhỏ nhất kiểm soát tràn số nguyên `u64`.
    pub fn lcm_checked(a: u64, b: u64) -> Result<u64, AlgoError> {
        if a == 0 || b == 0 {
            return Ok(0);
        }
        let reduced = a / gcd(a, b);
        reduced
            .checked_mul(b)
            .ok_or(AlgoError::Overflow("lcm(a, b) tràn u64"))
    }

    /// Thuật toán Euclid mở rộng (*Extended Euclidean Algorithm*):
    /// trả về `(g, x, y)` thỏa mãn đẳng thức Bézout `a * x + b * y == g == gcd(a, b)`.
    pub fn extended_gcd(a: i128, b: i128) -> (i128, i128, i128) {
        let (mut old_r, mut r) = (a, b);
        let (mut old_s, mut s) = (1i128, 0i128);
        let (mut old_t, mut t) = (0i128, 1i128);

        while r != 0 {
            let q = old_r / r;
            (old_r, r) = (r, old_r - q * r);
            (old_s, s) = (s, old_s - q * s);
            (old_t, t) = (t, old_t - q * t);
        }

        if old_r < 0 {
            (-old_r, -old_s, -old_t)
        } else {
            (old_r, old_s, old_t)
        }
    }

    /// Tìm nghịch đảo modulo `a^{-1} mod modulo` (nền tảng tính khóa bí mật RSA `d`).
    pub fn mod_inverse(a: u64, modulo: u64) -> Result<u64, AlgoError> {
        if modulo < 2 {
            return Err(AlgoError::InvalidInput("modulo nghịch đảo phải >= 2"));
        }
        let (g, x, _) = extended_gcd(i128::from(a), i128::from(modulo));
        if g != 1 {
            return Err(AlgoError::NoModularInverse { a, modulo });
        }
        let m = i128::from(modulo);
        Ok(x.rem_euclid(m) as u64)
    }

    /// Sàng Eratosthenes: liệt kê mọi số nguyên tố tới `n`, độ phức tạp $O(n \log \log n)$.
    pub fn sieve_primes(n: usize) -> Vec<usize> {
        if n < 2 {
            return Vec::new();
        }
        let mut is_prime = vec![true; n + 1];
        is_prime[0] = false;
        is_prime[1] = false;
        let mut i = 2;
        while i * i <= n {
            if is_prime[i] {
                let mut j = i * i;
                while j <= n {
                    is_prime[j] = false;
                    j += i;
                }
            }
            i += 1;
        }
        (2..=n).filter(|&k| is_prime[k]).collect()
    }

    /// Lũy thừa modulo nhanh `(base^exp) % modulo` trong $O(\log \text{exp})$, trung gian `u128`.
    pub fn mod_pow(mut base: u64, mut exp: u64, modulo: u64) -> u64 {
        if modulo == 1 {
            return 0;
        }
        let m = u128::from(modulo);
        let mut acc = 1u128;
        let mut b = u128::from(base) % m;
        let _ = &mut base;
        while exp > 0 {
            if exp & 1 == 1 {
                acc = (acc * b) % m;
            }
            exp >>= 1;
            b = (b * b) % m;
        }
        acc as u64
    }

    /// Lũy thừa modulo nhanh kiểm tra `modulo == 0` để tránh hoảng loạn chia cho 0.
    pub fn mod_pow_checked(base: u64, exp: u64, modulo: u64) -> Result<u64, AlgoError> {
        if modulo == 0 {
            return Err(AlgoError::InvalidInput("modulo không được bằng 0"));
        }
        Ok(mod_pow(base, exp, modulo))
    }

    /// Kiểm tra tính nguyên tố **tất định tuyệt đối** cho toàn bộ miền `u64` bằng Miller-Rabin
    /// với 12 cơ số chứng nhân đã chứng minh trên máy tính cho `n < 2^64`.
    pub fn is_prime_u64(n: u64) -> bool {
        if n < 2 {
            return false;
        }
        const SMALL_PRIMES: [u64; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
        for &p in &SMALL_PRIMES {
            if n == p {
                return true;
            }
            if n.is_multiple_of(p) {
                return false;
            }
        }
        let d = (n - 1) >> (n - 1).trailing_zeros();
        let s = (n - 1).trailing_zeros();

        for &a in &SMALL_PRIMES {
            if a >= n {
                break;
            }
            let mut x = mod_pow(a, d, n);
            if x == 1 || x == n - 1 {
                continue;
            }
            let mut composite = true;
            for _ in 1..s {
                x = ((u128::from(x) * u128::from(x)) % u128::from(n)) as u64;
                if x == n - 1 {
                    composite = false;
                    break;
                }
            }
            if composite {
                return false;
            }
        }
        true
    }
}

// ============================================================================
// 5. SO KHỚP CHUỖI (String Matching — KMP & Rabin-Karp)
// ============================================================================
pub mod string_match {
    /// Xây bảng tiền tố (LPS / failure function) cho thuật toán KMP trong $O(M)$.
    pub fn kmp_prefix_table(pattern: &str) -> Vec<usize> {
        build_kmp_table(pattern.as_bytes())
    }

    fn build_kmp_table(pattern: &[u8]) -> Vec<usize> {
        let m = pattern.len();
        let mut table = vec![0usize; m];
        let mut len = 0;
        let mut i = 1;
        while i < m {
            if pattern[i] == pattern[len] {
                len += 1;
                table[i] = len;
                i += 1;
            } else if len != 0 {
                len = table[len - 1];
            } else {
                table[i] = 0;
                i += 1;
            }
        }
        table
    }

    /// Tìm mọi vị trí byte bắt đầu khớp `pattern` trong `text` bằng KMP — đảm bảo $O(N + M)$.
    ///
    /// An toàn cho UTF-8 nhờ tính tự đồng bộ của mã hóa UTF-8: mẫu UTF-8 hợp lệ
    /// không bao giờ khớp cắt ngang giữa các byte tiếp nối `10xxxxxx`.
    pub fn kmp_search(text: &str, pattern: &str) -> Vec<usize> {
        let mut result = Vec::new();
        let t = text.as_bytes();
        let p = pattern.as_bytes();
        let (n, m) = (t.len(), p.len());
        if m == 0 || m > n {
            return result;
        }
        let table = build_kmp_table(p);
        let mut j = 0;
        for (i, &ti) in t.iter().enumerate() {
            while j > 0 && ti != p[j] {
                j = table[j - 1];
            }
            if ti == p[j] {
                j += 1;
            }
            if j == m {
                result.push(i + 1 - m);
                j = table[j - 1];
            }
        }
        result
    }

    /// Tìm mọi vị trí khớp `pattern` trong `text` bằng băm cuộn Rabin-Karp (`u128` chống tràn)
    /// kết hợp đối chiếu lát cắt byte trực tiếp để triệt tiêu dương tính giả.
    pub fn rabin_karp_search(text: &str, pattern: &str) -> Vec<usize> {
        let mut result = Vec::new();
        let t = text.as_bytes();
        let p = pattern.as_bytes();
        let (n, m) = (t.len(), p.len());
        if m == 0 || m > n {
            return result;
        }

        const BASE: u128 = 257;
        const MOD: u128 = 1_000_000_007;

        let mut p_hash: u128 = 0;
        let mut t_hash: u128 = 0;
        let mut high_pow: u128 = 1;
        for i in 0..m {
            p_hash = (p_hash * BASE + u128::from(p[i])) % MOD;
            t_hash = (t_hash * BASE + u128::from(t[i])) % MOD;
            if i > 0 {
                high_pow = (high_pow * BASE) % MOD;
            }
        }

        for i in 0..=(n - m) {
            if p_hash == t_hash && t[i..i + m] == *p {
                result.push(i);
            }
            if i + m < n {
                let removed = (u128::from(t[i]) * high_pow) % MOD;
                t_hash = (t_hash + MOD - removed) % MOD;
                t_hash = (t_hash * BASE + u128::from(t[i + m])) % MOD;
            }
        }
        result
    }
}

// ============================================================================
// 6. CÂY FENWICK (Binary Indexed Tree)
// ============================================================================
pub mod fenwick {
    use crate::error::AlgoError;

    /// Cây Fenwick (Binary Indexed Tree): cập nhật điểm và tổng tiền tố $O(\log N)$.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FenwickTree {
        tree: Vec<i64>,
    }

    impl FenwickTree {
        /// Tạo cây Fenwick kích thước `n` (chỉ số 1..=n), mọi phần tử khởi tạo bằng `0`.
        pub fn new(n: usize) -> Self {
            Self {
                tree: vec![0i64; n + 1],
            }
        }

        /// Dựng cây Fenwick từ lát cắt dữ liệu trong thời gian **tuyến tính $O(N)$**.
        pub fn from_slice(values: &[i64]) -> Result<Self, AlgoError> {
            let n = values.len();
            let mut tree = vec![0i64; n + 1];
            tree[1..=n].copy_from_slice(values);
            for i in 1..=n {
                let parent = i + i.isolate_lowest_one();
                if parent <= n {
                    tree[parent] = tree[parent]
                        .checked_add(tree[i])
                        .ok_or(AlgoError::Overflow("tràn i64 khi dựng FenwickTree"))?;
                }
            }
            Ok(Self { tree })
        }

        /// Số phần tử gốc mà cây quản lý (`n`).
        pub fn len(&self) -> usize {
            self.tree.len().saturating_sub(1)
        }

        /// Trả `true` nếu cây quản lý `0` phần tử.
        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }

        /// Cộng `delta` vào vị trí `i` (1-indexed). Bỏ qua an toàn nếu `i == 0` hoặc `i > n`.
        pub fn update(&mut self, mut i: usize, delta: i64) {
            if i == 0 || i >= self.tree.len() {
                return;
            }
            while i < self.tree.len() {
                self.tree[i] += delta;
                i += i.isolate_lowest_one();
            }
        }

        /// Phiên bản an toàn toàn phần kiểm tra biên `1 <= i <= n` và chống tràn `i64`.
        pub fn try_update(&mut self, mut i: usize, delta: i64) -> Result<(), AlgoError> {
            let n = self.len();
            if i == 0 || i > n {
                return Err(AlgoError::InvalidInput(
                    "chỉ số Fenwick phải nằm trong 1..=n",
                ));
            }
            while i <= n {
                self.tree[i] = self.tree[i]
                    .checked_add(delta)
                    .ok_or(AlgoError::Overflow("tràn i64 khi cập nhật FenwickTree"))?;
                i += i.isolate_lowest_one();
            }
            Ok(())
        }

        /// Trả tổng tiền tố `a[1..=i]` (kẹp về `n` nếu `i > n`).
        pub fn prefix_sum(&self, mut i: usize) -> i64 {
            i = i.min(self.len());
            let mut s: i64 = 0;
            while i > 0 {
                s += self.tree[i];
                i &= i - 1;
            }
            s
        }

        /// Phiên bản kiểm biên chặt `i <= n` cho tổng tiền tố `a[1..=i]`.
        pub fn try_prefix_sum(&self, i: usize) -> Result<i64, AlgoError> {
            if i > self.len() {
                return Err(AlgoError::InvalidInput("chỉ số tiền tố vượt quá n"));
            }
            let mut idx = i;
            let mut s: i64 = 0;
            while idx > 0 {
                s = s
                    .checked_add(self.tree[idx])
                    .ok_or(AlgoError::Overflow("tràn i64 khi tính prefix_sum"))?;
                idx &= idx - 1;
            }
            Ok(s)
        }

        /// Trả tổng đoạn `a[l..=r]` (1-indexed). Trả `0` nếu `l > r` hoặc dải ngoài biên.
        pub fn range_sum(&self, l: usize, r: usize) -> i64 {
            if l > r || r == 0 || l > self.len() {
                return 0;
            }
            let left = l.max(1);
            let right = r.min(self.len());
            self.prefix_sum(right)
                - if left > 1 {
                    self.prefix_sum(left - 1)
                } else {
                    0
                }
        }

        /// Phiên bản kiểm biên chặt cho tổng đoạn `a[l..=r]` với `1 <= l <= r <= n`.
        pub fn try_range_sum(&self, l: usize, r: usize) -> Result<i64, AlgoError> {
            let n = self.len();
            if l == 0 || r > n || l > r {
                return Err(AlgoError::InvalidInput(
                    "dải truy vấn Fenwick phải thỏa 1 <= l <= r <= n",
                ));
            }
            let right = self.try_prefix_sum(r)?;
            let left = if l > 1 {
                self.try_prefix_sum(l - 1)?
            } else {
                0
            };
            right
                .checked_sub(left)
                .ok_or(AlgoError::Overflow("tràn i64 khi tính range_sum"))
        }

        /// Binary lifting trên cây Fenwick ($O(\log N)$): tìm chỉ số nhỏ nhất `idx` (1-indexed)
        /// sao cho `prefix_sum(idx) >= target_sum` (giả định mọi phần tử trong cây >= 0).
        pub fn lower_bound(&self, target_sum: i64) -> Option<usize> {
            let n = self.len();
            if n == 0 {
                return None;
            }
            if target_sum <= 0 {
                return Some(1);
            }
            let mut idx = 0usize;
            let mut acc = 0i64;
            let mut step = 1usize << (usize::BITS - 1 - n.leading_zeros());
            while step > 0 {
                let next = idx + step;
                if next <= n && acc + self.tree[next] < target_sum {
                    idx = next;
                    acc += self.tree[next];
                }
                step >>= 1;
            }
            if idx < n { Some(idx + 1) } else { None }
        }
    }
}

fn main() {
    println!("═══════════════════════════════════════════════════════════════");
    println!("   KHOA HỌC MÁY TÍNH: QUY HOẠCH ĐỘNG · QUAY LUI · THAM LAM     ");
    println!("═══════════════════════════════════════════════════════════════");

    println!("\n1. QUY HOẠCH ĐỘNG");
    println!(
        "   fib_naive(10) = {}, fib_dp(40) = {}",
        fib_naive(10),
        fib_dp(40)
    );
    println!(
        "   fib_memo(93) = {:?}, fib_checked(94) = {:?}",
        fib_memo(93),
        fib_checked(94)
    );
    println!(
        "   Đổi tiền [1,5,6,9] cho 11: {:?}, plan = {:?}",
        coin_change(&[1, 5, 6, 9], 11),
        coin_change_plan(&[1, 5, 6, 9], 11)
    );
    println!(
        "   LCS(\"ABCBDAB\", \"BDCAB\"): len = {}, chuỗi = \"{}\"",
        longest_common_subsequence("ABCBDAB", "BDCAB"),
        lcs_reconstruct("ABCBDAB", "BDCAB")
    );
    println!(
        "   Ba lô 0/1 (cap=7): val = {}, plan = {:?}",
        knapsack_01(&[1, 3, 4, 5], &[1, 4, 5, 7], 7),
        knapsack_01_plan(&[1, 3, 4, 5], &[1, 4, 5, 7], 7)
    );

    println!("\n2. QUAY LUI & CẮT TỈA");
    println!("   Số hoán vị [1,2,3]: {}", permutations(&[1, 2, 3]).len());
    println!(
        "   8 quân hậu: mảng = {}, bitmask = {:?}, mẫu đầu = {:?}",
        n_queens(8),
        n_queens_bitmask(8),
        n_queens_first_board(8)
    );
    println!(
        "   Tổng tập con [3, 34, 4, 12, 5, 2] đạt 9: {:?}",
        subset_sum_exact(&[3, 34, 4, 12, 5, 2], 9)
    );

    println!("\n3. THAM LAM & PHẢN CHỨNG");
    let meetings = vec![(1, 3), (2, 5), (4, 7), (1, 8), (5, 9), (8, 10)];
    println!(
        "   Xếp cuộc họp: tối đa {} cuộc -> {:?}",
        select_activities(meetings.clone()),
        select_activities_checked(&meetings)
    );
    println!(
        "   Đổi tiền THAM LAM [1,3,4] cho 6 = {:?} vs QHĐ = {:?}",
        greedy_change(vec![1, 3, 4], 6),
        coin_change(&[1, 3, 4], 6)
    );
    println!(
        "   Ba lô phân số [10,20,30]/[60,100,120] cap=50: {:?} vs 0/1 = {}",
        fractional_knapsack(&[10.0, 20.0, 30.0], &[60.0, 100.0, 120.0], 50.0),
        knapsack_01(&[10, 20, 30], &[60, 100, 120], 50)
    );

    println!("\n4. LÝ THUYẾT SỐ & MẬT MÃ");
    println!(
        "   gcd(48,36) = {}, lcm = {}, lcm_checked = {:?}, extended_gcd(240,46) = {:?}",
        gcd(48, 36),
        lcm(48, 36),
        lcm_checked(48, 36),
        extended_gcd(240, 46)
    );
    println!(
        "   sieve(30) = {:?}, mod_inverse(17, 3120) = {:?}, mod_pow_checked(7,256,13) = {:?}",
        sieve_primes(30),
        mod_inverse(17, 3120),
        mod_pow_checked(7, 256, 13)
    );
    println!(
        "   Miller-Rabin: 561 (Carmichael) -> {}, 2_147_483_647 -> {}",
        is_prime_u64(561),
        is_prime_u64(2_147_483_647)
    );

    println!("\n5. SO KHỚP CHUỖI");
    println!(
        "   LPS(\"ababc\") = {:?}, KMP = {:?}, Rabin-Karp = {:?}",
        kmp_prefix_table("ababc"),
        kmp_search("ababcababd", "ab"),
        rabin_karp_search("ababcababd", "ab")
    );

    println!("\n6. CÂY FENWICK");
    let mut ft = FenwickTree::from_slice(&[1, 2, 3, 4, 5]).expect("dựng cây thành công");
    ft.update(3, 2);
    let _ = ft.try_update(3, -2);
    println!(
        "   len={}, empty={}, prefix(5)={}, range(2,4)={}, try_range={:?}, lower_bound(6)={:?}",
        ft.len(),
        ft.is_empty(),
        ft.prefix_sum(5),
        ft.range_sum(2, 4),
        ft.try_range_sum(2, 4),
        ft.lower_bound(6)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── 1. Dynamic Programming ──────────────────────────────────────────────

    #[test]
    fn fib_naive_memo_and_dp_agree() {
        for n in 0..=18 {
            let naive = fib_naive(n);
            assert_eq!(naive, fib_dp(n), "lệch fib_dp tại n={n}");
            assert_eq!(Ok(naive), fib_memo(n), "lệch fib_memo tại n={n}");
            assert_eq!(Ok(naive), fib_checked(n), "lệch fib_checked tại n={n}");
        }
        assert_eq!(fib_dp(50), 12_586_269_025);
        assert_eq!(fib_checked(93), Ok(12_200_160_415_121_876_738));
    }

    #[test]
    fn fib_overflow_is_rejected_cleanly() {
        assert!(matches!(fib_checked(94), Err(AlgoError::Overflow(_))));
        assert!(matches!(fib_memo(94), Err(AlgoError::Overflow(_))));
    }

    #[test]
    fn coin_change_optimal_and_reconstructed_plan() {
        assert_eq!(coin_change(&[1, 5, 6, 9], 11), Some(2));
        assert_eq!(coin_change(&[2], 3), None);
        assert_eq!(coin_change(&[1, 2, 5], 0), Some(0));

        let plan = coin_change_plan(&[1, 3, 4], 6)
            .expect("hợp lệ")
            .expect("tồn tại lời giải");
        assert_eq!(plan.coin_count, 2);
        assert_eq!(plan.coins, vec![3, 3]);
        assert_eq!(plan.coins.iter().sum::<u64>(), 6);
    }

    #[test]
    fn coin_change_handles_zero_coin_and_budget_guard() {
        assert_eq!(coin_change(&[0, 3, 4], 6), Some(2));
        let err = coin_change_plan(&[1, 2], 5_000_000).unwrap_err();
        assert!(matches!(err, AlgoError::BudgetExceeded { .. }));
    }

    #[test]
    fn lcs_length_and_reconstruction_with_unicode() {
        assert_eq!(longest_common_subsequence("ABCBDAB", "BDCAB"), 4);
        let sub = lcs_reconstruct("ABCBDAB", "BDCAB");
        assert_eq!(sub.chars().count(), 4);
        assert!(matches!(sub.as_str(), "BCAB" | "BDAB" | "BCBA"));

        assert_eq!(longest_common_subsequence("Việt Nam", "Việt Rust"), 5);
        assert_eq!(lcs_reconstruct("Việt Nam", "Việt Rust"), "Việt ");
        assert_eq!(longest_common_subsequence("", "abc"), 0);
        assert_eq!(lcs_reconstruct("", "abc"), "");
    }

    #[test]
    fn knapsack_01_plan_respects_capacity_and_validates_lengths() {
        assert_eq!(knapsack_01(&[1, 3, 4, 5], &[1, 4, 5, 7], 7), 9);
        assert_eq!(knapsack_01(&[2, 3], &[10, 20], 1), 0);

        let plan = knapsack_01_plan(&[1, 3, 4, 5], &[1, 4, 5, 7], 7).expect("hợp lệ");
        assert_eq!(plan.max_value, 9);
        assert_eq!(plan.total_weight, 7);
        assert_eq!(plan.chosen_indices, vec![1, 2]);

        let err = knapsack_01_plan(&[1, 2], &[10], 5).unwrap_err();
        assert_eq!(
            err,
            AlgoError::LengthMismatch {
                weights_len: 2,
                values_len: 1
            }
        );
    }

    // ── 2. Backtracking ─────────────────────────────────────────────────────

    #[test]
    fn permutations_count_and_empty_invariant() {
        assert_eq!(permutations(&[1, 2, 3]).len(), 6);
        assert_eq!(permutations(&[1, 2, 3, 4]).len(), 24);
        assert_eq!(permutations::<i32>(&[]), vec![Vec::<i32>::new()]);
    }

    #[test]
    fn n_queens_array_and_bitmask_agree() {
        let expected = [1, 1, 0, 0, 2, 10, 4, 40, 92, 352];
        for (n, &ans) in expected.iter().enumerate() {
            assert_eq!(n_queens(n), ans, "mảng lệch ở n={n}");
            assert_eq!(n_queens_bitmask(n), Ok(ans), "bitmask lệch ở n={n}");
        }
        assert!(matches!(
            n_queens_bitmask(17),
            Err(AlgoError::BudgetExceeded { .. })
        ));
    }

    #[test]
    fn n_queens_first_board_is_conflict_free() {
        assert_eq!(n_queens_first_board(2), None);
        assert_eq!(n_queens_first_board(3), None);
        let board = n_queens_first_board(8).expect("8 hậu luôn có nghiệm");
        assert_eq!(board.len(), 8);
        for r1 in 0..8 {
            for r2 in (r1 + 1)..8 {
                assert_ne!(board[r1], board[r2]);
                assert_ne!(board[r1].abs_diff(board[r2]), r2 - r1);
            }
        }
    }

    #[test]
    fn subset_sum_exact_prunes_and_solves() {
        let ans = subset_sum_exact(&[3, 34, 4, 12, 5, 2], 9).expect("có tập tổng = 9");
        assert_eq!(ans.iter().sum::<u64>(), 9);
        assert_eq!(subset_sum_exact(&[3, 34, 4, 12, 5, 2], 30), None);
        assert_eq!(subset_sum_exact(&[5, 10], 0), Some(vec![]));
    }

    // ── 3. Greedy & Counterexamples ─────────────────────────────────────────

    #[test]
    fn greedy_activity_selection_and_validation() {
        let meetings = vec![(1, 3), (2, 5), (4, 7), (1, 8), (5, 9), (8, 10)];
        assert_eq!(select_activities(meetings.clone()), 3);
        let sched = select_activities_checked(&meetings).expect("lịch hợp lệ");
        assert_eq!(sched, vec![(1, 3), (4, 7), (8, 10)]);
        assert!(matches!(
            select_activities_checked(&[(5, 2)]),
            Err(AlgoError::InvalidInput(_))
        ));
    }

    #[test]
    fn greedy_counterexamples_coin_change_and_knapsack() {
        assert_eq!(greedy_change(vec![1, 3, 4], 6), Some(3));
        assert_eq!(coin_change(&[1, 3, 4], 6), Some(2));
        assert!(greedy_change(vec![1, 3, 4], 6) > coin_change(&[1, 3, 4], 6));

        // Tham lam mắc kẹt hoàn toàn dù cách đổi tồn tại: [4, 3] cho 6
        assert_eq!(greedy_change(vec![4, 3], 6), None);
        assert_eq!(coin_change(&[4, 3], 6), Some(2));
        assert_eq!(greedy_change(vec![0, 5], 10), Some(2));

        // Tham lam đúng cho Fractional Knapsack (240.0), nhưng sai cho 0/1 Knapsack (160 < 220)
        let frac = fractional_knapsack(&[10.0, 20.0, 30.0], &[60.0, 100.0, 120.0], 50.0).unwrap();
        assert!((frac - 240.0).abs() < 1e-9);
        assert_eq!(knapsack_01(&[10, 20, 30], &[60, 100, 120], 50), 220);
    }

    // ── 4. Number Theory & RSA ──────────────────────────────────────────────

    #[test]
    fn gcd_lcm_and_overflow_guard() {
        assert_eq!(gcd(48, 36), 12);
        assert_eq!(gcd(0, 17), 17);
        assert_eq!(lcm(4, 6), 12);
        assert_eq!(lcm(0, 12), 0);
        assert!(matches!(
            lcm_checked(u64::MAX, 2),
            Err(AlgoError::Overflow(_))
        ));
    }

    #[test]
    fn extended_gcd_bezout_and_mod_inverse() {
        for (a, b) in [(240i128, 46i128), (17, 3120), (101, 100), (0, 15)] {
            let (g, x, y) = extended_gcd(a, b);
            assert_eq!(a * x + b * y, g);
        }
        let inv = mod_inverse(17, 3120).expect("17 và 3120 nguyên tố cùng nhau");
        assert_eq!(inv, 2753);
        assert_eq!((17u128 * u128::from(inv)) % 3120, 1);

        assert!(matches!(
            mod_inverse(6, 12),
            Err(AlgoError::NoModularInverse { a: 6, modulo: 12 })
        ));
    }

    #[test]
    fn rsa_mini_roundtrip_via_mod_inverse_and_mod_pow() {
        let primes = sieve_primes(100);
        assert_eq!(&primes[..8], &[2, 3, 5, 7, 11, 13, 17, 19]);
        let (p, q) = (61u64, 53u64);
        assert!(is_prime_u64(p) && is_prime_u64(q));
        let n = p * q; // 3233
        let phi = (p - 1) * (q - 1); // 3120
        let e = 17u64;
        let d = mod_inverse(e, phi).unwrap();
        let msg = 65u64;
        let cipher = mod_pow_checked(msg, e, n).unwrap();
        let plain = mod_pow_checked(cipher, d, n).unwrap();
        assert_eq!(plain, msg);
    }

    #[test]
    fn mod_pow_bounds_and_large_exponent() {
        assert_eq!(mod_pow(2, 10, 1000), 24);
        assert_eq!(mod_pow(3, 0, 7), 1);
        assert_eq!(mod_pow(99, 5, 1), 0);
        assert_eq!(mod_pow(7, 256, 13), 9);
        assert_eq!(
            mod_pow(123_456_789, 987_654_321, 1_000_000_007),
            652_541_198
        );
        assert!(matches!(
            mod_pow_checked(2, 3, 0),
            Err(AlgoError::InvalidInput(_))
        ));
    }

    #[test]
    fn miller_rabin_rejects_carmichael_and_matches_sieve() {
        let sieved = sieve_primes(500);
        for x in 0..=500usize {
            assert_eq!(is_prime_u64(x as u64), sieved.contains(&x));
        }
        // Các số Carmichael đánh lừa phép thử Fermat nhưng phải bị Miller-Rabin loại bỏ
        for carmichael in [561u64, 1105, 1729, 2465, 2821, 6601, 341_550_071_728_321] {
            assert!(
                !is_prime_u64(carmichael),
                "{carmichael} là hợp số Carmichael"
            );
        }
        assert!(is_prime_u64(2_147_483_647)); // M31 = 2^31 - 1
        assert!(is_prime_u64(18_446_744_073_709_551_557)); // số nguyên tố lớn nhất trong u64
    }

    // ── 5. String Matching ──────────────────────────────────────────────────

    #[test]
    fn kmp_prefix_table_and_search_cases() {
        assert_eq!(kmp_prefix_table("ababc"), vec![0, 0, 1, 2, 0]);
        assert_eq!(kmp_search("ababcababd", "ab"), vec![0, 2, 5, 7]);
        assert_eq!(kmp_search("aaaa", "aa"), vec![0, 1, 2]);
        assert_eq!(kmp_search("abc", ""), Vec::<usize>::new());
        assert_eq!(kmp_search("ab", "abc"), Vec::<usize>::new());
        assert_eq!(kmp_search("abc", "abc"), vec![0]);
    }

    #[test]
    fn rabin_karp_agrees_with_kmp_including_utf8() {
        for (text, pat) in [
            ("ababcababd", "ab"),
            ("aabaabaab", "aab"),
            ("banana", "a"),
            ("hello world", "xyz"),
            ("xin chào Việt Nam, chào Rust", "chào"),
        ] {
            assert_eq!(kmp_search(text, pat), rabin_karp_search(text, pat));
        }
    }

    // ── 6. Fenwick Tree ─────────────────────────────────────────────────────

    #[test]
    fn fenwick_from_slice_matches_incremental_updates() {
        let data = [3, 1, 4, 1, 5, 9, 2, 6];
        let ft_fast = FenwickTree::from_slice(&data).unwrap();
        let mut ft_slow = FenwickTree::new(data.len());
        for (idx, &val) in data.iter().enumerate() {
            ft_slow.try_update(idx + 1, val).unwrap();
        }
        assert_eq!(ft_fast, ft_slow);
        assert_eq!(ft_fast.range_sum(3, 6), 4 + 1 + 5 + 9);
        assert_eq!(ft_fast.try_range_sum(3, 6), Ok(19));
    }

    #[test]
    fn fenwick_bounds_zero_index_and_overflow_safety() {
        let mut ft = FenwickTree::new(4);
        ft.update(0, 999); // KHÔNG treo vòng lặp vô hạn
        ft.update(10, 999); // KHÔNG panic ngoài biên
        assert_eq!(ft.prefix_sum(4), 0);

        assert!(matches!(
            ft.try_update(0, 1),
            Err(AlgoError::InvalidInput(_))
        ));
        assert!(matches!(
            ft.try_update(5, 1),
            Err(AlgoError::InvalidInput(_))
        ));
        assert!(matches!(
            ft.try_prefix_sum(5),
            Err(AlgoError::InvalidInput(_))
        ));
        assert!(matches!(
            ft.try_range_sum(3, 2),
            Err(AlgoError::InvalidInput(_))
        ));

        ft.try_update(1, i64::MAX).unwrap();
        assert!(matches!(ft.try_update(1, 1), Err(AlgoError::Overflow(_))));
    }

    #[test]
    fn fenwick_lower_bound_finds_first_prefix_reaching_target() {
        let ft = FenwickTree::from_slice(&[2, 0, 5, 3, 4]).unwrap();
        // Mảng tổng tiền tố: [2, 2, 7, 10, 14]
        assert_eq!(ft.lower_bound(0), Some(1));
        assert_eq!(ft.lower_bound(1), Some(1));
        assert_eq!(ft.lower_bound(2), Some(1));
        assert_eq!(ft.lower_bound(3), Some(3));
        assert_eq!(ft.lower_bound(7), Some(3));
        assert_eq!(ft.lower_bound(8), Some(4));
        assert_eq!(ft.lower_bound(14), Some(5));
        assert_eq!(ft.lower_bound(15), None);
    }

    #[test]
    fn fenwick_negative_delta_and_empty_tree() {
        let mut ft = FenwickTree::new(3);
        ft.try_update(1, 10).unwrap();
        ft.try_update(2, 20).unwrap();
        ft.try_update(3, 30).unwrap();
        ft.try_update(2, -5).unwrap();
        assert_eq!(ft.prefix_sum(3), 55);
        assert_eq!(ft.range_sum(2, 3), 45);

        let empty = FenwickTree::new(0);
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.lower_bound(1), None);
        assert_eq!(empty.range_sum(1, 1), 0);
    }

    #[test]
    fn sieve_primes_boundaries_and_known_counts() {
        assert!(sieve_primes(0).is_empty());
        assert!(sieve_primes(1).is_empty());
        assert_eq!(sieve_primes(2), vec![2]);
        assert_eq!(sieve_primes(1000).len(), 168);
    }

    #[test]
    fn fractional_knapsack_rejects_bad_inputs() {
        assert!(matches!(
            fractional_knapsack(&[1.0], &[1.0, 2.0], 5.0),
            Err(AlgoError::LengthMismatch { .. })
        ));
        assert!(matches!(
            fractional_knapsack(&[1.0], &[10.0], -1.0),
            Err(AlgoError::InvalidInput(_))
        ));
        assert!(matches!(
            fractional_knapsack(&[0.0], &[10.0], 5.0),
            Err(AlgoError::InvalidInput(_))
        ));
        assert!(matches!(
            fractional_knapsack(&[1.0], &[f64::NAN], 5.0),
            Err(AlgoError::InvalidInput(_))
        ));
    }

    #[test]
    fn knapsack_plan_overflow_and_empty_case() {
        let empty = knapsack_01_plan(&[], &[], 10).unwrap();
        assert_eq!(empty.max_value, 0);
        assert_eq!(empty.total_weight, 0);
        assert!(empty.chosen_indices.is_empty());

        let err = knapsack_01_plan(&[1, 1], &[u64::MAX, 1], 2).unwrap_err();
        assert!(matches!(err, AlgoError::Overflow(_)));
    }

    #[test]
    fn error_display_and_std_error_impl() {
        let e: Box<dyn std::error::Error> =
            Box::new(AlgoError::NoModularInverse { a: 4, modulo: 8 });
        assert!(e.to_string().contains("nghịch đảo"));
        let e2 = AlgoError::BudgetExceeded {
            requested: 20,
            limit: 16,
        };
        assert!(e2.to_string().contains("20"));
    }
}
