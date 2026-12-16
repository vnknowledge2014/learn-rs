# Chương 60: Khoa học máy tính — Quy hoạch động, Quay lui, Tham lam & Lý thuyết số (Algorithm Design Paradigms)

## Giới thiệu & Mục tiêu học tập

Từ [Chương 25](./chuong_25.md) đến [Chương 30](./chuong_30.md), bạn đã làm chủ những cấu trúc dữ liệu nền tảng như mảng liên tiếp, ngăn xếp, hàng đợi, cây tìm kiếm, đồ thị và bảng băm. Tuy nhiên, trong kỹ nghệ phần mềm hệ thống, các bài toán tối ưu hóa tài nguyên, mật mã học, lập lịch tác vụ hay phỏng vấn kỹ thuật chuyên sâu hiếm khi dừng lại ở việc gọi đúng một cấu trúc dữ liệu có sẵn. Ranh giới giữa một dịch vụ phản hồi trong vài micro-giây và một tiến trình treo cứng vì quá tải nằm ở tầng cao hơn: **các mô thức thiết kế thuật toán** (*Algorithm Design Paradigms*). Theo tinh thần thực chứng của [TheAlgorithms/Rust](https://github.com/TheAlgorithms/Rust), [LeetCode-in-Rust](https://github.com/LeetCode-in-Rust/LeetCode-in-Rust) và giáo trình [Rusty-CS](https://github.com/AbdesamedBendjeddou/Rusty-CS), điểm cốt lõi của chương này không phải là học thuộc lòng mã nguồn rời rạc, mà là khả năng **bóc tách cấu trúc toán học của bài toán** để ghép đúng mô thức giải vào mô hình bộ nhớ và sở hữu của Rust 2024.

Để thấy cái giá thực tế khi chọn nhầm mô thức thuật toán hoặc bỏ qua ràng buộc phần cứng và tràn số học, hãy nhìn vào ba sự cố sản xuất kinh điển sau đây:

1. **Bùng nổ Hàm mũ & Sập Độ trễ Dịch vụ (*Exponential Latency Collapse & ReDoS / OOM*)**: Một dịch vụ định giá lộ trình hoặc đối chiếu mẫu chuỗi cài đặt thuật toán đệ quy thô không ghi nhớ bài toán con, hoặc sử dụng bộ khớp mẫu quay lui mù quáng trước chuỗi đầu vào lặp dạng `"aaaa...aab"`. Độ phức tạp vọt từ $O(n)$ lên $O(2^n)$, khóa chết toàn bộ lõi CPU trong nhiều giây cho một yêu cầu nhỏ. Ở chiều ngược lại, một động cơ quy hoạch động thiếu kiểm soát giới hạn bảng cho phép kẻ gọi gửi yêu cầu sức chứa `amount = 10_000_000_000`, khiến hàm cấp phát ngay một vector hàng chục gigabyte và đánh sập tiến trình bằng lỗi cạn bộ nhớ (*OOM Kill*).
2. **Ảo giác Tham lam trong Phân bổ Tài nguyên (*Greedy Suboptimality Trap*)**: Một bộ đóng gói ngữ cảnh cho mô hình AI hoặc bộ lập lịch tài nguyên chọn chiến lược tham lam theo tỷ lệ *"giá trị trên từng đơn vị dung lượng"* cho bài toán các khối dữ liệu không thể cắt nhỏ (ba lô 0/1). Với ngưỡng dung lượng nhất định, bộ đóng gói bỏ lỡ tổ hợp lớn tối ưu và lãng phí tới 25–30% ngân sách đầu vào. Nghiêm trọng hơn, trong bài toán đổi tiền hoặc phân bổ khối kích thước cố định, tham lam theo mệnh giá lớn nhất có thể báo *"không giải được"* (`None`) dù tồn tại nghiệm hợp lệ hiển nhiên.
3. **Tràn số Trung gian, Hợp số Carmichael & Treo Chỉ số `0` (*Arithmetic Overflow, Pseudoprimes & BIT Infinite Loop*)**: Một mô-đun xác thực tự cài lũy thừa modulo cho RSA thực hiện phép nhân `(a * b) % m` trực tiếp trên `u64`, gây tràn số âm thầm ở chế độ release khi toán hạng vượt `2^32`, hoặc `panic!` chia cho `0` khi cấu hình truyền `modulo = 0`. Trong kiểm tra số nguyên tố, việc chỉ dùng phép thử Fermat bỏ lọt các hợp số Carmichael như `561` hoặc `1729`. Còn ở tầng cấu trúc dữ liệu, một cây Fenwick viết thiếu kiểm tra biên bị kẹt vào vòng lặp vô tận khi nhận chỉ số `0` vì phép tính dịch bit `0 + (0 & -0)` luôn trả về `0`.

Chương này dẫn dắt bạn xây dựng lại toàn bộ bộ công cụ thuật toán đa mô thức trong crate `code/ch60/src/main.rs` bằng **100% Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, `0` cảnh báo `dead_code` hay `clippy`). Kiến trúc được xây dựng trên nền tảng phần cứng và bộ nhớ đệm CPU từ [Chương 01](./chuong_01.md) và [Chương 05](./chuong_05.md), quy tắc sở hữu và vay mượn ở [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), xử lý lỗi toàn phần qua `Option`/`Result` ở [Chương 10](./chuong_10.md), [Chương 11](./chuong_11.md) và [Chương 13](./chuong_13.md), phân tích Big-O và mảng liên tiếp tại [Chương 25](./chuong_25.md) và [Chương 26](./chuong_26.md), ngăn xếp và bảng băm ở [Chương 28](./chuong_28.md) và [Chương 30](./chuong_30.md). Toàn bộ thuật ngữ chuyên ngành Việt–Anh được thống nhất theo [Bảng thuật ngữ](./GLOSSARY.md). Đồng thời, các mô-đun ở đây làm bệ phóng trực tiếp cho kiểm thử theo tính chất tại [Chương 55](./chuong_55.md), đóng gói ba lô ngữ cảnh AI ở [Chương 56](./chuong_56.md), phân tích dữ liệu tại [Chương 58](./chuong_58.md), mật mã chuỗi khối ở [Chương 70](./chuong_70.md) và tối ưu hóa phần cứng CPU tại [Chương 80](./chuong_80.md).

Mục tiêu học tập của chương này:
- Nhận diện cấu trúc bài toán để chọn đúng mô thức giữa quy hoạch động, quay lui, tham lam và lý thuyết số.
- Chuyển đổi đệ quy hàm mũ sang quy hoạch động ghi nhớ và bảng phẳng tối ưu bộ nhớ đệm CPU.
- Thiết kế quay lui cắt tỉa bằng mặt nạ bit giữ toàn bộ trạng thái trên thanh ghi thay vì Heap.
- Phân tích điều kiện chứng minh tham lam đúng và dựng phản ví dụ chỉ ra chỗ tham lam thất bại.
- Cài đặt Euclid mở rộng, sàng nguyên tố, lũy thừa modulo chống tràn số và kiểm tra nguyên tố Miller-Rabin.
- Triển khai so khớp chuỗi KMP, Rabin-Karp và cây Fenwick truy vấn đoạn không lỗi biên chỉ số không.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung bạn là kỹ sư trưởng phụ trách một **Trung tâm Điều vận & Mật mã Thành phố**, nơi mỗi ngày phải giải quyết sáu dạng bài toán hoàn toàn khác nhau: từ tính chi phí đường đi tiết kiệm nhất, xếp lịch phòng họp không trùng giờ, bố trí trạm phát sóng không nhiễu sóng nhau, bảo mật kênh liên lạc, dò mã hiệu trên băng chuyền cho tới thống kê sản lượng tức thời theo từng khung giờ.

```text
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│         HÌNH TƯỢNG: SÁU BỘ CÔNG CỤ TRONG TRUNG TÂM ĐIỀU VẬN & MẬT MÃ THÀNH PHỐ             │
├────────────────────────────────────────────────────────────────────────────────────────────┤
│ 1. QUY HOẠCH ĐỘNG (Sổ tay Ghi nhớ Liên hoàn)  │ 2. QUAY LUI (Thám hiểm Mê cung & Cắt dây)  │
│    • Tính chi phí ngày hôm nay dựa trên kết   │    • Thử rẽ trái -> đánh dấu ngã rẽ -> đi  │
│      quả đã ghi ở ngày hôm qua, không bao     │      tiếp; gặp tường cụt thì LÙI LẠI xóa   │
│      giờ bấm máy tính lại từ đầu.             │      dấu và thử nhánh khác.                │
│    • Chìa khóa: Hai bảng nhỏ trượt nối đuôi   │    • Chìa khóa: Cắt tỉa sớm ngay khi biết  │
│      giúp bàn làm việc chỉ cần 2 trang giấy!  │      nhánh đó không thể đủ chỉ tiêu!       │
├───────────────────────────────────────────────┼────────────────────────────────────────────┤
│ 3. THAM LAM (Chọn ngay thứ ngon nhất trước)   │ 4. LÝ THUYẾT SỐ (Đồng hồ Quay vòng 12h)    │
│    • Xếp phòng họp: luôn nhận cuộc họp KẾT    │    • Phép chia lấy dư giống kim đồng hồ    │
│      THÚC SỚM NHẤT -> chắc chắn tối ưu!       │      quay vòng không bao giờ tràn số.      │
│    • Đổi tiền: lấy tờ to nhất trước -> CÓ     │    • Số nguyên tố & Euclid mở rộng tạo ra  │
│      THỂ SAI (lấy 4+1+1=3 tờ thay vì 3+3=2)!  │      ổ khóa công khai & chìa khóa bí mật.  │
├───────────────────────────────────────────────┼────────────────────────────────────────────┤
│ 5. SO KHỚP CHUỖI KMP (Thước trượt Thông minh) │ 6. CÂY FENWICK (Sổ Tổng hợp Theo Nhóm 2^k) │
│    • Khi so sai một chữ ở giữa từ khóa,       │    • Thay vì cộng lại từng giờ từ sáng tới │
│      KHÔNG lùi mắt lại đầu băng chuyền; chỉ   │      chiều, sổ tách thành các hộp 1, 2, 4  │
│      trượt thước khớp vào phần đuôi đã trùng. │      8 giờ -> cộng & sửa chỉ mất vài bước! │
└───────────────────────────────────────────────┴────────────────────────────────────────────┘
```

Sáu mô hình tư duy trực quan trên lý giải vì sao không tồn tại một *"thuật toán vạn năng"* duy nhất, mà mọi thiết kế đều xoay quanh **bốn câu hỏi phân loại cốt lõi**:

| Dấu hiệu nhận diện trong đề bài | Mô thức tương ứng | Lý do chọn lọc cốt lõi |
|---|---|---|
| Bài toán lớn tách thành bài toán con **chồng lặp** và có **cấu trúc con tối ưu** | **Quy hoạch động (*Dynamic Programming*)** | Tính mỗi trạng thái đúng một lần rồi lưu lại; biến độ phức tạp $O(2^n)$ thành đa thức |
| Phải **tìm mọi cấu hình**, hoặc thỏa mãn hệ ràng buộc tổ hợp phức tạp như N-Queens, Sudoku | **Quay lui (*Backtracking*)** | Khám phá cây quyết định theo chiều sâu trên một bản nháp dùng chung và cắt tỉa sớm nhánh hỏng |
| Lựa chọn **tốt nhất ngay trước mắt** thu hẹp bài toán về bài toán con cùng dạng mà không cần quay lại | **Tham lam (*Greedy*)** | Cực nhanh $O(N \log N)$, nhưng **chỉ an toàn** khi chứng minh được tính chất tham lam (hoán đổi) |
| Liên quan ước chung, đồng dư thức, nghịch đảo modulo, số nguyên tố lớn | **Lý thuyết số (*Number Theory*)** | Khai thác tính chất đại số vòng $\mathbb{Z}_m$ để đạt tốc độ $O(\log n)$ thay cho quét tuyến tính |
| Tìm kiếm mẫu cố định trên luồng ký tự dài mà không được phép lùi con trỏ văn bản | **KMP / Rabin-Karp** | Tránh bẫy $O(N \cdot M)$ bằng bảng tiền tố tự động (KMP) hoặc băm cuộn (Rabin-Karp) |
| Mảng biến thiên liên tục (cập nhật điểm) xen kẽ truy vấn tổng tiền tố / tổng đoạn | **Cây Fenwick (*Binary Indexed Tree*)** | Cân bằng hoàn hảo cập nhật và truy vấn trong $O(\log N)$ chỉ với một mảng phẳng $O(N)$ |

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Quy hoạch động (*Dynamic Programming*): Đồ thị DAG Bài toán con, Bộ nhớ đệm CPU & Ba lô 0/1

#### 1.1. Hai điều kiện cần và chuyển hóa từ Cây đệ quy sang Đồ thị DAG

Một bài toán có thể giải bằng quy hoạch động khi và chỉ khi nó đồng thời sở hữu hai tính chất:
1. **Bài toán con chồng lặp (*Overlapping Subproblems*)**: Trong quá trình phân rã bài toán lớn, cùng một trạng thái con bị yêu cầu lặp đi lặp lại rất nhiều lần. Với hàm Fibonacci ngây thơ `fib_naive(n)`, mỗi lời gọi tách đôi thành `fib(n - 1)` và `fib(n - 2)`, dựng nên một cây nhị phân có số nút tăng theo tỷ lệ vàng $O(\varphi^n)$ với $\varphi \approx 1,618$. Để tính `fib_naive(30)`, CPU phải thực hiện tới `2.692.537` lời gọi hàm đệ quy — trong đó riêng `fib(2)` bị tính đi tính lại hơn nửa triệu lần trên ngăn xếp (*Call Stack*)! Tới `n = 50`, cây gọi hàm phình lên hàng chục tỷ nút.
2. **Cấu trúc con tối ưu (*Optimal Substructure*)**: Lời giải tối ưu của trạng thái cha được tổng hợp trực tiếp từ lời giải tối ưu của các trạng thái con, hoàn toàn độc lập với lịch sử cách đi tới trạng thái con đó (tính chất Markov).

