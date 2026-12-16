#![forbid(unsafe_code)]

//! Chương 26: Lưu trữ vùng nhớ liền kề — Mảng cố định `[T; N]`,
//! Vector động `Vec<T>`, Lát cắt `&[T]`/`&mut [T]` và Bố cục Hướng dữ liệu (SoA).
//!
//! Kiến trúc crate thuần `std` theo Rust 2024 gồm hai mô-đun:
//! - `layout`: kiểm chứng stride vật lý, theo dõi tăng trưởng `Vec<T>`,
//!   bộ đếm `FixedHistogram<const N: usize>` trên Stack và các thuật toán lát cắt zero-copy.
//! - `engine`: bộ đệm sự kiện giới hạn `BoundedBatchBuffer`, đóng băng `Box<[Sample]>`,
//!   loại bỏ phần tử $O(1)$ bằng `swap_remove`, và kho cột `SoaBatch` tối ưu dòng cache.

pub use layout::{reverse_in_place, sum_slice};

pub mod layout {
    use std::fmt::{self, Display};
    use std::mem::{align_of, size_of};

    /// Lỗi chuẩn hóa cho các thao tác trên vùng nhớ liền kề và cửa sổ trượt.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum BufferError {
        ZeroCapacity,
        ZeroWindow,
        ArithmeticOverflow,
        WindowTooLarge { window: usize, len: usize },
        CapacityOverflow { capacity: usize, current_len: usize },
        UnsortedInput,
        OutOfBounds { index: usize, len: usize },
    }

    impl Display for BufferError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::ZeroCapacity => write!(f, "sức chứa bộ đệm phải lớn hơn 0"),
                Self::ZeroWindow => write!(f, "kích thước cửa sổ phải lớn hơn 0"),
                Self::ArithmeticOverflow => write!(f, "tổng cửa sổ vượt quá phạm vi i64"),
                Self::WindowTooLarge { window, len } => {
                    write!(
                        f,
                        "cửa sổ kích thước {window} vượt quá độ dài lát cắt {len}"
                    )
                }
                Self::CapacityOverflow {
                    capacity,
                    current_len,
                } => write!(
                    f,
                    "bộ đệm đầy ở mức {current_len}/{capacity}, từ chối tái cấp phát"
                ),
                Self::UnsortedInput => {
                    write!(f, "lát cắt đầu vào chưa được sắp xếp tăng dần")
                }
                Self::OutOfBounds { index, len } => {
                    write!(f, "chỉ số {index} vượt ngoài biên hợp lệ 0..{len}")
                }
            }
        }
    }

    impl std::error::Error for BufferError {}

    /// Báo cáo kiểm chứng tính liền kề vật lý và bước nhảy byte của một lát cắt `&[T]`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct StrideReport {
        pub elem_size: usize,
        pub elem_align: usize,
        pub count: usize,
        pub total_bytes: usize,
        pub stride_bytes: usize,
        pub is_contiguous: bool,
    }

    /// Kiểm chứng khoảng cách byte giữa mọi cặp phần tử liền kề trên Stack hoặc Heap.
    ///
    /// Sử dụng phép ép tham chiếu sang địa chỉ `usize` hoàn toàn an toàn (không giải tham chiếu).
    pub fn inspect_contiguous_stride<T>(slice: &[T]) -> StrideReport {
        let elem_size = size_of::<T>();
        let elem_align = align_of::<T>();
        let count = slice.len();
        let total_bytes = std::mem::size_of_val(slice);

        if count <= 1 {
            return StrideReport {
                elem_size,
                elem_align,
                count,
                total_bytes,
                stride_bytes: elem_size,
                is_contiguous: true,
            };
        }

        let mut contiguous = true;
        let base_stride = (&raw const slice[1] as usize).wrapping_sub(&raw const slice[0] as usize);
        for pair in slice.windows(2) {
            let a = &raw const pair[0] as usize;
            let b = &raw const pair[1] as usize;
            if b.wrapping_sub(a) != elem_size {
                contiguous = false;
                break;
            }
        }

        StrideReport {
            elem_size,
            elem_align,
            count,
            total_bytes,
            stride_bytes: base_stride,
            is_contiguous: contiguous,
        }
    }

    /// Kết quả theo dõi vòng đời tăng trưởng dung lượng và dịch chuyển con trỏ của `Vec<i32>`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct GrowthReport {
        pub pushed: usize,
        pub final_len: usize,
        pub final_capacity: usize,
        pub cap_changes: usize,
        pub ptr_relocations: usize,
        pub slack_bytes: usize,
        pub capacity_trace: Vec<usize>,
    }

    /// Mô phỏng nạp `count` phần tử `i32` vào `Vec` có hoặc không cấp phát trước dung lượng.
    ///
    /// Lưu ý: Theo dõi cả `capacity()` (số lần `RawVec` xin cấp phát lớn hơn) lẫn `as_ptr()`
    /// (số lần vùng đệm thực sự phải chuyển nhà sang địa chỉ mới, phân biệt với `realloc` tại chỗ).
    pub fn trace_vec_growth(count: usize, preallocate: bool) -> GrowthReport {
        let mut buf: Vec<i32> = if preallocate {
            Vec::with_capacity(count)
        } else {
            Vec::new()
        };

        let mut last_cap = buf.capacity();
        let mut last_ptr = buf.as_ptr();
        let mut cap_changes = 0usize;
        let mut ptr_relocations = 0usize;
        let mut trace = Vec::new();
        if last_cap > 0 {
            trace.push(last_cap);
        }

        for i in 0..count {
            let was_allocated = last_cap > 0;
            buf.push(i as i32);
            let cur_cap = buf.capacity();
            let cur_ptr = buf.as_ptr();

            if cur_cap != last_cap {
                cap_changes += 1;
                last_cap = cur_cap;
                trace.push(cur_cap);
            }
            if cur_ptr != last_ptr {
                // Chỉ đếm là đổi nhà thực sự khi vùng đệm trước đó đã nằm trên Heap (`was_allocated`).
                if was_allocated {
                    ptr_relocations += 1;
                }
                last_ptr = cur_ptr;
            }
        }

        let slack_elems = buf.capacity().saturating_sub(buf.len());
        GrowthReport {
            pushed: count,
            final_len: buf.len(),
            final_capacity: buf.capacity(),
            cap_changes,
            ptr_relocations,
            slack_bytes: slack_elems * size_of::<i32>(),
            capacity_trace: trace,
        }
    }

    /// Bộ đếm tần suất kích thước cố định `[u64; N]` nằm trọn trên Stack, không cấp phát Heap.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct FixedHistogram<const N: usize> {
        buckets: [u64; N],
    }

    impl<const N: usize> Default for FixedHistogram<N> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<const N: usize> FixedHistogram<N> {
        /// Khởi tạo bộ đếm với toàn bộ ngăn đếm bằng 0.
        pub const fn new() -> Self {
            Self { buckets: [0; N] }
        }

        /// Tăng bộ đếm tại ngăn `bucket_idx` thêm 1.
        pub fn record(&mut self, bucket_idx: usize) -> Result<(), BufferError> {
            let slot = self
                .buckets
                .get_mut(bucket_idx)
                .ok_or(BufferError::OutOfBounds {
                    index: bucket_idx,
                    len: N,
                })?;
            *slot += 1;
            Ok(())
        }

        /// Trả về góc nhìn lát cắt bất biến lên mảng Stack bên trong.
        pub fn as_slice(&self) -> &[u64] {
            &self.buckets
        }

        /// Tổng số mẫu đã ghi nhận trên toàn bộ các ngăn.
        pub fn total(&self) -> u64 {
            self.buckets.iter().sum()
        }

        /// Trả về `(chỉ_số, giá_trị)` của ngăn có tần suất cao nhất (ưu tiên chỉ số nhỏ hơn nếu bằng nhau).
        pub fn peak_bucket(&self) -> Option<(usize, u64)> {
            let mut best: Option<(usize, u64)> = None;
            for (idx, &count) in self.buckets.iter().enumerate() {
                match best {
                    None => best = Some((idx, count)),
                    Some((_, best_val)) if count > best_val => best = Some((idx, count)),
                    _ => {}
                }
            }
            best
        }

        /// Cộng dồn toàn bộ ngăn đếm từ một `FixedHistogram<N>` cùng kích thước `N`.
        pub fn merge_from(&mut self, other: &Self) {
            for (dst, &src) in self.buckets.iter_mut().zip(other.buckets.iter()) {
                *dst += src;
            }
        }
    }

    /// Tính tổng các phần tử trên lát cắt mượn `&[i32]` không cần sao chép dữ liệu.
    ///
    /// Chấp nhận đồng thời `[i32; N]`, `Vec<i32>` và bất kỳ lát cắt con nào nhờ cơ chế Deref Coercion.
    pub fn sum_slice(data: &[i32]) -> i64 {
        let mut sum: i64 = 0;
        for &value in data {
            sum += value as i64;
        }
        sum
    }

    /// Đảo ngược tại chỗ các phần tử trên lát cắt khả biến `&mut [i32]` với bộ nhớ phụ $O(1)$.
    pub fn reverse_in_place(data: &mut [i32]) {
        if data.is_empty() {
            return;
        }
        let mut left = 0;
        let mut right = data.len() - 1;
        while left < right {
            data.swap(left, right);
            left += 1;
            right -= 1;
        }
    }

    /// Đoạn cửa sổ liên tiếp `[start..end]` đạt tổng lớn nhất.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct WindowPeak {
        pub start: usize,
        pub end: usize,
        pub sum: i64,
    }

    /// Tìm cửa sổ trượt kích thước `window_len` có tổng lớn nhất trong đúng 1 lượt duyệt $O(N)$
    /// với 0 lần cấp phát Heap.
    pub fn max_window_sum(samples: &[i64], window_len: usize) -> Result<WindowPeak, BufferError> {
        if window_len == 0 {
            return Err(BufferError::ZeroWindow);
        }
        if window_len > samples.len() {
            return Err(BufferError::WindowTooLarge {
                window: window_len,
                len: samples.len(),
            });
        }

        let mut current: i128 = samples[..window_len].iter().map(|&x| x as i128).sum();
        let mut best_sum = current;
        let mut best_start = 0usize;

        for (offset, (&leaving, &entering)) in
            samples.iter().zip(samples[window_len..].iter()).enumerate()
        {
            current = current - (leaving as i128) + (entering as i128);
            if current > best_sum {
                best_sum = current;
                best_start = offset + 1;
            }
        }

        let sum = i64::try_from(best_sum).map_err(|_| BufferError::ArithmeticOverflow)?;
        Ok(WindowPeak {
            start: best_start,
            end: best_start + window_len,
            sum,
        })
    }

    /// Phân hoạch tại chỗ một lát cắt khả biến thành hai lát cắt tách rời qua `split_at_mut`:
    /// nửa trái chứa toàn bộ phần tử `< pivot`, nửa phải chứa toàn bộ phần tử `>= pivot`.
    pub fn partition_below_pivot(data: &mut [i64], pivot: i64) -> (&mut [i64], &mut [i64]) {
        let mut write = 0usize;
        for read in 0..data.len() {
            if data[read] < pivot {
                data.swap(write, read);
                write += 1;
            }
        }
        data.split_at_mut(write)
    }

    /// Trộn hai lát cắt đã sắp xếp tăng dần bằng đúng 1 lần cấp phát `Vec::with_capacity`
    /// kết hợp kỹ thuật đối chiếu mẫu lát cắt (`[head, tail @ ..]`).
    pub fn merge_sorted_slices(left: &[i64], right: &[i64]) -> Result<Vec<i64>, BufferError> {
        if !left.windows(2).all(|w| w[0] <= w[1]) || !right.windows(2).all(|w| w[0] <= w[1]) {
            return Err(BufferError::UnsortedInput);
        }

        let mut merged = Vec::with_capacity(left.len() + right.len());
        let mut l = left;
        let mut r = right;

        loop {
            match (l, r) {
                ([lh, lt @ ..], [rh, rt @ ..]) => {
                    if *lh <= *rh {
                        merged.push(*lh);
                        l = lt;
                    } else {
                        merged.push(*rh);
                        r = rt;
                    }
                }
                ([], rest) | (rest, []) => {
                    merged.extend_from_slice(rest);
                    break;
                }
            }
        }
        Ok(merged)
    }

    /// Tìm vị trí đầu tiên `idx` sao cho `sorted[idx] >= target` bằng cách thu hẹp lát cắt nhị phân $O(\log N)$.
    pub fn binary_search_lower_bound(sorted: &[i64], target: i64) -> Result<usize, BufferError> {
        if !sorted.windows(2).all(|w| w[0] <= w[1]) {
            return Err(BufferError::UnsortedInput);
        }
        let mut lo = 0usize;
        let mut hi = sorted.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if sorted[mid] < target {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        Ok(lo)
    }

    /// Cộng các khối đúng 4 phần tử bằng `.as_chunks::<4>()` giúp triệt tiêu kiểm tra biên ở mức kiểu
    /// (`&[[i64; 4]]`) và mở đường SIMD, trả về `(tổng_làn_4, phần_dư_chưa_đủ_4)`.
    pub fn sum_exact_chunks_of_4(samples: &[i64]) -> (i64, &[i64]) {
        let (chunks, remainder) = samples.as_chunks::<4>();
        let mut acc = [0i64; 4];
        for lane in chunks {
            acc[0] += lane[0];
            acc[1] += lane[1];
            acc[2] += lane[2];
            acc[3] += lane[3];
        }
        (acc[0] + acc[1] + acc[2] + acc[3], remainder)
    }
}

