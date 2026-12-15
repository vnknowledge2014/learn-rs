# Chương 80: Hiệu năng CPU sâu — Cache, Dự đoán rẽ nhánh, ILP & SIMD (LeetCPU)

> **Phạm vi thực thi (Clean-Room vs Hardware):** Crate chính `code/ch80` cung cấp mô phỏng tập hợp dòng cache `CacheSim`, bộ dự đoán rẽ nhánh và phân tích phụ thuộc ILP chạy tất định; phần thực thi lệnh phần cứng thật (`std::arch` NEON/AVX2, tách rẽ nhánh và benchmark `Instant::now`) nằm tại companion crate `code/ch80_simd_bench`.

## Giới thiệu & Mục tiêu học tập

Hầu hết các giáo trình thuật toán nhập môn đều dạy rằng hiệu năng chương trình chỉ phụ thuộc vào độ phức tạp tiệm cận Big-O (đã trực quan hóa ở [Chương 25](./chuong_25.md)): thuật toán $O(n)$ luôn thắng $O(n \log n)$, và hai vòng lặp cùng chạm $n^2$ phần tử với số phép cộng giống hệt nhau sẽ chạy nhanh ngang nhau. Trên một mô hình máy Turing trừu tượng, nhận định đó có vẻ hợp lý. Thế nhưng khi chạy trên silicon thật — từ lõi Apple Silicon M-series trên laptop đến máy chủ AMD EPYC hoặc Intel Xeon trong trung tâm dữ liệu — **bộ xử lý hiện đại không phải là máy tính tuần tự chi phí đồng nhất**. Hai đoạn mã cùng độ phức tạp $O(n^2)$ hoặc thậm chí một thuật toán có *nhiều phép tính hơn* vẫn có thể nhanh hơn đối thủ từ **5 đến 30 lần** chỉ vì cách nó sắp xếp dữ liệu trong bộ nhớ, tránh làm nghẽn đường ống lệnh, và tận dụng các đơn vị tính toán song song bên trong mỗi lõi CPU.

Để cảm nhận rõ hố sâu giữa lý thuyết Big-O và thực tế phần cứng, hãy nhìn vào ba hiện tượng kinh điển trong kỹ nghệ hiệu năng thấp tầng:

1. **Bức tường bộ nhớ (*Memory Wall*) & Cú sốc `1 : 75`**: Trên một lõi CPU xung nhịp khoảng 3–4 GHz, truy cập một thanh ghi tốn `1` chu kỳ, chạm **Cache L1** tốn khoảng `4` chu kỳ, nhưng nếu dữ liệu bị trượt (*cache miss*) phải đi xuống **RAM** (DRAM), bộ xử lý phải ngồi chờ khoảng **`300` chu kỳ** — chậm hơn L1 tới **`75` lần**! Vì một lõi siêu vô hướng (*superscalar*) hiện đại có thể phát hành 4–6 lệnh mỗi chu kỳ, **trong thời gian CPU ngồi chờ một lần nạp dữ liệu từ RAM, nó đã có thể thực hiện hơn `1.000` phép cộng trên thanh ghi**. Kết quả là với phần lớn khối lượng công việc dữ liệu lớn (từ bộ lọc gói tin ở [Chương 74](./chuong_74.md) đến động cơ cột ở [Chương 58](./chuong_58.md)), nút thắt cổ chai không nằm ở ALU (bộ tính toán số học), mà nằm ở việc dữ liệu có nằm sẵn trong `64` byte dòng cache hay không. Trong crate mô phỏng của chương này, cùng quét `65.536` phần tử `f64` của ma trận `256 × 256` (`512 KB`), duyệt theo hàng chỉ tốn `8.192` lần trượt (`2.686.976` chu kỳ), còn duyệt theo cột tốn trọn vẹn `65.536` lần trượt (`19.660.800` chu kỳ) — **chậm hơn `7,3` lần dù số phép đọc hoàn toàn bằng nhau**!
2. **Nghịch lý sắp xếp mảng trước khi lọc & Chi phí xả đường ống `18` chu kỳ**: Một trong những câu hỏi nổi tiếng nhất lịch sử kỹ thuật phần mềm (*"Why is processing a sorted array faster than processing an unsorted array?"*) minh họa trực tiếp mặt tối của thực thi suy đoán (*speculative execution*). Khi gặp câu lệnh `if x >= 128`, đường ống lệnh sâu `15–20` tầng của CPU không thể dừng lại chờ phép so sánh hoàn tất rồi mới nạp lệnh kế tiếp; nó bắt buộc phải **đoán trước** hướng rẽ. Trên mảng ngẫu nhiên `100.000` phần tử phân bố đều quanh ngưỡng, bộ dự đoán đoán sai `50.102` lần (`50,1%`), mỗi lần đoán sai xả sạch đường ống mất trắng `18` chu kỳ — đốt mất **`901.836` chu kỳ**. Chỉ cần sắp xếp mảng trước (dù tốn thêm công đoạn tiền xử lý) hoặc chuyển sang mã **không rẽ nhánh (*branchless*)**, số lần đoán sai rơi xuống `2` (`36` chu kỳ) hoặc `0` (`0` chu kỳ).
3. **Chuỗi phụ thuộc ngầm khóa chặt năng lực SIMD & ILP của LLVM**: Bạn mua một CPU hỗ trợ AVX2 (chạy `4` phép `f64` hoặc `8` phép `f32` trên một lệnh vector) và viết `acc += x` cho mảng một triệu phần tử `f64`. Tuy nhiên, vì phép cộng dấu phẩy động IEEE 754 (đã giải phẫu ở [Chương 03](./chuong_03.md)) **không có tính kết hợp**, trình biên dịch `rustc`/LLVM bị cấm tự ý đổi thứ tự cộng `(a + b) + c` thành `(a + c) + (b + d)` nếu không có chỉ thị nới lỏng. Kết quả là CPU mạnh tới đâu cũng bị trói vào **một chuỗi phụ thuộc dữ liệu duy nhất**, ép thông lượng xuống chỉ còn một phần tử mỗi độ trễ phép cộng (`~4` chu kỳ/`f64`), bỏ phí tới 75–87% phần cứng tính toán đang rảnh rỗi ngay bên cạnh.

