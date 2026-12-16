#![forbid(unsafe_code)]
//! Chương 84 — Giao dịch định lượng & Arbitrage thống kê bằng Rust: hồi quy
//! tuyến tính, tương quan, kiểm định đồng liên kết, lọc Kalman cho tỉ lệ phòng
//! hộ động, danh mục trung bình–phương sai, và các thước đo rủi ro đuôi.
//!
//! Chương cuối chuyển giáo trình *learn* của OpenAlgo sang Rust
//! (Quantitative Trading + Statistical Arbitrage + Risk Management).
//!
//! Thông điệp xuyên suốt: **thống kê trên dữ liệu tài chính rất dễ nói dối**.
//! Tương quan cao không có nghĩa quan hệ bền; kết quả đẹp trong mẫu không có
//! nghĩa chiến lược tốt. Mỗi công cụ ở đây đều đi kèm cách nó phản bội bạn.
//!
//! ⚠️ Tài liệu KỸ THUẬT, không phải lời khuyên đầu tư.

// ============================================================================
// 1. THỐNG KÊ NỀN
// ============================================================================

pub fn mean(x: &[f64]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    x.iter().sum::<f64>() / x.len() as f64
}

/// Phương sai MẪU (chia n−1). Dùng n−1 vì ta ước lượng trung bình từ chính
/// dữ liệu, nên mất một bậc tự do — chia n sẽ cho ước lượng thiên lệch thấp.
pub fn variance(x: &[f64]) -> f64 {
    if x.len() < 2 {
        return 0.0;
    }
    let m = mean(x);
    x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() - 1) as f64
}

pub fn stddev(x: &[f64]) -> f64 {
    variance(x).sqrt()
}

pub fn covariance(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 2 {
        return 0.0;
    }
    let (mx, my) = (mean(&x[..n]), mean(&y[..n]));
    x[..n]
        .iter()
        .zip(y[..n].iter())
        .map(|(a, b)| (a - mx) * (b - my))
        .sum::<f64>()
        / (n - 1) as f64
}

/// Hệ số tương quan Pearson, luôn nằm trong [−1, 1].
pub fn correlation(x: &[f64], y: &[f64]) -> Option<f64> {
    let n = x.len().min(y.len());
    let (sx, sy) = (stddev(&x[..n]), stddev(&y[..n]));
    if sx < 1e-12 || sy < 1e-12 {
        return None;
    }
    Some((covariance(x, y) / (sx * sy)).clamp(-1.0, 1.0))
}

// ============================================================================
// 2. HỒI QUY TUYẾN TÍNH
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegressionResult {
    /// Hệ số góc — trong tài chính gọi là beta, hay TỈ LỆ PHÒNG HỘ.
    pub beta: f64,
    /// Hệ số chặn — phần lợi suất không giải thích được bằng biến kia.
    pub alpha: f64,
    /// Tỉ lệ phương sai được giải thích, trong [0, 1].
    pub r_squared: f64,
    /// Độ lệch chuẩn của phần dư.
    pub residual_std: f64,
    pub num_obs: usize,
}

/// Hồi quy bình phương tối thiểu: y = alpha + beta·x + nhiễu.
pub fn regression(x: &[f64], y: &[f64]) -> Option<RegressionResult> {
    let n = x.len().min(y.len());
    if n < 3 {
        return None;
    }
    let vx = variance(&x[..n]);
    if vx < 1e-12 {
        return None;
    } // x không đổi thì không có hệ số góc

    let beta = covariance(&x[..n], &y[..n]) / vx;
    let alpha = mean(&y[..n]) - beta * mean(&x[..n]);
    let resid: Vec<f64> = (0..n).map(|i| y[i] - (alpha + beta * x[i])).collect();
    let vy = variance(&y[..n]);
    let r2 = if vy < 1e-12 {
        0.0
    } else {
        (1.0 - variance(&resid) / vy).clamp(0.0, 1.0)
    };
    Some(RegressionResult {
        beta,
        alpha,
        r_squared: r2,
        residual_std: stddev(&resid),
        num_obs: n,
    })
}

/// Phần dư của hồi quy — chính là CHÊNH LỆCH mà arbitrage cặp giao dịch.
pub fn residuals(x: &[f64], y: &[f64], result: &RegressionResult) -> Vec<f64> {
    let n = x.len().min(y.len());
    (0..n)
        .map(|i| y[i] - (result.alpha + result.beta * x[i]))
        .collect()
}

// ============================================================================
// 3. KIỂM ĐỊNH ĐỒNG LIÊN KẾT
// ============================================================================
// Hai chuỗi giá có thể tương quan cao mà KHÔNG đồng liên kết: chúng cùng đi
// lên nhưng chênh lệch giữa chúng ngày càng giãn. Giao dịch cặp trên quan hệ
// như vậy là thua chắc.
//
// Đồng liên kết nghĩa là chênh lệch QUAY VỀ trung bình. Ta kiểm bằng thống kê
// kiểu Dickey–Fuller: hồi quy Δe theo e; hệ số góc âm rõ rệt nghĩa là chênh
// lệch bị kéo về 0.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CointegrationResult {
    /// Hệ số kéo về. Càng âm càng quay về trung bình nhanh.
    pub reversion_coef: f64,
    /// Nửa chu kỳ: bao nhiêu bước để chênh lệch co lại một nửa.
    pub half_life: f64,
    pub has_cointegration: bool,
}

