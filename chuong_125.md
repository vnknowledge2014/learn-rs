# Chương 125: Đồng thời Tầng thấp — Atomics, Thứ tự Bộ nhớ, Pin & Cấu trúc Không Khóa (Low-Level Concurrency: Atomics, Memory Ordering & Lock-Free)

> **Phạm vi thực thi (Hardware & Môi trường thực):** Mọi nguyên thủy đồng thời trong chương này (`SpinLock<T>`, `OneShotSlot<T>`, `MiniArc<T>`, `TaggedTreiberStack<T>`, `SeqSnapshot`, `SelfRefBuffer`) chạy trực tiếp trên luồng hệ điều hành (`std::thread`) và lệnh nguyên tử phần cứng thực (`x86-64` TSO / `ARM64` LSE) với `0` crate ngoài. Trong sản xuất, hãy ưu tiên `std::sync::{Mutex, Arc, OnceLock}`, `parking_lot` hoặc `crossbeam-epoch`; chương này giải phẫu tầng dưới để bạn tự thiết kế nguyên thủy khi khóa hệ điều hành không đáp ứng được ràng buộc thời gian thực hoặc nhúng. Kiểm chứng sâu hơn mọi thuật toán `unsafe`/atomic có thể chạy kết hợp công cụ **Miri** (`cargo +nightly miri test` phát hiện UB Stacked Borrows / Tree Borrows) và **Loom** (duyệt vét cạn mọi lịch xen kẽ bộ nhớ yếu).

## Giới thiệu & Mục tiêu học tập

Ở [Chương 49](./chuong_49.md)–[Chương 50](./chuong_50.md), chúng ta dùng `Arc<Mutex<T>>` và kênh `mpsc` như những hộp đen an toàn; đến [Chương 74](./chuong_74.md) và [Chương 80](./chuong_80.md), ta thấy `False Sharing` trên đường cache 64 byte làm chậm thông lượng đa nhân tới hơn `6x`. Nhưng ngay cả khi đã cô lập bộ nhớ, nếu muốn tự xây dựng một khóa xoay không phân bổ heap, một con trỏ đếm tham chiếu, hay một ngăn xếp không khóa (lock-free stack), lập trình viên phải đối mặt trực tiếp với **ba tầng cạm bẫy** mà trình biên dịch không thể tự suy diễn thay bạn:

1. **Sắp xếp lại lệnh (Reordering) của cả trình biên dịch lẫn phần cứng**: Không có *Total Global Order* cho mọi biến trong RAM. Trình biên dịch `rustc`/LLVM được quyền hoán đổi hai phép đọc/ghi độc lập; CPU `x86-64` giữ bộ đệm ghi (Store Buffer) làm phép đọc xảy ra *trước* phép ghi nằm ngay trên nó; CPU `ARM64` (như Apple Silicon) còn cho phép đảo cả Load-Load lẫn Store-Store trừ phi có hàng rào đồng bộ tường minh.
2. **Quản trị vòng đời & Drop Check ở tầng `unsafe`**: Khi dùng `UnsafeCell<MaybeUninit<T>>` và `NonNull<T>`, trình biên dịch giao toàn bộ trách nhiệm chứng minh "không rò rỉ tài nguyên (leak), không giải phóng kép (double-drop), không đọc rác chưa khởi tạo" cho bạn — bao gồm cả khi một luồng panic giữa chừng.
3. **Vấn đề ABA & Ràng buộc bất động (`Pin`)**: Một phép `compare_exchange` chỉ so sánh *giá trị tại thời điểm đọc*; nếu ô nhớ bị đọc `A`, đổi sang `B`, rồi quay lại `A`, CAS vẫn tưởng bộ nhớ chưa từng đổi. Tương tự, các `Future` bất đồng bộ tự tham chiếu địa chỉ nội bộ sẽ hỏng hoàn toàn nếu bị di chuyển trên stack sau khi khởi tạo con trỏ ngược.

Chương này xây dựng từng bước toàn bộ sáu nguyên thủy cốt lõi trong [code/ch125/src/main.rs](./code/ch125/src/main.rs), được bảo chứng bằng `29` bài kiểm thử đơn vị và stress test đa luồng:

| Thành phần trong `ch125` | Vai trò cốt lõi | Ràng buộc `Ordering` & Tính chất An toàn |
|---|---|---|
| `SpinLock<T>` & `SpinLockGuard<'a, T>` | Khóa xoay TTAS dùng `spin_loop()` | CAS `Acquire` → `Guard::drop` `Release`; guard `!Send` via `PhantomData<*const ()>` |
| `OneShotSlot<T>` & `oneshot_channel` | Kênh gửi một lần trên `MaybeUninit<T>` | Máy trạng thái `0..=3` nguyên tử; `Drop` dọn đúng `T` khi còn ở `OS_READY` |
| `MiniArc<T>` | Bộ đếm tham chiếu nguyên tử `NonNull` | `Clone`: `Relaxed`; `Drop`: `fetch_sub(Release)` + `fence(Acquire)` trước `Box::from_raw` |
| `TaggedTreiberStack<T>` | Ngăn xếp không khóa trên arena | Đóng gói `(gen_tag: u32, idx: u32)` vào `AtomicU64` chống ABA; không rò rỉ heap |
| `SeqSnapshot` | Bộ đọc lạc quan kiểu SeqLock (Boehm 2012) | Thanh ghi `AtomicU64` + bộ đếm chẵn/lẻ `seq` + `fence(Acquire)` UB-free |
| `SelfRefBuffer` | Bộ đệm nội tuyến `[u8; 64]` tự tham chiếu | `_pin: PhantomPinned` ép `!Unpin`; cố định địa chỉ qua `Pin<Box<Self>>` |