pub mod engine {
    use super::layout::BufferError;

    /// Bản ghi sự kiện theo bố cục AoS (Array of Structs): mỗi phần tử chứa trọn bộ 3 trường.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Sample {
        pub ts_ms: u64,
        pub metric: i64,
        pub flags: u8,
    }

    /// Bộ đệm sự kiện liền kề có giới hạn dung lượng cứng, bảo đảm 0 tái cấp phát sau khi khởi tạo.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BoundedBatchBuffer {
        samples: Vec<Sample>,
        max_capacity: usize,
    }

    impl BoundedBatchBuffer {
        /// Cấp phát trước toàn bộ `max_capacity` ô nhớ trên Heap ngay từ đầu.
        pub fn with_capacity(max_capacity: usize) -> Result<Self, BufferError> {
            if max_capacity == 0 {
                return Err(BufferError::ZeroCapacity);
            }
            Ok(Self {
                samples: Vec::with_capacity(max_capacity),
                max_capacity,
            })
        }

        pub fn len(&self) -> usize {
            self.samples.len()
        }

        pub fn is_empty(&self) -> bool {
            self.samples.is_empty()
        }

        pub fn capacity(&self) -> usize {
            self.samples.capacity()
        }

        pub fn max_capacity(&self) -> usize {
            self.max_capacity
        }

        pub fn buffer_ptr(&self) -> *const Sample {
            self.samples.as_ptr()
        }

        /// Đẩy bản ghi mới vào cuối bộ đệm mà tuyệt đối không vượt trần `max_capacity`.
        pub fn try_push(&mut self, sample: Sample) -> Result<(), BufferError> {
            if self.samples.len() >= self.max_capacity {
                return Err(BufferError::CapacityOverflow {
                    capacity: self.max_capacity,
                    current_len: self.samples.len(),
                });
            }
            self.samples.push(sample);
            Ok(())
        }

        pub fn as_slice(&self) -> &[Sample] {
            &self.samples
        }

        pub fn as_mut_slice(&mut self) -> &mut [Sample] {
            &mut self.samples
        }

        /// Chia đôi vùng đệm thành hai lát cắt khả biến tách rời nhau tại `len / 2`.
        pub fn split_halves_mut(&mut self) -> (&mut [Sample], &mut [Sample]) {
            let mid = self.samples.len() / 2;
            self.samples.split_at_mut(mid)
        }

        /// Loại bỏ mọi mẫu có `metric < min_metric` bằng `swap_remove` với chi phí $O(1)$ mỗi phần tử.
        /// Không giữ nguyên thứ tự gốc nhưng tránh được việc dồn dịch đuôi mảng $O(N^2)$.
        pub fn evict_below_unordered(&mut self, min_metric: i64) -> usize {
            let mut removed = 0usize;
            let mut idx = 0usize;
            while idx < self.samples.len() {
                if self.samples[idx].metric < min_metric {
                    self.samples.swap_remove(idx);
                    removed += 1;
                } else {
                    idx += 1;
                }
            }
            removed
        }

        /// Loại bỏ mọi mẫu có `metric < min_metric` trong đúng 1 lượt dồn trái, bảo toàn thứ tự gốc.
        pub fn retain_ordered(&mut self, min_metric: i64) -> usize {
            let before = self.samples.len();
            self.samples.retain(|s| s.metric >= min_metric);
            before - self.samples.len()
        }

        /// Đóng băng bộ đệm thành lát cắt sở hữu `Box<[Sample]>`:
        /// co header trên Stack từ 24 byte (`Vec`) xuống 16 byte (`Box<[T]>`) và trả lại phần dung lượng thừa.
        pub fn freeze(self) -> Box<[Sample]> {
            self.samples.into_boxed_slice()
        }
    }

    /// Kho dữ liệu theo bố cục SoA (Structure of Arrays): tách từng trường thành mảng liền kề riêng.
    ///
    /// Khi chỉ cần cộng cột `metric`, CPU nạp được 8 giá trị `i64` trọn vẹn vào mỗi dòng cache 64 byte
    /// thay vì kéo theo cả `ts_ms` và byte đệm từ `Sample` (chỉ ~2 phần tử mỗi dòng cache).
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct SoaBatch {
        timestamps: Vec<u64>,
        metrics: Vec<i64>,
        flags: Vec<u8>,
    }

    impl SoaBatch {
        pub fn with_capacity(cap: usize) -> Self {
            Self {
                timestamps: Vec::with_capacity(cap),
                metrics: Vec::with_capacity(cap),
                flags: Vec::with_capacity(cap),
            }
        }

        pub fn push(&mut self, sample: Sample) {
            self.timestamps.push(sample.ts_ms);
            self.metrics.push(sample.metric);
            self.flags.push(sample.flags);
        }

        /// Chuyển đổi từ AoS `&[Sample]` sang SoA với đúng 1 lần cấp phát cho mỗi mảng cột.
        pub fn from_aos(aos: &[Sample]) -> Self {
            let mut batch = Self::with_capacity(aos.len());
            for &sample in aos {
                batch.push(sample);
            }
            batch
        }

        pub fn len(&self) -> usize {
            self.metrics.len()
        }

        pub fn is_empty(&self) -> bool {
            self.metrics.is_empty()
        }

        pub fn timestamps(&self) -> &[u64] {
            &self.timestamps
        }

        pub fn metrics(&self) -> &[i64] {
            &self.metrics
        }

        pub fn flags(&self) -> &[u8] {
            &self.flags
        }

        /// Quét thuần trên cột `metrics` liên tục không dính byte đệm.
        pub fn sum_metrics(&self) -> i64 {
            self.metrics.iter().sum()
        }

        /// Đếm số bản ghi bật ít nhất một bit trong mặt nạ `mask` trên mảng `u8` siêu đặc.
        pub fn count_flag(&self, mask: u8) -> usize {
            self.flags.iter().filter(|&&f| (f & mask) != 0).count()
        }
    }
}