pub fn cointegration_test(spread: &[f64], threshold: f64) -> Option<CointegrationResult> {
    if spread.len() < 20 {
        return None;
    }
    let e: Vec<f64> = spread[..spread.len() - 1].to_vec();
    let de: Vec<f64> = spread.windows(2).map(|w| w[1] - w[0]).collect();
    let reg = regression(&e, &de)?;
    let lambda = reg.beta;
    // Chênh lệch co lại theo e^(λt); nửa chu kỳ là khi e^(λt) = 1/2
    let half = if lambda < -1e-12 {
        (0.5f64).ln() / lambda
    } else {
        f64::INFINITY
    };
    Some(CointegrationResult {
        reversion_coef: lambda,
        half_life: half,
        has_cointegration: lambda < threshold,
    })
}

// ============================================================================
// 4. LỌC KALMAN CHO TỈ LỆ PHÒNG HỘ ĐỘNG
// ============================================================================
// Hồi quy cho MỘT beta cố định cho cả giai đoạn. Nhưng quan hệ giữa hai mã
// trôi theo thời gian. Lọc Kalman cập nhật beta sau MỖI quan sát, cân bằng
// giữa "tin dữ liệu mới" và "tin ước lượng cũ".

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KalmanFilter {
    /// Ước lượng beta hiện tại.
    pub beta: f64,
    /// Độ bất định của ước lượng. Càng lớn càng sẵn sàng đổi ý.
    pub estimated_variance: f64,
    /// Mức trôi của beta giữa hai bước (nhiễu quá trình).
    pub process_noise: f64,
    /// Mức nhiễu của quan sát. Càng lớn càng ít tin dữ liệu mới.
    pub observation_noise: f64,
    pub num_steps: usize,
}

impl KalmanFilter {
    pub fn new(initial_beta: f64, process_noise: f64, observation_noise: f64) -> Self {
        KalmanFilter {
            beta: initial_beta,
            estimated_variance: 1.0,
            process_noise,
            observation_noise,
            num_steps: 0,
        }
    }

    /// Cập nhật với một cặp quan sát (x, y). Trả về sai số dự báo — chính là
    /// tín hiệu giao dịch: y lệch bao nhiêu so với mức beta·x dự đoán.
    pub fn update(&mut self, x: f64, y: f64) -> f64 {
        // Dự đoán: beta không đổi, nhưng độ bất định lớn thêm
        let p_prior = self.estimated_variance + self.process_noise;
        // Sai số dự báo
        let error = y - self.beta * x;
        // Độ lợi Kalman: dữ liệu mới càng đáng tin thì càng gần 1
        let s = x * x * p_prior + self.observation_noise;
        let k = if s.abs() < 1e-12 {
            0.0
        } else {
            p_prior * x / s
        };
        self.beta += k * error;
        self.estimated_variance = (1.0 - k * x) * p_prior;
        self.num_steps += 1;
        error
    }
}

// ============================================================================
// 5. DANH MỤC TRUNG BÌNH – PHƯƠNG SAI
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PortfolioStats {
    pub expected_return: f64,
    pub stddev: f64,
    /// Lợi suất trên mỗi đơn vị rủi ro.
    pub sharpe_ratio: f64,
}

/// Rủi ro của danh mục KHÔNG phải trung bình rủi ro các thành phần — nó phụ
/// thuộc tương quan. Đây là toàn bộ ý nghĩa của đa dạng hoá, và là "bữa trưa
/// miễn phí" duy nhất trong tài chính.
pub fn portfolio_stats(
    returns: &[Vec<f64>],
    weight: &[f64],
    risk_free: f64,
) -> Option<PortfolioStats> {
    let n = returns.len();
    if n == 0 || weight.len() != n {
        return None;
    }
    let exp_return: f64 = (0..n).map(|i| weight[i] * mean(&returns[i])).sum();

    // Phương sai danh mục = Σᵢ Σⱼ wᵢ wⱼ Cov(i, j)
    let mut var = 0.0;
    for i in 0..n {
        for j in 0..n {
            var += weight[i] * weight[j] * covariance(&returns[i], &returns[j]);
        }
    }
    let sd = var.max(0.0).sqrt();
    Some(PortfolioStats {
        expected_return: exp_return,
        stddev: sd,
        sharpe_ratio: if sd < 1e-12 {
            0.0
        } else {
            (exp_return - risk_free) / sd
        },
    })
}

// ============================================================================
// 6. RỦI RO ĐUÔI
// ============================================================================

/// Giá trị chịu rủi ro theo phân vị lịch sử: mức lỗ mà `(1−p)` phần trăm số
/// phiên KHÔNG vượt qua. Trả về số DƯƠNG biểu thị mức lỗ.
///
/// Khuyết điểm chí mạng: nó nói "bạn sẽ không lỗ quá X trong 95% thời gian",
/// nhưng KHÔNG nói gì về 5% còn lại. Mà 5% đó mới là chỗ phá sản.
pub fn value_at_risk(returns: &[f64], confidence: f64) -> Option<f64> {
    if returns.is_empty() || !(0.0..1.0).contains(&confidence) {
        return None;
    }
    let mut s = returns.to_vec();
    s.sort_by(f64::total_cmp);
    let i = (((1.0 - confidence) * s.len() as f64).floor() as usize).min(s.len() - 1);
    Some(-s[i])
}