Chương này lấy cảm hứng trực tiếp từ bộ bài tập luyện hiệu năng vi kiến trúc **[LeetCPU](https://www.leetcpu.com/)** (nền tảng chấm bài dựa trên trình mô phỏng **ChampSim** chính xác theo chu kỳ, đo chỉ số **IPC** — *Instructions Per Cycle*, **MPKI** — *Misses Per Kilo-Instructions* và tỉ lệ đoán sai nhánh). Nếu [Chương 79](./chuong_79.md) đưa chúng ta xuống thiết kế mạch logic không gian trên FPGA để vượt qua giới hạn bus PCIe, thì Chương 80 lật mặt cắt X-quang của **chính con chip CPU đa dụng** trước khi [Chương 81](./chuong_81.md) chuyển sang kiến trúc SIMT hàng nghìn luồng của GPU.

> **Phạm vi mô hình của crate `ch80` ([code/ch80/src/main.rs](./code/ch80/src/main.rs))**: Thay vì phụ thuộc vào biến động nhiễu hệ điều hành hay đòi hỏi công cụ vết Intel PIN/ChampSim ngoài, crate `ch80` cài đặt hoàn toàn bằng **Rust 2024 thuần `std`** (`0` crate phụ thuộc ngoài, không dùng `#![allow(dead_code)]`, kèm **`32` bài kiểm thử đơn vị tất định**) các bộ mô phỏng vi kiến trúc minh bạch: phân cấp bộ nhớ `MemoryTier`, bộ mô phỏng cache tập hợp liên kết `CacheSim`, bộ dự đoán rẽ nhánh 2-bit bão hòa `BranchPredictor`, mô hình phân tích đường tới hạn `IlpAnalysis`, và bộ phân tích phần dư vector `SimdAnalysis`. Toàn bộ kết quả đếm chu kỳ đều tái lập chính xác `100%` ở mọi lần chạy.

Kiến thức trong chương kế thừa nền tảng biểu diễn số học & IEEE 754 ở [Chương 01](./chuong_01.md) và [Chương 03](./chuong_03.md), cấp phát Stack/Heap & căn chỉnh cấu trúc ở [Chương 05](./chuong_05.md) và [Chương 09](./chuong_09.md), lưu trữ vùng nhớ liền kề `Vec<T>` / lát cắt ở [Chương 26](./chuong_26.md), bộ nhớ ảo & chuyển ngữ cảnh hệ điều hành ở [Chương 64](./chuong_64.md), cùng các kỹ thuật tránh chia sẻ giả và bố cục cột *SoA* trong HFT ở [Chương 74](./chuong_74.md); đồng thời nối tiếp sang lập trình GPU tại [Chương 81](./chuong_81.md) và hệ thống tích hợp tại [Chương 85](./chuong_85.md) (tra cứu thuật ngữ tại [GLOSSARY.md](./GLOSSARY.md)).

Mục tiêu học tập:
- Phân tích chênh lệch độ trễ giữa thanh ghi, cache L1 đến L3 và RAM theo chu kỳ CPU.
- Thiết kế bộ mô phỏng cache tập hợp liên kết LRU để phân biệt trượt bắt buộc, dung lượng và xung đột.
- Áp dụng duyệt theo hàng và chia khối ma trận để tối đa hóa tái sử dụng dòng cache 64 byte.
- Giải thích bộ dự đoán rẽ nhánh bão hòa hai bit và thời điểm mã không rẽ nhánh đạt ưu thế.
- Phá vỡ chuỗi phụ thuộc dữ liệu bằng nhiều bộ tích lũy để khai thác song song mức lệnh trên phần cứng.
- Viết vòng lặp thân thiện vector hóa SIMD kèm xử lý phần dư và bảo vệ benchmark bằng black_box.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Nếu muốn ghi nhớ toàn bộ cơ chế vi kiến trúc CPU mà không cần học thuộc hàng trăm trang tài liệu phần cứng Intel/ARM, hãy hình dung CPU là một **nhà xưởng chế tác dữ liệu siêu tốc**, nơi mỗi tầng kỹ thuật trong `ch80` tương ứng với một tình huống vật lý cụ thể ngoài đời thực:

```text
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG ĐỜI SỐNG: 5 CƠ CHẾ HIỆU NĂNG CPU BÊN TRONG MỘT NHÀ XƯỞNG SIÊU TỐC            │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                │
│  [1] PHÂN CẤP BỘ NHỚ = TỪ BÀN TAY TỚI THƯ VIỆN THÀNH PHỐ (TỈ LỆ L1 : RAM = 1 : 75)             │
│      • Thanh ghi (1 chu kỳ)   : Đồ nghề cầm sẵn trên hai bàn tay (~vài trăm byte).             │
│      • Cache L1 (4 chu kỳ)    : Mặt bàn làm việc ngay trước ngực (32 KB).                      │
│      • Cache L2 (12 chu kỳ)   : Kệ sách sau lưng chỉ cần xoay ghế (256 KB).                    │
│      • Cache L3 (40 chu kỳ)   : Tủ hồ sơ chung ở phòng bên cạnh (16 MB).                       │
│      • RAM (300 chu kỳ)       : Đi bộ ra THƯ VIỆN THÀNH PHỐ (32 GB) — chậm gấp 75 lần L1!      │
│      • SSD NVMe (200.000 ck)  : Gửi thư yêu cầu tới kho ngoại ô.                               │
│                                                                                                │
│  [2] DÒNG CACHE 64 BYTE = MỘT VỈ TRỨNG 8 QUẢ (f64) & BÃI ĐỖ XE CHIA KHU (SET-ASSOCIATIVE)      │
│      • Không bao giờ được mua lẻ 1 quả trứng (8 byte): mỗi lần đi RAM, phải xách cả VỈ 8 QUẢ!  │
│      • Duyệt theo HÀNG: ăn hết 8 quả trong vỉ rồi mới đi xách vỉ mới → 1 lần trượt / 8 ô.      │
│      • Duyệt theo CỘT : bóc ĐÚNG 1 quả rồi ném 7 quả còn lại (phí 87,5%) → trượt MỖI ô!        │
│      • Xung đột tập hợp: Bãi xe có 64 khu, mỗi khu chỉ có 8 chỗ. Nếu mọi xe đều mang biển số   │
│        chia hết cho 64 (bước nhảy lũy thừa 2), TẤT CẢ dồn vào Khu 0 rồi đá nhau ra ngoài dù    │
│        63 khu còn lại vẫn bỏ trống hoàn toàn! Giải pháp: đệm +1 ô để đổi bước nhảy!            │
│                                                                                                │
│  [3] DỰ ĐOÁN RẼ NHÁNH = TRẠM THU PHÍ CÓ CỜ HIỆU 2-BIT VS CẦU VƯỢT KHÔNG RẼ NHÁNH               │
│      • Mảng ĐÃ SẮP XẾP: 50.000 xe rẽ trái liên tiếp, rồi 50.000 xe rẽ phải → đoán đúng ~99,9%. │
│      • Mảng NGẪU NHIÊN: trái-phải-phải-trái hỗn loạn → đoán đúng 50%, cứ 2 xe thì 1 xe phải    │
│        phanh gấp và lùi lại dọn sạch cả dây chuyền 18 trạm (`MISPREDICT_PENALTY = 18`).        │
│      • Mã KHÔNG RẼ NHÁNH: xây cầu vượt nối thẳng bằng số học — không có trạm gác để đoán sai!  │
│                                                                                                │
│  [4] ILP (SONG SONG MỨC LỆNH) = 1 ĐẦU BẾP KHUẤY 1 NỒI VS 4 ĐẦU BẾP KHUẤY 4 NỒI ĐỘC LẬP         │
│      • 1 biến tích lũy `s += a[i]`: có thuê 4 đầu bếp cũng phải đứng xếp hàng vì người sau     │
│        chờ người trước khuấy xong mới bỏ tiếp gia vị → thông lượng kẹt ở 1 chuỗi phụ thuộc.    │
│      • 4 biến tích lũy `s0..s3`: 4 đầu bếp khuấy song song 4 nồi nhỏ rồi đổ chung ở bước cuối. │
│                                                                                                │
│  [5] SIMD & PHẦN DƯ = XE BUÝT 8 CHỖ NGỒI (AVX2/AVX-512) VS TAXI CHỞ KHÁCH LẺ                   │
│      • Chở 1.024 người bằng xe buýt 8 chỗ → đúng 128 chuyến đầy, tăng tốc gần 8,00×.           │
│      • Chở 1.001 người → 125 chuyến xe buýt + 1 chuyến taxi chở 1 người lẻ (phần dư).          │
│      • Chở đúng 7 người → xe buýt 8 chỗ không chạy nổi đủ tải, cả 7 người đi lẻ → tăng tốc 1×! │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Năm hình ảnh trên hé lộ một sự thật then chốt: **tối ưu CPU sâu không phải là viết những dòng Rust kỳ quặc khó đọc, mà là thiết kế luồng dữ liệu khớp với vật lý phần cứng**. Khi bạn chọn `Vec<T>` thay vì danh sách liên kết, duyệt theo hàng thay vì cột, đệm thêm một phần tử để né bước nhảy lũy thừa 2, tách 4 biến tích lũy cho vòng lặp cộng, hoặc dùng lát cắt `.chunks_exact(8)` + `.remainder()`, bạn đang tự tay dọn sạch những vật cản vô hình để cả bộ nạp trước phần cứng (*hardware prefetcher*), bộ dự đoán nhánh, bộ thực thi ngoài thứ tự và đơn vị vector SIMD cùng chạy ở công suất tối đa.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Phân cấp bộ nhớ, Dòng Cache 64 Byte & Mô hình `CacheSim` Liên kết Tập hợp

Trong mô hình `MemoryTier` của `ch80`, khoảng cách từ thanh ghi tới đĩa cứng trải rộng qua bảy bậc độ lớn, được đo bằng **chu kỳ CPU** thay vì nano-giây để phản ánh trực tiếp số nhịp đồng hồ mà bộ xử lý bị treo nếu thiếu dữ liệu:

| Tầng bộ nhớ (`MemoryTier`) | Độ trễ (`cycles()`) | Tỉ lệ so với L1 | Dung lượng điển hình | Bối cảnh trong lập trình Rust |
|---|---|---|---|---|
| **Thanh ghi (`Register`)** | `1` chu kỳ | `0,25×` | ~`1 KB` / lõi | Biến cục bộ nóng nằm trong thanh ghi CPU, không tốn lệnh đọc RAM. |
| **Cache L1 (`L1`)** | `4` chu kỳ | `1,00×` | `32–64 KB` / lõi | Dữ liệu đang dùng trong vòng lặp nhỏ, mảng `Stack` hoặc khối *tile* vừa khít. |
| **Cache L2 (`L2`)** | `12` chu kỳ | `3,00×` | `256 KB–1 MB` / lõi | Sổ lệnh nông, bộ đệm trung gian, khối dữ liệu lớn hơn L1 nhưng chưa tràn lõi. |
| **Cache L3 (`L3`)** | `40` chu kỳ | `10,00×` | `16–64 MB` dùng chung | Dữ liệu chia sẻ giữa nhiều lõi, bảng tra lớn vượt L2. |
| **RAM (`Ram`)** | `300` chu kỳ | `75,00×` | `8–512 GB` | Trượt toàn bộ L1–L3; một lần chạm RAM đốt bằng `75` lần chạm L1! |
| **SSD NVMe (`SsdNvme`)** | `200.000` chu kỳ | `50.000×` | Tới hàng TB | Đọc ghi tệp không có trong page cache hệ điều hành ([Chương 31](./chuong_31.md)). |
| **Đĩa quay (`SpinningDisk`)** | `20.000.000` chu kỳ | `5.000.000×` | Tới hàng chục TB | Đầu từ cơ học xoay đĩa — chậm hơn L1 năm triệu lần! |

Để rút ngắn khoảng cách `1 : 75` giữa L1 và RAM, phần cứng áp dụng hai nguyên lý bất biến:
- **Đơn vị truyền tải là Dòng Cache `64` byte (`CACHE_LINE_BYTES = 64`)**: CPU không bao giờ nạp lẻ `1` byte hay `8` byte từ RAM. Khi bạn truy cập địa chỉ byte `address`, bộ điều khiển cache cắt địa chỉ xuống ranh giới `64` byte gần nhất (`line = address / 64`) và kéo trọn khối `64` byte đó lên cache. Một số `f64` chiếm `8` byte, nên một dòng cache chứa vừa khít **`8` phần tử `f64`** (hoặc **`16` phần tử `f32`/`i32`**).
- **Cấu trúc Tập hợp Liên kết (*Set-Associative Cache*)**: Nếu một cache L1 dung lượng `32 KB` (`512` dòng) cho phép *bất kỳ* địa chỉ nào nằm ở *bất kỳ* khe nào (*fully associative*), mạch phần cứng sẽ phải so sánh song song `512` thẻ địa chỉ trong `4` chu kỳ — bất khả thi về điện năng và diện tích silicon. Ngược lại, nếu mỗi địa chỉ chỉ có duy nhất `1` khe (*direct-mapped*), hai biến hay dùng chung một vị trí sẽ đá nhau liên tục. Vì vậy phần cứng thực tế chọn giải pháp cân bằng **N-đường liên kết tập hợp (*N-way set-associative*)**, thường là **`8`-way** cho L1 `32 KB`:

$$\text{num\_lines} = \frac{32.768}{64} = 512 \text{ dòng}, \qquad \text{num\_sets} = \frac{512}{8} = 64 \text{ tập hợp}$$

$$\text{line} = \left\lfloor \frac{\text{address}}{64} \right\rfloor, \qquad \text{set\_index} = \text{line} \bmod \text{num\_sets}, \qquad \text{tag} = \text{line}$$

Cấu trúc này chia mọi lần trượt cache (`miss_count`) thành **ba loại (3C)** — trong đó `CacheSim` nhóm rõ ràng thành `compulsory_miss` và `capacity_miss` (bao gồm cả xung đột tập hợp):
1. **Trượt bắt buộc (*Compulsory / Cold Miss*)**: Lần đầu tiên trong lịch sử chương trình chạm tới dòng cache `tag` đó (`self.seen.insert(tag)` trả `true`). Không thuật toán nào đọc dữ liệu mới mà tránh được loại trượt này — cách giảm duy nhất là **nén dữ liệu nhỏ lại** (dùng `f32` thay `f64` giảm một nửa số dòng, xem test `smaller_elements_pack_more_per_line`) hoặc **tận dụng tối đa cả 64 byte** sau khi đã nạp!
2. **Trượt dung lượng (*Capacity Miss*)**: Tập dữ liệu làm việc (*working set*) lớn hơn tổng dung lượng cache (`size_bytes`), nên dòng cũ bị thuật toán **LRU (*Least Recently Used*)** đẩy ra ngoài trước khi được dùng lại. Cách chữa: **chia khối (*tiling / blocking*)**.
3. **Trượt xung đột (*Conflict Miss*)**: Tổng dữ liệu rất nhỏ — thậm chí thừa chỗ trong cache `32 KB` — nhưng vì bước nhảy địa chỉ là **bội số của `num_sets * 64 = 64 * 64 = 4.096` byte** (tức ma trận có số cột `512` phần tử `f64` hoặc `1.024` phần tử `f32`), tất cả các phần tử trên cùng một cột đều cho cùng giá trị `line % 64 == 0`! Sau đúng `8` lần chạm, tập hợp `0` đầy cả `8` đường; lần chạm thứ `9` lập tức đá đường lâu nhất ra dù **`63` tập hợp còn lại đang hoàn toàn trống rỗng**! Cách chữa kinh điển: **đệm `+1` phần tử ở cuối mỗi hàng** (biến bước nhảy `4.096` byte thành `4.104` byte hoặc `4.160` byte) để các hàng xoay vòng qua mọi tập hợp!

```text
DẤU VẾT BỘ NHỚ AQUASCOPE & MÔ PHỎNG TẬP HỢP LIÊN KẾT `CacheSim` (`32 KB`, `8-way` → `64` sets)
──────────────────────────────────────────────────────────────────────────────────────────────────

  [A] BỐ CỤC BỘ NHỚ RUST: `Vec<f64>` LIỀN KỀ VS `Vec<Box<Node>>` RƯỢT CON TRỎ (POINTER CHASING)
  ───────────────────────────────────────────────────────────────────────────────────────────────
  (1) `Vec<f64>` (Thân thiện Cache + Prefetcher):
      Stack: [ ptr | len=8 | cap=8 ] ──► Heap (1 khối liền 64 byte = ĐÚNG 1 DÒNG CACHE!):
             ┌──────┬──────┬──────┬──────┬──────┬──────┬──────┬──────┐
             │ [0]  │ [1]  │ [2]  │ [3]  │ [4]  │ [5]  │ [6]  │ [7]  │  → 1 miss (300 ck) + 7 hits (28 ck)
             └──────┴──────┴──────┴──────┴──────┴──────┴──────┴──────┘    = 328 chu kỳ cho 8 phần tử!

  (2) `Vec<Box<Node>>` / Danh sách liên kết (Phá nát cục bộ không gian):
      Stack: [ ptr | len=8 | cap=8 ] ──► Heap [ *p0 | *p1 | *p2 | ... ]
                                                 │     │     └──────────► 0x9F200: [Node2 | ... 48B rác]
                                                 │     └────────────────► 0x4A180: [Node1 | ... 48B rác]
                                                 └──────────────────────► 0x10440: [Node0 | ... 48B rác]
      → Mỗi lần theo con trỏ nhảy sang một dòng cache ngẫu nhiên khác: 8 × 300 = 2.400 chu kỳ (chậm 7,3×)!

  [B] DẤU VẾT TẬP HỢP LIÊN KẾT TRONG `CacheSim` — BẪY XUNG ĐỘT BƯỚC NHẢY `4.096` BYTE
  ───────────────────────────────────────────────────────────────────────────────────────────────
  Cấu hình: `CacheSim::new(32 * 1024, 8)` → `num_lines = 512`, `num_sets = 64`, mỗi set tối đa `8` way.

  Bước | Địa chỉ byte | `line = addr/64` | `set = line % 64` | Trạng thái Set #0 (max 8 ways)       | Kết quả
  ─────┼──────────────┼──────────────────┼───────────────────┼──────────────────────────────────────┼───────────────────
   1   | `0`          | `0`              | `0`               | `[(tag=0, t=1)]`                     | MISS (compulsory)
   2   | `4_096`      | `64`             | `0`               | `[(0,1), (64,2)]`                    | MISS (compulsory)
   ... | ...          | ...              | `0`               | `[(0,1), ..., (448,8)]` (ĐẦY 8 WAY!) | MISS (compulsory)
   9   | `32_768`     | `512`            | `0`               | Đá victim `(tag=0, t=1)`, nạp `512`  | MISS (compulsory)
  10   | `0` (đọc lại)| `0`              | `0`               | `tag=0` BỊ ĐÁ DÙ CACHE MỚI DÙNG 9/512| MISS (`capacity`!)
  ─────┴──────────────┴──────────────────┴───────────────────┴──────────────────────────────────────┴───────────────────
  ► Bài học bất biến: Đổi bước nhảy sang `4_160` byte (`+64B` đệm = `+8 f64` hoặc `+1 f64`=`4_104`B):
    `line = 0, 65, 130, ...` → `set = 0, 1, 2, ...` trải đều ra 64 tập hợp → `capacity_miss = 0`!
```

---

### 2. Cục bộ Không gian/Thời gian, Duyệt Ma trận & Chia khối (*Cache Tiling*)

Mảng hai chiều kích thước $n \times n$ trong Rust (`Vec<f64>` phẳng độ dài `n * n`) được lưu theo **thứ tự hàng (*row-major*)**: các phần tử `a[i * n + 0]`, `a[i * n + 1]`, ..., `a[i * n + 7]` nằm liên tiếp nhau trong RAM. Sự sắp xếp vật lý này quyết định hai loại cục bộ nền tảng:

- **Cục bộ không gian (*Spatial Locality*)**: Nếu chương trình chạm ô `(i, j)`, khả năng cao ngay sau đó nó sẽ chạm `(i, j + 1)`. Khi chạy `row_major_scan(&mut cache, 256, 8)` trên ma trận `256 × 256` `f64` (`512 KB`), `j` nằm ở vòng lặp trong cùng. Lần chạm `j = 0` chịu `1` lần trượt nạp trọn dòng `64` byte, sau đó `7` lần đọc `j = 1..=7` đều **trúng L1 (`4` chu kỳ)**. Trên toàn bộ ma trận, số lần trượt đúng bằng tổng số dòng cache: $(256 \times 256) / 8 = 8.192$ lần trượt (`hit_ratio = 87,5%`, tổng cộng `2.686.976` chu kỳ).
- Ngược lại, khi chạy `col_major_scan(&mut cache, 256, 8)`, vòng lặp ngoài chạy theo cột `j` và vòng lặp trong chạy theo hàng `i`. Hai lần đọc liên tiếp `(i * 256 + j) * 8` và `((i + 1) * 256 + j) * 8` nhảy cách nhau `256 * 8 = 2.048` byte — tức `32` dòng cache! Vì tổng kích thước ma trận là `512 KB` (lớn gấp `16` lần L1 `32 KB`), trước khi vòng lặp `i` quay lại phần đầu của cột `j + 1`, mọi dòng cache nạp cho các phần tử hàng xóm ở lần quét trước đã bị đẩy sạch khỏi L1. Kết quả: **mọi lần đọc trong số `65.536` lần đều trượt (`hit_ratio = 0%`, `65.536` lần trượt, `19.660.800` chu kỳ — chậm hơn `7,3` lần!)**. Và không chỉ vậy, bước nhảy `2.048` byte cũng khiến các hàng cách `16` bước lại đụng vào đúng một tập hợp cache!

Bài toán **nhân ma trận (`C = A × B`)** đẩy mâu thuẫn cục bộ lên đỉnh điểm, kết hợp cả **cục bộ không gian** lẫn **cục bộ thời gian (*Temporal Locality*)** — khả năng tái sử dụng cùng một ô nhớ nhiều lần trong khoảng thời gian ngắn:

1. **Cách ngây thơ (`matmul_naive`, vòng lặp `i-j-k`)**: Để tính một phần tử `C[i][j]`, vòng lặp trong `k` đọc hàng `i` của `A` (theo hàng — thân thiện cache) nhưng đồng thời quét **cột `j` của `B`** (nhảy bước `n` phần tử — trượt liên miên!). Khi $n$ lớn hơn ngưỡng vừa L1 (như $n = 96$, mỗi ma trận `96 × 96 × 8 = 73.728` byte $> 32$ KB L1), toàn bộ ma trận `B` bị quét lại từ đầu cho mỗi hàng `i` của `A`, sinh ra **`111.744` lần trượt** dù số phép nhân-đọc chỉ là $2 \cdot 96^3 = 1.769.472$.
2. **Mẹo hoán vị vòng lặp (`i-k-j`, LeetCPU #14)**: Chỉ cần đảo hai vòng lặp trong để thành `i → k → j`, biến `A[i][k]` thành hằng số bất biến trong thanh ghi ở vòng lặp `j`, trong khi cả `B[k][j]` lẫn `C[i][j]` đều duyệt **theo hàng liên tục**! Không hề thay đổi thuật toán, chỉ đổi thứ tự ba dòng `for`, tốc độ thường tăng ngay lập tức 3–6 lần.
3. **Kỹ thuật chia khối (`blocked_matmul`, LeetCPU #2 / #9 / #11)**: Thay vì chạy hết hàng hoặc cột dài hàng nghìn phần tử, ta chia các ma trận thành những ô vuông con kích thước $B \times B$ sao cho tập dữ liệu nóng (khối con của `A`, `B`, và khối tích lũy của `C`) nằm lọt hoàn toàn trong L1 (`32 KB`):

$$3 \times B^2 \times 8\text{ byte} \le 32.768\text{ byte} \implies B \le \sqrt{\frac{32.768}{24}} \approx 36{,}9 \implies B = 32 \text{ hoặc } 16$$

Khi một khối $B \times B$ của `B` được nạp vào L1, mỗi phần tử của nó được tái sử dụng tới $B$ lần trước khi bị đẩy ra! Số lần trượt cache giảm theo bậc tiệm cận từ $\Theta(n^3)$ xuống còn $\Theta\left(\frac{n^3}{B}\right) = \Theta\left(\frac{n^3}{\sqrt{M}}\right)$ với $M$ là dung lượng cache tính theo phần tử. Kết quả đo đếm thực tế từ `ch80` với $n = 96$:
- `matmul_naive`: **`111.744` lần trượt** (`2.681.856` phép truy cập? Chính xác là `2 * 96^3 = 1.769.472` truy cập!).
- `blocked_matmul` khối `8×8`: **`14.976` lần trượt** (giảm **`87%`**).
- `blocked_matmul` khối `16×16`: **`9.150` lần trượt** (giảm **`92%`**).
- `blocked_matmul` khối `32×32`: **`6.912` lần trượt** (giảm **`94%`** — tức giảm hơn `16` lần số lần đợi RAM mà **số phép nhân và số lần đọc `1.769.472` không đổi lấy một phép**!).

Cùng triết lý tối ưu bố cục cache này áp dụng cho hàng loạt cấu trúc dữ liệu khác trong các bài LeetCPU:
- **AoS → SoA (LeetCPU #8, xem thêm [Chương 74](./chuong_74.md))**: Nếu một struct `Particle` chứa `(x, y, z, vx, vy, vz, mass, tag, id)` nặng `64` byte nhưng vòng lặp vật lý chỉ cập nhật `x += vx`, việc lưu `Vec<Particle>` (AoS) lãng phí `75%` băng thông dòng cache cho các trường không dùng tới. Tách thành `struct Particles { x: Vec<f64>, vx: Vec<f64>, ... }` (SoA) khiến mỗi dòng cache `64` byte chứa đủ `8` tọa độ `x` liên tiếp — sẵn sàng cho cả **prefetcher** lẫn **SIMD**.
- **Bố cục Eytzinger cho tìm kiếm nhị phân (LeetCPU #15)**: Tìm kiếm nhị phân truyền thống trên mảng đã sắp xếp nhảy từ giữa sang 1/4, 1/8... gây trượt cache ở hầu hết các bước đầu tiên. Bố cục **Eytzinger** đánh số mảng theo thứ tự duyệt theo tầng BFS của cây nhị phân (`root` ở chỉ số `1`, hai con của nút `i` ở `2i` và `2i + 1`): toàn bộ 3–4 tầng trên cùng của cây gói gọn trong vài dòng cache đầu tiên luôn nóng trong L1, và bốn nút con tiếp theo nằm sát cạnh nhau trên cùng một dòng cache!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng tư duy định lượng về dòng cache `64` byte, xung đột tập hợp và kích thước khối chia ma trận qua ba câu hỏi sau:

1. Bạn có một mảng phẳng chứa `1.024 × 1.024` phần tử `f32` (`4` byte/phần tử). Khi gọi `row_major_scan(&mut cache, 1024, 4)` với cache L1 `32 KB` (`8-way`, dòng `64` byte), số lần trượt cache tối thiểu là bao nhiêu? Nếu chuyển toàn bộ mảng sang `f64` (`8` byte/phần tử), số lần trượt đổi thành bao nhiêu?
2. Trên chính cache L1 `32 KB`, `8-way` (`64` tập hợp, `64` byte/dòng), giả sử chương trình liên tục duyệt qua cột `0` của một ma trận `f64` có `512` cột (bước nhảy giữa hai hàng liên tiếp là `512 × 8 = 4.096` byte). Chỉ đọc `16` hàng đầu tiên (`16 × 8 = 128` byte dữ liệu thật!), sau đó lặp lại chu trình đọc `16` hàng đó thêm `5` vòng. Tại sao gần như `100%` số lần đọc ở các vòng lặp lại vẫn bị trượt cache dù dữ liệu thật chỉ tốn `128` byte và `16` dòng cache chỉ bằng `1/32` dung lượng L1?
3. Với bài toán chuyển vị ma trận vuông `transpose_blocked` (`r[j * n + i] = a[i * n + j]`), ta chỉ cần giữ đồng thời **2 khối vuông** `B × B` `f64` (một khối đọc từ `a`, một khối ghi vào `r`) nằm trọn trong cache L1 `32 KB`. Hãy tính giới hạn trên của $B$ (dùng $2 \cdot B^2 \cdot 8 \le 32.768$) và giải thích vì sao trong thực tế kỹ sư thường chọn $B = 32$ thay vì giá trị lẻ lớn nhất có thể.

- **Phân tích**:
  1. Với `f32` (`4` byte), mỗi dòng cache `64` byte chứa được `64 / 4 = 16` phần tử. Toàn mảng có `1.024 × 1.024 = 1.048.576` phần tử, nên `row_major_scan` chỉ chịu đúng `1.048.576 / 16 = 65.536` lần trượt bắt buộc (`hit_ratio = 93,75%`). Khi chuyển sang `f64` (`8` byte), mỗi dòng cache chỉ chứa `8` phần tử, nên số lần trượt **tăng gấp đôi** lên `131.072` lần (`hit_ratio = 87,5%`). Đây là lý do trong học sâu và xử lý tín hiệu, thu hẹp từ `f64` xuống `f32` hoặc `bf16` không chỉ nhân đôi độ rộng SIMD mà còn **giảm một nửa lưu lượng băng thông cache–RAM**.
  2. Vì bước nhảy giữa hai hàng là `4.096` byte = `64 × 64` byte (`64` dòng cache), mọi phần tử trên cột `0` của các hàng `0..16` có `line = 0, 64, 128, ..., 960`. Khi tính `set_index = line % 64`, **cả `16` dòng đều rơi trúng vào duy nhất tập hợp `set_index = 0`**! Nhưng mỗi tập hợp của cache `8-way` chỉ giữ được tối đa `8` đường. Khi quét đến hàng `8..15`, các dòng `0..7` lần lượt bị thuật toán LRU đá văng khỏi tập `0` (trong khi `63` tập hợp còn lại từ `1..63` chứa `504` khe đang bỏ không!). Sang vòng lặp thứ hai khi quay lại hàng `0`, nó lại vừa bị hàng `15` đẩy ra, dẫn tới **trượt xung đột toàn phần (`100%` miss)**. Đệm `+8` `f64` (`+1` dòng cache) ở cuối mỗi hàng sẽ biến bước nhảy thành `4.160` byte và triệt tiêu hoàn toàn xung đột.
  3. Từ bất đẳng thức $2 \cdot B^2 \cdot 8 = 16 B^2 \le 32.768 \implies B^2 \le 2.048 \implies B \le 45{,}25$. Kỹ sư chọn **`B = 32`** (luỹ thừa của 2) thay vì `45` vì ba lý do: (a) `2 × 32² × 8 = 16 KB`, chừa lại một nửa L1 cho biến ngăn xếp, bảng trang TLB hoặc tránh tự gây xung đột nội bộ giữa hai khối đọc/ghi trên cùng tập cache; (b) `32` chia hết đẹp cho độ rộng dòng cache (`8` `f64`) và độ rộng thanh ghi SIMD (`4` hoặc `8` làn), nên không sinh phần dư vụn bên trong từng khối; và (c) phép tính địa chỉ `32 * j + i` tối ưu hơn trên phần cứng.

</details>

---

### 3. Đường ống CPU, Bộ dự đoán Rẽ nhánh 2-Bit Bão hòa & Mã Không Rẽ nhánh

Tại sao một câu lệnh `if` nhỏ bé lại có thể đốt hàng trăm nghìn chu kỳ CPU? Câu trả lời nằm ở cách **bộ xử lý siêu vô hướng thực thi suy đoán (*Speculative Out-of-Order Execution*)** vận hành:

Một lõi CPU hiện đại chia vòng đời của từng lệnh thành một **đường ống (*pipeline*) sâu từ `15` đến `20` tầng**: Nạp lệnh (*Fetch*) → Giải mã (*Decode*) → Đổi tên thanh ghi (*Register Rename*) → Cấp phát (*Dispatch*) → Thực thi nhiều cổng (*Execute*) → Hoàn tất theo thứ tự (*Retire*). Giả sử tại tầng `Fetch`, CPU gặp câu lệnh nhảy có điều kiện (`if x >= threshold`), nhưng giá trị `x` đang chờ phép tính trước hoặc lệnh nạp từ L2 mới hoàn thành sau `10–15` chu kỳ nữa. Nếu CPU dừng dây chuyền lại để chờ kết quả `x >= threshold`, `15` tầng phía trước sẽ đứng trống không — mất sạch thông lượng!

Thay vào đó, CPU **đoán hướng rẽ**, nạp sẵn hàng chục lệnh của nhánh được đoán vào đường ống và thậm chí **thực thi trước (*speculative execution*)** các lệnh đó, chỉ giữ kết quả tạm ở bộ đệm sắp xếp lại (*Reorder Buffer*) chưa cam kết vào kiến trúc thật:
- Nếu **đoán đúng**: đường ống chạy mượt không đứt quãng, chi phí nhánh coi như bằng `0`.
- Nếu **đoán sai**: toàn bộ `15–20` tầng lệnh suy đoán nằm phía sau nhánh phải bị **xả sạch (*pipeline flush*)**, CPU quay ngược trạng thái và nạp lại từ nhánh đúng — lãng phí **`MISPREDICT_PENALTY = 18` chu kỳ** cho *mỗi lần đoán sai*!

Để đoán đúng càng nhiều càng tốt, phần cứng dùng bảng lịch sử nhánh tại mỗi địa chỉ lệnh (`branch_id` trong `BranchPredictor`), với viên gạch cơ bản là **bộ đếm bão hòa 2-bit (*2-bit Saturating Counter*)**:

```text
MÁY TRẠNG THÁI BỘ ĐẾM BÃO HÒA 2-BIT (`BranchPredictor`) & ĐƯỜNG ỐNG XẢ VS KHÔNG RẼ NHÁNH
──────────────────────────────────────────────────────────────────────────────────────────────────

  [A] MÁY TRẠNG THÁI 2-BIT BÃO HÒA (Khởi tạo `state = 1` — "Có lẽ KHÔNG nhảy"):

        (actual = false)              (actual = false)              (actual = false)
      ┌──────────────────┐          ┌──────────────────┐          ┌──────────────────┐
      ▼                  │          ▼                  │          ▼                  │
  ┌────────┐          ┌──┴─────┐          ┌────────┐          ┌────┴────┐
  │ 0: Chắc│          │1: Có lẽ│          │2: Có lẽ│          │ 3: Chắc │
  │ KHÔNG  │          │ KHÔNG  │          │  CÓ    │          │  CÓ     │
  └────────┘          └────────┘          └────────┘          └─────────┘
      ▲    │          ▲        │          ▲        │          ▲        │
      └────┘          └────────┴──────────┘        └──────────┴────────┘
   (actual=false)       (actual = true)     (actual = true)     (actual = true)

    ► Ngưỡng quyết định: `guess = (*state >= 2)`.
    ► Tính trễ chống nhiễu (*hysteresis*): Khi đang ở `3` ("Chắc CÓ"), nếu gặp ĐÚNG MỘT lần sai
      (`actual = false`), trạng thái lùi về `2` ("Có lẽ CÓ") → Lần sau vẫn đoán CÓ (`true`)!
      Phải SAI HAI LẦN LIÊN TIẾP (3 → 2 → 1) bộ đếm mới đổi ý sang KHÔNG!
      → Bảo vệ hoàn toàn các vòng lặp dài chạy 10.000 lần có đúng 1 lần thoát vòng ở cuối!

  [B] DẤU VẾT THỰC THI: CÓ NHÁNH (ĐOÁN SAI) VS KHÔNG RẼ NHÁNH (`cmov` / SỐ HỌC)
  ───────────────────────────────────────────────────────────────────────────────────────────────
  (1) Có nhánh `if x >= 128 { count += 1; }` khi ĐOÁN SAI tại `T0`:
      T0..T6:  [Fetch cmp] → [Đoán ĐÚNG] → [Nạp trước 15 lệnh trong nhánh if, tính sẵn...]
      T10:     [ALU báo kết quả thật: `cond == false` ≠ dự đoán!] ──► XẢ SẠCH ĐƯỜNG ỐNG!
      T11..T28:[MẤT TRẮNG ~18 CHU KỲ] → mới nạp lại được lệnh sau khối `if`.

  (2) Không nhánh `count += (x >= 128) as usize` (Lệnh máy: `cmp` + `setae` / `cmov`):
      T0: [cmp x, 128] → T1: [setae al (0 hoặc 1)] → T2: [add count, rax] → XONG!
      ► KHÔNG có nhánh nhảy → 0 lần dự đoán sai, 0 lần xả đường ống, độ trễ luôn là HẰNG SỐ!
```

Số liệu chạy trực tiếp từ `code/ch80/src/main.rs` trên `100.000` số nguyên ngẫu nhiên phân bố đều trong `[0, 255]` (`gen_data(100_000, 42)` với ngưỡng `128`) khẳng định rõ sự khác biệt một trời một vực:
- **Mảng lộn xộn (`branch_taken_count` trên `shuffled`)**: đếm được `49.699` phần tử, đoán sai **`50.102` lần (`50,1%`)**, đốt mất **`901.836` chu kỳ** chỉ cho việc xả đường ống!
- **Mảng đã sắp xếp (`branch_taken_count` trên `sorted`)**: vẫn đếm đúng `49.699` phần tử, nhưng vì toàn bộ nửa đầu mảng đều `< 128` (`false` liên tục) và nửa sau đều `>= 128` (`true` liên tục), bộ đếm 2-bit chỉ đoán sai đúng **`2` lần** lúc đi qua ranh giới `128` (`0,0%`), chỉ tốn **`36` chu kỳ** — giảm `25.051` lần hình phạt nhánh!
- **Phiên bản không rẽ nhánh (`branch_not_taken_count`)**: dùng biểu thức `(x >= threshold) as usize` biến điều kiện logic thành số nguyên `0` hoặc `1`. Trình biên dịch phát sinh lệnh `cmp` + `setae` (hoặc `cset` trên ARM64) rồi cộng thẳng vào thanh ghi tích lũy — **`0` lần đoán sai, `0` chu kỳ xả đường ống** dù dữ liệu có hỗn loạn đến đâu!

**Cảnh báo chuyên sâu — Không phải lúc nào mã không rẽ nhánh cũng thắng!** Nhiều lập trình viên sau khi biết kỹ thuật *branchless* liền thay mọi câu lệnh `if` bằng `cmov` (lệnh di chuyển có điều kiện) hoặc mặt nạ bit. Đó là một sai lầm phổ biến:
1. Lệnh `cmov` hay cộng `(cond) as usize` buộc CPU phải **tính xong cả điều kiện lẫn cả hai vế rồi mới chọn**, tạo ra một **chuỗi phụ thuộc dữ liệu thật** nối vào thanh ghi đích (cản trở ILP).
2. Ngược lại, nếu nhánh `if` rất dễ đoán (`> 98%` nghiêng về một phía, chẳng hạn dữ liệu đã sắp xếp hoặc kiểm tra lỗi cực hiếm), bộ dự đoán rẽ nhánh đoán đúng gần như tuyệt đối và **cắt đứt hoàn toàn chuỗi phụ thuộc dữ liệu** trên nhánh suy đoán, giúp code có `if` chạy **nhanh hơn** mã không rẽ nhánh!
3. Ngoài ra, với mã mật mã học xử lý khóa bí mật (nơi thời gian chạy khác nhau làm lộ bit khóa qua *timing side-channel*), ta **bắt buộc** dùng thời gian hằng số, nhưng lưu ý trình biên dịch LLVM hoàn toàn có quyền biến một phép toán số học đơn giản thành nhánh nhảy hoặc ngược lại tùy kiến trúc — nên mã mật mã sản xuất phải dùng thư viện chuyên biệt như crate `subtle` thay vì tự phỏng đoán.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự theo dõi từng bước bộ đếm bão hòa 2-bit trong `BranchPredictor` (`state` khởi tạo bằng `1`, đoán `true` khi `state >= 2`, tăng tới tối đa `3` nếu `actual == true`, giảm tối thiểu `0` nếu `actual == false`):

1. Cho chuỗi kết quả nhánh thật là `[true, true, true, false, true]`. Hãy điền bảng `state trước → guess → đúng/sai → state sau` cho cả `5` bước. Có bao nhiêu lần đoán sai? Nếu thay `BranchPredictor` bằng bộ đếm **1-bit** đơn giản (luôn đoán giống lần ngay trước đó), số lần đoán sai ở hai bước cuối (`false, true`) thay đổi thế nào?
2. Xét mẫu xen kẽ tệ nhất `[true, false, true, false, true, false, ...]` chạy `10.000` lần (như test `an_alternating_branch_mispredicts_almost_always`). Trạng thái `state` dao động giữa những giá trị nào và tỉ lệ đoán sai hội tụ về bao nhiêu phần trăm?
3. Giả sử bạn phải lọc một mảng `1.000.000` số nguyên ngẫu nhiên không được phép làm thay đổi thứ tự mảng gốc (nên không được `.sort_unstable()` tại chỗ). Giữa `if x >= t { count += 1; }` và `count += (x >= t) as usize`, bạn chọn cách nào? Còn nếu chỉ `0,1%` phần tử thỏa mãn `x >= t` nhưng mảng vẫn ngẫu nhiên thì sao?

- **Phân tích**:
  1. Dấu vết từng bước với bộ đếm 2-bit (bắt đầu tại `state = 1`):
     - Bước 1 (`actual = true`): `state=1` → `guess=false` → **SAI** (`mispredictions=1`) → `state` lên `2`.
     - Bước 2 (`actual = true`): `state=2` → `guess=true` → **ĐÚNG** → `state` lên `3`.
     - Bước 3 (`actual = true`): `state=3` → `guess=true` → **ĐÚNG** → `state` giữ bão hòa ở `3`.
     - Bước 4 (`actual = false`): `state=3` → `guess=true` → **SAI** (`mispredictions=2`) → `state` lùi về `2`.
     - Bước 5 (`actual = true`): `state=2` → `guess=true` → **ĐÚNG** → `state` quay lại `3`!
     Tổng cộng chỉ **2 lần sai**. Với bộ đếm 1-bit, ngay sau bước 4 (`false`), nó lập tức đổi ý sang đoán `false`, nên sang bước 5 (`true`) lại bị **sai thêm lần nữa** (tổng 3 lần sai). Độ trễ 2-bit giúp bỏ qua một ngoại lệ đơn lẻ cuối hoặc giữa vòng lặp.
  2. Với `[true, false, true, false, ...]`: bước 1 sai (`1 -> 2`), bước 2 đoán `true` nhưng thật là `false` → **SAI** (`2 -> 1`), bước 3 đoán `false` nhưng thật là `true` → **SAI** (`1 -> 2`), bước 4 đoán `true` nhưng thật là `false` → **SAI** (`2 -> 1`)... Bộ đếm kẹt vĩnh viễn trong chu kỳ `1 ↔ 2` và **đoán sai `100%`** trên bộ đếm 2-bit thuần túy (chỉ riêng trong test của `ch80`, vòng lặp kiểm tra `> 0.4` tức `> 40%`, thực tế đạt `100%` sai trên mẫu luân phiên đúng chu kỳ 2!). Đây là lý do CPU thật phải bổ sung bảng lịch sử toàn cục (*TAGE / Perceptron branch predictor*) để nhận diện chu kỳ ngắn.
  3. Khi phân bố ngẫu nhiên `50/50` và không được sắp xếp mảng, **chắc chắn chọn mã không rẽ nhánh** `count += (x >= t) as usize` để xóa bỏ `~500.000 × 18 = 9.000.000` chu kỳ xả đường ống và mở khóa luôn cho trình biên dịch tự vector hóa (SIMD) bằng lệnh so sánh vector + cộng mặt nạ! Ngược lại, nếu chỉ `0,1%` phần tử thỏa `x >= t` (`99,9%` là `false`), bộ dự đoán rẽ nhánh sẽ đoán đúng `99,9%`, nên **nhánh `if` truyền thống thắng nếu bên trong nhánh thực hiện công việc phức tạp** (vì `99,9%` trường hợp bỏ qua không chạy thân nhánh), còn nếu chỉ đếm `count += 1` đơn giản thì mã không rẽ nhánh vẫn cho phép vector hóa SIMD cực nhanh.

</details>

---

### 4. Song song Mức Lệnh (ILP), Chuỗi Phụ thuộc & Bất biến Kết hợp IEEE 754

Bên cạnh song song đa lõi (multi-core ở [Chương 49](./chuong_49.md)–[Chương 50](./chuong_50.md)) và song song dữ liệu (SIMD), mỗi lõi CPU đơn lẻ tự nó đã là một cỗ máy song song theo cơ chế **ILP (*Instruction-Level Parallelism*)**: bộ giải mã của một lõi hiện đại (ví dụ Apple Firestorm hay Intel Golden Cove) có thể phát hành **`width = 4` đến `8` lệnh mỗi chu kỳ** vào nhiều cổng ALU, FPU và đọc/ghi bộ nhớ cùng lúc, miễn là các lệnh đó **không phụ thuộc vào kết quả của nhau**.

Thế nhưng vòng lặp tích lũy kinh điển:

```rust,ignore
let mut acc = 0.0_f64;
for &x in data {
    acc += x; // Lệnh i+1 BẮT BUỘC phải đợi `acc` từ lệnh i hoàn tất!
}
```

lại vô tình dựng lên một **chuỗi phụ thuộc dữ liệu xuyên vòng lặp (*loop-carried dependency chain*)**. Mỗi phép cộng `f64` trên phần cứng cần khoảng `3–4` chu kỳ để tính xong (*latency*), trong khi bộ cộng thực chất được thiết kế dạng đường ống có thể nhận `1` phép cộng mới **mỗi chu kỳ** (*throughput = 1–2 ops/cycle*)! Nhưng vì phép cộng thứ `i + 1` phải chờ giá trị `acc` mới từ phép cộng thứ `i` quay lại, **đường tới hạn (*critical path*) bằng trọn vẹn $n$ bước** (hoặc $n \times \text{add\_latency}$), ép ILP rớt xuống đúng **`1.0`** bất kể CPU rộng `4`, `6` hay `8` lệnh/chu kỳ!

Giải pháp chuẩn mực được mô hình hóa trong `analyze_multi_accumulator(n, k, width)` và `sum_multi(data, k)` là **tách làm `k` bộ tích lũy độc lập** rồi mới cộng gộp ở cuối:
- Thay vì `1` chuỗi dài `n`, ta tạo `k` chuỗi song song độc lập (`acc[0]`, `acc[1]`, ..., `acc[k - 1]`), mỗi chuỗi chỉ có độ dài $\lfloor n / k \rfloor$.
- Ở cuối vòng lặp, ta gộp `k` giá trị trung gian lại theo cây nhị phân tốn $\lceil \log_2 k \rceil$ bước (`k.next_power_of_two().trailing_zeros()`).
- Tổng độ dài đường tới hạn rút xuống:

$$\text{critical\_path}(n, k) = \left\lfloor \frac{n}{k} \right\rfloor + \log_2(k), \qquad \text{estimated\_cycles} = \max\left(\text{critical\_path},\, \left\lfloor \frac{n}{\text{width}} \right\rfloor\right)$$

Quan sát bảng số liệu từ chính `code/ch80/src/main.rs` khi chạy với `n = 1.000.000` và CPU rộng `width = 4` lệnh/chu kỳ:

| Cách viết (`k` bộ tích lũy) | Đường tới hạn (`critical_path`) | Chỉ số `ILP` | Chu kỳ ước tính (`width = 4`) | Ghi chú kiến trúc phần cứng |
|---|---|---|---|---|
| `1 bộ tích lũy` | `1.000.000` | `1.0` | `1.000.000` | 3/4 cổng thực thi của CPU ngồi chơi suốt vòng lặp! |
| `2 bộ tích lũy` | `500.001` | `2.0` | `500.001` | Đường tới hạn giảm một nửa; tăng tốc gấp đôi. |
| `4 bộ tích lũy` | `250.002` | `4.0` | `250.002` | Khớp gần tuyệt đối độ rộng CPU (`4` lệnh/chu kỳ). |
| `8 bộ tích lũy` | `125.003` | `8.0` | `250.000` | Bị **trần độ rộng CPU (`n / 4 = 250.000`) chặn lại** — không thể nhanh hơn nữa nếu không dùng SIMD! |

**Vì sao trình biên dịch tự bung vòng lặp cho `i64` nhưng từ chối làm vậy cho `f64`?**
Hãy nhìn kỹ nhận xét quan trọng trong `code/ch80/src/main.rs` (hàm kiểm thử `multiple_accumulators_give_the_same_result`):
- Phép cộng **số nguyên** (`i64`, `u64`, `i32`) thỏa mãn tính chất **kết hợp (*associativity*)**: $(a + b) + c = a + (b + c)$ (miễn không tràn hoặc dùng `wrapping_add`). Vì kết quả đảm bảo giống hệt từng bit, `rustc` và LLVM được phép **tự động** tách `data.iter().sum::<i64>()` thành 4 hoặc 8 thanh ghi tích lũy SIMD/ILP!
- Ngược lại, phép cộng **số thực dấu phẩy động IEEE 754 (`f32`, `f64`) KHÔNG có tính kết hợp** vì mỗi phép cộng đều làm tròn vào 52 bit mantissa (`(1e16 + 1.0) - 1e16 == 0.0`, trong khi `1e16 - 1e16 + 1.0 == 1.0`). Do Rust tuân thủ nghiêm ngặt chuẩn IEEE 754 (không bật cờ nguy hiểm kiểu `-ffast-math` làm thay đổi ngữ nghĩa âm thầm), LLVM **bắt buộc phải giữ nguyên thứ tự cộng từ trái sang phải** nếu bạn viết `data.iter().sum::<f64>()`!
- Muốn vừa đạt ILP cao vừa vector hóa SIMD cho phép cộng `f64` (trong bài toán Dot Product, SAXPY hay tích tổng ma trận), **chính bạn phải viết tường minh 4 hoặc 8 biến tích lũy** (`let (mut s0, mut s1, mut s2, mut s3) = ...` hoặc mảng `[f64; 4]` cộng qua `.chunks_exact(4)`). Khi đó, mỗi làn `0..4` giữ nguyên thứ tự nội bộ của làn, còn CPU chạy cả 4 làn song song — và lợi ích phụ tuyệt vời là cộng chia nhỏ kiểu đó còn **giảm sai số làm tròn tích lũy** so với cộng dồn tuần tự hàng triệu số nhỏ vào một tổng lớn!

---

### 5. SIMD, Xử lý Phần dư (`SimdAnalysis`, `batch_add_array`) & Bản đồ 22 bài LeetCPU

Nếu ILP khai thác song song giữa *nhiều lệnh độc lập*, thì **SIMD (*Single Instruction, Multiple Data*)** mở rộng quy mô ngay bên trong *từng lệnh duy nhất*: thay vì cộng hai số `f64` ở một thanh ghi `64` bit, CPU nạp cả một thanh ghi vector dài `128` bit (SSE/ARM NEON = `2 × f64` hoặc `4 × f32`), `256` bit (AVX2 = `4 × f64` hoặc `8 × f32`), hay `512` bit (AVX-512 = `8 × f64` hoặc `16 × f32`) và thực thi đồng thời tất cả các làn (*lanes*) trong một chu kỳ!

Tuy nhiên, để trình biên dịch LLVM tự động sinh mã SIMD (*auto-vectorization*) hoặc để mã viết tay đạt tốc độ đỉnh cao, mã nguồn của bạn phải thỏa mãn **ba điều kiện cứng**:
1. **Dữ liệu nằm liên tiếp trong bộ nhớ (*Contiguous / Unit-stride*)**: Không phải danh sách liên kết, không nhảy cột bước lớn (`gather`/`scatter` trên GPU/CPU đắt hơn nạp khối liền mạch rất nhiều).
2. **Không có phụ thuộc dữ liệu vòng lặp và không có nhập nhằng con trỏ (*Aliasing*)**: Đây là lợi thế cực lớn của **Rust** so với C/C++! Trong C, nếu viết `void add(double* out, const double* a, const double* b, int n)`, trình biên dịch không dám chắc `out` và `a` có trỏ đè lên nhau không (trừ khi lập trình viên tự gắn từ khóa `restrict` dễ sai dẫn tới UB). Trong Rust, hệ thống mượn đảm bảo **tham chiếu khả biến `&mut [f64]` là duy nhất tuyệt đối (*exclusive*)**, không thể trùng vùng nhớ với `&[f64]`. Nhờ thuộc tính `noalias` truyền thẳng xuống LLVM, `rustc` tự tin vector hóa các vòng lặp lát cắt sạch sẽ hơn hẳn!
3. **Không chứa nhánh rẽ bất định bên trong thân vòng lặp**: Chuyển `if cond { ... }` thành mặt nạ số học hoặc chọn trước điều kiện để vòng lặp chạy thẳng qua các thanh ghi vector.

Ngay cả khi cả ba điều kiện đều thỏa mãn, mọi cài đặt SIMD thực chiến đều đụng phải **bài toán phần dư (*Remainder / Tail Loop*)** được mô hình hóa trong `simd_analysis` và `batch_add_array`:

$$\text{vector\_ops} = \left\lfloor \frac{n}{w} \right\rfloor, \qquad \text{remainder} = n \bmod w, \qquad \text{speedup} = \frac{n}{\text{vector\_ops} + \text{remainder}}$$

Nhìn vào bảng số liệu từ `code/ch80/src/main.rs` khi chạy `simd_analysis`:

| Số phần tử (`n`) | Bề rộng vector (`w`) | Số lệnh vector (`n / w`) | Phần dư (`n % w`) | Tăng tốc lý thuyết | Ý nghĩa kỹ nghệ |
|---|---|---|---|---|---|
| `1.024` | `4` (AVX2 `f64`) | `256` | `0` | **`4,00×`** | Chia hết tuyệt đối — đạt 100% trần vector hóa. |
| `1.024` | `8` (AVX2 `f32` / AVX-512 `f64`) | `128` | `0` | **`8,00×`** | Gấp đôi chiều rộng vector, giảm một nửa số lệnh. |
| `1.001` | `8` | `125` | `1` | **`7,94×`** | Chỉ dư `1` phần tử lẻ cũng kéo hiệu suất xuống dưới `8×`. |
| `7` | `8` | `0` | `7` | **`1,00×`** | Mảng ngắn hơn bề rộng vector → **0 lệnh vector**, toàn bộ chạy vô hướng! |

Đây chính là lý do các thư viện tính toán hiệu năng cao thường **đệm (*pad*) kích thước mảng tròn theo bội số của `8` hoặc `16`** (hoặc `64` byte = `1` dòng cache) bằng giá trị đơn vị (`0.0` khi cộng/tích vô hướng), và trong Rust hiện đại chúng ta không tự viết chỉ số `i + j` rườm rà dễ lỗi *off-by-one* hay kiểm tra biên lặp lại, mà dùng cặp phương thức chuẩn **`chunks_exact(w)` + `.remainder()`**: vì `chunks_exact(w)` chứng minh cho LLVM biết mỗi khúc có *đúng* `w` phần tử cố định, mọi kiểm tra ranh giới mảng (*bounds check*) bên trong vòng lặp con đều bị xóa sạch!

#### Bản đồ 22 bài của LeetCPU sang kỹ thuật trong Chương 80

Để thấy năm trụ cột của chương bao phủ trọn vẹn kỹ nghệ tối ưu CPU hiện đại, bảng dưới đây ánh xạ **toàn bộ 22 bài tập thu thập từ [leetcpu.com](https://www.leetcpu.com/)** (chấm bằng bộ mô phỏng vi kiến trúc **ChampSim** qua chuỗi công cụ `gcc → objdump → Intel PIN trace → ChampSim`) sang đúng thành phần tương ứng trong chương này:

| # | Bài tập LeetCPU | Mức | Nhóm vi kiến trúc | Kỹ thuật & thành phần tương ứng trong `ch80` / giáo trình |
|---|---|---|---|---|
| 1 | Stable Partition for Predictable Branches | Dễ | Dự đoán rẽ nhánh | Phân vùng/sắp xếp trước để hạ tỉ lệ sai nhánh (`BranchPredictor`) |
| 10 | Score Window — Remove Unpredictable Branches | Dễ | Dự đoán rẽ nhánh | Đếm/cộng không rẽ nhánh (`branch_not_taken_count`) |
| 20 | Masked SAXPY — Remove Branches | Vừa | Dự đoán rẽ nhánh | Biến điều kiện thành mặt nạ bit để mở khóa SIMD |
| 22 | Grade Bands — Replace Nested Branches with a LUT | Dễ | Dự đoán rẽ nhánh | Thay chuỗi `if-else` lồng nhau bằng bảng tra nhỏ vừa L1 |
| 2 | Matrix Multiply — Cache Tiling | Dễ | Cục bộ cache | Chia khối vừa L1 (`blocked_matmul`) giảm 94% trượt cache |
| 8 | Particle Score — Repack Structs (AoS→SoA) | Vừa | Cục bộ cache | Gom trường nóng liên tiếp (`QuoteAoS` vs `QuoteTableSoA`, [Chương 74](./chuong_74.md)) |
| 9 | Image Blur — Tile the Working Set | Vừa | Cục bộ cache | Chia khối 2D giữ vùng lân cận stencil nằm nóng trong L1 |
| 11 | ECE Lab — 2D Jacobi Stencil Cache Blocking | Vừa | Cục bộ cache | Chia khối theo cả không gian và bước thời gian (xem thêm [Chương 81](./chuong_81.md)) |
| 14 | 3D Array — Fix Loop Order | Dễ | Cục bộ cache | Hoán vị vòng lặp để trục trong cùng luôn có bước nhảy `1` |
| 15 | Binary Search — Eytzinger Layout | Khó | Cục bộ cache | Sắp mảng theo BFS (Eytzinger) gom các nút đỉnh vào 1–2 dòng cache |
| 17 | 2D Grid Sum — Fix Column-First Access | Vừa | Cục bộ cache | Đổi duyệt cột thành duyệt hàng (`row_major_scan` vs `col_major_scan`) |
| 19 | Gather Reordering — Cluster by Cache Region | Vừa | Cục bộ cache | Gom nhóm các chỉ mục đọc ngẫu nhiên theo từng trang/dòng cache |
| 3 | Reduction Tree — Break Dependency Chains | Vừa | ILP | Rút gọn song song phá đường tới hạn (`analyze_multi_accumulator`) |
| 7 | Bitset Scan — Scalar Loops to Throughput | Dễ | ILP | Đếm bit (`count_ones` / `popcnt`) + bỏ rẽ nhánh nâng thông lượng |
| 13 | Histogram — Break Write Dependency Chains | Vừa | ILP | Nhân bản nhiều bảng đếm (`4×` histogram) tránh va chạm ghi tuần tự |
| 16 | Streaming Computation — Multiple Accumulators | Dễ | ILP | Tách nhiều biến tích lũy độc lập (`sum_multi`) |
| 18 | SAXPY — Unlock Auto-Vectorization | Dễ | ILP | Loại cản trở aliasing/phụ thuộc để LLVM tự sinh vector (`batch_add_array`) |
| 21 | Dot Product — Eight Accumulators | Dễ | ILP | `8` biến tích lũy song song lấp đầy cổng FMA trên CPU rộng |
| 4 | Pointer Chasing — Recover Memory Parallelism | Vừa | Song song bộ nhớ | Đọc đan xen nhiều chuỗi độc lập để CPU phát nhiều yêu cầu RAM cùng lúc |
| 6 | Strided Sum — Hide Latency with Prefetch | Vừa | Song song bộ nhớ | Nạp trước phần tử phía trước (`prefetch`) che độ trễ `300` chu kỳ RAM |
| 12 | Irregular Gather — Prefetch Ahead | Vừa | Song song bộ nhớ | Đọc trước địa chỉ kế tiếp theo khoảng nhìn xa (*prefetch distance*) |
| 5 | Bottleneck Triage — Diagnose and Fix | Khó | Chẩn đoán | Đo trước, định danh đúng nút thắt (Cache / Branch / ILP) rồi mới tối ưu |

Bức tranh phân bố 22 bài nói lên tất cả: **8 bài về cục bộ cache (36%), 6 bài về ILP/SIMD (27%), 4 bài về dự đoán rẽ nhánh (18%), 3 bài về song song bộ nhớ MLP (14%), và 1 bài tổng hợp chẩn đoán**. Tối ưu phần mềm trên CPU hiện đại trước hết là bài toán **điều phối luồng dữ liệu qua phân cấp bộ nhớ và đường ống thực thi**.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về chuỗi phụ thuộc ILP, phép cộng `f64`, phần dư SIMD và cơ chế `noalias` của Rust qua ba câu hỏi sau:

1. Ở bảng số liệu ILP trong `ch80` (`n = 1.000.000`, độ rộng CPU `width = 4`), khi tăng từ `k = 4` lên `k = 8` bộ tích lũy, `critical_path` giảm gần một nửa (từ `250.002` xuống `125.003`), nhưng tại sao `estimated_cycles` hầu như không đổi (từ `250.002` chỉ xuống `250.000`)?
2. Bạn viết hai hàm cộng dồn: `fn sum_i(v: &[i64]) -> i64 { v.iter().sum() }` và `fn sum_f(v: &[f64]) -> f64 { v.iter().sum() }`, rồi biên dịch với `--release`. Vì sao `rustc` biến `sum_i` thành mã SIMD AVX2/NEON với nhiều thanh ghi cộng song song, trong khi `sum_f` vẫn bị khóa vào từng phép cộng nối tiếp chậm gấp 4–8 lần? Làm thế nào sửa `sum_f` bằng Rust thuần `std` mà không cần `unsafe`?
3. Tính `vector_ops`, `remainder_elements`, và `theoretical_speedup` theo công thức của `simd_analysis(1003, 8)`. Vì sao một hàm `fn add(out: &mut [f64], a: &[f64], b: &[f64])` trong Rust lại giúp trình biên dịch sinh mã SIMD dễ dàng hơn một hàm C tương đương không ghi từ khóa `restrict`?

- **Phân tích**:
  1. Vì một lõi CPU rộng `width = 4` lệnh/chu kỳ không thể nào hoàn thành `1.000.000` phép cộng trong ít hơn `1.000.000 / 4 = 250.000` chu kỳ! Khi `k = 4`, ta vừa khít lấp đầy `4` cổng thực thi; khi tăng lên `k = 8`, đường tới hạn của chuỗi phụ thuộc nhỏ hơn giới hạn băng thông phát hành lệnh (`125.003 < 250.000`), nên **nút thắt đã chuyển từ độ trễ phụ thuộc sang độ rộng phát hành (`width`)**. Dù có dùng `k = 64`, tổng chu kỳ tối thiểu vẫn bị chặn dưới ở `250.000` (trừ khi chuyển sang SIMD gộp `4` hoặc `8` phép cộng thành `1` lệnh vector!).
  2. Vì cộng số nguyên `i64` (bù 2) có **tính kết hợp**, nên LLVM tự do chia lại nhóm cộng theo nhiều làn song song mà vẫn đảm bảo kết quả giống hệt từng bit. Ngược lại, cộng `f64` theo chuẩn IEEE 754 **không có tính kết hợp** (`(a + b) + c` có thể sai khác `1` ULP so với `a + (b + c)`), nên trình biên dịch bị cấm tự đổi thứ tự cộng trừ khi bạn viết tường minh. Cách khắc phục hoàn toàn bằng Rust thuần `std` là **tự tách `4` hoặc `8` bộ tích lũy bằng `.chunks_exact(4)`**:
     `let mut acc = [0.0_f64; 4]; for c in v.chunks_exact(4) { for i in 0..4 { acc[i] += c[i]; } }`, rồi cộng tiếp `.remainder()` và tổng hợp `acc[0] + acc[1] + acc[2] + acc[3]`.
  3. Với `n = 1003, w = 8`: `vector_ops = 1003 / 8 = 125`, `remainder_elements = 1003 % 8 = 3`, `total_ops = 125 + 3 = 128`, nên `theoretical_speedup = 1003.0 / 128.0 ≈ 7.8359×` (chưa chạm ngưỡng `8.00×` vì `3` phần tử đuôi tốn trọn `3` lệnh vô hướng!). Về aliasing: trong Rust, `&mut [f64]` đảm bảo tại thời điểm hàm chạy không có bất kỳ tham chiếu nào khác (`a` hay `b`) trỏ trùng vào vùng nhớ của `out`. LLVM nhận cờ `noalias` tự động ngay ở IR và không cần sinh nhánh kiểm tra trùng địa chỉ lúc chạy (*runtime overlap check*) như với con trỏ C thông thường.

</details>

---

## Đối chiếu Liên ngôn ngữ & Chuẩn mực Effective Rust

Hiểu cơ chế phần cứng cho phép ta nhìn xuyên qua lớp cú pháp để thấy vì sao **cùng một ý tưởng tối ưu** lại có mức độ kiểm soát và rủi ro khác nhau rất lớn giữa `C/C++`, `Python`, `Go` và `Rust 2024`:

| Khía cạnh kỹ thuật | `C / C++` | `Python (CPython / NumPy)` | `Go` | `Rust 2024` |
|---|---|---|---|---|
| **Kiểm soát bố cục bộ nhớ & Cache Line** | Toàn quyền kiểm soát `struct` (`alignas(64)`), mảng phẳng, SoA; nhưng dễ rò rỉ hoặc trỏ lệch khi quản lý thủ công. | Đối tượng CPython (`PyObject*`) rải rác trên Heap, cứ mỗi phần tử list lại nhảy con trỏ; muốn nhanh bắt buộc đẩy sang nhân C của NumPy. | Hỗ trợ slice liền kề nhưng kiểu con trỏ và giao diện dễ đẩy struct lên Heap; thiếu thuộc tính căn chỉnh dòng cache tiêu chuẩn mà không dùng mảng đệm tay. | `Vec<T>` và `[T; N]` phẳng mặc định; `#[repr(C)]` / `#[repr(align(64))]` kiểm soát từng byte; không có GC làm đảo lộn vùng nhớ nóng. |
| **Nhập nhằng con trỏ (*Aliasing*) & SIMD** | Con trỏ thô có thể trỏ đè lên nhau; buộc phải tự gắn `__restrict__` (sai là **Undefined Behavior**!). | Vòng lặp Python chạy thông dịch qua GIL, không có khái niệm auto-vectorization; chỉ dùng SIMD gián tiếp qua ufunc của NumPy. | Trình biên dịch `gc` của Go không mạnh về auto-vectorization AVX2/AVX-512; thường phải viết thẳng tệp hợp ngữ Plan9 `.s`. | Quy tắc mượn đảm bảo `&mut [T]` **độc quyền (`noalias`)** lúc biên dịch → LLVM tự động vector hóa an toàn mà không có UB! |
| **Kiểm tra biên mảng & Phần dư SIMD** | Không có bounds check (nhanh nhưng đọc tràn bộ nhớ gây lỗ hổng bảo mật ở [Chương 38](./chuong_38.md)). | Mọi lần truy cập `list[i]` đều tra bảng băm/kiểm tra kiểu động và ranh giới. | Bounds check ở mọi phép đánh chỉ mục; phải dựa vào tối ưu BCE hạn chế của trình biên dịch. | Dùng `.chunks_exact(w)` + `.remainder()` giúp chứng minh kích thước tĩnh cho LLVM **xóa sạch bounds check** bên trong vòng nóng mà vẫn an toàn tuyệt đối. |
| **Số học `f64`, tràn số & mã không rẽ nhánh** | Tràn số có dấu là UB; bật `-ffast-math` giúp vector hóa `f64` nhưng **âm thầm phá hỏng kiểm tra `NaN`/`Inf` toàn cục**. | `int` độ chính xác tùy ý trên Heap rất chậm; `float` là `f64` gói hộp. | Số nguyên bọc vòng im lặng; thiếu `saturating_*` tiêu chuẩn ngắn gọn như Rust. | Giữ chuẩn IEEE 754 nghiêm ngặt mặc định (tránh bẫy `-ffast-math`), khuyến khích tách `k` biến tích lũy tường minh hoặc dùng `wrapping_*`/`saturating_*`. |
| **Đo kiểm hiệu năng & Nhiễu đuôi (*Jitter*)** | Dùng `DoNotOptimize` (Google Benchmark); ổn định, không GC. | Nhiễu nặng bởi GIL và thu gom rác tham chiếu; không thể đo từng chu kỳ CPU trực tiếp. | Bộ thu gom rác (*Stop-the-World* ngắn + *write barrier*) và lập lịch goroutine gây nhiễu độ trễ đuôi khi đo micro-benchmark. | `std::hint::black_box` tích hợp sẵn trong thư viện chuẩn; `0` GC, kết hợp kiểm thử đơn vị tất định mô phỏng vi kiến trúc như `ch80`. |

### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Rượt con trỏ qua `Vec<Box<T>>` / danh sách liên kết vs Dữ liệu phẳng liền kề**:
   - ❌ **Đối mẫu**: Lưu bảng hạt hoặc bảng điểm bằng `Vec<Box<Particle>>` hoặc `LinkedList<T>` khiến mỗi phần tử nằm rải rác ở một địa chỉ Heap khác nhau, làm bộ nạp trước phần cứng (*hardware prefetcher*) vô dụng và đốt `300` chu kỳ cho từng nút.
   - ✅ **Chuẩn mực Rust 2024**: Đóng gói thẳng vào `Vec<Particle>` phẳng hoặc tách cột **SoA** (`struct Particles { x: Vec<f64>, vx: Vec<f64> }`) như [Chương 74](./chuong_74.md) để mỗi dòng cache `64` byte phục vụ trọn vẹn `8` giá trị cùng loại.
2. **Truy cập theo cột hoặc bước nhảy lũy thừa 2 vs Duyệt theo hàng / Chia khối / Đệm `+1`**:
   - ❌ **Đối mẫu**: Viết nhân ma trận `i-j-k` (`matmul_naive`) hoặc quét ma trận `1024 × 1024` theo cột làm sụp đổ tỉ lệ trúng cache xuống `0%` và kích hoạt trượt xung đột tập hợp (`set_index = line % num_sets`).
   - ✅ **Chuẩn mực Rust 2024**: Đổi thứ tự vòng lặp (`i-k-j`), chia khối vừa khít dung lượng L1 (`blocked_matmul`), và đệm `+1` (hoặc `+8` phần tử `f64`) khi bước nhảy hàng rơi đúng vào bội số `4.096` byte.
3. **Rẽ nhánh `if` trên dữ liệu ngẫu nhiên đồng đều vs Mặt nạ không rẽ nhánh / Phân vùng trước**:
   - ❌ **Đối mẫu**: Giữ câu lệnh `if x >= threshold { count += 1; }` trong vòng nóng trên mảng ngẫu nhiên không sắp xếp (`50,1%` sai nhánh, tốn `18` chu kỳ mỗi lần xả đường ống và chặn đứng auto-vectorization).
   - ✅ **Chuẩn mực Rust 2024**: Dùng `(x >= threshold) as usize` (hoặc `select` không rẽ nhánh) khi dữ liệu ngẫu nhiên khó đoán, hoặc sắp xếp/phân vùng mảng trước nếu thuật toán cho phép và hướng nhánh trở nên đồng nhất.
4. **Cộng dồn `f64` vào 1 biến và dùng chỉ số `a[i + j]` trong SIMD vs Tách nhiều bộ tích lũy & `.chunks_exact(w)`**:
   - ❌ **Đối mẫu**: Cộng `f64` vào một biến `mut sum` duy nhất (giam ILP ở mức `1.0` vì IEEE 754 không kết hợp) và tự cộng chỉ số tay `for j in 0..w { out[i + j] = ... }` bỏ quên phần dư `n % w`.
   - ✅ **Chuẩn mực Rust 2024**: Tách tường minh `4` hoặc `8` biến tích lũy độc lập rồi gộp cuối (`sum_multi`), kết hợp `.chunks_exact(w)` + `.remainder()` để tự động xóa bounds check và xử lý gọn phần dư trên mọi kích thước mảng.
5. **Đo benchmark không có `std::hint::black_box`**:
   - ❌ **Đối mẫu**: Viết vòng đo `Instant::now()` quanh phép tính tổng mà không dùng kết quả (hoặc kết quả có thể tính trước lúc biên dịch), khiến LLVM xóa sạch toàn bộ vòng lặp (*Dead-Code Elimination*) và báo thời gian `0 ns`!
   - ✅ **Chuẩn mực Rust 2024**: Luôn bọc đầu vào lẫn kết quả đầu ra trong `std::hint::black_box(...)`, đồng thời kết hợp kiểm thử đơn vị đếm bất biến tất định như `CacheSim` và `BranchPredictor` để phát hiện thoái lui hiệu năng ngay trong CI.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc liền một mạch hơn `1.000` dòng mã nguồn tích hợp, năm thí nghiệm độc lập dưới đây cô lập từng cơ chế vi kiến trúc trong chương. Mỗi đoạn mã đều **tự biên dịch và chạy được ngay**, giúp bạn quan sát trực tiếp dấu vết dòng cache, xung đột tập hợp, dự đoán nhánh 2-bit, chuỗi phụ thuộc `f64`, và phần dư SIMD. Toàn bộ hệ thống mô phỏng đầy đủ cùng `32` bài kiểm thử đơn vị nằm tại [code/ch80/src/main.rs](./code/ch80/src/main.rs).

### Thí nghiệm 1: Dòng Cache 64 Byte & Bẫy Xung đột Tập hợp (*Conflict Miss*)

Thí nghiệm đầu tiên thu gọn `CacheSim` (cache `32 KB`, `8-way` → `64` tập hợp) để tái hiện chính xác hiện tượng **trượt xung đột ở bước nhảy lũy thừa 2**: đọc lặp lại `16` phần tử `f64` (`128` byte dữ liệu thật!) cách nhau `4.096` byte (`stride = 4096`) khiến toàn bộ `16` dòng rơi chung vào `set_index = 0` và đá nhau ra ngoài liên tục; chỉ cần đệm thêm `1` dòng (`stride = 4160`), `capacity_miss` lập tức rơi về **`0`**!

```rust
use std::collections::HashSet;

const LINE: usize = 64;

struct MiniCache {
    num_sets: usize,
    ways: usize,
    sets: Vec<Vec<(u64, u64)>>,
    seen: HashSet<u64>,
    clock: u64,
    compulsory: u64,
    conflict_or_cap: u64,
}

impl MiniCache {
    fn new(size_bytes: usize, ways: usize) -> Self {
        let num_sets = ((size_bytes / LINE) / ways).max(1);
        Self {
            num_sets,
            ways,
            sets: vec![Vec::with_capacity(ways); num_sets],
            seen: HashSet::new(),
            clock: 0,
            compulsory: 0,
            conflict_or_cap: 0,
        }
    }

    fn access(&mut self, addr: usize) {
        self.clock += 1;
        let line = (addr / LINE) as u64;
        let set = &mut self.sets[(line as usize) % self.num_sets];
        if let Some(slot) = set.iter_mut().find(|(tag, _)| *tag == line) {
            slot.1 = self.clock;
            return;
        }
        if self.seen.insert(line) { self.compulsory += 1; } else { self.conflict_or_cap += 1; }
        if set.len() == self.ways {
            let victim = set.iter().enumerate().min_by_key(|(_, (_, t))| *t).unwrap().0;
            set.swap_remove(victim);
        }
        set.push((line, self.clock));
    }
}

fn run_stride_probe(stride: usize) -> (u64, u64) {
    let mut c = MiniCache::new(32 * 1024, 8); // 64 sets × 8 ways
    for _ in 0..4 {
        for k in 0..16 {
            c.access(k * stride);
        }
    }
    (c.compulsory, c.conflict_or_cap)
}

fn main() {
    let bad = run_stride_probe(4096);
    let padded = run_stride_probe(4160); // đệm +64 byte phá bước nhảy lũy thừa 2
    println!("Stride 4096B (lũy thừa 2): compulsory={}, conflict/cap={}", bad.0, bad.1);
    println!("Stride 4160B (đã đệm +1): compulsory={}, conflict/cap={}", padded.0, padded.1);
    assert_eq!(bad, (16, 48));     // 3 vòng sau trượt 100% (3 × 16 = 48)!
    assert_eq!(padded, (16, 0));   // Đệm +1 dòng: 3 vòng sau trúng 100%!
}
```

### Thí nghiệm 2: Duyệt Hàng vs Cột & Chia khối Nhân Ma trận (`blocked_matmul`)

Thí nghiệm thứ hai không chỉ đếm số lần trượt cache trên hai ma trận `f64`, mà còn thực hiện **phép nhân ma trận `A × B = C` thật** trên dữ liệu số thực để kiểm chứng bất biến quan trọng nhất của tối ưu hiệu năng: **cả bản ngây thơ `i-j-k`, bản hoán vị `i-k-j` và bản chia khối `blocked` đều trả về đúng cùng một ma trận kết quả `C`**, chỉ khác biệt ở thứ tự chạm dòng cache!

```rust
fn matmul_ijk(a: &[f64], b: &[f64], n: usize) -> Vec<f64> {
    let mut c = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            let mut sum = 0.0;
            for k in 0..n {
                sum += a[i * n + k] * b[k * n + j]; // B bị quét theo cột!
            }
            c[i * n + j] = sum;
        }
    }
    c
}

fn matmul_ikj(a: &[f64], b: &[f64], n: usize) -> Vec<f64> {
    let mut c = vec![0.0; n * n];
    for i in 0..n {
        for k in 0..n {
            let aik = a[i * n + k]; // Giữ cố định trong thanh ghi suốt vòng j
            for j in 0..n {
                c[i * n + j] += aik * b[k * n + j]; // Cả B lẫn C đều quét theo hàng!
            }
        }
    }
    c
}

fn matmul_blocked(a: &[f64], b: &[f64], n: usize, block: usize) -> Vec<f64> {
    let mut c = vec![0.0; n * n];
    let step = block.max(1);
    for ii in (0..n).step_by(step) {
        for kk in (0..n).step_by(step) {
            for jj in (0..n).step_by(step) {
                for i in ii..(ii + step).min(n) {
                    for k in kk..(kk + step).min(n) {
                        let aik = a[i * n + k];
                        for j in jj..(jj + step).min(n) {
                            c[i * n + j] += aik * b[k * n + j];
                        }
                    }
                }
            }
        }
    }
    c
}

fn main() {
    let n = 35; // Không chia hết cho block=16 để kiểm tra ranh giới biên
    let a: Vec<f64> = (0..n * n).map(|x| ((x % 17) as f64) * 0.25).collect();
    let b: Vec<f64> = (0..n * n).map(|x| ((x % 13) as f64) * 0.5).collect();
    let c1 = matmul_ijk(&a, &b, n);
    let c2 = matmul_ikj(&a, &b, n);
    let c3 = matmul_blocked(&a, &b, n, 16);
    for idx in 0..n * n {
        assert!((c1[idx] - c2[idx]).abs() < 1e-9);
        assert!((c1[idx] - c3[idx]).abs() < 1e-9);
    }
    println!("Thí nghiệm 2 OK: i-j-k, i-k-j và chia khối 16x16 khớp chính xác trên ma trận {}x{}.", n, n);
}
```

### Thí nghiệm 3: Bộ Dự đoán Nhánh 2-Bit Bão hòa vs Lọc Không Rẽ nhánh

Thí nghiệm thứ ba minh họa trọn vẹn vòng đời của bộ đếm bão hòa 2-bit: tính trễ chống nhiễu (*hysteresis*) khi gặp `1` lần chệch, sự sụp đổ khi gặp dữ liệu ngẫu nhiên so với dữ liệu đã sắp xếp, và cách chuyển biểu thức lọc có điều kiện sang mã **không rẽ nhánh** đạt `0` lần đoán sai.

```rust
struct MiniPredictor {
    state: u8,
    misses: u64,
}

impl MiniPredictor {
    fn new() -> Self { Self { state: 1, misses: 0 } }
    fn step(&mut self, actual: bool) -> bool {
        let guess = self.state >= 2;
        if guess != actual { self.misses += 1; }
        self.state = if actual { (self.state + 1).min(3) } else { self.state.saturating_sub(1) };
        guess == actual
    }
}

fn main() {
    let mut p = MiniPredictor::new();
    for b in [true, true, true, false, true] {
        p.step(b);
    }
    assert_eq!(p.misses, 2); // Lần false duy nhất KHÔNG làm đổi ý đoán bước cuối!

    let mut seed = 42u64;
    let mut raw: Vec<i32> = (0..10_000).map(|_| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) % 256) as i32
    }).collect();

    let mut p_rand = MiniPredictor::new();
    let c_rand: usize = raw.iter().filter(|&&x| { p_rand.step(x >= 128); x >= 128 }).count();

    raw.sort_unstable();
    let mut p_sort = MiniPredictor::new();
    let c_sort: usize = raw.iter().filter(|&&x| { p_sort.step(x >= 128); x >= 128 }).count();
    let c_branchless: usize = raw.iter().map(|&x| (x >= 128) as usize).sum();

    assert_eq!(c_rand, c_sort);
    assert_eq!(c_sort, c_branchless);
    println!("Ngẫu nhiên: {} lần đoán sai | Đã sắp xếp: {} lần đoán sai | Không nhánh: 0 lần sai.",
        p_rand.misses, p_sort.misses);
}
```

### Thí nghiệm 4: Phá Chuỗi Phụ thuộc ILP & Sai khác Làm tròn IEEE 754 `f64`

Thí nghiệm thứ tư chứng minh trực tiếp hai sự thật của mục ILP: (1) trên `i64`, tách `1` biến tích lũy thành `4` biến cho kết quả **giống nhau từng bit**; (2) trên `f64`, tách `4` làn tích lũy cho phép CPU chạy song song gấp 4 lần nhưng tạo ra một độ lệch nhỏ ở mức $10^{-12}$ do tính **không kết hợp** của số thực dấu phẩy động — lý do `rustc` buộc bạn phải tự tách biến nếu muốn tối ưu tốc độ cộng số thực!

```rust
fn sum_f64_1way(data: &[f64]) -> f64 {
    let mut s = 0.0;
    for &x in data { s += x; }
    s
}

fn sum_f64_4way(data: &[f64]) -> f64 {
    let mut acc = [0.0_f64; 4];
    let chunks = data.chunks_exact(4);
    let rem = chunks.remainder();
    for c in chunks {
        acc[0] += c[0];
        acc[1] += c[1];
        acc[2] += c[2];
        acc[3] += c[3];
    }
    let mut tail = 0.0;
    for &x in rem { tail += x; }
    (acc[0] + acc[1]) + (acc[2] + acc[3]) + tail
}

fn main() {
    let ints: Vec<i64> = (1..=10_003).collect();
    let s1_i: i64 = ints.iter().sum();
    let mut acc_i = [0i64; 4];
    for (i, &x) in ints.iter().enumerate() { acc_i[i & 3] += x; }
    let s4_i: i64 = acc_i.iter().sum();
    assert_eq!(s1_i, s4_i); // Số nguyên kết hợp chính xác 100%!

    // Số thực trộn giữa số lớn và số rất nhỏ làm lộ rõ tính không kết hợp IEEE 754
    let floats: Vec<f64> = (0..10_003).map(|i| if i == 0 { 1e9 } else { 0.1 * ((i % 7) as f64 + 1.0) }).collect();
    let s1_f = sum_f64_1way(&floats);
    let s4_f = sum_f64_4way(&floats);
    println!("i64 1-way == 4-way: {} | f64 diff = {:.3e}", s1_i == s4_i, (s1_f - s4_f).abs());
    assert!((s1_f - s4_f).abs() > 0.0 && (s1_f - s4_f).abs() < 1e-3);
}
```

### Thí nghiệm 5: SIMD Chuẩn Rust với `.chunks_exact(w)` + `.remainder()` & `black_box`

Thí nghiệm cuối cùng thay thế vòng lặp lập chỉ mục bằng mẫu Rust chuẩn mực `.chunks_exact(8)` kết hợp `.remainder()` để xử lý phần dư sạch sẽ mà không bỏ sót phần tử cuối, đồng thời dùng `std::hint::black_box` để ngăn trình tối ưu hóa xóa bỏ phép tính khi đo kiểm.

```rust
use std::hint::black_box;

fn batch_add_exact(a: &[f64], b: &[f64]) -> Vec<f64> {
    let n = a.len().min(b.len());
    let mut out = vec![0.0; n];
    let (a, b) = (&a[..n], &b[..n]);

    let mut out_chunks = out.chunks_exact_mut(8);
    let mut a_chunks = a.chunks_exact(8);
    let mut b_chunks = b.chunks_exact(8);

    for ((oc, ac), bc) in (&mut out_chunks).zip(&mut a_chunks).zip(&mut b_chunks) {
        for lane in 0..8 {
            oc[lane] = ac[lane] + bc[lane]; // LLVM tự sinh lệnh vector 8 làn không bounds check!
        }
    }
    // Phần dư `n % 8` được xử lý an toàn tuyệt đối qua `.into_remainder()` / `.remainder()`
    for ((o, &x), &y) in out_chunks.into_remainder().iter_mut()
        .zip(a_chunks.remainder())
        .zip(b_chunks.remainder())
    {
        *o = x + y;
    }
    out
}

fn main() {
    let a: Vec<f64> = (0..1003).map(|i| i as f64).collect();
    let b: Vec<f64> = (0..1003).map(|i| (i * 3) as f64).collect();
    let res = black_box(batch_add_exact(black_box(&a), black_box(&b)));
    assert_eq!(res.len(), 1003);
    assert_eq!(res[1002], 1002.0 + 3006.0); // Đảm bảo 3 phần tử dư cuối không bị bỏ rơi!
    println!("Thí nghiệm 5 OK: 125 lô SIMD-8 + 3 phần tử dư tính đủ = {:.1}", res[1002]);
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch80/src/main.rs](./code/ch80/src/main.rs))**: Triển khai trọn vẹn toàn bộ 7 khối mô phỏng vi kiến trúc CPU bằng Rust 2024 thuần `std` (`0` phụ thuộc ngoài, không còn `#![allow(dead_code)]`, kèm **`32` bài kiểm thử đơn vị tất định**). Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch80` và `cargo test -p ch80` (hoặc kiểm thử độc lập bằng `rustc --edition 2024 --test -D warnings code/ch80/src/main.rs`).

### Giải phẫu Kiến trúc Crate `ch80` & Bất biến Kiểm chứng

Crate [code/ch80/src/main.rs](./code/ch80/src/main.rs) tổ chức thành `7` phần gắn kết chặt chẽ qua `32` bài kiểm thử đơn vị:

1. **Phân cấp bộ nhớ (`MemoryTier`, `CACHE_LINE_BYTES = 64`)**: Đóng gói bảng chi phí chu kỳ `1..20_000_000` và kiểm chứng qua `2` test rằng độ trễ tăng đơn điệu nghiêm ngặt theo khoảng cách vật lý và `Ram / L1 == 75`.
2. **Mô phỏng Cache tập hợp liên kết (`CacheStats`, `CacheSim`)**: Quản lý `num_sets` tập hợp × `ways` đường thay thế theo LRU, tách riêng `compulsory_miss` khỏi `capacity_miss`. `6` test kiểm chứng từ hành vi nạp cả `64` byte trong một lần chạm, trượt `100%` ở bước nhảy `64` byte, đẩy dữ liệu vượt dung lượng, đến bất biến cân bằng bộ đếm (`hit_count + miss_count == access_count`, `compulsory_miss + capacity_miss == miss_count`).
3. **Cục bộ & Chia khối ma trận (`row_major_scan`, `col_major_scan`, `matmul_naive`, `blocked_matmul`)**: `5` test chứng minh duyệt hàng chịu đúng `n*n/8` lần trượt với `f64`, giảm một nửa số lần trượt khi đổi sang `f32`, cả hai thứ tự chạm đúng cùng số ô, và chia khối giảm mạnh số lần trượt trong khi vẫn thực hiện chính xác `2 * n^3` phép truy cập.
4. **Dự đoán rẽ nhánh (`MISPREDICT_PENALTY = 18`, `BranchPredictor`, `branch_taken_count`, `branch_not_taken_count`)**: `6` test kiểm chứng tính trễ 2-bit chống `1` lần chệch, gần như `0` sai trên nhánh luôn nhảy, `> 40%` sai trên mẫu luân phiên, chênh lệch `> 20×` giữa mảng sắp xếp vs ngẫu nhiên, và bản không nhánh cho kết quả giống hệt với `0` chu kỳ lãng phí.
5. **Song song mức lệnh (`IlpAnalysis`, `analyze_single_accumulator`, `analyze_multi_accumulator`, `sum_single`, `sum_multi`)**: `5` test xác nhận 1 bộ tích lũy kẹt ở `ILP = 1.0`, nhiều bộ tích lũy nâng ILP lên `> 3.9`, độ rộng CPU chặn dưới chu kỳ tối thiểu tại `n / width`, và `sum_multi` cho tổng số nguyên chính xác trên mọi `k` lẫn lát cắt rỗng.
6. **SIMD & Phần dư (`SimdAnalysis`, `simd_analysis`, `batch_add_array`)**: `6` test kiểm chứng tăng tốc đúng bằng `vector_width` khi chia hết, phần dư làm tụt tốc độ tăng tốc, mảng `7` phần tử trên `8` làn không tăng tốc, an toàn trước biên `vector_width = 0` và mảng rỗng, và `batch_add_array` khớp cộng vô hướng trên mọi chiều rộng lẫn lát cắt độ dài lệch nhau.
7. **Sinh dữ liệu tất định (`gen_data`)**: `2` test kiểm chứng tính tái lập theo `seed` và phân bố cân bằng `50/50` quanh ngưỡng `128`.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc --edition 2024`

Khi viết mã tối ưu CPU, sắp xếp dữ liệu, đánh chỉ mục dòng cache hoặc tách nhiều làn tích lũy trong Rust 2024, bạn sẽ thường xuyên gặp các lỗi biên dịch và bẫy tối ưu sau:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Hiện tượng | Nguyên nhân trong mã hiệu năng CPU | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0277` (`Ord`)** | ``the trait bound `f64: Ord` is not satisfied`` | Gọi `.sort_unstable()` trên `&mut [f64]` để sắp dữ liệu cho bộ dự đoán nhánh — nhưng `NaN` khiến `f64` không cài `Ord`. | Dùng `.sort_unstable_by(f64::total_cmp)` để sắp xếp toàn phần tất định trên `f64`. |
| **`E0308` (`u64` vs `usize`)** | ``expected `usize`, found `u64``` | Trộn lẫn biến địa chỉ hoặc bộ đếm chu kỳ `u64` với chỉ mục lát cắt `usize` (ví dụ `let idx: usize = addr;` hoặc `scores[addr]`). | Ép kiểu hoặc kiểm tra tràn tường minh ở ranh giới bằng `usize::try_from(addr)` / `.try_into()`. |
| **`E0499` (Double `&mut`)** | ``cannot borrow `acc[_]` as mutable more than once at a time`` | Tách tay hai tham chiếu khả biến `&mut acc[0]` và `&mut acc[1]` trong cùng mảng tích lũy để phá chuỗi phụ thuộc ILP. | Dùng `acc.split_at_mut(1)`, `.chunks_exact_mut(k)`, hoặc mảng tĩnh cục bộ `[f64; 4]` rồi ghi một lần cuối vòng. |
| **Benchmark chạy `0 ns`** | Thời gian đo bằng `0` dù xử lý triệu phần tử | LLVM nhận ra kết quả tổng không được dùng hoặc đầu vào là hằng số nên xóa trắng toàn bộ vòng lặp (*Dead-Code Elimination*). | Bọc đầu vào và đầu ra bằng `std::hint::black_box(...)` và kiểm chứng bằng `assert_eq!` trên kết quả thực tế. |
| **Lệch `==` với `f64` nhiều biến** | `assertion failed` giữa tổng 1 biến và 4 biến | Cộng `f64` không có tính kết hợp theo IEEE 754; thứ tự làm tròn 52-bit mantissa khác nhau. | So sánh bằng sai số tương đối/tuyệt đối `(a - b).abs() < eps` thay vì `==`. |
| **Bỏ sót phần tử đuôi SIMD** | Kết quả sai ở `n % w` phần tử cuối | Chia lô `0..(n / w) * w` để tăng tốc vector nhưng quên vòng lặp xử lý phần dư `n % w`. | Luôn dùng `.chunks_exact(w)` kèm `.remainder()`, hoặc thêm vòng lặp `full_end..n` như `batch_add_array`. |

### Chẩn đoán thực tế từ `rustc --edition 2024`

Khi cố dùng `.sort_unstable()` trên lát cắt `f64` (`E0277`), gán địa chỉ `u64` sang chỉ mục `usize` (`E0308`), và mượn khả biến hai làn từ cùng một mảng bộ tích lũy (`E0499`):

```rust,ignore
fn sort_and_index(scores: &mut [f64], addr: u64) -> f64 {
    scores.sort_unstable();
    let idx: usize = addr;
    scores[idx]
}

fn unroll_two_lanes(acc: &mut [f64], a: f64, b: f64) {
    let lane0 = &mut acc[0];
    let lane1 = &mut acc[1];
    *lane0 += a;
    *lane1 += b;
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0277]: the trait bound `f64: Ord` is not satisfied
    --> <anon>:2:12
     |
   2 |     scores.sort_unstable();
     |            ^^^^^^^^^^^^^ the trait `Ord` is not implemented for `f64`
     |
     = help: the following other types implement trait `Ord`:
               i128
               i16
               i32
               i64
               i8
               isize
               u128
               u16
             and 4 others
note: required by a bound in `core::slice::<impl [T]>::sort_unstable`

error[E0308]: mismatched types
 --> <anon>:3:22
  |
3 |     let idx: usize = addr;
  |              -----   ^^^^ expected `usize`, found `u64`
  |              |
  |              expected due to this
  |
help: you can convert a `u64` to a `usize` and panic if the converted value doesn't fit
  |
3 |     let idx: usize = addr.try_into().unwrap();
  |                          ++++++++++++++++++++

error[E0499]: cannot borrow `acc[_]` as mutable more than once at a time
 --> <anon>:3:17
  |
2 |     let lane0 = &mut acc[0];
  |                 ----------- first mutable borrow occurs here
3 |     let lane1 = &mut acc[1];
  |                 ^^^^^^^^^^^ second mutable borrow occurs here
4 |     *lane0 += a;
  |     ----------- first borrow later used here
  |
  = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices
```

Notice how `rustc` not only catches the type and borrow violations at compile time, it also points straight to the zero-cost safe solution: `.split_at_mut(...)` (or `.chunks_exact_mut(...)`) proves to both the borrow checker and LLVM that `lane0` and `lane1` never alias in memory.

### Thực nghiệm đo đạc thực tế trên phần cứng (`code/ch80_simd_bench`)

Companion crate `code/ch80_simd_bench` dùng trực tiếp `std::arch` (`x86_64` AVX2+FMA 8 làn `f32x8` hoặc `aarch64` NEON 4 làn `f32x4`) và `std::hint::black_box` để đo trên phần cứng thật bằng `cargo run --release -p ch80_simd_bench` (`arch=x86_64`, `simd_backend=x86_64-avx2-fma-8x32`):

| Thử nghiệm thực tế (`--release`) | Đường cơ sở (Scalar / Unpadded / Branchy) | Bản tối ưu phần cứng (`std::arch` / `align(64)` / `SoA` / Branchless) | Kết quả đo thật |
|---|---|---|---|
| **Tích vô hướng vector 65.536 `f32`** | `38.810 ms` (vòng lặp scalar) | `6.136 ms` (`AVX2 + FMA` 8 làn) | **Nhanh hơn `6.33×`** |
| **Quét bộ nhớ `AoS` vs `SoA` (131.072 mục)** | `38.847 ms` (lẫn đệm lạnh) | `9.007 ms` (tách cột liền kề) | **Nhanh hơn `4.31×`** |
| **Chia sẻ giả 2 luồng OS (`2M` lần/luồng)** | `70.496 ms` (chung dòng 64B) | `11.598 ms` (`#[repr(C, align(64))]`) | **Nhanh hơn `6.08×`** |
| **Lọc ngưỡng 50% ngẫu nhiên** | `10.455 ms` (`if x > thresh`) | `10.383 ms` (`mask * x`) | **`1.01×`** (LLVM tự sinh lệnh `cmov` ở `-O3`!) |

Kết quả phép đo thứ tư là bài học kỹ nghệ quan trọng: **luôn đo lại trên bản `--release` thay vì đoán mò**. Với biểu thức tích lũy đơn giản `if x > thresh { acc += x; }`, trình tối ưu hóa LLVM của Rust ở chế độ phát hành đã tự chuyển nhánh nhảy thành lệnh điều kiện không rẽ nhánh `cmov`; bạn chỉ cần viết phiên bản branchless tường minh khi phần thân nhánh phức tạp hơn hoặc khi kiểm tra hợp ngữ thấy nhánh nhảy vẫn còn.

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 Điểm cốt lõi cần ghi nhớ

1. **RAM chậm hơn Cache L1 khoảng `75` lần (`300` vs `4` chu kỳ)**: Tổ chức dữ liệu liền kề và đúng thứ tự truy cập thường mang lại tốc độ vượt trội hơn việc thay đổi công thức tính toán cùng Big-O.
2. **Dòng cache `64` byte là đơn vị thật và tập hợp liên kết có thể gây xung đột**: Duyệt theo hàng dùng hết cả `8` phần tử `f64`, duyệt theo cột lãng phí `87,5%`, còn bước nhảy lũy thừa 2 (`4.096` byte) cần đệm `+1` phần tử/hàng để tránh dồn hết vào cùng một tập hợp cache.
3. **Chia khối giữ nguyên số phép tính nhưng giảm trượt cache theo cấp số nhân**: Đưa tập làm việc lọt vào L1 qua `blocked_matmul` giúp cắt tới `94%` số lần trượt cache trên cùng `2n^3` phép truy cập.
4. **Dự đoán rẽ nhánh thắng trên dữ liệu có quy luật, mã không rẽ nhánh thắng trên dữ liệu hỗn loạn**: Sắp xếp trước hoặc loại bỏ nhánh giúp tránh hình phạt `~18` chu kỳ xả đường ống và mở khóa vector hóa SIMD.
5. **Tách nhiều bộ tích lũy phá chuỗi phụ thuộc ILP, còn `.chunks_exact(w)` + `.remainder()` giúp SIMD an toàn**: Vì cộng `f64` theo chuẩn IEEE 754 không kết hợp, lập trình viên cần chủ động tách `4–8` làn tích lũy và luôn xử lý phần dư `n % w`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Chuyển vị ma trận thân thiện Cache & Kích thước khối tối ưu)**:
   Trong phép chuyển vị $R = A^T$ (`r[j * n + i] = a[i * n + j]`), dù viết vòng `i-j` hay `j-i` thì một phía vẫn luôn truy cập theo cột!
   - Cài đặt `pub fn transpose_naive(a: &[f64], n: usize) -> Vec<f64>` và phiên bản chia khối `pub fn transpose_blocked(a: &[f64], n: usize, block: usize) -> Vec<f64>` (nhớ bảo vệ `block.max(1)` và xử lý sạch khi `n` không chia hết cho `block`).
   - Cài đặt `pub fn optimal_transpose_block(l1_bytes: usize) -> usize` sao cho 2 khối vuông $B \times B$ `f64` (đọc + ghi) nằm vừa `l1_bytes` ($2 \cdot B^2 \cdot 8 \le L_1$), làm tròn xuống lũy thừa 2 gần nhất không nhỏ hơn `8` để tránh xung đột tập hợp và khớp dòng cache.
   - Viết `#[test]` và `fn main()` kiểm chứng kết quả khớp tuyệt đối trên $n = 33$ (không chia hết cho `16`) và $n = 64$, kèm `optimal_transpose_block(32 * 1024) == 32`.