fn main() {
    use engine::{BoundedBatchBuffer, Sample, SoaBatch};
    use layout::{
        FixedHistogram, binary_search_lower_bound, inspect_contiguous_stride, max_window_sum,
        merge_sorted_slices, partition_below_pivot, sum_exact_chunks_of_4, trace_vec_growth,
    };

    println!("============================================================");
    println!("   CHƯƠNG 26: VÙNG NHỚ LIỀN KỀ — ARRAY, VECTOR, SLICE, SOA  ");
    println!("============================================================");

    // 1. Mảng tĩnh [T; N] & Kiểm chứng bước nhảy byte trên Stack
    let static_array: [i32; 5] = [10, 20, 30, 40, 50];
    let stride = inspect_contiguous_stride(&static_array);
    println!(
        "[1] Mảng Stack [i32; 5]: count={}, total={}B, stride={}B, contiguous={}",
        stride.count, stride.total_bytes, stride.stride_bytes, stride.is_contiguous
    );
    assert!(stride.is_contiguous);
    assert_eq!(stride.stride_bytes, std::mem::size_of::<i32>());

    let mut hist = FixedHistogram::<4>::new();
    let _ = hist.record(0);
    let _ = hist.record(2);
    let _ = hist.record(2);
    println!(
        "    FixedHistogram<4> trên Stack: {:?}, total={}, peak={:?}",
        hist.as_slice(),
        hist.total(),
        hist.peak_bucket()
    );

    // 2. Tiến trình tăng trưởng Vec<i32> vs cấp phát trước with_capacity
    let unreserved = trace_vec_growth(1_000, false);
    let preallocated = trace_vec_growth(1_000, true);
    println!(
        "[2] Vec::new() (1000 i32): cap_changes={}, ptr_relocs={}, trace={:?}",
        unreserved.cap_changes, unreserved.ptr_relocations, unreserved.capacity_trace
    );
    println!(
        "    with_capacity(1000)  : cap_changes={}, ptr_relocs={}, slack={}B",
        preallocated.cap_changes, preallocated.ptr_relocations, preallocated.slack_bytes
    );

    // 3. Kích thước con trỏ Stack của Vec vs Slice vs Box<[T]> & ZST
    let zst_vec: Vec<()> = Vec::new();
    println!(
        "[3] Header 64-bit: Vec<Sample>={}B, &[Sample]={}B, Box<[Sample]>={}B; ZST cap={}",
        std::mem::size_of::<Vec<Sample>>(),
        std::mem::size_of::<&[Sample]>(),
        std::mem::size_of::<Box<[Sample]>>(),
        zst_vec.capacity()
    );

    // 4. Lát cắt Zero-Copy: sum_slice, reverse_in_place, sliding window, partition & merge
    let total = sum_slice(&static_array[1..4]);
    let mut reversible = [1, 2, 3, 4, 5, 6];
    reverse_in_place(&mut reversible[1..5]);
    let samples = [4, -2, 9, 12, -5, 8, 7, 3, 1];
    let peak = max_window_sum(&samples, 3).expect("cửa sổ hợp lệ");
    let (chunk_sum, rem) = sum_exact_chunks_of_4(&samples);
    let mut for_part = [15, 3, 9, 2, 18, 7];
    let (low, high) = partition_below_pivot(&mut for_part, 10);
    let merged = merge_sorted_slices(&[1, 4, 9], &[2, 4, 10]).expect("đã sắp xếp");
    let lb = binary_search_lower_bound(&merged, 4).expect("đã sắp xếp");
    println!(
        "[4] Slice ops: sum[1..4]={total}, rev={reversible:?}, peak={peak:?}, chunks4=({chunk_sum}, rem={rem:?})"
    );
    println!(
        "    Partition(<10): low={low:?}, high={high:?}; merge={merged:?}, lower_bound(4)={lb}"
    );

    // 5. BoundedBatchBuffer, swap_remove, freeze -> Box<[Sample]>, và mật độ cache SoaBatch
    let mut batch = BoundedBatchBuffer::with_capacity(6).expect("capacity > 0");
    let raw_samples = [
        Sample {
            ts_ms: 100,
            metric: 50,
            flags: 1,
        },
        Sample {
            ts_ms: 101,
            metric: -10,
            flags: 0,
        },
        Sample {
            ts_ms: 102,
            metric: 80,
            flags: 1,
        },
        Sample {
            ts_ms: 103,
            metric: 5,
            flags: 2,
        },
        Sample {
            ts_ms: 104,
            metric: 120,
            flags: 1,
        },
    ];
    for s in raw_samples {
        batch.try_push(s).expect("còn chỗ");
    }
    let evicted = batch.evict_below_unordered(20);
    let soa = SoaBatch::from_aos(batch.as_slice());
    let frozen: Box<[Sample]> = batch.freeze();
    println!(
        "[5] BoundedBatchBuffer: evicted={evicted}, frozen_len={}, SoA sum_metrics={}, flag1={}",
        frozen.len(),
        soa.sum_metrics(),
        soa.count_flag(1)
    );
    println!("============================================================");
}