Mục tiêu học tập:
- Hiểu chính xác quan hệ *Happens-Before* và *Synchronizes-With* trên mô hình bộ nhớ C++20/Rust (`Relaxed`, `Acquire`, `Release`, `AcqRel`, `SeqCst`).
- Viết thành thạo khóa `SpinLock<T>` theo chiến lược TTAS để tránh bão thông điệp MESI Read-For-Ownership.
- Tự cài đặt `OneShotSlot<T>` và `MiniArc<T>` với chứng minh `// SAFETY:` chặt chẽ, không rò rỉ hay giải phóng kép.
- Giải quyết bài toán ABA bằng thẻ thế hệ (`TaggedTreiberStack`) và hiểu cơ chế bất động `Pin<Box<T>>` + `PhantomPinned`.

---

## 1. Tại sao Atomics không "đồng bộ tức thì"? — Mô hình Bộ nhớ & Happens-Before

Sai lầm phổ biến nhất của kỹ sư mới chuyển từ khóa mutex sang `std::sync::atomic` là hình dung toàn bộ CPU đọc ghi vào một thanh RAM duy nhất theo thứ tự từng dòng mã nguồn. Thực tế, mỗi nhân CPU sở hữu **Store Buffer** và bộ đệm L1/L2 riêng; giữa thanh ghi và RAM tồn tại cả hai tầng sắp xếp lại lệnh:

```text
  Luồng Tác giả (Writer)                           Luồng Độc giả (Reader)
  ┌──────────────────────────────┐                 ┌──────────────────────────────┐
  │ 1. data.store(42, Relaxed)   │                 │ 3. while !ready.load(Acquire)│
  │                              │ Synchronizes-   │       { spin_loop(); }       │
  │ 2. ready.store(true, Release)│────────────────►│ 4. assert_eq!(               │
  └──────────────────────────────┘ With (edge)     │        data.load(Relaxed),   │
         │                                         │        42                    │
         ▼                                         │    );                        │
   [ Happens-Before (1 -> 2 -> 3 -> 4) ]           └──────────────────────────────┘
```

### Ý nghĩa chính xác của 5 mức `Ordering` trong Rust

1. **`Relaxed`**: Chỉ đảm bảo tính nguyên tử (không xé bit) và **Modification Order** (mọi luồng thống nhất một thứ tự thay đổi duy nhất cho *cùng một ô nhớ*), hoàn toàn **không** thiết lập quan hệ happens-before giữa hai biến khác nhau. Thích hợp cho bộ đếm thống kê thuần túy hoặc tăng bộ đếm tham chiếu trong `MiniArc::clone`.
2. **`Release` (dành cho Store & RMW)**: Phát hành một rào cản một chiều ngăn các thao tác đọc/ghi *trước* nó bị đẩy xuống *sau* phép lưu nguyên tử này. Tạo thành điểm khởi phát cho cạnh *Synchronizes-With*.
3. **`Acquire` (dành cho Load & RMW)**: Tiếp nhận đồng bộ từ một phép `Release` trên *cùng biến nguyên tử* (nếu đọc đúng giá trị vừa phát hành), ngăn mọi thao tác đọc/ghi *sau* nó bị đẩy ngược lên *trước* phép tải này.
4. **`AcqRel` (dành cho Read-Modify-Write)**: Kết hợp cả `Acquire` (khi đọc giá trị cũ) lẫn `Release` (khi ghi giá trị mới) trong cùng một lệnh nguyên tử như `compare_exchange` hoặc `fetch_sub`.
5. **`SeqCst` (Sequentially Consistent)**: Ngoài mọi đảm bảo của `AcqRel`, tất cả các thao tác `SeqCst` trên **mọi biến nguyên tử khác nhau** còn phải thuộc về một **Tổng thứ tự Toàn cục (Total Modification Order)** duy nhất được toàn hệ thống đồng thuận. Chỉ thực sự cần thiết trong các bài toán kiểm tra chéo hai biến độc lập (như thuật toán Dekker hoặc khóa hai phía).