Nhờ hai tính chất này, cây gọi hàm bùng nổ $O(\varphi^n)$ thực chất sụp xuống thành một **Đồ thị Có hướng Không chu trình (DAG — *Directed Acyclic Graph*)** gồm đúng $n + 1$ đỉnh phân biệt từ $0$ đến $n$. Hai cách cài đặt quy hoạch động tương ứng với hai cách duyệt chính DAG này:
- **Ghi nhớ từ trên xuống (*Top-Down Memoization*, `fib_memo`)**: Giữ nguyên cấu trúc đệ quy tự nhiên từ đỉnh lớn $n$, nhưng gắn thêm một bảng tra cứu (`cache: &mut [Option<u64>]`). Trước khi tính bất kỳ nút nào, hàm kiểm tra xem kết quả đã có trong bảng chưa. Nếu bài toán có nhiều trạng thái không bao giờ chạm tới, top-down tiết kiệm công tính những trạng thái đó, nhưng phải trả chi phí khung ngăn xếp (*Stack Frame*) cho đệ quy và nguy cơ tràn ngăn xếp (*Stack Overflow*) nếu chiều sâu $n$ lên tới hàng trăm nghìn.
- **Lập bảng từ dưới lên (*Bottom-Up Tabulation*, `fib_dp`, `coin_change_plan`)**: Đảo ngược thứ tự để duyệt DAG theo **thứ tự tô-pô** từ bài toán con nhỏ nhất lên đích cuối cùng bằng vòng lặp phẳng. Cách này triệt tiêu 100% chi phí gọi hàm đệ quy, cho phép tái sử dụng bộ nhớ qua kỹ thuật đệm cuộn (*Rolling Buffer*), và giúp phần cứng nạp bộ nhớ đệm tuần tự đạt tốc độ tối đa.

#### 1.2. Bố cục Bộ nhớ Đệm CPU: `Vec<Vec<usize>>` vs Mảng phẳng 1D vs Đệm cuộn 2 Hàng

Một sai lầm rất hay gặp khi viết quy hoạch động hai chiều trong Rust — chẳng hạn bài toán **Dãy con chung dài nhất (LCS — *Longest Common Subsequence*)** — là viết `let mut dp = vec![vec![0usize; n + 1]; m + 1];`. Trên lý thuyết Big-O, cách viết đó vẫn là $O(m \cdot n)$ thời gian và không gian. Nhưng dưới góc nhìn phần cứng CPU ([Chương 01](./chuong_01.md) và [Chương 80](./chuong_80.md)), cấu trúc `Vec<Vec<usize>>` mang theo ba gánh nặng nặng nề:
1. **Rò rỉ Cấp phát Heap**: Nếu $m = 2000$, hệ thống phải gọi bộ cấp phát bộ nhớ tới `2001` lần tách biệt (`1` cho vector ngoài và `2000` cho từng vector hàng).
2. **Truy cập Gián tiếp Hai lần Con trỏ (*Pointer Chasing*)**: Mỗi biểu thức `dp[i][j]` buộc CPU phải nạp con trỏ hàng `dp[i]` trước rồi mới cộng độ dời `j` để nạp phần tử — phá vỡ sự liên tục vùng nhớ giữa các hàng kế tiếp.
3. **Lãng phí Dung lượng Cache L1/L2**: Nếu chỉ cần trả về **độ dài** LCS mà không cần dựng lại chuỗi, mỗi hàng mới `curr` chỉ đọc duy nhất hàng ngay phía trên `prev`. Việc giữ toàn bộ `2000` hàng trước đó trong RAM biến một bài toán chỉ cần vài kilobyte (nằm gọn hoàn toàn trong **L1 Data Cache 32 KB**!) thành bảng hàng chục megabyte gây trượt cache liên miên.

Trong crate `code/ch60/src/main.rs`, hai hàm LCS minh họa trực tiếp hai tầng tối ưu hóa bộ nhớ chuẩn mực:
- `longest_common_subsequence` chỉ giữ đúng **hai vector 1 chiều `prev` và `curr`** có kích thước bằng `short.len() + 1` (tức luôn chọn chuỗi ngắn hơn làm chiều ngang để thu nhỏ không gian xuống $O(\min(m, n))$), rồi hoán đổi hai con trỏ béo (*Fat Pointer*, chỉ `24` byte trên Stack!) bằng `std::mem::swap(&mut prev, &mut curr)` sau mỗi ký tự của chuỗi dài — không hề di chuyển hay sao chép byte nào trên Heap!
- `lcs_reconstruct` khi cần truy vết để khôi phục chính xác chuỗi con chung dài nhất, dùng một **mảng phẳng một chiều duy nhất** `vec![0usize; (m + 1) * (n + 1)]` truy cập qua chỉ số `i * cols + j`, giảm số lần `malloc` từ `m + 1` xuống đúng `1` lần duy nhất.

#### 1.3. Giải phẫu Vòng lặp Ngược trong Ba lô 0/1 & Phòng thủ Tràn bộ nhớ

Ở bài toán **Ba lô 0/1 (*0/1 Knapsack*)**, ta có $n$ món hàng với trọng lượng $w_i$ và giá trị $v_i$, sức chứa tối đa $W$. Nếu nén bảng hai chiều `dp[i][cap]` xuống còn một mảng 1 chiều `dp[cap]`, thứ tự duyệt `cap` quyết định **toàn bộ ngữ nghĩa đúng sai của thuật toán**:

```text
TRUY VẾT CHUYỂN TRẠNG THÁI `knapsack_01`: VÒNG LẶP XUÔI (SAI 0/1) VS VÒNG LẶP NGƯỢC (ĐÚNG 0/1)
──────────────────────────────────────────────────────────────────────────────────────────────
Ví dụ: 1 món hàng duy nhất có trọng lượng w = 2, giá trị v = 10; sức chứa W = 5.
Khởi tạo trước khi xét món này: dp = [0, 0, 0, 0, 0, 0]  (tương ứng hàng i - 1)

[A] DUYỆT XUÔI `for cap in 2..=5` (SAI! Tự biến thành Ba lô Không giới hạn / Unbounded!):
    • cap = 2: đọc dp[2 - 2] = dp[0] (0)   -> ghi dp[2] = 10
    • cap = 3: đọc dp[3 - 2] = dp[1] (0)   -> ghi dp[3] = 10
    • cap = 4: đọc dp[4 - 2] = dp[2] (10!) -> ghi dp[4] = 20  <-- ĐÃ ĐỌC GIÁ TRỊ MỚI CỦA HÀNG i!
                                                                   Món w=2 bị nhặt TỚI 2 LẦN!

[B] DUYỆT NGƯỢC `for cap in (2..=5).rev()` (ĐÚNG 0/1! Mỗi món tối đa 1 lần):
    • cap = 5: đọc dp[5 - 2] = dp[3] (vẫn là 0 từ hàng i - 1!) -> ghi dp[5] = 10
    • cap = 4: đọc dp[4 - 2] = dp[2] (vẫn là 0 từ hàng i - 1!) -> ghi dp[4] = 10
    • cap = 3: đọc dp[3 - 2] = dp[1] (vẫn là 0 từ hàng i - 1!) -> ghi dp[3] = 10
    • cap = 2: đọc dp[2 - 2] = dp[0] (vẫn là 0 từ hàng i - 1!) -> ghi dp[2] = 10
    -> Mọi ô đọc `dp[cap - w]` đều nằm bên TRÁI `cap`, chưa bị ghi đè ở lượt i!

VẾT QUYỀN SỞ HỮU [R W O] TRONG `knapsack_01_plan(weights, values, capacity)`
    • `weights: &[u64]`, `values: &[u64]`: [R - -] (mượn bất biến song song, kiểm length == trước)
    • `dp: Vec<u64>` (1 khối phẳng `(n + 1) * (W + 1)`): [R W O] cục bộ (chặn <= MAX_DP_CELLS)
    • `checked_add` trên mỗi ô: phát hiện tràn `u64` thay vì panic hoặc wrap âm thầm!
    • Pha truy vết ngược `for i in (0..n).rev()`: so `dp[(i+1)*stride + rem] != dp[i*stride + rem]`
      -> đẩy chỉ số `i` vào `chosen_indices: Vec<usize>`, rồi `.reverse()` -> trả `KnapsackPlan`.
```

Hai lớp phòng thủ kỹ nghệ bắt buộc trong `dp` của crate `ch60`:
- **Phòng thủ OOM DoS (`MAX_DP_CELLS = 1_000_000`)**: Trong môi trường thực tế nhận đầu vào từ API hoặc tệp cấu hình, `coin_change_plan` và `knapsack_01_plan` luôn kiểm tra tổng số ô bảng trước khi cấp phát `vec![...]`. Nếu `amount` hoặc `(n + 1) * (capacity + 1)` vượt ngưỡng, hàm trả ngay `Err(AlgoError::BudgetExceeded)` thay vì để trình cấp phát làm sập toàn tiến trình.
- **Chặn tràn số và đồng xu `0`**: Ở bản `fib_checked(n)`, bất kỳ `n > 93` nào đều bị `checked_add` chặn lại thành `Err(AlgoError::Overflow)` vì `fib(94) = 19_740_274_219_868_223_167` đã vượt trần `u64::MAX = 18_446_744_073_709_551_615`. Ở `coin_change_plan`, các mệnh giá bằng `0` bị bỏ qua ngay từ đầu để tránh vòng lặp vô nghĩa.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi sau trước khi mở xem phân tích chi tiết:

1. Nếu bạn muốn giải bài toán **Ba lô Không giới hạn (*Unbounded Knapsack*)** — nơi mỗi loại món hàng có thể lấy bao nhiêu lần tùy thích, giống hệt bài toán đổi xu `coin_change` — thì vòng lặp 1 chiều `for cap in ...` phải duyệt theo chiều **xuôi** hay chiều **ngược**, và tại sao?
2. Tại sao hàm `longest_common_subsequence(a, b)` trong `ch60` chuyển đổi `&str` sang `Vec<char>` thay vì duyệt thẳng `a.as_bytes()`, trong khi `kmp_search` lại làm việc trực tiếp trên `as_bytes()`?
3. Giả sử một lập trình viên viết `knapsack_01` bằng `dp[cap] = dp[cap].max(dp[cap - wi] + vi)` mà không dùng `checked_add` hay `saturating_add`. Điều gì xảy ra nếu có một món hàng gán giá trị `u64::MAX`?

- **Phân tích**:
  1. Cho **Unbounded Knapsack** (hoặc `coin_change`), vòng lặp sức chứa/tổng tiền phải duyệt **xuôi từ `wi` đến `W`**. Khi ở `cap`, giá trị `dp[cap - wi]` nằm ở bên trái đã được cập nhật trong chính lượt của món hàng $i$, nghĩa là ta cho phép cộng dồn tiếp món hàng $i$ vào một cấu hình có thể đã chứa sẵn món hàng $i$ rồi. Ngược lại, duyệt **ngược** khóa chặt mỗi món hàng chỉ xuất hiện tối đa một lần vì mọi ô bên trái vẫn mang trạng thái của hàng $i - 1$.
  2. Bài toán **LCS** tính độ dài dãy con chung **theo đơn vị ký tự (Unicode scalar value)** chứ không phải byte thô: chuỗi `"Việt"` dài `4` ký tự `char` nhưng chiếm `6` byte UTF-8 (vì `'ệ'` tốn `3` byte!). Nếu chạy LCS trên byte, hai ký tự tiếng Việt khác dấu có thể chia sẻ chung `2` byte đầu UTF-8 và bị tính nhầm là khớp `2` phần tử con! Ngược lại, **KMP** đi tìm khớp **chính xác toàn bộ chuỗi mẫu**, mà chuẩn UTF-8 đảm bảo tính tự đồng bộ (byte dẫn đầu và byte tiếp nối có dải bit hoàn toàn rời nhau), nên khớp nguyên vẹn chuỗi byte của một `&str` hợp lệ luôn luôn rơi đúng ranh giới ký tự UTF-8.
  3. Phép cộng `dp[cap - wi] + vi` sẽ gây **tràn số học**: ở chế độ `debug` tiến trình sẽ `panic!` ngay lập tức; ở chế độ `release` giá trị quay vòng (*wrap-around*) về một số rất nhỏ, làm hàm `.max(...)` bỏ qua nghiệm tối ưu thật sự và trả về giá trị sai âm thầm! Dùng `checked_add` trong `knapsack_01_plan` biến lỗi im lặng đó thành lỗi kiểu tường minh `Err(AlgoError::Overflow)`.
</details>

---

### 2. Quay lui & Cắt tỉa (*Backtracking & Pruning*): Từ Ngăn xếp Hoán vị tới Thanh ghi Mặt nạ Bit

#### 2.1. Khuôn mẫu Thử → Đệ quy → Lùi lại và Kỷ luật Vay mượn của Rust

Khi một bài toán không có công thức truy hồi thu gọn thành DAG đa thức — ví dụ liệt kê toàn bộ hoán vị, giải Sudoku, tô màu đồ thị hay xếp $N$ quân hậu không ăn nhau (*N-Queens*) — ta bước sang mô thức **Quay lui (*Backtracking*)**. Khác với vét cạn thô sơ sinh ra toàn bộ trạng thái rồi mới lọc ở cuối, quay lui xây dựng lời giải từng bước một trên **một bộ đệm trạng thái duy nhất dùng chung**, kiểm tra ràng buộc ngay khi đặt thêm phần tử, và hoàn tác (*undo*) ngay khi nhánh đệ quy trở về:

```text
CÂY QUYẾT ĐỊNH & VẾT MƯỢN `&mut` TRONG `backtrack_permutations([1, 2, 3])`
──────────────────────────────────────────────────────────────────────────────────────────────
  Tầng 0: current = [], used = [F, F, F]     <── Chỉ có 1 `Vec` duy nhất trên Heap!
    ├── Thử i=0: used[0]=T, push(1) ──► Tầng 1: current = [1], used = [T, F, F]
    │     ├── Thử i=1: push(2) ──► Tầng 2: [1, 2] ──► Thử i=2: [1, 2, 3] (Ghi kết quả!)
    │     │   ◄── LÙI LẠI: current.pop() (xóa 3), used[2]=F -> về [1, 2]
    │     │   ◄── LÙI LẠI: current.pop() (xóa 2), used[1]=F -> về [1]
    │     └── Thử i=2: push(3) ──► Tầng 2: [1, 3] ──► Thử i=1: [1, 3, 2] (Ghi kết quả!)
    │   ◄── LÙI LẠI: current.pop() (xóa 1), used[0]=F -> về []
    ├── Thử i=1: ...
    └── Thử i=2: ...

BẤT BIẾN SỞ HỮU RUST (`Aliasing XOR Mutability`):
  • Tại mọi thời điểm trong đệ quy, chỉ khung ngăn xếp ĐANG CHẠY ở đáy cây mới nắm `&mut current`.
  • Khung cha cho khung con MƯỢN LẠI (reborrow) `&mut Vec<T>` -> khung cha bị tạm khóa quyền truy cập
    cho tới khi khung con trả về; nhờ đó 0 bao giờ xảy ra xung đột hai tham chiếu khả biến đồng thời!
  • Chỉ tại nút lá (`current.len() == items.len()`), ta mới gọi `results.push(current.clone())`.
```

#### 2.2. Tăng tốc Phần cứng bằng Mặt nạ Bit trên Thanh ghi `u64` (`n_queens_bitmask`)

