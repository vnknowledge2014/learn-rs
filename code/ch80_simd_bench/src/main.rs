use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[repr(C)]
pub struct AdjacentCounters {
    pub a: AtomicU64,
    pub b: AtomicU64,
}

#[repr(C, align(64))]
pub struct CachePaddedAtomic(pub AtomicU64);

#[repr(C)]
pub struct PaddedCounters {
    pub a: CachePaddedAtomic,
    pub b: CachePaddedAtomic,
}

impl Default for AdjacentCounters {
    fn default() -> Self {
        Self::new()
    }
}

impl AdjacentCounters {
    pub fn new() -> Self {
        Self {
            a: AtomicU64::new(0),
            b: AtomicU64::new(0),
        }
    }
}

impl Default for PaddedCounters {
    fn default() -> Self {
        Self::new()
    }
}

impl PaddedCounters {
    pub fn new() -> Self {
        Self {
            a: CachePaddedAtomic(AtomicU64::new(0)),
            b: CachePaddedAtomic(AtomicU64::new(0)),
        }
    }
}

pub fn dot_product_scalar(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let mut sum = 0.0f32;
    for i in 0..n {
        sum += a[i] * b[i];
    }
    sum
}

pub fn vec_add_scalar(a: &[f32], b: &[f32], out: &mut [f32]) {
    let n = a.len().min(b.len()).min(out.len());
    for i in 0..n {
        out[i] = a[i] + b[i];
    }
}

#[cfg(target_arch = "aarch64")]
mod arch_simd {
    use std::arch::aarch64::{vaddq_f32, vaddvq_f32, vdupq_n_f32, vfmaq_f32, vld1q_f32, vst1q_f32};

    #[target_feature(enable = "neon")]
    unsafe fn dot_neon(a: &[f32], b: &[f32]) -> f32 {
        let n = a.len().min(b.len());
        let chunks = n / 4;
        let mut acc = vdupq_n_f32(0.0);
        for i in 0..chunks {
            let offset = i * 4;
            // SAFETY: offset + 4 <= chunks * 4 <= n <= a.len().min(b.len())
            let va = unsafe { vld1q_f32(a.as_ptr().add(offset)) };
            // SAFETY: offset + 4 <= n <= b.len()
            let vb = unsafe { vld1q_f32(b.as_ptr().add(offset)) };
            acc = vfmaq_f32(acc, va, vb);
        }
        let mut total = vaddvq_f32(acc);
        for i in (chunks * 4)..n {
            total += a[i] * b[i];
        }
        total
    }

    #[target_feature(enable = "neon")]
    unsafe fn add_neon(a: &[f32], b: &[f32], out: &mut [f32]) {
        let n = a.len().min(b.len()).min(out.len());
        let chunks = n / 4;
        for i in 0..chunks {
            let offset = i * 4;
            // SAFETY: offset + 4 <= n <= min len across a, b, out
            let va = unsafe { vld1q_f32(a.as_ptr().add(offset)) };
            // SAFETY: offset + 4 <= b.len()
            let vb = unsafe { vld1q_f32(b.as_ptr().add(offset)) };
            let vc = vaddq_f32(va, vb);
            // SAFETY: offset + 4 <= out.len() and non-overlapping
            unsafe { vst1q_f32(out.as_mut_ptr().add(offset), vc) };
        }
        for i in (chunks * 4)..n {
            out[i] = a[i] + b[i];
        }
    }

    pub fn dot(a: &[f32], b: &[f32]) -> f32 {
        // SAFETY: NEON is mandatory baseline on aarch64
        unsafe { dot_neon(a, b) }
    }

    pub fn add(a: &[f32], b: &[f32], out: &mut [f32]) {
        // SAFETY: NEON is mandatory baseline on aarch64
        unsafe { add_neon(a, b, out) }
    }

    pub fn backend_name() -> &'static str {
        "aarch64-neon-4x32"
    }
}

#[cfg(target_arch = "x86_64")]
mod arch_simd {
    use std::arch::x86_64::*;