Trên kiến trúc `x86-64` (Total Store Order — TSO), mọi phép Load mặc định đã có ngữ nghĩa tương đương `Acquire` và Store tương đương `Release`, nên phần cứng **không** đảo Load-Load, Store-Store hay Load-Store — duy chỉ **Store-Load** được phép đảo do hàng đợi Store Buffer. Trái lại, trên `ARM64` (`Apple M-series`, `Graviton`), cả bốn cặp đều có thể đảo: một lỗi dùng nhầm `Relaxed` thay vì `Release/Acquire` đôi khi chạy pass `100%` trên Intel/AMD trong máy phát triển, rồi sập ngẫu nhiên trên server ARM hoặc MacBook ARM!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét kịch bản kinh điển (Store Buffering / Litmus `SB`): khởi tạo `X = 0`, `Y = 0`.
- Luồng 1 chạy: `X.store(1, Release); let r1 = Y.load(Acquire);`
- Luồng 2 chạy: `Y.store(1, Release); let r2 = X.load(Acquire);`

Liệu kết quả `(r1, r2) == (0, 0)` có thể xảy ra không?

**Phân tích:** **CÓ THỂ XẢY RA.** `Release` và `Acquire` chỉ đồng bộ khi một luồng *đọc được* giá trị do luồng kia `Release`-store trên **cùng biến**. Ở đây Luồng 1 đọc `Y` trước khi Luồng 2 kịp flush `Y = 1` từ Store Buffer (vì trên x86-64, phép `Acquire` load không cản phép đọc `Y` nhảy lên trước phép `Release` store vào `X` ở cấp độ khác biến!), tương tự Luồng 2 đọc `X = 0`. Muốn cấm `(0, 0)`, cả bốn thao tác **bắt buộc** phải dùng `Ordering::SeqCst` để tạo hàng rào toàn cục (`MFENCE` / `DMB` hoặc `LDAR`/`STLR` theo thứ tự toàn phần).

</details>

---

## 2. SpinLock\<T\> & TTAS Backoff — Thiết kế Khóa xoay Không Đốt Cache

Trong hệ điều hành nhân thực hoặc mã vòng kín dưới micro-giây, chi phí gọi syscall ngủ luồng của `std::sync::Mutex` có thể đắt hơn chính đoạn critical section. `SpinLock<T>` giữ CPU quay tại chỗ bằng `AtomicBool` và cung cấp RAII guard:

```rust
pub struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

unsafe impl<T: Send> Sync for SpinLock<T> {}
unsafe impl<T: Send> Send for SpinLock<T> {}
```

Hai chi tiết kỹ thuật sống còn giúp `SpinLock<T>` đạt cả **tính đúng đắn Rust** lẫn **hiệu năng phần cứng**:

1. **Vòng lặp TTAS (Test-and-Test-and-Set)**: Nếu luồng chờ liên tục gọi `locked.swap(true, Acquire)` trong vòng `while`, mỗi lần lặp nó ép bộ điều khiển cache phát thông điệp *Invalidate / Read-For-Ownership* tới tất cả các nhân CPU khác để giành quyền ghi độc quyền đường cache — ngay cả khi khóa vẫn đang bị giữ! Bằng cách lồng vòng đọc `while self.locked.load(Ordering::Relaxed) { std::hint::spin_loop(); }`, nhân CPU chờ chỉ đọc bản sao trên cache L1 riêng ở trạng thái `Shared`, giữ nguyên băng thông liên kết cache và phát lệnh `PAUSE`/`YIELD` phần cứng (`spin_loop()`). Chỉ khi thấy `false` nó mới thực hiện một `compare_exchange_weak(..., Acquire, Relaxed)`.
2. **Tại sao `SpinLockGuard` phải mang `PhantomData<*const ()>`?** Nếu một kiểu `T` không `Send` được bảo vệ, hoặc ngay cả khi `T: Send` (như `MutexGuard` của `std`), việc gửi `Guard` sang luồng khác rồi `drop` ở luồng kia phá vỡ giả định đồng bộ của một số OS/lock-ownership checker (hoặc khiến guard của `!Send` không bị ép gửi đi). Con trỏ thô `*const ()` có đặc tính tự động `!Send` và `!Sync` (cẩn thận không phá `Sync` nếu muốn guard cho phép chia sẻ `&Guard` — ở đây cả `Send` lẫn `Sync` của guard đều được kiểm soát chặt).

```rust
impl<T> SpinLock<T> {
    pub fn lock(&self) -> SpinLockGuard<'_, T> {
        loop {
            if self
                .locked
                .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                return SpinLockGuard {
                    lock: self,
                    _not_send: PhantomData,
                };
            }
            while self.locked.load(Ordering::Relaxed) {
                std::hint::spin_loop();
            }
        }
    }
}
```

> **Lưu ý hiệu năng quan trọng:** `SpinLock` không có công bằng FIFO (fairness) và cực kỳ nguy hiểm trên hệ điều hành đa nhiệm ưu tiên nếu một luồng giữ spinlock bị OS preempt giữa chừng trong khi các nhân khác đốt 100% CPU chờ nó. Do đó, ở user-space đa mục đích, `SpinLock` chỉ thích hợp làm lớp ví dụ nguyên thủy hoặc khóa đoạn code vài chục nano-giây không bao giờ thực hiện I/O hay cấp phát bộ nhớ dài.

---

## 3. OneShotChannel\<T\> & Drop Check — Khởi tạo An toàn với `MaybeUninit<T>`