Hãy quan sát cách cài đặt `n_queens` cổ điển bằng ba mảng `Vec<bool>`: `cols` (`n` byte), `diag` (`2n` byte cho đường chéo chính `row + c`), và `anti_diag` (`2n` byte cho đường chéo phụ `row + n - 1 - c`). Dù đã tránh tạo mới mảng trong vòng lặp, mỗi nút trên cây tìm kiếm vẫn phải tra ba mảng trên bộ nhớ thông qua chỉ số, kèm các lệnh kiểm tra biên (*bounds checking*) của Rust.

Trong `code/ch60/src/main.rs`, hàm `n_queens_bitmask(n)` cho thấy sức mạnh của lập trình cấp thấp an toàn (`0` `unsafe`): khi $N \le 64$ (thực tế giới hạn ở `MAX_QUEENS_N = 16` để tránh chạy hàng giờ), **toàn bộ trạng thái bị chiếm của cả bàn cờ thu gọn vào đúng ba thanh ghi số nguyên `u64`**: `cols`, `diag1`, và `diag2`!

Hãy xem phép biến đổi bit tuyệt đẹp khi bước từ hàng `row` sang hàng `row + 1`:
1. **Tìm mọi cột an toàn trong một phép toán duy nhất**: Bit `1` ở vị trí $c$ trong `cols | diag1 | diag2` nghĩa là cột $c$ đang bị uy hiếp. Đảo bit và lọc theo mặt nạ bàn cờ `all_cols = (1u64 << n) - 1`:
   `let mut avail = all_cols & !(cols | diag1 | diag2);`
2. **Trích xuất từng bit hợp lệ bằng `isolate_lowest_one()`**: Thay vì chạy vòng lặp `for c in 0..n` kiểm tra cả những cột đã bị chặn, vòng lặp `while avail != 0` chỉ nhảy thẳng tới các bit `1` khả dụng nhờ `let bit = avail.isolate_lowest_one();` (chính là phép toán hai bù $x \mathbin{\&} (-x)$, đã được chuẩn hóa trong `std` từ Rust 1.84) và tắt bit đó bằng `avail &= avail - 1;` (thủ thuật Brian Kernighan).
3. **Truyền trạng thái đường chéo sang hàng kế tiếp**: Khi đặt quân hậu ở `bit` tại hàng hiện tại, bước xuống một hàng sẽ làm mọi ô bị đường chéo chính uy hiếp dịch sang trái 1 cột (`(diag1 | bit) << 1`), và đường chéo phụ dịch sang phải 1 cột (`(diag2 | bit) >> 1`).
4. **Lùi lại với chi phí bằng không (*Zero-Cost Undo*)**: Vì `cols`, `diag1`, `diag2` là các giá trị `u64` truyền theo kiểu `Copy` qua tham số hàm, hàm con sửa giá trị trên thanh ghi/ngăn xếp của riêng nó — khi đệ quy trả về khung cha, các biến gốc của cha **vẫn còn nguyên vẹn mà không cần bất kỳ lệnh hoàn tác nào**!

#### 2.3. Cắt tỉa Nhánh cận (*Branch-and-Bound Pruning*) trong `subset_sum_exact`

Sức mạnh thực sự của quay lui trong thực chiến nằm ở **hàm cắt tỉa (*pruning*)**. Với bài toán `subset_sum_exact(nums, target)` (tìm tập con có tổng bằng `target`), nếu không cắt tỉa, cây tìm kiếm có tới $2^n$ nhánh. Trong `ch60`, ta kết hợp hai bất biến cắt tỉa chặt chẽ:
- **Sắp xếp giảm dần trước khi duyệt**: Xử lý các phần tử lớn trước giúp nhanh chóng chạm tới `target` hoặc phát hiện vượt ngưỡng sớm ngay gần gốc cây.
- **Mảng tổng hậu tố `suffix[idx]`**: Ghi trước tổng tất cả các phần tử còn lại từ `idx..n` (dùng `u128` để không bao giờ tràn tổng dồn). Nếu ở nhánh hiện tại `cur + suffix[idx] < target`, ta biết chắc chắn 100% rằng dù nhặt hết toàn bộ phần tử còn lại cũng không thể chạm tới `target` — lập tức cắt bỏ toàn bộ cây con bên dưới mà không cần đi tiếp một bước nào!

---

### 3. Tham lam (*Greedy*): Lập luận Hoán đổi & Khi nào Tham lam Thất bại Thảm hại

#### 3.1. Tại sao Tham lam Đúng? Chứng minh bằng Lập luận Hoán đổi (*Exchange Argument*)

Thuật toán tham lam hoạt động theo triết lý hấp dẫn nhất trong lập trình: ở mỗi bước, chọn ngay quyết định có vẻ tốt nhất tại thời điểm hiện tại (*tối ưu cục bộ*) mà **không bao giờ quay đầu nhìn lại hay lùi bước**. Độ phức tạp thường chỉ là $O(N \log N)$ (do một lần sắp xếp) với bộ nhớ $O(1)$ hoặc $O(N)$. Chính vì nhanh và đơn giản, tham lam là cái bẫy ngọt ngào nhất dẫn kỹ sư tới những lỗi logic khó phát hiện trên dữ liệu thực tế.

Một thuật toán tham lam **chỉ đúng tuyệt đối** khi bài toán thỏa mãn **Tính chất Lựa chọn Tham lam (*Greedy Choice Property*)**: luôn tồn tại ít nhất một nghiệm tối ưu toàn cục chứa ngay lựa chọn tham lam đầu tiên. Để chứng minh tính chất này mà không đoán mò, toán học thuật toán dùng **Lập luận Hoán đổi (*Exchange Argument*)**:

Xét bài toán **Chọn hoạt động (`select_activities`)**: có $n$ cuộc họp $(s_i, e_i)$ muốn xếp vào một phòng duy nhất sao cho không chồng giờ, mục tiêu là chọn được **nhiều cuộc họp nhất**. Có ít nhất ba chiến lược tham lam tự nhiên nảy ra trong đầu lập trình viên:
1. Chọn cuộc họp **bắt đầu sớm nhất** (`min start`) → **SAI!** Phản ví dụ: cuộc họp `(1, 100)` bắt đầu sớm nhất nhưng chiếm trọn cả ngày, chặn đứng `50` cuộc họp ngắn `(2, 3), (3, 4), ...` phía sau.
2. Chọn cuộc họp **ngắn nhất** (`min (end - start)`) → **SAI!** Phản ví dụ: ba cuộc họp `(1, 5)`, `(4, 6)`, `(5, 9)` — cuộc `(4, 6)` ngắn nhất (dài 2 tiếng) nhưng nằm vắt ngang ranh giới, làm ta chỉ chọn được mình nó (`1` cuộc) thay vì chọn hai cuộc `(1, 5)` và `(5, 9)` (`2` cuộc)!
3. Chọn cuộc họp **kết thúc sớm nhất (*Earliest Finish Time — EFT*)** → **ĐÚNG!** Chứng minh bằng lập luận hoán đổi: giả sử `g_1` là cuộc họp kết thúc sớm nhất trong toàn bộ tập đầu vào, và `O* = [o_1, o_2, ..., o_k]` là một lịch tối ưu bất kỳ (đã sắp theo thời gian tăng dần). Vì `g_1` kết thúc sớm nhất trong mọi cuộc họp, chắc chắn `end(g_1) <= end(o_1) <= start(o_2)`. Do đó, nếu ta **hoán đổi** `o_1` bằng `g_1` để thu được lịch mới `O' = [g_1, o_2, ..., o_k]`, lịch `O'` vẫn hoàn toàn hợp lệ (không chồng chéo vì `g_1` kết thúc không trễ hơn `o_1`) và có đúng $k$ cuộc họp — tức cũng tối ưu toàn cục! Quy nạp lặp lại cho phần còn lại sau `end(g_1)` chứng minh chiến lược EFT luôn đạt số lượng cuộc họp tối đa.

#### 3.2. Hai Phản chứng Kinh điển: Đổi tiền Tham lam & Ba lô 0/1 vs Ba lô Phân số

Trong crate `code/ch60/src/main.rs`, các bài kiểm thử phơi bày trực diện hai ranh giới mong manh nơi tham lam sụp đổ chỉ vì một thay đổi nhỏ trong ràng buộc bài toán:

```text
SO SÁNH TRỰC DIỆN: KHI NÀO THAM LAM ĐÚNG VS KHI NÀO THAM LAM SAI?
──────────────────────────────────────────────────────────────────────────────────────────────

[1] ĐỔI TIỀN (Coin Change)
    • Hệ chính tắc `[1, 5, 10, 20]` cho `16`: Tham lam = 10+5+1 (3 xu) == QHĐ (3 xu).
    • Hệ `[1, 3, 4]` cho `6`:
      ├── Tham lam (`greedy_change`) : lấy 4 trước -> dư 2 -> lấy 1 + 1 = 3 XU (SAI TỐI ƯU!)
      └── Quy hoạch động (`coin_change`) : 3 + 3 = 2 XU (ĐÚNG!)
    • Hệ `[4, 3]` cho `6`:
      ├── Tham lam (`greedy_change`) : lấy 4 trước -> dư 2 -> HẾT MỆNH GIÁ -> TRẢ `None` (BÓ TAY!)
      └── Quy hoạch động (`coin_change`) : 3 + 3 = 2 XU (VẪN GIẢI ĐƯỢC!)

[2] BÀI TOÁN BA LÔ (Knapsack) — CÙNG DỮ LIỆU: trọng lượng `[10, 20, 30]`, giá trị `[60, 100, 120]`, W = 50
    Tỷ lệ giá trị/kg: Món A (6.0/kg), Món B (5.0/kg), Món C (4.0/kg).
    • Biến thể A — BA LÔ PHÂN SỐ (`fractional_knapsack`, ĐƯỢC cắt nhỏ món hàng):
      └── Tham lam: Lấy trọn A (10kg, 60) + trọn B (20kg, 100) + CẮT 2/3 món C (20kg, 80) = 240.0 (TỐI ƯU!)
    • Biến thể B — BA LÔ 0/1 (`knapsack_01`, CẤM cắt nhỏ món hàng):
      ├── Tham lam theo tỷ lệ: Lấy A (10kg, 60) + B (20kg, 100) -> còn dư 20kg không nhét vừa C (30kg)!
      │   Tổng thu được chỉ là 60 + 100 = 160 (BỎ PHÍ 20kg SỨC CHỨA!)
      └── Quy hoạch động (`knapsack_01`): Bỏ qua A! Lấy B (20kg, 100) + C (30kg, 120) = 220 (TỐI ƯU!)
```

Sự đối lập giữa Ba lô Phân số và Ba lô 0/1 chính là bài học thực tế đã được áp dụng tại bộ đóng gói cửa sổ ngữ cảnh trong [Chương 56](./chuong_56.md): các mẩu tài liệu văn bản hay gói hàng không thể cắt vụn bừa bãi giống như Ba lô 0/1. Khi kích thước các mẩu chênh lệch lớn so với phần dung lượng còn trống, chiến lược tham lam theo mật độ thường để lại một *"lỗ hổng"* dung lượng bỏ phí — nơi chỉ Quy hoạch động mới lấp kín được giá trị tối ưu.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy giải thích ba vấn đề cốt lõi sau về ranh giới giữa Tham lam, Quay lui và Quy hoạch động:

1. Ở bài toán Chọn hoạt động (`select_activities_checked`), giả sử thay vì muốn chọn **nhiều cuộc họp nhất**, mỗi cuộc họp $(s_i, e_i, w_i)$ có thêm **trọng số lợi nhuận $w_i$** khác nhau, và mục tiêu là tối đa hóa tổng lợi nhuận $\sum w_i$. Chiến lược tham lam theo kết thúc sớm nhất (EFT) có còn đúng nữa không? Nếu không, mô thức nào giải được bài toán này trong thời gian đa thức?
2. Trong hàm `greedy_change(vec![4, 3], 6)`, phiên bản cũ ngây thơ nếu không kiểm tra `amount == 0` ở cuối hàm sẽ trả về giá trị sai nguy hiểm nào? Tại sao `Option<u64>` là kiểu trả về tối thiểu bắt buộc của hàm này?
3. Với bài toán `n_queens_bitmask(n)` cho $N = 12$, khi dịch đường chéo chính sang hàng dưới bằng `((diag1 | bit) << 1) & all_cols`, tại sao ta phải thực hiện thêm phép `& all_cols` cho `diag1`, trong khi `(diag2 | bit) >> 1` lại không cần?

- **Phân tích**:
  1. Khi mỗi cuộc họp có trọng số lợi nhuận khác nhau (*Weighted Interval Scheduling*), EFT **hoàn toàn thất bại**: một cuộc họp kết thúc sớm `(1, 3)` có lợi nhuận `1` nhưng chặn mất cuộc họp `(2, 6)` lợi nhuận `1000`. Để giải tối ưu trong $O(N \log N)$, ta phải chuyển sang **Quy hoạch động**: sắp xếp các cuộc theo thời điểm kết thúc, rồi với mỗi cuộc thứ $i$, dùng tìm kiếm nhị phân tìm cuộc họp $p(i)$ gần nhất không chồng lấn phía trước, và áp dụng công thức $dp[i] = \max(dp[i - 1], w_i + dp[p(i)])$.
  2. Phiên bản ngây thơ không kiểm tra `amount == 0` sẽ lặp qua `4` (lấy `1` xu, dư `2`), lặp qua `3` (lấy `0` xu, vẫn dư `2`), rồi kết thúc vòng lặp và trả về `1` — âm thầm nói dối người gọi rằng cần `1` đồng xu để trả `6` đồng dù thực tế còn thiếu `2` đồng! Kiểu trả về `Option<u64>` ép chữ ký hàm trở thành **hàm toàn phần** ([Chương 13](./chuong_13.md)), phân biệt rạch ròi trường hợp tìm thấy tổ hợp hợp lệ (`Some(count)`) với trường hợp chiến lược tham lam thất bại (`None`).
  3. Khi dịch sang trái `<< 1` trên thanh ghi `u64` (64 bit), bit ở cột $n - 1$ sẽ tràn vượt qua phạm vi $n$ cột bàn cờ sang vị trí bit thứ $n, n+1, \dots$ (vẫn nằm trong `u64` nếu $n < 64$). Phép `& all_cols` cắt gọt các bit thừa ngoài biên trái bàn cờ giữ cho dữ liệu sạch và giúp biểu thức `cols == all_cols` hoặc tính toán `avail` luôn chính xác. Trong khi đó, dịch phải `>> 1` tự động đẩy bit cột `0` rớt ra ngoài biên phải của số nguyên không dấu `u64` (về `0`), nên không bao giờ rò bit rác sang cột lớn hơn $n - 1$.
</details>

---

### 4. Lý thuyết số (*Number Theory*): Euclid Mở rộng, Sàng Eratosthenes, Lũy thừa Modulo & Miller-Rabin

#### 4.1. Thuật toán Euclid, Định lý Lamé & Euclid Mở rộng cho Nghịch đảo Modulo RSA