    #[target_feature(enable = "avx2,fma")]
    unsafe fn dot_avx2(a: &[f32], b: &[f32]) -> f32 {
        let n = a.len().min(b.len());
        let chunks = n / 8;
        let mut acc = _mm256_setzero_ps();
        for i in 0..chunks {
            let offset = i * 8;
            // SAFETY: offset + 8 <= n
            let va = unsafe { _mm256_loadu_ps(a.as_ptr().add(offset)) };
            // SAFETY: offset + 8 <= n
            let vb = unsafe { _mm256_loadu_ps(b.as_ptr().add(offset)) };
            acc = _mm256_fmadd_ps(va, vb, acc);
        }
        let mut tmp = [0.0f32; 8];
        // SAFETY: tmp has 8 f32 elements
        unsafe { _mm256_storeu_ps(tmp.as_mut_ptr(), acc) };
        let mut total: f32 = tmp.iter().sum();
        for i in (chunks * 8)..n {
            total += a[i] * b[i];
        }
        total
    }

    #[target_feature(enable = "avx2")]
    unsafe fn add_avx2(a: &[f32], b: &[f32], out: &mut [f32]) {
        let n = a.len().min(b.len()).min(out.len());
        let chunks = n / 8;
        for i in 0..chunks {
            let offset = i * 8;
            // SAFETY: offset + 8 <= n
            let va = unsafe { _mm256_loadu_ps(a.as_ptr().add(offset)) };
            // SAFETY: offset + 8 <= n
            let vb = unsafe { _mm256_loadu_ps(b.as_ptr().add(offset)) };
            let vc = _mm256_add_ps(va, vb);
            // SAFETY: offset + 8 <= n
            unsafe { _mm256_storeu_ps(out.as_mut_ptr().add(offset), vc) };
        }
        for i in (chunks * 8)..n {
            out[i] = a[i] + b[i];
        }
    }

    pub fn dot(a: &[f32], b: &[f32]) -> f32 {
        if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
            // SAFETY: feature availability checked above
            unsafe { dot_avx2(a, b) }
        } else {
            super::dot_product_scalar(a, b)
        }
    }

    pub fn add(a: &[f32], b: &[f32], out: &mut [f32]) {
        if is_x86_feature_detected!("avx2") {
            // SAFETY: feature availability checked above
            unsafe { add_avx2(a, b, out) }
        } else {
            super::vec_add_scalar(a, b, out)
        }
    }

    pub fn backend_name() -> &'static str {
        if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
            "x86_64-avx2-fma-8x32"
        } else {
            "x86_64-scalar-fallback"
        }
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod arch_simd {
    pub fn dot(a: &[f32], b: &[f32]) -> f32 {
        super::dot_product_scalar(a, b)
    }

    pub fn add(a: &[f32], b: &[f32], out: &mut [f32]) {
        super::vec_add_scalar(a, b, out)
    }

    pub fn backend_name() -> &'static str {
        "portable-scalar"
    }
}

pub fn dot_product_simd(a: &[f32], b: &[f32]) -> f32 {
    arch_simd::dot(a, b)
}

pub fn vec_add_simd(a: &[f32], b: &[f32], out: &mut [f32]) {
    arch_simd::add(a, b, out)
}

pub fn simd_backend_name() -> &'static str {
    arch_simd::backend_name()
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct AosItem {
    pub hot_value: u64,
    pub flags: u8,
    pub cold_padding: [u64; 6],
}

pub struct SoaItems {
    pub hot_values: Vec<u64>,
    pub flags: Vec<u8>,
}

pub fn build_aos_soa(n: usize) -> (Vec<AosItem>, SoaItems) {
    let mut aos = Vec::with_capacity(n);
    let mut hot_values = Vec::with_capacity(n);
    let mut flags = Vec::with_capacity(n);
    for i in 0..n {
        let v = (i as u64).wrapping_mul(17).wrapping_add(3);
        let f = (i & 1) as u8;
        aos.push(AosItem {
            hot_value: v,
            flags: f,
            cold_padding: [0; 6],
        });
        hot_values.push(v);
        flags.push(f);
    }
    (aos, SoaItems { hot_values, flags })
}