Khi hai luồng chỉ cần trao tay đúng một thông điệp `T` (tương tự `tokio::sync::oneshot`), ta muốn truyền tải trực tiếp vào một khe `MaybeUninit<T>` không bọc `Mutex<Option<T>>`. Tuy nhiên, nếu dùng một biến `ready: AtomicBool` đơn lẻ, điều gì xảy ra nếu *hai* luồng cùng gọi `send` hoặc `Receiver` đọc đúng lúc `Sender` mới ghi xong một nửa struct?

Giải pháp triệt để trong `code/ch125/src/main.rs` là **máy trạng thái 4 pha nguyên tử** trên `AtomicU8`:

```text
  OS_EMPTY (0) ──[CAS Relaxed]──► OS_WRITING (1) ──[write(T) + Release]──► OS_READY (2)
       │                                │                                       │
   send() lỗi                      đang ghi độc quyền                      try_recv()
   nếu != 0                        (Reader không chạm)                 [CAS Acquire -> 3]
                                                                                ▼
                                                                          OS_CONSUMED (3)
```

Hãy quan sát cách `Drop for OneShotSlot<T>` tránh cả **memory leak** lẫn **double-drop**:

```rust
impl<T> Drop for OneShotSlot<T> {
    fn drop(&mut self) {
        if *self.state.get_mut() == OS_READY {
            unsafe {
                self.message.get_mut().assume_init_drop();
            }
            *self.state.get_mut() = OS_CONSUMED;
        }
    }
}
```

- Vì `Drop::drop` nhận `&mut self`, phương thức `self.state.get_mut()` lấy trực tiếp `&mut u8` **không tốn bất kỳ hàng rào CPU nào** — bởi hệ thống kiểu Rust đã chứng minh tĩnh rằng không còn luồng nào khác đang giữ tham chiếu tới `OneShotSlot`.
- Nếu bên gửi đã ghi thành công (`OS_READY`) nhưng bên nhận bị hủy trước khi kịp `try_recv()`, `Drop` phát hiện `state == OS_READY` và gọi `assume_init_drop()`.
- Ngược lại, nếu bên nhận đã lấy `T` qua `assume_init_read()`, trạng thái đã chuyển thành `OS_CONSUMED` nên `Drop` bỏ qua, bảo đảm `T` không bị giải phóng hai lần (`double free`).
- Nếu bên gửi chưa từng gửi hoặc vừa panic trước khi ghi xong (`OS_EMPTY` / `OS_WRITING`), `Drop` cũng không động vào `MaybeUninit<T>` đang chứa rác chưa khởi tạo.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Trong `OneShotReceiver::recv_blocking(self)`, tại sao sau khi thấy `Arc::strong_count(&self.slot) == 1` ta vẫn phải gọi `return self.slot.try_recv();` thêm một lần nữa thay vì trả ngay `None`?

**Phân tích:** Đây là bẫy **"cửa sổ mất tín hiệu" (lost-signal race)**. Giả sử trình tự thực thi giữa hai luồng diễn ra như sau:
1. Bên nhận gọi `try_recv()` → thấy `OS_EMPTY`.
2. Bên gửi gọi `send(val)` → ghi `OS_READY` và `drop(tx)` (giảm `strong_count` xuống `1`).
3. Bên nhận kiểm tra `Arc::strong_count(&self.slot) == 1` → thấy đúng là `1`.

Nếu lúc này bên nhận trả ngay `None`, giá trị `val` vừa gửi ở bước 2 sẽ bị kẹt trong khe mãi mãi rồi bị hủy trong im lặng! Phép đọc `try_recv()` lần chót sau khi biết `tx` đã biến mất (`strong_count == 1`) khép kín hoàn toàn khe hở này.

</details>

---

## 4. MiniArc\<T\> — Tại sao `Drop` cần `fetch_sub(Release)` + `fence(Acquire)`?

Mỗi khi một bản sao `MiniArc<T>` bị hủy, bộ đếm tham chiếu giảm 1. Có một câu hỏi kinh điển từng làm đau đầu nhiều kỹ sư C++: nếu mọi luồng đều chỉ đọc `&T`, tại sao `Drop` lại cần thứ tự bộ nhớ mạnh hơn `Relaxed`?

Lý do nằm ở **lệnh giải phóng cuối cùng (`drop(Box::from_raw(ptr))`)**: luồng cuối cùng `K` chạy hàm hủy của `T` sẽ *ghi* vào vùng nhớ của `T` (và trả bộ nhớ về allocator). Do đó, **mọi phép đọc `&T` trên tất cả các luồng `1..K-1` trước đó phải xảy ra *trước* thời điểm `K` giải phóng bộ nhớ** — nếu không, CPU của luồng `A` có thể trì hoãn một phép đọc `&T` xuống *sau* khi luồng `K` đã tái cấp phát vùng heap đó cho đối tượng khác (Use-After-Free phần cứng!).

```rust
impl<T> Drop for MiniArc<T> {
    fn drop(&mut self) {
        if unsafe { self.ptr.as_ref().ref_count.fetch_sub(1, Ordering::Release) } != 1 {
            return;
        }
        fence(Ordering::Acquire);
        unsafe {
            drop(Box::from_raw(self.ptr.as_ptr()));
        }
    }
}
```