Thuật toán Euclid tìm **Ước chung lớn nhất (`gcd(a, b)`)** dựa trên đẳng thức bất biến: $\gcd(a, b) = \gcd(b, a \bmod b)$ với trường hợp cơ sở $\gcd(a, 0) = a$. Một kết quả toán học kinh điển gọi là **Định lý Lamé** chỉ ra trường hợp xấu nhất của thuật toán Euclid xảy ra khi $(a, b)$ là hai số **Fibonacci liên tiếp** $(F_{k+1}, F_k)$ — liên kết trực tiếp phần Lý thuyết số với phần Quy hoạch động ở đầu chương! Vì $F_k$ tăng theo hàm mũ $\varphi^k$, số bước lặp của `gcd(a, b)` bị chặn chặt bởi $O(\log \min(a, b))$ (dưới `5` lần số chữ số thập phân của số nhỏ hơn; ngay cả hai số `64`-bit lớn nhất cũng chỉ tốn vài chục phép chia dư!). Từ `gcd`, ta tính **Bội chung nhỏ nhất (`lcm_checked`)** bằng cách **chia trước rồi mới nhân** `(a / gcd(a, b)) * b` kết hợp `checked_mul` để tránh tràn số trung gian vô ích.

Để bước sang mật mã khóa công khai (như RSA — *Rivest–Shamir–Adleman*, hay đường cong elliptic trong [Chương 70](./chuong_70.md)), chỉ biết `gcd` là chưa đủ: ta cần tìm khóa giải mã bí mật $d$ thỏa mãn $e \cdot d \equiv 1 \pmod{\varphi(N)}$. Đó là nhiệm vụ của **Thuật toán Euclid Mở rộng (`extended_gcd`)**: ngoài $\gcd(a, b)$, nó đồng thời tìm ra cặp hệ số nguyên $(x, y)$ thỏa mãn **đồng nhất thức Bézout**:

$$a \cdot x + b \cdot y = \gcd(a, b)$$

Khi $\gcd(a, m) = 1$, phương trình trở thành $a \cdot x + m \cdot y = 1$, lấy modulo $m$ hai vế ta thu được ngay $a \cdot x \equiv 1 \pmod m$. Hàm `mod_inverse(a, m)` trong `ch60` chuẩn hóa nghiệm $x$ về đoạn dương $[0, m)$ qua `x.rem_euclid(m)` (lưu ý toán tử `%` trong Rust trả phần dư mang dấu của số bị chia, còn `rem_euclid` luôn trả số dư không âm đúng nghĩa toán học đồng dư!). Nếu $\gcd(a, m) \neq 1$, nghịch đảo không tồn tại và hàm trả về `Err(AlgoError::NoModularInverse)`.

#### 4.2. Sàng Eratosthenes ($O(n \log \log n)$) & Lũy thừa Modulo `u128` Chống Tràn

**Sàng Eratosthenes (`sieve_primes`)** liệt kê mọi số nguyên tố không vượt quá $n$ bằng mảng `is_prime: Vec<bool>`. Hai chi tiết quyết định hiệu năng và tính đúng đắn của sàng:
- Vòng ngoài chỉ cần chạy tới $\sqrt{n}$ (`while i * i <= n`), vì mọi hợp số $k \le n$ chắc chắn có ít nhất một ước nguyên tố không vượt quá $\sqrt{n}$.
- Vòng trong đánh dấu bội số bắt đầu từ **`i * i`** thay vì `2 * i`. Lý do: mọi bội $c \cdot i$ với $c < i$ đều có ước nguyên tố nhỏ hơn $i$, nên đã bị gạch ở các lượt trước rồi. Nhờ vậy tổng số phép gán chỉ bằng tổng chuỗi nghịch đảo số nguyên tố $n \sum_{p \le \sqrt{n}} \frac{1}{p} \approx n \ln \ln n$.

Trong phép tính **Lũy thừa Modulo nhanh (`mod_pow(base, exp, modulo)`)**, ta cần tính $b^e \bmod m$ khi $e$ có thể lên tới hàng tỷ hoặc hàng nghìn bit trong RSA. Thay vì nhân `base` lặp lại $e$ lần (mất $O(e)$, bất khả thi cho số lớn), thuật toán **Bình phương và Nhân (*Square-and-Multiply*)** quét từng bit nhị phân của số mũ `exp` từ thấp lên cao, rút độ phức tạp xuống **$O(\log e)$** phép nhân.

Tuy nhiên, trong Rust tồn tại một **bẫy tràn số chết người**: giả sử đầu vào `base`, `modulo` đều là kiểu `u64` cỡ $10^{18}$ (hợp lệ hoàn toàn trong `u64`). Nếu bạn viết `(acc * b) % modulo` trực tiếp trên `u64`, tích `acc * b` có thể lên tới $10^{36}$, vượt xa trần `u64::MAX` ($\approx 1,84 \times 10^{19}$) và sập chương trình hoặc ra kết quả sai hoàn toàn! Do đó, `mod_pow` trong `ch60` **bắt buộc nâng kiểu trung gian lên `u128`** trước khi nhân rồi mới thu gọn modulo về `u64` (vì tích của hai số $< 2^{64}$ tối đa là $< 2^{128}$, vừa khít tuyệt đối trong `u128`!). Ngoài ra, phiên bản kiểm tra toàn phần `mod_pow_checked` chặn ngay `modulo == 0` bằng `Err(AlgoError::InvalidInput)` để không bao giờ chia cho `0`.

#### 4.3. Kiểm tra Nguyên tố Tất định `Miller-Rabin` cho Toàn bộ `u64` & Hợp số Carmichael

Sàng Eratosthenes cần bộ nhớ $O(n)$, nên hoàn toàn bất lực khi cần kiểm tra một số đơn lẻ lớn cỡ $2^{63} - 1$ hoặc số `200` chữ số. Phép thử chia thử $\sqrt{n}$ cho một số $64$-bit gần `u64::MAX` cũng tốn tới $4 \times 10^9$ phép chia. Nếu chuyển sang phép thử xác suất dựa trên **Định lý nhỏ Fermat** ($a^{n-1} \equiv 1 \pmod n$ với $p$ nguyên tố), ta lại vấp phải một lớp quái vật số học nổi tiếng: **Hợp số Carmichael** (nhỏ nhất là `561 = 3 * 11 * 17`, tiếp theo là `1105`, `1729`, `2465`, `2821`, `6601`). Chúng là **hợp số**, nhưng lại thỏa mãn $a^{n-1} \equiv 1 \pmod n$ với *mọi* cơ số $a$ nguyên tố cùng nhau với $n$!

Giải pháp chuẩn mật mã học là phép thử **Miller-Rabin (`is_prime_u64`)**. Thay vì chỉ kiểm tra $a^{n-1} \equiv 1$, Miller-Rabin tách phần chẵn của $n - 1$: viết $n - 1 = 2^s \cdot d$ (với $d$ lẻ). Nếu $n$ thực sự là số nguyên tố lẻ, phương trình $x^2 \equiv 1 \pmod n$ chỉ có đúng hai nghiệm tầm thường là $1$ và $n - 1$ ($\equiv -1$). Vì thế, khi bắt đầu từ $x = a^d \bmod n$ và bình phương liên tiếp tối đa $s - 1$ lần:
- Hoặc $x = 1$ ngay từ đầu, hoặc chuỗi bình phương bắt buộc phải đi qua $n - 1$ trước khi chạm tới $1$.
- Nếu chuỗi nhảy thẳng tới $1$ mà trước đó không phải $n - 1$ (hoặc kết thúc $s$ bước vẫn không thấy $n - 1$), ta đã tìm thấy **căn bậc hai không tầm thường của $1 \bmod n$**, chứng minh $n$ chắc chắn là hợp số!

Đặc biệt, kết quả chứng minh toán học trên máy tính cho biết: chỉ cần kiểm tra đúng **12 cơ số nguyên tố đầu tiên `[2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37]`**, phép thử Miller-Rabin trở thành **thuật toán tất định chính xác 100% (không sai sót dù chỉ 1 trường hợp!) cho toàn bộ tập số nguyên 64-bit** $0 \le n < 2^{64}$ — chỉ trong khoảng $12 \times 64$ phép nhân modulo `u128` (tức dưới vài trăm nano-giây)!

---

### 5. So khớp Chuỗi (*KMP & Rabin-Karp*) & Cây Fenwick (*Binary Indexed Tree*)

#### 5.1. KMP (*Knuth–Morris–Pratt*): Miễn nhiễm ReDoS & Tính tự đồng bộ UTF-8

Thuật toán tìm chuỗi ngây thơ lùi con trỏ văn bản $i$ về vị trí xuất phát kế tiếp mỗi khi gặp ký tự không khớp, dẫn tới độ phức tạp xấu nhất $O(N \cdot M)$ (chỉ cần tìm `"aaa...ab"` trong `"aaa...aaa"` dài một triệu ký tự là máy chủ phải chạy hàng trăm tỷ phép so sánh). **KMP (`kmp_search`)** đạt giới hạn chặt **$O(N + M)$** trong mọi trường hợp nhờ xây dựng trước bảng tiền tố **LPS (`kmp_prefix_table`)**: tại vị trí $k$, `table[k]` lưu độ dài **tiền tố thực dài nhất của `pattern[0..=k]` cũng đồng thời là hậu tố** của chính đoạn đó.

Nhờ bảng LPS này, khi ký tự `text[i]` không khớp với `pattern[j]`, ta **không bao giờ lùi con trỏ `i` trên `text`**, mà giữ nguyên `i` và hạ chỉ số `j = table[j - 1]` để tận dụng phần tiền tố đã khớp sẵn! Đặc tính *con trỏ văn bản chỉ tiến một chiều* biến KMP thành thuật toán lý tưởng để xử lý luồng dữ liệu trực tiếp (*streaming*) và miễn nhiễm hoàn toàn trước tấn công từ chối dịch vụ thuật toán (*Algorithmic Complexity DoS*).

Một điểm tinh tế trong Rust: `kmp_search` nhận `&str` (chuỗi UTF-8 hợp lệ) nhưng lại chạy trực tiếp trên lát cắt byte `text.as_bytes()` và `pattern.as_bytes()`, thay vì cấp phát `Vec<char>`. Liệu thao tác này có an toàn trước các ký tự tiếng Việt nhiều byte như `'á'` (`[0xC3, 0xA1]`) hay `'ệ'` (`[0xE1, 0xBB, 0x87]`)? Câu trả lời là **100% an toàn**, nhờ **tính chất tự đồng bộ của chuẩn UTF-8**: mọi byte mở đầu ký tự đa byte đều bắt đầu bằng bit `11xxxxxx`, trong khi mọi byte tiếp nối ở giữa ký tự đều bắt đầu bằng `10xxxxxx`, và ký tự ASCII nằm riêng trong dải `0xxxxxxx`. Do các tập byte không bao giờ giao nhau, dãy byte của một chuỗi UTF-8 hợp lệ `pattern` **tuyệt đối không thể xuất hiện cắt ngang lưng chừng** bên trong một ký tự đa byte của `text`! Mọi vị trí khớp trả về luôn luôn là **chỉ số byte đầu ký tự hợp lệ** trong Rust (`text[pos..]` luôn an toàn).

#### 5.2. Rabin-Karp: Băm cuộn Đa thức trên `u128` & Chống Dương tính giả

Khác với KMP dùng máy trạng thái tiền tố, **Rabin-Karp (`rabin_karp_search`)** coi cửa sổ dài $M$ byte như một đa thức cơ số `BASE = 257` tính theo modulo số nguyên tố `MOD = 1_000_000_007`:

$$H(s[0..M]) = \left( \sum_{k=0}^{M-1} s[k] \cdot B^{M - 1 - k} \right) \bmod P$$

Khi trượt cửa sổ sang phải một bước từ $i$ sang $i + 1$, thay vì tính lại toàn bộ $M$ ký tự, ta trừ đi đóng góp của byte đầu `t[i] * B^{M-1}`, nhân phần còn lại với `B` rồi cộng byte mới `t[i + M]` chỉ trong $O(1)$! Điều bắt buộc để Rabin-Karp không bao giờ trả kết quả sai là:
1. Thực hiện phép tính trượt trong **`u128`** để không bị tràn số khi trừ hoặc nhân mô-đun (và cộng thêm `MOD` trước khi trừ để tránh tràn âm số không dấu).
2. Khi `p_hash == t_hash`, **luôn đối chiếu lại lát cắt `t[i..i + m] == *p`** trước khi kết luận khớp (phương pháp Las Vegas loại bỏ hoàn toàn *hash collision false positive*). Dù tìm một mẫu đơn lẻ KMP ổn định hơn ở trường hợp xấu nhất, Rabin-Karp lại cực kỳ tỏa sáng khi cần tìm **hàng nghìn mẫu cùng độ dài đồng thời** (chỉ tra bảng băm `HashSet` một lần mỗi vị trí) hoặc phát hiện trùng lặp tài liệu/mã nguồn bằng cửa sổ trượt (*Rolling Hash Chunking*).

#### 5.3. Cây Fenwick (*Binary Indexed Tree*): Phân rã Bit, Dựng $O(N)$, Binary Lifting & Bẫy Chỉ số `0`

Giả sử bạn cần duy trì một bảng điểm trực tuyến với $N$ người chơi: liên tục cộng điểm cho một người (`update`) và liên tục hỏi tổng điểm của nhóm top $k$ (`prefix_sum`). Mảng thường tốn $O(1)$ để cập nhật nhưng $O(N)$ để tính tổng; mảng tổng tiền tố tốn $O(1)$ để hỏi nhưng $O(N)$ để sửa. **Cây Fenwick (`FenwickTree`)** dung hòa cả hai thao tác về **$O(\log N)$** chỉ trên đúng một mảng phẳng `tree: Vec<i64>` dài $n + 1$ (đánh chỉ số `1..=n`), không cần con trỏ nút cây rườm rà.

Bí mật nằm ở biểu diễn nhị phân của chỉ số $i$: đặt $\text{lowbit}(i) = i \mathbin{\&} (-i)$ (giá trị của bit `1` thấp nhất trong $i$, tức `i.isolate_lowest_one()`). Ô `tree[i]` chịu trách nhiệm lưu tổng của đoạn nửa mở có độ dài đúng bằng $\text{lowbit}(i)$ kết thúc tại $i$: $(i - \text{lowbit}(i),\; i]$.