#[cfg(test)]
mod tests {
    use super::engine::{BoundedBatchBuffer, Sample, SoaBatch};
    use super::layout::{
        BufferError, FixedHistogram, binary_search_lower_bound, inspect_contiguous_stride,
        max_window_sum, merge_sorted_slices, partition_below_pivot, sum_exact_chunks_of_4,
        trace_vec_growth,
    };
    use super::{reverse_in_place, sum_slice};

    #[test]
    fn t01_sum_of_slices_handles_array_vec_and_empty() {
        let arr = [10, 20, 30];
        let mut v = Vec::with_capacity(4);
        v.extend_from_slice(&[5, -5, 15]);
        v.push(25);
        assert_eq!(sum_slice(&arr), 60);
        assert_eq!(sum_slice(&v[..2]), 0);
        assert_eq!(sum_slice(&v), 40);
        assert_eq!(sum_slice(&[]), 0);
    }

    #[test]
    fn t02_reverse_in_place_and_subslice() {
        let mut v = vec![1, 2, 3, 4, 5, 6];
        reverse_in_place(&mut v[1..5]);
        assert_eq!(v, vec![1, 5, 4, 3, 2, 6]);
    }

    #[test]
    fn t03_reverse_twice_is_identity_invariant() {
        let original = vec![7, 3, 9, 1, -4, 8];
        let mut v = original.clone();
        reverse_in_place(&mut v);
        reverse_in_place(&mut v);
        assert_eq!(v, original);
    }

