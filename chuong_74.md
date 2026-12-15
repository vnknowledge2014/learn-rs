# Chương 74: Nền tảng HFT — Đo độ trễ, Vòng Disruptor & Bố cục bộ nhớ (HFT Foundations)

> **Phạm vi thực thi (Clean-Room vs Hardware):** Crate chính `code/ch74` triển khai vòng Disruptor SPSC, biểu đồ độ trễ HDR và kiểm tra căn lề `align(64)` **thuần `std`**; phần đo thực nghiệm đa luồng thật (*False Sharing* & AoS vs SoA bằng `std::hint::black_box` trên phần cứng host) nằm tại companion crate `code/ch80_simd_bench`.

## Giới thiệu & Mục tiêu học tập

Trong phần lớn các hệ thống phần mềm thông thường — từ máy chủ web ở [Chương 61](./chuong_61.md) đến cơ sở dữ liệu ở [Chương 36](./chuong_36.md) — độ trễ vài mili-giây là con số hoàn toàn chấp nhận được. Thế nhưng khi bước vào **giao dịch tần suất cao (HFT — High-Frequency Trading)** ở các định chế như Jane Street, Optiver, Citadel Securities hay Jump Trading, **mỗi nanosecond có giá trị trực tiếp bằng tiền mặt**. Khi một tin tức vĩ mô vừa chạm sàn chứng khoán hoặc một lệnh lớn vừa quét qua sổ lệnh ở [Chương 69](./chuong_69.md), hàng chục nhà tạo lập thị trường (*market maker*) đồng thời gửi lệnh hủy báo giá cũ và đặt báo giá mới trong vòng chưa đầy một microsecond. Ai đến trước một phần triệu giây sẽ rút được báo giá lỗi thời; ai đến muộn dù chỉ `500 ns` sẽ bị khớp đúng phía bất lợi (*adverse selection*) và gánh lỗ ròng ngay khoảnh khắc giao dịch hoàn tất.

Điều làm kỹ nghệ HFT khác biệt hoàn toàn với việc "tối ưu code thông thường" không nằm ở vài mẹo vi mô lặt vặt, mà ở bốn hiện thực vật lý khắc nghiệt của phần cứng hiện đại và lịch sử sự cố vận hành trong ngành tài chính:

1. **Bẫy độ trễ trung bình & Cơn bão biến động (*Tail Latency & Volatility Storms*)**: Một hệ thống giao dịch có độ trễ trung bình `331 ns` nghe như đạt chuẩn đẳng cấp thế giới. Thế nhưng nếu `99,9%` số lệnh mất dưới `500 ns` còn `0,1%` rơi vào những cú khựng `50.000–60.000 ns` do tranh chấp bộ cấp phát bộ nhớ, chuyển ngữ cảnh của hệ điều hành ([Chương 64](./chuong_64.md)) hay trượt cache xuống RAM, thì **chính các lệnh ở phần đuôi 0,1% đó lại rơi trúng thời điểm thị trường biến động dữ dội nhất** — lúc thanh khoản mỏng nhất, tốc độ gói tin bùng phát gấp chục lần bình thường và sai số định giá lớn nhất. Tối ưu trung bình không cứu được một chiến lược bị chảy máu ở phân vị `p99.9` và `max`.
2. **Thảm họa bộ cấp phát động & Dừng dọn rác trên đường nóng (*Hot-Path Allocation & GC Pauses*)**: Trong các ngôn ngữ dùng trình thu gom rác (*Garbage Collector* như Java, Go hay C#), một đợt dọn rác *Stop-the-World* kéo dài vài mili-giây sẽ đóng băng toàn bộ luồng ra quyết định đúng lúc lưu lượng bản tin thị trường tăng vọt. Ngay cả trong C/C++ hoặc Rust nếu vô tình gọi `malloc` hay để `Vec::push` tự nới rộng dung lượng trên đường nóng (*hot path*), chi phí cấp phát không còn cố định ở mức `50 ns` mà có thể kích hoạt lời gọi hệ thống `mmap`/`brk` hoặc lỗi trang bộ nhớ (*page fault*) kéo dài hàng chục microsecond. Nguyên tắc sắt của đường nóng là **cấp phát toàn bộ một lần lúc khởi động, tái sử dụng mãi mãi qua chỉ số cố định, và sẵn sàng từ chối tải khi bể cạn**.
3. **Chia sẻ giả (*False Sharing*) âm thầm đốt cháy 5–10× thông lượng đa lõi**: Năm 2011, nhóm kỹ sư tại LMAX công bố kiến trúc **LMAX Disruptor** và chỉ ra một trong những sát thủ thầm lặng nhất trên CPU đa lõi hiện đại: hai luồng chạy trên hai lõi vật lý khác nhau ghi vào hai biến nguyên tử *hoàn toàn độc lập về mặt logic* (ví dụ `write_counter` và `read_counter`), nhưng vì hai biến nằm cạnh nhau trong cùng một **dòng cache 64 byte**, giao thức nhất quán cache phần cứng (MESI/MOESI) buộc hai lõi phải liên tục vô hiệu hóa và giành lại toàn bộ dòng cache đó qua bus liên kết. Không có `Mutex`, không có deadlock, nhưng tốc độ sụp đổ gấp `5` đến `10` lần.
4. **Bức tường băng thông RAM & Giới hạn Amdahl ở lớp mạng**: Một phép cộng thanh ghi trên CPU hiện đại tốn chưa đầy `1` chu kỳ (~`0,3 ns`), nhưng một lần trượt cache xuống DRAM tốn khoảng `80–100 ns` (~`250–300` chu kỳ). Khi CPU kéo dữ liệu từ RAM, nó luôn kéo cả **dòng cache 64 byte** chứ không kéo từng byte lẻ. Nếu bố cục bản ghi theo mảng cấu trúc (*AoS*) không khớp mẫu truy cập, ta vứt bỏ hơn `80%` băng thông RAM quý giá. Tương tự, định luật Amdahl nhắc chúng ta rằng khi lời gọi hệ thống `send` tiêu tốn `44,1%` ngân sách `3.400 ns` (hoặc cặp DMA card mạng chiếm hơn `62%` trong đường ống *kernel bypass* `805 ns`), mọi nỗ lực vi tối ưu chiến lược sẽ nhanh chóng đụng trần phần cứng — lý do tất yếu dẫn các hãng HFT xuống tầng **FPGA** ở [Chương 79](./chuong_79.md).

Chương này xây dựng sáu viên gạch nền móng của toàn bộ hệ sinh thái HFT bằng **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài, chạy tất định ngoại tuyến, `30` bài kiểm thử đơn vị trong [code/ch74/src/main.rs](./code/ch74/src/main.rs)): **biểu đồ phân vị logarit (`LatencyHistogram`)**, **bộ đếm cách ly dòng cache chống chia sẻ giả (`PaddedCounter`)**, **vòng đệm không khóa kiểu Disruptor (`DisruptorRing<T, N>`)**, **bể đối tượng không cấp phát (`ObjectPool<T>` & `OrderPacket`)**, **đối chiếu bố cục bộ nhớ (`QuoteAoS` vs `QuoteTableSoA`)**, và **bộ phân tích ngân sách độ trễ theo định luật Amdahl (`LatencyBudget`)**.

