# Chương 132: Động cơ LMAX Disruptor Thuần Safe Rust — Ring Buffers, Cache Padding & Diamond Audit (Safe-Rust LMAX Disruptor: Ring Buffers, Cache Padding & Micro-Batching)

> **Bối cảnh GAP v1.5.1 / Milestones M17 & M20 (`RUN-100..105`, `ADR-051`):** Phần lớn hệ thống Rust hiệu năng cao rơi vào cái bẫy dùng `unsafe` `SyncUnsafeCell` khi cài đặt *LMAX Disruptor*, mở toang rủi ro *data race* hoặc *Undefined Behavior* khó dò. Chương này trình bày thiết kế **Safe-Rust LMAX Disruptor** của GraphProtocol (`#![forbid(unsafe_code)]`, `0` crate ngoài trong [code/ch132/src/main.rs](./code/ch132/src/main.rs)): tận dụng **Smart Batching**, **`CachePadded<T>` (`#[repr(align(64))]`)** và cấu trúc **3-Lane Diamond Sequencer** để bứt tốc gấp nhiều lần `Mutex<VecDeque>` truyền thống mà hoàn toàn an toàn bộ nhớ.

## Giới thiệu & Mục tiêu học tập

Trong một Gateway xử lý sự kiện Agent tốc độ cao, các luồng công việc nóng liên tục va phải ba kẻ thù phần cứng và đồng thời:
1. **False Sharing (Chia sẻ giả dòng Cache)**: Hai biến nguyên tử `head` (của Consumer) và `tail` (của Producer) nằm cạnh nhau trong cùng một *cache line 64 byte* ép các lõi CPU phải liên tục vô hiệu hóa bộ đệm L1 qua giao thức MESI dù chúng sửa hai biến hoàn toàn khác nhau!
2. **Tranh chấp Khóa đơn (`Mutex<VecDeque>`) & Phát sóng chậm (Head-of-Line Blocking)**: Dùng một `Mutex` bọc hàng đợi chung khiến Producer và toàn bộ Consumer giành nhau một ổ khóa cho từng gói tin; còn một subscriber chậm kết nối mạng có thể làm nghẽn toàn bộ luồng phát.
3. **Chi phí fsync/WAL tuyến tính & Dội truy vấn giống nhau**: Ghi kiểm toán đồng bộ trên đường đi nóng khiến độ trễ đuôi (*tail latency*) dựng đứng; còn `N` lời gọi đọc lặp lại trong cùng một tick lại dồn thẳng xuống backend.

Bảng đối chiếu các cơ chế trong [code/ch132/src/main.rs](./code/ch132/src/main.rs) với số liệu đo kiểm thực tế từ **GraphProtocol Milestone M17**:

| Thành phần (`ch132`) | Vai trò kiến trúc (`ADR-051`) | Số liệu thực chứng GAP M17 |
|---|---|---|
| `CachePadded<T>`, `WaitStrategy`, `SequenceBarrier` | Căn lề 64B, 4 chiến lược chờ (`Blocking..BusySpin`) | Loại bỏ false sharing & điều phối rào chắn đa tầng |
| `SpscRing` & `MpscRing` | Hàng đợi vòng `2^k` kèm `drain_batch` (`Smart Batching`) | `SpscRing`: **`2,600,810.4 ops/s`**; `MpscRing 4P-1C`: **`1,677,582.6 ops/s`** |
| `SpmcBroadcastRing` | Phát 1-N độc lập + phát hiện trễ `RecvError::Lagged` | **`7,610,179.0 ops/s`** (`2.67x` vs `Mutex<VecDeque>`, `354 ns` p50) |
| `NonBlockingAuditSequencer` (Diamond 3 làn) | 3 làn MPSC (`Gatekeeper/Executor/Policy`) -> WAL hash | **`748,157.2 ops/s`** enqueue; **`32` batch cho `4,000` ghi (`125x`)** |
| `DisruptorSubscriptionHub` | Fanout cô lập tenant, `@pii` mask + Cancel-on-Drop (`INV-12`) | Tự động dọn subscriber khi guard rời scope |
| `MicroBatchCoalescer` | Gom đọc theo `(tenant, generation, op, args)` | **`128` ops trên `2` tenant -> `8` dispatch (`93.75%`)**, fail-closed `Mutation` |