    #[test]
    fn t04_reverse_boundary_empty_single_and_odd() {
        let mut empty: [i32; 0] = [];
        reverse_in_place(&mut empty);
        assert!(empty.is_empty());

        let mut single = [42];
        reverse_in_place(&mut single);
        assert_eq!(single, [42]);

        let mut odd = [1, 2, 3];
        reverse_in_place(&mut odd);
        assert_eq!(odd, [3, 2, 1]);
    }

    #[test]
    fn t05_stride_report_verifies_contiguous_stack_and_heap() {
        let stack_arr = [10i32, 20, 30, 40];
        let rep_stack = inspect_contiguous_stride(&stack_arr);
        assert!(rep_stack.is_contiguous);
        assert_eq!(rep_stack.elem_size, 4);
        assert_eq!(rep_stack.stride_bytes, 4);
        assert_eq!(rep_stack.total_bytes, 16);

        let heap_vec = vec![1i64, 2, 3];
        let rep_heap = inspect_contiguous_stride(&heap_vec);
        assert!(rep_heap.is_contiguous);
        assert_eq!(rep_heap.stride_bytes, 8);
        assert_eq!(rep_heap.total_bytes, 24);

        let empty: [u64; 0] = [];
        let rep_empty = inspect_contiguous_stride(&empty);
        assert!(rep_empty.is_contiguous);
        assert_eq!(rep_empty.count, 0);
    }