Kiến thức chương này kế thừa trực tiếp biểu diễn bit và tràn số học ở [Chương 03](./chuong_03.md), mô hình Stack/Heap và quyền sở hữu ở [Chương 05](./chuong_05.md)–[Chương 08](./chuong_08.md), căn lề cấu trúc ở [Chương 09](./chuong_09.md), lưu trữ liền kề và hàng đợi vòng truyền thống ở [Chương 26](./chuong_26.md) và [Chương 28](./chuong_28.md), ranh giới bất biến `UnsafeCell` tại [Chương 39](./chuong_39.md), lập trình đa luồng và hệ điều hành ở [Chương 49](./chuong_49.md)–[Chương 50](./chuong_50.md) và [Chương 64](./chuong_64.md), cùng nền tảng sổ lệnh ở [Chương 69](./chuong_69.md). Sau chương này, bạn sẽ đi thẳng vào đường ống dữ liệu nhị phân ở [Chương 75](./chuong_75.md), phát lại phiên tất định ở [Chương 76](./chuong_76.md), cổng rủi ro ở [Chương 77](./chuong_77.md), thị trường blockchain ở [Chương 78](./chuong_78.md), tăng tốc FPGA và tối ưu CPU sâu ở [Chương 79](./chuong_79.md)–[Chương 80](./chuong_80.md), và hệ sinh thái tích hợp ở [Chương 85](./chuong_85.md) (mọi thuật ngữ chuẩn hóa Việt–Anh tra cứu tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập:
- Đo độ trễ bằng biểu đồ phân vị logarit để phát hiện đuôi dài bị giá trị trung bình che khuất.
- Loại bỏ hiện tượng chia sẻ giả bằng căn lề và đệm đủ kích thước dòng cache 64 byte.
- Thiết kế vòng đệm Disruptor một-ghi-một-đọc không khóa dùng chỉ mục mặt nạ bit và con trỏ đơn điệu.
- Xây dựng bể đối tượng cấp phát sẵn theo chỉ số nguyên để giữ đường nóng hoàn toàn không cấp phát.
- Chọn bố cục bộ nhớ AoS hoặc SoA dựa trên mẫu truy cập trường và băng thông dòng cache.
- Lập ngân sách độ trễ tick-to-trade và áp dụng định luật Amdahl để xác định đúng nút thắt cổ chai.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi phân tích từng rào chắn nguyên tử `Acquire`/`Release` hay tính độ lệch byte trên dòng cache, hãy neo cả năm cơ chế cốt lõi của HFT vào những hình ảnh quen thuộc ngoài đời thực để thấy vì sao chúng giải quyết đúng cùng một bài toán: **loại bỏ mọi sự chờ đợi và lãng phí không cần thiết**.

```text
┌───────────────────────────────────────────────────────────────────────────────────────────────┐
│   HÌNH TƯỢNG HÓA: ĐO ĐUÔI DÀI · CUỐN SỔ CHUNG · BĂNG CHUYỀN DISRUPTOR · KHO THẺ · BỐ CỤC      │
├───────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                               │
│  [1] VÌ SAO TRUNG BÌNH NÓI DỐI (2 ĐỘI GIAO HÀNG CÙNG TRUNG BÌNH 500 ns)                       │
│      • Đội A: ████████████████████████  đều đặn 480–520 ns cho mọi đơn hàng                   │
│      • Đội B: ██████████ 300 ns (99,9%)  ▏  ███ 200.000 ns (0,1% trễ đột biến 200 µs!)        │
│      → Đội B nhanh hơn ở 999/1.000 đơn, nhưng đơn thứ 1.000 đến muộn gấp 400 lần:             │
│        đúng lúc bão giá ập đến, đơn hàng đó biến thành khoản lỗ lớn hơn lãi của 999 đơn trước.│
│                                                                                               │
│  [2] CHIA SẺ GIẢ (FALSE SHARING) = HAI THƯ KÝ GIÀNH CÙNG MỘT TRANG SỔ GHI CHÉP                │
│      Dòng cache 64 byte = một tờ giấy A4 duy nhất:                                            │
│      ┌────────────────────────────────────────────────────────────────────────┐               │
│      │  cột trái: write_pos (8B)  │  cột phải: read_pos (8B)  │  ... 48B ...  │               │
│      └────────────────────────────────────────────────────────────────────────┘               │
│         ▲ Lõi 0 chỉ ghi cột trái     ▲ Lõi 1 chỉ ghi cột phải                                 │
│      • Dù hai thư ký KHÔNG BAO GIỜ viết đè chữ của nhau, vì viết trên CÙNG MỘT TỜ GIẤY,       │
│        mỗi lần người này cầm bút lên thì người kia buộc phải buông tờ giấy ra!                │
│      • Giải pháp: cấp cho mỗi thư ký một tờ giấy riêng đủ 64 byte (`#[repr(align(64))]`).     │
│                                                                                               │
│  [3] VÒNG DISRUPTOR = BĂNG CHUYỀN ĐÁNH SỐ Ô CỐ ĐỊNH + HAI ĐỒNG HỒ ĐẾM TIẾN KHÔNG QUAY VÒNG    │
│      • Thay vì tuyển nhân công xin thùng carton mới (malloc) mỗi khi có đơn hàng:             │
│        đặt sẵn một vòng quay N = 2^k khay thép cứng cáp ngay từ 08:00 sáng.                   │
│      • Người xếp hàng nhìn đồng hồ `write_pos` (tăng mãi: 0, 1, 2, ..., 1030, ...);           │
│        khay đặt hàng là `write_pos & (N - 1)` (chỉ dùng phép AND 1 chu kỳ!).                  │
│      • Người bốc hàng nhìn đồng hồ `read_pos` (tăng mãi). Rỗng khi `write == read`;           │
│        đầy khi `write - read == N` — không phải bỏ phí 1 khay nào như vòng tròn cổ điển!      │
│                                                                                               │
│  [4] BỂ ĐỐI TƯỢNG (OBJECT POOL) = KỆ DỤNG CỤ ĐÁNH THẺ SỐ & TRẢ LẠI ĐÚNG NGĂN VỪA DÙNG         │
│      • Muốn lấy một phiếu lệnh 64 byte? Rút thẻ số trên đỉnh ngăn xếp `free` (`acquire()`).   │
│      • Xong việc? Trả thẻ lại lên đỉnh ngăn xếp (`release()`): người kế tiếp rút ngay         │
│        đúng ngăn vừa trả — ngăn đó VẪN CÒN NÓNG trong bộ nhớ đệm L1!                          │
│                                                                                               │
│  [5] AoS vs SoA = TỦ SÁCH ĐÓNG BỘ THEO TẬP vs XẾP THEO CHUYÊN ĐỀ                              │
│      • AoS: [GiáMua, GiáBán, Giờ, Cờ, Mã][GiáMua, GiáBán, ...] ← Đọc trọn 1 phiếu rất gọn.    │
│      • SoA: [GiáMua, GiáMua, GiáMua, ...][GiáBán, GiáBán, ...] ← Quét mọi GiáMua nhanh 6×!    │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
```

Sợi chỉ đỏ nối cả năm hình ảnh này lại rất nhất quán: **trong lập trình HFT, chi phí lớn nhất hiếm khi nằm ở số phép tính số học trên thanh ghi; nó nằm ở chuyển động dữ liệu và sự bất định của hệ thống**. Bảng phân vị giúp bạn *nhìn thấy* sự bất định đó thay vì bị trung bình đánh lừa; đệm dòng cache ngăn các lõi tự phá cache của nhau; vòng Disruptor và bể đối tượng loại bỏ hoàn toàn dấu chân của bộ cấp phát và khóa hệ điều hành trên đường nóng; bố cục AoS/SoA giúp mỗi lần kéo dữ liệu từ RAM mang về tối đa byte hữu ích; và ngân sách độ trễ bảo đảm bạn đổ công sức vào đúng chặng chiếm tỷ trọng cao nhất.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Biểu đồ Phân vị Logarit (`LatencyHistogram`) & Toán học Phát hiện Đuôi dài

Tại sao trung bình số học ($\mu = \frac{1}{n}\sum_{i=1}^{n} x_i$) lại trở thành con số vô dụng, thậm chí nguy hiểm, khi đánh giá hiệu năng đường nóng? Trong hệ thống phân tán và giao dịch thời gian thực, độ trễ không tuân theo phân phối chuẩn đối xứng hình chuông (Gaussian). Nó tuân theo **phân phối lệch phải nặng (*heavy right-tailed distribution*)**: phần lớn các lần thực thi đi trọn vẹn qua L1/L2 cache nên rất nhanh (`200–300 ns`), một phần nhỏ trượt xuống DRAM (`~2.000 ns`), và một tỉ lệ cực nhỏ (`0,01%–0,1%`) bị kẹt bởi ngắt phần cứng, thay đổi trạng thái năng lượng CPU (*C-state / P-state*), lỗi trang bộ nhớ hoặc bộ lập lịch hệ điều hành (`50.000–60.000 ns`).

Nếu lưu toàn bộ `1.000.000` mẫu vào một `Vec<u64>` rồi gọi `sort_unstable()` mỗi giây để tính phân vị `p99.9`, bản thân bộ đo lường sẽ **tiêu tốn hàng chục MB RAM, kích hoạt tái cấp phát bộ nhớ và làm ô nhiễm hoàn toàn cache CPU** của tiến trình đang đo (hiệu ứng quan sát — *observer effect*).

Giải pháp tiêu chuẩn trong ngành (tiêu biểu là thư viện **HdrHistogram** của Gil Tene) là đánh đổi độ phân giải tuyệt đối lấy **sai số tương đối có cận trên cố định** trên thang logarit, đạt chi phí ghi mẫu **$O(1)$ thời gian thực và $0$ cấp phát trên đường nóng**. Trong crate [code/ch74/src/main.rs](./code/ch74/src/main.rs), cấu trúc `LatencyHistogram` cài đặt phiên bản rút gọn tinh gọn nhất theo cơ số `2`:

- Bộ nhớ cố định gồm đúng `65` xô (`buckets: vec![0; 65]` — chỉ `520 byte`, nằm trọn trong chưa đầy `9` dòng cache L1!), cùng `count: u64`, `min: u64`, `max: u64`, và `sum: u128` (dùng `u128` để tích lũy hàng tỉ mẫu nanosecond mà không bao giờ tràn tổng).
- **Quy tắc ánh xạ vào xô bằng một lệnh phần cứng duy nhất**:
  - `buckets[0]` đếm riêng giá trị `0`.
  - Với mọi `ns >= 1`, `buckets[i]` (với $i \in [1, 64]$) đếm mọi giá trị nằm trong nửa khoảng $[2^{i-1}, 2^i)$.
  - Thay vì vòng lặp `while` chia đôi hay gọi hàm `log2()` dấu phẩy động chậm chạp, hàm `record(&mut self, ns: u64)` tính chỉ số xô tức thì qua phương thức nội tại của CPU (`lzcnt` trên x86 hoặc `clz` trên ARM):

$$i = \begin{cases} 0 & \text{nếu } ns = 0 \\ 64 - \operatorname{leading\_zeros}(ns) & \text{nếu } ns \ge 1 \end{cases}$$

Hãy kiểm chứng công thức này trên các giá trị biên:
- `ns = 1` (`0b00...0001`): `leading_zeros() = 63` $\implies i = 64 - 63 = 1$, thuộc khoảng $[2^0, 2^1) = [1, 2)$.
- `ns = 255`: `leading_zeros() = 56` $\implies i = 8$, thuộc khoảng $[128, 256)$, cận trên là `255`.
- `ns = u64::MAX` ($2^{64} - 1$): `leading_zeros() = 0` $\implies i = 64$, thuộc khoảng $[2^{63}, 2^{64})$.

Chính tại biên $i = 64$ này tồn tại một **cái bẫy tràn số học kinh điển**: để lấy cận trên $2^i - 1$ của xô $i$, nhiều lập trình viên viết `(1u64 << (i - 1)) * 2 - 1` hoặc `(1u64 << i) - 1`. Cả hai biểu thức đều **nổ tung ngay khi gặp mẫu $\ge 2^{63}$ ($i = 64$)** vì `1u64 << 64` vượt quá độ rộng `64` bit (panic trong debug hoặc cho ra `0` trong release)! Cách viết đúng và hoàn toàn không bao giờ tràn trên mọi $i \in [1, 64]$ trong `LatencyHistogram::percentile` là dịch phải từ `u64::MAX`:

```rust
let upper = if i == 0 { 0 } else { u64::MAX >> (64 - i) };
return upper.min(self.max);
```

Khi $i = 64$, `64 - i = 0`, nên `u64::MAX >> 0` trả về chính xác `u64::MAX` mà không có bất kỳ phép dịch vượt biên nào; khi $i = 8$, `u64::MAX >> 56 = 255`. Đồng thời, phép chặn `.min(self.max)` bảo đảm một nguyên tắc liêm chính số liệu sống còn: **hệ thống không bao giờ được phép báo cáo một phân vị lớn hơn `max` thực tế đã quan sát** (ví dụ xô `[32.768, 65.535]` có cận trên `65.535`, nhưng nếu `max = 50.000` thì báo `65.535` là tự bịa ra độ trễ chưa từng xảy ra). Trong **HDR Histogram công nghiệp**, thay vì mỗi lũy thừa của `2` chỉ có `1` xô (sai số tối đa lên tới $2\times$), người ta chia mỗi bậc lũy thừa thành $2^k$ xô con tuyến tính (chẳng hạn `1.024` xô con khi $k=10$ để sai số tương đối dưới $0{,}1\%$) mà tổng bộ nhớ vẫn chỉ vài chục kilobyte.

Hãy quan sát dấu vết thực thi trực tiếp của `LatencyHistogram` trên `1.000.000` mẫu mô phỏng từ `gen_latency_samples(1_000_000, 42)`:

```text
DẤU VẾT BỘ NHỚ & PHÂN BỐ XÔ LOGARIT `LatencyHistogram` (1.000.000 MẪU, SEED = 42)
───────────────────────────────────────────────────────────────────────────────────────────────

  STACK (LatencyHistogram: 56 byte metadata)     HEAP (Mảng cố định 65 × u64 = 520 byte)
  ┌───────────────────────────────────────┐      ┌──────┬───────────────────────┬───────────┐
  │ buckets: Vec<u64> (ptr | len=65|cap=65│─────►│ Xô i │ Khoảng [2^(i-1), 2^i) │ Số mẫu    │
  │ count: 1_000_000 (u64)                │      ├──────┼───────────────────────┼───────────┤
  │ min:   200       (u64)                │      │  ..  │ ...                   │         0 │
  │ max:   59_999    (u64)                │      │   8  │ [128, 256)            │   554.782 │ ◄─ p50 = 255
  │ sum:   331_...   (u128 — chống tràn!) │      │   9  │ [256, 512)            │   435.098 │ ◄─ p99 = 511
  └───────────────────────────────────────┘      │  12  │ [2.048, 4.096)        │     9.085 │ (trượt cache ~2 µs)
                                                 │  16  │ [32.768, 65.536)      │     1.035 │ ◄─ p99.9 = 59.999
                                                 └──────┴───────────────────────┴───────────┘

  NHÌN VÀO THỰC NGHIỆM:
    • mean  = 331 ns      → Kỹ sư thiếu kinh nghiệm vỗ tay ăn mừng: "Động cơ chạy dưới 350 ns!"
    • p50   = 255 ns      → Một nửa số lệnh chạy nhanh hơn 256 ns.
    • p99   = 511 ns      → Ngay cả 99% vẫn rất đẹp! Đuôi dài VẪN ĐANG ẨN KỸ.
    • p99.9 = 59.999 ns   → Tới 1/1.000 lệnh, độ trễ vọt lên gần 60 µs (bị chặn bởi .min(max)).
    • Tỉ lệ max / mean    = 59.999 / 331 ≈ 181×  → Đúng lúc thị trường giật, hệ thống đứng hình!
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự trả lời ba câu hỏi kiểm tra trực giác về `LatencyHistogram` trước khi chuyển sang phần bộ nhớ đệm:

1. Nếu một bản tin giao dịch có độ trễ thực đo là `ns = 256`, hàm `record(256)` sẽ đưa mẫu này vào xô `i` bằng bao nhiêu, và cận trên của xô đó là bao nhiêu? Vì sao một biểu đồ nhị phân cơ số `2` có sai số tương đối lên tới gần `2×`?
2. Giả sử một lập trình viên quên `.min(self.max)` trong `percentile()` và ghi nhận `3` mẫu `[100, 200, 50_000]`. Hàm `percentile(1.0)` sẽ trả về kết quả sai lệch nào so với thực tế?
3. Trong `percentile(p)`, ngưỡng vị trí được tính là `let threshold = (self.count as f64 * p).ceil().max(1.0) as u64;`. Tại sao ta phải gọi `.max(1.0)` khi `p = 0.0` (hoặc `p` rất nhỏ như `0.00001` với `count = 100`)?

- **Phân tích**:
  1. Giá trị `256` bằng $2^8$, biểu diễn nhị phân có bit `1` duy nhất ở vị trí `8` (từ phải sang, đánh số từ 0), nên `256u64.leading_zeros() == 55`. Do đó `i = 64 - 55 = 9`. Xô `9` bao phủ nửa khoảng $[2^8, 2^9) = [256, 512)$, với cận trên là `u64::MAX >> (64 - 9) = 511`. Nếu toàn bộ mẫu trong xô đều là `256` nhưng hàm trả cận trên `511`, giá trị báo cáo gấp $\frac{511}{256} \approx 1{,}996$ lần giá trị thực — đó chính là giới hạn sai số `2×` của bản rút gọn cơ số `2` so với HDR Histogram thật (vốn chia nhỏ thêm mỗi lũy thừa thành nhiều xô con).
  2. Giá trị `50_000` rơi vào xô `i = 16` (`[32_768, 65_536)`), có cận trên `upper = 65_535`. Nếu bỏ `.min(self.max)`, `percentile(1.0)` sẽ báo `65_535 ns` dù chưa từng có phép đo nào vượt quá `50_000 ns`. Chặn bởi `self.max` bảo đảm cận trên không bao giờ vượt quá thực tế quan sát được.
  3. Khi `count = 100` và `p = 0.0` (hay `p` nhỏ khiến `count * p < 1.0` trước `.ceil()`, hoặc `0.0.ceil() = 0.0`), nếu `threshold = 0`, vòng lặp quét `buckets` sẽ dừng ngay ở `buckets[0]` (kể cả khi `buckets[0] == 0`!) vì `0 >= 0` luôn đúng, trả về `0` thay vì mẫu nhỏ nhất thực sự có mặt trong biểu đồ! Ép `.max(1.0)` bảo đảm `threshold >= 1`, nên vòng lặp chỉ dừng tại xô đầu tiên thực sự có ít nhất một mẫu (`accumulate >= 1`).

</details>

---

### 2. Chia sẻ giả (*False Sharing*), Giao thức MESI & Căn lề Dòng Cache (`#[repr(C, align(64))]`)

Khi chuyển từ phép đo đơn luồng sang hệ thống đa luồng — nơi một lõi CPU đọc gói tin thị trường từ card mạng và một lõi khác xử lý sổ lệnh — ta chạm phải ranh giới vật lý quan trọng nhất của bộ vi xử lý hiện đại: **bộ nhớ không được truyền tải từng byte hay từng biến `u64`, mà được truyền tải theo từng khối cố định gọi là dòng cache (*cache line*), phổ biến là `64 byte`** trên cả kiến trúc x86-64 lẫn phần lớn chip ARM64 máy chủ (lưu ý một số chip Apple Silicon như M-series sử dụng dòng L1/L2 rộng `128 byte`, nên các thư viện công nghiệp như `crossbeam_utils::CachePadded` thường đệm tới `128 byte` trên kiến trúc đó).

Hãy theo dõi cơ chế phần cứng bên dưới một cấu trúc tưởng chừng vô hại như `SameLineCounters`:

```rust
#[repr(C)]
pub struct SameLineCounters {
    pub a: AtomicUsize, // offset 0..8
    pub b: AtomicUsize, // offset 8..16
}
```

Xét về mặt logic phần mềm, `a` và `b` là hai biến nguyên tử **riêng biệt**: Lõi 0 chỉ tăng `a`, còn Lõi 1 chỉ tăng `b`. Không có `Mutex`, không có điều kiện tranh chấp (*data race* vì là kiểu nguyên tử), và không có phép `CAS` đụng độ cùng một biến. Thế nhưng, vì cả `a` (`8 byte`) lẫn `b` (`8 byte`) nằm chung một địa chỉ khối `64 byte`, **giao thức nhất quán cache MESI** (*Modified – Exclusive – Shared – Invalid*) trên phần cứng coi cả hai biến là **cùng một đối tượng sở hữu**:

1. Lõi 0 muốn ghi `a`: bộ điều khiển L1 của Lõi 0 phát yêu cầu **RFO (*Read-For-Ownership*)** lên bus liên kết (*interconnect*), đánh dấu dòng cache đó ở Lõi 1 chuyển sang trạng thái **`Invalid`**, còn Lõi 0 chuyển sang **`Modified`**.
2. Ngay chu kỳ tiếp theo, Lõi 1 muốn ghi `b`: phát hiện dòng cache của mình đã bị đánh dấu `Invalid` (dù Lõi 0 chẳng hề đụng tới `b`!), Lõi 1 buộc phải tạm dừng ống lệnh, phát RFO đòi lại dòng cache từ L1 của Lõi 0 qua L3 hoặc đường kết nối liên lõi (tốn ~`40–100 ns` thay vì ~`1 ns` ghi L1 cục bộ!), chuyển Lõi 0 sang `Invalid`.
3. Hai lõi liên tục ném quả bóng dòng cache qua lại (*cache-line ping-pong*), khiến tốc độ đếm giảm từ hàng trăm triệu phép/giây xuống chỉ còn vài chục triệu phép/giây — tức **chậm đi 5–10 lần** mà nhìn vào mã nguồn hay profiler mức hàm thông thường gần như vô hình!

Để chấm dứt triệt để chia sẻ giả trong `SplitLineCounters`, ta phải phối hợp đủ **ba chỉ thị bố cục bộ nhớ** trên `PaddedCounter`:

- **`#[repr(C)]`**: Bắt buộc trình biên dịch Rust giữ nguyên thứ tự các trường như khai báo (`value` trước, `_pad` sau) thay vì tự ý tái sắp xếp trường như `#[repr(Rust)]` mặc định.
- **`#[repr(align(64))]`**: Bảo đảm địa chỉ bắt đầu của mọi thực thể `PaddedCounter` luôn **chia hết cho `64`**. Nếu một `struct` có kích thước đúng `64 byte` nhưng chỉ có độ căn lề mặc định là `8 byte` (`align_of::<AtomicUsize>() == 8`), nó vẫn có thể bắt đầu tại địa chỉ `...0x18` và **vắt ngang qua ranh giới hai dòng cache** (`0x00..0x40` và `0x40..0x80`) — khi đó một biến `PaddedCounter` vẫn chạm vào dòng cache của hàng xóm! (Bài kiểm thử `padded_counter_owns_a_whole_cache_line` trong `ch74` kiểm tra chặt cả hai điều kiện `size_of == 64` và `align_of == 64`).
- **`_pad: [u8; CACHE_LINE - 8]`**: Lấp đầy `56 byte` còn lại sau `AtomicUsize` (`8 byte` trên hệ 64-bit) để đẩy kích thước struct lên tròn `64 byte`, bảo đảm trường tiếp theo (`SplitLineCounters.b`) chắc chắn nằm ở đầu dòng cache kế tiếp (`addr_b - addr_a >= 64`).

Sơ đồ Aquascope / bố cục RAM dưới đây đối chiếu trực diện khoảng cách địa chỉ và trạng thái MESI giữa `SameLineCounters` và `SplitLineCounters`:

```text
SƠ ĐỒ BỐ CỤC DÒNG CACHE & GIAO THỨC MESI: `SameLineCounters` vs `SplitLineCounters`
───────────────────────────────────────────────────────────────────────────────────────────────

  ❌ SameLineCounters (16 byte, align = 8) — CHIA SẺ GIẢ:
     Địa chỉ: 0x1000                    0x1008                    0x1010 ... 0x1040
     ┌────────────────────────────────────────────────────────────────────────────┐
     │  a: AtomicUsize (8B) │  b: AtomicUsize (8B) │   [dữ liệu lân cận 48B]      │  ◄── Dòng Cache #0 (64B)
     └────────────────────────────────────────────────────────────────────────────┘
            ▲ Lõi 0 ghi `a`       ▲ Lõi 1 ghi `b`
            └─────── RFO Ping-Pong! Mỗi lần ghi làm `Invalid` L1 của lõi kia! ─────┘

  ✅ SplitLineCounters (128 byte, align = 64) — CÁCH LY DÒNG CACHE:
     Dòng Cache #0 (0x1000 .. 0x103F):
     ┌──────────────────────┬─────────────────────────────────────────────────────┐
     │ a.value: AtomicUsize │  a._pad: [u8; 56] (đệm rỗng chiếm trọn dòng #0)     │  ◄── Chỉ Lõi 0 giữ `Modified`
     └──────────────────────┴─────────────────────────────────────────────────────┘
     Dòng Cache #1 (0x1040 .. 0x107F):  (khoảng cách addr_b - addr_a = 64 byte!)
     ┌──────────────────────┬─────────────────────────────────────────────────────┐
     │ b.value: AtomicUsize │  b._pad: [u8; 56] (đệm rỗng chiếm trọn dòng #1)     │  ◄── Chỉ Lõi 1 giữ `Modified`
     └──────────────────────┴─────────────────────────────────────────────────────┘
     → Hai lõi ghi vào L1 cache riêng ở trạng thái Modified/Exclusive với tốc độ ~1 ns, ZERO RFO!
```

*Lưu ý chuyên sâu về phần cứng*: Trên một số vi kiến trúc x86 hiện đại, bộ nạp trước không gian (*adjacent cache-line spatial prefetcher*) có xu hướng nạp cặp `2` dòng cache liền kề (`128 byte`) vào L2 khi thấy truy cập tuần tự. Nếu một ứng dụng nhạy cảm cực đoan chạy trên kiến trúc có bộ nạp trước mạnh hoặc trên Apple Silicon (dòng cache L1/L2 `128 byte`), nâng `CACHE_LINE` lên `128` byte sẽ loại bỏ cả hiện tượng kéo lây dòng kề bên; trong phạm vi chuẩn công nghiệp x86-64 POSIX/Linux truyền thống (như `LMAX Disruptor` trên máy chủ Intel Xeon), `64 byte` là đơn vị chuẩn mực tối thiểu bắt buộc.

---

### 3. Vòng Disruptor SPSC Không Khóa (`DisruptorRing<T, N>`) & Thứ tự Bộ nhớ Nguyên tử

Làm thế nào để truyền hàng triệu bản tin thị trường mỗi giây từ luồng nhận mạng (*Producer*) sang luồng khớp sổ lệnh (*Consumer*) mà không phải trả giá cho `Mutex` hay cấp phát từng nút như kênh đa năng (`mpsc`)? Câu trả lời của LMAX và các hãng HFT là **hàng đợi vòng đơn-ghi đơn-đọc (SPSC — *Single-Producer Single-Consumer*) không khóa kiểu Disruptor**.

Trước hết, cần hiểu rõ **ba lý do khiến `Mutex` bị cấm tuyệt đối trên đường nóng**:
- **Đảo ngược ưu tiên (*Priority Inversion*)**: Nếu luồng giữ khóa bị hệ điều hành tước quyền CPU (*preempt*) để chạy tác vụ nền khác, luồng chiến lược độ ưu tiên cao cũng đứng bất động dù CPU đang có lõi rỗi.
- **Chuyển ngữ cảnh (*Context Switch*)**: Khi một luồng cố khóa `Mutex` đang bận và rơi vào trạng thái ngủ (*futex wait*), chi phí gọi vào nhân và đánh thức lại tốn `2–10 µs` — tức `2.000–10.000 ns`, gấp hàng trăm lần thời gian thực thi của cả hàm chiến lược.
- **Bất định**: Bạn không thể đảm bảo mọi lần `lock()` đều chạy trong thời gian hằng số bất chấp tải thị trường.

Cấu trúc `DisruptorRing<T, N>` trong [code/ch74/src/main.rs](./code/ch74/src/main.rs) thay thế hoàn toàn khóa hệ điều hành bằng **ba quyết định thiết kế tinh xảo**:

```rust
#[repr(C, align(64))]
pub struct DisruptorRing<T, const N: usize> {
    slots: UnsafeCell<[Option<T>; N]>,
    _pad1: [u8; CACHE_LINE],
    write_pos: AtomicUsize,
    _pad2: [u8; CACHE_LINE - 8],
    read_pos: AtomicUsize,
    _pad3: [u8; CACHE_LINE - 8],
}
```

1. **Sức chứa là lũy thừa của 2 (`assert!(N.is_power_of_two())`)**:
   Phép chia lấy dư nguyên `v % N` trên CPU hiện đại tốn `15–40` chu kỳ vì cần bộ chia phần cứng. Khi `N = 2^k`, phần dư `v % N` tương đương toán học tuyệt đối với **phép toán bit `v & (N - 1)`** — thực thi trong đúng **1 chu kỳ đồng hồ**! (Ví dụ với `N = 1024`, mặt nạ `1023 = 0b11_1111_1111`, nên `1030 & 1023 = 6`).
2. **Con trỏ nguyên tử đơn điệu tăng không quay vòng (`write_pos`, `read_pos`)**:
   Như ta từng thấy ở [Chương 28](./chuong_28.md), một hàng đợi vòng dùng hai con trỏ quay vòng trong `0..N` gặp phải sự nhập nhằng giữa `head == tail` (rỗng) và `head == tail` (đầy), buộc phải lãng phí vĩnh viễn `1` ô nhớ (`N - 1` phần tử tối đa) hoặc duy trì thêm biến `len` chia sẻ ghi chung bởi cả hai luồng (gây tranh chấp ghi!).
   `DisruptorRing` giải quyết gọn gàng: `write_pos` và `read_pos` là hai bộ đếm `AtomicUsize` **tăng mãi không bao giờ giảm hay modulo `N`**:
   - Ở tốc độ khổng lồ `1 tỉ` phần tử/giây ($10^9\text{ ops/s}$), một thanh ghi 64-bit cần $\frac{2^{64}}{10^9 \times 86400 \times 365{,}25} \approx 584{,}5$ năm mới quay vòng tràn số!
   - Nhờ vậy, số phần tử đang nằm trong vòng luôn là **`write_pos - read_pos`**: bằng `0` nghĩa là rỗng, bằng `N` nghĩa là đầy — **tận dụng trọn vẹn 100% cả `N` ô nhớ** mà mỗi con trỏ chỉ do **duy nhất một luồng ghi**!
   - Lưu ý một bẫy nhỏ cực kỳ sắc bén trong `len(&self)`: nếu một luồng thứ ba (giám sát metrics) gọi `len()` trong khi hai luồng kia vẫn đang chạy, nếu đọc `write_pos` trước rồi mới đọc `read_pos`, có thể xảy ra trường hợp `read_pos` đã kịp tiến lên *cao hơn* ảnh chụp `write_pos` cũ! Nếu viết `write - read`, phép trừ không dấu sẽ bị tràn âm (`panic` trong debug). Vì vậy `DisruptorRing::len` bắt buộc đọc `write_pos` trước `read_pos` và dùng **`write.saturating_sub(read)`** để an toàn tuyệt đối.
3. **Cách ly 3 vùng dòng cache & Bắt tay `Acquire` / `Release` trên `UnsafeCell`**:
   - Quan sát các lớp đệm: `_pad1: [u8; CACHE_LINE]` tách biệt mảng `slots` khỏi `write_pos`; `_pad2: [u8; CACHE_LINE - 8]` đặt `write_pos` và `read_pos` lên hai dòng cache riêng biệt để không xảy ra chia sẻ giả; và `_pad3` ngăn `read_pos` dính vào dữ liệu nào đặt liền sau `DisruptorRing` trong bộ nhớ!
   - Tại sao **`UnsafeCell<[Option<T>; N]>`** lại cần thiết và **`unsafe impl Sync`** lại an toàn? Trong Rust, hai luồng cùng gọi `push(&self)` và `take(&self)` thông qua tham chiếu chia sẻ `&DisruptorRing` (không dùng `&mut self`, vì không thể có hai tham chiếu `&mut` đồng thời!). `UnsafeCell` là cơ chế nguyên thủy duy nhất của Rust cho phép **biến đổi bên trong (*interior mutability*)** qua tham chiếu `&self`. Trình biên dịch mặc định đánh dấu `UnsafeCell` là `!Sync` (vì không biết ta có đồng bộ đúng hay không). Ta chứng minh bất biến an toàn (**`SAFETY`**) dựa trên **giao ước SPSC + rào chắn bộ nhớ `Acquire`/`Release`**:
     - Luồng Sản xuất (`push`): đọc `write_pos` bằng **`Ordering::Relaxed`** (vì *chỉ mình nó* ghi `write_pos`, không ai khác thay đổi được nó!), đọc `read_pos` bằng **`Ordering::Acquire`** (bảo đảm nhìn thấy việc luồng tiêu thụ đã `.take()` xong ô cũ trước đó). Nếu `write - read < N`, ô `slot(write)` chắc chắn đang thuộc độc quyền luồng sản xuất. Sau khi ghi `Some(value)` vào ô, nó lưu `write + 1` bằng **`Ordering::Release`** — hàng rào `Release` ép CPU và trình biên dịch **không được phép** đảo lệnh ghi `write_pos` lên trước lệnh ghi `slots[...]`.
     - Luồng Tiêu thụ (`take` / `take_batch`): đọc `read_pos` bằng **`Ordering::Relaxed`** (chỉ mình nó ghi), đọc `write_pos` bằng **`Ordering::Acquire`** — cặp **`Release` (bên ghi) ↔ `Acquire` (bên đọc)** thiết lập quan hệ *happens-before*: một khi bên đọc thấy `write > read`, toàn bộ dữ liệu trong `slots[slot(read)]` chắc chắn đã hiển hiện hoàn chỉnh trong bộ nhớ. Sau khi rút `.take()`, nó công bố `read + 1` (hoặc `read + n` với `take_batch`) bằng **`Ordering::Release`**.
   - **Lợi thế thông lượng của `take_batch`**: Thay vì trả giá một rào chắn `Release` trên mỗi phần tử đơn lẻ, `take_batch` đọc một ảnh chụp `write_pos` bằng `Acquire`, rút liền một mạch tối đa `(write - read).min(max)` phần tử đã sẵn sàng vào `out`, rồi chỉ thực hiện **một lần cập nhật `read_pos.store(read + n, Ordering::Release)` duy nhất** cho cả lô — chia nhỏ chi phí đồng bộ cho hàng chục hoặc hàng trăm bản tin!

Theo dõi dấu vết đồng bộ hóa xuyên lõi giữa Producer (Core 0) và Consumer (Core 1) trên `DisruptorRing<u64, 4>`:

```text
DẤU VẾT ĐỒNG BỘ `Acquire`/`Release` & BỘ NHỚ TRÊN `DisruptorRing<u64, 4>`
───────────────────────────────────────────────────────────────────────────────────────────────

  BỐ TRÍ BỘ NHỚ (`#[repr(C, align(64))]`):
  ┌─────────────────────────┬─────────────┬──────────────────────────┬──────────────────────────┐
  │ slots: [Option<u64>; 4] │ _pad1 (64B) │ write_pos + _pad2 (64B)  │ read_pos + _pad3 (64B)   │
  └─────────────────────────┴─────────────┴──────────────────────────┴──────────────────────────┘
              ▲                                     ▲                           ▲
              │                                     │ Chỉ Core 0 ghi            │ Chỉ Core 1 ghi
              │                                     │                           │
  LUỒNG SẢN XUẤT (Core 0 — `push(99)` khi write=4, read=1):                     │
    1. `write = write_pos.load(Relaxed)` (= 4)  ── không cần đồng bộ vì của riêng mình
    2. `read  = read_pos.load(Acquire)`  (= 1)  ── thấy read=1 → `4 - 1 = 3 < 4` (còn 1 chỗ trống!)
    3. `slot(4) = 4 & 3 = 0` → ghi `slots[0] = Some(99)` (ô 0 đã được Core 1 take từ lúc read=0→1)
    4. `write_pos.store(5, Release)` ──────────┐  ◄── HÀNG RÀO RELEASE: Cấm CPU đẩy bước 4 lên trước bước 3!
                                               │
                                    [ Quan hệ Happens-Before ]
                                               │
  LUỒNG TIÊU THỤ (Core 1 — `take_batch`):      ▼
    5. `read  = read_pos.load(Relaxed)`  (= 1)
    6. `write = write_pos.load(Acquire)` (= 5) ◄── Đọc thấy 5 → đảm bảo thấy trọn vẹn ghi ở bước 3!
    7. Rút liên tiếp slots[1], slots[2], slots[3], slots[0] (`n = 4` phần tử) bằng `.take()`
    8. `read_pos.store(5, Release)` → giải phóng cả 4 ô bằng ĐÚNG 1 LẦN ghi nguyên tử!
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba câu hỏi sâu về tính đúng đắn của `DisruptorRing` trước khi đi tiếp:

1. Nếu trong `push(&self, value: T)` ta thay `self.write_pos.store(write + 1, Ordering::Release)` bằng `Ordering::Relaxed`, chuyện gì có thể xảy ra trên các CPU có mô hình bộ nhớ lỏng như ARM64 (Apple Silicon / AWS Graviton) hoặc ngay cả trên x86 khi trình biên dịch tối ưu?
2. Tại sao hàm `len(&self)` trong `DisruptorRing` lại đọc `write_pos` *trước* rồi mới đọc `read_pos` và bắt buộc dùng `write.saturating_sub(read)` thay vì `write - read`? Nếu đọc `read_pos` trước `write_pos` thì có loại bỏ được hoàn toàn khả năng lệch không?
3. Tại sao `DisruptorRing<T, N>` chỉ an toàn cho **đúng một bên ghi và đúng một bên đọc (SPSC)**? Nếu ta đưa cùng một `&DisruptorRing` cho **hai luồng sản xuất** cùng gọi `push()`, bất biến nào sụp đổ đầu tiên?

- **Phân tích**:
  1. Nếu dùng `Ordering::Relaxed`, cả trình biên dịch LLVM lẫn bộ xử lý Out-of-Order (như ARM64 không đảm bảo thứ tự Store–Store) được phép đẩy lệnh ghi `write_pos = write + 1` thực hiện **trước** hoặc hiển thị tới Core 1 **trước** khi dữ liệu `Some(value)` kịp chui xuống ô `slots[slot(write)]`! Khi đó luồng tiêu thụ đọc thấy `write` đã tăng, nhảy vào lấy ô đó và đọc phải `None` hoặc rác chưa khởi tạo hoàn chỉnh — một *data race* / *undefined behavior* kinh điển! Cặp `Release`–`Acquire` khóa chặt thứ tự này.
  2. Vì một luồng quan sát bên ngoài (`len()`) không khóa hai biến nguyên tử cùng lúc: giữa hai lệnh `load`, luồng tiêu thụ có thể tăng `read_pos` vượt qua giá trị `write` mà ta vừa đọc ở lệnh trước (vì luồng sản xuất vẫn tiếp tục tăng `write_pos` trước khi luồng tiêu thụ tăng `read_pos`). Khi đó `read > write` khiến phép trừ `write - read` tràn âm (underflow). Nếu đảo thứ tự đọc `read_pos` trước rồi `write_pos` sau, chiều ngược lại xảy ra: luồng sản xuất có thể đẩy `write_pos` đi xa hơn `N` đơn vị so với ảnh chụp `read` cũ khiến `write - read > N`! Dùng `saturating_sub` hoặc kẹp `.min(N)` giúp `len()` an toàn tuyệt đối mà không cần khóa.
  3. Trong `push()`, hai luồng sản xuất cùng chạy `let write = self.write_pos.load(Relaxed);` trước khi tăng sẽ **đọc cùng một giá trị `write` giống nhau**! Cả hai cùng ghi đè vào cùng một ô `slots[slot(write)]` (gây *data race* — Undefined Behavior tức khắc trên `UnsafeCell`!) và làm mất hẳn một phần tử. Hỗ trợ MPSC/MPMC đòi hỏi phải giành số thứ tự bằng `fetch_add` / `compare_exchange` *kèm theo một mảng sequence riêng cho từng ô* để biết ô nào đã ghi xong.

</details>

---

### 4. Đường nóng Không Cấp phát (`ObjectPool<T>`) & Bố cục Bộ nhớ (`AoS` vs `SoA`, `OrderPacket`)

#### Vì sao đường nóng không được chạm bộ cấp phát hệ thống — và thiết kế `ObjectPool<T>` theo chỉ số
Một lệnh cấp phát heap (`Box::new`, `Vec::push` vượt dung lượng) thường tốn `50–200 ns`, nhưng vấn đề chí mạng hơn là **độ trễ đuôi của nó không bị chặn**: trình cấp phát (như `jemalloc` hoặc `glibc malloc`) có khóa nội bộ khi hết vùng nhớ cục bộ theo luồng (*arena lock*), và khi cần xin thêm trang nhớ mới từ hệ điều hành qua `mmap`/`brk`, tiến trình còn phải chịu *minor page fault* lúc lần đầu chạm trang vật lý — mất hàng nghìn đến hàng chục nghìn nanosecond!

Do đó, `ObjectPool<T>` trong [code/ch74/src/main.rs](./code/ch74/src/main.rs) áp dụng ba kỷ luật thiết kế của hệ thống HFT:
1. **Cấp phát toàn bộ `capacity` ô ngay lúc khởi tạo (`ObjectPool::new`)**: Khởi tạo sẵn `slots: Vec<T>` với `vec![T::default(); capacity]` và ngăn xếp chỉ số rỗi `free: (0..capacity).rev().collect()` (đảo ngược `.rev()` để lần `pop()` đầu tiên rút ra ô `0`, rồi `1`, `2` tuần tự từ đầu mảng!).
2. **Trả về chỉ số `usize` thay vì tham chiếu `&mut T`**: Trong Rust, nếu `acquire(&mut self)` trả về `&mut T`, tham chiếu đó giữ chặt quyền mượn độc quyền `&mut self` của toàn bộ bể — bạn **không thể mượn hai đối tượng cùng lúc** (`acquire()` lần hai sẽ dính ngay lỗi `E0499`), và cũng không thể giữ tham chiếu đó rồi gọi `release()`. Trả về chỉ số `usize` tách hoàn toàn vòng đời mượn khỏi bể: bạn có thể mượn `5` chỉ số cùng lúc, nhét chỉ số `usize` vào `DisruptorRing` để chuyển sang luồng khác mà không cần sao chép `64 byte` của `OrderPacket`, rồi trả chỉ số về qua `release(i)`.
3. **Ngăn xếp LIFO giữ ô nóng trong L1 cache & Từ chối tải có kiểm soát**: Khi `release(i)` gọi `self.free.push(i)`, ô vừa trả nằm ngay trên đỉnh ngăn xếp. Lần `acquire()` tiếp theo gọi `self.free.pop()` sẽ lấy lại **chính xác ô `i` vừa mới sử dụng xong** — nghĩa là dòng cache chứa ô đó nhiều khả năng **vẫn đang nằm sẵn trong L1 cache** thay vì nguội lạnh ở DRAM! Và khi `free` trống rỗng (`None`), bể tuyệt đối không cấp phát thêm mà tăng `exhausted_count += 1` và trả `None`: trong giao dịch thực chiến, từ chối tải hoặc phát tín hiệu quá tải tốt hơn gấp bội việc tự làm chậm toàn hệ thống rồi dính chọn lọc bất lợi.

#### Thiết kế bản ghi vừa trọn 1 dòng cache (`OrderPacket`) & Quy tắc sắp xếp `AoS` vs `SoA`
Xét cấu trúc `OrderPacket`:
```rust
#[derive(Clone, Default, PartialEq, Debug)]
pub struct OrderPacket {
    pub order_id: u64,     // 8 byte
    pub price: i64,        // 8 byte
    pub quantity: i64,     // 8 byte
    pub symbol_id: u32,    // 4 byte
    pub side: u8,          // 1 byte
    pub _reserved: [u8; 32], // 32 byte → tổng 61 byte + 3 byte đệm = 64 byte
}
```
Vì sao chọn kích thước đúng `64 byte`? Vì khi nạp hoặc sao chép một `OrderPacket`, nó vừa khít **một dòng cache duy nhất** (lưu ý: để một mảng `Vec<OrderPacket>` bảo đảm *mọi phần tử* không bao giờ vắt qua ranh giới hai dòng cache, ta gắn thêm `#[repr(C, align(64))]` cho struct; khi chưa gắn `align(64)`, độ căn lề tự nhiên của `OrderPacket` là `8` theo `u64`). Ngoài ra, chú ý một chi tiết đặc trưng của thư viện chuẩn Rust: trait `Default` chỉ được cài tự động cho mảng tĩnh có kích thước $\le 32$ phần tử (do thiết kế lịch sử trước khi `const generics` hoàn thiện cho `Default`). Nếu thay `_reserved` bằng `[u8; 64]`, `#[derive(Default)]` sẽ lập tức báo lỗi biên dịch **`E0277`**!

Sang đến lưu trữ hàng loạt báo giá thị trường, câu hỏi lớn đặt ra là: nên xếp theo **Mảng-của-Struct (`QuoteAoS`)** hay **Struct-của-Mảng (`QuoteTableSoA`)**?
- Trong `QuoteAoS`: các trường được cố tình sắp xếp theo kích thước **giảm dần** (`i64/u64` `8` byte trước, `u32` `4` byte sau) đạt tổng `48 byte` (`4 × 8 + 4 × 4 = 48`), **hoàn toàn không có một byte đệm ẩn (*internal padding*) nào** ở giữa (nếu xếp xen kẽ `u32` – `u64` – `u32` – `u64`, trình biên dịch buộc phải chèn thêm byte đệm căn lề làm cấu trúc phình to thành `64 byte` vô ích!).
- Thế nhưng, khi chiến lược hoặc bộ lọc rủi ro chỉ cần **quét một trường duy nhất** (ví dụ tính tổng `bid_price` trên `100.000` mã hoặc `100.000` nhịp báo giá):
  - Với **`QuoteAoS` (`48 byte`/bản ghi)**: mỗi khi CPU kéo một dòng cache `64 byte` từ RAM để đọc `8 byte` của `bid_price`, `40 byte` còn lại của bản ghi bị kéo theo nhưng **không dùng tới** — tổng lưu lượng phải kéo từ RAM là `4.800.000 byte` (`4,8 MB`).
  - Với **`QuoteTableSoA` (`8 byte`/phần tử trong cột `bid_price`)**: mỗi dòng cache `64 byte` chứa trọn vẹn **`8` giá trị `bid_price` liên tiếp (hiệu suất 100% băng thông cache!)**, nên toàn bộ phép quét chỉ kéo **`800.000 byte`** (`800 KB`) — **giảm `6,0` lần lưu lượng RAM** và đặt dữ liệu nằm thẳng hàng cho bộ nạp trước tuần tự (*hardware stream prefetcher*) cùng tập lệnh vector SIMD ([Chương 80](./chuong_80.md))!

Ngược lại, **không phải lúc nào SoA cũng thắng AoS**: nếu truy cập theo mô hình **ngẫu nhiên theo khóa để đọc toàn bộ bản ghi** (ví dụ tra mã lệnh `id = 58.123` rồi đọc đồng thời cả `bid_price`, `ask_price`, `bid_qty`, `ask_qty`, `timestamp`, `flags`), thì AoS chỉ tốn **1–2 dòng cache**, trong khi SoA phải nhảy tới **6 vùng nhớ rời rạc** dẫn đến `6` lần trượt cache riêng biệt! Do đó, quy tắc thiết kế trong HFT rất rạch ròi: **chọn bố cục bộ nhớ theo mẫu truy cập phổ biến nhất trên đường nóng**.

```text
SO SÁNH BĂNG THÔNG DÒNG CACHE 64 BYTE KHI QUÉT `bid_price`: AoS vs SoA
───────────────────────────────────────────────────────────────────────────────────────────────

  [A] QuoteAoS (48 byte/bản ghi) — Lãng phí 83% dòng cache khi chỉ đọc `bid_price`:
      Dòng Cache #0 (64B):
      ┌───────────┬───────────┬──────┬───────┬─────┬──────┬──────┬─────┬───────────┬───────────┐
      │ bid_px[0] │ ask_px[0] │ts[0] │flags0 │sym0 │bqty0 │aqty0 │pad0 │ bid_px[1] │ ask_px[1] │
      └───────────┴───────────┴──────┴───────┴─────┴──────┴──────┴─────┴───────────┴───────────┘
       ▲ DÙNG 8B   ▲─────────────── 40 byte bỏ phí! ───────────▲  ▲ DÙNG 8B  ▲ bị cắt nửa!
      → Quét 100.000 bản ghi: phải kéo 4.800.000 byte qua bus RAM!

  [B] QuoteTableSoA (cột `bid_price: Vec<i64>` riêng) — Đạt 100% mật độ dòng cache:
      Dòng Cache #0 (64B):
      ┌───────────┬───────────┬───────────┬───────────┬───────────┬───────────┬───────────┬───────────┐
      │ bid_px[0] │ bid_px[1] │ bid_px[2] │ bid_px[3] │ bid_px[4] │ bid_px[5] │ bid_px[6] │ bid_px[7] │
      └───────────┴───────────┴───────────┴───────────┴───────────┴───────────┴───────────┴───────────┘
       ▲─────────── 100% cả 64 byte đều là dữ liệu cần tính! 8 phần tử / 1 lần nạp RAM ──────▲
      → Quét 100.000 bản ghi: chỉ kéo 800.000 byte (ÍT HƠN 6,0×!) + sẵn sàng nạp SIMD AVX2/NEON!
```

---

### 5. Ngân sách Độ trễ *Tick-to-Trade* & Định luật Amdahl

Trong HFT, mọi cuộc thảo luận tối ưu đều vô nghĩa nếu thiếu một bảng **ngân sách độ trễ (*latency budget*)** chia nhỏ quãng đường *tick-to-trade* — từ khoảnh khắc byte đầu tiên của gói tin thị trường chạm card mạng (NIC) cho tới khi byte đầu tiên của lệnh giao dịch rời khỏi card mạng.

Hãy so sánh hai cấu hình đường ống thực tế để thấy một bài học sâu sắc về **Định luật Amdahl**:

| Chặng xử lý (*Stage*) | Bản POSIX tiêu chuẩn (`ch74::main`) | Tỷ trọng | Bản Kernel Bypass (DPDK / Onload) | Tỷ trọng |
|---|---:|---:|---:|---:|
| Card mạng nhận & DMA vào RAM | `800 ns` | `23,5%` | `~250 ns` | `31,1%` |
| Phân tích gói tin nhị phân | `150 ns` | `4,4%` | `~40 ns` | `5,0%` |
| Cập nhật sổ lệnh L2/L3 | `400 ns` | `11,8%` | `~80 ns` | `9,9%` |
| Tính tín hiệu chiến lược | `250 ns` | `7,4%` | `~120 ns` | `14,9%` |
| Kiểm tra cổng rủi ro trước lệnh | `120 ns` | `3,5%` | `~30 ns` | `3,7%` |
| Tuần tự hóa / đóng gói lệnh | `180 ns` | `5,3%` | `~35 ns` | `4,3%` |
| Gửi lệnh (Syscall / NIC TX) | **`1.500 ns`** (Syscall) | **`44,1%`** | **`~250 ns`** (NIC TX) | **`31,1%`** |
| **Tổng thời gian *Tick-to-Trade*** | **`3.400 ns`** | **`100%`** | **`~805 ns`** | **`100%`** |

Công thức `LatencyBudget::max_speedup_if_bottleneck_removed` trong [code/ch74/src/main.rs](./code/ch74/src/main.rs) tính trực tiếp giới hạn tăng tốc lý thuyết theo **Định luật Amdahl** ngay cả khi ta biến chặng nghẽn cổ chai $T_{\text{nút}}$ về bằng `0`:

$$S_{\max} = \frac{T_{\text{tổng}}}{T_{\text{tổng}} - T_{\text{nút}}}$$

Hai hệ quả chiến lược rút ra ngay từ bảng trên:
1. **Trên hệ thống POSIX không kernel bypass (`3.400 ns`)**: Lời gọi hệ thống gửi gói tin (`1.500 ns`, chiếm `44,1%`) là nút thắt cổ chai tuyệt đối. Ngay cả khi ta viết lại toàn bộ bộ phân tích (`150 ns`) hay chiến lược (`250 ns`) bằng hợp ngữ để chạy nhanh hơn gấp đôi, tổng độ trễ chỉ giảm từ `3.400 ns` xuống `3.275 ns` (nhanh hơn chưa tới `4%`!). Kể cả khi xóa sạch hoàn toàn chặng gửi xuống `0 ns`, tốc độ toàn hệ thống cũng chỉ tăng tối đa $\frac{3400}{3400 - 1500} \approx 1{,}79\times$. Đó chính là lý do bước tối ưu đầu tiên của mọi hệ thống HFT nghiêm túc là **vứt bỏ đường mạng nhân hệ điều hành (*kernel bypass*)** bằng DPDK, Solarflare OpenOnload hoặc Exanic để đưa tổng thời gian xuống dưới `1 µs`.
2. **Trên hệ thống đã dùng Kernel Bypass (`~805 ns`)**: Khi phần mềm đã được vắt kiệt tới giới hạn (`40 + 80 + 120 + 30 + 35 = 305 ns`), **hơn 62% tổng độ trễ (`250 + 250 = 500 ns`) nằm cố định trong phần cứng card mạng và đường truyền PCIe DMA**, hoàn toàn nằm ngoài tầm với của mã Rust/C++ trên CPU! Khi đó, muốn giảm tiếp độ trễ từ `~805 ns` xuống `~50–100 ns`, lựa chọn kỹ thuật duy nhất là đưa thẳng đường nóng xuống mạch phần cứng **FPGA** đặt ngay trên card mạng — nội dung cốt lõi của [Chương 79](./chuong_79.md).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng ba quyết định thiết kế về bể đối tượng, bố cục AoS/SoA và ngân sách độ trễ:

1. Trong ngân sách chuẩn POSIX ở `ch74::main` (tổng `3.400 ns`), giả sử một nhóm kỹ sư bỏ ra `3` tháng tối ưu hàm `"Chiến lược quyết định"` từ `250 ns` xuống còn `0 ns` (nhanh vô hạn!). Theo định luật Amdahl, hệ thống chỉ nhanh thêm bao nhiêu phần trăm? So sánh với việc dùng *kernel bypass* cắt `"Gọi hệ thống gửi"` từ `1.500 ns` xuống `250 ns`.
2. Vì sao trong `ObjectPool::acquire()`, khi ngăn xếp `self.free` rỗng, phương thức trả về `None` và tăng `self.exhausted_count` thay vì tự động gọi `self.slots.push(T::default())` để mở rộng bể?
3. Giả sử bạn đổi thứ tự các trường trong `QuoteAoS` thành xen kẽ: `(u32, i64, u32, i64, u32, u64, u32, u64)` thay vì xếp theo kích thước giảm dần `(i64, i64, u64, u64, u32, u32, u32, u32)`. Kích thước `std::mem::size_of::<QuoteAoS>()` sẽ tăng từ `48 byte` lên bao nhiêu byte, và tại sao?

- **Phân tích**:
  1. Nếu cắt `"Chiến lược quyết định"` (`250 ns`) về `0 ns`, tổng mới là `3.400 - 250 = 3.150 ns`, tức tốc độ tăng $\frac{3400}{3150} \approx 1{,}079\times$ — chỉ nhanh thêm chưa tới **8%** dù đã đạt giới hạn vật lý không thể nhanh hơn của chiến lược! Ngược lại, cắt `"Gọi hệ thống gửi"` từ `1.500 ns` xuống `250 ns` giảm tổng xuống `2.150 ns`, giúp toàn hệ thống nhanh hơn $\frac{3400}{2150} \approx 1{,}58\times$ (**36,8%** tổng độ trễ biến mất). Luôn giải quyết nút thắt lớn nhất trước.
  2. Gọi `self.slots.push(...)` khi bể đầy sẽ khiến `Vec` có thể phải tái cấp phát toàn bộ vùng nhớ trên Heap (xin vùng nhớ gấp đôi, `memcpy` toàn bộ phần tử cũ sang, giải phóng vùng cũ) **ngay giữa lúc đường nóng đang quá tải nhất** — gây ra cú khựng đuôi dài hàng microsecond và làm mất hiệu lực mọi ước lượng thời gian. Trả `None` ép tầng gọi chủ động rớt tải hoặc chuyển sang đường dự phòng trong thời gian hằng số $O(1)$, còn `exhausted_count` cung cấp tín hiệu đo lường để kỹ sư nâng dung lượng khởi động ở phiên sau.
  3. Trong Rust (cả `repr(Rust)` lẫn `repr(C)` nếu giữ thứ tự), kiểu `i64`/`u64` đòi hỏi độ căn lề `8 byte`. Với `repr(C)` đặt xen kẽ `u32` (4B) trước mỗi `u64`/`i64` (8B), trình biên dịch bắt buộc chèn **4 byte đệm ẩn** sau mỗi trong 4 trường `u32` đó để trường 8 byte kế tiếp nằm ở địa chỉ chia hết cho 8! Tổng kích thước phình từ `48 byte` lên **`64 byte`** (tốn thêm 33% RAM cho dữ liệu rỗng). Xếp các trường `8 byte` trước rồi tới `4 byte` loại bỏ sạch đệm ẩn giúp `QuoteAoS` gọn đúng `48 byte` (vẫn lưu ý rằng với `#[repr(Rust)]` mặc định, trình biên dịch có thể tự sắp xếp lại giúp ta, nhưng tự xếp giảm dần kết hợp bài kiểm thử `aos_quote_has_no_surprise_padding` giúp bảo toàn kích thước dưới mọi `repr`).

</details>

---

### 6. Đối chiếu liên ngôn ngữ (`C / C++` vs `Python / Go` vs `Rust 2024`) & Chuẩn mực Effective Rust

Cùng một bộ nguyên lý kỹ nghệ độ trễ thấp — biểu đồ logarit, tránh chia sẻ giả, vòng đệm SPSC, bể đối tượng không cấp phát và bố cục bộ nhớ AoS/SoA — ba nhóm ngôn ngữ hệ thống và ứng dụng phổ biến nhất cho thấy những đánh đổi rất rõ ràng về mức kiểm soát phần cứng và sự an toàn biên dịch:

| Khía cạnh kỹ thuật | `C / C++ (HFT truyền thống)` | `Python / Go (Ngôn ngữ có GC)` | `Rust 2024 (crate ch74)` |
|---|---|---|---|
| **Đếm bit dẫn đầu (`leading_zeros`)** | Dùng `__builtin_clzll(x)` (GCC/Clang) hoặc `std::countl_zero` (C++20); với `__builtin_clzll(0)` là **Undefined Behavior** nếu quên rẽ nhánh `x == 0`! | `int.bit_length()` (Python) an toàn nhưng tốn chi phí thông dịch; `bits.LeadingZeros64` (Go) trả về `64` cho `0` nhưng người dùng tự kiểm tra tràn khi dịch bit. | `u64::leading_zeros()` được định nghĩa tường minh (`0u64.leading_zeros() == 64`), không bao giờ UB; chế độ debug tự bắt mọi tràn dịch bit hoặc trừ tràn âm. |
| **Đường nóng không cấp phát & Độ trễ đuôi** | Kiểm soát hoàn toàn qua `mmap` / custom arena / `malloc` tắt trên hot path, nhưng rất dễ dính lỗi *use-after-free* hoặc rò rỉ khi tái dùng khe nhớ. | Python/Go phụ thuộc trình dọn rác (*GC*); ngay cả *low-latency GC* của Go vẫn tạo gai đuôi hàng trăm microsecond khi heap lớn, còn Python bị nghẽn thêm bởi GIL. | Không có bộ dọn rác (0 GC pause); `ObjectPool<T>` cấp phát sẵn một lần lúc khởi động và tái sử dụng qua chỉ số `usize` an toàn tuyệt đối. |
| **Vòng đệm SPSC không khóa (`DisruptorRing`)** | Viết với `std::atomic` + con trỏ thô; quên `memory_order_release`/`acquire` hoặc ghi nhầm cùng ô từ hai luồng là lỗi thầm lặng cực khó dò. | Kênh (`chan` trong Go) dùng khóa nội bộ (*mutex/lock*) và sao chép; viết ring lock-free bằng `sync/atomic` vẫn có thể mắc lỗi *data race* trên mảng đệm nếu thiếu kỷ luật. | Đóng gói `UnsafeCell` và cặp `Acquire`/`Release` vào duy nhất một struct với bằng chứng `SAFETY` chặt chẽ; toàn bộ phần còn lại của chương trình dùng `&self` 100% an toàn (`Send + Sync`). |
| **Căn lề dòng cache & Bố cục `AoS`/`SoA`** | Dùng `alignas(64)` và `offsetof`; dễ sai nếu quên `alignas` hoặc bị *strict aliasing* phá khi ép kiểu byte thô. | Python không cho kiểm soát bố cục dòng cache ở tầng đối tượng (mỗi `int` là một đối tượng heap riêng!); Go thiếu chỉ thị `#[repr(align(64))]` chuẩn (phải tự đệm mảng `[64]byte` thủ công). | `#[repr(C, align(64))]` kết hợp `std::mem::size_of` / `align_of` ngay trong `#[test]` biến bất biến dòng cache thành hợp đồng kiểm chứng tự động mỗi lần CI chạy. |
| **Tránh tranh chấp mượn trên bể đối tượng** | Trả con trỏ thô `OrderPacket*`; nếu dùng lại sau khi trả về bể (*use-after-free*) chương trình vẫn chạy và âm thầm ghi đè dữ liệu lệnh mới! | Trả tham chiếu đối tượng GC; vẫn có thể giữ nhầm tham chiếu cũ sau khi "reset" đối tượng quay về pool (*stale alias bug*). | Trả `usize` kết hợp `get`/`get_mut` ngăn chặn lỗi vay mượn chồng chéo `E0499`, không thể gây *use-after-free* trên `Vec<T>` ổn định. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Đo trung bình độ trễ thay cho biểu đồ phân vị logarit**:
   - ❌ **Đối mẫu**: Gom một mảng mẫu rồi in `let mean = sum / count;` và tuyên bố hệ thống đạt độ trễ `331 ns` — bỏ qua `0,1%` cú khựng `60 µs` ẩn sau trung bình.
   - ✅ **Chuẩn mực**: Dùng biểu đồ xô logarit $O(1)$ không cấp phát (`LatencyHistogram`), báo cáo đầy đủ `min`, `p50`, `p99`, `p99.9`, `max`, và đặt ngưỡng kiểm thử trên cả phân vị đuôi lẫn tỉ số `max / mean`.
2. **Dịch trái `(1u64 << (i - 1)) * 2 - 1` để tính cận trên xô**:
   - ❌ **Đối mẫu**: Viết `(1u64 << (i - 1)) * 2 - 1` — hoạt động bình thường với giá trị nhỏ nhưng **hoảng loạn tràn số (`attempt to multiply with overflow`)** ngay khi ghi nhận giá trị $\ge 2^{63}$ ($i = 64$), và không chặn trên bởi `self.max`.
   - ✅ **Chuẩn mực**: Tính `if i == 0 { 0 } else { u64::MAX >> (64 - i) }` và kẹp bằng `.min(self.max)` để đảm bảo an toàn trên toàn dải `[0, u64::MAX]` và trung thực với giá trị lớn nhất thực tế.
3. **Đặt các bộ đếm nguyên tử đa luồng sát cạnh nhau**:
   - ❌ **Đối mẫu**: Khai báo `pub write_pos: AtomicUsize, pub read_pos: AtomicUsize` liền kề trong một struct — khiến hai lõi ping-pong cùng một dòng cache `64 byte` qua giao thức MESI.
   - ✅ **Chuẩn mực**: Tách mỗi biến ghi bởi một luồng riêng sang một dòng cache độc lập bằng `#[repr(C, align(64))]` và mảng đệm `CACHE_LINE - 8`, kèm bài kiểm thử xác minh `addr_b - addr_a >= CACHE_LINE` và `align_of == CACHE_LINE`.
4. **Dùng hàng đợi `Mutex<VecDeque<T>>` hoặc vòng đệm chia `% N` trên đường nóng**:
   - ❌ **Đối mẫu**: Dùng `Mutex` trên luồng truyền sự kiện thị trường hoặc tính chỉ mục bằng `pos % N` kèm biến đếm chung — trả chi phí chuyển ngữ cảnh, chia sẻ giả và phép chia `20–40` chu kỳ trên mỗi thông điệp.
   - ✅ **Chuẩn mực**: Thiết kế SPSC `DisruptorRing<T, N>` với `N.is_power_of_two()`, chỉ mục `pos & (N - 1)`, con trỏ đơn điệu `write_pos`/`read_pos`, đồng bộ `Acquire`/`Release` và rút lô `take_batch` để chia đều chi phí hàng rào bộ nhớ.
5. **Cấp phát động hoặc giữ `&mut T` dài hạn từ `ObjectPool`**:
   - ❌ **Đối mẫu**: Gọi `Box::new(OrderPacket::default())` cho mỗi gói tin mới hoặc thiết kế `pool.acquire() -> Option<&mut T>` (khóa cứng toàn bộ pool vào một tham chiếu duy nhất và vướng ngay `E0499`).
   - ✅ **Chuẩn mực**: Cấp phát toàn bộ lúc khởi tạo bằng `ObjectPool<T>`, trả chỉ số `usize` để truyền gọn nhẹ qua `DisruptorRing` hoặc giữ nhiều khe đồng thời, tái sử dụng theo thứ tự LIFO còn nóng trong L1 cache, và từ chối trả `None` khi cạn bể.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc một tệp hơn `1.000` dòng mã liền mạch từ đầu tới cuối, năm thí nghiệm nhỏ, độc lập và tự biên dịch được dưới đây tách rời từng cơ chế cốt lõi của HFT để bạn trực tiếp chạy, thay đổi thông số và kiểm chứng các bất biến phần cứng–bộ nhớ. Phiên bản tích hợp đầy đủ kèm `30` bài kiểm thử đơn vị nằm tại [code/ch74/src/main.rs](./code/ch74/src/main.rs).

### Thí nghiệm 1: Biểu đồ Phân vị Logarit & Chứng minh "Trung bình Nói dối"

Thí nghiệm đầu tiên xây dựng `MiniHistogram` dùng `leading_zeros()` và công thức dịch phải `u64::MAX >> (64 - i)` an toàn tới `u64::MAX`, sau đó đưa `100.000` mẫu lệch phải nặng (`99%` nhanh ở `200–300 ns`, `0,9%` trượt cache ở `~2 µs`, `0,1%` khựng hệ điều hành ở `~50 µs`) để quan sát cách `p99.9` và `max` vạch trần độ trễ đuôi bị giá trị trung bình che giấu.

```rust
struct MiniHistogram {
    buckets: [u64; 65],
    count: u64,
    min: u64,
    max: u64,
    sum: u128,
}

impl MiniHistogram {
    fn new() -> Self {
        Self { buckets: [0; 65], count: 0, min: u64::MAX, max: 0, sum: 0 }
    }

    fn record(&mut self, ns: u64) {
        let idx = if ns == 0 { 0 } else { 64 - ns.leading_zeros() as usize };
        self.buckets[idx] += 1;
        self.count += 1;
        self.sum += ns as u128;
        self.min = self.min.min(ns);
        self.max = self.max.max(ns);
    }

    fn mean(&self) -> f64 {
        if self.count == 0 { 0.0 } else { self.sum as f64 / self.count as f64 }
    }

    fn percentile(&self, p: f64) -> u64 {
        if self.count == 0 { return 0; }
        let threshold = (self.count as f64 * p).ceil().max(1.0) as u64;
        let mut acc = 0u64;
        for (i, &c) in self.buckets.iter().enumerate() {
            acc += c;
            if acc >= threshold {
                let upper = if i == 0 { 0 } else { u64::MAX >> (64 - i) };
                return upper.min(self.max);
            }
        }
        self.max
    }
}

fn gen_samples(n: usize, seed: u64) -> Vec<u64> {
    let mut s = seed;
    (0..n).map(|_| {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let r = (s >> 33) % 10_000;
        match r {
            0..=9_899 => 200 + r % 100,
            9_900..=9_989 => 2_000 + r % 500,
            _ => 50_000 + r % 10_000,
        }
    }).collect()
}

fn main() {
    let mut hist = MiniHistogram::new();
    for x in gen_samples(100_000, 42) {
        hist.record(x);
    }
    assert!(hist.percentile(0.99) < 512);
    assert!(hist.percentile(0.999) > 2_000);
    assert!(hist.max as f64 > hist.mean() * 100.0);
    println!(
        "Thí nghiệm 1 OK: p50={} p99={} p99.9={} max={} (mean={:.0})",
        hist.percentile(0.5),
        hist.percentile(0.99),
        hist.percentile(0.999),
        hist.max,
        hist.mean()
    );

    // Kiểm tra biên cực trị không tràn số học khi i = 64
    hist.record(u64::MAX);
    assert_eq!(hist.percentile(1.0), u64::MAX);
}
```

### Thí nghiệm 2: Chứng minh Bố cục Dòng Cache `#[repr(C, align(64))]` Chống Chia sẻ giả

Thí nghiệm thứ hai đối chiếu trực tiếp hai biến nguyên tử nằm cùng dòng cache (`SameLine`) và hai biến được cách ly bằng `#[repr(C, align(64))]` (`SplitLine`), kiểm tra khoảng cách byte thực tế trong RAM (`8 byte` vs `64 byte`) và chạy cập nhật đồng thời trên hai luồng thật qua `std::thread::scope` để xác nhận hai luồng ghi độc lập hoàn toàn chính xác.

```rust
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};

const LINE: usize = 64;

#[repr(C)]
struct SameLine {
    a: AtomicUsize,
    b: AtomicUsize,
}

#[repr(C, align(64))]
struct PaddedCell {
    val: AtomicUsize,
    _pad: [u8; LINE - 8],
}

#[repr(C)]
struct SplitLine {
    a: PaddedCell,
    b: PaddedCell,
}

fn main() {
    let same = SameLine { a: AtomicUsize::new(0), b: AtomicUsize::new(0) };
    let split = SplitLine {
        a: PaddedCell { val: AtomicUsize::new(0), _pad: [0; LINE - 8] },
        b: PaddedCell { val: AtomicUsize::new(0), _pad: [0; LINE - 8] },
    };

    let same_gap = (&same.b as *const _ as usize) - (&same.a as *const _ as usize);
    let split_gap = (&split.b as *const _ as usize) - (&split.a as *const _ as usize);
    assert!(same_gap < LINE);
    assert!(split_gap >= LINE);
    assert_eq!(std::mem::align_of::<PaddedCell>(), LINE);

    std::thread::scope(|s| {
        s.spawn(|| {
            for i in 0..10_000usize {
                black_box(split.a.val.fetch_add(1, Ordering::Relaxed) ^ i);
            }
        });
        s.spawn(|| {
            for i in 0..10_000usize {
                black_box(split.b.val.fetch_add(1, Ordering::Relaxed) ^ i);
            }
        });
    });

    assert_eq!(split.a.val.load(Ordering::Relaxed), 10_000);
    assert_eq!(split.b.val.load(Ordering::Relaxed), 10_000);
    println!("Thí nghiệm 2 OK: same_gap={same_gap}B (chia sẻ giả) vs split_gap={split_gap}B (cách ly dòng cache).");
}
```

### Thí nghiệm 3: Vòng Disruptor SPSC Đa luồng với `Acquire` / `Release` & `take_batch`

Thí nghiệm thứ ba chạy thực tế mô hình Một-Ghi-Một-Đọc xuyên qua hai luồng OS thật (`std::thread::scope`) trên `MiniRing<u64, 64>`, truyền tuần tự `4.096` sự kiện (vòng qua mảng `64` ô tới `64` vòng liên tiếp!) trong khi luồng tiêu thụ gom theo lô qua `take_batch`, chứng minh không rớt gói tin, không trùng lặp và bảo toàn thứ tự FIFO tuyệt đối mà không dùng bất kỳ `Mutex` nào.

```rust
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicUsize, Ordering};

const CACHE: usize = 64;

#[repr(C, align(64))]
struct MiniRing<T, const N: usize> {
    slots: UnsafeCell<[Option<T>; N]>,
    _p1: [u8; CACHE],
    write_pos: AtomicUsize,
    _p2: [u8; CACHE - 8],
    read_pos: AtomicUsize,
    _p3: [u8; CACHE - 8],
}

unsafe impl<T: Send, const N: usize> Sync for MiniRing<T, N> {}

impl<T, const N: usize> MiniRing<T, N> {
    fn new() -> Self {
        assert!(N.is_power_of_two());
        Self {
            slots: UnsafeCell::new(std::array::from_fn(|_| None)),
            _p1: [0; CACHE],
            write_pos: AtomicUsize::new(0),
            _p2: [0; CACHE - 8],
            read_pos: AtomicUsize::new(0),
            _p3: [0; CACHE - 8],
        }
    }

    fn push(&self, val: T) -> Result<(), T> {
        let w = self.write_pos.load(Ordering::Relaxed);
        let r = self.read_pos.load(Ordering::Acquire);
        if w - r == N { return Err(val); }
        unsafe { (*self.slots.get())[w & (N - 1)] = Some(val); }
        self.write_pos.store(w + 1, Ordering::Release);
        Ok(())
    }

    fn take_batch(&self, max: usize, out: &mut Vec<T>) -> usize {
        let r = self.read_pos.load(Ordering::Relaxed);
        let w = self.write_pos.load(Ordering::Acquire);
        let n = (w - r).min(max);
        for i in 0..n {
            if let Some(x) = unsafe { (*self.slots.get())[(r + i) & (N - 1)].take() } {
                out.push(x);
            }
        }
        if n > 0 { self.read_pos.store(r + n, Ordering::Release); }
        n
    }
}

fn main() {
    let ring: MiniRing<u64, 64> = MiniRing::new();
    let total = 4_096u64;
    let mut received = Vec::with_capacity(total as usize);

    std::thread::scope(|s| {
        s.spawn(|| {
            for seq in 0..total {
                let mut item = seq;
                while let Err(back) = ring.push(item) {
                    item = back;
                    std::hint::spin_loop();
                }
            }
        });
        while received.len() < total as usize {
            if ring.take_batch(16, &mut received) == 0 {
                std::hint::spin_loop();
            }
        }
    });

    assert_eq!(received.len(), total as usize);
    assert!(received.iter().enumerate().all(|(i, &v)| i as u64 == v));
    println!("Thí nghiệm 3 OK: truyền trọn vẹn {total} bản tin qua vòng 64 ô theo FIFO, 0 Mutex.");
}
```

### Thí nghiệm 4: Bể Đối tượng Không Cấp phát (`ObjectPool`) & Căn lề Dòng Cache `OrderPacket`

Thí nghiệm thứ tư chứng minh ba tính chất sống còn của đường nóng không cấp phát: kích thước `OrderPacket` khớp trọn `64 byte`, ô vừa được `release` lập tức được cấp phát lại ở lần `acquire` kế tiếp (giữ nguyên tính cục bộ L1 cache), và khi bể cạn kiệt, `acquire()` trả `None` kèm ghi nhận `exhausted_count` thay vì gọi xuống bộ cấp phát hệ thống.

```rust
#[derive(Clone, Default, PartialEq, Debug)]
struct OrderPacket {
    order_id: u64,
    price: i64,
    quantity: i64,
    symbol_id: u32,
    side: u8,
    _reserved: [u8; 32],
}

struct MiniPool<T> {
    free: Vec<usize>,
    slots: Vec<T>,
    exhausted_count: u64,
}

impl<T: Default + Clone> MiniPool<T> {
    fn new(cap: usize) -> Self {
        Self { free: (0..cap).rev().collect(), slots: vec![T::default(); cap], exhausted_count: 0 }
    }
    fn acquire(&mut self) -> Option<usize> {
        match self.free.pop() {
            Some(idx) => Some(idx),
            None => { self.exhausted_count += 1; None }
        }
    }
    fn release(&mut self, idx: usize) { self.free.push(idx); }
}

fn main() {
    assert_eq!(std::mem::size_of::<OrderPacket>(), 64);
    let mut pool: MiniPool<OrderPacket> = MiniPool::new(2);

    let s0 = pool.acquire().unwrap();
    let s1 = pool.acquire().unwrap();
    assert_ne!(s0, s1);
    assert!(pool.acquire().is_none()); // Từ chối tải thay vì cấp phát động!
    assert_eq!(pool.exhausted_count, 1);

    let pkt = &mut pool.slots[s0];
    pkt.order_id = 888;
    pkt.price = 10_050;
    pkt.quantity = 25;
    pkt.symbol_id = 7;
    pkt.side = 1;
    pool.release(s0);
    let reused = pool.acquire().unwrap();
    assert_eq!(reused, s0); // Lấy lại đúng ô vừa trả — còn nóng trong L1 cache
    let got = &pool.slots[reused];
    assert_eq!((got.order_id, got.price, got.quantity, got.symbol_id, got.side), (888, 10_050, 25, 7, 1));
    println!("Thí nghiệm 4 OK: OrderPacket = 64B, tái dùng LIFO khe {reused}, exhausted={}.", pool.exhausted_count);
}
```

### Thí nghiệm 5: So sánh Băng thông RAM `AoS` vs `SoA` & Bộ phân tích Ngân sách Amdahl

Thí nghiệm cuối cùng xác minh lợi thế sắp xếp trường giảm dần trên `QuoteAoS` (`48 byte` với `0 byte` đệm ẩn), định lượng mức tiết kiệm băng thông RAM gấp `6,0×` của `QuoteSoA` khi quét `bid_price` trên `100.000` phần tử, và áp dụng trực tiếp Định luật Amdahl để chỉ ra vì sao hệ thống POSIX (`3.400 ns`) phải ưu tiên *kernel bypass* còn hệ thống *kernel bypass* (`805 ns`) phải tiến xuống FPGA.

```rust
#[derive(Clone, Copy, Default)]
struct QuoteAoS {
    bid_price: i64,
    ask_price: i64,
    timestamp: u64,
    flags: u64,
    symbol_id: u32,
    bid_qty: u32,
    ask_qty: u32,
    _reserved: u32,
}

struct QuoteSoA {
    bid_price: Vec<i64>,
}

fn amdahls_limit(total_ns: u64, bottleneck_ns: u64) -> f64 {
    total_ns as f64 / (total_ns - bottleneck_ns) as f64
}

fn main() {
    // 1. Không có byte đệm ẩn khi xếp trường theo kích thước giảm dần
    assert_eq!(std::mem::size_of::<QuoteAoS>(), 48);
    let sample = QuoteAoS {
        bid_price: 10_050,
        ask_price: 10_055,
        timestamp: 1_000,
        flags: 1,
        symbol_id: 7,
        bid_qty: 100,
        ask_qty: 120,
        _reserved: 0,
    };
    assert_eq!(sample.ask_price - sample.bid_price, 5);
    assert_eq!((sample.timestamp, sample.flags, sample.symbol_id, sample.bid_qty, sample.ask_qty), (1_000, 1, 7, 100, 120));

    // 2. Băng thông RAM khi quét duy nhất trường `bid_price` (8 byte)
    let n = 100_000usize;
    let soa = QuoteSoA { bid_price: vec![sample.bid_price; n] };
    let aos_bytes = n * std::mem::size_of::<QuoteAoS>();
    let soa_bytes = soa.bid_price.len() * std::mem::size_of::<i64>();
    let ratio = aos_bytes as f64 / soa_bytes as f64;
    assert!((ratio - 6.0).abs() < 1e-9);

    // 3. Định luật Amdahl cho hai kiến trúc ngân sách
    let posix_speedup = amdahls_limit(3_400, 1_500);       // syscall gửi chiếm 1500/3400 ns
    let kb_speedup_strategy = amdahls_limit(805, 120);     // tối ưu chiến lược chỉ chiếm 120/805 ns
    assert!(posix_speedup < 1.8 && kb_speedup_strategy < 1.2);
    println!("Thí nghiệm 5 OK: SoA tiết kiệm {ratio:.1}× RAM; trần Amdahl POSIX={posix_speedup:.2}×, tối ưu chiến lược KB={kb_speedup_strategy:.2}×.");
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch74/src/main.rs](./code/ch74/src/main.rs))**: Triển khai trọn vẹn cả sáu tầng nền tảng HFT bằng Rust 2024 thuần `std` (`0` phụ thuộc ngoài, không `#[allow(dead_code)]`, chú giải đầy đủ các khối `SAFETY` cho `UnsafeCell`) cùng **`30` bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch74` và `cargo test -p ch74` (hoặc kiểm thử độc lập bằng `rustc --edition 2024 --test -D warnings code/ch74/src/main.rs`).

### Giải phẫu Kiến trúc Crate `ch74` & Bất biến Kỹ thuật

Crate [code/ch74/src/main.rs](./code/ch74/src/main.rs) kết nối sáu thành phần độc lập về mặt trách nhiệm nhưng bổ trợ chặt chẽ trên đường dữ liệu HFT:

1. **Bộ đo phân vị logarit (`LatencyHistogram` & `gen_latency_samples`)**: Ghi nhận mẫu theo thời gian hằng số $O(1)$ không cấp phát thông qua `ns.leading_zeros()`, tránh tràn số tại biên `i = 64` bằng dịch phải `u64::MAX >> (64 - i)` và chặn kết quả bằng `self.max`. Hàm `gen_latency_samples` sử dụng bộ sinh đồng dư tuyến tính LCG tất định tạo phân phối `3` dải (`99%` nhanh, `0,9%` vừa, `0,1%` đuôi dài) để mọi lần chạy và kiểm thử đều tái lập y hệt.
2. **Cách ly dòng cache (`CACHE_LINE`, `SameLineCounters`, `PaddedCounter`, `SplitLineCounters`)**: Minh họa định lượng sự khác biệt giữa bố cục mặc định không đệm (`16 byte`, `addr_b - addr_a = 8 B`) và bố cục căn lề `#[repr(C, align(64))]` (`128 byte`, `addr_b - addr_a = 64 B`).
3. **Kênh truyền SPSC không khóa (`DisruptorRing<T, N>`)**: Kiểm tra sức chứa lũy thừa của 2 lúc khởi tạo, dùng chỉ mục mặt nạ `v & (N - 1)`, tách biệt `slots`, `write_pos` và `read_pos` bằng các trường đệm `CACHE_LINE`, và chứng minh tính an toàn của `UnsafeCell` qua cặp `Release`–`Acquire` cho cả đọc đơn (`take`) lẫn đọc lô (`take_batch`).
4. **Bể đối tượng không cấp phát (`ObjectPool<T>` & `OrderPacket`)**: Định cỡ gói lệnh đúng `64 byte` một dòng cache, trả về chỉ số `usize` để tránh khóa vòng đời mượn, giữ chỉ số mới trả ở đỉnh ngăn xếp LIFO và đếm `exhausted_count` khi chạm trần dung lượng.
5. **Bố cục bảng báo giá (`QuoteAoS` & `QuoteTableSoA`)**: Giữ `QuoteAoS` gọn `48 byte` nhờ sắp xếp trường giảm dần (kiểm chứng bằng `aos_quote_has_no_surprise_padding`), đồng thời cung cấp `QuoteTableSoA` để cắt `6,0×` lưu lượng RAM khi quét theo cột.
6. **Phân tích ngân sách (`LatencyStage`, `LatencyBudget`)**: Tính tổng độ trễ, đối chiếu trần `budget_ns`, tìm chặng nghẽn cổ chai (`bottleneck`) và tính trần tăng tốc `max_speedup_if_bottleneck_removed` theo Định luật Amdahl.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình hệ thống độ trễ thấp không dùng bộ cấp phát hay khóa hệ điều hành trong Rust 2024, bạn sẽ thường xuyên gặp năm lỗi biên dịch kinh điển và hai cái bẫy lúc chạy dưới đây:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Runtime | Nguyên nhân trong mã nguồn HFT | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0277 (Default)** | ``the trait bound `[u8; 64]: Default` is not satisfied`` | Gắn `#[derive(Default)]` lên một cấu trúc gói tin có chứa mảng lớn hơn `32` phần tử (như `[u8; 64]`). | Tự cài `impl Default` thủ công, hoặc tách thành các trường có nghĩa kèm phần đệm `[u8; 32]` như `OrderPacket`. |
| **E0277 (Sync)** | `` `UnsafeCell<[Option<u64>; 8]>` cannot be shared between threads safely`` | Chia sẻ vòng đệm chứa `UnsafeCell` giữa luồng sản xuất và luồng tiêu thụ nhưng quên chứng minh bất biến `unsafe impl Sync`. | Kiểm tra điều kiện SPSC (`T: Send`, mỗi con trỏ chỉ một bên ghi) rồi cài tường minh `unsafe impl<T: Send, const N: usize> Sync for Ring<T, N> {}` kèm chú giải `SAFETY`. |
| **E0507** | ``cannot move out of index of `Vec<Option<T>>` `` | Cố di chuyển trực tiếp phần tử `T` ra khỏi mảng hoặc `Vec` trong vòng đệm qua chỉ mục (`self.slots[i].unwrap()`). | Lấy phần tử qua `.take()` (thay thế bằng `None` tại chỗ) hoặc `std::mem::replace` để giữ ô nhớ luôn ở trạng thái hợp lệ. |
| **E0596** | `cannot borrow data in an Arc as mutable` | Khai báo `push(&mut self)` rồi cố chia sẻ vòng đệm giữa hai luồng thông qua `Arc` hoặc `&Ring`. | Chuyển chữ ký thành `push(&self)` sử dụng interior mutability an toàn qua `UnsafeCell` và các con trỏ nguyên tử `AtomicUsize`. |
| **E0499** | `cannot borrow *pool as mutable more than once at a time` | Giữ tham chiếu `&mut T` lấy từ `pool.get_mut(idx)` rồi đồng thời gọi `pool.release(idx)` hoặc `pool.acquire()`. | Kết thúc vòng đời sử dụng tham chiếu `&mut T` trước khi trả chỉ số `idx`, hoặc truyền chỉ số `usize` thay cho tham chiếu giữa các thành phần. |
| **Tràn bit / Tối ưu xóa vòng lặp** | `attempt to multiply with overflow` hoặc đo ra `0 ns` | Tính cận trên xô bằng `(1u64 << (i - 1)) * 2 - 1` khi `i = 64`, hoặc viết benchmark không giữ kết quả nên LLVM xóa sạch phép tính. | Dùng `u64::MAX >> (64 - i)` để tính cận trên an toàn cho mọi `i ∈ [1, 64]`, và bọc phép tính đo đạc trong `std::hint::black_box(...)`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi cố dùng `#[derive(Default)]` cho một mảng `64 byte` thô (`E0277` về trait `Default`) và khi cố chia sẻ trực tiếp một struct chứa `UnsafeCell` qua ranh giới luồng mà chưa cài `Sync` (`E0277` về an toàn đa luồng):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (E0277 trên mảng [u8; 64] và UnsafeCell):
use std::cell::UnsafeCell;

#[derive(Default)]
struct RawPacket {
    bytes: [u8; 64],
}

struct NaiveRing<T, const N: usize> {
    slots: UnsafeCell<[Option<T>; N]>,
}

fn require_sync<T: Sync>(_x: &T) {}

fn main() {
    let _p = RawPacket::default();
    let r: NaiveRing<u64, 8> = NaiveRing { slots: UnsafeCell::new([None; 8]) };
    require_sync(&r);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0277]: the trait bound `[u8; 64]: Default` is not satisfied
 --> <anon>:5:5
  |
3 | #[derive(Default)]
  |          ------- in this derive macro expansion
4 | struct RawPacket {
5 |     bytes: [u8; 64],
  |     ^^^^^^^^^^^^^^^ the trait `Default` is not implemented for `[u8; 64]`
  |
  = help: the following other types implement trait `Default`:
            &[T]
            &mut [T]
            [T; 0]
            [T; 1]
          ... (và tới [T; 32])

error[E0277]: `UnsafeCell<[Option<u64>; 8]>` cannot be shared between threads safely
  --> <anon>:17:18
   |
17 |     require_sync(&r);
   |     ------------ ^^ `UnsafeCell<[Option<u64>; 8]>` cannot be shared between threads safely
   |     |
   |     required by a bound introduced by this call
   |
   = help: within `NaiveRing<u64, 8>`, the trait `Sync` is not implemented for `UnsafeCell<[Option<u64>; 8]>`
note: required because it appears within the type `NaiveRing<u64, 8>`
  --> <anon>:9:5
   |
 8 | struct NaiveRing<T, const N: usize> {
 9 |     slots: UnsafeCell<[Option<T>; N]>,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ required by this field
```

Tương tự, khi viết vòng đệm lấy giá trị trực tiếp qua chỉ mục `Vec` (`E0507`), dùng `&mut self` qua `Arc` (`E0596`), hoặc giữ tham chiếu `&mut T` trong khi trả khe về `ObjectPool` (`E0499`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (E0507, E0596, E0499 trên Ring & Pool):
use std::sync::Arc;

struct Ring<T> {
    buf: Vec<Option<T>>,
}

impl<T> Ring<T> {
    fn push(&mut self, v: T) { self.buf.push(Some(v)); }
    fn pop_slot(&mut self, i: usize) -> T { self.buf[i].unwrap() }
}

struct Pool<T> {
    slots: Vec<T>,
    free: Vec<usize>,
}

impl<T> Pool<T> {
    fn get_mut(&mut self, i: usize) -> &mut T { &mut self.slots[i] }
    fn release(&mut self, i: usize) { self.free.push(i); }
}

fn demo_e0596(ring: Arc<Ring<u64>>) {
    ring.push(42);
}

fn demo_e0499(pool: &mut Pool<u64>, idx: usize) {
    let slot_ref = pool.get_mut(idx);
    pool.release(idx);
    *slot_ref = 99;
}

fn main() {
    let _ = (demo_e0596, demo_e0499);
}
```

```text
error[E0507]: cannot move out of index of `Vec<Option<T>>`
  --> <anon>:10:45
   |
10 |     fn pop_slot(&mut self, i: usize) -> T { self.buf[i].unwrap() }
   |                                             ^^^^^^^^^^^ -------- value moved due to this method call
   |                                             |
   |                                             move occurs because value has type `Option<T>`, which does not implement the `Copy` trait
   |
help: consider calling `.as_ref()` to borrow the value's contents
help: consider calling `.as_mut()` to mutably borrow the value's contents

error[E0596]: cannot borrow data in an `Arc` as mutable
  --> <anon>:24:5
   |
24 |     ring.push(42);
   |     ^^^^ cannot borrow as mutable
   |
   = help: trait `DerefMut` is required to modify through a dereference, but it is not implemented for `Arc<Ring<u64>>`

error[E0499]: cannot borrow `*pool` as mutable more than once at a time
  --> <anon>:29:5
   |
28 |     let slot_ref = pool.get_mut(idx);
   |                    ---- first mutable borrow occurs here
29 |     pool.release(idx);
   |     ^^^^ second mutable borrow occurs here
30 |     *slot_ref = 99;
   |     -------------- first borrow later used here
```

### Thực nghiệm đo đạc thực tế trên phần cứng (`code/ch80_simd_bench`)

Chạy benchmark đa luồng thật bằng `cargo run --release -p ch80_simd_bench` (kiến trúc máy chủ kiểm chứng: `x86_64`, `2` luồng OS `std::thread::scope`, mỗi luồng tăng `2.000.000` lần nguyên tử và quét `131.072` bản ghi qua `std::hint::black_box`):

| Phép đo phần cứng thật (`--release`) | Cấu hình chậm (Mặc định) | Cấu hình tối ưu cache/bố cục | Tốc độ cải thiện đo được |
|---|---|---|---|
| **Chia sẻ giả đa luồng** (`AdjacentCounters` vs `#[repr(C, align(64))]`) | `70.496 ms` | `11.598 ms` | **Nhanh hơn `6.08×`** |
| **Quét trường nóng** (`AoS` 64B vs `SoA` mảng liền kề) | `38.847 ms` | `9.007 ms` | **Nhanh hơn `4.31×`** |

Số liệu thực nghiệm khẳng định đúng dự đoán của giao thức MESI và Cache Line `64 byte`: chỉ một thuộc tính `#[repr(C, align(64))]` đã loại bỏ hoàn toàn lưu lượng RFO giữa hai lõi CPU và tăng thông lượng bộ đếm hơn `6` lần mà không cần dùng khóa hay đổi thuật toán.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Đo phân vị, không đo trung bình**: Phân phối độ trễ lệch phải nặng có thể cho trung bình `331 ns` nhưng che giấu cú khựng `60 µs` ở `p99.9` và `max` — biểu đồ logarit $O(1)$ không cấp phát giúp phát hiện cái đuôi đúng lúc nó xuất hiện.
2. **Đệm dòng cache `#[repr(C, align(64))]` tiêu diệt chia sẻ giả**: Hai biến nguyên tử ghi bởi hai lõi khác nhau nhưng nằm chung một dòng cache `64 byte` sẽ liên tục vô hiệu hóa L1 của nhau qua RFO/MESI, làm tụt tốc độ `5–10` lần dù không có khóa nào.
3. **Vòng Disruptor thắng nhờ ba bất biến**: Sức chứa lũy thừa của 2 thay `%` bằng `& (N - 1)`, hai con trỏ đơn điệu tận dụng trọn `N` ô nhớ không bỏ trống ô nào, và cặp `Release`–`Acquire` cho phép truyền lô thông lượng cao qua `UnsafeCell` không dùng `Mutex`.
4. **Đường nóng không cấp phát & Chọn bố cục bộ nhớ theo mẫu truy cập**: `ObjectPool` trả chỉ số `usize` để tránh xung đột vòng đời mượn và tái dùng khe nóng trong L1 cache; `SoA` tiết kiệm băng thông gấp nhiều lần `AoS` khi quét theo cột, còn `AoS` xếp trường giảm dần giúp giảm trượt cache khi đọc trọn bản ghi.
5. **Ngân sách độ trễ & Định luật Amdahl định hướng tối ưu**: Đo và xếp hạng từng chặng *tick-to-trade* chỉ ra đúng nút thắt cổ chai — giải thích vì sao hệ thống POSIX phải chuyển sang *kernel bypass*, và hệ thống *kernel bypass* cuối cùng phải xuống FPGA.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ đo Thời gian Hiệu chỉnh & Loại nhiễu đồng hồ `CalibratedClock`)**:
   Gọi `std::time::Instant::now()` tự nó tiêu tốn vài chục nanosecond trên hầu hết hệ điều hành. Khi đo một thao tác ngắn (~`50–150 ns`), nếu không trừ chi phí gọi đồng hồ, số liệu sẽ bị đội lên sai lệch lớn.
   - Xây dựng `pub struct CalibratedClock { overhead_ns: u64 }` với `pub fn calibrate(samples: usize) -> Self`: đo `samples` lần hai lệnh `Instant::now()` liên tiếp, sắp xếp kết quả và lấy **trung vị** (không lấy trung bình vì nhiễu OS lệch phải nặng) làm `overhead_ns`.
   - Cài đặt `pub fn measure_ns<F: FnOnce() -> R, R>(&self, f: F) -> (R, u64)` bọc kết quả trong `std::hint::black_box` và trừ `overhead_ns` bằng `saturating_sub`.
   - Viết `#[test]` và `fn main()` kết hợp `CalibratedClock` với `LatencyHistogram` của crate `ch74` để ghi nhận `100` phép đo và xác nhận `hist.count == 100`.

2. **Bài tập 2 (Trung bình — Vòng Disruptor Một-Ghi Nhiều-Đọc `MultiReaderRing<T, N>`)**:
   Trong hệ thống HFT thật, cùng một dòng sự kiện thị trường từ card mạng thường phải phát tán (*fan-out*) đồng thời tới ba dịch vụ: cập nhật sổ lệnh, ghi nhật ký kiểm toán, và giám sát rủi ro — mỗi bên chạy với tốc độ riêng.
   - Xây dựng `pub struct MultiReaderRing<T, const N: usize>` dùng mảng sức chứa lũy thừa của 2, một con trỏ `write_pos: u64` và mảng `read_pos: Vec<u64>` (mỗi người tiêu thụ giữ một con trỏ đọc riêng).
   - Cài đặt `publish(&mut self, value: T) -> bool` (người ghi chỉ bị chặn bởi **người đọc chậm nhất** `min(read_pos)`), `read(&mut self, reader: usize) -> Option<T>`, và `lags(&self) -> Vec<u64>` trả về độ trễ tụt hậu của từng người đọc.
   - Viết `#[test]` và `fn main()` kiểm chứng người đọc nhanh đọc hết mà không làm người ghi đè lên dữ liệu người đọc chậm chưa đọc tới, và kiểm tra giá trị `lags()`.

3. **Bài tập 3 (Nâng cao — Đường ống Không Cấp phát Kết hợp `ObjectPool<OrderPacket>` + `DisruptorRing<usize, N>` + `LatencyHistogram`)**:
   Thay vì sao chép nguyên gói lệnh `64 byte` (`OrderPacket`) đi qua vòng đệm `DisruptorRing`, các hệ thống HFT thực chiến chỉ đẩy **chỉ số khe nhớ `usize`** qua vòng đệm, còn bản thân gói `64 byte` nằm yên tại chỗ trong `ObjectPool`:
   - Sử dụng trực tiếp `OrderPacket`, `ObjectPool`, `DisruptorRing` và `LatencyHistogram` của crate `ch74` để xây dựng `pub struct ZeroAllocPipeline<const N: usize>` gồm `pool: ObjectPool<OrderPacket>`, `ring: DisruptorRing<usize, N>`, `hist: LatencyHistogram`, và hai bộ đếm `pub submitted: u64`, `pub dropped: u64`.
   - Cài đặt `pub fn submit_order(&mut self, order_id: u64, price: i64, quantity: i64, symbol_id: u32, side: u8) -> bool`: mượn một chỉ số khe từ `pool`, ghi thông tin vào `OrderPacket`, đẩy chỉ số vào `ring`. Nếu `pool` cạn hoặc `ring` đầy (nhớ trả lại khe về `pool` nếu `ring.push` thất bại để tránh rò rỉ khe!), tăng `self.dropped += 1` và trả `false`.
   - Cài đặt `pub fn process_batch(&mut self, max: usize, simulated_ns: u64) -> Vec<u64>`: rút tối đa `max` chỉ số qua `ring.take_batch`, đọc `order_id`, ghi `simulated_ns` vào `hist`, trả từng chỉ số về `pool.release(idx)`, và trả về danh sách `order_id` đã xử lý đúng thứ tự FIFO. Viết `#[test]` và `fn main()` kiểm chứng không rò rỉ khe nhớ khi vòng đầy (`pool.available()` khôi phục trọn vẹn sau xử lý) và kiểm tra từ chối sạch khi quá tải.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `costs.sort_unstable()` trên `Vec<u64>` rồi lấy `costs[samples / 2]` để có trung vị ổn định trước các đột biến hiếm gặp của bộ lập lịch OS. Trong `measure_ns`, luôn đi qua `std::hint::black_box(f())` để trình biên dịch không tối ưu hóa bỏ qua phép tính cần đo, và dùng `raw.saturating_sub(self.overhead_ns)` vì thao tác cực nhanh có thể nhỏ hơn độ phân giải đồng hồ ở một số lần đo.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::time::Instant;

pub struct CalibratedClock {
    overhead_ns: u64,
}

impl CalibratedClock {
    pub fn calibrate(samples: usize) -> Self {
        assert!(samples > 0, "cần ít nhất một mẫu để hiệu chỉnh");
        let mut costs = Vec::with_capacity(samples);
        for _ in 0..samples {
            let t0 = Instant::now();
            let t1 = Instant::now();
            costs.push(t1.duration_since(t0).as_nanos() as u64);
        }
        costs.sort_unstable();
        // Lấy TRUNG VỊ, không lấy trung bình: nhiễu hệ điều hành lệch phải mạnh.
        Self {
            overhead_ns: costs[samples / 2],
        }
    }

    pub fn overhead_ns(&self) -> u64 {
        self.overhead_ns
    }

    pub fn measure_ns<F: FnOnce() -> R, R>(&self, f: F) -> (R, u64) {
        let t0 = Instant::now();
        let result = std::hint::black_box(f());
        let raw = t0.elapsed().as_nanos() as u64;
        (result, raw.saturating_sub(self.overhead_ns))
    }
}

#[test]
fn calibrated_clock_records_into_latency_histogram() {
    let clock = CalibratedClock::calibrate(25);
    let mut hist = LatencyHistogram::new();
    for i in 0..100u64 {
        let (sum, ns) = clock.measure_ns(|| i.wrapping_mul(17).wrapping_add(3));
        assert_eq!(sum, i * 17 + 3);
        hist.record(ns);
    }
    assert_eq!(hist.count, 100);
    assert!(hist.percentile(0.5) <= hist.max);
}

fn main() {
    let clock = CalibratedClock::calibrate(51);
    let mut hist = LatencyHistogram::new();
    for i in 0..100u64 {
        let (_val, ns) = clock.measure_ns(|| (0..16).fold(i, |acc, x| acc.wrapping_add(x)));
        hist.record(ns);
    }
    println!(
        "Bài tập 1 OK: overhead={} ns · {}",
        clock.overhead_ns(),
        hist.summary()
    );
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Để chặn ghi đè lên phần tử mà một người đọc chậm chưa tiêu thụ, chỉ cần tính rào chắn `slowest = self.read_pos.iter().copied().min().unwrap_or(self.write_pos)` trong `publish`: nếu `self.write_pos - slowest >= N as u64`, vòng đã đầy đối với ít nhất một người tiêu thụ và buộc phải từ chối. Trong `read(reader)`, kiểm tra `self.read_pos[reader] >= self.write_pos` trước khi clone phần tử và tăng riêng `self.read_pos[reader]`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct MultiReaderRing<T, const N: usize> {
    slots: Vec<Option<T>>,
    write_pos: u64,
    /// Mỗi người tiêu thụ giữ con trỏ đọc riêng.
    read_pos: Vec<u64>,
}

impl<T: Clone, const N: usize> MultiReaderRing<T, N> {
    pub fn new(readers: usize) -> Self {
        assert!(N.is_power_of_two(), "N phải là luỹ thừa của 2");
        Self {
            slots: (0..N).map(|_| None).collect(),
            write_pos: 0,
            read_pos: vec![0; readers],
        }
    }

    /// Rào chắn: người ghi bị chặn bởi NGƯỜI ĐỌC CHẬM NHẤT.
    fn slowest(&self) -> u64 {
        self.read_pos.iter().copied().min().unwrap_or(self.write_pos)
    }

    pub fn publish(&mut self, value: T) -> bool {
        if self.write_pos - self.slowest() >= N as u64 {
            return false;
        }
        let i = (self.write_pos as usize) & (N - 1);
        self.slots[i] = Some(value);
        self.write_pos += 1;
        true
    }

    pub fn read(&mut self, reader: usize) -> Option<T> {
        if reader >= self.read_pos.len() || self.read_pos[reader] >= self.write_pos {
            return None;
        }
        let i = (self.read_pos[reader] as usize) & (N - 1);
        let v = self.slots[i].clone();
        self.read_pos[reader] += 1;
        v
    }

    /// Mỗi người đọc đang tụt lại bao xa — dấu hiệu cảnh báo sớm.
    pub fn lags(&self) -> Vec<u64> {
        self.read_pos.iter().map(|&r| self.write_pos - r).collect()
    }
}

#[test]
fn slowest_reader_gates_publisher_and_tracks_lags() {
    let mut ring: MultiReaderRing<u64, 4> = MultiReaderRing::new(2);
    for x in 10..14 {
        assert!(ring.publish(x));
    }
    assert!(!ring.publish(99), "đầy vì cả 2 reader chưa đọc");

    // Reader 0 đọc 3 phần tử, Reader 1 chưa đọc → vẫn bị kẹt ở phần tử 0!
    assert_eq!(ring.read(0), Some(10));
    assert_eq!(ring.read(0), Some(11));
    assert_eq!(ring.read(0), Some(12));
    assert_eq!(ring.lags(), vec![1, 4]);
    assert!(!ring.publish(99), "reader 1 vẫn tụt 4 ô nên chưa được ghi đè");

    // Khi reader 1 đọc qua ô đầu tiên → nhả đúng 1 khe cho publisher
    assert_eq!(ring.read(1), Some(10));
    assert_eq!(ring.lags(), vec![1, 3]);
    assert!(ring.publish(99));
    assert_eq!(ring.read(0), Some(13));
    assert_eq!(ring.read(0), Some(99));
}

fn main() {
    let mut ring: MultiReaderRing<u64, 4> = MultiReaderRing::new(2);
    ring.publish(1);
    ring.publish(2);
    let _ = ring.read(0);
    println!("Bài tập 2 OK: độ trễ các reader = {:?}", ring.lags());
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Mấu chốt tránh **rò rỉ chỉ số khe nhớ (*slot leak*)** nằm ở thứ tự xử lý lỗi trong `submit_order`: sau khi gọi `self.pool.acquire()` thành công lấy được `idx`, nếu `self.ring.push(idx)` trả về `Err(idx)`, bắt buộc phải gọi ngay `self.pool.release(idx)` trước khi tăng `self.dropped` và trả về `false`! Khi rút trong `process_batch`, truyền một `Vec<usize>` (nên cấp phát trước một `batch` dung lượng `N` trong struct để không cấp phát lại lúc chạy) cho `self.ring.take_batch(max, &mut batch)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct ZeroAllocPipeline<const N: usize> {
    pub pool: ObjectPool<OrderPacket>,
    pub ring: DisruptorRing<usize, N>,
    pub hist: LatencyHistogram,
    batch_scratch: Vec<usize>,
    pub submitted: u64,
    pub dropped: u64,
}

impl<const N: usize> ZeroAllocPipeline<N> {
    pub fn new(pool_capacity: usize) -> Self {
        Self {
            pool: ObjectPool::new(pool_capacity),
            ring: DisruptorRing::new(),
            hist: LatencyHistogram::new(),
            batch_scratch: Vec::with_capacity(N),
            submitted: 0,
            dropped: 0,
        }
    }

    /// Đẩy chỉ số khe vào vòng thay vì sao chép cả OrderPacket 64 byte.
    pub fn submit_order(
        &mut self,
        order_id: u64,
        price: i64,
        quantity: i64,
        symbol_id: u32,
        side: u8,
    ) -> bool {
        let Some(idx) = self.pool.acquire() else {
            self.dropped += 1;
            return false;
        };
        *self.pool.get_mut(idx) = OrderPacket {
            order_id,
            price,
            quantity,
            symbol_id,
            side,
            _reserved: [0; 32],
        };
        if let Err(returned_idx) = self.ring.push(idx) {
            // Cực kỳ quan trọng: trả lại khe ngay nếu vòng đầy để không rò rỉ khe!
            self.pool.release(returned_idx);
            self.dropped += 1;
            return false;
        }
        self.submitted += 1;
        true
    }

    /// Xử lý theo lô, ghi độ trễ và trả khe về bể để tái sử dụng nóng trong L1.
    pub fn process_batch(&mut self, max: usize, simulated_ns: u64) -> Vec<u64> {
        self.batch_scratch.clear();
        let n = self.ring.take_batch(max, &mut self.batch_scratch);
        let mut processed_ids = Vec::with_capacity(n);
        for &idx in &self.batch_scratch {
            let order_id = self.pool.get(idx).order_id;
            processed_ids.push(order_id);
            self.hist.record(simulated_ns);
            self.pool.release(idx);
        }
        processed_ids
    }
}

#[test]
fn zero_alloc_pipeline_preserves_fifo_and_never_leaks_slots() {
    let mut pipe: ZeroAllocPipeline<4> = ZeroAllocPipeline::new(8);
    assert_eq!(pipe.pool.available(), 8);

    // Đẩy 4 lệnh lấp đầy vòng (pool còn 4 khe), lệnh thứ 5 phải bị rớt sạch không rò khe
    for id in 1..=4 {
        assert!(pipe.submit_order(id, 10_000 + id as i64, 10, 1, 0));
    }
    assert!(!pipe.submit_order(5, 10_005, 10, 1, 0));
    assert_eq!(pipe.submitted, 4);
    assert_eq!(pipe.dropped, 1);
    assert_eq!(pipe.pool.available(), 4, "không được rò rỉ khe khi ring đầy!");

    let done = pipe.process_batch(4, 240);
    assert_eq!(done, vec![1, 2, 3, 4]);
    assert_eq!(pipe.pool.available(), 8, "toàn bộ khe phải quay về bể");
    assert_eq!(pipe.hist.count, 4);

    // Kiểm thử trường hợp bể nhỏ hơn vòng (pool=2, ring=4): từ chối do cạn bể
    let mut small_pool_pipe: ZeroAllocPipeline<4> = ZeroAllocPipeline::new(2);
    assert!(small_pool_pipe.submit_order(101, 500, 1, 2, 1));
    assert!(small_pool_pipe.submit_order(102, 501, 1, 2, 1));
    assert!(!small_pool_pipe.submit_order(103, 502, 1, 2, 1));
    assert_eq!(small_pool_pipe.pool.exhausted_count, 1);
}

fn main() {
    let mut pipe: ZeroAllocPipeline<8> = ZeroAllocPipeline::new(8);
    for id in 10..15 {
        pipe.submit_order(id, 10_050, 25, 7, 1);
    }
    let processed = pipe.process_batch(8, 220);
    println!(
        "Bài tập 3 OK: xử lý {:?}, pool còn rảnh {}/8, {}",
        processed,
        pipe.pool.available(),
        pipe.hist.summary()
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Martin Thompson et al. — *LMAX Disruptor: High Performance Alternative to Bounded Queues* (2011) & Gil Tene — *HdrHistogram / How NOT to Measure Latency*.
2. Nasdaq / CME Group — *ITCH 5.0 / OUCH / SBE Binary Market Data Protocol Specifications*.
3. Haydn Adams et al. — *Uniswap v2/v3 Core Whitepaper* (`x * y = k` AMM) & Philip Daian et al. — *Flash Boys 2.0: MEV and Consensus Instability* (IEEE S&P, 2020).