Thay vì dùng `Ordering::AcqRel` trên mọi lần `fetch_sub` (khiến các luồng `1..K-1` phải gánh hàng rào `Acquire` vô ích trên ARM64 dù chúng chẳng hề hủy dữ liệu), bản cài đặt chuẩn của `std::sync::Arc` chỉ phát hành `Release` khi giảm, rồi đặt **một hàng rào `fence(Ordering::Acquire)` duy nhất** ngay bên trong nhánh `prev == 1`. Trong mô hình C++20/Rust, `fetch_sub(Release)` tạo thành một **release sequence**, đồng bộ hóa trực tiếp toàn bộ tập `Release` của mọi luồng đã giảm bộ đếm trước đó với `fence(Acquire)` của luồng cuối cùng.

Ngoài ra, chú ý dòng bảo vệ chống tràn bộ đếm trong `Clone`:
```rust
if prev > usize::MAX / 2 {
    std::process::abort();
}
```
Nếu giữ `Clone` liên tục rồi `std::mem::forget` đủ `2^64` lần (hoặc `2^32` lần trên kiến trúc 32-bit), `fetch_add` có thể wrap-around về `0` hoặc `1`, dẫn tới Use-After-Free nghiêm trọng — đó là lý do `std::sync::Arc` luôn đặt ngưỡng dừng ở `isize::MAX`.

---

## 5. Vấn đề ABA & `TaggedTreiberStack<T>` (Lock-Free không rò rỉ Heap)

Ngăn xếp Treiber (R. Kent Treiber, 1986) là thuật toán lock-free kinh điển nhất: đỉnh ngăn xếp trỏ tới nút đầu danh sách liên kết đơn; `push` nối nút mới rồi CAS đỉnh; `pop` đọc `top -> next` rồi CAS đỉnh từ `top` sang `next`. Tuy nhiên, nếu viết ngây thơ bằng con trỏ thô và tái sử dụng ô nhớ ngay sau khi `pop`, ngăn xếp sẽ sập bởi **hiệu ứng ABA**:

```text
  Thời điểm t0 (Stack: [A] -> [B] -> [C]):
    Thread 1 muốn pop(): đọc top = A, đọc next = B ... (bị OS tạm dừng trước khi CAS!)

  Thời điểm t1 (Thread 2 chen vào):
    Thread 2 pop() -> lấy A ra
    Thread 2 pop() -> lấy B ra (B bị giải phóng hoặc sửa next thành rác!)
    Thread 2 tái sử dụng ô nhớ A, push(A) lên đỉnh: Stack lúc này [A] -> [C]

  Thời điểm t2 (Thread 1 tỉnh dậy và thực thi CAS):
    compare_exchange(expected = A, new = B)  ──► KHỚP ĐỊA CHỈ A! CAS THÀNH CÔNG!
    Kết quả: Stack trỏ đỉnh vào B (đã tự do/rác), toàn bộ phần tử C bị ĐỨT MẤT!
```

Trong giáo trình C/Rust cấp thấp, có ba cách giải quyết ABA & thu hồi bộ nhớ an toàn (SMR — *Safe Memory Reclamation*):
1. **Con trỏ/chỉ số gắn thẻ thế hệ (Tagged Pointer / Tagged Index)** — phù hợp cấu trúc dựa trên arena tĩnh (`TaggedTreiberStack<T>` trong `ch125`).
2. **Hazard Pointers** — mỗi luồng công bố con trỏ đang đọc vào một khe toàn cục trước khi giải phóng, tránh dùng `AtomicU64` phụ thuộc kích thước.
3. **Epoch-Based Reclamation (`crossbeam-epoch`)** — trì hoãn việc hủy ô nhớ sang epoch sau khi toàn bộ luồng đang hoạt động đã rời vùng tới hạn (throughput cao nhất trên dữ liệu cấp phát động).

Trong `code/ch125/src/main.rs`, `TaggedTreiberStack<T>` dùng **arena cố định dung lượng** với hai danh sách liên kết không khóa trên cùng một mảng `slots`: `data_head` và `free_head`. Mỗi đầu danh sách gói gọn `(gen_tag: u32, idx: u32)` vào một `AtomicU64` duy nhất:

```rust
#[inline]
fn pack_head(gen_tag: u32, idx: u32) -> u64 {
    ((gen_tag as u64) << 32) | (idx as u64)
}
```

Mỗi lần đẩy hoặc lấy một nút, `gen_tag` tăng thêm 1 (`wrapping_add(1)`). Dù khe nhớ `idx` được rút khỏi `data_head`, trả về `free_head`, rồi tái cấp phát quay lại đỉnh `data_head` ở chính vị trí `idx` cũ, cặp `(gen_tag, idx)` chắc chắn đã tăng ít nhất 2 đơn vị (trừ khi toàn bộ $2^{32} \approx 4{,}29$ tỷ thao tác chen ngang diễn ra trọn vẹn trong lúc một luồng ngủ ngay trước lệnh CAS). Nhờ hai danh sách nằm trọn trên mảng `Box<[StackSlot<T>]>`, phương thức `Drop` của `TaggedTreiberStack<T>` duyệt qua toàn bộ `data_head` một lượt duy nhất ở trạng thái `&mut self` để hủy mọi phần tử còn sót lại — đạt **0 byte rò rỉ bộ nhớ**, đã kiểm chứng bằng bài stress test `4` luồng x `100` phần tử (`drops == 400`).