```text
BẢN ĐỒ PHỦ ĐOẠN CỦA CÂY FENWICK (1-INDEXED, n = 8) & VẾT TRUY VẤN/CẬP NHẬT BITWISE
──────────────────────────────────────────────────────────────────────────────────────────────
  Chỉ số i:       1      2      3      4      5      6      7      8
  Nhị phân:     0001   0010   0011   0100   0101   0110   0111   1000
  lowbit(i):      1      2      1      4      1      2      1      8
  Phủ đoạn:     [1..1] [1..2] [3..3] [1..4] [5..5] [5..6] [7..7] [1..8]
                  │      ▲      │      ▲      │      ▲      │      ▲
                  └──────┘      └──────┘      └──────┘      │      │
                         └─────────────┘             └─────────────┘
                                └───────────────────────────┘

  • `prefix_sum(7)` — Tắt dần bit thấp nhất (`i &= i - 1`):
      0111 (7) ─► + tree[7] [7..7] ─► 0110 (6) ─► + tree[6] [5..6] ─► 0100 (4) ─► + tree[4] [1..4] ─► 0!
      (Phân hoạch rời rạc hoàn hảo: [1..4] + [5..6] + [7..7] = [1..7], chỉ tốn 3 lần đọc mảng!)

  • `update(5, delta)` — Nhảy lên nút cha phủ rộng hơn (`i += i.isolate_lowest_one()`):
      0101 (5) ─► + 0001 = 0110 (6) ─► + 0010 = 1000 (8) ─► dừng (vượt n=8)!
      [CẢNH BÁO LỖI CHẾT NGƯỜI]: Nếu truyền `i = 0`, `0.isolate_lowest_one() == 0` -> `0 + 0 == 0`
      -> VÒNG LẶP `while i < len` TREO VĨNH VIỄN! `try_update` & `update` của `ch60` chặn cứng `i == 0`!
```

Ngoài `update` và `prefix_sum` kinh điển, `FenwickTree` trong `code/ch60/src/main.rs` bổ sung hai kỹ thuật nâng cao cực kỳ giá trị trong sản xuất:
- **Dựng cây Tuyến tính $O(N)$ (`FenwickTree::from_slice`)**: Thay vì gọi `update` $N$ lần hết $O(N \log N)$, ta chép thẳng mảng vào `tree[1..=n]`, rồi quét một lượt `i = 1..=n` cộng giá trị `tree[i]` vào đúng một cha trực tiếp `parent = i + i.isolate_lowest_one()` (nếu `parent <= n`). Mỗi ô chỉ chạm đúng một lần → **$O(N)$ tuyệt đối**!
- **Tìm kiếm Nhị phân Trực tiếp trên Cây (`lower_bound` — *Binary Lifting*)**: Khi cần tìm chỉ số nhỏ nhất `idx` có tổng tiền tố đạt ngưỡng `target_sum` (khi mọi phần tử không âm), nếu dùng tìm kiếm nhị phân ngoài kết hợp `prefix_sum`, ta mất $O(\log^2 N)$. Kỹ thuật **Binary Lifting** nhảy thẳng từ lũy thừa `2` lớn nhất không vượt quá $n$ xuống `1`: tại mỗi bước `step`, ta kiểm tra trực tiếp `acc + self.tree[idx + step] < target_sum` vì `tree[idx + step]` đã tổng hợp sẵn trọn vẹn khối `[idx + 1 ..= idx + step]`! Nhờ đó ta tìm ra đáp án chỉ trong đúng **$O(\log N)$**, không cấp phát thêm bất kỳ bộ nhớ phụ nào.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi kiểm chứng sâu về Lý thuyết số, So khớp chuỗi và Cây Fenwick:

1. Hợp số Carmichael nhỏ nhất là `561 = 3 * 11 * 17`. Nếu ta dùng phép thử Fermat nguyên thủy (kiểm tra $a^{560} \equiv 1 \pmod{561}$ với $a = 2$), kết quả là `1` (lừa được Fermat!). Khi chạy `is_prime_u64(561)` dùng Miller-Rabin với cơ số `a = 2`, tại bước nào thuật toán phát hiện `561` là hợp số?
2. Trong thuật toán `kmp_search`, tại sao việc thay đổi chỉ số `j = table[j - 1]` bên trong vòng lặp `while j > 0 && ti != p[j]` không làm tổng độ phức tạp vượt quá $O(N + M)$ dù nó nằm lồng bên trong vòng lặp `for (i, &ti) in t.iter().enumerate()`?
3. Giả sử một `FenwickTree` lưu mảng tần suất xuất hiện `[2, 0, 5, 3, 4]` (chỉ số 1..=5). Vì sao phương thức `lower_bound(target_sum)` sẽ cho kết quả **sai hoàn toàn** nếu người dùng trước đó từng gọi `update(2, -10)` làm tồn tại giá trị âm trong mảng gốc?

- **Phân tích**:
  1. Đặt $n = 561$, ta có $n - 1 = 560 = 16 \times 35 = 2^4 \times 35$, tức $s = 4$ và $d = 35$. Bắt đầu với $a = 2$:
     - Tính $x = 2^{35} \bmod 561 = 263$ (khác $1$ và khác $560$).
     - Bình phương lần 1: $263^2 \bmod 561 = 166$.
     - Bình phương lần 2: $166^2 \bmod 561 = 67$.
     - Bình phương lần 3: $67^2 \bmod 561 = 1$!
     Thuật toán dừng ngay tại lần bình phương thứ 3: $67^2 \equiv 1 \pmod{561}$ nhưng $67 \not\equiv \pm 1 \pmod{561}$! Theo định lý căn bậc hai modulo nguyên tố, $67$ là một **căn bậc hai không tầm thường của $1$**, chứng minh không thể chối cãi rằng `561` là hợp số!
  2. Đây là bài học kinh điển về **Phân tích Khấu hao (*Amortized Analysis* — phương pháp thế năng)**: trong vòng lặp ngoài chạy $N$ lần, giá trị của `j` chỉ có thể tăng lên tối đa `1` đơn vị ở mỗi bước (`j += 1`), suy ra tổng số lần `j` tăng trong suốt toàn bộ quá trình chạy tối đa là $N$. Trong khi đó, mỗi lần vòng lặp `while` chạy một bước `j = table[j - 1]`, giá trị `j` **giảm nghiêm ngặt ít nhất `1` đơn vị** (vì tiền tố *thực* của `pattern[0..j]` luôn có độ dài `< j`) và `j` không bao giờ âm. Do tổng số lần giảm không thể vượt quá tổng số lần tăng ($N$), tổng số vòng lặp `while` cộng gộp trên cả quá trình chạy bị chặn chặt bởi $N$, giữ tổng thời gian là $\Theta(N + M)$.
  3. Binary Lifting (`lower_bound`) dựa vào tính chất **đơn điệu không giảm của hàm tổng tiền tố**: nếu `prefix_sum(idx + step) < target_sum` thì chắc chắn mọi chỉ số nhỏ hơn `idx + step` cũng đều có tổng tiền tố nhỏ hơn `target_sum` (khi mọi phần tử gốc $\ge 0$). Nếu mảng chứa phần tử âm, tổng tiền tố có thể tăng lên vượt `target_sum` tại một chỉ số nhỏ rồi lại tụt xuống dưới `target_sum` tại `idx + step` — làm hàm nhảy cóc bỏ qua nghiệm đầu tiên hợp lệ ở phía trước!
</details>

---

### 6. Ma trận Quyết định Chọn Mô thức & Độ phức tạp Kỹ thuật

Bảng dưới đây tổng hợp toàn bộ không gian thiết kế trong Chương 60 giúp bạn định vị tức thì cấu trúc phù hợp trước một bài toán thực chiến:

| Thuật toán / Cấu trúc | Thời gian | Không gian | Bất biến sống còn | Rủi ro thường gặp khi cài tay |
|---|---|---|---|---|
| **DP Bottom-Up (`fib_dp`, `coin_change_plan`)** | $O(N)$ hoặc $O(N \cdot S)$ | $O(1)$ hoặc $O(S)$ | Thứ tự tô-pô DAG; chặn `MAX_DP_CELLS` | Tràn số `fib(94)`; OOM khi `amount` quá lớn; lặp đồng xu `0` |
| **DP Bảng phẳng / Cuộn (`longest_common_subsequence`, `knapsack_01`)** | $O(M \cdot N)$ | $O(\min(M, N))$ / $O(W)$ | Duyệt ngược `cap` cho ba lô 0/1; 1 khối Heap liên tiếp | Duyệt xuôi biến thành Unbounded; lệch chiều dài `weights`/`values` |
| **Quay lui Bitmask (`n_queens_bitmask`)** | $O(N!)$ có cắt tỉa | $O(N)$ ngăn xếp | `all_cols & !(cols \lvert diag1 \lvert diag2)` (cắt biên `<< 1`) | Quên gỡ cờ hoàn tác; để `n` lớn không chặn `BudgetExceeded` |
| **Tham lam (`select_activities_checked`, `fractional_knapsack`)** | $O(N \log N)$ | $O(1)$–$O(N)$ | Chỉ dùng khi chứng minh được bằng Exchange Argument | Dùng cho bài toán 0/1 hoặc đổi tiền tổng quát gây sai ngầm |
| **Euclid mở rộng & RSA (`extended_gcd`, `mod_pow_checked`)** | $O(\log \min(a,b))$ | $O(1)$ | Tính trong `i128`/`u128`; `rem_euclid` lấy phần dư dương | Tràn `u64` khi bình phương modulo; chia `0` nếu `modulo == 0` |
| **Miller-Rabin Tất định (`is_prime_u64`)** | $O(k \log^3 n)$ ($k=12$) | $O(1)$ | Phân rã $n - 1 = 2^s d$; 12 cơ số chứng nhân chuẩn | Dùng phép thử Fermat đơn lẻ bị lừa bởi số Carmichael (`561`) |
| **KMP / Rabin-Karp (`kmp_search`, `rabin_karp_search`)** | $O(N + M)$ | $O(M)$ / $O(1)$ | Con trỏ `text` không lùi (KMP); đối chiếu byte thật (RK) | Quên xác nhận chuỗi khi trùng hash; cắt nhầm giữa ký tự UTF-8 |
| **Cây Fenwick (`FenwickTree`)** | Dựng $O(N)$, truy vấn $O(\log N)$ | $O(N)$ | Chỉ số bắt đầu từ `1`; `update` chặn `i == 0` | Truyền `i = 0` gây treo vô hạn; dùng `lower_bound` khi có số âm |

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai cùng sáu nhóm thuật toán kinh điển này trên các hệ sinh thái lập trình khác nhau, mô hình bộ nhớ, kiểu số học và hệ thống sở hữu của **Rust 2024** biến nhiều lỗi thời gian chạy nguy hiểm thành lỗi phát hiện sớm ngay ở pha biên dịch hoặc kiểu trả về tường minh:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` (`ch60`) |
|---|---|---|---|
| **Tràn số nguyên & Lũy thừa Modulo** | Tràn số có dấu (`int64_t`) là **Hành vi Bất định (UB)**; nhân hai số 64-bit cần `__int128` không chuẩn theo chuẩn ISO C++. | Python `int` độ chính xác tùy ý nhưng chậm gấp nhiều lần và ngốn Heap; JS `Number` mất chính xác quá $2^{53} - 1$; Go tràn âm thầm không cảnh báo. | **`u128` chuẩn hóa trong ngôn ngữ + `checked_add`/`checked_mul`**: tràn ở chế độ debug bị bắt ngay, `mod_pow` mở rộng `u128` chính xác 100%, không UB. |
| **Bố cục Bộ nhớ Đệm DP & Chuỗi** | Mảng 2D động dễ gây rò rỉ hoặc đọc ngoài biên (`segfault`); `std::vector<std::vector<int>>` phân mảnh bộ nhớ tương tự. | Python `list[list[int]]` bọc mỗi số nguyên thành đối tượng `28+` byte trên Heap; chuỗi không phải byte liên tiếp (Python UTF-32/UCS, JS UTF-16). | **Mảng phẳng 1D & Đệm cuộn 2 hàng (`Vec<usize>`)**: kiểm soát bố cục kề nhau hoàn toàn giống C, kiểm biên tự động, UTF-8 tự đồng bộ an toàn cho KMP. |
| **Quay lui Thanh ghi Mặt nạ Bit** | Dễ mắc lỗi dịch bit vượt chiều rộng bit của `int` (UB trong C++) nếu quên ép kiểu `1ULL`. | Python dùng số nguyên lớn trên Heap làm thao tác bit chậm hơn thanh ghi gốc; JS chỉ hỗ trợ phép toán bit trên số 32-bit có dấu (`1 << 32` quay vòng thành `1`!). | **`u64` mặt nạ bit + `isolate_lowest_one()`**: biên dịch trực tiếp thành 1–2 lệnh phần cứng (ví dụ `BLSI` trên x86 BMI1), hoàn toàn an toàn kiểu. |
| **Sắp xếp Giá trị Thực Tham lam** | `std::sort` với bộ so sánh không thỏa thứ tự yếu nghiêm ngặt khi gặp `NaN` gây sập bộ nhớ hoặc vòng lặp vô hạn. | JS `Array.sort()` mặc định ép số thành chuỗi chữ (`[10, 2].sort()` ra `[10, 2]`); Python ném lỗi hoặc sai thứ tự khi lẫn `NaN`. | **Không cho `f64` cài `Ord` (`E0277`) + `f64::total_cmp`**: bắt buộc kiểm `is_finite()` ngay ở cửa hàm và sắp xếp toàn phần tất định. |
| **Hợp đồng Đầu vào & Lỗi Miền** | Thường trả `-1` ma thuật, gây nhầm lẫn với giá trị hợp lệ hoặc lỗi tràn chỉ số mảng âm thầm. | Dễ vứt ngoại lệ không kiểm soát lúc chạy hoặc trả về `None`/`undefined` làm mất nguyên nhân lỗi. | **`Result<T, AlgoError>` & `Option<T>`**: tách rạch ròi bài toán vô nghiệm (`Ok(None)`), vượt ngưỡng tài nguyên (`BudgetExceeded`), tràn số (`Overflow`) và thiếu nghịch đảo (`NoModularInverse`). |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `Vec<Vec<usize>>` cho bảng DP hai chiều kích thước lớn và không chặn tràn bộ nhớ**:
   - ❌ **Đối mẫu**: Cấp phát hàng nghìn vector lồng nhau `vec![vec![0; n + 1]; m + 1]` ngay cả khi chỉ cần lấy độ dài LCS, rồi tin tưởng mù quáng vào tham số `amount` hoặc `capacity` từ người dùng.
   - ✅ **Chuẩn mực**: Dùng đệm cuộn `2` hàng kích thước $O(\min(m, n))$ cho bài toán chỉ lấy giá trị tối ưu, dùng một mảng phẳng duy nhất `i * cols + j` khi cần truy vết, và khóa ngưỡng an toàn `MAX_DP_CELLS` trả về `Err(AlgoError::BudgetExceeded)`.
2. **Viết `n_queens` bằng cách `clone()` bàn cờ tại mỗi nút hoặc không kiểm soát `n` quá lớn**:
   - ❌ **Đối mẫu**: Sao chép toàn bộ ma trận `Vec<Vec<bool>>` mỗi lần gọi đệ quy trong quay lui, vừa đốt bộ cấp phát Heap vừa làm rỗng tốc độ bộ đệm L1.
   - ✅ **Chuẩn mực**: Dùng chung một trạng thái `&mut` hoàn tác đối xứng, hoặc nén toàn bộ cột và hai đường chéo vào ba biến `Copy` `u64` (`n_queens_bitmask`) chạy hoàn toàn trên thanh ghi CPU.
3. **Tin vào chiến lược tham lam mà không kiểm nghiệm điều kiện chứng minh hay tính đủ nghiệm**:
   - ❌ **Đối mẫu**: Áp dụng đổi tiền tham lam bỏ qua phần dư còn sót (trả về số xu sai dù chưa trả đủ tiền), hoặc dùng tham lam tỷ lệ `v/w` cho bài toán ba lô 0/1 đòi hỏi tính nguyên vẹn từng khối.
   - ✅ **Chuẩn mực**: Chỉ dùng tham lam khi có chứng minh hoán đổi rõ ràng (`select_activities_checked`, `fractional_knapsack`); luôn trả `Option` ở `greedy_change` để phát hiện trạng thái kẹt, và chuyển sang DP (`knapsack_01_plan`, `coin_change_plan`) cho bài toán rời rạc không cắt nhỏ.
4. **Tính nhân modulo `u64` trực tiếp hoặc chỉ dùng phép thử Fermat kiểm tra nguyên tố**:
   - ❌ **Đối mẫu**: Viết `(a * b) % m` bằng `u64`, không kiểm tra `m == 0`, dùng `%` trên số âm của `extended_gcd` ra nghịch đảo âm, và kiểm tra nguyên tố bằng `2^(n-1) % n == 1`.
   - ✅ **Chuẩn mực**: Nâng toán hạng lên `u128` trước khi nhân rồi mới thu gọn modulo, dùng `rem_euclid` cho phần dư dương, chặn `modulo == 0`, và dùng Miller-Rabin 12 cơ số chứng nhân (`is_prime_u64`) để loại sạch 100% hợp số Carmichael trên toàn miền `u64`.
5. **Bỏ qua chỉ số `0` trong `FenwickTree::update` và quên đối chiếu chuỗi thật trong Rabin-Karp**:
   - ❌ **Đối mẫu**: Chạy vòng `while i < n { i += i & i.wrapping_neg(); }` mà không kiểm tra `i == 0` khiến chương trình treo cứng vĩnh viễn khi truyền chỉ số `0`, và tin tuyệt đối vào sự trùng khớp giá trị băm 32-bit/64-bit ở Rabin-Karp.
   - ✅ **Chuẩn mực**: Chặn `i == 0 || i > n` ngay cổng vào (`try_update` / `update`), dùng `i.isolate_lowest_one()` rõ nghĩa, dựng cây tuyến tính $O(N)$ qua `from_slice`, và luôn xác nhận `t[i..i + m] == *p` mỗi khi `p_hash == t_hash`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây cô lập từng cơ chế cốt lõi của Chương 60 thành những chương trình Rust 2024 thuần `std` tự chạy được. Bạn nên đọc kỹ từng dòng nhận xét và chạy kiểm chứng để quan sát trực tiếp tốc độ, bẫy tràn số, phản ví dụ tham lam, đồng dư mật mã và hành vi bit của từng thuật toán trước khi khám phá toàn bộ crate `code/ch60/src/main.rs`.

### Thí nghiệm 1: Quy hoạch động Ghi nhớ, Đệm cuộn & Bẫy Vòng lặp Xuôi ở Ba lô 0/1

Thí nghiệm này đối chiếu trực tiếp hai cách triển khai ba lô trên cùng một món hàng duy nhất `(weight = 2, value = 10)` và sức chứa `5`: vòng lặp xuôi vô tình lấy món hàng đó hai lần (`20`), trong khi vòng lặp ngược bảo toàn đúng quy tắc 0/1 (`10`). Đồng thời, bài thử nghiệm cũng chứng minh `fib_memo` chạy nhanh tức thì tới `fib(93)` và `fib_checked(94)` bắt được lỗi tràn `u64` trước khi sập chương trình.

```rust
fn fib_checked(n: u64) -> Result<u64, &'static str> {
    if n < 2 {
        return Ok(n);
    }
    let (mut a, mut b) = (0u64, 1u64);
    for _ in 2..=n {
        let c = a.checked_add(b).ok_or("tràn u64 khi n > 93")?;
        a = b;
        b = c;
    }
    Ok(b)
}