2. **Bài tập 2 (Trung bình — Tổng tiền tố Song song Hillis–Steele & Chia khối)**:
   Tổng tiền tố (*prefix sum*) $s_i = \sum_{j=0}^{i} a_j$ tưởng như tuần tự tuyệt đối vì `s[i] = s[i - 1] + a[i]`.
   - Cài đặt `pub fn prefix_sum_sequential(a: &[f64]) -> Vec<f64>`, `pub fn prefix_sum_scan(a: &[f64]) -> Vec<f64>` (thuật toán **Hillis–Steele** rút độ sâu phụ thuộc từ $n$ xuống $\lceil \log_2 n \rceil$ bước dịch-cộng), và `pub fn prefix_sum_blocked(a: &[f64], block: usize) -> Vec<f64>` (quét độc lập từng khối rồi cộng bù `carry` liên khối, an toàn tuyệt đối với lát cắt rỗng và `block == 0`).
   - Viết `#[test]` và `fn main()` đối chiếu cả ba hàm trên các kích thước `0`, `1`, `7` và `103` phần tử.

3. **Bài tập 3 (Nâng cao — Động cơ Chẩn đoán & Tối ưu Vi kiến trúc `CpuBottleneckTriage`)**:
   Tích hợp trực tiếp các thành phần từ crate `ch80` (`CacheSim`, `BranchPredictor`, `row_major_scan`, `col_major_scan`, `branch_taken_count`, `branch_not_taken_count`, `analyze_single_accumulator`, `analyze_multi_accumulator`, `simd_analysis`, `gen_data`, `MemoryTier`) để mô phỏng bài **LeetCPU #5 (Bottleneck Triage — Diagnose and Fix)**:
   - Định nghĩa `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum BottleneckKind { MemoryBound, BranchBound, DependencyBound, Balanced }` và `pub struct TriageReport { pub cache_cycles: u64, pub branch_waste_cycles: u64, pub compute_cycles: u64, pub dominant: BottleneckKind }`.
   - Cài đặt `pub fn triage_kernel(n_matrix: usize, col_major: bool, branchy_shuffled: bool, accumulators: u64, width: u64, data: &[i32]) -> TriageReport`: dùng `CacheSim::new(32 * 1024, 8)` chạy `col_major_scan` (hoặc `row_major_scan`) trên ma trận `n_matrix × n_matrix` `f64` để lấy `cache_cycles = cache.stats.total_cycles()`; dùng `BranchPredictor` chạy `branch_taken_count(data, 128, ...)` nếu `branchy_shuffled` là `true` (ngược lại chạy `branch_not_taken_count` → `branch_waste_cycles = 0`); dùng `analyze_single_accumulator` (nếu `accumulators <= 1`) hoặc `analyze_multi_accumulator` (nếu `accumulators > 1`) trên `1_000_000` phần tử với độ rộng `width` để lấy `compute_cycles`; xác định `dominant` dựa trên thành phần chu kỳ lớn nhất (hoặc `Balanced` khi cả `cache_cycles`, `branch_waste_cycles` không vượt trội và `accumulators >= width`).
   - Viết `#[test]` và `fn main()` chứng minh chuyển đổi từ kịch bản tệ (`col_major=true, branchy_shuffled=true, accumulators=1`) sang kịch bản đã tối ưu (`col_major=false, branchy_shuffled=false, accumulators=4`) làm tổng chu kỳ giảm mạnh nhiều lần trong khi vẫn giữ nguyên kết quả phép đếm và sử dụng `simd_analysis` để kiểm tra khả năng vector hóa cuối đường ống.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Với `transpose_blocked`, dùng hai vòng lặp ngoài `(0..n).step_by(block.max(1))` cho `ii` và `jj`, giới hạn `(ii + step).min(n)` và `(jj + step).min(n)` để không bao giờ tràn chỉ số khi `n` không chia hết cho `block`. Với `optimal_transpose_block(l1_bytes)`, tính `raw = ((l1_bytes as f64 / 16.0).sqrt() as usize).max(8)`, sau đó hạ xuống lũy thừa của 2 lớn nhất không vượt quá `raw` bằng `1usize << (usize::BITS - 1 - raw.leading_zeros())`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn transpose_naive(a: &[f64], n: usize) -> Vec<f64> {
    assert_eq!(a.len(), n * n);
    let mut r = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            r[j * n + i] = a[i * n + j]; // ghi theo cột → dễ trượt cache mỗi phần tử
        }
    }
    r
}