Song song với `TaggedTreiberStack<T>`, `ch125` còn cài đặt **`SeqSnapshot`** theo mô hình **SeqLock UB-free của Hans Boehm (2012)**: thay vì cho luồng đọc chạm non-atomic vào `UnsafeCell` trong lúc luồng ghi sửa dữ liệu (điều về mặt hình thức vẫn là Data Race UB trong C++20/Rust ngay cả khi giá trị xé bị vứt bỏ), `SeqSnapshot` dùng các thanh ghi từ máy nguyên tử **`AtomicU64` (`Relaxed`)** kẹp giữa bộ đếm `seq` chẵn/lẻ và `fence(Acquire)`/`fence(Release)`. Nhờ vậy toàn bộ cài đặt SeqLock loại bỏ hoàn toàn `unsafe`, cho phép nhiều luồng đọc song song liên tục với luồng ghi mà không bao giờ xé đôi cặp `(a, b)` — đã kiểm chứng qua 20.000 lượt ghi xen 3 luồng đọc đồng thời.

---

## 6. `Pin<Box<T>>`, `!Unpin` & Bất biến Self-Referential nội tuyến (`SelfRefBuffer`)

Trong Rust thông thường, mọi giá trị đều có quyền **di chuyển tự do trong bộ nhớ** (`mem::swap`, trả từ hàm, đẩy vào `Vec` làm mảng heap mở rộng và `memcpy` sang vùng mới). Lưu ý tinh tế: một struct chỉ giữ `String` hay `Vec` thực ra chứa con trỏ ra heap riêng, nên *nếu* giữ `String` thì việc dời vỏ `struct` vẫn vô tình không làm gãy con trỏ trỏ vào heap của `String`. Để tái hiện trường hợp tự tham chiếu thực sự (như các máy trạng thái `async fn` lưu tham chiếu tới mảng byte nội bộ của chính struct đó), `SelfRefBuffer` lưu **mảng byte nội tuyến `buf: [u8; 64]`** ngay trong phần thân struct cùng con trỏ lát cắt `slice_ptr: NonNull<str>` chỉ thẳng vào `&buf[split_at..len]`. Nếu giá trị đó bị `mem::swap`, `slice_ptr` lập tức trỏ về địa chỉ ngăn xếp *cũ* (Use-After-Move / Dangling Pointer):

```text
  Khi bị di chuyển (KHÔNG Pin):
    Stack mới [buf: [..64 bytes..], slice_ptr ──┐]
                                                ▼
    Vùng cũ   [RÁC / đã ghi đè bởi biến khác!]   <── DANGLING POINTER!

  Khi ghim cố định (Pin<Box<SelfRefBuffer>>):
    Stack/Vec giữ Pin<Box> ──► Heap cố định [buf: [..64 bytes..], slice_ptr ─┐]
    (Vec resize chỉ memcpy 8 byte con trỏ Box)   ▲───────────────────────────┘
```

Cơ chế `Pin` của Rust kết hợp hai thành phần:
- **Marker `!Unpin` (`std::marker::PhantomPinned`)**: Hầu hết kiểu trong Rust tự động cài `Unpin` (tức "di chuyển an toàn ngay cả khi đang được Pin"). Thêm trường `_pin: PhantomPinned` vào struct khiến nó trở thành `!Unpin`: một khi gói trong `Pin<Box<SelfRefBuffer>>` hoặc `Pin<&mut SelfRefBuffer>`, **mã an toàn (`safe Rust`) bị cấm hoàn toàn lấy `&mut SelfRefBuffer`**, nên không thể gọi `std::mem::swap` hay di chuyển nó đi đâu cả.
- **Lớp bao `Pin<P>`**: Hợp đồng `Pin` bảo đảm vùng đích mà con trỏ `P` trỏ tới **không bao giờ bị di chuyển hay vô hiệu hóa bộ nhớ trước khi `Drop::drop` chạy xong**. Trong `SelfRefBuffer::new`:
  1. Trước hết cắt độ dài theo ranh giới UTF-8 (`floor_char_boundary`) tối đa `64` byte và cấp phát cố định trên heap qua `Box::into_pin(boxed)`.
  2. Dùng `Pin::get_unchecked_mut` (bước `unsafe` duy nhất) để tính `slice_ptr` trỏ vào `&mut_ref.buf[clamped_split..len]`.
  3. Từ đó về sau, `Pin<Box<SelfRefBuffer>>` có thể đặt vào `Vec`, `Vec` có thể resize liên tục, mà `tail_slice().as_ptr()` vẫn khớp chính xác `buf_addr() + split_at`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Điều gì xảy ra nếu `SelfRefBuffer` quên không đặt trường `_pin: PhantomPinned`, nhưng vẫn giữ hàm khởi tạo trả về `Pin<Box<Self>>`?