fn knapsack_forward_buggy(weights: &[usize], values: &[u64], cap: usize) -> u64 {
    let mut dp = vec![0u64; cap + 1];
    for (&w, &v) in weights.iter().zip(values) {
        for c in w..=cap {
            // ❌ LỖI: duyệt xuôi cho phép cộng lại món hàng vừa xét trong cùng lượt!
            dp[c] = dp[c].max(dp[c - w] + v);
        }
    }
    dp[cap]
}

fn knapsack_01_correct(weights: &[usize], values: &[u64], cap: usize) -> u64 {
    let mut dp = vec![0u64; cap + 1];
    for (&w, &v) in weights.iter().zip(values) {
        for c in (w..=cap).rev() {
            // ✅ ĐÚNG: duyệt ngược đọc giá trị của hàng i - 1 ở bên trái
            dp[c] = dp[c].max(dp[c - w] + v);
        }
    }
    dp[cap]
}

fn main() {
    assert_eq!(fib_checked(93), Ok(12_200_160_415_121_876_738));
    assert!(fib_checked(94).is_err());

    // Chỉ có 1 món (w=2, v=10), sức chứa 5 -> tối đa chỉ được 10!
    assert_eq!(knapsack_forward_buggy(&[2], &[10], 5), 20); // Bẫy lặp 2 lần!
    assert_eq!(knapsack_01_correct(&[2], &[10], 5), 10);    // Chuẩn 0/1!
    println!("Thí nghiệm 1 thành công: bắt đúng tràn fib(94) và bẫy vòng lặp ba lô!");
}
```

### Thí nghiệm 2: Quay lui Thanh ghi Mặt nạ Bit (`n_queens_bitmask`) & Cắt tỉa Tổng Tập con

Thí nghiệm này đặt toàn bộ bàn cờ N quân hậu lên ba số nguyên `u64` mà không dùng bất kỳ `Vec<bool>` nào trên Heap, khai thác `isolate_lowest_one()` để duyệt chỉ đúng các cột hợp lệ, sau đó kết hợp với thuật toán cắt tỉa nhánh cận `subset_sum` dùng mảng tổng hậu tố.

```rust
fn solve_queens_bitmask(all_cols: u64, cols: u64, d1: u64, d2: u64) -> usize {
    if cols == all_cols {
        return 1;
    }
    let mut avail = all_cols & !(cols | d1 | d2);
    let mut ways = 0;
    while avail != 0 {
        let bit = avail.isolate_lowest_one();
        avail &= avail - 1;
        ways += solve_queens_bitmask(
            all_cols,
            cols | bit,
            ((d1 | bit) << 1) & all_cols,
            (d2 | bit) >> 1,
        );
    }
    ways
}

fn subset_sum_pruned(nums: &[u64], target: u64) -> Option<Vec<u64>> {
    let mut sorted = nums.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    let mut suffix = vec![0u64; sorted.len() + 1];
    for i in (0..sorted.len()).rev() {
        suffix[i] = suffix[i + 1] + sorted[i];
    }
    fn dfs(
        arr: &[u64],
        suf: &[u64],
        i: usize,
        cur: u64,
        target: u64,
        chosen: &mut Vec<u64>,
    ) -> bool {
        if cur == target {
            return true;
        }
        if i == arr.len() || cur > target || cur + suf[i] < target {
            return false; // CẮT TỈA ngay khi phần còn lại không đủ chạm target
        }
        if cur + arr[i] <= target {
            chosen.push(arr[i]);
            if dfs(arr, suf, i + 1, cur + arr[i], target, chosen) {
                return true;
            }
            chosen.pop(); // LÙI LẠI
        }
        dfs(arr, suf, i + 1, cur, target, chosen)
    }
    let mut chosen = Vec::new();
    dfs(&sorted, &suffix, 0, 0, target, &mut chosen).then_some(chosen)
}

fn main() {
    let counts: Vec<usize> = (1..=8)
        .map(|n| solve_queens_bitmask((1u64 << n) - 1, 0, 0, 0))
        .collect();
    assert_eq!(counts, vec![1, 0, 0, 2, 10, 4, 40, 92]);

    let found = subset_sum_pruned(&[3, 34, 4, 12, 5, 2], 9).unwrap();
    assert_eq!(found.iter().sum::<u64>(), 9);
    assert_eq!(subset_sum_pruned(&[3, 34, 4, 12, 5, 2], 30), None);
    println!("Thí nghiệm 2 thành công: 8 hậu bitmask = 92, cắt tỉa tổng tập con khớp!");
}
```

### Thí nghiệm 3: Phản chứng Tham lam Thực nghiệm — Chọn Hoạt động, Đổi tiền & Hai Biến thể Ba lô

Thí nghiệm thứ ba chạy đối chứng song song hai vùng đối lập của thuật toán tham lam: chứng minh chiến lược kết thúc sớm nhất (EFT) đạt tối ưu cho Chọn hoạt động và Ba lô phân số, đồng thời tái hiện chính xác hai thất bại kinh điển của Tham lam ở bài toán Đổi tiền và Ba lô 0/1.

```rust
fn activity_eft(mut intervals: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    intervals.sort_by_key(|&(s, e)| (e, s));
    let mut res = Vec::new();
    let mut last_end = 0;
    for (s, e) in intervals {
        if s >= last_end {
            res.push((s, e));
            last_end = e;
        }
    }
    res
}

fn greedy_knapsack_01_wrong(weights: &[u64], values: &[u64], cap: u64) -> u64 {
    let mut items: Vec<(f64, u64, u64)> = weights
        .iter()
        .zip(values)
        .map(|(&w, &v)| (v as f64 / w as f64, w, v))
        .collect();
    items.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut rem, mut total) = (cap, 0u64);
    for (_, w, v) in items {
        if w <= rem {
            rem -= w;
            total += v;
        }
    }
    total
}

fn dp_knapsack_01_right(weights: &[u64], values: &[u64], cap: usize) -> u64 {
    let mut dp = vec![0u64; cap + 1];
    for (&w, &v) in weights.iter().zip(values) {
        let w = w as usize;
        for c in (w..=cap).rev() {
            dp[c] = dp[c].max(dp[c - w] + v);
        }
    }
    dp[cap]
}

fn main() {
    let sched = activity_eft(vec![(1, 3), (2, 5), (4, 7), (1, 8), (5, 9), (8, 10)]);
    assert_eq!(sched, vec![(1, 3), (4, 7), (8, 10)]);

    // Cùng đầu vào [10, 20, 30], [60, 100, 120], cap = 50:
    // Tham lam chọn 10+20 = 160 (bỏ thừa 20kg!), QHĐ chọn 20+30 = 220!
    let w = [10, 20, 30];
    let v = [60, 100, 120];
    assert_eq!(greedy_knapsack_01_wrong(&w, &v, 50), 160);
    assert_eq!(dp_knapsack_01_right(&w, &v, 50), 220);
    println!("Thí nghiệm 3 thành công: tham lam 0/1 thua 160 < 220 của QHĐ!");
}
```

### Thí nghiệm 4: Lý thuyết số — Euclid Mở rộng, Khóa RSA Mini & Bác bỏ Hợp số Carmichael bằng Miller-Rabin

Thí nghiệm này kết nối trọn vẹn chuỗi mật mã khóa công khai thu nhỏ: sinh hai số nguyên tố bằng sàng, tính khóa bí mật `d` bằng Euclid mở rộng (`mod_inverse`), mã hóa/giải mã thông điệp bằng lũy thừa modulo `u128`, và chứng minh Miller-Rabin tóm gọn số Carmichael `561` và `1729` (những số đánh lừa phép thử Fermat cơ số `2`).

```rust
fn mod_pow_u128(base: u64, mut exp: u64, m: u64) -> u64 {
    if m == 1 {
        return 0;
    }
    let m128 = u128::from(m);
    let mut acc = 1u128;
    let mut b = u128::from(base) % m128;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = (acc * b) % m128;
        }
        exp >>= 1;
        b = (b * b) % m128;
    }
    acc as u64
}

fn mod_inv(a: u64, m: u64) -> Option<u64> {
    let (mut old_r, mut r) = (i128::from(a), i128::from(m));
    let (mut old_s, mut s) = (1i128, 0i128);
    while r != 0 {
        let q = old_r / r;
        (old_r, r) = (r, old_r - q * r);
        (old_s, s) = (s, old_s - q * s);
    }
    (old_r == 1).then(|| old_s.rem_euclid(i128::from(m)) as u64)
}