pub fn transpose_blocked(a: &[f64], n: usize, block: usize) -> Vec<f64> {
    assert_eq!(a.len(), n * n);
    let step = block.max(1);
    let mut r = vec![0.0; n * n];
    for ii in (0..n).step_by(step) {
        for jj in (0..n).step_by(step) {
            let end_i = (ii + step).min(n);
            let end_j = (jj + step).min(n);
            for i in ii..end_i {
                for j in jj..end_j {
                    r[j * n + i] = a[i * n + j];
                }
            }
        }
    }
    r
}

/// Kích thước khối tối ưu dạng lũy thừa 2: hai khối B×B (đọc + ghi) vừa lọt L1.
pub fn optimal_transpose_block(l1_bytes: usize) -> usize {
    let raw = ((l1_bytes as f64 / 16.0).sqrt() as usize).max(8);
    1usize << (usize::BITS - 1 - raw.leading_zeros())
}

#[test]
fn blocked_transpose_matches_naive_and_picks_power_of_two_block() {
    for n in [0usize, 1, 33, 64] {
        let a: Vec<f64> = (0..n * n).map(|x| x as f64 * 1.5).collect();
        let expected = transpose_naive(&a, n);
        assert_eq!(transpose_blocked(&a, n, 16), expected);
    }
    assert_eq!(optimal_transpose_block(32 * 1024), 32);
    assert_eq!(optimal_transpose_block(16 * 1024), 32);
    assert_eq!(optimal_transpose_block(4 * 1024), 16);
}