---

## 1. CachePadded, WaitStrategy & SequenceBarrier

CPU không đọc ghi từng byte riêng lẻ từ RAM mà nạp từng khối cố định gọi là **Cache Line** (thường `64 byte` trên x86_64 và hầu hết ARM64). Nếu viết `struct NaiveRing { head: AtomicU64, tail: AtomicU64 }`, hai biến `head` (8B) và `tail` (8B) ngồi chung một dòng 64B: mỗi lần Core 0 cập nhật `tail`, phần cứng buộc Core 1 mất sạch đường cache chứa `head` (*cache-line ping-pong*).

Giải pháp thuần Safe Rust trong `ch132` cực kỳ súc tích:

```text
  Bộ nhớ KHÔNG căn lề (False Sharing):
  [ head (8B) | tail (8B) | ... 48B ... ]  <-- Core 0 & Core 1 giằng co 1 cache line!

  Bộ nhớ CÓ #[repr(align(64))] CachePadded<AtomicU64>:
  [ CachePadded(head) : 64 byte tách biệt ]  <-- Chỉ Producer ghi
  [ CachePadded(tail) : 64 byte tách biệt ]  <-- Chỉ Consumer ghi
```

Bên cạnh bố trí bộ nhớ, **`WaitStrategy`** cung cấp bốn mức đánh đổi giữa độ trễ và tiêu thụ CPU:
- **`BusySpin`**: Gọi `std::hint::spin_loop()`, độ trễ nhỏ nhất (nano-giây), phù hợp core chuyên dụng.
- **`Yield`**: Nhường lát cắt thời gian OS (`thread::yield_now()`).
- **`Adaptive`** (mặc định trong GAP M17): Xoay nhẹ 32 vòng -> `yield` đến vòng 64 -> ngủ `50 us`, cân bằng hoàn hảo giữa tốc độ và tiết kiệm điện khi hàng đợi rảnh.
- **`Blocking`**: Dùng `Mutex` + `Condvar::wait_timeout`, mức CPU bằng `0%` khi nhàn rỗi.

Còn **`SequenceBarrier`** theo dõi danh sách các `SequenceCursor` tiền nhiệm và trả về `minimum_available()` — tức chỉ số lớn nhất mà **tất cả** nhánh đầu nguồn đều đã hoàn thành xong, giúp dựng các đồ thị xử lý nhiều giai đoạn (*Pipeline DAG*) mà không cần cấp phát thêm hàng đợi trung gian.

---

## 2. Smart Batching trên SpscRing, MpscRing & SpmcBroadcastRing

Tại sao vòng đệm Disruptor an toàn bộ nhớ (`#![forbid(unsafe_code)]`) với khóa nhỏ từng slot vẫn có thể bứt tốc tới **hàng triệu tác vụ/giây** (`2.6M`–`7.6M ops/s`)? Câu trả lời nằm ở hai nguyên lý:

1. **Dung lượng lũy thừa của 2 (`next_power_of_two_min2`)**: Thay vì phép chia lấy dư `% capacity` tốn ~15–40 chu kỳ CPU, chỉ số vòng được tính bằng một lệnh bit **`(seq as usize) & (cap - 1)`** trong đúng `1` chu kỳ!
2. **Smart Batching (`drain_batch` & `try_recv_batch`)**: Thay vì lấy từng gói rồi quay lại chờ fence bộ nhớ, Consumer đọc `tail` một lần (`Ordering::Acquire`) để biết toàn bộ số phần tử sẵn sàng `[head..tail]`, lấy trọn một lô tối đa `max_items` rồi cập nhật `head` một lần duy nhất (`Ordering::Release`). Chi phí đồng bộ hóa $O(1)$ chia đều cho cả lô thay vì trả trên từng phần tử.

Trong **`MpscRing` (nhiều Producer đồng thời — 1 Consumer)**, các Producer đặt chỗ không khóa bằng vòng CAS trên `write_claim`, viết dữ liệu vào slot `idx`, rồi nâng `ready_seq = cur + 1`. Consumer chỉ gom lô liên tiếp tại những vị trí `ready_seq == head + 1`, bảo đảm dù luồng 2 viết xong trước luồng 1 một phần nghìn mili-giây, **thứ tự FIFO theo số thứ tự vé claim vẫn chuẩn xác 100%**.