fn is_prime_miller_rabin(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    const BASES: [u64; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
    for &p in &BASES {
        if n == p {
            return true;
        }
        if n.is_multiple_of(p) {
            return false;
        }
    }
    let s = (n - 1).trailing_zeros();
    let d = (n - 1) >> s;
    for &a in &BASES {
        if a >= n {
            break;
        }
        let mut x = mod_pow_u128(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        let mut ok = false;
        for _ in 1..s {
            x = ((u128::from(x) * u128::from(x)) % u128::from(n)) as u64;
            if x == n - 1 {
                ok = true;
                break;
            }
        }
        if !ok {
            return false;
        }
    }
    true
}

fn main() {
    // Chứng minh Carmichael 1729 lừa phép thử Fermat với a=2 (vì gcd(2,1729)=1): 2^1728 % 1729 == 1!
    assert_eq!(mod_pow_u128(2, 1728, 1729), 1);
    // Nhưng Miller-Rabin tóm gọn 561 và 1729 là hợp số!
    assert!(!is_prime_miller_rabin(561));
    assert!(!is_prime_miller_rabin(1729));
    assert!(is_prime_miller_rabin(2_147_483_647));

    // RSA mini: p=61, q=53 -> n=3233, phi=3120, e=17 -> d=2753
    let (p, q) = (61u64, 53u64);
    let (n, phi, e) = (p * q, (p - 1) * (q - 1), 17u64);
    let d = mod_inv(e, phi).unwrap();
    let cipher = mod_pow_u128(42, e, n);
    let plain = mod_pow_u128(cipher, d, n);
    assert_eq!(plain, 42);
    println!("Thí nghiệm 4 thành công: Miller-Rabin chặn 1729, RSA giải mã khớp 42!");
}
```

### Thí nghiệm 5: KMP trên Chuỗi UTF-8 & Cây Fenwick Dựng Tuyến tính $O(N)$ + `lower_bound`

Thí nghiệm cuối cùng cài đặt KMP trên tiếng Việt UTF-8 (trả về vị trí byte chuẩn xác để cắt lát `&text[idx..]`) cùng một Cây Fenwick hỗ trợ dựng tuyến tính $O(N)$ từ lát cắt, chặn an toàn chỉ số `0` và tìm kiếm nhị phân $O(\log N)$ trực tiếp trên cây.

```rust
fn kmp_vietnamese(text: &str, pattern: &str) -> Vec<usize> {
    let (t, p) = (text.as_bytes(), pattern.as_bytes());
    if p.is_empty() || p.len() > t.len() {
        return Vec::new();
    }
    let mut lps = vec![0usize; p.len()];
    let (mut len, mut i) = (0usize, 1usize);
    while i < p.len() {
        if p[i] == p[len] {
            len += 1;
            lps[i] = len;
            i += 1;
        } else if len != 0 {
            len = lps[len - 1];
        } else {
            i += 1;
        }
    }
    let mut out = Vec::new();
    let mut j = 0;
    for (idx, &b) in t.iter().enumerate() {
        while j > 0 && b != p[j] {
            j = lps[j - 1];
        }
        if b == p[j] {
            j += 1;
        }
        if j == p.len() {
            out.push(idx + 1 - p.len());
            j = lps[j - 1];
        }
    }
    out
}

struct MiniBit(Vec<i64>);

impl MiniBit {
    fn from_slice(xs: &[i64]) -> Self {
        let n = xs.len();
        let mut tree = vec![0i64; n + 1];
        tree[1..=n].copy_from_slice(xs);
        for i in 1..=n {
            let parent = i + i.isolate_lowest_one();
            if parent <= n {
                tree[parent] += tree[i];
            }
        }
        Self(tree)
    }

    fn lower_bound(&self, target: i64) -> Option<usize> {
        let n = self.0.len() - 1;
        if n == 0 {
            return None;
        }
        if target <= 0 {
            return Some(1);
        }
        let (mut idx, mut acc) = (0usize, 0i64);
        let mut step = 1usize << (usize::BITS - 1 - n.leading_zeros());
        while step > 0 {
            let next = idx + step;
            if next <= n && acc + self.0[next] < target {
                idx = next;
                acc += self.0[next];
            }
            step >>= 1;
        }
        (idx < n).then_some(idx + 1)
    }
}

fn main() {
    let text = "xin chào Rust, chào Thuật toán";
    let hits = kmp_vietnamese(text, "chào");
    assert_eq!(hits.len(), 2);
    // Vị trí byte trả về luôn cắt lát cắt &str hợp lệ mà không panic UTF-8!
    assert!(text[hits[0]..].starts_with("chào Rust"));
    assert!(text[hits[1]..].starts_with("chào Thuật toán"));

    let bit = MiniBit::from_slice(&[2, 0, 5, 3, 4]);
    // Tổng tiền tố: [2, 2, 7, 10, 14]
    assert_eq!(bit.lower_bound(7), Some(3));
    assert_eq!(bit.lower_bound(8), Some(4));
    assert_eq!(bit.lower_bound(15), None);
    println!("Thí nghiệm 5 thành công: KMP cắt UTF-8 chuẩn ranh giới và Fenwick Binary Lifting khớp!");
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch60/src/main.rs`)**: Triển khai đầy đủ bảy mô-đun (`error`, `dp`, `backtrack`, `greedy`, `number_theory`, `string_match`, `fenwick`) với `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(...)]`, `0` phụ thuộc ngoài và **`27` bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ bằng `cd code && cargo run -p ch60` và `cd code && cargo test -p ch60` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test -D warnings`).

### Giải phẫu Kiến trúc Crate `ch60` & Bất biến Kỹ thuật

Crate `code/ch60/src/main.rs` đóng gói trọn vẹn sáu mô thức thuật toán vào bảy mô-đun liên kết bằng hợp đồng lỗi và bất biến rõ ràng (đồng thời tái xuất các ký hiệu công khai ở gốc crate để sử dụng gọn nhẹ):

1. **Mô-đun `error` (`AlgoError`)**: Chuẩn hóa toàn bộ lỗi miền thành năm biến thể có ngữ nghĩa rõ ràng: `LengthMismatch`, `BudgetExceeded`, `Overflow`, `InvalidInput` và `NoModularInverse`, cài đặt đầy đủ `Display` và `std::error::Error`.
2. **Mô-đun `dp`**:
   - Đối chiếu ba thế hệ Fibonacci: `fib_naive`, `fib_memo` (top-down cache, chặn `n > 93`), `fib_checked` (bottom-up kiểm tràn) và `fib_dp`.
   - `coin_change` và `coin_change_plan` (trả `CoinPlan { coin_count, coins }`) bỏ qua đồng xu `0` và áp dụng trần bộ nhớ `MAX_DP_CELLS = 1_000_000`.
   - `longest_common_subsequence` dùng hai hàng cuộn $O(\min(m, n))$ trên L1 Cache; `lcs_reconstruct` dùng một bảng phẳng một chiều duy nhất trên Heap để khôi phục chuỗi kết quả.
   - `knapsack_01` duyệt sức chứa ngược với `saturating_add`; `knapsack_01_plan` kiểm tra độ dài song song `weights`/`values`, chặn tràn bằng `checked_add` và trả về `KnapsackPlan`.
3. **Mô-đun `backtrack`**:
   - `permutations` thực thi khuôn mẫu *Thử → Đệ quy → Lùi lại* trên bộ đệm dùng chung không sao chép ở nút trung gian.
   - `n_queens` (bảng `QueensScratch`), `n_queens_bitmask` (mặt nạ bit `u64` chạy trên thanh ghi CPU với `isolate_lowest_one()`, chặn `MAX_QUEENS_N = 16`), và `n_queens_first_board` dừng sớm khi tìm thấy nghiệm đầu tiên.
   - `subset_sum_exact` cắt tỉa sớm nhờ sắp xếp giảm dần và mảng tổng hậu tố `u128`.
4. **Mô-đun `greedy`**:
   - `select_activities` và `select_activities_checked` kiểm tra `start <= end`, sắp xếp theo `(end, start)` tất định để bảo đảm tính tối ưu qua lập luận hoán đổi.
   - `greedy_change` và `fractional_knapsack` tạo thành cặp đối chứng trực diện: một bên chỉ ra nơi tham lam sai/bó tay (`[1, 3, 4]` và `[4, 3]`), một bên chứng minh nơi tham lam tối ưu khi hàng cắt nhỏ được (`fractional_knapsack`).
5. **Mô-đun `number_theory`**:
   - `gcd`, `lcm`, `lcm_checked` (chia trước nhân sau + `checked_mul`).
   - `extended_gcd` giải đồng nhất thức Bézout bằng vòng lặp an toàn ngăn xếp, làm nền cho `mod_inverse` chuẩn hóa bằng `rem_euclid`.
   - `sieve_primes`, `mod_pow` / `mod_pow_checked` (mở rộng `u128` + chặn `modulo == 0`), và `is_prime_u64` (Miller-Rabin tất định 12 cơ số cho toàn bộ số `64`-bit).
6. **Mô-đun `string_match`**:
   - `kmp_prefix_table` và `kmp_search` đạt cận chặt $O(N + M)$ trên lát cắt byte UTF-8 tự đồng bộ.
   - `rabin_karp_search` thực thi băm cuộn trong `u128` kèm đối chiếu byte trực tiếp triệt tiêu dương tính giả.
7. **Mô-đun `fenwick` (`FenwickTree`)**:
   - Cung cấp cả hai bộ khởi tạo `new(n)` và `from_slice(&[i64])` (dựng $O(N)$), cùng cặp phương thức song hành: phiên bản phòng thủ không `panic!` (`update` bỏ qua `i == 0`, `prefix_sum`, `range_sum`) và phiên bản kiểm biên chặt trả `Result` (`try_update`, `try_prefix_sum`, `try_range_sum`), cộng thêm `lower_bound` $O(\log N)$ bằng kỹ thuật Binary Lifting.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi tự viết các thuật toán quy hoạch động, quay lui tổng quát, sắp xếp tham lam số thực và cây Fenwick bằng Rust 2024, đây là `5` mã lỗi trình biên dịch phổ biến nhất bạn sẽ gặp cùng cách hóa giải chuẩn mực:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi trong chương này | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0277** | `the trait bound 'f64: Ord' is not satisfied` | Gọi `.sort()` trực tiếp trên `Vec<f64>` khi sắp xếp tỷ lệ giá trị/trọng lượng trong `fractional_knapsack`. Kiểu `f64` không cài `Ord` vì `NaN` phá vỡ thứ tự toàn phần. | Kiểm tra `!w.is_finite()` ở đầu hàm rồi gọi `ratios.sort_by(f64::total_cmp)` hoặc `b.0.total_cmp(&a.0)` (tuyệt đối tránh `.partial_cmp(..).unwrap()`). |
| **E0508** | `cannot move out of type '[T]', a non-copy slice` | Cố gắng gán `let picked: T = items[0];` trong hàm quay lui tổng quát `permutations<T: Clone>(items: &[T])` khi `T` chưa cài `Copy`. | Mượn tham chiếu `&items[0]` hoặc gọi tường minh `items[0].clone()` theo đúng ràng buộc `T: Clone`. |
| **E0502** | `cannot borrow 'dp' as mutable because it is also borrowed as immutable` | Giữ một tham chiếu đọc hàng trước `let prev = &dp[0];` rồi vẫn tiếp tục dùng `prev` sau khi ghi vào `dp[1][1] = ...` trên cùng một `Vec<Vec<usize>>`. | Tách vùng nhớ qua `dp.split_at_mut(1)`, dùng mảng phẳng 1D tính chỉ số đọc/ghi tách biệt, hoặc viết trực tiếp biểu thức `dp[1][1] = dp[0][0] + 1` mà không giữ biến tham chiếu trung gian. |
| **E0596** | `cannot borrow 'tree' as mutable, as it is not declared as mutable` | Khai báo mảng bảng quy hoạch động hoặc mảng `tree` của Fenwick bằng `let tree = vec![0i64; n + 1];` rồi thực hiện `tree[i] += delta`. | Khai báo `let mut tree = ...` cho mảng trạng thái cần đột biến tại chỗ. |
| **E0382** | `borrow of moved value: 'coins'` | Truyền thẳng `coins: Vec<u64>` theo giá trị (Move) vào `greedy_change(coins, amount)` rồi lại đọc `coins` ở dòng kế tiếp (ví dụ truyền tiếp vào `coin_change`). | Đổi chữ ký nhận lát cắt mượn `&[u64]` nếu hàm không cần sở hữu/sắp xếp tại chỗ, hoặc chỉ `.clone()` khi thực sự cần giữ lại bản gốc để truyền tiếp. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch một đoạn mã cài lỗi tổng hợp đặc trưng cho các thuật toán trong chương, trình biên dịch Rust 2024 tách thành hai pha kiểm tra: pha đầu chặn lỗi ràng buộc `Ord` của `f64` (`E0277`), và sau khi sửa sang `f64::total_cmp`, pha thứ hai kích hoạt **Borrow Checker** bắt gọn đồng loạt cả bốn lỗi `E0508`, `E0502`, `E0596` và `E0382`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
fn broken_algo<T: Clone>(items: &[T], coins: Vec<u64>, mut ratios: Vec<f64>) {
    // 1. E0277: f64 không cài Ord trong Ba lô phân số
    ratios.sort();

    // 2. E0508: di chuyển phần tử kiểu T chưa chắc Copy ra khỏi lát cắt &[T]
    let _picked: T = items[0];

    // 3. E0502: giữ tham chiếu hàng trước &dp[0] trong khi ghi dp[1]
    let mut dp = vec![vec![0usize; 4]; 2];
    let prev = &dp[0];
    dp[1][1] = prev[0] + 1;
    let _keep = prev[1];

    // 4. E0596: quên mut trên mảng cây Fenwick hoặc bảng DP
    let tree = vec![0i64; 5];
    tree[1] += 10;

    // 5. E0382: dùng lại `coins` sau khi đã move vào hàm
    drop(coins);
    println!("Mệnh giá đã thử: {:?}", coins);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0277]: the trait bound `f64: Ord` is not satisfied
   --> /tmp/ch60_diag.rs:3:12
    |
  3 |     ratios.sort();
    |            ^^^^ the trait `Ord` is not implemented for `f64`
    |
note: required by a bound in `slice::<impl [T]>::sort`

--- Sau khi sửa E0277 thành `ratios.sort_by(f64::total_cmp);` ---

error[E0508]: cannot move out of type `[T]`, a non-copy slice
 --> /tmp/ch60_diag2.rs:5:22
  |
5 |     let _picked: T = items[0];
  |                      ^^^^^^^^
  |                      |
  |                      cannot move out of here
  |                      move occurs because `items[_]` has type `T`, which does not implement the `Copy` trait
  |
help: consider borrowing here
  |
5 |     let _picked: T = &items[0];
  |                      +
help: consider cloning the value if the performance cost is acceptable
  |
5 |     let _picked: T = items[0].clone();
  |                              ++++++++

error[E0502]: cannot borrow `dp` as mutable because it is also borrowed as immutable
  --> /tmp/ch60_diag2.rs:10:5
   |
 9 |     let prev = &dp[0];
   |                 -- immutable borrow occurs here
10 |     dp[1][1] = prev[0] + 1;
   |     ^^ mutable borrow occurs here
11 |     let _keep = prev[1];
   |                 ---- immutable borrow later used here
   |
   = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices

error[E0596]: cannot borrow `tree` as mutable, as it is not declared as mutable
  --> /tmp/ch60_diag2.rs:15:5
   |
15 |     tree[1] += 10;
   |     ^^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
14 |     let mut tree = vec![0i64; 5];
   |         +++

error[E0382]: borrow of moved value: `coins`
  --> /tmp/ch60_diag2.rs:19:39
   |
 1 | fn broken_algo<T: Clone>(items: &[T], coins: Vec<u64>, mut ratios: Vec<f...
   |                                       ----- move occurs because `coins` has type `Vec<u64>`, which does not implement the `Copy` trait
...
18 |     drop(coins);
   |          ----- value moved here
19 |     println!("Mệnh giá đã thử: {:?}", coins);
   |                                       ^^^^^ value borrowed here after move
   |
help: consider cloning the value if the performance cost is acceptable
   |
18 |     drop(coins.clone());
   |               ++++++++
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Nhận diện cấu trúc quyết định hiệu năng gấp hàng tỷ lần**: Bài toán con chồng lặp + cấu trúc con tối ưu thuộc về **Quy hoạch động**; tìm cấu hình thỏa hệ ràng buộc dùng **Quay lui cắt tỉa**; quyết định cục bộ chỉ an toàn với **Tham lam** khi chứng minh được bằng lập luận hoán đổi.
2. **Quy hoạch động tối ưu bộ nhớ đệm và kiểm soát tràn**: Dùng đệm cuộn hai hàng khi chỉ cần giá trị tối ưu, dùng mảng phẳng một chiều khi cần truy vết, duyệt sức chứa **ngược** trong ba lô 0/1, và luôn chặn trần `MAX_DP_CELLS` cùng `checked_add`.
3. **Quay lui hiện đại chạy trên thanh ghi**: Giữ một bản nháp `&mut` duy nhất theo khuôn *Thử → Đệ quy → Lùi lại*, thay mảng đánh dấu Heap bằng mặt nạ bit `u64` (`isolate_lowest_one()`) khi trạng thái đủ nhỏ, và cắt tỉa sớm bằng cận trên hậu tố.
4. **Lý thuyết số an toàn đòi hỏi mở rộng `u128` và phép thử mạnh**: Dùng `extended_gcd` + `rem_euclid` cho nghịch đảo modulo, nâng `u128` khi nhân modulo chống tràn số, chặn `modulo == 0`, và thay phép thử Fermat bằng Miller-Rabin tất định 12 cơ số để bác bỏ hợp số Carmichael.
5. **KMP & Fenwick bảo toàn bất biến biên**: KMP tiến một chiều trên byte UTF-8 tự đồng bộ tránh ReDoS; Rabin-Karp phải xác nhận byte khi trùng băm; Cây Fenwick 1-indexed dựng được trong $O(N)$ (`from_slice`), hỗ trợ `lower_bound` $O(\log N)$ với phần tử không âm, và luôn phải chặn chỉ số `0` tránh vòng lặp vô hạn.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Quy hoạch động Có Truy vết: Dãy con Tăng Dài nhất `longest_increasing_subsequence_path`)**:
   Cài đặt hàm `pub fn longest_increasing_subsequence_path(nums: &[i32]) -> Vec<i32>` trả về **chính dãy con tăng nghiêm ngặt dài nhất** của `nums` (không chỉ độ dài như LeetCode 300 thông thường).
   - Duy trì hai mảng song song `dp: Vec<usize>` (`dp[i]` là độ dài dãy tăng kết thúc tại `i`) và `parent: Vec<Option<usize>>` để truy vết chỉ số phần tử đứng ngay trước `nums[i]`.
   - Xử lý sạch trường hợp mảng rỗng (`vec![]`) và mảng giảm dần (`vec![nums[0]]`), khôi phục dãy tăng đúng thứ tự xuôi bằng `.reverse()`.
   - Viết `#[test]` và `fn main()` kiểm chứng dãy kết quả thực sự tăng nghiêm ngặt và có độ dài tối ưu (ví dụ `[10, 9, 2, 5, 3, 7, 101, 18]` cho độ dài `4`, như `[2, 3, 7, 18]` hoặc `[2, 3, 7, 101]`).

2. **Bài tập 2 (Trung bình — Kết hợp Quay lui & Lý thuyết số: Tổ hợp Tổng Nguyên tố `prime_sum_combinations`)**:
   Sử dụng hàm `is_prime_u64` của crate `ch60`, cài đặt hàm `pub fn prime_sum_combinations(candidates: &[u64], k: usize) -> Result<Vec<Vec<u64>>, AlgoError>`.
   - Kiểm tra hợp lệ: nếu `k == 0`, trả về `Err(AlgoError::InvalidInput("k phải >= 1"))`; nếu `k > candidates.len()`, trả về `Ok(vec![])`.
   - Sắp xếp bản sao của `candidates` tăng dần để sinh tổ hợp đúng thứ tự từ điển, áp dụng quay lui *Thử → Đệ quy → Lùi lại* kèm **cắt tỉa sớm** khi số phần tử còn lại không đủ chọn cho đủ `k` (`candidates.len() - idx < k - current.len()`).
   - Khi đủ `k` phần tử, cộng tổng bằng `checked_add` (trả `Err(AlgoError::Overflow)` nếu tràn `u64`) và dùng `is_prime_u64(sum)` để lọc giữ lại các tổ hợp có tổng là số nguyên tố (bảo đảm loại trừ được cả tổng là hợp số Carmichael như `561`!). Viết `#[test]` và `fn main()` kiểm chứng đầy đủ.

3. **Bài tập 3 (Nâng cao — Cây Fenwick & Nén Tọa độ: Đếm Nghịch thế `count_inversions` và Truy vấn Thứ tự Động `kth_active_element`)**:
   Sử dụng `FenwickTree` (`new`, `try_update`, `try_prefix_sum`, `lower_bound`) và `AlgoError` của crate `ch60`, cài đặt hai hàm:
   - `pub fn count_inversions(nums: &[i64]) -> Result<u64, AlgoError>`: đếm số cặp nghịch thế $(i < j$ nhưng `nums[i] > nums[j]`) trong thời gian **$O(N \log N)$** bằng cách nén tọa độ (`sort_unstable` + `dedup` + `binary_search`) ánh xạ giá trị tùy ý (kể cả số âm hay số rất lớn) sang chỉ số `1..=m` trên `FenwickTree`.
   - `pub fn kth_active_element(counts: &FenwickTree, k: i64) -> Result<Option<usize>, AlgoError>`: chặn `k <= 0` bằng `Err(AlgoError::InvalidInput)`, sau đó gọi trực tiếp `counts.lower_bound(k)` để tìm phần tử thứ `k` trong đa tập động ở tốc độ $O(\log N)$.
   - Viết `#[test]` đối chiếu kết quả `count_inversions` với vòng lặp vét cạn $O(N^2)$ trên nhiều dãy chứa số âm, số trùng lặp và dãy đảo ngược, cùng `fn main()` minh họa hoàn chỉnh.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Khởi tạo `dp = vec![1usize; n]` và `parent = vec![None; n]`. Ở mỗi cặp `j < i` mà `nums[j] < nums[i]` và `dp[j] + 1 > dp[i]`, cập nhật `dp[i] = dp[j] + 1` và `parent[i] = Some(j)`. Tìm chỉ số `best_idx` có `dp[best_idx]` lớn nhất, rồi lần ngược theo `while let Some(idx) = cur` đẩy `nums[idx]` vào vector kết quả và đảo ngược một lần cuối.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn longest_increasing_subsequence_path(nums: &[i32]) -> Vec<i32> {
    if nums.is_empty() {
        return Vec::new();
    }
    let n = nums.len();
    let mut dp = vec![1usize; n];
    let mut parent: Vec<Option<usize>> = vec![None; n];

    let mut best_idx = 0usize;
    for i in 1..n {
        for j in 0..i {
            if nums[j] < nums[i] && dp[j] + 1 > dp[i] {
                dp[i] = dp[j] + 1;
                parent[i] = Some(j);
            }
        }
        if dp[i] > dp[best_idx] {
            best_idx = i;
        }
    }

    let mut path = Vec::with_capacity(dp[best_idx]);
    let mut cur = Some(best_idx);
    while let Some(idx) = cur {
        path.push(nums[idx]);
        cur = parent[idx];
    }
    path.reverse();
    path
}

#[cfg(test)]
mod test_ex1 {
    use super::*;

    #[test]
    fn lis_path_is_strictly_increasing_and_optimal() {
        let path = longest_increasing_subsequence_path(&[10, 9, 2, 5, 3, 7, 101, 18]);
        assert_eq!(path.len(), 4);
        assert!(path.windows(2).all(|w| w[0] < w[1]));

        assert_eq!(longest_increasing_subsequence_path(&[0, 1, 0, 3, 2, 3]).len(), 4);
        assert_eq!(longest_increasing_subsequence_path(&[5, 4, 3, 2, 1]), vec![5]);
        assert!(longest_increasing_subsequence_path(&[]).is_empty());
    }
}

fn main() {
    let seq = [10, 9, 2, 5, 3, 7, 101, 18];
    let lis = longest_increasing_subsequence_path(&seq);
    assert_eq!(lis.len(), 4);
    println!("Bài tập 1 hoàn tất: LIS = {:?} (độ dài {})", lis, lis.len());
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Trong hàm đệ quy `backtrack(start, sorted, k, current, out)`: đặt điều kiện dừng khi `current.len() == k`, lúc này dùng `current.iter().try_fold(0u64, |acc, &x| acc.checked_add(x))` để tính tổng an toàn và gọi `is_prime_u64(sum)`. Trước vòng lặp `for idx in start..sorted.len()`, cắt tỉa nếu `sorted.len() - start < k - current.len()`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn prime_sum_combinations(
    candidates: &[u64],
    k: usize,
) -> Result<Vec<Vec<u64>>, AlgoError> {
    if k == 0 {
        return Err(AlgoError::InvalidInput("k phải >= 1"));
    }
    if k > candidates.len() {
        return Ok(Vec::new());
    }

    let mut sorted = candidates.to_vec();
    sorted.sort_unstable();

    fn dfs(
        start: usize,
        sorted: &[u64],
        k: usize,
        current: &mut Vec<u64>,
        results: &mut Vec<Vec<u64>>,
    ) -> Result<(), AlgoError> {
        if current.len() == k {
            let sum = current
                .iter()
                .try_fold(0u64, |acc, &x| acc.checked_add(x))
                .ok_or(AlgoError::Overflow("tổng tổ hợp tràn u64"))?;
            if is_prime_u64(sum) {
                results.push(current.clone());
            }
            return Ok(());
        }
        let needed = k - current.len();
        if sorted.len() - start < needed {
            return Ok(());
        }
        let limit = sorted.len() - needed;
        for idx in start..=limit {
            current.push(sorted[idx]);
            dfs(idx + 1, sorted, k, current, results)?;
            current.pop();
        }
        Ok(())
    }

    let mut results = Vec::new();
    let mut current = Vec::with_capacity(k);
    dfs(0, &sorted, k, &mut current, &mut results)?;
    Ok(results)
}

#[cfg(test)]
mod test_ex2 {
    use super::*;

    #[test]
    fn prime_sum_filters_composites_and_carmichael() {
        let combos = prime_sum_combinations(&[1, 2, 3, 4], 2).unwrap();
        // Các cặp có tổng nguyên tố: [1,2]=3, [1,4]=5, [2,3]=5, [3,4]=7
        assert_eq!(combos, vec![vec![1, 2], vec![1, 4], vec![2, 3], vec![3, 4]]);

        // Đảm bảo tổng bằng số Carmichael 561 (1 + 560 = 561) bị loại bỏ chính xác!
        let carmichael = prime_sum_combinations(&[1, 560], 2).unwrap();
        assert!(carmichael.is_empty());

        assert!(matches!(
            prime_sum_combinations(&[1, 2], 0),
            Err(AlgoError::InvalidInput(_))
        ));
        assert!(prime_sum_combinations(&[1, 2], 5).unwrap().is_empty());
    }
}

fn main() -> Result<(), AlgoError> {
    let ans = prime_sum_combinations(&[1, 2, 3, 4], 2)?;
    assert_eq!(ans.len(), 4);
    println!("Bài tập 2 hoàn tất: tìm thấy {} tổ hợp có tổng nguyên tố: {:?}", ans.len(), ans);
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Để đếm nghịch thế không mất nhiều công quét phải sang trái, hãy **duyệt từ phải sang trái (`for &x in nums.iter().rev()`)**: nén `x` sang hạng `rank` (`1..=m`) bằng `coords.binary_search(&x)` cộng `1`. Số lượng phần tử đứng bên phải nhỏ hơn `x` chính là `ft.try_prefix_sum(rank - 1)?`! Sau đó cập nhật `ft.try_update(rank, 1)?`. Hàm `kth_active_element` chỉ cần kiểm tra `k <= 0` rồi gọi thẳng `counts.lower_bound(k)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn count_inversions(nums: &[i64]) -> Result<u64, AlgoError> {
    if nums.len() < 2 {
        return Ok(0);
    }
    let mut coords = nums.to_vec();
    coords.sort_unstable();
    coords.dedup();

    let mut ft = FenwickTree::new(coords.len());
    let mut inversions = 0u64;
    for &x in nums.iter().rev() {
        let rank = coords
            .binary_search(&x)
            .map_err(|_| AlgoError::InvalidInput("không tìm thấy tọa độ đã nén"))?
            + 1;
        if rank > 1 {
            let smaller_right = ft.try_prefix_sum(rank - 1)?;
            inversions += smaller_right as u64;
        }
        ft.try_update(rank, 1)?;
    }
    Ok(inversions)
}

pub fn kth_active_element(counts: &FenwickTree, k: i64) -> Result<Option<usize>, AlgoError> {
    if k <= 0 {
        return Err(AlgoError::InvalidInput("thứ hạng k phải >= 1"));
    }
    Ok(counts.lower_bound(k))
}

#[cfg(test)]
mod test_ex3 {
    use super::*;

    fn brute_inversions(nums: &[i64]) -> u64 {
        let mut cnt = 0u64;
        for i in 0..nums.len() {
            for j in (i + 1)..nums.len() {
                if nums[i] > nums[j] {
                    cnt += 1;
                }
            }
        }
        cnt
    }

    #[test]
    fn fenwick_inversions_match_bruteforce_with_negatives_and_dups() {
        for sample in [
            vec![2, 4, 1, 3, 5],
            vec![5, 4, 3, 2, 1],
            vec![-10, 1_000_000_000, -10, -50, 0, -50],
            vec![1, 1, 1, 1],
            vec![],
        ] {
            assert_eq!(count_inversions(&sample), Ok(brute_inversions(&sample)));
        }
    }

    #[test]
    fn kth_active_element_queries_frequency_tree() {
        let ft = FenwickTree::from_slice(&[2, 0, 3, 1]).unwrap();
        assert_eq!(kth_active_element(&ft, 1), Ok(Some(1)));
        assert_eq!(kth_active_element(&ft, 2), Ok(Some(1)));
        assert_eq!(kth_active_element(&ft, 3), Ok(Some(3)));
        assert_eq!(kth_active_element(&ft, 6), Ok(Some(4)));
        assert_eq!(kth_active_element(&ft, 7), Ok(None));
        assert!(matches!(
            kth_active_element(&ft, 0),
            Err(AlgoError::InvalidInput(_))
        ));
    }
}

fn main() -> Result<(), AlgoError> {
    let data = [8, 4, 2, 1];
    let inv = count_inversions(&data)?;
    assert_eq!(inv, 6);

    let freq = FenwickTree::from_slice(&[2, 0, 3, 1])?;
    let third = kth_active_element(&freq, 3)?;
    assert_eq!(third, Some(3));
    println!("Bài tập 3 hoàn tất: nghịch thế = {inv}, phần tử thứ 3 nằm ở ngăn {third:?}");
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Thomas H. Cormen, Charles E. Leiserson, Ronald L. Rivest & Clifford Stein — *Introduction to Algorithms (CLRS)*, 4th ed. (MIT Press, 2022): Dynamic Programming (Ch. 14), Greedy (Ch. 15), Number Theory (Ch. 31).
2. Steven S. Skiena — *The Algorithm Design Manual*, 3rd ed. (Springer, 2020): thiết kế quay lui cắt tỉa nhánh và quy hoạch động.
3. Antti Laaksonen — *Competitive Programmer's Handbook* (2018).