    #[test]
    fn t06_vec_growth_vs_with_capacity_invariants() {
        let unreserved = trace_vec_growth(1_000, false);
        let prealloc = trace_vec_growth(1_000, true);

        assert_eq!(unreserved.final_len, 1_000);
        assert_eq!(
            unreserved.capacity_trace,
            vec![4, 8, 16, 32, 64, 128, 256, 512, 1024]
        );
        assert_eq!(unreserved.cap_changes, 9);
        assert_eq!(unreserved.slack_bytes, 24 * 4);

        assert_eq!(prealloc.final_len, 1_000);
        assert_eq!(prealloc.final_capacity, 1_000);
        assert_eq!(prealloc.cap_changes, 0);
        assert_eq!(prealloc.ptr_relocations, 0);
        assert_eq!(prealloc.slack_bytes, 0);
    }

    #[test]
    fn t07_zst_vec_never_allocates_and_has_max_capacity() {
        let mut zst: Vec<()> = Vec::new();
        let initial_ptr = zst.as_ptr();
        assert_eq!(zst.capacity(), usize::MAX);
        for _ in 0..5_000 {
            zst.push(());
        }
        assert_eq!(zst.len(), 5_000);
        assert_eq!(zst.capacity(), usize::MAX);
        assert_eq!(zst.as_ptr(), initial_ptr);
    }

    #[test]
    fn t08_fixed_histogram_stack_bounds_and_merge() {
        let mut a = FixedHistogram::<4>::new();
        assert_eq!(a.total(), 0);
        a.record(0).unwrap();
        a.record(2).unwrap();
        a.record(2).unwrap();
        assert_eq!(
            a.record(4),
            Err(BufferError::OutOfBounds { index: 4, len: 4 })
        );
        assert_eq!(a.peak_bucket(), Some((2, 2)));

        let mut b = FixedHistogram::<4>::new();
        b.record(0).unwrap();
        b.record(0).unwrap();
        a.merge_from(&b);
        assert_eq!(a.as_slice(), &[3, 0, 2, 0]);
        assert_eq!(a.total(), 5);
        assert_eq!(a.peak_bucket(), Some((0, 3)));
    }

    #[test]
    fn t09_max_window_sum_happy_boundary_and_errors() {
        assert_eq!(max_window_sum(&[1, 2, 3], 0), Err(BufferError::ZeroWindow));
        assert_eq!(
            max_window_sum(&[1, 2], 3),
            Err(BufferError::WindowTooLarge { window: 3, len: 2 })
        );

        let single = max_window_sum(&[10, -3, 7], 3).unwrap();
        assert_eq!(single.start, 0);
        assert_eq!(single.end, 3);
        assert_eq!(single.sum, 14);

        let peak = max_window_sum(&[2, -10, 8, 9, -1, 11, -20], 3).unwrap();
        assert_eq!(peak.start, 3);
        assert_eq!(peak.end, 6);
        assert_eq!(peak.sum, 19);

        assert_eq!(
            max_window_sum(&[i64::MAX, 1], 2),
            Err(BufferError::ArithmeticOverflow)
        );
    }

    #[test]
    fn t10_partition_below_pivot_disjoint_mut_invariant() {
        let mut nums = [12, 3, -5, 10, 7, 25, 0, 10];
        let original_sum: i64 = nums.iter().sum();
        let original_len = nums.len();

        let (lt, ge) = partition_below_pivot(&mut nums, 10);
        assert!(lt.iter().all(|&x| x < 10));
        assert!(ge.iter().all(|&x| x >= 10));
        assert_eq!(lt.len() + ge.len(), original_len);

        // Chỉnh sửa song song hai lát cắt tách rời qua hai tham chiếu khả biến đồng thời
        if let Some(first) = lt.first_mut() {
            *first += 1;
        }
        if let Some(last) = ge.last_mut() {
            *last -= 1;
        }
        assert_eq!(nums.iter().sum::<i64>(), original_sum);
    }