/// Thiếu hụt kỳ vọng: lỗ TRUNG BÌNH trong những phiên tệ nhất.
/// Đây là câu trả lời cho câu hỏi mà VaR né tránh: "khi vượt ngưỡng thì tệ
/// tới mức nào?" Nó luôn ≥ VaR, và là thước đo mà quy định hiện đại dùng.
pub fn expected_shortfall(returns: &[f64], confidence: f64) -> Option<f64> {
    if returns.is_empty() || !(0.0..1.0).contains(&confidence) {
        return None;
    }
    let mut s = returns.to_vec();
    s.sort_by(f64::total_cmp);
    let k = (((1.0 - confidence) * s.len() as f64).ceil() as usize).clamp(1, s.len());
    Some(-mean(&s[..k]))
}

// ============================================================================
// 7. KIỂM ĐỊNH TIẾN — chống khớp quá mức
// ============================================================================
// Tối ưu tham số trên toàn bộ dữ liệu rồi khoe kết quả là tự lừa mình. Kiểm
// định tiến chia dữ liệu thành nhiều đoạn: chọn tham số trên đoạn TRONG MẪU,
// rồi chấm điểm trên đoạn NGOÀI MẪU ngay sau đó — mô phỏng đúng cách ta thật
// sự giao dịch: chỉ biết quá khứ.

#[derive(Debug, Clone, PartialEq)]
pub struct TestSegment {
    pub chosen_param: usize,
    pub in_sample_score: f64,
    pub out_of_sample_score: f64,
}

#[derive(Debug, PartialEq)]
pub struct WalkForwardResult {
    pub segments: Vec<TestSegment>,
    pub in_sample_mean: f64,
    pub out_of_sample_mean: f64,
    /// Mức tụt điểm khi ra ngoài mẫu. Tụt nhiều = đã khớp vào nhiễu.
    pub degradation: f64,
}

/// `score(param, from, to)` chấm điểm một tham số trên đoạn `[from, to)`.
pub fn walk_forward<F>(
    total_len: usize,
    in_sample_len: usize,
    out_of_sample_len: usize,
    all_params: &[usize],
    mut score: F,
) -> WalkForwardResult
where
    F: FnMut(usize, usize, usize) -> f64,
{
    let mut segments = Vec::new();
    if all_params.is_empty() || out_of_sample_len == 0 {
        return WalkForwardResult {
            segments,
            in_sample_mean: 0.0,
            out_of_sample_mean: 0.0,
            degradation: 0.0,
        };
    }
    let mut start = 0usize;
    while start + in_sample_len + out_of_sample_len <= total_len {
        let in_end = start + in_sample_len;
        let out_end = in_end + out_of_sample_len;
        // Chọn tham số CHỈ dựa trên đoạn trong mẫu
        let (best, in_score) = all_params
            .iter()
            .map(|&p| (p, score(p, start, in_end)))
            .fold(
                (all_params[0], f64::MIN),
                |a, b| if b.1 > a.1 { b } else { a },
            );
        // Rồi chấm nó trên đoạn ngoài mẫu ngay sau
        let out_score = score(best, in_end, out_end);
        segments.push(TestSegment {
            chosen_param: best,
            in_sample_score: in_score,
            out_of_sample_score: out_score,
        });
        start += out_of_sample_len;
    }
    let avg_in = mean(
        &segments
            .iter()
            .map(|d| d.in_sample_score)
            .collect::<Vec<_>>(),
    );
    let avg_out = mean(
        &segments
            .iter()
            .map(|d| d.out_of_sample_score)
            .collect::<Vec<_>>(),
    );
    WalkForwardResult {
        segments,
        in_sample_mean: avg_in,
        out_of_sample_mean: avg_out,
        degradation: avg_in - avg_out,
    }
}

