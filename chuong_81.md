# Chương 81: Mô hình lập trình GPU — SIMT, Gộp truy cập & Bờ ngân hàng (LeetGPU)

> **Phạm vi thực thi (Clean-Room vs Hardware):** Crate `code/ch81` mô hình hóa toán học SIMT (warp divergence, memory coalescing 128 byte, xung đột shared-memory `gcd(stride, 32)` và đường mái Roofline) trên CPU **thuần `std`** không phụ thuộc driver GPU; biên dịch kernel chạy trên GPU thật đòi hỏi CUDA (`cudarc`/`nvcc`) hoặc `wgpu` Compute Shader (WGSL).

## Giới thiệu & Mục tiêu học tập

Trong kiến trúc máy tính hiện đại, cú nhảy từ lập trình CPU sang lập trình GPU là nơi nhiều kỹ sư phần mềm giàu kinh nghiệm vấp ngã nặng nề nhất. Sai lầm gốc rễ nằm ở một giả định nghe có vẻ hợp lý nhưng hoàn toàn sai lầm: tưởng rằng GPU chỉ là "một CPU có vài nghìn lõi chạy song song độc lập". Thực tế, một bộ xử lý đồ họa trung tâm dữ liệu như NVIDIA H100 SXM đạt thông lượng tính toán lý thuyết khoảng `67 TFLOPS` ở độ chính xác đơn (`FP32`) và tới `989 TFLOPS` trên nhân Tensor `FP16`, trong khi băng thông bộ nhớ toàn cục (*High Bandwidth Memory — HBM3*) dừng quanh mức `3,35 TB/s`. Khi đặt hai con số này cạnh nhau trên mô hình đường mái (*Roofline model*), tỷ lệ cân bằng giữa tính toán và băng thông (*ridge point*) vọt lên hàng chục phép tính dấu phẩy động trên mỗi byte dữ liệu đọc từ VRAM — thậm chí gần `300 FLOP/byte` cho nhân Tensor!

Hệ quả thực tế vô cùng tàn khốc: nếu bạn port một nhân xử lý dữ liệu từ CPU sang GPU theo tư duy tuần tự — chẳng hạn nhân ma trận ngây thơ chỉ đạt khoảng `0,125` phép nhân/byte (`0,25 FLOP/byte` tính cả phép cộng nhân FMA), hoặc duyệt mảng cấu trúc (*Array of Structures — AoS*) với bước nhảy `stride = 32` khiến băng thông hiệu dụng rớt xuống còn `1/32` (`3,1%`) — chiếc GPU trị giá hơn **\$30.000 USD** của bạn sẽ dành phần lớn thời gian ngồi chờ dữ liệu từ bộ nhớ toàn cục và chạy chậm hơn cả một bộ xử lý máy tính xách tay đã tối ưu tốt ở [Chương 80](./chuong_80.md). Ngược lại, trong các nhân học sâu sản xuất như **FlashAttention** ([Chương 94](./chuong_94.md)), động cơ suy luận LLM (vLLM, TensorRT-LLM), mô phỏng tài chính Monte Carlo hay bộ tổng hợp hình ảnh `wgpu` ([Chương 63](./chuong_63.md)), việc làm chủ mô hình thực thi của GPU giúp cắt giảm `10–32×` lưu lượng đọc VRAM, biến bài toán bị trói bởi băng thông (*memory-bound*) thành bài toán tận dụng tối đa sức mạnh tính toán (*compute-bound*).