    #[test]
    fn t11_merge_sorted_slices_happy_empty_and_unsorted_err() {
        assert_eq!(
            merge_sorted_slices(&[5, 1], &[2, 3]),
            Err(BufferError::UnsortedInput)
        );
        assert_eq!(merge_sorted_slices(&[], &[2, 3]), Ok(vec![2, 3]));
        let merged = merge_sorted_slices(&[1, 4, 4, 9], &[2, 4, 10]).unwrap();
        assert_eq!(merged, vec![1, 2, 4, 4, 4, 9, 10]);
        assert_eq!(merged.capacity(), 7);
    }

    #[test]
    fn t12_binary_search_lower_bound_duplicates_and_boundaries() {
        let data = [10, 20, 20, 20, 35, 50];
        assert_eq!(binary_search_lower_bound(&data, 5), Ok(0));
        assert_eq!(binary_search_lower_bound(&data, 20), Ok(1));
        assert_eq!(binary_search_lower_bound(&data, 25), Ok(4));
        assert_eq!(binary_search_lower_bound(&data, 99), Ok(6));
        assert_eq!(binary_search_lower_bound(&[], 42), Ok(0));
        assert_eq!(
            binary_search_lower_bound(&[3, 1, 2], 2),
            Err(BufferError::UnsortedInput)
        );
    }