pub fn scan_aos_sum(items: &[AosItem]) -> u64 {
    let mut acc = 0u64;
    for it in items {
        acc = acc.wrapping_add(it.hot_value & (0u64.wrapping_sub(u64::from(it.flags))));
    }
    acc
}

pub fn scan_soa_sum(items: &SoaItems) -> u64 {
    let mut acc = 0u64;
    let n = items.hot_values.len().min(items.flags.len());
    for i in 0..n {
        acc =
            acc.wrapping_add(items.hot_values[i] & (0u64.wrapping_sub(u64::from(items.flags[i]))));
    }
    acc
}

pub fn branchy_filter_sum(data: &[u64], thresh: u64) -> u64 {
    let mut acc = 0u64;
    for &x in data {
        if x > thresh {
            acc = acc.wrapping_add(x);
        }
    }
    acc
}

pub fn branchless_filter_sum(data: &[u64], thresh: u64) -> u64 {
    let mut acc = 0u64;
    for &x in data {
        let mask = u64::from(x > thresh);
        acc = acc.wrapping_add(mask.wrapping_mul(x));
    }
    acc
}

pub fn run_false_sharing_bench(iters_per_thread: u64) -> (Duration, Duration, u64, u64) {
    let adj = AdjacentCounters::new();
    let t0 = Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| {
            for _ in 0..iters_per_thread {
                black_box(adj.a.fetch_add(1, Ordering::Relaxed));
            }
        });
        s.spawn(|| {
            for _ in 0..iters_per_thread {
                black_box(adj.b.fetch_add(1, Ordering::Relaxed));
            }
        });
    });
    let adj_dur = t0.elapsed();

    let pad = PaddedCounters::new();
    let t1 = Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| {
            for _ in 0..iters_per_thread {
                black_box(pad.a.0.fetch_add(1, Ordering::Relaxed));
            }
        });
        s.spawn(|| {
            for _ in 0..iters_per_thread {
                black_box(pad.b.0.fetch_add(1, Ordering::Relaxed));
            }
        });
    });
    let pad_dur = t1.elapsed();

    let adj_sum = adj.a.load(Ordering::Relaxed) + adj.b.load(Ordering::Relaxed);
    let pad_sum = pad.a.0.load(Ordering::Relaxed) + pad.b.0.load(Ordering::Relaxed);
    (adj_dur, pad_dur, adj_sum, pad_sum)
}

#[derive(Debug)]
pub struct BenchReport {
    pub arch: &'static str,
    pub simd_backend: &'static str,
    pub false_sharing_shared_ns: u128,
    pub false_sharing_padded_ns: u128,
    pub false_sharing_speedup: f64,
    pub simd_dot_scalar_ns: u128,
    pub simd_dot_hw_ns: u128,
    pub simd_speedup: f64,
    pub aos_scan_ns: u128,
    pub soa_scan_ns: u128,
    pub aos_soa_speedup: f64,
    pub branchy_ns: u128,
    pub branchless_ns: u128,
    pub branchless_speedup: f64,
}