Chương này lấy cảm hứng trực tiếp từ [leetgpu.com](https://leetgpu.com/) — nền tảng rèn luyện kỹ năng viết nhân GPU với `99` thử thách (`19` Dễ / `65` Vừa / `15` Khó, tham chiếu theo bộ bài công khai của `AlphaGPU/leetgpu-challenges`) trải dài từ cộng vector, rút gọn song song, nhân ma trận tổng quát (*GEMM*), tích chập, chuẩn hóa, cơ chế chú ý (*Attention*), lượng tử hóa INT8/INT4 cho tới trọn vẹn một khối Transformer của GPT-2 và Llama. Thay vì cài bộ công cụ CUDA nặng hàng gigabyte và phụ thuộc vào đồng hồ treo tường dao động theo phần cứng, chúng ta xây dựng một bộ mô phỏng phân tích vi kiến trúc GPU hoàn toàn bằng **Rust 2024 thuần `std`** trong [code/ch81/src/main.rs](./code/ch81/src/main.rs): chương trình trực tiếp **đếm** số lượt thực thi phân kỳ warp, số giao dịch bộ nhớ `128` byte, bậc xung đột ngân hàng bộ nhớ chia sẻ, số tầng cây rút gọn, cường độ số học GEMM và nút cổ chai chiếm dụng SM một cách tất định 100%.

Kiến thức của chương nối liền trực tiếp mạch tối ưu phần cứng từ biểu diễn bit và số học ([Chương 03](./chuong_03.md)), căn chỉnh bộ nhớ ([Chương 09](./chuong_09.md)), đại số Vị nhóm cho phép gộp song song ([Chương 18](./chuong_18.md)), kiểm thử tính chất tất định ([Chương 55](./chuong_55.md)), đồ họa `wgpu` ([Chương 63](./chuong_63.md)), bố cục dữ liệu cột *SoA* ([Chương 74](./chuong_74.md)), tư duy không gian FPGA ([Chương 79](./chuong_79.md)) và phân cấp cache CPU ở [Chương 80](./chuong_80.md), đồng thời mở đường sang phân tích định lượng và tính toán hiệu năng cao ở [Chương 82](./chuong_82.md), [Chương 85](./chuong_85.md) và động cơ suy luận LLM ở [Chương 94](./chuong_94.md) (tra cứu quy ước Việt–Anh tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập:
- Phân biệt mô hình thực thi SIMT của GPU với kiến trúc đa lõi và SIMD trên CPU.
- Tính toán cấu hình phát khối luồng và nhận diện tác động phá hiệu năng của phân kỳ warp.
- Thiết kế bố cục dữ liệu thân thiện gộp truy cập 128 byte trên bộ nhớ toàn cục.
- Loại bỏ xung đột ngân hàng bộ nhớ chia sẻ bằng kỹ thuật đệm cột và đồng dư 32.
- Xây dựng cây rút gọn song song, chia lát nhân ma trận và ước lượng mức chiếm dụng SM.
- Áp dụng Rust 2024 thuần std để kiểm chứng bất biến song song GPU không cần phần cứng.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm trọn toàn bộ năm cơ chế phần cứng cốt lõi của GPU mà không bị lạc giữa rừng thuật ngữ CUDA hay WGSL, hãy hình dung một **Xưởng sản xuất công nghiệp gồm nhiều Tiểu đội 32 công nhân (Warp) làm việc trong cùng một phân xưởng (Streaming Multiprocessor — SM)**:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────────┐
│   HÌNH TƯỢNG ĐỜI SỐNG: TIỂU ĐỘI 32 NGƯỜI (WARP) · KỆ 128B · QUẦY THU NGÂN · BÀN BẾP CHIA LÁT  │
├───────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                               │
│  [1] WARP = TIỂU ĐỘI 32 NGƯỜI DIỄU HÀNH ĐỒNG BỘ (SIMT LOCKSTEP & PHÂN KỲ WARP)                │
│      • Cả 32 người BẮT BUỘC bước theo CÙNG MỘT NHỊP CÒI chỉ huy ở cùng một thời điểm.         │
│      • Nếu gặp ngã rẽ: 16 người số chẵn rẽ trái, 16 người số lẻ rẽ phải:                      │
│        → Lượt 1: 16 người rẽ trái đi, 16 người rẽ phải ĐỨNG CHỜ (đeo mặt nạ tắt hoạt động).   │
│        → Lượt 2: 16 người rẽ phải đi, 16 người rẽ trái ĐỨNG CHỜ.                              │
│        → Tốn GẤP ĐÔI thời gian (`slowdown = 2.0x`), hiệu suất toàn tiểu đội tụt còn 50%!      │
│      • Cách sửa: Xếp cả Tiểu đội 0 (32 người đầu) rẽ trái, cả Tiểu đội 1 rẽ phải!             │
│        → Tỉ lệ hai nhánh vẫn 50/50, NHƯNG KHÔNG AI ĐỨNG CHỜ (`slowdown = 1.0x`)!              │
│                                                                                               │
│  [2] GỘP TRUY CẬP = 32 NGƯỜI CÙNG NHẶT HÀNG TRÊN MỘT THÙNG HÀNG 128 BYTE (COALESCING)         │
│      • Xe nâng kho (Global VRAM) mỗi chuyến chỉ chở đúng từng thùng 128 byte (= 32 số f32).   │
│      • GỘP ĐƯỢC (SoA, stride = 1): người i lấy đúng ngăn thứ i → [0][1][2]...[31]             │
│        → Xe nâng chỉ chạy ĐÚNG 1 CHUYẾN chở trọn 128 byte có ích (hiệu suất 100%).            │
│      • KHÔNG GỘP (AoS, stride = 32): người i lấy ngăn i×32 → [0].....[32].....[64]...         │
│        → 32 ngăn nằm ở 32 thùng khác nhau → Xe nâng phải chạy 32 CHUYẾN cho cùng 128 byte!    │
│                                                                                               │
│  [3] BỜ NGÂN HÀNG = 32 QUẦY THANH TOÁN TÁCH BIỆT TRONG BỘ NHỚ CHIA SẺ (BANK CONFLICTS)        │
│      • Trong xưởng có 32 quầy thu ngân song song (`Bank 0` .. `Bank 31`).                     │
│      • Lát `tile[32][32]` đọc theo cột (`i * 32`): cả 32 người cùng ùa vào QUẦY SỐ 0!         │
│        → Xếp hàng 32 lượt nối đuôi nhau (`conflict_degree = 32`) — chậm gấp 32 lần!           │
│      • MẸO ĐỆM `+1` (`tile[32][33]`): thêm 1 ô trống vô hình ở cuối mỗi hàng.                 │
│        → Người 0 → ô 0 (Quầy 0), Người 1 → ô 33 (Quầy 1), ..., Người 31 → ô 1023 (Quầy 31)!   │
│        → Cả 32 người thanh toán CÙNG MỘT LÚC. Tốn thêm 1/32 diện tích để nhanh gấp 32 lần!    │
│                                                                                               │
│  [4] RÚT GỌN CÂY & CHIA LÁT & CHIẾM DỤNG = LOẠI TRỰC TIẾP · BÀN BẾP · LUÂN PHIÊN TỔ ĐỘI       │
│      • Cộng 1 triệu số: CPU làm từng bước mất 1.000.000 nhịp; GPU tổ chức giải đấu loại trực  │
│        tiếp theo cây nhị phân hoàn tất trong đúng log2(1.048.576) = 20 vòng!                  │
│      • Chia lát GEMM: Thay vì chạy ra kho tổng (VRAM) lấy từng hạt gạo cho mỗi phép nhân, cả  │
│        khối nạp sẵn một khay `32×32` lên bàn bếp (Shared Memory) rồi dùng lại 32 lần liền.    │
│      • Mức chiếm dụng (Occupancy): Khi Tiểu đội A đang chờ xe nâng từ kho mang hàng về (tốn   │
│        hàng trăm chu kỳ), điều phối viên tráo ngay Tiểu đội B vào máy để không phí nhịp nào!  │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
```

Sợi chỉ đỏ nối liền năm bức tranh trên là một triết lý phần cứng nhất quán: **GPU không chạy từng lệnh đơn lẻ nhanh hơn CPU — thực tế xung nhịp GPU thường thấp hơn CPU để tiết kiệm điện năng. Sức mạnh hủy diệt của GPU đến từ bề rộng song song và khả năng che giấu độ trễ bộ nhớ bằng hàng chục tiểu đội warp luân phiên thực thi**. Mọi tối ưu trong giáo trình từ LeetGPU cho tới nhân Transformer đều quy về việc giữ cho toàn bộ `32` làn trong warp đi cùng một hướng, kéo gọn dữ liệu theo từng khối `128` byte, chia đều lên `32` ngân hàng SRAM, tái sử dụng dữ liệu trên bộ nhớ chia sẻ, và chừa đủ chỗ thanh ghi/SRAM cho các warp khác thay phiên chạy.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc SIMT, Phân cấp Grid–Block–Warp & Cấu hình Phát (`LaunchConfig`)

Để hiểu vì sao những kỹ thuật tưởng chừng nhỏ nhặt như chọn `threads_per_block = 100` lại làm sụt hiệu năng phần cứng, ta cần nhìn thẳng vào **cách GPU đánh đổi diện tích silicon** so với CPU ở [Chương 80](./chuong_80.md):

- **Triết lý CPU (Tối ưu độ trễ đơn luồng)**: CPU dành phần lớn transistor trên khuôn chip cho bộ đệm L1/L2/L3 khổng lồ, bộ thực thi ngoài thứ tự (*Out-of-Order Execution*), bảng đổi tên thanh ghi và bộ dự đoán rẽ nhánh tinh vi. Mục tiêu của CPU là khiến **một** luồng chạy nhanh nhất có thể và giảm thiểu chi phí chuyển ngữ cảnh hệ điều hành.
- **Triết lý GPU (Tối ưu thông lượng tổng hợp)**: GPU cắt giảm tối đa bộ máy dự đoán rẽ nhánh phức tạp và bộ đệm ẩn tự động lớn cho từng luồng, nhường diện tích cho hàng chục bộ xử lý đa luồng dòng (**Streaming Multiprocessor — SM**), hàng nghìn đơn vị số học ALU và **tệp thanh ghi khổng lồ** (`65.536` thanh ghi `32` bit trên mỗi SM). Mỗi khi một nhóm luồng phải chờ dữ liệu từ VRAM (mất `400–800` chu kỳ xung nhịp), bộ lập lịch phần cứng trên SM lập tức chuyển sang thực thi nhóm luồng khác trong **đúng 0 chu kỳ phụ trội** vì toàn bộ trạng thái thanh ghi của mọi nhóm luồng thường trú đã nằm sẵn trên chip!

Trong mô hình lập trình GPU (CUDA, HIP hay Compute Shader của `wgpu`/WGSL), công việc được tổ chức thành hệ thống phân cấp bốn tầng từ logic tới vật lý:

1. **Grid (Lưới)**: Toàn bộ không gian công việc cho một lần phóng nhân (*kernel launch*), chứa `num_blocks` khối luồng.
2. **Thread Block / Workgroup (Khối luồng)**: Một tập hợp `threads_per_block` luồng chạy chung trên **cùng một SM**, có thể chia sẻ dữ liệu qua **bộ nhớ chia sẻ (Shared Memory)** tốc độ cao trên chip và đồng bộ hóa qua rào chắn (`__syncthreads()` trong CUDA / `workgroupBarrier()` trong WGSL).
3. **Warp / Subgroup (Nhóm đồng bộ phần cứng)**: Đơn vị lập lịch và phát lệnh **thực sự** của GPU. Trên kiến trúc NVIDIA (và phần lớn mô hình chuẩn SIMT), một warp luôn cố định gồm **`THREADS_PER_WARP = 32` luồng liên tiếp**.
4. **Thread / Lane (Luồng / Làn)**: Mỗi đơn vị thực thi mang chỉ số riêng (`threadIdx.x`, `blockIdx.x`), sở hữu thanh ghi cục bộ riêng nhưng phải chấp hành lệnh chung do bộ phát lệnh warp bắn ra.

Hãy phân biệt rạch ròi **SIMT (*Single Instruction, Multiple Threads*)** của GPU với **SIMD (*Single Instruction, Multiple Data*)** của CPU ở [Chương 80](./chuong_80.md):
- Với SIMD (AVX2 / AVX-512), trình biên dịch hoặc lập trình viên đóng gói tường minh `4` hoặc `8` phần tử vào một thanh ghi vector duy nhất; toàn bộ vector chạy trên cùng một luồng điều khiển và bạn tự viết mã xử lý phần dư (*remainder*).
- Với SIMT, bạn viết mã theo góc nhìn của **từng luồng riêng lẻ** — mỗi luồng có thanh ghi riêng, chỉ số riêng và quyền nhảy điều kiện `if/else` riêng — nhưng ở tầng vi kiến trúc, phần cứng gom từng nhóm `32` luồng thành một warp cùng đọc một lệnh tại một thời điểm.

Khi phát nhân cho `n` phần tử dữ liệu qua `LaunchConfig::for_n_items(n, threads_per_block)`, số khối cần phóng được làm tròn lên bằng `n.div_ceil(l)` (với `l = threads_per_block.max(1)` để loại trừ lỗi chia cho `0`). Từ cấu hình này phát sinh **hai dạng lãng phí hoàn toàn khác nhau**:

- **`idle_threads(n) = total_threads - n`**: Khi `n = 1.000` và bạn phóng khối `256` luồng, GPU phải tạo `4` khối = `1.024` luồng. Có `24` luồng cuối khối `3` vượt biên mảng và phải bị chặn bằng điều kiện bảo vệ biên `if tid < n`. Đây là cái giá bình thường không thể tránh nếu `n` không chia hết cho kích thước khối.
- **`wasted_per_block() = warps_per_block * 32 - threads_per_block`**: Nếu bạn chọn `threads_per_block = 100` (không chia hết cho `32`), mỗi khối tốn `100.div_ceil(32) = 4` warp (= `128` làn phần cứng), nghĩa là **28 làn trong warp cuối của MỌI khối mãi mãi không có luồng gán vào và ngồi chơi hoàn toàn (`21,9%` tài nguyên tính toán bốc hơi vô ích)**!

```text
AQUASCOPE / EXECUTION TRACE: PHÂN CẤP GRID → BLOCK → WARP & BẪY `threads_per_block = 100`
──────────────────────────────────────────────────────────────────────────────────────────────────

  [A] Cấu hình hợp lệ: `LaunchConfig::for_n_items(1000, 256)`
      • num_blocks = 1000.div_ceil(256) = 4 khối · warps_per_block = 256 / 32 = 8 warp/khối
      • wasted_per_block = 0 làn! (Mọi warp trong mọi khối đều đủ 32/32 làn hoạt động)
      • idle_threads(1000) = 1024 - 1000 = 24 luồng dư ở đuôi khối cuối cùng (bị chặn bởi `if tid < n`)

  [B] Cấu hình "rách" (ragged block): `LaunchConfig { num_blocks: 10, threads_per_block: 100 }`
      Khối 0..9 (mỗi khối tốn 4 warp phần cứng = 128 làn trên SM):
      ┌────────────────────────────────┬────────────────────────────────┬────────────────────────┐
      │ Warp 0: [Lane 00 .. Lane 31]   │ Warp 1: [Lane 32 .. Lane 63]   │ Warp 2: [64 .. 95]     │
      │ (32/32 luồng có việc)          │ (32/32 luồng có việc)          │ (32/32 luồng có việc)  │
      └────────────────────────────────┴────────────────────────────────┴────────────────────────┘
      ┌────────────────────┬──────────────────────────────────────────────────────────────────────┐
      │ Warp 3: [96 .. 99] │ [X X X X X X X X X X X X X X X X X X X X X X X X X X X X] (28 làn X) │
      │ (CHỈ 4 làn sống!)  │ ◄─ Tốn đủ 1 slot warp trên SM nhưng 28 làn chết vĩnh viễn!           │
      └────────────────────┴──────────────────────────────────────────────────────────────────────┘
  ► Quy tắc sắt: `threads_per_block` LUÔN phải là bội số của `32` (thường dùng `128`, `256` hoặc `512`).
```

---

### 2. Phân kỳ Warp (*Warp Divergence*), Mặt nạ Hoạt động & Sắp xếp Dữ liệu

Vì bộ phát lệnh warp chỉ phát ra **một** lệnh tại một chu kỳ cho cả `32` làn, câu hỏi sống còn nảy sinh: điều gì xảy ra khi gặp câu lệnh điều kiện `if` mà một số luồng trong warp đánh giá là `true` còn số khác đánh giá là `false`?

Khác với CPU có thể dự đoán một nhánh và chỉ thực thi nhánh đó (rồi trả giá `~15` chu kỳ xả đường ống nếu đoán sai như ở [Chương 80](./chuong_80.md)), **GPU không đoán nhánh cho một phần warp**. Thay vào đó, bộ điều khiển phần cứng dùng một **mặt nạ hoạt động (`active_mask`, thanh ghi 32 bit)** để **tuần tự hóa các nhánh khác nhau ngay bên trong cùng một warp**:

1. Ở lượt thực thi thứ nhất (`pass 1`), phần cứng chỉ bật bit mặt nạ cho các làn có điều kiện `true`, thực thi nhánh `then`, trong khi các làn `false` giữ nguyên trạng thái và không được ghi kết quả ra thanh ghi/bộ nhớ.
2. Ở lượt thực thi thứ hai (`pass 2`), phần cứng đảo mặt nạ cho các làn `false`, thực thi nhánh `else`, trong khi các làn `true` tạm ngủ chờ.
3. Sau khi hoàn tất hai nhánh, cả `32` làn hội tụ lại tại điểm hợp nhất (*reconvergence point*) để tiếp tục chạy chung.

> **Lưu ý kiến trúc hiện đại (Volta trở về sau)**: Kể từ kiến trúc NVIDIA Volta (2017), GPU trang bị cơ chế **Lập lịch Luồng Độc lập (*Independent Thread Scheduling*)**, cấp cho mỗi luồng một bộ đếm chương trình (*PC*) và ngăn xếp gọi hàm riêng thay vì dùng chung một PC cho cả warp như thời Kepler/Pascal. Điều này giúp tránh bế tắc khóa (*deadlock*) khi các luồng trong cùng warp đồng bộ mịn, **nhưng hoàn toàn KHÔNG xóa bỏ chi phí phân kỳ**: bộ lập lịch SM vẫn chỉ thực thi một tập làn cùng đường dẫn lệnh tại một nhịp xung, nên nếu một warp chia làm $k$ nhánh thực thi khác nhau, thông lượng hữu ích của warp vẫn bị chia $k$ lần (tệ nhất là `32×` chậm hơn nếu 32 luồng rẽ 32 đường khác nhau)!

Điểm mấu chốt quyết định sự khác biệt giữa kỹ sư GPU tập sự và chuyên gia nằm ở chân lý này: **Phân kỳ chỉ tồn tại BÊN TRONG ranh giới một warp `32` luồng, tuyệt đối không tồn tại GIỮA hai warp khác nhau**. Hãy đối chiếu trực tiếp hai hàm mô phỏng trong `ch81`:

- **`branch_on_parity(1024)`** (`tid % 2 == 0`): Trong tổng `1.024` luồng (`32` warp), đúng `50%` đi nhánh `true` và `50%` đi nhánh `false`. Nhưng vì luồng chẵn và luồng lẻ xen kẽ nhau bên trong **từng** warp, cả `32/32` warp đều có `any_true && any_false == true`, bắt buộc chạy `64` lượt thực thi (`slowdown = 2.0x`).
- **`branch_on_warp(1024)`** (`(tid / 32) % 2 == 0`): Tỷ lệ phân bố vẫn y nguyên **`50%` true / `50%` false** (`512` luồng mỗi nhánh)! Thế nhưng Warp `0, 2, 4, ...` có cả `32/32` luồng đi trọn nhánh `true`, còn Warp `1, 3, 5, ...` có cả `32/32` luồng đi trọn nhánh `false`. Kết quả: `divergent_warps = 0/32`, `execution_pass = 32`, **`slowdown = 1.0x` — nhanh gấp đôi mà không bớt đi dù chỉ một phép tính**!

Và hãy cảnh giác với tính "nhiễm độc toàn warp" được kiểm chứng trong bài test `one_odd_lane_diverges_the_whole_warp`: chỉ cần **đúng `1` luồng lạc điệu** trong `32` luồng (`conds[17] = false`, `31` luồng kia đều `true`), cả warp lập tức bị gán nhãn phân kỳ và phải trả giá gấp đôi thời gian (`slowdown = 2.0x`). Vì thế, trong các bài toán xử lý đồ thị, cây tìm kiếm hay nạp dữ liệu không đồng đều trên LeetGPU, kỹ thuật tối ưu kinh điển không phải là "cố bỏ hết `if`", mà là **phân nhóm và sắp xếp lại dữ liệu (*binning / compaction / sorting*) trước khi phóng nhân** để các phần tử cùng nhánh rơi gọn vào cùng một warp.

```text
AQUASCOPE / WARP EXECUTION TRACE: `branch_on_parity` VS `branch_on_warp` (32 LANES / WARP)
──────────────────────────────────────────────────────────────────────────────────────────────────

  [1] `branch_on_parity` — điều kiện `tid % 2 == 0` (Phân kỳ 100% các warp → 2 lượt/warp):
      Warp 0 (tid 0..31): [T F T F T F T F T F T F T F T F T F T F T F T F T F T F T F T F]
      ├── Pass 1 (Mask = 0x5555_5555): [T . T . T . T . ... T .]  ← 16 làn chẵn chạy nhánh `then`
      └── Pass 2 (Mask = 0xAAAA_AAAA): [. F . F . F . F ... . F]  ← 16 làn lẻ chạy nhánh `else`
      ► 32 warp × 2 lượt = 64 lượt thực thi → `slowdown = 2.0x`!

  [2] `branch_on_warp` — điều kiện `(tid / 32) % 2 == 0` (0% phân kỳ → 1 lượt/warp):
      Warp 0 (tid 0..31): [T T T T T T T T T T T T T T T T T T T T T T T T T T T T T T T T]
      └── Pass 1 (Mask = 0xFFFF_FFFF): [T T T T ... T T]          ← Cả 32 làn chạy `then`, BỎ QUA `else`!
      Warp 1 (tid 32..63): [F F F F F F F F F F F F F F F F F F F F F F F F F F F F F F F F]
      └── Pass 1 (Mask = 0xFFFF_FFFF): [F F F F ... F F]          ← Cả 32 làn chạy `else`, BỎ QUA `then`!
      ► 32 warp × 1 lượt = 32 lượt thực thi → `slowdown = 1.0x` (tổng số nhánh đi vẫn đúng 50/50!).
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng tư duy về `LaunchConfig` và phân kỳ warp qua ba tình huống thiết kế thực tế:

1. Một nhân xử lý `n = 1.000` phần tử được cấu hình bằng `LaunchConfig::for_n_items(1000, 96)`. Tính `num_blocks`, `total_threads`, `idle_threads(1000)`, `warps_per_block`, và `wasted_per_block`. Tại sao đổi sang `threads_per_block = 128` lại tận dụng phần cứng tốt hơn dù `idle_threads` tăng lên?
2. Trong một nhân lọc dữ liệu ảnh, Warp 0 có 32 luồng đều thỏa điều kiện `pixel > 128` (100% true), Warp 1 có 32 luồng đều có `pixel <= 128` (100% false), còn Warp 2 có đúng 1 luồng (làn 31) có `pixel > 128` và 31 luồng còn lại đều `<= 128`. Tổng số lượt thực thi `execution_pass` và hệ số `slowdown` của 3 warp này theo `divergence_analysis` là bao nhiêu?
3. Với bài toán rút gọn song song `1.024` phần tử trong một khối, vì sao vòng lặp `for (s = 1; s < n; s *= 2) if (tid % (2*s) == 0)` lại chậm hơn hẳn vòng lặp `for (s = n/2; s > 0; s /= 2) if (tid < s)` dù tổng số phép cộng và số bước $\log_2(1024) = 10$ là y hệt nhau?

- **Phân tích**:
  1. Với `LaunchConfig::for_n_items(1000, 96)`: `num_blocks = 1000.div_ceil(96) = 11` khối, `total_threads = 11 × 96 = 1.056` luồng, `idle_threads = 56` luồng. Tuy nhiên, mỗi khối `96` luồng vừa khít `96 / 32 = 3` warp (`wasted_per_block = 0`)! Điểm bẫy thật sự nằm ở con số không chia hết cho 32 (như `100` luồng → `4` warp với `28` làn chết), hoặc nếu SM chỉ cho phép tối đa `16–32` khối thì dùng khối quá nhỏ (`32` hoặc `64`) sẽ làm cạn giới hạn số khối trước khi đạt đủ `64` warp; `128` hoặc `256` luồng/khối thường là điểm ngọt cân bằng giữa `0` làn lãng phí và khả năng chứa đủ warp trên SM.
  2. Warp 0 (toàn `true`) tốn `1` lượt; Warp 1 (toàn `false`) tốn `1` lượt; Warp 2 (có 31 `false` và 1 `true`) rơi vào phân kỳ nên tốn `2` lượt! Tổng `execution_pass = 1 + 1 + 2 = 4` lượt trên `num_warps = 3`, suy ra `divergent_warps = 1` và `slowdown = 4.0 / 3.0 ≈ 1,333x`. Chỉ một điểm ảnh nhiễu ở làn 31 đã buộc Warp 2 phải chạy cả hai nhánh tuần tự!
  3. Trong cách viết thứ nhất (`tid % (2*s) == 0`), ngay ở bước `s = 1` mọi luồng chẵn làm việc và mọi luồng lẻ nghỉ trong **cùng một warp** (`divergent_warps = 100%`), và tình trạng phân kỳ vẫn tiếp diễn ở bước `s = 2, 4, 8, 16`! Ngược lại, trong cách viết `tid < s`, ở các bước đầu (`s = 512, 256, 128, 64, 32`) các luồng hoạt động gom liên tiếp vào những warp đầu tiên (chạy `100%` không phân kỳ), còn các warp phía sau nghỉ hoàn toàn (`0` lượt thực thi!). Chỉ khi `s < 32` (`5` bước cuối cùng) mới nằm trọn trong **1 warp duy nhất** (và đó cũng chính là lý do dùng `__shfl_down_sync` xóa bỏ bộ nhớ chia sẻ ở `5` bước cuối).

</details>

---

### 3. Gộp Truy cập Bộ nhớ Toàn cục (*Memory Coalescing*), Quy tắc `128` Byte & AoS vs SoA

Nếu phân kỳ warp có thể làm giảm tốc độ `2×`, thì việc bỏ lỡ **gộp truy cập bộ nhớ (*Memory Coalescing*)** có thể làm băng thông bộ nhớ sụp đổ tới **`32×`**! Trên phần lớn nhân tính toán GPU (cộng vector, kích hoạt ReLU/GELU, chuẩn hóa LayerNorm, sao chép tensor), tính toán số học chỉ tốn một vài chu kỳ, còn điểm nghẽn duy nhất nằm ở tốc độ chuyển dữ liệu từ bộ nhớ toàn cục (Global Memory / VRAM) vào thanh ghi.

Khi cả `32` luồng trong một warp cùng thực hiện một lệnh đọc bộ nhớ toàn cục (chẳng hạn đọc một phần tử `f32` `4` byte mỗi luồng, tổng lượng dữ liệu thực sự có ích cần cho cả warp là `32 × 4 = 128` byte), bộ điều khiển bộ nhớ **không** phục vụ từng gói `4` byte lẻ tẻ. Thay vào đó, trong mô hình chuẩn của chương này, bộ nhớ toàn cục phục vụ theo **các phân đoạn căn chỉnh `TRANSACTION_BYTES = 128` byte** (`[0..128)`, `[128..256)`, `[256..384)`, ...):

- **Trường hợp lý tưởng (`stride = 1`, căn chỉnh `128` byte)**: Luồng `i` đọc tại địa chỉ `4 * i` (`0, 4, 8, ..., 124`). Toàn bộ `32` địa chỉ đều rơi vào **cùng một phân đoạn `address / 128 == 0`**. Phần cứng gộp cả `32` yêu cầu thành **đúng `1` giao dịch `128` byte** → `useful_bytes = 128`, `bytes_transferred = 128`, **`efficiency = 100,0%`**.
- **Trường hợp bước nhảy lớn (`stride = 32`, ví dụ đọc một cột ma trận hoặc một trường trong `struct` lớn)**: Luồng `i` đọc tại địa chỉ `i * 32 * 4 = 128 * i` (`0, 128, 256, ..., 3968`). Lúc này `address / 128` trải đều từ `0` đến `31`! Phần cứng buộc phải phát ra **`32` giao dịch `128` byte riêng biệt** (`4.096` byte di chuyển qua bus bộ nhớ) chỉ để lấy ra **`128` byte có ích**, khiến **`efficiency` tụt thảm hại xuống còn `128 / 4096 = 3,125%` (`32×` chậm hơn)**!
- **Trường hợp lệch căn chỉnh (*misaligned offset*)**: Ngay cả khi `stride = 1`, nếu mảng bắt đầu lệch khỏi ranh giới `128` byte (ví dụ luồng `i` đọc `4 * (i + 1)` từ địa chỉ `4` đến `128`), `31` luồng đầu nằm trong phân đoạn `0` (`[0..128)`) nhưng luồng `31` rơi sang phân đoạn `1` (`128..132`), khiến số giao dịch nhảy từ `1` lên `2` (`efficiency` rớt từ `100%` xuống `50%`).

> **Ghi chú kiến trúc phần cứng thực tế (L1 `128B` vs L2 Sector `32B`)**: Trên các GPU NVIDIA từ Pascal/Volta trở đi, một dòng cache L1 vẫn rộng `128` byte nhưng bộ điều khiển bộ nhớ L2/VRAM giao tiếp theo bốn **sector `32` byte** nằm trong dòng đó. Nhờ cơ chế sector `32` byte, một truy cập `stride = 1` chỉ bị lệch biên `4` byte trên GPU đời mới chỉ nạp `5` sector (`160` byte thay vì `256` byte); tuy nhiên với truy cập `stride = 32` (`128` byte cách quãng), mỗi luồng vẫn chạm một dòng L2/sector riêng biệt và vẫn đánh mất phần lớn băng thông hiệu dụng. Do đó mô hình phân đoạn `128` byte trong `coalescing_analysis` nắm bắt chính xác bản chất thiết kế bố cục bộ nhớ trên GPU.

Từ quy tắc `128` byte này xuất hiện một **đảo ngược kiến trúc hoàn toàn so với lập trình CPU truyền thống**:
- Trên CPU, nếu một vòng lặp xử lý hạt vật lý thường xuyên đọc cả `(x, y, z)` của từng hạt cùng lúc, bố cục **AoS (`Vec<Particle>`)** đặt `x, y, z` nằm sát nhau trong cùng một dòng cache `64` byte thường rất tự nhiên.
- Trên **GPU**, khi `32` luồng cùng thực thi lệnh đầu tiên `let px = particles[tid].x;`, luồng `0` đọc byte `0`, luồng `1` đọc byte `sizeof(Particle)`, luồng `2` đọc byte `2 * sizeof(Particle)`... Nếu `Particle` có `8` trường `f32` (`32` byte/hạt, tương ứng `stride = 8`), cả warp chạm vào `8` phân đoạn `128` byte khác nhau (`1.024` byte truyền tải thay vì `128` byte, **`efficiency = 12,5%`**)! Chuyển sang **SoA (`struct Particles { x: Vec<f32>, y: Vec<f32>, ... }`)**, luồng `tid` đọc `particles.x[tid]` nằm liền kề tuyệt đối (`stride = 1`), khôi phục tức thì **`100%` hiệu suất gộp truy cập**.

```text
BROWN / AQUASCOPE MEMORY TRACE: GỘP TRUY CẬP 128 BYTE — SOA (`stride = 1`) VS AOS (`stride = 8 / 32`)
──────────────────────────────────────────────────────────────────────────────────────────────────

  [1] SoA — `x[tid]` với `stride = 1` (`4B / f32`, 32 luồng đọc địa chỉ `0, 4, 8, ..., 124`):
      Phân đoạn 0 [0 ............ 127]: [L0][L1][L2][L3] ... [L30][L31]  (khít 128 byte!)
      ► `num_transactions = 1` · `bytes_transferred = 128 B` · `efficiency = 100.0%` ✅

  [2] AoS (Particle 32B) — `p[tid].x` với `stride = 8` (`4B` đọc cách `32B`):
      Phân đoạn 0 [0..127]  : [L0][.... 28B rác ....][L1][....][L2][....][L3][....]
      Phân đoạn 1 [128..255]: [L4][.... 28B rác ....][L5][....][L6][....][L7][....]
      ... (kéo dài tới Phân đoạn 7 [896..1023])
      ► `num_transactions = 8` · `bytes_transferred = 1.024 B` · `efficiency = 12.5%` ❌

  [3] Truy cập cột ma trận `stride = 32` (`4B` đọc cách `128B`):
      Phân đoạn 0 [0..127]    : [L0][......... 124 byte bị bỏ phí hoàn toàn .........]
      Phân đoạn 1 [128..255]  : [L1][......... 124 byte bị bỏ phí hoàn toàn .........]
      ...
      Phân đoạn 31 [3968..4095]: [L31][........ 124 byte bị bỏ phí hoàn toàn .........]
      ► `num_transactions = 32` · `bytes_transferred = 4.096 B` · `efficiency = 3.1%` ❌
```

---

### 4. Bộ nhớ Chia sẻ (*Shared Memory*), Xung đột Ngân hàng (*Bank Conflicts*) & Định lý `gcd(stride, 32)`

Sau khi đã kéo được dữ liệu từ VRAM vào chip bằng `1` giao dịch gộp `128` byte, ta cần một vùng nhớ cực nhanh ngay trên SM để các luồng trong cùng khối chia sẻ dữ liệu cho nhau (như chuyển vị ma trận, lưu lát GEMM, bộ lọc stencil, hay gom histogram). Vùng nhớ đó là **Bộ nhớ Chia sẻ (*Shared Memory*)** — một mảng SRAM tốc độ cao có độ trễ thấp hơn bộ nhớ toàn cục hàng chục lần.

Để phục vụ cả `32` luồng trong một warp đọc/ghi **đồng thời trong 1 chu kỳ**, phần cứng chia bộ nhớ chia sẻ thành **`NUM_BANKS = 32` mô-đun nhớ độc lập gọi là Ngân hàng (*Memory Banks*)**, đánh số từ `Bank 0` đến `Bank 31`. Các từ nhớ `32` bit (`4` byte, kích thước một `f32` hoặc `u32`) liên tiếp được rải vòng tròn (*interleaved*) qua các ngân hàng:

$$\text{bank}(\text{word\_index}) = \text{word\_index} \bmod 32 = \left\lfloor \frac{\text{byte\_address}}{4} \right\rfloor \bmod 32$$

Mỗi ngân hàng chỉ có thể phục vụ **tối đa một địa chỉ trên mỗi chu kỳ xung nhịp**:
- Nếu `32` luồng cùng warp truy cập `32` từ nằm ở **`32` ngân hàng khác nhau**, cả `32` phép đọc/ghi hoàn tất song song trong **1 chu kỳ duy nhất** (`conflict_degree = 1`, không xung đột).
- **Trường hợp ngoại lệ (*Broadcast*)**: Nếu nhiều luồng đọc **chính xác cùng một từ `32` bit** (cùng địa chỉ), phần cứng phát sóng (*broadcast*) giá trị đó cho tất cả luồng trong `1` chu kỳ mà không tính là xung đột.
- **Xung đột Ngân hàng (*Bank Conflict*)**: Nếu $k$ luồng trong cùng warp truy cập **$k$ địa chỉ khác nhau nhưng rơi vào CÙNG một ngân hàng**, bộ nhớ chia sẻ buộc phải **tuần tự hóa thành $k$ giao dịch nối tiếp** (`conflict_degree = k`).

Cạm bẫy kinh điển xuất hiện ngay khi chúng ta khai báo một lát ma trận `32 × 32` trong bộ nhớ chia sẻ (`__shared__ float tile[32][32];`):
- Khi đọc **theo hàng** (`tile[row][threadIdx.x]`): `word_index = row * 32 + tid`. Vì `row * 32` chia hết cho `32`, ngân hàng là `(0 + tid) % 32 = tid` → `32` luồng vào `32` ngân hàng khác nhau → **`0` xung đột (`1` chu kỳ)**.
- Khi đọc **theo cột** (`tile[threadIdx.x][col]`, cực kỳ phổ biến trong chuyển vị ma trận hoặc nhân ma trận `A × B`!): `word_index = tid * 32 + col`. Với `col = 0` (`tile_column_access(32)`), các chỉ số từ là `0, 32, 64, ..., 992`. Mọi chỉ số này khi chia lấy dư cho `32` đều bằng **`0`**! Cả `32` luồng ùa vào duy nhất `Bank 0` → **xung đột `32` lối (`conflict_degree = 32`, chậm gấp `32` lần)**!

Tổng quát hóa toán học: khi `32` luồng đọc theo bước nhảy từ `width` (`i * width`), ánh xạ tuyến tính $i \mapsto (i \cdot w) \bmod 32$ quét qua đúng $32 / \gcd(w, 32)$ ngân hàng phân biệt, mỗi ngân hàng gánh đúng:

$$\text{conflict\_degree}(w) = \gcd(w, 32)$$

Từ định lý đồng dư này nảy ra **thủ thuật kinh điển nổi tiếng nhất trong lập trình GPU: Đệm thêm `1` cột (`+1` Padding)** — đổi khai báo từ `float tile[32][32]` sang **`float tile[32][33]`** (`padded_tile_column_access(32)`):
- Khi đọc theo cột với `width = 33`, vì $\gcd(33, 32) = 1$ (hai số nguyên tố cùng nhau), chỉ số ngân hàng của luồng `i` là `(i * 33) % 32 = (i * (32 + 1)) % 32 = i % 32 = i`!
- Luồng `0` vào `Bank 0`, luồng `1` vào `Bank 1`, ..., luồng `31` vào `Bank 31` — **toàn bộ `32` luồng phân bổ hoàn hảo vào `32` ngân hàng khác nhau (`conflict_degree = 1`)**!
- Chi phí trả thêm chỉ là `1` phần tử mỗi hàng (`1/32 ≈ 3,125%` bộ nhớ chia sẻ), đổi lấy **tốc độ đọc theo cột nhanh gấp `32` lần**! Lưu ý thêm: bất kỳ bề rộng lẻ nào (`1, 3, 33, 65`) đều nguyên tố cùng nhau với `32` nên đều sạch xung đột, còn mọi bề rộng chẵn (`2, 4, 8, 16, 32`) đều có $\gcd(w, 32) > 1$ và gây xung đột theo đúng bậc ước chung lớn nhất đó.

```text
AQUASCOPE BANK TRACE: LÁT `tile[32][32]` (XUNG ĐỘT 32 LỐI) VS ĐỆM `+1` `tile[32][33]` (0 XUNG ĐỘT)
──────────────────────────────────────────────────────────────────────────────────────────────────

  [1] `tile[32][32]` — Đọc cột 0 (`word = i * 32`):
      Bank:     [ B0 ] [ B1 ] [ B2 ] ... [B31]
      Hàng 0:   [ L0 ] [    ] [    ] ... [   ]   ← L0  @ word  0  → 0  % 32 = Bank 0
      Hàng 1:   [ L1 ] [    ] [    ] ... [   ]   ← L1  @ word 32  → 32 % 32 = Bank 0  (ĐỤNG!)
      Hàng 2:   [ L2 ] [    ] [    ] ... [   ]   ← L2  @ word 64  → 64 % 32 = Bank 0  (ĐỤNG!)
      ...
      Hàng 31:  [L31 ] [    ] [    ] ... [   ]   ← L31 @ word 992 → 992 % 32 = Bank 0 (ĐỤNG!)
      ► CẢ 32 LUỒNG DỒN VÀO BANK 0 → `conflict_degree = 32` (phục vụ TUẦN TỰ 32 chu kỳ)!

  [2] `tile[32][33]` — Đệm 1 cột (`word = i * 33`):
      Bank:     [ B0 ] [ B1 ] [ B2 ] ... [B31]  | Cột đệm [32] (chỉ tốn +3.125% SRAM)
      Hàng 0:   [ L0 ] [    ] [    ] ... [   ]  |   [pad]   ← L0  @ word 0   → Bank 0
      Hàng 1:   [    ] [ L1 ] [    ] ... [   ]  |   [pad]   ← L1  @ word 33  → Bank 1
      Hàng 2:   [    ] [    ] [ L2 ] ... [   ]  |   [pad]   ← L2  @ word 66  → Bank 2
      ...
      Hàng 31:  [    ] [    ] [    ] ... [L31]  |   [pad]   ← L31 @ word 1023 → Bank 31
      ► MỖI LUỒNG MỘT NGÂN HÀNG → `conflict_degree = 1` (SONG SONG 1 chu kỳ — nhanh gấp 32×)!
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng kiến thức về gộp truy cập `128` byte và xung đột ngân hàng qua ba bài toán tính nhanh:

1. Một warp `32` luồng đọc `32` giá trị `f64` (`8` byte mỗi phần tử) liên tiếp và căn chỉnh (`stride = 1`). Theo hàm `coalescing_analysis(32, 8, 1)`, cần bao nhiêu giao dịch `128` byte và `efficiency` bằng bao nhiêu phần trăm? Nếu chuyển sang `stride = 2` cho `f64`, số giao dịch tăng lên bao nhiêu?
2. Nếu một lát bộ nhớ chia sẻ có bề rộng `width = 16` phần tử `f32` (`tile[32][16]`) và một warp đọc theo cột (`i * 16`), `conflict_degree` bằng bao nhiêu? Nếu bạn đệm `+2` thành `width = 18` thì có triệt tiêu được hết xung đột không, hay bắt buộc phải đệm `+1` thành `17`?
3. Giả sử một cấu trúc `Vertex` chứa `pos: [f32; 3]`, `normal: [f32; 3]`, `uv: [f32; 2]` (tổng `8` số `f32` = `32` byte). Khi `32` luồng trong warp chỉ cần đọc `vertices[tid].pos[0]`, bố cục AoS (`Vec<Vertex>`) truyền tải gấp mấy lần lượng dữ liệu so với SoA (`VertexBuffers { pos_x: Vec<f32>, ... }`)?

- **Phân tích**:
  1. Mỗi phần tử `f64` nặng `8` byte nên cả warp cần `useful_bytes = 32 × 8 = 256` byte. Với `stride = 1`, địa chỉ trải đều `0, 8, 16, ..., 248`, phủ gọn hai phân đoạn `128` byte (`0` và `1`), nên `num_transactions = 2`, `bytes_transferred = 256`, **`efficiency = 100,0%`**! Khi tăng lên `stride = 2` (`16` byte cách quãng), địa chỉ kéo dài từ `0` đến `496` (`4` phân đoạn `0, 1, 2, 3`), nên `num_transactions = 4`, `bytes_transferred = 512`, `efficiency = 50,0%`.
  2. Với `width = 16`: $\gcd(16, 32) = 16$, suy ra **`conflict_degree = 16`** (`Bank 0` nhận 16 luồng chẵn, `Bank 16` nhận 16 luồng lẻ — chậm `16×`!). Nếu đệm `+2` thành `width = 18` (vẫn là số chẵn), $\gcd(18, 32) = 2$, nên **vẫn còn xung đột 2 lối**! Ngược lại, đệm `+1` thành `width = 17` cho $\gcd(17, 32) = 1$ — hoàn toàn sạch xung đột (`conflict_degree = 1`). Quy luật: bề rộng phải nguyên tố cùng nhau với `32` (tức là số lẻ!).
  3. Với AoS `32` byte/đỉnh, `vertices[tid].pos[0]` có bước nhảy `stride = 8` (mỗi `f32` cách nhau `32` byte). `coalescing_analysis(32, 4, 8)` phát ra **`8` giao dịch `128` byte (`1.024` byte truyền tải)** thay vì **`1` giao dịch (`128` byte)** của SoA — lãng phí gấp **`8×`** băng thông bộ nhớ toàn cục!

</details>

---

### 5. Rút gọn Song song (*Parallel Reduction*), Chia lát GEMM (*Tiled GEMM*) & Mô hình Roofline

Hai thuật toán xương sống xuất hiện trong hầu hết các thử thách từ trung bình tới khó trên LeetGPU — **Rút gọn song song** và **Nhân ma trận theo lát (Tiled GEMM)** — cho thấy cách phối hợp cả bốn kỹ thuật trên để vừa khai thác song song, vừa vươn lên đỉnh đường mái phần cứng.

#### Rút gọn song song theo cây (`parallel_reduce`)

Để tính tổng `n` phần tử trên CPU tuần tự mất `n` bước cộng phụ thuộc nối tiếp. Trên GPU, nhờ phép cộng số nguyên là phép toán kết hợp của một **Vị nhóm (*Monoid*)** như đã học ở [Chương 18](./chuong_18.md) (và tương đồng với `xor_tree` của FPGA ở [Chương 79](./chuong_79.md)), hàm `parallel_reduce` gộp từng cặp ở mỗi tầng để rút độ sâu xuống $\lceil \log_2 n \rceil$:

- Với `n = 1.048.576` (`2^20`) phần tử: độ sâu chỉ còn **`20` bước** thay vì hơn một triệu bước nối tiếp!
- **Bất biến hiệu quả công việc (*Work-Efficiency / Định lý Brent*)**: Chú ý rằng tổng số phép cộng thực hiện ở rút gọn cây vẫn bằng **`n - 1`** (`add_op_count == 1.048.575`) — song song hóa **không làm biến mất phép tính**, nó chỉ gập chuỗi phụ thuộc dài `n` thành cây cao $\log_2 n$!
- **Xử lý mảng độ dài lẻ**: Khi tầng hiện tại có số phần tử lẻ (ví dụ `7` phần tử), phần tử cuối không có cặp vẫn được cộng với phần tử đơn vị `0` (`pair.get(1).copied().unwrap_or(0)`) hoặc chuyển thẳng lên tầng trên, bảo toàn kết quả `parallel_reduce(&d).sum == sequential_reduce(&d)` trên mọi $n \ge 0$. Lưu ý thực chiến với số thực `f32`/`f64`: phép cộng dấu phẩy động **không có tính kết hợp tuyệt đối** do làm tròn bit đuôi (`(a + b) + c != a + (b + c)`), nên kết quả song song có thể chênh sai số epsilon so với vòng lặp tuần tự (xem thêm [Chương 80](./chuong_80.md)).
- **Tối ưu phần cứng thực chiến**: Kết hợp chỉ số thu hẹp `if (tid < s)` (tránh phân kỳ warp ở các bước đầu) và chuyển sang lệnh trao đổi thanh ghi nội warp **`__shfl_down_sync`** ở `5` bước cuối (`delta = 16, 8, 4, 2, 1`) để xóa bỏ hoàn toàn bộ nhớ chia sẻ lẫn rào chắn `__syncthreads()` cho `32` phần tử cuối cùng (xem Bài tập 2).

#### Nhân ma trận theo lát (`gemm_naive` vs `tiled_gemm`) & Cường độ số học

Xét bài toán nhân hai ma trận vuông $A \times B = C$ kích thước $N \times N$ kiểu `f32` (`4` byte/phần tử). Tổng số phép nhân là $N^3$ (`mul_op_count = N^3`). Sự khác biệt giữa bản ngây thơ và bản chia lát (*tiling*) nằm ở số lần đọc từ bộ nhớ toàn cục chậm chạp:

- **Bản ngây thơ (`gemm_naive`)**: Mỗi luồng tính một phần tử $C[i][j]$ bằng cách quét trọn hàng `i` của $A$ và cột `j` của $B$ thẳng từ bộ nhớ toàn cục. Tổng số phần tử phải đọc từ VRAM là `2 * N^3` (`read_global = 2 * N^3` phần tử, tức `8 * N^3` byte). Với `N = 1024`, mỗi phần tử của $A$ và $B$ bị đọc lại vô ích tới `1.024` lần (`2.147.483.648` lượt đọc toàn cục!). Cường độ số học trong mô hình `ch81` (`mul_op_count / (read_global * 4)`) chỉ đạt **`0,125` phép nhân/byte** (hiển thị làm tròn `0.12 FLOP/B` ở chế độ `.2`, hoặc `0,25 FLOP/B` nếu tính FMA = 2 FLOP) — bị **tắc cổ chai bộ nhớ toàn cục hoàn toàn**.
- **Bản chia lát (`tiled_gemm`)**: Cả khối `tile × tile` luồng hợp tác nạp một lát `tile × tile` của $A$ và một lát `tile × tile` của $B$ từ VRAM vào **bộ nhớ chia sẻ** (chỉ `1` lần cho mỗi lát!), đồng bộ bằng rào chắn, rồi mỗi luồng tái sử dụng dữ liệu trong lát đó `tile` lần để cộng dồn vào tích bộ nhớ cục bộ trước khi chuyển sang lát kế tiếp. Nhờ vậy:
  - Số lượt đọc bộ nhớ toàn cục giảm đúng **`tile` lần**: `read_global = 2 * N^3 / tile`! Với `N = 1024` và `tile = 32`, lượt đọc toàn cục rớt từ `2.147.483.648` xuống còn **`67.108.864`** (`32×` ít hơn!).
  - Cường độ số học tăng đúng **`tile` lần**, nhảy từ `0,125` lên **`4,00` phép nhân/byte** (tương ứng `8,00 FLOP/B` theo chuẩn FMA 2 FLOP). Trong sản xuất thực tế (cuBLAS, CUTLASS, FlashAttention), kỹ thuật này còn chồng thêm **chia lát ở cấp thanh ghi (2D register tiling / warp tiling)** để mỗi luồng tính một khối `8 × 8` phần tử đầu ra ngay trên thanh ghi, đẩy cường độ số học lên `64–128+ FLOP/B` vượt ngưỡng đường mái của Tensor Core!

---

### 6. Mức chiếm dụng (*Occupancy*), Giới hạn Tài nguyên SM & Nghịch lý Volkov

Ở phần đầu ta đã biết GPU che giấu độ trễ bộ nhớ bằng cách **chuyển đổi tức thì sang các warp khác đang sẵn sàng** trên cùng SM. Tỷ lệ giữa số warp thực sự thường trú đồng thời trên một SM so với giới hạn phần cứng tối đa của SM được gọi là **Mức chiếm dụng (*Occupancy*)**:

$$\text{Occupancy} = \frac{\text{concurrent\_warps}}{\text{MAX\_WARPS}}$$

Trong hàm `occupancy(threads_per_block, regs_per_thread, shared_bytes_per_block)` của `ch81`, ta mô hình hóa một SM tiêu chuẩn kiểu Ampere/Volta với bốn trần tài nguyên vật lý cạnh tranh nhau đồng thời:
1. **Thanh ghi (`REGS_PER_SM = 65_536`)**: Mỗi khối tiêu thụ `threads_per_block * regs_per_thread` thanh ghi → tối đa `blocks_by_regs = 65_536 / (l * regs)` khối.
2. **Bộ nhớ chia sẻ (`SHARED_PER_SM = 65_536` byte)**: Mỗi khối giữ riêng `shared_bytes_per_block` byte → tối đa `blocks_by_shared = 65_536 / shared` khối (nếu `shared == 0`, dùng `checked_div` để không bao giờ chia cho `0` và trả về `MAX_BLOCKS`).
3. **Số warp tối đa mỗi SM (`MAX_WARPS = 64`)**: Tối đa `blocks_by_warps = 64 / warps_per_block` khối.
4. **Số khối tối đa mỗi SM (`MAX_BLOCKS = 32`)**: Trần phần cứng số lượng khối thường trú đồng thời.

Số khối thực tế chạy song song trên SM chính là **`min(blocks_by_regs, blocks_by_shared, blocks_by_warps, MAX_BLOCKS)`** (chú ý trong `ch81`: khi hai giới hạn hòa nhau — ví dụ `occupancy(256, 32, 0)` có cả `blocks_by_regs = 8` lẫn `blocks_by_warps = 8` — hàm `min_by_key` chọn phần tử đầu tiên trong mảng nên ghi nhận `"thanh ghi"` và vẫn đạt `8 × 8 = 64` warp = `100%` chiếm dụng). Chỉ cần nhân tăng lên `128` thanh ghi mỗi luồng (`occupancy(256, 128, 0)`), số khối bị ép từ `8` xuống `2` (`16` warp = `25%`), nút cổ chai báo rõ `"thanh ghi"`, khiến GPU mất `3/4` số warp dự phòng để che độ trễ VRAM!

```text
SM RESOURCE PARTITION TRACE: VÌ SAO THANH GHI & SHARED MEMORY BÓP NGHẸT `MAX_WARPS = 64`
──────────────────────────────────────────────────────────────────────────────────────────────────

  Tài nguyên 1 SM: [MAX_WARPS = 64] · [REGS_PER_SM = 65.536] · [SHARED_PER_SM = 65.536 B] · [MAX_BLOCKS = 32]

  [A] `occupancy(256, 32, 0)`  (8 warp/khối · 8.192 regs/khối · 0 B shared):
      regs: 8 khối │ shared: 32 khối │ warps: 8 khối │ max_blocks: 32 ──► MIN = 8 khối
      [Blk0][Blk1][Blk2][Blk3][Blk4][Blk5][Blk6][Blk7] = 64/64 warp → OCCUPANCY = 100% ✅

  [B] `occupancy(256, 128, 0)` (8 warp/khối · 32.768 regs/khối · 0 B shared):
      regs: 2 khối │ shared: 32 khối │ warps: 8 khối │ max_blocks: 32 ──► MIN = 2 khối ("thanh ghi")
      [Blk0][Blk1][............ 6 khe warp trống bị bỏ phí vì HẾT THANH GHI ............]
      ► Chỉ chạy được 16/64 warp → OCCUPANCY = 25% ⚠️

  [C] `occupancy(256, 32, 32_768)` (8 warp/khối · 8.192 regs · 32 KB shared):
      regs: 8 khối │ shared: 2 khối │ warps: 8 khối │ max_blocks: 32 ──► MIN = 2 khối ("bộ nhớ chia sẻ")
      [Blk0][Blk1][............ Đầy 64 KB SRAM nên không nhét thêm được khối thứ 3 ............]
      ► Chỉ chạy được 16/64 warp → OCCUPANCY = 25% ⚠️
```

> **Nghịch lý Volkov (*Better Performance at Lower Occupancy*)**: Một cạm bẫy tinh vi khác là **mù quáng chạy theo `100%` occupancy**. Trong bài báo kinh điển năm 2010, Vasily Volkov chứng minh rằng một nhân dùng nhiều thanh ghi (ví dụ mức chiếm dụng chỉ `37,5%` hoặc `50%`) nhưng giữ được nhiều phần tử ngay trên thanh ghi để tạo ra mức độ **song song cấp lệnh nội luồng (*ILP* — [Chương 80](./chuong_80.md))** cao lại thường **nhanh hơn** nhân đạt `100%` occupancy nhưng thiếu thanh ghi! Lý do: nếu bạn ép trình biên dịch `nvcc` hạ giới hạn thanh ghi xuống (`--maxrregcount`) để nhồi thêm warp, các biến tràn thanh ghi sẽ bị đổ ra **bộ nhớ cục bộ (*register spilling* → rơi xuống L1/VRAM chậm chạp)**, biến lợi thế chiếm dụng thành thảm họa băng thông. Mục tiêu đúng là **chiếm dụng đủ cao để che độ trễ phần cứng mà không gây tràn thanh ghi**.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng tư duy về chia lát GEMM, giới hạn tài nguyên SM và nghịch lý Volkov qua ba câu hỏi tính toán:

1. Một nhân `tiled_gemm` nhân ma trận `1024 × 1024` kiểu `f32` dùng kích thước lát `tile = 32` (`threads_per_block = 1024`) và đệm `+1` cho cả hai lát `A` và `B` (`32 × 33 × 4` byte mỗi lát = `8.448` byte bộ nhớ chia sẻ mỗi khối). Nếu mỗi luồng dùng `32` thanh ghi, hãy tính `blocks_by_regs`, `blocks_by_shared`, `blocks_by_warps`, `concurrent_warps` và `occupancy.ratio`. Nếu tăng lên `64` thanh ghi/luồng thì mức chiếm dụng rơi xuống bao nhiêu?
2. Trong hàm `occupancy(256, 32, 0)`, hai ràng buộc `blocks_by_regs` và `blocks_by_warps` cùng cho giá trị `8`, vậy tại sao `blocked_by` trả về `"thanh ghi"`? Nếu không dùng `checked_div` khi `shared_bytes_per_block = 0` thì lỗi gì xảy ra lúc chạy?
3. Giả sử nhân V1 ép dùng tối đa `24` thanh ghi/luồng để đạt `100%` occupancy nhưng bị tràn `8` biến tạm ra bộ nhớ cục bộ (*register spilling*), còn nhân V2 dùng `48` thanh ghi/luồng (`256` luồng/khối → `5` khối/SM = `40/64` warp = `62,5%` occupancy) và giữ toàn bộ biến tích lũy trên thanh ghi. Tại sao V2 thường vượt xa V1 trên thực tế?

- **Phân tích**:
  1. Với `tile = 32, threads = 1024` (`32` warp/khối) và `regs = 32`: `blocks_by_regs = 65_536 / (1024 × 32) = 2`, `blocks_by_shared = 65_536 / 8_448 = 7`, `blocks_by_warps = 64 / 32 = 2`. Giá trị nhỏ nhất là `2` khối, cho `2 × 32 = 64` warp đồng thời (`occupancy.ratio = 100%`). Khi tăng lên `64` thanh ghi/luồng: `blocks_by_regs = 65_536 / (1024 × 64) = 1` khối, kéo `concurrent_warps` tụt xuống `32/64` (**`50%` occupancy**, bị chặn bởi `"thanh ghi"`).
  2. Vì `min_by_key` trả về phần tử **đầu tiên** đạt giá trị nhỏ nhất trong danh sách kiểm tra (`thanh ghi`, `bộ nhớ chia sẻ`, `số warp`, `số khối`), nên khi hòa nhau tại `8`, `"thanh ghi"` được ghi nhận trước. Nếu không dùng `.checked_div(0).unwrap_or(MAX_BLOCKS)` mà viết phép chia thẳng `SHARED_PER_SM / shared_bytes_per_block`, Rust sẽ lập tức `panic!` với lỗi `attempt to divide by zero` ngay khi mô phỏng các nhân không dùng bộ nhớ chia sẻ (như cộng vector).
  3. Theo nghiên cứu của Volkov, mỗi lần tràn thanh ghi trong V1 phải đọc/ghi qua ngăn xếp cục bộ (nằm ở L1/L2/VRAM với độ trễ hàng chục tới hàng trăm chu kỳ) ngay bên trong vòng lặp nóng, tiêu tốn băng thông và làm tắc nghẽn đường ống bộ nhớ. Trong khi đó V2 ở mức `62,5%` occupancy đã có `40` warp thường trú để che độ trễ bộ nhớ toàn cục và tận dụng tối đa thanh ghi tốc độ `1` chu kỳ cùng ILP nội luồng cao — nhanh hơn hẳn V1 dù thông số occupancy lý thuyết thấp hơn.

</details>

---

### 7. Bản đồ 99 Thử thách LeetGPU & Hệ sinh thái GPU trong Rust

Danh sách dưới đây được **lấy trực tiếp từ `leetgpu.com/challenges`** (thu thập ngày 05/09/2026): `99` bài, chia **`19` Dễ / `65` Vừa / `15` Khó**. Nhìn vào cấu trúc 11 nhóm bài này, ta thấy ngay LeetGPU không dạy lập trình đồ họa cổ điển mà tập trung cao độ vào **các nhân tính toán của học sâu hiện đại**:

| Chủ đề | Ví dụ tiêu biểu | Kỹ thuật quyết định |
|---|---|---|
| Phần tử theo phần tử | Vector Addition, ReLU, Sigmoid, Color Inversion, Value Clipping | Gộp truy cập `128B` — và chỉ có thế |
| Rút gọn & quét | Reduction, Prefix Sum, Dot Product, Segmented Prefix Sum, Parallel Reverse Scan | Cây rút gọn $\log_2 n$, tránh phân kỳ warp |
| Đại số tuyến tính | GEMM, Batched MatMul, Matrix Power, Sparse MV, Sparse-Dense MM | Chia lát bộ nhớ chia sẻ, cường độ số học |
| Tích chập & stencil | 1D/2D/3D Convolution, Gaussian Blur, 2D Jacobi Stencil, Causal Depthwise Conv1d | Bộ nhớ chia sẻ, tái dùng dữ liệu lân cận |
| Chuẩn hóa | Softmax, Batch Norm, Layer Norm, RMS Norm, Group Norm, Fused Residual + RMS Norm | Rút gọn hai lượt, ổn định số học (online softmax) |
| Chú ý (*Attention*) | Softmax Attention, Multi-Head, Causal, Sliding Window, Grouped Query, Backward | Kết hợp nhân (*kernel fusion*), chia lát, mặt nạ |
| Lượng tử hóa | INT8 Quantized MatMul, INT4 Weight-Only, FP16 BMM, Weight Dequantization, INT8 KV-Cache | Đóng gói bit, tăng thông lượng băng thông |
| Khối mô hình | GPT-2 Block, Llama Block, Diffusion Transformer Block, SwiGLU MLP, LoRA Linear, MoE Top-K | Ghép toàn bộ bốn kỹ thuật cốt lõi |
| Sắp xếp & đồ thị | Sorting, Radix Sort, K-Means, BFS Shortest Path, All-Pairs Shortest Paths | Phân kỳ dữ liệu, cân bằng tải giữa các warp |
| Biến đổi & mô phỏng | FFT, 2D FFT, Monte Carlo Integration, Multi-Agent Simulation | Xung đột ngân hàng SRAM, mẫu truy cập |
| Học tăng cường | PPO Clipped Surrogate, DPO Sequence Loss, GRPO Surrogate | Rút gọn có mặt nạ và gộp nhân mất mát |

Toàn bộ `11` nhóm này đều quy về đúng các trụ cột mà chương này mô phỏng: **gộp truy cập `128` byte, triệt tiêu phân kỳ trong warp, xóa xung đột ngân hàng bằng đệm `+1`, rút gọn cây + chia lát nâng cường độ số học, và cân bằng chiếm dụng SM**. Khi chạm tới bài mức Khó như *Llama Transformer Block* hay *FlashAttention*, bạn không cần công thức phép thuật mới — bạn chỉ cần áp dụng nhất quán các bất biến đó ở mọi ranh giới đọc/ghi bộ nhớ.

> **Ghi chú về nguồn**: Cả `leetcpu.com` lẫn `leetgpu.com` đều là ứng dụng một trang (SPA) dựng bằng JavaScript; danh sách bài ở đây được đọc từ trang đã kết xuất trong trình duyệt. Nội dung chi tiết từng bài của LeetCPU nằm sau đăng nhập và **không** được sử dụng.

**Cầu nối sang lập trình GPU thực chiến bằng Rust**: Khi bước từ mô hình phân tích `ch81` ra phần cứng thật, hệ sinh thái Rust hiện nay đi theo ba nhánh chính:
1. **`wgpu` (WebGPU / WGSL — [Chương 63](./chuong_63.md))**: Chuẩn đa nền tảng chạy trên Metal (macOS), Vulkan (Linux/Android), DirectX 12 (Windows) và WebGPU trình duyệt; viết compute shader bằng WGSL và điều phối an toàn từ host Rust.
2. **`cudarc` / `cust` (Ràng buộc CUDA an toàn)**: Gọi thẳng driver CUDA/cuBLAS/PTX của NVIDIA từ mã Rust host, bọc con trỏ thiết bị `CudaSlice<T>` trong quyền sở hữu Rust để tránh rò rỉ VRAM và sai lệch kích thước truyền tải.
3. **`rust-gpu` (`#[spirv]` shaders) & `CubeCL`**: Biên dịch thẳng Rust `no_std` thành mã trung gian SPIR-V (chạy trên Vulkan/`wgpu`) hoặc viết nhân đa backend (CUDA + WebGPU + ROCm) bằng chung một ngôn ngữ Rust có hệ thống kiểu tĩnh mạnh.

---

## Đối chiếu Liên ngôn ngữ & Chuẩn mực Effective Rust

Bảng dưới đây đối chiếu cách bốn hệ sinh thái tiếp cận bài toán lập trình GPU và kiểm chứng các bất biến vi kiến trúc của chương:

| Tiêu chí kỹ thuật | `C / CUDA C++` | `Python (PyTorch / Triton)` | `Go (Ràng buộc CGO / OpenCL)` | `Rust 2024 (wgpu / cudarc / ch81)` |
|---|---|---|---|---|
| **An toàn bộ nhớ Host–Device** | Con trỏ thô `float* d_a`; rất dễ quên `cudaFree`, ghi tràn biên `d_a[tid]` hoặc dùng con trỏ thiết bị sau khi giải phóng. | Bộ nhớ Tensor do trình quản lý Python/C++ tự thu gom; dễ gặp OOM ngầm nếu giữ đồ thị tính toán nhưng không lộ lỗi con trỏ thô. | Phải xuyên qua rào `CGO` chạm con trỏ `unsafe.Pointer`, trả chi phí chuyển đổi ngữ cảnh và dễ xung đột với bộ thu gom rác GC. | Quyền sở hữu gắn vào tay cầm thiết bị (`CudaSlice<T>` / `wgpu::Buffer`), trình biên dịch chặn dùng sau di chuyển (`E0382`) ngay lúc biên dịch. |
| **Kiểm soát chỉ số & Kích thước khối** | `threadIdx.x` là `unsigned int` ngầm định ép kiểu tự do sang chỉ số mảng; dễ lọt bug chia `0` hoặc tràn chỉ số không cảnh báo. | Triton trừu tượng hóa block theo tensor 2D (`tl.program_id`), che bớt ngân hàng SRAM nhưng vẫn dễ sai kích thước mặt nạ lúc chạy. | Thiếu kiểu số học an toàn mặc định và thiếu *const generics* để khóa kích thước lát `tile[N][N+1]` ở tầng kiểu. | Tách biệt rạch ròi `u32` phần cứng với `usize` chỉ số Rust (`E0277`, `E0308`), hỗ trợ `[f32; N]` và `const N: usize` khóa kích thước tĩnh. |
| **Kiểm thử bất biến không cần GPU** | Muốn kiểm chứng nhân CUDA phải biên dịch `nvcc` trên máy có driver NVIDIA hoặc dùng bộ giả lập nặng nề. | Cần card GPU thật hoặc giả lập chậm trên CPU (`TRITON_INTERPRET=1`), khó tích hợp nhanh vào CI miễn phí. | Rất hiếm thư viện mô phỏng/tính toán GPU gốc; kiểm thử thường phụ thuộc trình điều khiển hệ thống. | Mô hình phân tích `ch81` chạy bằng `std` thuần túy tất định `100%` trên mọi hệ điều hành (`cargo test` dưới `0,1` giây!). |
| **Xử lý tràn số & Chia cho `0`** | Chia `n / threads_per_block` khi `threads == 0` là **Undefined Behavior**; tràn nhân `n * n` số có dấu cũng là UB. | `int` Python có độ chính xác vô hạn nên vô tình che khuất lỗi tràn `32` bit / `64` bit của nhân GPU thật! | Chia cho `0` gây `panic`; tràn số nguyên âm thầm bọc vòng (*wrap-around*). | `checked_div`, `saturating_sub`, `.max(1)`, `div_ceil` trong thư viện chuẩn giúp chặn mọi lỗi chia `0` và tràn âm ngay trong mô hình. |
| **Hệ sinh thái nhân GPU sản xuất** | Chuẩn công nghiệp số một tuyệt đối (`cuBLAS`, `CUTLASS`, `FlashAttention`, `nccl`). | Thống trị tầng nghiên cứu ML nhờ **Triton** (tự động xử lý nhiều pha gộp truy cập và xung đột ngân hàng). | Hệ sinh thái GPU tính toán rất mỏng, ít dùng trong AI hay đồ họa hiệu năng cao. | Đang tăng trưởng nhanh qua **`wgpu`** (đồ họa + compute đa nền tảng), **`cudarc`**, **`rust-gpu`** và **`CubeCL`** (`Burn`). |

### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Chọn kích thước khối không chia hết cho `32` hoặc bỏ qua trường hợp `n = 0` / `threads = 0`**:
   - ❌ **Đối mẫu**: Viết `(n + threads - 1) / threads` với `threads = 100` hoặc không chặn `threads == 0` — vừa gây chia cho `0` (panic), vừa lãng phí vĩnh viễn `28` làn trong warp cuối của mỗi khối.
   - ✅ **Chuẩn mực Rust 2024**: Dùng `let l = threads_per_block.max(1); n.div_ceil(l)` như `LaunchConfig::for_n_items`, kiểm chứng `wasted_per_block() == 0` với mọi bội số của `THREADS_PER_WARP = 32`.
2. **Duyệt mảng AoS `Vec<Particle>` trong nhân GPU thay vì SoA**:
   - ❌ **Đối mẫu**: Đóng gói toàn bộ thuộc tính một đối tượng thành một struct lớn rồi để luồng `i` đọc `items[i].field` — đẩy bước nhảy giữa hai luồng kề nhau lên hàng chục byte và làm băng thông hiệu dụng tụt xuống `3%–12%`.
   - ✅ **Chuẩn mực Rust 2024**: Tổ chức dữ liệu song song theo cột *SoA* (`struct Particles { x: Vec<f32>, y: Vec<f32>, ... }`) để luồng `i` chạm đúng phần tử `i` liền kề (`stride = 1`, `1` giao dịch `128` byte duy nhất).
3. **Rẽ nhánh chẵn/lẻ trong warp (`tid % 2 == 0`) và rút gọn kiểu `tid % (2 * s) == 0`**:
   - ❌ **Đối mẫu**: Chia nhánh theo bit thấp của `threadIdx.x` trong nhân hoặc dùng điều kiện modulo ở mỗi tầng cây rút gọn — làm cả `100%` số warp bị tuần tự hóa hai lượt dù tỷ lệ dữ liệu chỉ 50/50.
   - ✅ **Chuẩn mực Rust 2024**: Gom điều kiện đồng nhất theo warp (`(tid / 32) % 2 == 0`) hoặc thu gọn luồng hoạt động về nửa đầu (`tid < s`), kết hợp `shfl_down` trao đổi thanh ghi ở `5` bước cuối.
4. **Dùng mảng chia sẻ vuông `[32][32]` khi có truy cập theo cột**:
   - ❌ **Đối mẫu**: Khai báo `[[f32; 32]; 32]` rồi cho `32` luồng cùng warp đọc theo cột `tile[tid][col]` — ép toàn bộ `32` yêu cầu đổ vào `Bank 0` và chạy chậm `32` lần.
   - ✅ **Chuẩn mực Rust 2024**: Áp dụng đệm cột `+1` (`[[f32; 33]; 32]`) và kiểm chứng qua `bank_analysis` sao cho `gcd(stride, 32) == 1` (`conflict_degree == 1`).
5. **Phép chia thô trong ước lượng chiếm dụng SM khi không dùng bộ nhớ chia sẻ**:
   - ❌ **Đối mẫu**: Viết thẳng `SHARED_PER_SM / shared_bytes` và `REGS_PER_SM / (l * regs)` — chương trình sập ngay tức khắc (*attempt to divide by zero*) ngay khi nhân không dùng shared memory (`shared_bytes = 0`) hoặc dùng `0` thanh ghi mô phỏng.
   - ✅ **Chuẩn mực Rust 2024**: Dùng `SHARED_PER_SM.checked_div(shared_bytes_per_block).unwrap_or(MAX_BLOCKS)` và kiểm tra biên `regs_per_thread == 0` như trong hàm `occupancy`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc một tệp mã dài gần `900` dòng liền một mạch mà không tách rõ mối liên hệ giữa từng quy luật phần cứng, năm thí nghiệm độc lập, nhỏ gọn và tự biên dịch được dưới đây tách rời từng cơ chế của GPU để bạn tự chạy và thay đổi tham số trực tiếp. Toàn bộ hệ thống tích hợp hoàn chỉnh kèm `31` bài kiểm thử đơn vị nằm tại [code/ch81/src/main.rs](./code/ch81/src/main.rs).

### Thí nghiệm 1: Cấu hình Phát (`LaunchConfig`) & Tác động Phân kỳ Warp

Thí nghiệm đầu tiên kiểm chứng hai bất biến nền tảng của SIMT: (1) một khối `100` luồng tốn trọn `4` warp (`128` làn) và vứt bỏ `28` làn ở warp cuối, trong khi `128` hoặc `256` luồng có `0` làn lãng phí; (2) cùng tỷ lệ `50%` true / `50%` false trên `1.024` luồng, rẽ nhánh theo tính chẵn lẻ làm phân kỳ cả `32/32` warp (`2.0x`), còn rẽ nhánh theo chỉ số warp giữ phân kỳ bằng `0/32` (`1.0x`).

```rust
const WARP: usize = 32;

fn launch(n: usize, block_threads: usize) -> (usize, usize, usize) {
    let l = block_threads.max(1);
    let blocks = n.div_ceil(l);
    let warps_per_block = l.div_ceil(WARP);
    let wasted_lanes = warps_per_block * WARP - l;
    (blocks, warps_per_block, wasted_lanes)
}

fn measure_divergence(conds: &[bool]) -> (usize, usize, f64) {
    let warps = conds.len().div_ceil(WARP);
    let mut div_warps = 0;
    let mut passes = 0;
    for w in conds.chunks(WARP) {
        if w.iter().any(|&c| c) && w.iter().any(|&c| !c) {
            div_warps += 1;
            passes += 2;
        } else {
            passes += 1;
        }
    }
    let slowdown = if warps == 0 { 1.0 } else { passes as f64 / warps as f64 };
    (warps, div_warps, slowdown)
}

fn main() {
    let (blocks, warps, wasted) = launch(1_000, 100);
    assert_eq!((blocks, warps, wasted), (10, 4, 28));
    assert_eq!(launch(1_000, 256), (4, 8, 0));

    let parity: Vec<bool> = (0..1024).map(|i| i % 2 == 0).collect();
    let per_warp: Vec<bool> = (0..1024).map(|i| (i / WARP) % 2 == 0).collect();
    assert_eq!(measure_divergence(&parity), (32, 32, 2.0));
    assert_eq!(measure_divergence(&per_warp), (32, 0, 1.0));
    println!("Thí nghiệm 1 OK: 100 luồng/khối phí 28 làn; rẽ theo warp xóa sạch phân kỳ 2.0x -> 1.0x!");
}
```

### Thí nghiệm 2: Gộp Truy cập Bộ nhớ `128` Byte & SoA vs AoS

Thí nghiệm thứ hai mô phỏng bộ điều khiển bộ nhớ `128` byte bằng `HashSet` đếm số phân đoạn chạm tới cho một warp `32` luồng. Bạn sẽ thấy `SoA` (`stride = 1`) gom vừa khít `1` giao dịch (`100%` hiệu suất), một truy cập `stride = 1` nhưng **lệch địa chỉ khởi đầu `4` byte** làm tràn sang `2` giao dịch (`50%`), `AoS` `32` byte/hạt (`stride = 8`) tốn `8` giao dịch (`12,5%`), và `stride = 32` tốn trọn `32` giao dịch (`3,1%`).

```rust
use std::collections::HashSet;

fn coalescing(quantity: usize, elem_bytes: usize, stride: usize, base_offset: usize) -> (usize, f64) {
    let mut segments = HashSet::new();
    for i in 0..quantity {
        let addr = base_offset + i * stride * elem_bytes;
        segments.insert(addr / 128);
    }
    let tx = segments.len();
    let useful = quantity * elem_bytes;
    let transferred = tx * 128;
    let eff = if transferred == 0 { 0.0 } else { useful as f64 / transferred as f64 };
    (tx, eff)
}

fn main() {
    let (tx_soa, eff_soa) = coalescing(32, 4, 1, 0);
    let (tx_unaligned, eff_unaligned) = coalescing(32, 4, 1, 4);
    let (tx_aos, eff_aos) = coalescing(32, 4, 8, 0);
    let (tx_col, eff_col) = coalescing(32, 4, 32, 0);

    assert_eq!(tx_soa, 1);
    assert!((eff_soa - 1.0).abs() < 1e-9);
    assert_eq!(tx_unaligned, 2);
    assert!((eff_unaligned - 0.5).abs() < 1e-9);
    assert_eq!(tx_aos, 8);
    assert!((eff_aos - 0.125).abs() < 1e-9);
    assert_eq!(tx_col, 32);
    assert!((eff_col - 0.03125).abs() < 1e-9);
    println!(
        "Thí nghiệm 2 OK: SoA = {tx_soa} tx ({:.0}%) | Lệch biên = {tx_unaligned} tx | AoS = {tx_aos} tx | Stride 32 = {tx_col} tx ({:.1}%)",
        eff_soa * 100.0, eff_col * 100.0
    );
}
```

### Thí nghiệm 3: Xung đột Ngân hàng Bộ nhớ Chia sẻ, Định lý `gcd` & Mẹo Đệm `+1`

Thí nghiệm thứ ba xác minh ánh xạ `word_index % 32` lên `32` ngân hàng SRAM: đọc cột của lát `32 × 32` tạo xung đột `32` lối (`conflict_degree = 32`), đọc cột của lát `16 × 16` tạo xung đột `16` lối, còn thêm đúng `1` cột đệm (`width = 33` hoặc `17`) hạ bậc xung đột xuống `1` ngay lập tức, khớp chính xác giá trị $\gcd(\text{width}, 32)$.

```rust
fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn bank_conflict_degree(word_indices: &[usize]) -> usize {
    let mut banks = [0usize; 32];
    for &idx in word_indices {
        banks[idx % 32] += 1;
    }
    banks.into_iter().max().unwrap_or(0)
}

fn main() {
    for width in [1usize, 2, 3, 4, 8, 16, 17, 32, 33] {
        let col_indices: Vec<usize> = (0..32).map(|lane| lane * width).collect();
        let degree = bank_conflict_degree(&col_indices);
        assert_eq!(degree, gcd(width, 32));
    }
    let unpadded: Vec<usize> = (0..32).map(|i| i * 32).collect();
    let padded: Vec<usize> = (0..32).map(|i| i * 33).collect();
    assert_eq!(bank_conflict_degree(&unpadded), 32);
    assert_eq!(bank_conflict_degree(&padded), 1);
    println!("Thí nghiệm 3 OK: đệm +1 biến xung đột 32 lối thành 1 lối (khớp gcd(width, 32))!");
}
```

### Thí nghiệm 4: Rút gọn Cây Song song (Mọi kích thước) & Trao đổi Thanh ghi Warp

Thí nghiệm thứ tư nối hai mức rút gọn trên GPU: hàm `tree_reduce` gộp mảng bất kỳ độ dài chẵn/lẻ (như `7` hay `1.024`) trong $\lceil \log_2 n \rceil$ bước nhưng giữ nguyên `n - 1` phép cộng, sau đó hàm `warp_shfl_reduce` mô phỏng `__shfl_down_sync` rút gọn `32` phần tử chỉ trong `5` bước trao đổi thanh ghi không cần rào chắn hay bộ nhớ chia sẻ.

```rust
fn tree_reduce(data: &[i64]) -> (i64, usize, usize) {
    if data.is_empty() {
        return (0, 0, 0);
    }
    let mut level = data.to_vec();
    let (mut steps, mut adds) = (0, 0);
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            if pair.len() == 2 {
                adds += 1;
            }
            next.push(pair[0] + pair.get(1).copied().unwrap_or(0));
        }
        level = next;
        steps += 1;
    }
    (level[0], steps, adds)
}

fn warp_shfl_reduce(mut lanes: [i64; 32]) -> i64 {
    for delta in [16usize, 8, 4, 2, 1] {
        let snapshot = lanes;
        for lane in 0..32 {
            if lane + delta < 32 {
                lanes[lane] += snapshot[lane + delta];
            }
        }
    }
    lanes[0]
}

fn main() {
    let odd = [1, 2, 3, 4, 5, 6, 7];
    assert_eq!(tree_reduce(&odd), (28, 3, 6));

    let v1024: Vec<i64> = (1..=1024).collect();
    assert_eq!(tree_reduce(&v1024), (524_800, 10, 1023));

    let warp_in: [i64; 32] = std::array::from_fn(|i| (i + 1) as i64);
    assert_eq!(warp_shfl_reduce(warp_in), 528);
    println!("Thí nghiệm 4 OK: rút gọn cây 1024 phần tử trong 10 bước; 32 làn qua shuffle mất 5 bước!");
}
```

### Thí nghiệm 5: Chia lát GEMM (`gemm_naive` vs `tiled_gemm`) & Bộ Lập lịch Chiếm dụng SM

Thí nghiệm cuối cùng xác minh phép biến đổi cường độ số học khi chia lát ma trận `N = 1024` với kích thước lát `32 × 32` (`32×` giảm đọc toàn cục từ `2.147.483.648` xuống `67.108.864`, cường độ vọt từ `0,125` lên `4,00` nhân/byte), đồng thời chạy bộ lập lịch SM kiểm chứng nút cổ chai thanh ghi và bộ nhớ chia sẻ với `checked_div`.

```rust
fn gemm_metrics(n: usize, tile: usize) -> (u64, f64) {
    let n64 = n as u64;
    let t = tile.max(1) as u64;
    let read_global = (2 * n64 * n64 * n64) / t;
    let intensity = n64.pow(3) as f64 / (read_global * 4) as f64;
    (read_global, intensity)
}

fn sm_occupancy(threads_per_block: usize, regs: usize, shared_bytes: usize) -> (usize, f64, &'static str) {
    const MAX_WARPS: usize = 64;
    const REGS_SM: usize = 65_536;
    const SHARED_SM: usize = 65_536;
    const MAX_BLOCKS: usize = 32;

    let l = threads_per_block.max(1);
    let warps = l.div_ceil(32);
    let by_regs = if regs == 0 { MAX_BLOCKS } else { REGS_SM / (l * regs).max(1) };
    let by_shared = SHARED_SM.checked_div(shared_bytes).unwrap_or(MAX_BLOCKS);
    let by_warps = MAX_WARPS / warps.max(1);

    let (blocks, limiter) = [
        (by_regs, "thanh ghi"),
        (by_shared, "bộ nhớ chia sẻ"),
        (by_warps, "số warp"),
        (MAX_BLOCKS, "số khối"),
    ]
    .into_iter()
    .min_by_key(|(b, _)| *b)
    .unwrap();
    let active_warps = (blocks * warps).min(MAX_WARPS);
    (active_warps, active_warps as f64 / MAX_WARPS as f64, limiter)
}

fn main() {
    let (naive_reads, naive_ai) = gemm_metrics(1024, 1);
    let (t32_reads, t32_ai) = gemm_metrics(1024, 32);
    assert_eq!(t32_reads, naive_reads / 32);
    assert!((naive_ai - 0.125).abs() < 1e-9 && (t32_ai - 4.0).abs() < 1e-9);

    assert_eq!(sm_occupancy(256, 32, 0), (64, 1.0, "thanh ghi"));
    assert_eq!(sm_occupancy(256, 128, 0), (16, 0.25, "thanh ghi"));
    assert_eq!(sm_occupancy(256, 32, 32_768), (16, 0.25, "bộ nhớ chia sẻ"));
    println!("Thí nghiệm 5 OK: GEMM lát 32×32 tăng cường độ 32×; 128 regs kéo chiếm dụng xuống 25%!");
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch81/src/main.rs](./code/ch81/src/main.rs))**: Cài đặt toàn bộ bảy thành phần mô phỏng vi kiến trúc GPU bằng **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài, không dùng `#[allow(dead_code)]`, kèm **`31` bài kiểm thử đơn vị tất định**). Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch81` và `cargo test -p ch81` (hoặc kiểm thử độc lập bằng `rustc --edition 2024 --test -D warnings code/ch81/src/main.rs`).

### Giải phẫu Kiến trúc Crate `ch81` & Bất biến Kiểm chứng

Crate [code/ch81/src/main.rs](./code/ch81/src/main.rs) tổ chức thành `7` khối chức năng liên kết chặt chẽ và được khóa chặt bởi `31` bài kiểm thử đơn vị tất định:

1. **Cấu hình phát SIMT (`THREADS_PER_WARP = 32`, `LaunchConfig`)**: Được kiểm chứng bởi `4` bài test xác nhận `for_n_items` phủ đủ `n` phần tử mà không dư quá một khối, trả về `0` khối khi `n == 0`, phát hiện chính xác `28` làn lãng phí cho khối `100` luồng, và bảo chứng `0` làn lãng phí với mọi bội số của `32`.
2. **Phân tích phân kỳ warp (`DivergenceAnalysis`, `divergence_analysis`, `branch_on_parity`, `branch_on_warp`)**: Được kiểm chứng bởi `5` bài test về warp đồng nhất (`1.0x`), rẽ nhánh chẵn/lẻ phân kỳ `32/32` warp (`2.0x`), rẽ nhánh theo chỉ số warp triệt tiêu hoàn toàn phân kỳ (`0/32` dù vẫn `50/50`), chỉ `1` luồng lạc điệu làm chậm cả warp `2.0x`, và mảng rỗng an toàn không panic.
3. **Phân tích gộp truy cập (`TRANSACTION_BYTES = 128`, `CoalescingAnalysis`, `coalescing_analysis`)**: Được kiểm chứng bởi `4` bài test chứng minh truy cập liền mạch đạt `1` giao dịch (`100%`), số giao dịch tăng đơn điệu theo bước nhảy (`stride = 32` tốn `32` giao dịch), `useful_bytes` không đổi trong khi `bytes_transferred` phình hơn `30×`, và `efficiency` luôn nằm trong `[0.0, 1.0]`.
4. **Bộ nhớ chia sẻ & Xung đột ngân hàng (`NUM_BANKS = 32`, `BankAnalysis`, `bank_analysis`, `tile_column_access`, `padded_tile_column_access`)**: Được kiểm chứng bởi `4` bài test về truy cập liên tiếp sạch xung đột, lát `32 × 32` đọc cột xung đột `32` lối, đệm `+1` (`width = 33`) xóa sạch thành `1` lối, và tính tổng quát theo $\gcd(\text{width}, 32)$ cho mọi bề rộng lẻ vs chẵn.
5. **Rút gọn song song (`ReductionResult`, `parallel_reduce`, `sequential_reduce`, `reduce_steps`)**: Được kiểm chứng bởi `5` bài test xác nhận kết quả khớp hoàn toàn với cách tuần tự trên mọi kích thước chẵn/lẻ, độ sâu cây logarit (`20` bước cho `1.048.576` phần tử), tổng phép cộng giữ nguyên `n - 1`, và an toàn trên mảng rỗng / `1` phần tử / `7` phần tử.
6. **Nhân ma trận theo lát (`GemmAnalysis`, `gemm_naive`, `tiled_gemm`)**: Được kiểm chứng bởi `4` bài test chứng minh lát `32 × 32` giảm đọc toàn cục đúng `32` lần, bất biến số phép nhân `mul_op_count == N^3`, cường độ số học tăng theo kích thước lát, và lát `0` tự chặn về `1` tránh chia cho `0`.
7. **Mức chiếm dụng SM (`Occupancy`, `occupancy`)**: Được kiểm chứng bởi `5` bài test về `32` thanh ghi cho chiếm dụng cao (`> 90%`), `128` thanh ghi làm rớt chiếm dụng bị chặn bởi `"thanh ghi"`, `32_768` byte bộ nhớ chia sẻ ép nút cổ chai sang `"bộ nhớ chia sẻ"`, `ratio` luôn nằm trong `[0.0, 1.0]` trên lưới `(threads, regs)`, và không có ràng buộc thì chạm trần `MAX_WARPS = 64` (`1.0`).

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc --edition 2024`

Khi xây dựng bộ mô phỏng hoặc viết mã host điều khiển nhân GPU bằng Rust 2024, bạn sẽ thường xuyên gặp các mã lỗi biên dịch đặc trưng sau từ `rustc` (kèm các bẫy logic GPU phổ biến):

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Runtime | Nguyên nhân cốt lõi trong ngữ cảnh GPU | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0277`** | ``the type `[f32]` cannot be indexed by `u32` `` | Chỉ số luồng trong CUDA (`threadIdx.x`) và WGSL đều là `u32`, nên lập trình viên quen tay viết `tile[tid]` với `tid: u32`. | Chỉ giữ `u32` ở biên giao tiếp kernel; chuyển sang `usize` tại ranh giới (`tid as usize` hoặc `usize::try_from(tid)`) trước khi lập chỉ mục mảng Rust. |
| **`E0308`** | `mismatched types: expected usize, found u32` | Truyền trực tiếp kích thước khối hoặc chỉ số luồng kiểu `u32` vào `LaunchConfig::for_n_items` hay hàm nhận `usize`. | Thống nhất kiểu `usize` cho toàn bộ phép tính chỉ số, cấu hình khối và kích thước đệm trên host Rust. |
| **`E0502`** | `cannot borrow tile as mutable because it is also borrowed as immutable` | Giữ tham chiếu đọc `&tile[0]` xuyên qua lời gọi hàm đột biến `&mut tile` ở bước rút gọn tiếp theo. | Đọc xong giá trị (`let first = tile[0];` kiểu `Copy`) để kết thúc mượn đọc trước khi truyền `&mut tile` vào bước rút gọn kế tiếp. |
| **`E0382`** | `borrow of moved value: buf` | Di chuyển quyền sở hữu bộ đệm `Vec<f32>` vào hàm phát nhân GPU (`launch_kernel(buf, ...)`), rồi tiếp tục gọi `buf.len()` ở phía host. | Cho `launch_kernel` mượn `&[f32]` nếu chỉ đọc kích thước/tải dữ liệu, hoặc đọc `buf.len()` trước khi chuyển quyền sở hữu sang hàng đợi GPU. |
| **Panic chia cho `0`** | `attempt to divide by zero` | Truyền `threads_per_block = 0`, `tile = 0` hoặc `shared_bytes = 0` vào phép chia tính số khối, đọc toàn cục hay `blocks_by_shared`. | Chặn dưới bằng `.max(1)` (`LaunchConfig`, `tiled_gemm`) và dùng `checked_div(...)` (như hàm `occupancy` trong `ch81`). |
| **Lệch kết quả rút gọn / Chậm `32×`** | Kết quả sai ngẫu nhiên hoặc băng thông tụt xuống `3,1%` | Quên đồng bộ `__syncthreads()` giữa các tầng cây rút gọn, truy cập cột `AoS` không gộp, hoặc đọc cột `tile[32][32]` không đệm `+1`. | Chèn rào chắn giữa mọi pha chia sẻ (hoặc dùng shuffle nội warp), chuyển bố cục sang *SoA*, và đệm cột `[32][33]`. |

### Chẩn đoán thực tế từ `rustc --edition 2024`

Khi một lập trình viên vừa chuyển từ CUDA C sang Rust 2024 thử dùng trực tiếp biến `tid: u32` để lập chỉ mục mảng chia sẻ `tile` và truyền vào hàm `launch_kernel` nhận `usize`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI KIỂU `E0277` VÀ `E0308` (dùng `rust,ignore` để minh họa chẩn đoán):
fn launch_kernel(host_buf: Vec<f32>, threads_per_block: usize) -> usize {
    host_buf.len().div_ceil(threads_per_block)
}

fn main() {
    let tid: u32 = 5;
    let mut tile = [1.0f32; 32];
    let lane_val = tile[tid]; // E0277: slice/array index must be usize

    let first = &tile[0];
    tile[0] += 2.0;
    println!("{first} {lane_val}");

    let buf = vec![1.0f32; 1024];
    let blocks = launch_kernel(buf, tid); // E0308: expected usize, found u32
    println!("blocks={blocks}, len={}", buf.len());
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0277]: the type `[f32]` cannot be indexed by `u32`
   --> <anon>:8:25
    |
  8 |     let lane_val = tile[tid]; // E0277: slice/array index must be usize
    |                         ^^^ slice indices are of type `usize` or ranges of `usize`
    |
    = help: the trait `SliceIndex<[f32]>` is not implemented for `u32`

error[E0308]: mismatched types
  --> <anon>:15:37
   |
15 | ...ocks = launch_kernel(buf, tid); // E0308: expected usize, found u32
   |           -------------      ^^^ expected `usize`, found `u32`
   |           |
   |           arguments to this function are incorrect
   |
help: you can convert a `u32` to a `usize` and panic if the converted value doesn't fit
   |
15 |     let blocks = launch_kernel(buf, tid.try_into().unwrap()); // E0308: expected usize, found u32
   |                                        ++++++++++++++++++++
```

Và ngay sau khi sửa xong hai lỗi kiểu trên để trình kiểm tra mượn (*Borrow Checker*) tiếp tục chạy qua đoạn mã cập nhật mảng chia sẻ và truyền quyền sở hữu bộ đệm lên GPU:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI MƯỢN & DI CHUYỂN `E0502` VÀ `E0382`:
fn launch_kernel(host_buf: Vec<f32>, threads_per_block: usize) -> usize {
    host_buf.len().div_ceil(threads_per_block)
}

fn step_reduce(tile: &mut [f32]) {
    tile[0] += tile[16];
}

fn main() {
    let mut tile = [1.0f32; 32];
    let first = &tile[0];
    step_reduce(&mut tile); // E0502!
    println!("{first}");

    let buf = vec![1.0f32; 1024];
    let blocks = launch_kernel(buf, 256);
    println!("blocks={blocks}, len={}", buf.len()); // E0382!
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0502]: cannot borrow `tile` as mutable because it is also borrowed as immutable
  --> <anon>:12:17
   |
11 |     let first = &tile[0];
   |                 -------- immutable borrow occurs here
12 |     step_reduce(&mut tile);
   |                 ^^^^^^^^^ mutable borrow occurs here
13 |     println!("{first}");
   |                ----- immutable borrow later used here

error[E0382]: borrow of moved value: `buf`
  --> <anon>:17:41
   |
15 |     let buf = vec![1.0f32; 1024];
   |         --- move occurs because `buf` has type `Vec<f32>`, which does not implement the `Copy` trait
16 |     let blocks = launch_kernel(buf, 256);
   |                                --- value moved here
17 |     println!("blocks={blocks}, len={}", buf.len());
   |                                         ^^^ value borrowed here after move
```

Cách đọc thông điệp rất mạch lạc: `E0277` và `E0308` buộc ta ép kiểu `u32 → usize` tường minh ngay ở biên giao tiếp kernel; `E0502` nhắc ta sao chép giá trị `let first = tile[0];` (kết thúc mượn đọc NLL) trước khi gọi `step_reduce(&mut tile)`; còn `E0382` buộc ta quyết định rõ **ai đang sở hữu vùng đệm `buf`** — nếu phía host chỉ truyền tham chiếu đọc cấu hình hay tải bản sao lên VRAM, hãy đổi tham số thành `host_buf: &[f32]`.

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 Điểm cốt lõi cần ghi nhớ

1. **GPU là SIMT (`32` luồng/warp), không phải nhiều CPU nhỏ**: Toàn bộ `32` làn trong một warp chạy cùng một lệnh tại cùng một thời điểm; `threads_per_block` luôn phải chia hết cho `32` để tránh lãng phí làn chết ở warp cuối.
2. **Phân kỳ warp nhân thời gian theo số nhánh thực thi trong cùng một warp**: Cùng tỷ lệ `50/50`, rẽ nhánh chẵn/lẻ gây chậm `2×`, còn gom nhánh theo ranh giới warp cho tốc độ `1×` nguyên vẹn.
3. **Gộp truy cập `128` byte là yếu tố hiệu năng số một**: Truy cập rải rác với `stride = 32` tốn `32` giao dịch thay vì `1` (`3,1%` hiệu suất), nên trên GPU cấu trúc cột **SoA** gần như luôn đè bẹp **AoS**.
4. **Mẹo đệm `+1` (`[32][33]`) xóa sạch xung đột ngân hàng**: Xung đột bộ nhớ chia sẻ tỷ lệ theo $\gcd(\text{stride}, 32)$; thêm đúng `1` cột đệm làm bề rộng nguyên tố cùng nhau với `32`, tốn thêm `1/32` SRAM để nhanh gấp `32` lần.
5. **Rút gọn cây + Chia lát GEMM + Cân bằng chiếm dụng SM**: Cây rút gọn đạt độ sâu $\lceil \log_2 n \rceil$ mà vẫn giữ `n - 1` phép cộng; chia lát tăng cường độ số học lên `tile` lần để vượt qua giới hạn băng thông, còn thanh ghi và bộ nhớ chia sẻ quyết định số warp thường trú che độ trễ VRAM.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Histogram GPU Theo Khối Trong Bộ Nhớ Chia Sẻ với `HistogramSim`)**:
   - Xây dựng `pub struct HistogramSim { pub num_bins: usize, pub elements_per_block: usize }` và `pub struct HistogramResult { pub counts: Vec<u32>, pub global_atomics: u64, pub atomic_conflicts: u64 }`.
   - Cài đặt hai phương thức: `pub fn global(&self, data: &[u32]) -> HistogramResult` (mô phỏng mọi luồng gọi `atomicAdd` thẳng lên bộ nhớ toàn cục và đếm số xung đột nguyên tử trong từng warp `32` luồng) và `pub fn per_block(&self, data: &[u32]) -> HistogramResult` (mỗi khối chạy vòng lặp sải lưới gom histogram cục bộ trong bộ nhớ chia sẻ rồi mới cộng tối đa `num_bins` lần ra bộ nhớ toàn cục).
   - Viết `#[test]` và `fn main()` chứng minh với dữ liệu lệch `65.536` phần tử chia thành `64` thùng (mỗi khối xử lý `4.096` phần tử), kết quả `counts` của hai phương pháp khớp nhau 100% trong khi `per_block` giảm số phép nguyên tử toàn cục hàng chục lần và xóa sạch `atomic_conflicts`.

2. **Bài tập 2 (Trung bình — Rút gọn Cấp Warp Bằng Trao đổi Thanh ghi `__shfl_down_sync`)**:
   - Cài đặt `pub fn shfl_down(warp_values: &[f32; 32], delta: usize) -> [f32; 32]` mô phỏng lệnh `__shfl_down_sync` (làn `lane` đọc giá trị từ `lane + delta` nếu `< 32`, ngược lại giữ nguyên giá trị của chính nó) và `pub fn warp_reduce(mut v: [f32; 32]) -> f32` rút gọn cả `32` phần tử trong `5` bước (`16, 8, 4, 2, 1`) không dùng bộ nhớ chia sẻ hay rào chắn.
   - Xây dựng `pub struct ReductionComparison` và hàm `pub fn compare_reduction_styles(threads: usize) -> ReductionComparison` so sánh số bước và số rào chắn đồng bộ giữa cách chỉ dùng bộ nhớ chia sẻ với cách lai (các bước liên warp qua shared memory, `5` bước cuối qua warp shuffle).
   - Viết `#[test]` và `fn main()` xác minh `warp_reduce` tính chính xác tổng `1..=32` bằng `528.0` và trên khối `256` luồng cách lai giảm từ `8` rào chắn xuống còn `3` rào chắn.

3. **Bài tập 3 (Nâng cao — Bộ Hoạch định Nhân GEMM Tích hợp Kiểm chứng Xung đột Ngân hàng & Chiếm dụng SM)**:
   Sử dụng trực tiếp các kiểu và hàm công khai của crate `ch81` (`LaunchConfig`, `bank_analysis`, `tile_column_access`, `padded_tile_column_access`, `tiled_gemm`, `occupancy`, `THREADS_PER_WARP`):
   - Định nghĩa `pub struct GemmKernelPlan { pub launch: LaunchConfig, pub bank_conflict_degree: usize, pub padded_conflict_degree: usize, pub needs_padding: bool, pub padded_shared_bytes: usize, pub arithmetic_intensity: f64, pub occupancy: Occupancy }`.
   - Cài đặt hàm `pub fn plan_tiled_gemm(n: usize, tile: usize, regs_per_thread: usize) -> GemmKernelPlan` thực hiện:
     1. Khởi tạo `t = tile.clamp(1, 32)` (`threads_per_block = t * t`, bảo đảm `<= 1024` luồng/khối) và tính `launch = LaunchConfig::for_n_items(n * n, threads_per_block)`.
     2. Phân tích xung đột cột cho lát `t × t` chưa đệm qua `bank_analysis(&tile_column_access(t))` và bản đã đệm `+1` qua `bank_analysis(&padded_tile_column_access(t))`. Đặt `needs_padding = unpadded.has_conflict`.
     3. Tính dung lượng bộ nhớ chia sẻ cho cả hai lát `A` và `B` (`f32` = `4` byte): `stride = if needs_padding { t + 1 } else { t }`, suy ra `padded_shared_bytes = 2 * t * stride * 4`.
     4. Gọi `tiled_gemm(n, t).arithmetic_intensity` và `occupancy(threads_per_block, regs_per_thread, padded_shared_bytes)` để hoàn thiện bản kế hoạch.
   - Viết `#[test]` và `fn main()` kiểm chứng hai cấu hình `n = 1024`: (a) `tile = 32, regs = 32` cho `bank_conflict_degree = 32`, `padded_conflict_degree = 1`, `padded_shared_bytes = 8_448`, `arithmetic_intensity = 4.0`, `occupancy.ratio = 1.0`; (b) `tile = 16, regs = 128` bị chặn bởi `"thanh ghi"` với `occupancy.ratio = 0.25`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Cách ngây thơ dùng `atomicAdd` trên bộ nhớ toàn cục bị tuần tự hóa nặng khi dữ liệu lệch (nhiều phần tử rơi vào cùng một thùng trong cùng một warp `32` luồng). Cách chuẩn chia dữ liệu thành các mảng con lớn (`elements_per_block`), tạo `local = vec![0u32; self.num_bins]` mô phỏng bộ nhớ chia sẻ của mỗi khối, cộng dồn toàn bộ trên `local`, rồi chỉ cộng những thùng có `*v > 0` lên `total` toàn cục — giảm số phép nguyên tử từ `data.len()` xuống tối đa `num_blocks * num_bins`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::collections::HashMap;

pub struct HistogramSim {
    pub num_bins: usize,
    /// Mỗi khối xử lý bao nhiêu phần tử (vòng lặp sải lưới khi lớn hơn số luồng).
    pub elements_per_block: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct HistogramResult {
    pub counts: Vec<u32>,
    /// Số phép nguyên tử trên bộ nhớ TOÀN CỤC — chỉ số hiệu năng chính.
    pub global_atomics: u64,
    /// Số lần nhiều luồng trong cùng warp đụng cùng một thùng toàn cục.
    pub atomic_conflicts: u64,
}

impl HistogramSim {
    /// Cách ngây thơ: mọi luồng nguyên tử thẳng lên bộ nhớ TOÀN CỤC.
    pub fn global(&self, data: &[u32]) -> HistogramResult {
        let mut counts = vec![0u32; self.num_bins];
        let mut conflicts = 0u64;
        for warp in data.chunks(32) {
            let mut in_warp: HashMap<usize, u64> = HashMap::new();
            for &x in warp {
                let bin = (x as usize) % self.num_bins;
                *in_warp.entry(bin).or_insert(0) += 1;
                counts[bin] += 1;
            }
            // Nhiều luồng cùng thùng trong một warp = tuần tự hóa
            conflicts += in_warp.values().map(|&n| n - 1).sum::<u64>();
        }
        HistogramResult {
            counts,
            global_atomics: data.len() as u64,
            atomic_conflicts: conflicts,
        }
    }

    /// Cách chuẩn: histogram riêng cho mỗi khối trong bộ nhớ chia sẻ,
    /// rồi mỗi khối cộng phần của mình vào bản toàn cục một lần.
    pub fn per_block(&self, data: &[u32]) -> HistogramResult {
        let mut total = vec![0u32; self.num_bins];
        let mut global_atomics = 0u64;
        for chunk in data.chunks(self.elements_per_block.max(1)) {
            let mut local = vec![0u32; self.num_bins]; // bộ nhớ chia sẻ
            for &x in chunk {
                local[(x as usize) % self.num_bins] += 1;
            }
            // Tối đa num_bins phép nguyên tử toàn cục cho CẢ khối
            for (i, v) in local.iter().enumerate() {
                if *v > 0 {
                    total[i] += v;
                    global_atomics += 1;
                }
            }
        }
        HistogramResult {
            counts: total,
            global_atomics,
            atomic_conflicts: 0,
        }
    }
}

#[test]
fn exercise_1_per_block_histogram_slashes_global_atomics() {
    let sim = HistogramSim {
        num_bins: 64,
        elements_per_block: 4_096,
    };
    // Dữ liệu lệch nặng vào 8 thùng đầu để tạo xung đột warp
    let data: Vec<u32> = (0..65_536u32).map(|i| i % 8).collect();
    let g = sim.global(&data);
    let b = sim.per_block(&data);
    assert_eq!(g.counts, b.counts, "hai cách phải cho kết quả giống hệt");
    assert_eq!(g.global_atomics, 65_536);
    assert!(g.atomic_conflicts > 40_000);
    assert_eq!(b.global_atomics, 16 * 8); // 16 khối × 8 thùng có dữ liệu
    assert_eq!(b.atomic_conflicts, 0);
}

fn main() {
    let sim = HistogramSim {
        num_bins: 64,
        elements_per_block: 4_096,
    };
    let data: Vec<u32> = (0..65_536u32).map(|i| i % 16).collect();
    let g = sim.global(&data);
    let b = sim.per_block(&data);
    assert_eq!(g.counts, b.counts);
    println!(
        "Bài tập 1 OK: global_atomics {} -> {}, xung đột {} -> {}",
        g.global_atomics, b.global_atomics, g.atomic_conflicts, b.atomic_conflicts
    );
}
```

Với `1` triệu phần tử và `256` thùng: cách toàn cục phát ra `1` triệu phép nguyên tử **toàn cục**. Cách theo khối chỉ thực sự bùng nổ hiệu năng khi mỗi khối xử lý **nhiều** phần tử qua vòng lặp sải lưới (*grid-stride loop*): nếu có `64` khối và mỗi khối gom `~16.000` phần tử vào bộ nhớ chia sẻ rồi mới cộng dồn ra VRAM, tổng số phép nguyên tử toàn cục tối đa giảm xuống `64 × 256 = 16.384` (ít hơn khoảng `60` lần), thường cho tốc độ thực tế nhanh hơn `5–10` lần.
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `std::array::from_fn` để tạo bản sao dịch xuống `delta` vị trí (`lane + delta` nếu `< 32`, ngược lại giữ `lane`). Trong `warp_reduce`, lặp `delta` qua `[16, 8, 4, 2, 1]` và cộng `received` vào `v` để kết quả cuối cùng hội tụ tại `v[0]`. Trong `compare_reduction_styles(threads)`, tổng số bước là $\lceil \log_2(\max(\text{threads}, 1)) \rceil$; có tối đa `shuffle = steps.min(5)` bước thực hiện bằng thanh ghi nội warp không cần rào chắn, phần còn lại `shared = steps - shuffle` vẫn đi qua bộ nhớ chia sẻ.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
/// Mô phỏng __shfl_down_sync: luồng `lane` nhận giá trị của luồng `lane + delta`
/// (luồng nào vượt ra ngoài warp thì giữ giá trị của chính nó).
pub fn shfl_down(warp_values: &[f32; 32], delta: usize) -> [f32; 32] {
    std::array::from_fn(|lane| warp_values[if lane + delta < 32 { lane + delta } else { lane }])
}

/// Rút gọn cả warp trong 5 bước. Kết quả nằm ở luồng 0.
/// KHÔNG dùng bộ nhớ chia sẻ, KHÔNG cần __syncthreads().
pub fn warp_reduce(mut v: [f32; 32]) -> f32 {
    for delta in [16, 8, 4, 2, 1] {
        let received = shfl_down(&v, delta);
        for (x, r) in v.iter_mut().zip(received) {
            *x += r;
        }
    }
    v[0]
}

#[derive(Debug, PartialEq, Eq)]
pub struct ReductionComparison {
    /// Chỉ dùng bộ nhớ chia sẻ: số bước = số rào chắn.
    pub shared_only_steps: usize,
    pub shared_only_barriers: usize,
    /// Cách lai: các bước giữa các warp qua bộ nhớ chia sẻ, 5 bước cuối
    /// (trong phạm vi một warp) bằng trao đổi thanh ghi.
    pub hybrid_shared_steps: usize,
    pub hybrid_shuffle_steps: usize,
    pub hybrid_barriers: usize,
}

pub fn compare_reduction_styles(threads: usize) -> ReductionComparison {
    let steps = (threads.max(1) as f64).log2().ceil() as usize;
    let shuffle = steps.min(5);
    let shared = steps - shuffle;
    ReductionComparison {
        shared_only_steps: steps,
        shared_only_barriers: steps,
        hybrid_shared_steps: shared,
        hybrid_shuffle_steps: shuffle,
        // Trao đổi trong warp KHÔNG cần rào chắn — đó là cái lợi chính
        hybrid_barriers: shared,
    }
}

#[test]
fn exercise_2_warp_shuffle_eliminates_final_five_barriers() {
    let input: [f32; 32] = std::array::from_fn(|i| (i + 1) as f32);
    assert!((warp_reduce(input) - 528.0).abs() < 1e-5);

    let cmp = compare_reduction_styles(256);
    assert_eq!(cmp.shared_only_steps, 8);
    assert_eq!(cmp.shared_only_barriers, 8);
    assert_eq!(cmp.hybrid_shared_steps, 3);
    assert_eq!(cmp.hybrid_shuffle_steps, 5);
    assert_eq!(cmp.hybrid_barriers, 3);
}

fn main() {
    let input: [f32; 32] = std::array::from_fn(|i| (i + 1) as f32);
    let total = warp_reduce(input);
    let cmp = compare_reduction_styles(256);
    assert!((total - 528.0).abs() < 1e-5);
    assert_eq!(cmp.hybrid_barriers, 3);
    println!(
        "Bài tập 2 OK: warp_reduce = {total}, rào chắn khối 256 luồng giảm từ {} -> {}",
        cmp.shared_only_barriers, cmp.hybrid_barriers
    );
}
```

Với khối `256` luồng: cách chỉ qua bộ nhớ chia sẻ cần `8` bước và `8` rào chắn `__syncthreads()`. Cách lai — `3` bước qua bộ nhớ chia sẻ để gom `8` warp về `1` warp rồi chạy `5` bước trao đổi thanh ghi — chỉ cần **`3` rào chắn** (giảm `62,5%` lượt đồng bộ toàn khối). Trên các nhân bị chặn bởi rút gọn như Softmax hay LayerNorm, tối ưu này thường cải thiện tốc độ `20–30%`.
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Kẹp kích thước lát bằng `let t = tile.clamp(1, THREADS_PER_WARP);` để số luồng mỗi khối `t * t` không vượt quá `1.024`. Gọi `bank_analysis(&tile_column_access(t))` để phát hiện `needs_padding` và `bank_analysis(&padded_tile_column_access(t))` để kiểm chứng xung đột sau khi đệm `+1`. Với hai lát `A` và `B` kiểu `f32` (`4` byte), tổng bộ nhớ chia sẻ cần cấp phát là `2 * t * (if needs_padding { t + 1 } else { t }) * 4`, sau đó truyền trực tiếp vào `occupancy(threads_per_block, regs_per_thread, padded_shared_bytes)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, PartialEq)]
pub struct GemmKernelPlan {
    pub launch: LaunchConfig,
    pub bank_conflict_degree: usize,
    pub padded_conflict_degree: usize,
    pub needs_padding: bool,
    pub padded_shared_bytes: usize,
    pub arithmetic_intensity: f64,
    pub occupancy: Occupancy,
}

pub fn plan_tiled_gemm(n: usize, tile: usize, regs_per_thread: usize) -> GemmKernelPlan {
    let t = tile.clamp(1, THREADS_PER_WARP);
    let threads_per_block = t * t;
    let launch = LaunchConfig::for_n_items(n.saturating_mul(n), threads_per_block);

    let unpadded_bank = bank_analysis(&tile_column_access(t));
    let padded_bank = bank_analysis(&padded_tile_column_access(t));
    let needs_padding = unpadded_bank.has_conflict;

    let stride = if needs_padding { t + 1 } else { t };
    let padded_shared_bytes = 2 * t * stride * 4;
    let gemm = tiled_gemm(n, t);
    let occ = occupancy(threads_per_block, regs_per_thread, padded_shared_bytes);

    GemmKernelPlan {
        launch,
        bank_conflict_degree: unpadded_bank.conflict_degree,
        padded_conflict_degree: padded_bank.conflict_degree,
        needs_padding,
        padded_shared_bytes,
        arithmetic_intensity: gemm.arithmetic_intensity,
        occupancy: occ,
    }
}

#[test]
fn exercise_3_gemm_plan_detects_bank_conflicts_and_occupancy_limits() {
    let p32 = plan_tiled_gemm(1_024, 32, 32);
    assert_eq!(p32.launch.num_blocks, 1_024);
    assert_eq!(p32.launch.wasted_per_block(), 0);
    assert_eq!(p32.bank_conflict_degree, 32);
    assert_eq!(p32.padded_conflict_degree, 1);
    assert!(p32.needs_padding);
    assert_eq!(p32.padded_shared_bytes, 8_448);
    assert!((p32.arithmetic_intensity - 4.0).abs() < 1e-9);
    assert!((p32.occupancy.ratio - 1.0).abs() < 1e-9);

    let p16_heavy = plan_tiled_gemm(1_024, 16, 128);
    assert_eq!(p16_heavy.bank_conflict_degree, 16);
    assert_eq!(p16_heavy.padded_conflict_degree, 1);
    assert_eq!(p16_heavy.occupancy.blocked_by, "thanh ghi");
    assert!((p16_heavy.occupancy.ratio - 0.25).abs() < 1e-9);
}

fn main() {
    let plan = plan_tiled_gemm(1_024, 32, 32);
    assert_eq!(plan.padded_conflict_degree, 1);
    assert!((plan.occupancy.ratio - 1.0).abs() < 1e-9);
    println!(
        "Bài tập 3 OK: khối={}, xung đột {}->{}, shared={}B, cường độ={:.2}, chiếm dụng={:.0}%",
        plan.launch.num_blocks,
        plan.bank_conflict_degree,
        plan.padded_conflict_degree,
        plan.padded_shared_bytes,
        plan.arithmetic_intensity,
        plan.occupancy.ratio * 100.0
    );
}
```
</details>

---

*Tới đây bạn đã nắm trọn mô hình thực thi phần cứng từ FPGA ([Chương 79](./chuong_79.md)), CPU sâu ([Chương 80](./chuong_80.md)) tới GPU SIMT. Ở [Chương 82](./chuong_82.md), ta chuyển sang Chủ đề Tài chính định lượng (OpenAlgo I) để áp dụng tư duy tất định của Rust vào dữ liệu nến, chỉ báo kỹ thuật và phòng chống bẫy nhìn trộm tương lai. Quay lại [Mục lục](./SUMMARY.md).*

---

## Tài liệu gốc & Đọc thêm

1. Ulrich Drepper — *What Every Programmer Should Know About Memory* (Red Hat, 2007): Cache lines, Prefetching, False Sharing & AoS vs SoA.
2. David B. Kirk & Wen-mei W. Hwu — *Programming Massively Parallel Processors (PMPP)*, 4th ed. (Morgan Kaufmann, 2022): SIMT Warps, Coalesced Access & Shared Memory Bank Conflicts.
3. Agner Fog — *Optimizing Subroutines in Assembly Language & Microarchitecture* & *LeetCPU / LeetGPU Public Challenge Taxonomies*.