Trong **`SpmcBroadcastRing` (1 Producer — K Subscribers)**, Producer không bao giờ đợi ai! Mỗi `BroadcastSubscriber` giữ `cursor` riêng cho riêng mình:
- Nếu Consumer A đọc chậm bị Producer quay hết một vòng bộ đệm đè mất dữ liệu cũ, Consumer A phát hiện khoảng trễ qua `tail - cursor > capacity` và nhận **`Err(RecvError::Lagged { missed })`**, tự nhảy tới mốc hợp lệ sớm nhất để đọc tiếp, trong khi Consumer B nhanh vẫn đạt tốc độ tối đa (**`7.61M ops/s`** ở 1P-4C trong benchmark GAP M17!).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Tại sao `MpscRing::drain_batch` bắt buộc kiểm tra `slots[idx].ready_seq.load(Ordering::Acquire) != head + 1` thay vì chỉ so sánh `read_head < write_claim`?

**Phân tích:** Trong môi trường đa luồng (nhiều Producer), bước `compare_exchange` nâng `write_claim` từ `10` lên `11` chỉ mới là **giữ chỗ (claim ticket)**, luồng giữ vé `10` có thể bị OS tạm ngưng (*preempted*) ngay trước khi ghi xong `slots[10].data` trong khi luồng giữ vé `11` đã chạy xong trước! Nếu Consumer chỉ dựa vào `write_claim == 12` để đọc slot `10`, nó sẽ đọc nhầm `None` hoặc giá trị cũ! Cờ `ready_seq` với `Ordering::Release` ở Producer khớp cặp `Ordering::Acquire` ở Consumer lập nên quan hệ *happens-before* chứng minh slot đã viết hoàn chỉnh trước khi đọc.

</details>

---

## 3. Diamond NonBlockingAuditSequencer & DisruptorSubscriptionHub (INV-12)

Khi ghép các ring buffer lại với nhau, GraphProtocol tạo nên hai hệ thống con thiết yếu trên đường dẫn thực thi:

### Kiến trúc Kim cương 3 làn cho Kiểm toán (`NonBlockingAuditSequencer` — `ADR-051`)
Thay vì để hàng chục luồng công việc khóa lẫn nhau trên một tệp log kiểm toán SHA-256 duy nhất:

```text
  Lane 0 (Gatekeeper) --[MpscRing]--> \
  Lane 1 (Executor)   --[MpscRing]-->  +---> flush_coalesced() ---> SHA-256 WAL Batches
  Lane 2 (Policy)     --[MpscRing]--> /      (125x batching: 4,000 events -> 32 commits)
```

Mỗi tác nhân đẩy sự kiện vào 1 trong 3 làn `MpscRing` không chặn (*non-blocking enqueue* đạt `748,157.2 ops/s` ở GAP M17). Luồng ghi nền gom đồng loạt cả 3 làn qua `flush_coalesced()`, đóng gói tối đa `max_batch_per_commit` (ví dụ `125`) sự kiện vào **một bản ghi WAL băm nối tiếp SHA-256**, biến `4,000` lượt ghi đơn lẻ thành đúng `32` lô (`98,593.5 ops/s` ghi bền vững mà chuỗi kiểm toán `verify_wal_chain` vẫn liền mạch từng bit!).

### `DisruptorSubscriptionHub` & Cancel-on-Drop (`INV-12`)
Một lỗi rò rỉ tài nguyên kinh điển trong hệ thống GraphQL Subscriptions / SSE là client ngắt kết nối đột ngột nhưng slot đăng ký vẫn nằm mãi trong danh sách phát sóng làm đầy bộ nhớ.
**`SubscriptionGuard` trong `ch132`** thực thi bất biến **`INV-12` (Cancel-on-Drop)** bằng cơ chế RAII của Rust:
- Ngay khi `SubscriptionGuard` rời khỏi tầm vực (`Drop::drop`), cờ `active` chuyển sang `false` và ID của subscriber bị gỡ sạch khỏi bảng `subscribers` ngay lập tức.
- Khi phát sự kiện (`publish_event`), Hub đồng thời **lọc theo `tenant_id`**, **che trường `@pii` (`[REDACTED]`)** và **esc/gắn khung `<gap:untrusted>`** trước khi đẩy vào `SpscRing` riêng của từng subscriber.