pub fn run_bench_suite(scale: usize) -> BenchReport {
    let fs_iters = (scale as u64).max(100_000);
    let (adj_dur, pad_dur, _, _) = run_false_sharing_bench(fs_iters);

    let vec_len = 65_536usize;
    let va: Vec<f32> = (0..vec_len).map(|i| ((i % 97) as f32) * 0.01).collect();
    let vb: Vec<f32> = (0..vec_len).map(|i| ((i % 53) as f32) * 0.02).collect();
    let repeats = (scale / 4_000).max(200);

    let t_sdot = Instant::now();
    for _ in 0..repeats {
        black_box(dot_product_scalar(black_box(&va), black_box(&vb)));
    }
    let simd_dot_scalar_ns = t_sdot.elapsed().as_nanos();

    let t_hdot = Instant::now();
    for _ in 0..repeats {
        black_box(dot_product_simd(black_box(&va), black_box(&vb)));
    }
    let simd_dot_hw_ns = t_hdot.elapsed().as_nanos();

    let (aos, soa) = build_aos_soa(131_072);
    let scan_reps = (scale / 10_000).max(60);

    let t_aos = Instant::now();
    for _ in 0..scan_reps {
        black_box(scan_aos_sum(black_box(&aos)));
    }
    let aos_scan_ns = t_aos.elapsed().as_nanos();

    let t_soa = Instant::now();
    for _ in 0..scan_reps {
        black_box(scan_soa_sum(black_box(&soa)));
    }
    let soa_scan_ns = t_soa.elapsed().as_nanos();

    let mut prng = 0x9E37_79B9_7F4A_7C15u64;
    let rand_vals: Vec<u64> = (0..65_536)
        .map(|_| {
            prng ^= prng << 13;
            prng ^= prng >> 7;
            prng ^= prng << 17;
            prng % 1000
        })
        .collect();
    let b_reps = (scale / 5_000).max(120);

    let t_branchy = Instant::now();
    for _ in 0..b_reps {
        black_box(branchy_filter_sum(black_box(&rand_vals), 500));
    }
    let branchy_ns = t_branchy.elapsed().as_nanos();

    let t_branchless = Instant::now();
    for _ in 0..b_reps {
        black_box(branchless_filter_sum(black_box(&rand_vals), 500));
    }
    let branchless_ns = t_branchless.elapsed().as_nanos();

    let fs_shared = adj_dur.as_nanos().max(1);
    let fs_padded = pad_dur.as_nanos().max(1);
    let simd_s = simd_dot_scalar_ns.max(1);
    let simd_h = simd_dot_hw_ns.max(1);
    let aos_n = aos_scan_ns.max(1);
    let soa_n = soa_scan_ns.max(1);
    let br_y = branchy_ns.max(1);
    let br_n = branchless_ns.max(1);

    BenchReport {
        arch: std::env::consts::ARCH,
        simd_backend: simd_backend_name(),
        false_sharing_shared_ns: fs_shared,
        false_sharing_padded_ns: fs_padded,
        false_sharing_speedup: fs_shared as f64 / fs_padded as f64,
        simd_dot_scalar_ns: simd_s,
        simd_dot_hw_ns: simd_h,
        simd_speedup: simd_s as f64 / simd_h as f64,
        aos_scan_ns: aos_n,
        soa_scan_ns: soa_n,
        aos_soa_speedup: aos_n as f64 / soa_n as f64,
        branchy_ns: br_y,
        branchless_ns: br_n,
        branchless_speedup: br_y as f64 / br_n as f64,
    }
}