**Phân tích:** Vì mọi trường còn lại (`[u8; 64]`, `usize`, `NonNull<str>`) đều implement `Unpin`, trình biên dịch tự động coi `SelfRefBuffer: Unpin`! Khi đó, bất kỳ người dùng **safe Rust** nào cũng có thể gọi `Pin::into_inner(pinned)` hoặc `std::mem::swap(&mut *p1, &mut *p2)` thông qua `Pin::deref_mut` — đẩy cả mảng nội tuyến `buf` sang địa chỉ mới, kéo gãy lập tức con trỏ `slice_ptr` mà không hề cần một chữ `unsafe` nào! Vì vậy, bất kỳ cấu trúc tự tham chiếu nội tuyến `!Unpin` nào bắt buộc phải gắn `PhantomPinned` (hoặc dùng `std::pin::pin!` trên stack).

</details>

---

## Đối chiếu Lỗi Ngây thơ vs Thiết kế An toàn & Bảng Lỗi Biên Dịch

| Hạng mục | ❌ Cách làm ngây thơ (Dễ UB / Rớt hiệu năng) | ✅ Thiết kế chuẩn trong `ch125` |
|---|---|---|
| Chờ khóa `SpinLock` | Vòng lặp `swap(true, Acquire)` liên tục gây bão cache RFO | TTAS: đọc `load(Relaxed)` + `spin_loop()` trước khi CAS |
| Chia sẻ qua `Sync` | Ghi bừa `unsafe impl<T> Sync for SpinLock<T> {}` (thiếu `: Send`) | Bắt buộc `where T: Send` để tránh chuyển kiểu `!Send` như `Rc<T>` |
| Dọn rác `MiniArc` | Dùng `Ordering::Relaxed` trong `fetch_sub` | `fetch_sub(Release)` kết hợp `fence(Acquire)` duy nhất trước `Box::from_raw` |
| Con trỏ tự tham chiếu | Trả `Self` chứa `*const str` rồi di chuyển trong `Vec::push` | Gắn `_pin: PhantomPinned`, ghim qua `Box::into_pin` ngay lúc tạo |
| Giải phóng node Treiber | `Box::from_raw` ngay sau `pop` khi luồng khác đang đọc `next` | Arena tái sử dụng khe chỉ số kèm thẻ thế hệ `gen_tag` (`AtomicU64`) |

Bảng các lỗi biên dịch Rust (`rustc` / `clippy`) hay gặp nhất khi thiết kế đồng thời tầng thấp:

| Mã lỗi | Tình huống kích hoạt | Cách khắc phục dứt điểm |
|---|---|---|
| `E0277` (`T cannot be shared between threads safely`) | Gửi `SpinLockGuard<'_, T>` qua `thread::spawn` hoặc thiếu bound `Send`/`Sync` | Không gửi Guard qua luồng (`PhantomData<*const ()>`); thêm `unsafe impl Sync where T: Send` đúng chuẩn |
| `E0277` (`SelfRefBuffer cannot be unpinned`) | Gọi `Pin::get_mut()` hoặc `mem::swap()` lên `Pin<&mut SelfRefBuffer>` có `PhantomPinned` | Đây là cơ chế bảo vệ có chủ đích; dùng `Pin<&Self>` đọc bất biến hoặc `get_unchecked_mut` kèm `// SAFETY:` |
| `E0597` / `E0505` | Tạo tham chiếu mượn trực tiếp vào `UnsafeCell` sống vượt quá vòng đời Guard | Ràng buộc lifetime `'a` từ `&'a SpinLock<T>` gắn trực tiếp lên `SpinLockGuard<'a, T>` |
| `clippy::nonnull_unchecked_on_box_ptr` | Viết `unsafe { NonNull::new_unchecked(Box::into_raw(b)) }` trong Rust 2024 | Dùng `NonNull::from(Box::leak(b))` hoàn toàn safe, không cần `unsafe` |

---

## Bài tập Thực hành

> Mỗi bài tập dưới đây biên dịch và chạy kiểm chứng trực tiếp cùng toàn bộ API công khai của [code/ch125/src/main.rs](./code/ch125/src/main.rs). Hãy tự cài đặt trước khi mở lời giải.

### Bài tập 1: Đếm song song bằng `SpinLock<u64>` và `try_lock`

Viết hàm `accumulate_with_backoff(lock: &SpinLock<u64>, steps: u64) -> u64` thử chiếm khóa tối đa bằng `try_lock()` trước, nếu bận thì rơi về `lock()`, cộng dồn vào bộ đếm và trả về số lần phải quay chờ (miss `try_lock`). Đảm bảo hàm biên dịch sạch và kiểm tra đúng tổng tích lũy với 2 luồng.

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn accumulate_with_backoff(lock: &SpinLock<u64>, steps: u64) -> u64 {
    let mut contention_misses = 0u64;
    for _ in 0..steps {
        if let Some(mut guard) = lock.try_lock() {
            *guard += 1;
        } else {
            contention_misses += 1;
            let mut guard = lock.lock();
            *guard += 1;
        }
    }
    contention_misses
}