/// Nhiễu tất định trải đều trong [−1, 1), băm từ (đoạn, tham số).
/// Dùng splitmix64 thay vì số học modulo thô: modulo thô làm các giá trị co
/// cụm, và khi đó "chọn tối đa" không còn thật sự khớp vào nhiễu nữa.
pub fn deterministic_noise(segment: usize, param: usize) -> f64 {
    let mut z = (segment as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((param as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f64 / 8_388_608.0) - 1.0
}

// ============================================================================
// 8. SINH DỮ LIỆU TẤT ĐỊNH
// ============================================================================

/// Hai chuỗi ĐỒNG LIÊN KẾT: cùng theo một nhân tố chung, chênh lệch quay về 0.
pub fn gen_cointegrated_pair(n: usize, seed: u64, beta: f64) -> (Vec<f64>, Vec<f64>) {
    let mut s = seed;
    let mut common = 100.0f64;
    let mut spread = 0.0f64;
    let (mut a, mut b) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for _ in 0..n {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let e1 = ((s >> 33) % 201) as f64 / 100.0 - 1.0;
        let e2 = ((s >> 45) % 201) as f64 / 100.0 - 1.0;
        common += e1 * 0.5;
        // Chênh lệch quay về trung bình: kéo 20% về 0 mỗi bước
        spread = spread * 0.8 + e2 * 0.5;
        a.push(common);
        b.push(beta * common + spread);
    }
    (a, b)
}

/// Hai chuỗi tương quan cao nhưng KHÔNG đồng liên kết: cả hai cùng đi lên,
/// nhưng chênh lệch tự nó cũng là bước ngẫu nhiên và giãn mãi.
pub fn gen_correlated_only_pair(n: usize, seed: u64) -> (Vec<f64>, Vec<f64>) {
    let mut s = seed;
    let mut common = 100.0f64;
    let mut drift = 0.0f64;
    let (mut a, mut b) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for _ in 0..n {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let e1 = ((s >> 33) % 201) as f64 / 100.0 - 1.0;
        let e2 = ((s >> 45) % 201) as f64 / 100.0 - 1.0;
        common += e1 * 0.5;
        drift += e2 * 0.3; // KHÔNG có lực kéo về — nó đi lang thang mãi
        a.push(common);
        b.push(common + drift);
    }
    (a, b)
}

pub fn gen_returns(n: usize, seed: u64, scale: f64, expectation: f64) -> Vec<f64> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            // Tổng 3 biến đều → xấp xỉ phân phối chuẩn (định lý giới hạn trung tâm)
            let u: f64 = (0..3)
                .map(|k| ((s >> (20 + k * 12)) % 1000) as f64 / 1000.0)
                .sum();
            expectation + (u - 1.5) * scale
        })
        .collect()
}