```rust,ignore
// ❌ PHẢN MẪU: Trả về handle thô thiếu Drop -> rò rỉ subscriber mãi mãi khi request bị hủy!
fn subscribe_leaky(hub: &mut Vec<SpscRing<String>>) -> usize {
    hub.push(SpscRing::with_capacity(64, WaitStrategy::Adaptive));
    hub.len() - 1 // Nếu caller panic hoặc ngắt kết nối sớm, slot này không bao giờ được xóa!
}
```

```rust
// ✅ CHUẨN GAP INV-12: Dùng RAII SubscriptionGuard để tự hủy khi biến ra khỏi scope.
pub fn scoped_stream_sample(hub: &DisruptorSubscriptionHub) -> usize {
    {
        let _guard = hub.subscribe("acme", "orders.", 16);
        assert_eq!(hub.active_count(), 1);
    } // Drop chạy tại đây -> active_count() lập tức trở về 0!
    hub.active_count()
}
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Trong `DisruptorSubscriptionHub::publish_event`, nếu một subscriber chậm làm đầy `sub.queue` (`try_push` trả về `Err(RingError::Full)`), tại sao Hub chấp nhận bỏ qua gói cho riêng subscriber đó thay vì dùng vòng lặp chặn chờ?

**Phân tích:** Nếu `publish_event` giữ khóa danh sách `subscribers` hoặc chặn đợi `sub.queue` trống chỗ cho một client bị treo mạng, toàn bộ những client khác (thậm chí ở các tenant khác!) sẽ bị đứng hình theo (*Cascading Backpressure Stall*). Không chặn trên đường phát sóng kết hợp hàng đợi riêng từng subscriber giữ độ trễ ổn định cho đa số kết nối lành mạnh.

</details>

---

## 4. MicroBatchCoalescer — Gom nhóm Vi mô An toàn Tenant

Khi hàng trăm tác vụ con trong một đồ thị agent cùng gửi một truy vấn đọc giống hệt nhau trong cùng một mili-giây (*micro-batch window*), **`MicroBatchCoalescer`** gộp chúng lại chỉ còn một lượt gọi upstream duy nhất — tương tự phép đo M17 của GraphProtocol khi gom **`128` truy vấn trên `2` tenant xuống còn `8` lần gọi backend (giảm `93.75%`)**.

Tuy nhiên, việc gộp nhóm (*request coalescing*) cực kỳ nguy hiểm nếu làm thiếu 3 chốt chặn sau:
1. **Khóa nhóm bắt buộc chứa `(tenant_id, generation, op_id, args_canonical)`**: Truy vấn của `tenant-a` và `tenant-b` (hoặc khác thế hệ schema `generation`) **không bao giờ** dùng chung kết quả — loại trừ rò rỉ dữ liệu xuyên tenant!
2. **Fail-closed tuyệt đối với mọi `OpClass::Mutation`**: Hai yêu cầu rút tiền `wallet.debit(amt=50)` giống hệt nhau là hai giao dịch độc lập, **tuyệt đối không bao giờ được gộp thành một**! Mọi `Mutation` luôn đi thẳng (`mutations_bypassed`), mỗi request gọi upstream riêng.
3. **Phân phối kết quả theo từng `request_id`**: Giữ chính xác ánh xạ đầu ra trả về từng người gọi trong wave.

### Bản vá gia cố đồng thời Milestone M20 (GAP v1.5.1): PublishGuard, StoreLoad Fence & Multi-Dep Barrier

Bản vá **`GAP v1.5.1` (`M20`, commit `30953767e3`)** đóng bốn lỗi đồng thời tinh vi trong `gap-core::ring`:
1. **`PublishGuard` trên `SpmcBroadcastRing::publish`**: dùng cờ nguyên tử `publishing` kèm guard RAII để tuần tự hóa nhiều publisher đồng thời, đảm bảo nội dung `slot` luôn được ghi **trước khi** tăng `tail` (`Release`), triệt tiêu khả năng subscriber đọc phải slot dở dang.
2. **`ParkSignal` với rào `SeqCst` StoreLoad & `AtomicUsize`**: thay `AtomicBool` dễ bị mất tín hiệu (*lost wakeup*) bằng bộ đếm waiter RAII `WaiterGuard` + `fence(Ordering::SeqCst)` trước khi kiểm tra số waiter.
3. **Đánh thức `SequenceBarrier` đa phụ thuộc**: `SequenceCursor` giữ danh sách `Weak<ParkSignal>` để khi **bất kỳ** con trỏ đầu nguồn nào tiến lên (`store`/`fetch_add_one`), barrier đều tỉnh dậy kiểm tra lại `minimum_available()`.
4. **An toàn số học `Instant::checked_add` & `saturating_sub`**: `wait_for_timeout` không panic với `Duration::MAX`, còn `SpscRing::try_push`/`MpscRing::try_push` dùng `saturating_sub` chống tràn ngược khi tranh chấp cao.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Điều gì sẽ xảy ra nếu `MicroBatchCoalescer` dùng khóa gộp chỉ gồm `(op_id, args_canonical)` mà bỏ quên `tenant_id` và `generation`?

**Phân tích:** Đó là thảm họa bảo mật nghiêm trọng! Nếu Tenant A (không có quyền hoặc nhìn bảng giá khác) và Tenant B cùng gọi `pricing.get(tier=pro)` trong cùng 1 wave, Tenant A có thể nhận trọn bản ghi nội bộ của Tenant B từ kết quả gộp! Ngoài ra nếu vừa nâng cấp `generation` schema từ `1` lên `2`, việc gộp chung 2 thế hệ sẽ trả định dạng trường cũ cho người gọi đã ghim thế hệ mới.

</details>

---

## Bảng lỗi thường gặp & Cách xử lý

| Triệu chứng / Lỗi (`RingError`, `RecvError`, Race Logic) | Nguyên nhân gốc rễ | Giải pháp chuẩn GAP v1.5.1 |
|---|---|---|
| Thông lượng đa luồng tụt thảm hại dù ít tranh chấp Mutex | False Sharing giữa `head` và `tail` trên cùng dòng cache 64B | Bọc các con trỏ nóng bằng `#[repr(align(64))] CachePadded<T>` |
| Consumer đọc nhầm slot `None` trong `MpscRing` | Bỏ qua biến `ready_seq` (`Release/Acquire`) sau khi CAS ticket | Kiểm tra `ready_seq == head + 1` trước khi lấy phần tử khỏi slot |
| Nhận `RecvError::Lagged { missed }` liên tục ở Subscriber | Tốc độ đọc chậm hơn Producer quay trọn một vòng `capacity` | Tăng dung lượng ring lũy thừa 2 và chuyển sang `try_recv_batch` |
| Số lượng subscriber tăng vô hạn, tràn RAM sau vài giờ chạy | Thiếu cơ chế hủy đăng ký khi socket/luồng con ngắt sớm | Dùng RAII `SubscriptionGuard` thực thi `Drop` theo bất biến `INV-12` |
| Gộp nhầm 2 lệnh ghi `Mutation` thành 1 làm mất giao dịch | Coalescer gộp mù quáng mọi request trùng tên & tham số | Phân biệt `OpClass::Query` vs `Mutation` và fail-closed mọi đột biến |