fn main() {
    let report = run_bench_suite(2_000_000);
    println!("arch={} simd_backend={}", report.arch, report.simd_backend);
    println!(
        "false_sharing_shared_ms={:.3} padded_ms={:.3} speedup={:.2}x",
        report.false_sharing_shared_ns as f64 / 1e6,
        report.false_sharing_padded_ns as f64 / 1e6,
        report.false_sharing_speedup
    );
    println!(
        "simd_dot_scalar_ms={:.3} hw_ms={:.3} speedup={:.2}x",
        report.simd_dot_scalar_ns as f64 / 1e6,
        report.simd_dot_hw_ns as f64 / 1e6,
        report.simd_speedup
    );
    println!(
        "aos_scan_ms={:.3} soa_scan_ms={:.3} speedup={:.2}x",
        report.aos_scan_ns as f64 / 1e6,
        report.soa_scan_ns as f64 / 1e6,
        report.aos_soa_speedup
    );
    println!(
        "branchy_ms={:.3} branchless_ms={:.3} speedup={:.2}x",
        report.branchy_ns as f64 / 1e6,
        report.branchless_ns as f64 / 1e6,
        report.branchless_speedup
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padded_counters_align_to_64_byte_cache_line() {
        assert_eq!(std::mem::align_of::<CachePaddedAtomic>(), 64);
        let pad = PaddedCounters::new();
        let addr_a = (&raw const pad.a.0) as usize;
        let addr_b = (&raw const pad.b.0) as usize;
        assert!(addr_b.saturating_sub(addr_a) >= 64);
    }

    #[test]
    fn adjacent_counters_share_same_cache_line() {
        let adj = AdjacentCounters::new();
        let addr_a = (&raw const adj.a) as usize;
        let addr_b = (&raw const adj.b) as usize;
        assert_eq!(addr_b - addr_a, std::mem::size_of::<AtomicU64>());
    }

    #[test]
    fn false_sharing_bench_preserves_exact_total_increments() {
        let (_, _, adj_sum, pad_sum) = run_false_sharing_bench(10_000);
        assert_eq!(adj_sum, 20_000);
        assert_eq!(pad_sum, 20_000);
    }

    #[test]
    fn dot_product_simd_matches_scalar_across_tail_lengths() {
        for len in [0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 64, 257] {
            let a: Vec<f32> = (0..len).map(|i| (i as f32) * 0.25 + 1.0).collect();
            let b: Vec<f32> = (0..len).map(|i| ((i % 11) as f32) * 0.5 - 2.0).collect();
            let s = dot_product_scalar(&a, &b);
            let h = dot_product_simd(&a, &b);
            assert!((s - h).abs() <= 1e-3, "len={len}: scalar={s} vs simd={h}");
        }
    }

    #[test]
    fn vec_add_simd_matches_scalar_across_tail_lengths() {
        for len in [0, 1, 3, 4, 7, 8, 13, 16, 17, 129] {
            let a: Vec<f32> = (0..len).map(|i| i as f32 + 0.5).collect();
            let b: Vec<f32> = (0..len).map(|i| (len - i) as f32 * 0.125).collect();
            let mut out_s = vec![0.0f32; len];
            let mut out_h = vec![0.0f32; len];
            vec_add_scalar(&a, &b, &mut out_s);
            vec_add_simd(&a, &b, &mut out_h);
            assert_eq!(out_s, out_h, "mismatch at len={len}");
        }
    }

    #[test]
    fn dot_product_handles_mismatched_slice_lengths_safely() {
        let a = [1.0f32, 2.0, 3.0, 4.0, 99.0];
        let b = [10.0f32, 20.0, 30.0];
        assert!((dot_product_scalar(&a, &b) - 140.0).abs() < 1e-6);
        assert!((dot_product_simd(&a, &b) - 140.0).abs() < 1e-6);
    }

    #[test]
    fn vec_add_handles_shorter_out_slice() {
        let a = [1.0f32, 2.0, 3.0, 4.0, 5.0];
        let b = [10.0f32, 20.0, 30.0, 40.0, 50.0];
        let mut out = [0.0f32; 3];
        vec_add_simd(&a, &b, &mut out);
        assert_eq!(out, [11.0, 22.0, 33.0]);
    }

    #[test]
    fn aos_and_soa_produce_identical_sums() {
        for n in [0, 1, 17, 1024] {
            let (aos, soa) = build_aos_soa(n);
            assert_eq!(scan_aos_sum(&aos), scan_soa_sum(&soa));
        }
    }

    #[test]
    fn aos_item_spans_full_cache_line() {
        assert!(std::mem::size_of::<AosItem>() >= 56);
    }

    #[test]
    fn branchless_matches_branchy_across_edge_thresholds() {
        let data = [0u64, 1, 499, 500, 501, 999, u64::MAX];
        for thresh in [0u64, 1, 500, 999, u64::MAX] {
            assert_eq!(
                branchy_filter_sum(&data, thresh),
                branchless_filter_sum(&data, thresh)
            );
        }
    }

    #[test]
    fn empty_branch_filter_returns_zero() {
        assert_eq!(branchy_filter_sum(&[], 10), 0);
        assert_eq!(branchless_filter_sum(&[], 10), 0);
    }

    #[test]
    fn simd_backend_name_non_empty() {
        assert!(!simd_backend_name().is_empty());
    }

    #[test]
    fn run_bench_suite_smoke_produces_valid_report() {
        let r = run_bench_suite(10_000);
        assert!(r.false_sharing_shared_ns >= 1);
        assert!(r.false_sharing_padded_ns >= 1);
        assert!(r.false_sharing_speedup.is_finite() && r.false_sharing_speedup > 0.0);
        assert!(r.simd_speedup.is_finite() && r.simd_speedup > 0.0);
        assert!(r.aos_soa_speedup.is_finite() && r.aos_soa_speedup > 0.0);
        assert!(r.branchless_speedup.is_finite() && r.branchless_speedup > 0.0);
    }

    #[test]
    fn dot_product_negative_and_zero_values() {
        let a = [-2.0f32, 0.0, 3.5, -1.5, 4.0, -4.0, 0.5, 0.0, -3.0];
        let b = [1.5f32, 9.0, -2.0, 2.0, 0.5, 0.5, 4.0, 100.0, -2.0];
        let s = dot_product_scalar(&a, &b);
        let h = dot_product_simd(&a, &b);
        assert!((s - h).abs() <= 1e-4);
    }

    #[test]
    fn vec_add_zero_length_is_noop() {
        let mut out: [f32; 0] = [];
        vec_add_simd(&[], &[], &mut out);
        assert!((dot_product_simd(&[], &[]) - 0.0).abs() < 1e-9);
    }

    #[test]
    fn single_thread_default_counters_start_at_zero() {
        let a = AdjacentCounters::default();
        let p = PaddedCounters::default();
        assert_eq!(a.a.load(Ordering::Relaxed), 0);
        assert_eq!(a.b.load(Ordering::Relaxed), 0);
        assert_eq!(p.a.0.load(Ordering::Relaxed), 0);
        assert_eq!(p.b.0.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn aos_sum_ignores_zero_flagged_elements() {
        let items = [
            AosItem {
                hot_value: 999,
                flags: 0,
                cold_padding: [0; 6],
            },
            AosItem {
                hot_value: 42,
                flags: 1,
                cold_padding: [0; 6],
            },
        ];
        assert_eq!(scan_aos_sum(&items), 42);
    }

    #[test]
    fn soa_sum_ignores_zero_flagged_elements() {
        let soa = SoaItems {
            hot_values: vec![999, 42, 7],
            flags: vec![0, 1, 1],
        };
        assert_eq!(scan_soa_sum(&soa), 49);
    }

    #[test]
    fn vec_add_large_1025_elements_exact() {
        let a: Vec<f32> = (0..1025).map(|i| (i % 41) as f32).collect();
        let b: Vec<f32> = (0..1025).map(|i| (i % 19) as f32).collect();
        let mut out_s = vec![0.0; 1025];
        let mut out_h = vec![0.0; 1025];
        vec_add_scalar(&a, &b, &mut out_s);
        vec_add_simd(&a, &b, &mut out_h);
        assert_eq!(out_s, out_h);
    }

    #[test]
    fn dot_product_large_2049_elements_accurate() {
        let a: Vec<f32> = (0..2049).map(|i| ((i % 7) as f32) * 0.1).collect();
        let b: Vec<f32> = (0..2049).map(|i| ((i % 5) as f32) * 0.2).collect();
        let s = dot_product_scalar(&a, &b);
        let h = dot_product_simd(&a, &b);
        assert!((s - h).abs() <= 1e-2, "scalar={s} simd={h}");
    }

    #[test]
    fn branchless_handles_max_u64_saturating_safety() {
        let data = [u64::MAX - 1, u64::MAX];
        assert_eq!(
            branchy_filter_sum(&data, u64::MAX - 1),
            branchless_filter_sum(&data, u64::MAX - 1)
        );
    }

    #[test]
    fn unaligned_subslice_simd_safe() {
        let a: Vec<f32> = (0..64).map(|i| i as f32).collect();
        let b: Vec<f32> = (0..64).map(|i| (i * 2) as f32).collect();
        let s = dot_product_scalar(&a[1..30], &b[3..32]);
        let h = dot_product_simd(&a[1..30], &b[3..32]);
        assert!((s - h).abs() <= 1e-2);
    }
}