fn main() {
    println!("═══════════════════════════════════════════════════════════");
    println!("   GIAO DỊCH ĐỊNH LƯỢNG & ARBITRAGE THỐNG KÊ (OpenAlgo)     ");
    println!("═══════════════════════════════════════════════════════════");

    println!("\n1. HỒI QUY & TỈ LỆ PHÒNG HỘ");
    let (a, b) = gen_cointegrated_pair(1_000, 2024, 1.5);
    let reg = regression(&a, &b).unwrap();
    println!(
        "   beta {:.4} (đúng phải là 1.5) · alpha {:.4} · R² {:.4} · σ_e {:.4} (n={})",
        reg.beta, reg.alpha, reg.r_squared, reg.residual_std, reg.num_obs
    );
    println!("   Tương quan: {:.4}", correlation(&a, &b).unwrap());
    println!("   → beta chính là số lượng mã B cần bán khi mua 1 mã A để trung hoà.");

    println!("\n2. TƯƠNG QUAN CAO KHÔNG BẰNG ĐỒNG LIÊN KẾT");
    let (c, d) = gen_correlated_only_pair(1_000, 7);
    println!(
        "   {:<24} {:>12} {:>16} {:>14} {:>12}",
        "cặp", "tương quan", "hệ số kéo về", "nửa chu kỳ", "đồng liên kết"
    );
    for (name, x, y) in [
        ("đồng liên kết thật", &a, &b),
        ("chỉ tương quan cao", &c, &d),
    ] {
        let h = regression(x, y).unwrap();
        let e = residuals(x, y, &h);
        let coint = cointegration_test(&e, -0.05).unwrap();
        println!(
            "   {:<24} {:>12.4} {:>16.4} {:>14.1} {:>12}",
            name,
            correlation(x, y).unwrap(),
            coint.reversion_coef,
            coint.half_life,
            if coint.has_cointegration {
                "có"
            } else {
                "không"
            }
        );
    }
    println!("   → CẢ HAI đều tương quan rất cao. Nhưng chỉ cặp đầu có chênh lệch");
    println!("     quay về trung bình. Giao dịch cặp thứ hai là thua chắc.");

    println!("\n3. LỌC KALMAN — ước lượng beta trực tuyến, từng quan sát một");
    let mut kf = KalmanFilter::new(1.0, 1e-5, 1.0);
    println!(
        "   (khởi tạo Q={:.0e}, R={:.1})",
        kf.process_noise, kf.observation_noise
    );
    println!(
        "   {:>10} {:>16} {:>16}",
        "bước", "beta ước lượng", "phương sai P"
    );
    for (i, (&x, &y)) in a.iter().zip(b.iter()).enumerate() {
        kf.update(x, y);
        if [0usize, 10, 50, 200, 999].contains(&i) {
            println!(
                "   {:>10} {:>16.4} {:>16.6}",
                i, kf.beta, kf.estimated_variance
            );
        }
    }
    println!(
        "   → Sau {} bước, xuất phát từ 1.0 và tự tìm về {:.3} mà không cần biết trước.",
        kf.num_steps, kf.beta
    );

    println!("\n4. ĐA DẠNG HOÁ — bữa trưa miễn phí duy nhất");
    let ls_a = gen_returns(1_000, 1, 0.02, 0.0005);
    let ls_b = gen_returns(1_000, 999, 0.02, 0.0005);
    let single = portfolio_stats(std::slice::from_ref(&ls_a), &[1.0], 0.0).unwrap();
    let two_assets = portfolio_stats(&[ls_a.clone(), ls_b.clone()], &[0.5, 0.5], 0.0).unwrap();
    println!(
        "   Chỉ mã A    : lợi suất {:.5} · rủi ro {:.5} · Sharpe {:.3}",
        single.expected_return, single.stddev, single.sharpe_ratio
    );
    println!(
        "   Nửa A nửa B : lợi suất {:.5} · rủi ro {:.5} · Sharpe {:.3}",
        two_assets.expected_return, two_assets.stddev, two_assets.sharpe_ratio
    );
    println!(
        "   → Hai mã có CÙNG lợi suất kỳ vọng (chênh lệch trên chỉ là nhiễu mẫu),\n     nhưng rủi ro giảm {:.0}%.",
        (1.0 - two_assets.stddev / single.stddev) * 100.0
    );
    println!("     Đó là vì hai mã không tương quan hoàn toàn.");

    println!("\n5. RỦI RO ĐUÔI");
    let ls = gen_returns(5_000, 42, 0.02, 0.0003);
    println!(
        "   {:>14} {:>14} {:>22}",
        "mức tin cậy", "VaR", "thiếu hụt kỳ vọng"
    );
    for conf in [0.90f64, 0.95, 0.99] {
        println!(
            "   {:>13.0}% {:>14.5} {:>22.5}",
            conf * 100.0,
            value_at_risk(&ls, conf).unwrap(),
            expected_shortfall(&ls, conf).unwrap()
        );
    }
    println!("   → Thiếu hụt kỳ vọng LUÔN lớn hơn VaR. VaR nói \"95% thời gian bạn");
    println!("     không lỗ quá X\"; nó im lặng về 5% còn lại — mà đó mới là chỗ chết.");

    println!("\n6. KIỂM ĐỊNH TIẾN — phát hiện khớp quá mức");
    // Hàm chấm điểm giả: có một tham số "thật sự tốt" (20) cộng nhiễu phụ
    // thuộc đoạn dữ liệu. Tối ưu trên nhiễu chính là khớp quá mức.
    let score = |p: usize, from: usize, _to: usize| -> f64 {
        let base = if p == 20 { 1.0 } else { 0.3 };
        base + deterministic_noise(from, p) * 0.8
    };
    let result = walk_forward(1_000, 200, 100, &[5, 10, 20, 50, 100], score);
    println!(
        "   {:>8} {:>16} {:>18} {:>18}",
        "đoạn", "tham số chọn", "điểm trong mẫu", "điểm ngoài mẫu"
    );
    for (i, d) in result.segments.iter().enumerate() {
        println!(
            "   {:>8} {:>16} {:>18.3} {:>18.3}",
            i + 1,
            d.chosen_param,
            d.in_sample_score,
            d.out_of_sample_score
        );
    }
    println!(
        "   Trung bình trong mẫu {:.3} · ngoài mẫu {:.3} · SỤT {:.3}",
        result.in_sample_mean, result.out_of_sample_mean, result.degradation
    );
    println!("   → TRUNG BÌNH, điểm trong mẫu đẹp hơn, vì ta ĐÃ CHỌN tham số cho nó.");
    println!("     Chỉ điểm ngoài mẫu mới là con số đáng tin.");

    println!("\n═══════════════════════════════════════════════════════════");
    println!("   THỐNG KÊ TÀI CHÍNH DỄ NÓI DỐI. LUÔN HỎI: CÒN NGOÀI MẪU?  ");
    println!("═══════════════════════════════════════════════════════════");
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---------- Thống kê nền ----------
    #[test]
    fn basic_stats_are_correct() {
        let x = vec![2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        assert!((mean(&x) - 5.0).abs() < 1e-12);
        // Phương sai MẪU (chia n−1) của dãy này là 32/7
        assert!((variance(&x) - 32.0 / 7.0).abs() < 1e-12);
        assert!((stddev(&x) - (32.0f64 / 7.0).sqrt()).abs() < 1e-12);
    }

    #[test]
    fn stats_on_too_little_data_do_not_panic() {
        assert_eq!(mean(&[]), 0.0);
        assert_eq!(variance(&[]), 0.0);
        assert_eq!(
            variance(&[5.0]),
            0.0,
            "một điểm thì không có phương sai mẫu"
        );
        assert_eq!(covariance(&[1.0], &[2.0]), 0.0);
    }

    #[test]
    fn correlation_is_one_for_a_perfect_linear_relation() {
        let x: Vec<f64> = (1..=100).map(|i| i as f64).collect();
        let rising: Vec<f64> = x.iter().map(|v| 3.0 * v + 7.0).collect();
        let falling: Vec<f64> = x.iter().map(|v| -2.0 * v + 5.0).collect();
        assert!((correlation(&x, &rising).unwrap() - 1.0).abs() < 1e-9);
        assert!((correlation(&x, &falling).unwrap() + 1.0).abs() < 1e-9);
    }

    #[test]
    fn correlation_stays_within_minus_one_and_one() {
        for seed in [1u64, 42, 2024] {
            let a = gen_returns(500, seed, 0.02, 0.0);
            let b = gen_returns(500, seed + 1000, 0.02, 0.0);
            let r = correlation(&a, &b).unwrap();
            assert!(
                (-1.0..=1.0).contains(&r),
                "tương quan {} ra ngoài khoảng",
                r
            );
        }
    }

    #[test]
    fn a_constant_series_has_undefined_correlation() {
        let flat = vec![5.0; 100];
        let x: Vec<f64> = (1..=100).map(|i| i as f64).collect();
        assert_eq!(
            correlation(&flat, &x),
            None,
            "không chia cho độ lệch bằng 0"
        );
    }

    // ---------- Hồi quy ----------
    #[test]
    fn regression_recovers_the_coefficients_without_noise() {
        let x: Vec<f64> = (1..=100).map(|i| i as f64).collect();
        let y: Vec<f64> = x.iter().map(|v| 2.5 * v + 10.0).collect();
        let h = regression(&x, &y).unwrap();
        assert!((h.beta - 2.5).abs() < 1e-9);
        assert!((h.alpha - 10.0).abs() < 1e-9);
        assert!((h.r_squared - 1.0).abs() < 1e-9, "khớp hoàn hảo → R² = 1");
        assert!(h.residual_std < 1e-9);
    }

    #[test]
    fn r_squared_stays_within_zero_and_one() {
        for seed in [1u64, 7, 42, 2024] {
            let (a, b) = gen_cointegrated_pair(500, seed, 1.5);
            let h = regression(&a, &b).unwrap();
            assert!((0.0..=1.0).contains(&h.r_squared));
        }
    }

    #[test]
    fn regression_returns_none_on_degenerate_input() {
        assert_eq!(
            regression(&[1.0, 2.0], &[1.0, 2.0]),
            None,
            "cần ít nhất 3 điểm"
        );
        assert_eq!(
            regression(&[5.0; 10], &[1.0; 10]),
            None,
            "x không đổi thì vô nghĩa"
        );
    }

    #[test]
    fn residuals_have_zero_mean() {
        // Tính chất toán học của bình phương tối thiểu. Nếu không đúng thì
        // hồi quy đã cài sai.
        let (a, b) = gen_cointegrated_pair(500, 11, 1.5);
        let h = regression(&a, &b).unwrap();
        let e = residuals(&a, &b, &h);
        assert!(mean(&e).abs() < 1e-9, "trung bình phần dư {:.2e}", mean(&e));
    }

    #[test]
    fn residuals_are_uncorrelated_with_the_regressor() {
        // Tính chất thứ hai: phần dư trực giao với biến giải thích. Nếu còn
        // tương quan thì vẫn còn thông tin chưa khai thác hết.
        let (a, b) = gen_cointegrated_pair(500, 13, 1.5);
        let h = regression(&a, &b).unwrap();
        let e = residuals(&a, &b, &h);
        let r = correlation(&a, &e).unwrap();
        assert!(r.abs() < 1e-9, "phần dư còn tương quan {:.2e} với x", r);
    }

    // ---------- Đồng liên kết ----------
    #[test]
    fn identifies_the_cointegrated_pair() {
        let (a, b) = gen_cointegrated_pair(1_000, 2024, 1.5);
        let h = regression(&a, &b).unwrap();
        let e = residuals(&a, &b, &h);
        let k = cointegration_test(&e, -0.05).unwrap();
        assert!(
            k.has_cointegration,
            "hệ số kéo về {:.4} phải đủ âm",
            k.reversion_coef
        );
        assert!(k.reversion_coef < 0.0);
        assert!(
            k.half_life.is_finite() && k.half_life > 0.0,
            "nửa chu kỳ {:.2} phải hữu hạn và dương",
            k.half_life
        );
    }

    #[test]
    fn rejects_a_merely_correlated_pair() {
        // BÀI HỌC TRUNG TÂM: tương quan gần 1 nhưng chênh lệch giãn mãi.
        let (c, d) = gen_correlated_only_pair(1_000, 7);
        let r = correlation(&c, &d).unwrap();
        assert!(r > 0.8, "hai chuỗi này TƯƠNG QUAN rất cao: {:.3}", r);
        let h = regression(&c, &d).unwrap();
        let e = residuals(&c, &d, &h);
        let k = cointegration_test(&e, -0.05).unwrap();
        assert!(
            !k.has_cointegration,
            "nhưng KHÔNG đồng liên kết: hệ số kéo về chỉ {:.4}",
            k.reversion_coef
        );
    }

    #[test]
    fn stronger_reversion_means_a_shorter_half_life() {
        let gen_spread = |coef: f64| -> Vec<f64> {
            let mut s = 7u64;
            let mut e = 10.0f64;
            let mut v = Vec::new();
            for _ in 0..500 {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
                let n = ((s >> 33) % 101) as f64 / 100.0 - 0.5;
                e = e * coef + n;
                v.push(e);
            }
            v
        };
        let a = cointegration_test(&gen_spread(0.5), -0.05).unwrap();
        let b = cointegration_test(&gen_spread(0.95), -0.05).unwrap();
        assert!(
            a.half_life < b.half_life,
            "kéo mạnh nửa chu kỳ {:.2} phải ngắn hơn kéo yếu {:.2}",
            a.half_life,
            b.half_life
        );
    }

    #[test]
    fn too_short_a_series_cannot_be_tested() {
        assert_eq!(cointegration_test(&[1.0; 10], -0.05), None);
    }

    // ---------- Kalman ----------
    #[test]
    fn kalman_converges_to_the_true_beta() {
        let true_beta = 1.5;
        let (a, b) = gen_cointegrated_pair(2_000, 2024, true_beta);
        let mut kf = KalmanFilter::new(1.0, 1e-5, 1.0);
        for (&x, &y) in a.iter().zip(b.iter()) {
            kf.update(x, y);
        }
        assert!(
            (kf.beta - true_beta).abs() < 0.15,
            "Kalman hội tụ về {:.4}, kỳ vọng {:.2}",
            kf.beta,
            true_beta
        );
    }

    #[test]
    fn kalman_uncertainty_falls_with_more_data() {
        let (a, b) = gen_cointegrated_pair(500, 5, 1.5);
        let mut kf = KalmanFilter::new(1.0, 1e-6, 1.0);
        let start = kf.estimated_variance;
        for (&x, &y) in a.iter().zip(b.iter()).take(200) {
            kf.update(x, y);
        }
        assert!(
            kf.estimated_variance < start,
            "càng nhiều dữ liệu thì càng tự tin: {:.2e} so với {:.2e}",
            kf.estimated_variance,
            start
        );
        assert_eq!(kf.num_steps, 200);
    }

    #[test]
    fn kalman_does_not_panic_when_x_is_zero() {
        let mut kf = KalmanFilter::new(1.0, 1e-5, 0.0);
        let e = kf.update(0.0, 5.0);
        assert!(e.is_finite());
        assert!(
            kf.beta.is_finite(),
            "beta phải hữu hạn, không được thành NaN"
        );
    }

    // ---------- Danh mục ----------
    #[test]
    fn diversification_cuts_risk_when_correlation_is_below_one() {
        // "Bữa trưa miễn phí" duy nhất trong tài chính.
        let a = gen_returns(1_000, 1, 0.02, 0.0005);
        let b = gen_returns(1_000, 999, 0.02, 0.0005);
        let single = portfolio_stats(std::slice::from_ref(&a), &[1.0], 0.0).unwrap();
        let two = portfolio_stats(&[a, b], &[0.5, 0.5], 0.0).unwrap();
        assert!(
            two.stddev < single.stddev,
            "rủi ro danh mục {:.6} phải nhỏ hơn một mã {:.6}",
            two.stddev,
            single.stddev
        );
        assert!(
            two.sharpe_ratio > single.sharpe_ratio,
            "và Sharpe phải cao hơn"
        );
    }

    #[test]
    fn identical_assets_give_no_diversification() {
        // Đa dạng hoá giả: bid hai mã y hệt nhau chẳng giảm rủi ro chút nào.
        let a = gen_returns(500, 1, 0.02, 0.0);
        let single = portfolio_stats(std::slice::from_ref(&a), &[1.0], 0.0).unwrap();
        let two = portfolio_stats(&[a.clone(), a], &[0.5, 0.5], 0.0).unwrap();
        assert!(
            (two.stddev - single.stddev).abs() < 1e-9,
            "cùng một mã thì rủi ro không đổi"
        );
    }

    #[test]
    fn a_malformed_portfolio_returns_none() {
        let a = gen_returns(100, 1, 0.02, 0.0);
        assert_eq!(portfolio_stats(&[], &[], 0.0), None);
        assert_eq!(
            portfolio_stats(&[a], &[0.5, 0.5], 0.0),
            None,
            "số trọng số phải khớp số tài sản"
        );
    }

    #[test]
    fn portfolio_variance_is_never_negative() {
        for seed in [1u64, 42, 2024] {
            let a = gen_returns(300, seed, 0.02, 0.0);
            let b = gen_returns(300, seed + 7, 0.03, 0.0);
            let d = portfolio_stats(&[a, b], &[0.7, 0.3], 0.0).unwrap();
            assert!(d.stddev >= 0.0);
        }
    }

    // ---------- Rủi ro đuôi ----------
    #[test]
    fn expected_shortfall_is_never_below_var() {
        // Bất biến toán học: trung bình phần đuôi luôn tệ hơn ngưỡng đuôi.
        for seed in [1u64, 42, 2024] {
            let ls = gen_returns(2_000, seed, 0.02, 0.0);
            for conf in [0.90f64, 0.95, 0.99] {
                let var = value_at_risk(&ls, conf).unwrap();
                let es = expected_shortfall(&ls, conf).unwrap();
                assert!(
                    es >= var - 1e-9,
                    "thiếu hụt {:.6} phải ≥ VaR {:.6} tại {}",
                    es,
                    var,
                    conf
                );
            }
        }
    }

    #[test]
    fn var_grows_with_the_confidence_level() {
        let ls = gen_returns(2_000, 42, 0.02, 0.0);
        let mut prev = f64::MIN;
        for conf in [0.80f64, 0.90, 0.95, 0.99] {
            let v = value_at_risk(&ls, conf).unwrap();
            assert!(v >= prev, "mức tin cậy cao hơn phải cho VaR lớn hơn");
            prev = v;
        }
    }

    #[test]
    fn var_returns_none_on_bad_input() {
        assert_eq!(value_at_risk(&[], 0.95), None);
        assert_eq!(value_at_risk(&[1.0], 1.5), None);
        assert_eq!(expected_shortfall(&[], 0.95), None);
        assert_eq!(expected_shortfall(&[1.0], -0.1), None);
    }

    #[test]
    fn var_of_a_constant_series_is_that_constant() {
        let ls = vec![-0.01; 100];
        assert!((value_at_risk(&ls, 0.95).unwrap() - 0.01).abs() < 1e-12);
        assert!((expected_shortfall(&ls, 0.95).unwrap() - 0.01).abs() < 1e-12);
    }

    // ---------- Kiểm định tiến ----------
    #[test]
    fn walk_forward_splits_into_the_right_number_of_folds() {
        let score = |_p: usize, _from: usize, _to: usize| 1.0;
        let result = walk_forward(1_000, 200, 100, &[5, 10, 20], score);
        // Cửa sổ trượt 100 mỗi bước, cần 300 để đủ một đoạn → 8 đoạn
        assert_eq!(result.segments.len(), 8);
    }

    #[test]
    fn out_of_sample_score_drops_when_overfitting() {
        // Chấm điểm có nhiễu phụ thuộc đoạn: chọn tham số theo nhiễu chính
        // là khớp quá mức, và điểm ngoài mẫu sẽ tụt.
        let score = |p: usize, from: usize, _to: usize| -> f64 {
            let base = if p == 20 { 1.0 } else { 0.3 };
            base + deterministic_noise(from, p) * 0.8
        };
        let result = walk_forward(2_000, 200, 100, &[5, 10, 20, 50, 100], score);
        assert!(
            result.degradation > 0.0,
            "điểm phải TỤT khi ra ngoài mẫu: trong {:.3} ngoài {:.3}",
            result.in_sample_mean,
            result.out_of_sample_mean
        );
    }

    #[test]
    fn without_noise_there_is_no_degradation() {
        // Nếu tham số thật sự tốt (không phải khớp nhiễu), điểm ngoài mẫu
        // bằng điểm trong mẫu.
        let score = |p: usize, _from: usize, _to: usize| if p == 20 { 1.0 } else { 0.3 };
        let result = walk_forward(1_000, 200, 100, &[5, 10, 20, 50], score);
        assert!(
            result.degradation.abs() < 1e-9,
            "sụt {:.6}",
            result.degradation
        );
        assert!(
            result.segments.iter().all(|d| d.chosen_param == 20),
            "phải luôn chọn đúng tham số tốt thật"
        );
    }

    #[test]
    fn too_short_a_series_yields_no_folds() {
        let score = |_p: usize, _from: usize, _to: usize| 1.0;
        let result = walk_forward(100, 200, 100, &[5], score);
        assert!(result.segments.is_empty());
        assert_eq!(result.degradation, 0.0);
    }

    #[test]
    fn an_empty_parameter_grid_does_not_panic() {
        let score = |_p: usize, _from: usize, _to: usize| 1.0;
        let result = walk_forward(1_000, 200, 100, &[], score);
        assert!(result.segments.is_empty());
    }

    #[test]
    fn deterministic_noise_is_uniform_and_reproducible() {
        assert_eq!(
            deterministic_noise(100, 20),
            deterministic_noise(100, 20),
            "phải tất định"
        );
        assert_ne!(deterministic_noise(100, 20), deterministic_noise(200, 20));
        assert_ne!(deterministic_noise(100, 20), deterministic_noise(100, 50));
        let samples: Vec<f64> = (0..2_000)
            .map(|i| deterministic_noise(i, i * 7 % 13))
            .collect();
        for &x in &samples {
            assert!((-1.0..1.0).contains(&x), "giá trị {} ra ngoài khoảng", x);
        }
        let m = mean(&samples);
        assert!(m.abs() < 0.1, "trung bình {:.4} phải gần 0", m);
        assert!(stddev(&samples) > 0.4, "phải trải đều, không co cụm");
    }

    // ---------- Sinh dữ liệu ----------
    #[test]
    fn data_generation_is_deterministic() {
        assert_eq!(
            gen_cointegrated_pair(100, 5, 1.5),
            gen_cointegrated_pair(100, 5, 1.5)
        );
        assert_ne!(
            gen_cointegrated_pair(100, 5, 1.5),
            gen_cointegrated_pair(100, 6, 1.5)
        );
        assert_eq!(
            gen_returns(100, 1, 0.02, 0.0),
            gen_returns(100, 1, 0.02, 0.0)
        );
    }

    #[test]
    fn the_cointegrated_pair_has_the_requested_beta() {
        for beta in [1.0f64, 1.5, 2.5] {
            let (a, b) = gen_cointegrated_pair(2_000, 2024, beta);
            let h = regression(&a, &b).unwrap();
            assert!(
                (h.beta - beta).abs() < 0.1,
                "hồi quy ra {:.3}, kỳ vọng {:.2}",
                h.beta,
                beta
            );
        }
    }
}