---

## Bài tập thực hành

### Bài tập 1: Bộ điều phối sự kiện Multi-Lane ghi xuống Diamond Audit

Viết hàm `record_batch_events(seq: &NonBlockingAuditSequencer, tenant: &str, ops: &[&str]) -> (usize, u64, usize)` đẩy toàn bộ danh sách `ops` xoay vòng qua 3 làn `(idx % 3) as u8`, rồi gọi `flush_coalesced()` và trả về `(pushed_count, total_committed, wal_batches)`.

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn record_batch_events(
    seq: &NonBlockingAuditSequencer,
    tenant: &str,
    ops: &[&str],
) -> (usize, u64, usize) {
    let mut pushed = 0usize;
    for (idx, op) in ops.iter().enumerate() {
        let ev = AuditEventRecord {
            lane_id: (idx % 3) as u8,
            seq_hint: idx as u64,
            tenant_id: tenant.to_string(),
            op_id: (*op).to_string(),
            ok: true,
        };
        if seq.record(ev).is_ok() {
            pushed += 1;
        }
    }
    let _ = seq.flush_coalesced();
    let (total, batches) = seq.wal_stats();
    (pushed, total, batches)
}

#[cfg(test)]
mod ex1_tests {
    use super::*;

    #[test]
    fn multi_lane_batch_flush_verifies_chain() {
        let seq = NonBlockingAuditSequencer::new(64, 4);
        let ops = vec!["a", "b", "c", "d", "e", "f", "g", "h"];
        let (pushed, total, batches) = record_batch_events(&seq, "acme", &ops);
        assert_eq!(pushed, 8);
        assert_eq!(total, 8);
        assert_eq!(batches, 2);
        assert!(seq.verify_wal_chain());
    }
}
```

</details>

### Bài tập 2: Đồng bộ hóa Pipeline 2 tầng bằng `SequenceBarrier`

Viết hàm `run_two_stage_barrier_demo(count: u64) -> Result<u64, BarrierTimeout>` tạo hai con trỏ `stage_a` và `stage_b`, khởi tạo `SequenceBarrier::new(vec![stage_a.clone(), stage_b.clone()], WaitStrategy::BusySpin)`. Cập nhật `stage_a` lên `count` và `stage_b` lên `count - 1`, kiểm tra rằng barrier chưa vượt ngưỡng `count`, sau đó nâng `stage_b` lên `count` và gọi `wait_for(count, 4)`.

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn run_two_stage_barrier_demo(count: u64) -> Result<u64, BarrierTimeout> {
    if count == 0 {
        return Ok(0);
    }
    let stage_a = Arc::new(SequenceCursor::new(0));
    let stage_b = Arc::new(SequenceCursor::new(0));
    let barrier = SequenceBarrier::new(
        vec![Arc::clone(&stage_a), Arc::clone(&stage_b)],
        WaitStrategy::BusySpin,
    );
    stage_a.store(count);
    stage_b.store(count - 1);
    assert!(barrier.wait_for(count, 2).is_err());

    stage_b.store(count);
    barrier.wait_for(count, 4)
}

#[cfg(test)]
mod ex2_tests {
    use super::*;

    #[test]
    fn two_stage_barrier_waits_for_slowest_branch() {
        assert_eq!(run_two_stage_barrier_demo(10), Ok(10));
    }
}
```