    #[test]
    fn t13_sum_exact_chunks_of_4_handles_remainder() {
        let exact = [1, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(sum_exact_chunks_of_4(&exact), (36, &[][..]));

        let with_rem = [10, 20, 30, 40, 5, 6];
        let (chunk_sum, rem) = sum_exact_chunks_of_4(&with_rem);
        assert_eq!(chunk_sum, 100);
        assert_eq!(rem, &[5, 6]);

        assert_eq!(sum_exact_chunks_of_4(&[]), (0, &[][..]));
    }

    #[test]
    fn t14_bounded_batch_buffer_rejects_zero_cap_and_overflow() {
        assert_eq!(
            BoundedBatchBuffer::with_capacity(0),
            Err(BufferError::ZeroCapacity)
        );

        let mut buf = BoundedBatchBuffer::with_capacity(3).unwrap();
        let initial_ptr = buf.buffer_ptr();
        assert!(buf.is_empty());

        for i in 0..3 {
            buf.try_push(Sample {
                ts_ms: i,
                metric: (i as i64) * 10,
                flags: 1,
            })
            .unwrap();
            assert_eq!(buf.buffer_ptr(), initial_ptr);
        }

        let err = buf
            .try_push(Sample {
                ts_ms: 99,
                metric: 99,
                flags: 0,
            })
            .unwrap_err();
        assert_eq!(
            err,
            BufferError::CapacityOverflow {
                capacity: 3,
                current_len: 3
            }
        );
        assert_eq!(buf.buffer_ptr(), initial_ptr);
    }

    #[test]
    fn t15_bounded_batch_split_halves_mut_independent_edit() {
        let mut buf = BoundedBatchBuffer::with_capacity(4).unwrap();
        for i in 0..4 {
            buf.try_push(Sample {
                ts_ms: i,
                metric: 10,
                flags: 0,
            })
            .unwrap();
        }
        let (left, right) = buf.split_halves_mut();
        assert_eq!(left.len(), 2);
        assert_eq!(right.len(), 2);
        for s in left {
            s.metric += 5;
        }
        for s in right {
            s.metric *= 2;
        }
        let metrics: Vec<i64> = buf.as_slice().iter().map(|s| s.metric).collect();
        assert_eq!(metrics, vec![15, 15, 20, 20]);
    }

    #[test]
    fn t16_evict_below_unordered_matches_retained_multiset() {
        let inputs = [10, -5, 40, 15, 90, 0, 25];
        let mut fast = BoundedBatchBuffer::with_capacity(inputs.len()).unwrap();
        let mut ordered = BoundedBatchBuffer::with_capacity(inputs.len()).unwrap();
        for (idx, &m) in inputs.iter().enumerate() {
            let s = Sample {
                ts_ms: idx as u64,
                metric: m,
                flags: 1,
            };
            fast.try_push(s).unwrap();
            ordered.try_push(s).unwrap();
        }

        let removed_fast = fast.evict_below_unordered(20);
        let removed_ord = ordered.retain_ordered(20);
        assert_eq!(removed_fast, 4);
        assert_eq!(removed_ord, 4);

        let mut fast_metrics: Vec<i64> = fast.as_slice().iter().map(|s| s.metric).collect();
        let mut ord_metrics: Vec<i64> = ordered.as_slice().iter().map(|s| s.metric).collect();
        fast_metrics.sort();
        ord_metrics.sort();
        assert_eq!(fast_metrics, vec![25, 40, 90]);
        assert_eq!(fast_metrics, ord_metrics);
    }

    #[test]
    fn t17_retain_ordered_preserves_exact_sequence() {
        let mut buf = BoundedBatchBuffer::with_capacity(5).unwrap();
        for (idx, m) in [1, 50, 2, 70, 30].into_iter().enumerate() {
            buf.try_push(Sample {
                ts_ms: idx as u64,
                metric: m,
                flags: 0,
            })
            .unwrap();
        }
        let removed = buf.retain_ordered(30);
        assert_eq!(removed, 2);
        let seq: Vec<(u64, i64)> = buf.as_slice().iter().map(|s| (s.ts_ms, s.metric)).collect();
        assert_eq!(seq, vec![(1, 50), (3, 70), (4, 30)]);
    }

    #[test]
    fn t18_freeze_to_boxed_slice_frees_slack_and_shrinks_header() {
        let mut buf = BoundedBatchBuffer::with_capacity(32).unwrap();
        buf.try_push(Sample {
            ts_ms: 1,
            metric: 100,
            flags: 3,
        })
        .unwrap();
        buf.try_push(Sample {
            ts_ms: 2,
            metric: 200,
            flags: 1,
        })
        .unwrap();

        assert_eq!(buf.capacity(), 32);
        let frozen: Box<[Sample]> = buf.freeze();
        assert_eq!(frozen.len(), 2);
        assert_eq!(frozen[0].metric, 100);
        assert_eq!(frozen[1].metric, 200);
        assert_eq!(
            std::mem::size_of::<Box<[Sample]>>(),
            2 * std::mem::size_of::<usize>()
        );
    }

    #[test]
    fn t19_soa_batch_parity_with_aos_and_cache_density() {
        let aos = vec![
            Sample {
                ts_ms: 1,
                metric: 10,
                flags: 0b01,
            },
            Sample {
                ts_ms: 2,
                metric: -5,
                flags: 0b10,
            },
            Sample {
                ts_ms: 3,
                metric: 25,
                flags: 0b11,
            },
            Sample {
                ts_ms: 4,
                metric: 70,
                flags: 0b00,
            },
        ];
        let soa = SoaBatch::from_aos(&aos);
        assert_eq!(soa.len(), aos.len());
        assert_eq!(soa.timestamps().len(), soa.metrics().len());
        assert_eq!(soa.flags().len(), soa.metrics().len());
        assert_eq!(soa.sum_metrics(), aos.iter().map(|s| s.metric).sum::<i64>());
        assert_eq!(
            soa.count_flag(0b01),
            aos.iter().filter(|s| (s.flags & 0b01) != 0).count()
        );
        // SoA nén 8 phần tử `i64` trên 64 byte; AoS `Sample` cần 24 byte/phần tử (gấp 3 lần)
        assert_eq!(std::mem::size_of::<Sample>(), 24);
        assert_eq!(std::mem::size_of::<i64>(), 8);
    }

    #[test]
    fn t20_header_sizes_match_rust_abi_expectations() {
        let w = std::mem::size_of::<usize>();
        assert_eq!(std::mem::size_of::<Vec<i32>>(), 3 * w);
        assert_eq!(std::mem::size_of::<&[i32]>(), 2 * w);
        assert_eq!(std::mem::size_of::<&mut [i32]>(), 2 * w);
        assert_eq!(std::mem::size_of::<Box<[i32]>>(), 2 * w);
        assert_eq!(std::mem::size_of::<[i32; 4]>(), 16);
    }

    #[test]
    fn t21_vec_shrink_to_fit_releases_excess_capacity() {
        let mut v: Vec<i32> = Vec::with_capacity(512);
        v.extend(0..500);
        assert!(v.capacity() >= 512);
        v.truncate(5);
        v.shrink_to_fit();
        assert_eq!(v.len(), 5);
        assert!(v.capacity() < 512);
    }

    #[test]
    fn t22_slice_pattern_decomposition_boundaries() {
        fn ends_and_middle_count(s: &[i32]) -> Option<(i32, usize, i32)> {
            match s {
                [] => None,
                [only] => Some((*only, 0, *only)),
                [first, middle @ .., last] => Some((*first, middle.len(), *last)),
            }
        }

        assert_eq!(ends_and_middle_count(&[]), None);
        assert_eq!(ends_and_middle_count(&[9]), Some((9, 0, 9)));
        assert_eq!(ends_and_middle_count(&[1, 9]), Some((1, 0, 9)));
        assert_eq!(ends_and_middle_count(&[1, 2, 3, 4, 9]), Some((1, 3, 9)));
    }

    #[test]
    fn t23_error_display_and_mut_slice_view() {
        let mut buf = BoundedBatchBuffer::with_capacity(2).unwrap();
        assert_eq!(buf.max_capacity(), 2);
        buf.try_push(Sample {
            ts_ms: 1,
            metric: 10,
            flags: 0,
        })
        .unwrap();
        buf.as_mut_slice()[0].metric += 5;
        assert_eq!(buf.as_slice()[0].metric, 15);
        assert!(!SoaBatch::from_aos(buf.as_slice()).is_empty());
        assert!(SoaBatch::default().is_empty());
        assert!(BufferError::ZeroCapacity.to_string().contains("sức chứa"));
        assert!(BufferError::ArithmeticOverflow.to_string().contains("i64"));
    }
}