fn main() {
    let n = 64;
    let a: Vec<f64> = (0..n * n).map(|x| x as f64).collect();
    let blk = optimal_transpose_block(32 * 1024);
    let t1 = transpose_naive(&a, n);
    let t2 = transpose_blocked(&a, n, blk);
    assert_eq!(t1, t2);
    println!("Bài tập 1 OK: block tối ưu cho L1 32KB = {blk}, chuyển vị {n}x{n} khớp 100%.");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Trong `prefix_sum_scan`, ở mỗi bước `step = 1, 2, 4, ... < n`, bắt buộc phải duyệt `for i in (step..n).rev()` từ phải sang trái để phép gộp `r[i] += r[i - step]` không đọc nhầm giá trị đã bị cập nhật ở cùng tầng. Trong `prefix_sum_blocked`, dùng `let step = block.max(1);` và kiểm tra `if let Some(&last) = c.last() { carry = last; }` để không bao giờ panic khi `a` rỗng.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn prefix_sum_sequential(a: &[f64]) -> Vec<f64> {
    let mut r = Vec::with_capacity(a.len());
    let mut s = 0.0;
    for &x in a {
        s += x;
        r.push(s);
    }
    r
}

/// Quét Hillis–Steele: độ sâu chỉ ⌈log₂(n)⌉ bước, mỗi bước các phần tử độc lập nhau.
pub fn prefix_sum_scan(a: &[f64]) -> Vec<f64> {
    let mut r = a.to_vec();
    let n = r.len();
    let mut step = 1;
    while step < n {
        for i in (step..n).rev() {
            r[i] += r[i - step];
        }
        step *= 2;
    }
    r
}

/// Chia khối: quét cục bộ song song từng khối rồi cộng bù phần mang liên khối.
pub fn prefix_sum_blocked(a: &[f64], block: usize) -> Vec<f64> {
    let step = block.max(1);
    let mut r = a.to_vec();
    for c in r.chunks_mut(step) {
        let mut s = 0.0;
        for x in c.iter_mut() {
            s += *x;
            *x = s;
        }
    }
    let mut carry = 0.0;
    for c in r.chunks_mut(step) {
        for x in c.iter_mut() {
            *x += carry;
        }
        if let Some(&last) = c.last() {
            carry = last;
        }
    }
    r
}

#[test]
fn hillis_steele_and_blocked_prefix_sum_match_sequential() {
    for n in [0usize, 1, 7, 103] {
        let a: Vec<f64> = (1..=n).map(|x| x as f64).collect();
        let seq = prefix_sum_sequential(&a);
        let scan = prefix_sum_scan(&a);
        let blk = prefix_sum_blocked(&a, 16);
        assert_eq!(scan.len(), seq.len());
        assert_eq!(blk.len(), seq.len());
        for i in 0..n {
            assert!((scan[i] - seq[i]).abs() < 1e-9);
            assert!((blk[i] - seq[i]).abs() < 1e-9);
        }
    }
}

fn main() {
    let a: Vec<f64> = (1..=103).map(|x| x as f64).collect();
    let scan = prefix_sum_scan(&a);
    let blk = prefix_sum_blocked(&a, 16);
    assert_eq!(scan.last(), blk.last());
    println!("Bài tập 2 OK: tổng tiền tố 1..=103 = {:.0}.", blk.last().copied().unwrap_or(0.0));
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Nhờ `mod sol` kế thừa toàn bộ thành phần công khai của `code/ch80/src/main.rs`, bạn có thể gọi thẳng `CacheSim::new(32 * 1024, 8)`, `col_major_scan`, `row_major_scan`, `BranchPredictor::new()`, `branch_taken_count`, `branch_not_taken_count`, `analyze_single_accumulator`, `analyze_multi_accumulator`, `simd_analysis` và `gen_data`. Để phân loại `BottleneckKind`: so sánh ba giá trị `(cache_cycles, branch_waste_cycles, compute_cycles)`; nếu tác vụ đã tối ưu đủ (`!col_major && !branchy_shuffled && accumulators >= width`) và không thành phần trễ bất thường nào áp đảo, có thể gắn `BottleneckKind::Balanced` hoặc chọn hạng mục chi phí chu kỳ cao nhất làm nút thắt chính khi có lỗi hiệu năng.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottleneckKind {
    MemoryBound,
    BranchBound,
    DependencyBound,
    Balanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriageReport {
    pub cache_cycles: u64,
    pub branch_waste_cycles: u64,
    pub compute_cycles: u64,
    pub dominant: BottleneckKind,
}

impl TriageReport {
    pub fn total_cycles(&self) -> u64 {
        self.cache_cycles + self.branch_waste_cycles + self.compute_cycles
    }
}

pub fn triage_kernel(
    n_matrix: usize,
    col_major: bool,
    branchy_shuffled: bool,
    accumulators: u64,
    width: u64,
    data: &[i32],
) -> TriageReport {
    let mut cache = CacheSim::new(32 * 1024, 8);
    if col_major {
        col_major_scan(&mut cache, n_matrix, 8);
    } else {
        row_major_scan(&mut cache, n_matrix, 8);
    }
    let cache_cycles = cache.stats.total_cycles();

    let branch_waste_cycles = if branchy_shuffled {
        let mut pred = BranchPredictor::new();
        branch_taken_count(data, 128, &mut pred);
        pred.wasted_cycles()
    } else {
        let _ = branch_not_taken_count(data, 128);
        0
    };

    let ilp = if accumulators <= 1 {
        analyze_single_accumulator(1_000_000, width)
    } else {
        analyze_multi_accumulator(1_000_000, accumulators, width)
    };
    let compute_cycles = ilp.estimated_cycles;

    let dominant = if !col_major && !branchy_shuffled && accumulators >= width {
        BottleneckKind::Balanced
    } else if cache_cycles >= branch_waste_cycles && cache_cycles >= compute_cycles {
        BottleneckKind::MemoryBound
    } else if branch_waste_cycles >= cache_cycles && branch_waste_cycles >= compute_cycles {
        BottleneckKind::BranchBound
    } else {
        BottleneckKind::DependencyBound
    };

    TriageReport {
        cache_cycles,
        branch_waste_cycles,
        compute_cycles,
        dominant,
    }
}

#[test]
fn bottleneck_triage_identifies_bottlenecks_and_verifies_fix_speedup() {
    let data = gen_data(100_000, 42);

    let mem_bad = triage_kernel(256, true, false, 4, 4, &data);
    assert_eq!(mem_bad.dominant, BottleneckKind::MemoryBound);

    let branch_bad = triage_kernel(64, false, true, 4, 4, &data);
    assert_eq!(branch_bad.dominant, BottleneckKind::BranchBound);

    let dep_bad = triage_kernel(64, false, false, 1, 4, &data);
    assert_eq!(dep_bad.dominant, BottleneckKind::DependencyBound);

    let optimal = triage_kernel(256, false, false, 4, 4, &data);
    assert_eq!(optimal.dominant, BottleneckKind::Balanced);
    assert!(mem_bad.total_cycles() > optimal.total_cycles() * 5);

    let simd = simd_analysis(100_000, 8);
    assert_eq!(simd.remainder_elements, 0);
    assert!((simd.theoretical_speedup - 8.0).abs() < 1e-9);
}

fn main() {
    let data = gen_data(100_000, 42);
    let before = triage_kernel(256, true, true, 1, 4, &data);
    let after = triage_kernel(256, false, false, 4, 4, &data);
    println!(
        "Bài tập 3 OK: tổng chu kỳ giảm từ {} ({:?}) xuống {} ({:?}) — nhanh gấp {:.2}×.",
        before.total_cycles(),
        before.dominant,
        after.total_cycles(),
        after.dominant,
        before.total_cycles() as f64 / after.total_cycles() as f64
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Ulrich Drepper — *What Every Programmer Should Know About Memory* (Red Hat, 2007): Cache lines, Prefetching, False Sharing & AoS vs SoA.
2. David B. Kirk & Wen-mei W. Hwu — *Programming Massively Parallel Processors (PMPP)*, 4th ed. (Morgan Kaufmann, 2022): SIMT Warps, Coalesced Access & Shared Memory Bank Conflicts.
3. Agner Fog — *Optimizing Subroutines in Assembly Language & Microarchitecture* & *LeetCPU / LeetGPU Public Challenge Taxonomies*.