</details>

### Bài tập 3: Lọc & gom nhóm Wave an toàn giữa `Query` và `Mutation`

Viết hàm `measure_collapse_ratio_pct(requests: &[CoalesceRequest]) -> usize` chạy `MicroBatchCoalescer::execute_wave` với mock upstream và tính phần trăm giảm số lần gọi upstream `((total - dispatches) * 100) / total` (trả `0` nếu `total == 0`).

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn measure_collapse_ratio_pct(requests: &[CoalesceRequest]) -> usize {
    if requests.is_empty() {
        return 0;
    }
    let report = MicroBatchCoalescer::execute_wave(requests, |r| format!("ok:{}", r.op_id));
    ((report.total_requests - report.upstream_dispatches) * 100) / report.total_requests
}

#[cfg(test)]
mod ex3_tests {
    use super::*;

    #[test]
    fn collapse_ratio_calculation() {
        let mut reqs = Vec::new();
        for i in 0..20u64 {
            reqs.push(CoalesceRequest {
                request_id: i,
                tenant_id: "t1".into(),
                generation: 1,
                op_class: OpClass::Query,
                op_id: "q.read".into(),
                args_canonical: "k=1".into(),
            });
        }
        assert_eq!(measure_collapse_ratio_pct(&reqs), 95);
    }
}
```

</details>

---

## Tài liệu gốc & Đọc thêm

1. `vnknowledge2014/GraphProtocol` (`GAP v1.4.0` / Milestone M17, Apache-2.0) — *spec/18-lmax-high-throughput.md (`RUN-100..105`, `ADR-051`) & bench/results/m17*.
2. Martin Thompson, Dave Farley, Michael Barker, Patricia Gee & Andrew Stewart — *LMAX Disruptor: High performance alternative to bounded queues for exchanging data between concurrent threads* (LMAX Technical Paper, 2011).
3. Mara Bos — *Rust Atomics and Locks: Low-Level Concurrency in Practice* (O'Reilly, 2023): phân tích `Acquire/Release` memory ordering và ngăn False Sharing trong Rust.
4. Tiếp theo: [Chương 133: Capstone V — Giao thức Nhị phân GAPB, Two-Tier Fast-Path & Hot-Toggle Transports](./chuong_133.md).