#[cfg(test)]
mod ex1_tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn verify_accumulate_with_backoff() {
        let lock = Arc::new(SpinLock::new(0u64));
        let l1 = Arc::clone(&lock);
        let l2 = Arc::clone(&lock);
        let h1 = thread::spawn(move || accumulate_with_backoff(&l1, 500));
        let h2 = thread::spawn(move || accumulate_with_backoff(&l2, 500));
        let _m1 = h1.join().unwrap();
        let _m2 = h2.join().unwrap();
        assert_eq!(*lock.lock(), 1_000);
    }
}
```

</details>

### Bài tập 2: Bộ đệm vòng đọc ảnh chụp nhất quán với `SeqSnapshot`

Xây dựng hàm `wait_for_target_sum(snap: &SeqSnapshot, min_sum: u64, max_spins: usize) -> Option<(u64, u64)>` đọc nhất quán từ `SeqSnapshot` cho đến khi `a + b >= min_sum` hoặc vượt quá `max_spins` lượt thử. Chứng minh `read_consistent()` không bao giờ nhìn thấy trạng thái xé giữa cặp `(a, b)`.

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn wait_for_target_sum(
    snap: &SeqSnapshot,
    min_sum: u64,
    max_spins: usize,
) -> Option<(u64, u64)> {
    for _ in 0..max_spins {
        let pair = snap.read_consistent();
        if pair.0.saturating_add(pair.1) >= min_sum {
            return Some(pair);
        }
        std::hint::spin_loop();
    }
    None
}

#[cfg(test)]
mod ex2_tests {
    use super::*;

    #[test]
    fn verify_wait_for_target_sum() {
        let snap = SeqSnapshot::new(10, 20);
        assert_eq!(wait_for_target_sum(&snap, 50, 8), None);
        snap.write(30, 25);
        assert_eq!(wait_for_target_sum(&snap, 50, 8), Some((30, 25)));
    }
}
```

</details>

### Bài tập 3: Kết hợp `TaggedTreiberStack<T>` và `OneShotChannel<T>` điều phối hoàn tất công việc

Viết hàm `collect_batch_via_oneshot(items: Vec<i32>) -> Vec<i32>` đẩy toàn bộ `items` vào một `TaggedTreiberStack<i32>`, gửi danh sách thu được sau khi pop hết qua `oneshot_channel`, và trả về mảng đã khôi phục phía `OneShotReceiver`. Kiểm chứng đúng thứ tự LIFO đảo ngược đầu vào.

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn collect_batch_via_oneshot(items: Vec<i32>) -> Vec<i32> {
    let stack = TaggedTreiberStack::with_capacity(items.len());
    for item in items {
        stack.push(item).expect("capacity equals input length");
    }
    let (tx, rx) = oneshot_channel();
    std::thread::spawn(move || {
        let mut popped = Vec::new();
        while let Some(v) = stack.pop() {
            popped.push(v);
        }
        tx.send(popped).expect("receiver alive");
    });
    rx.recv_blocking().expect("sender sent batch")
}

#[cfg(test)]
mod ex3_tests {
    use super::*;

    #[test]
    fn verify_collect_batch_via_oneshot() {
        assert_eq!(collect_batch_via_oneshot(vec![1, 2, 3, 4]), vec![4, 3, 2, 1]);
        assert_eq!(collect_batch_via_oneshot(Vec::new()), Vec::new());
    }
}
```

</details>

---

## Tài liệu gốc & Đọc thêm

1. Mara Bos — *Rust Atomics and Locks: Low-Level Concurrency in Practice* (O'Reilly Media, 2023): nguồn tham chiếu chính thống nhất cho mô hình `Acquire`/`Release`, `SpinLock`, `OneShot`, `Arc` và fence tối ưu hóa trong Rust.
2. R. Kent Treiber — *Systems Programming: Coping with Parallelism* (IBM Technical Report RJ 5118, 1986): bài báo gốc giới thiệu ngăn xếp không khóa Treiber và phân tích ABA.
3. Peter Sewell, Susmit Sarkar, Scott Owens, Francesco Zappa Nardelli, Magnus O. Myreen — *x86-TSO: A Rigorous and Usable Programmer's Model for x86 Multiprocessors* (Communications of the ACM, 2010): đặc tả chính xác hành vi Store Buffer trên phần cứng x86-64.
4. Hans-J. Boehm — *Can Seqlocks Get Along with Programming Language Memory Models?* (MSPC 2012): chứng minh lý thuyết và mẫu SeqLock dùng từ nguyên tử `Relaxed` + `fence(Acquire)` không dính Data Race UB.
5. The Rustonomicon & Rust Standard Library Docs — Các mục [*Atomics*](https://doc.rust-lang.org/nomicon/atomics.html), [*Drop Check (`dropck`)*](https://doc.rust-lang.org/nomicon/dropck.html), và [`std::pin`](https://doc.rust-lang.org/std/pin/index.html).
