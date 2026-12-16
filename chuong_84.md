# Chương 84: Định lượng & Chênh lệch thống kê — Đồng liên kết, Kalman & Kiểm định tiến (Quant & Statistical Arbitrage — OpenAlgo III)

## Giới thiệu & Mục tiêu học tập

> ⚠️ **Đây là tài liệu kỹ thuật phần mềm và toán tài chính, không phải lời khuyên đầu tư.** Mọi chuỗi giá, ma trận lợi suất và kết quả mô phỏng trong chương được sinh bằng bộ tạo số giả ngẫu nhiên tất định với hạt giống cố định. Giao dịch đòn bẩy và bán khống có thể gây thua lỗ vượt quá vốn gốc.

Nếu [Chương 82](./chuong_82.md) (*OpenAlgo I*) dạy cách đọc từng cây nến dưới kỷ luật chống nhìn trộm tương lai và [Chương 83](./chuong_83.md) (*OpenAlgo II*) mở ra không gian phi tuyến của quyền chọn Black–Scholes và biến động ngụ ý, thì Chương 84 khép lại bộ ba tài chính định lượng (*OpenAlgo III*) bằng bài toán khó nhất của toàn ngành giao dịch định lượng: **phân biệt một quy luật thống kê có thật trên dữ liệu tài chính với một ảo ảnh do ngẫu nhiên và chọn lọc mẫu tạo ra**.

Trên thị trường tài chính thực tế, phần lớn những vụ sụp đổ ngoạn mục của các quỹ đầu cơ định lượng không bắt nguồn từ lỗi cú pháp lập trình hay thiếu công thức toán học cao cấp, mà xuất phát từ việc đặt niềm tin mù quáng vào những con số thống kê đẹp trên dữ liệu quá khứ. Ba bài học lịch sử và thực nghiệm cốt lõi dưới đây định hình toàn bộ kiến trúc của chương này:

1. **Thảm họa LTCM (1998 — lỗ hơn 4,6 tỷ USD) & Cú sụp *Quant Quake* tháng 8/2007**: Quỹ Long-Term Capital Management xây dựng các vị thế chênh lệch hội tụ dựa trên giả định rằng tương quan lịch sử cao và phương sai phân phối chuẩn sẽ giữ nguyên trật tự khi giải ngân đòn bẩy lớn. Khi nước Nga vỡ nợ tháng 8/1998, những cặp tài sản từng tương quan chặt chẽ suốt nhiều năm đồng loạt tách rời không quay lại, tạo ra mức lỗ đuôi béo vượt xa mọi ngưỡng **Giá trị chịu rủi ro (VaR)**. Tương tự, vào tuần lễ đầu tháng 8/2007, hàng loạt quỹ trung tính thị trường cùng nắm giữ các danh mục giao dịch cặp đồng dạng buộc phải thanh lý cưỡng bức dây chuyền trong vài ngày — chứng minh rằng tương quan có thể đảo chiều ngay đúng lúc mô hình dựa vào nó nhất, và VaR 95% hoàn toàn im lặng trước mức độ thảm khốc của `5%` kịch bản xấu nhất còn lại.
2. **Ảo giác Tương quan Giả (*Spurious Correlation*) so với Đồng liên kết (*Cointegration*)**: Trong giáo trình gốc OpenAlgo cũng như nhiều bài blog nhập môn giao dịch cặp (*pairs trading*), lỗi kinh điển nhất là quét toàn sàn để tìm hai cổ phiếu có hệ số tương quan giá Pearson $\rho > 0{,}95$ rồi vào lệnh mua mã thấp, bán mã cao. Về mặt toán học, hai bước ngẫu nhiên độc lập cùng trôi theo xu hướng vĩ mô dễ dàng đạt tương quan trên `0,97`, nhưng hiệu số giữa chúng vẫn là một bước ngẫu nhiên với phương sai tăng tuyến tính theo thời gian ($t \cdot \sigma^2$). Thí nghiệm đối chứng cốt lõi của chương này cho thấy hai cặp có tương quan gần như ngang nhau (`0,9893` so với `0,9772`), nhưng **nửa chu kỳ kéo về** (*half-life*) lại chênh nhau gần **gấp mười lần** (`3,6` phiên so với `35,0` phiên) — giao dịch cặp thứ hai đồng nghĩa với việc giam vốn vô thời hạn trong một vị thế có thể giãn rộng mãi mãi.
3. **Trôi Tỉ lệ Phòng vệ (*Beta Drift*) & Cạm bẫy Quá khớp Ngược nhìn (*Backtest Overfitting*)**: Ngay cả khi hai tài sản thực sự đồng liên kết, tỉ lệ phòng vệ $\beta$ ước lượng bằng hồi quy bình phương tối thiểu tĩnh (**OLS**) chỉ đại diện cho trung bình toàn giai đoạn lịch sử, bỏ qua những chuyển dịch cơ cấu ngành hay thanh khoản khiến $\beta$ trôi dần theo thời gian. Tệ hơn nữa, nếu một nhóm nghiên cứu thử `1.000` tổ hợp tham số trên cùng một bộ dữ liệu lịch sử, toán học xác suất bảo đảm sẽ luôn có ít nhất một bộ tham số cho đường vốn tăng vọt ngay cả khi tín hiệu thật bằng không. Khi rời khỏi tập dữ liệu đã tối ưu để chạy ngoài mẫu, hiệu suất lập tức sụt giảm — và chỉ **kiểm định tiến (*walk-forward validation*)** mới đo được chính xác phần ảo ảnh bị quá khớp đó.

Toàn bộ động cơ định lượng của chương được xây dựng hoàn chỉnh bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, `0` cảnh báo biên dịch) trong crate [code/ch84/src/main.rs](./code/ch84/src/main.rs), gồm sáu tầng tính toán gắn kết chặt chẽ với nhau:

| Tầng động cơ định lượng | Trách nhiệm toán học & phòng thủ sai lệch | Thành phần trong [code/ch84/src/main.rs](./code/ch84/src/main.rs) |
|---|---|---|
| **1. Thống kê nền & OLS** | Phương sai mẫu hiệu chỉnh Bessel (`n - 1`), tương quan có chặn suy biến `Option`, hồi quy OLS kèm hai bất biến phần dư | `mean`, `variance`, `stddev`, `covariance`, `correlation`, `RegressionResult`, `regression`, `residuals` |
| **2. Kiểm định đồng liên kết** | Hồi quy kiểu Dickey–Fuller $\Delta e_t = \lambda e_{t-1}$ trên phần dư, tính nửa chu kỳ hồi quy $\ln(0{,}5) / \lambda$ | `CointegrationResult`, `cointegration_test` |
| **3. Bộ lọc Kalman 1 chiều** | Ước lượng trực tuyến tỉ lệ phòng vệ $\beta_t$ từng bước theo quy tắc Bayes với nhiễu quá trình $Q$ và nhiễu đo $R$ | `KalmanFilter`, `KalmanFilter::new`, `KalmanFilter::update` |
| **4. Danh mục & Rủi ro đuôi** | Hiệp phương sai đa tài sản, tỷ số Sharpe, phân vị lỗ lịch sử `VaR` và thước đo nhất quán `Expected Shortfall` | `PortfolioStats`, `portfolio_stats`, `value_at_risk`, `expected_shortfall` |
| **5. Kiểm định tiến & Nhiễu hash** | Cửa sổ trượt trong mẫu / ngoài mẫu trên hàm chấm điểm tổng quát `FnMut`, đo mức sụt giảm do quá khớp bằng `splitmix64` | `TestSegment`, `WalkForwardResult`, `walk_forward`, `deterministic_noise` |
| **6. Sinh dữ liệu tất định** | Tái tạo hai cặp đối chứng (đồng liên kết thật vs tương quan giả) và chuỗi lợi suất chuẩn xấp xỉ CLT | `gen_cointegrated_pair`, `gen_correlated_only_pair`, `gen_returns` |

Kiến thức chương này kế thừa trực tiếp kỷ luật biểu diễn số thực IEEE 754 `f64` từ [Chương 03](./chuong_03.md), bố cục bộ nhớ Stack và lát cắt bất biến `&[f64]` từ [Chương 05](./chuong_05.md) và [Chương 09](./chuong_09.md), xử lý suy biến an toàn bằng `Option<T>` từ [Chương 11](./chuong_11.md), closure `FnMut` và đường ống iterator `.windows(2)` từ [Chương 15](./chuong_15.md) và [Chương 16](./chuong_16.md), phương pháp kiểm thử bất biến tất định ở [Chương 55](./chuong_55.md), chi phí thực thi cùng cổng rủi ro ở [Chương 69](./chuong_69.md) và [Chương 77](./chuong_77.md), cũng như nền tảng chỉ báo và phái sinh ở [Chương 82](./chuong_82.md)–[Chương 83](./chuong_83.md), trước khi [Chương 85](./chuong_85.md) tích hợp toàn bộ hệ sinh thái HFT (tra cứu thuật ngữ chuẩn hóa Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md)).

Mục tiêu học tập:
- Phân biệt tương quan chuỗi giá với đồng liên kết phần dư và tính nửa chu kỳ.
- Cài đặt hồi quy bình phương tối thiểu an toàn với kiểm tra suy biến bằng Option.
- Thiết kế bộ lọc Kalman một chiều cập nhật tỉ lệ phòng vệ theo quy tắc Bayes.
- Đo hiệu ứng đa dạng hóa danh mục qua ma trận hiệp phương sai và chỉ số Sharpe.
- So sánh Giá trị chịu rủi ro VaR với Thiếu hụt kỳ vọng ES ở vùng đuôi phân phối.
- Phát hiện quá khớp bằng kiểm định tiến trượt và hàm băm nhiễu tất định splitmix64.

---

## Hình tượng hóa đời sống

Để thấu hiểu bản chất toán học đằng sau năm công cụ định lượng của chương trước khi viết từng dòng Rust, hãy gắn mỗi khái niệm với một hình ảnh cơ học hoặc vận hành cụ thể ngoài đời thực: **hai người đi bộ có dây buộc**, **thời gian nửa rã của lò xo**, **la bàn Bayes tự cân trọng số**, **túi khí đo mức va chạm trung bình**, và **kỳ thi thử đề mới**.

```text
┌───────────────────────────────────────────────────────────────────────────────────────────────┐
│  1. TƯƠNG QUAN VS ĐỒNG LIÊN KẾT = "ĐI CÙNG HƯỚNG" VS "BUỘC CHUNG DÂY CO GIÃN"                 │
│                                                                                               │
│   TƯƠNG QUAN CAO (0,977): Hai người leo núi đi cùng chiều ↗ ↗ ↘ ↗ ↗                           │
│     • Khoảng cách giữa họ không bị ràng buộc: người B có thể đi nhanh hơn một chút mỗi ngày   │
│       và bỏ xa người A hàng ki-lô-mét mà hệ số tương quan giá vẫn gần +1,0!                   │
│                                                                                               │
│   ĐỒNG LIÊN KẾT (0,989 + λ = −0,191): Hai người bị nối bởi MỘT SỢI DÂY CAO SU                 │
│     • Họ có thể đi dạo khắp cả quả đồi (cả hai chuỗi giá đều không dừng), NHƯNG hễ khoảng     │
│       cách giãn ra quá mức cân bằng, lực đàn hồi kéo hai người xích lại gần nhau!             │
├───────────────────────────────────────────────────────────────────────────────────────────────┤
│  2. NỬA CHU KỲ (HALF-LIFE) = BAO LÂU THÌ CHÊNH LỆCH CO LẠI MỘT NỬA?                           │
│                                                                                               │
│   Chênh lệch (Spread)                                                                         │
│      ▲                                                                                        │
│      │╲                                                                                       │
│      │ ╲___              Cặp đồng liên kết (λ = −0,1907 → nửa chu kỳ = 3,6 phiên)             │
│      │     ╲______       → Tiền xoay vòng nhanh, rủi ro giam vốn thấp → GIAO DỊCH ĐƯỢC!       │
│    0 ┼───────────────────────                                                                 │
│      │╲                                                                                       │
│      │ ╲                 Cặp chỉ tương quan (λ = −0,0198 → nửa chu kỳ = 35,0 phiên)           │
│      │  ╲╲╲╲_____________ → Mất 35 phiên mới đi hết NỬA ĐƯỜNG! Vốn bị kẹt, phí vay ăn mòn!    │
├───────────────────────────────────────────────────────────────────────────────────────────────┤
│  3. BỘ LỌC KALMAN = LA BÀN CÂN BẰNG NIỀM TIN GIỮA "DỰ ĐOÁN CŨ" VÀ "ĐO ĐẠC MỚI"                │
│                                                                                               │
│   • Dự đoán cũ β = 1,0 (bất định cao P = 1,0)  +  Đo mới gợi ý 1,5 (nhiễu đo thấp R = 1,0)    │
│     ⇒ Độ lợi Kalman K nghiêng mạnh về phép đo mới → bước 0 nhảy ngay từ 1,00 lên 1,4957!      │
│   • Sau 1.000 bước: P hội tụ về trạng thái dừng ≈ 0,000028 (không bằng 0 nhờ nhiễu Q = 1e-5)  │
│     ⇒ Bộ lọc vẫn "tỉnh táo" điều chỉnh nếu mối quan hệ thị trường âm thầm đổi chế độ!         │
├───────────────────────────────────────────────────────────────────────────────────────────────┤
│  4. VaR VS EXPECTED SHORTFALL = "CỬA HẦM NGẬP NƯỚC" VS "ĐỘ SÂU TRUNG BÌNH KHI ĐÃ NGẬP"        │
│                                                                                               │
│   • VaR 95%: "Trong 95% số ngày yên ả, mực nước không vượt quá ngưỡng 1,66%."                 │
│     (Hoàn toàn IM LẶNG xem 5% ngày bão còn lại nước ngập 2% hay ngập nhấn chìm 40%!)          │
│   • ES 95%:  "Trung bình của toàn bộ 5% ngày bão tệ nhất là 1,98% (luôn >= VaR)."             │
├───────────────────────────────────────────────────────────────────────────────────────────────┤
│  5. KIỂM ĐỊNH TIẾN (WALK-FORWARD) = THI THẬT TRÊN ĐỀ CHƯA TỪNG ÔN TỦ                          │
│                                                                                               │
│   Đoạn 1: [════ Trong mẫu: 0..200 ════][ Ngoài mẫu: 200..300 ]  (chọn p tốt nhất ở 0..200)    │
│   Đoạn 2:        [════ Trong mẫu: 100..300 ════][ Ngoài mẫu: 300..400 ]                       │
│   ...     (8 đoạn trượt liên tiếp — điểm kiểm tra LUÔN nằm bên phải vùng tối ưu hóa!)         │
│   ⇒ Độ tụt (degradation = mean_in − mean_out) chính là nhiệt kế đo mức độ tự lừa dối!         │
└───────────────────────────────────────────────────────────────────────────────────────────────┘
```

Sáu thành phần trong sơ đồ trên hợp thành một **quy trình phòng vệ khép kín cho mọi ý tưởng định lượng**: trước hết kiểm định xem hai tài sản có thực sự bị ràng buộc bởi "sợi dây cao su" đồng liên kết và đo xem dây co nhanh hay chậm (`half_life`), sau đó thay tỉ lệ phòng vệ cứng nhắc bằng bộ lọc Kalman thích ứng theo từng tick dữ liệu, phân bổ vốn danh mục dựa trên ma trận hiệp phương sai và đo phần đuôi lỗ bằng `Expected Shortfall` thay vì nhìn mỗi `VaR`, và cuối cùng bắt buộc đưa toàn bộ tham số qua đường hầm kiểm định tiến để bóc trần mọi ảo ảnh quá khớp trước khi một lệnh thật nào rời khỏi hệ thống.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 1. Thống kê Nền, Hiệu chỉnh Bessel (`n - 1`) & Lời nói dối của Tương quan Giá

Mọi phép đo định lượng đều khởi đầu từ bốn hàm thống kê cơ bản trên lát cắt bất biến `&[f64]`: trung bình mẫu (`mean`), phương sai mẫu (`variance`), độ lệch chuẩn mẫu (`stddev`), hiệp phương sai mẫu (`covariance`), và hệ số tương quan Pearson (`correlation`). Tuy đơn giản về mặt đại số, ngay tại tầng nền này đã tồn tại ba chi tiết kỹ thuật quyết định tính đúng đắn số học:

1. **Chia cho `n - 1` (hiệu chỉnh Bessel) thay vì `n`**: Nếu tại [Chương 82](./chuong_82.md) dải Bollinger sử dụng mẫu số `n` theo quy ước độ lệch chuẩn tổng thể của John Bollinger trên một cửa sổ trượt khép kín, thì trong thống kê suy luận của Chương 84, `variance` và `covariance` đều bắt buộc chia cho `n - 1`:
   $$s_x^2 = \frac{1}{n - 1}\sum_{i=0}^{n-1}(x_i - \bar{x})^2, \qquad \text{Cov}(x, y) = \frac{1}{n - 1}\sum_{i=0}^{n-1}(x_i - \bar{x})(y_i - \bar{y})$$
   Lý do toán học nằm ở **bậc tự do (*degrees of freedom*)**: bản thân trung bình $\bar{x}$ được ước lượng từ chính `n` điểm dữ liệu đó, tạo ra một ràng buộc tuyến tính $\sum (x_i - \bar{x}) = 0$. Hệ quả là chỉ còn `n - 1` độ lệch độc lập tự do thay đổi; nếu chia cho `n`, kỳ vọng $\mathbb{E}[\frac{1}{n}\sum (x_i - \bar{x})^2] = \frac{n - 1}{n}\sigma^2$ sẽ bị thiên lệch thấp có hệ thống — đặc biệt nghiêm trọng khi kích thước cửa sổ nhỏ (như `n = 20` bị hụt `5%` phương sai). Ngoài ra, với chuỗi ít hơn `2` phần tử (`x.len() < 2`), `n - 1` bằng `0` hoặc tràn dưới `usize` — do đó hàm chặn sớm `if x.len() < 2 { return 0.0; }` bảo vệ tuyệt đối khỏi phép chia cho không và *underflow panic*.
2. **Rào chắn chia cho không và kẹp miền `[-1.0, 1.0]` trong `correlation`**: Hệ số tương quan Pearson được định nghĩa là tỷ số $\rho_{xy} = \frac{\text{Cov}(x, y)}{s_x s_y}$. Khi một chuỗi đứng yên hoàn toàn (chẳng hạn giá cổ phiếu bị đình chỉ giao dịch, $s_x = 0$), $\rho_{xy}$ **không xác định về mặt toán học** (phép chia `0.0 / 0.0`). Thay vì trả `f64::NAN` làm nhiễm độc các bảng lọc phía sau, hàm `correlation` trả về `Option<f64>` với ngưỡng an toàn `if sx < 1e-12 || sy < 1e-12 { return None; }`. Hơn nữa, ngay cả với hai chuỗi tương quan tuyến tính hoàn hảo $y = 3x + 7$, sai số làm tròn IEEE 754 `f64` ở phép nhân và căn bậc hai đôi khi đẩy tỷ số `covariance / (sx * sy)` lên **`1.0000000000000002`** — vượt quá biên `[-1, 1]` và làm vỡ bất kỳ phép tính `acos()` hay kiểm định khẳng định `(-1.0..=1.0).contains(&r)` nào! Lệnh `.clamp(-1.0, 1.0)` khóa cứng bất biến toán học $-1 \le \rho \le 1$.
3. **Tại sao tương quan trên mức giá là thước đo sai cho giao dịch cặp**: Xét hai chuỗi giá cổ phiếu tích lũy $A_t$ và $B_t$ đều là các quá trình bậc nhất không dừng $I(1)$ (bước ngẫu nhiên). Khi cả hai cùng chịu tác động của một xu hướng hoặc yếu tố thị trường chung nhưng chênh lệch $S_t = B_t - A_t$ lại tự tích lũy thêm một bước ngẫu nhiên độc lập $D_t = \sum_{k=1}^t \varepsilon_k$:
   $$\text{Corr}(A_t, B_t) \xrightarrow{t \to \infty} \text{giá trị dương lớn} \qquad \text{nhưng} \qquad \text{Var}(B_t - A_t) = \text{Var}(D_t) = t \cdot \sigma_\varepsilon^2 \to \infty$$
   Nói cách khác, tương quan trên chuỗi giá chỉ phản ánh rằng hai chuỗi cùng đi qua một miền giá trị trong cửa sổ quan sát, hoàn toàn **không** bảo chứng rằng khoảng cách giữa chúng có bị chặn hay không. Trong thực tế định lượng, nếu bắt buộc phải đo đồng chuyển động ngắn hạn bằng Pearson, người ta tính tương quan trên **lợi suất logarit** $r_t = \ln(P_t / P_{t-1})$ (chuỗi dừng $I(0)$), còn để giao dịch **chênh lệch giá** (*spread*), tiêu chuẩn duy nhất có giá trị là **đồng liên kết**.

---

### 2. Hồi quy Tuyến tính OLS (`regression`, `residuals`) & Hai Bất biến Trực giao

Bước đầu tiên để kiểm tra đồng liên kết và dựng danh mục trung tính thị trường là tìm tổ hợp tuyến tính giữa hai chuỗi giá $y_t$ và $x_t$ sao cho phần dư $e_t = y_t - (\hat{\alpha} + \hat{\beta} x_t)$ có phương sai nhỏ nhất — phương pháp **Bình phương Tối thiểu Thông thường (*Ordinary Least Squares* — OLS)**.

Giải phương trình đạo hàm riêng bằng không của tổng bình phương phần dư $L(\alpha, \beta) = \sum_{i=0}^{n-1} (y_i - \alpha - \beta x_i)^2$, ta thu được nghiệm giải tích đóng dùng trực tiếp các hàm thống kê ở mục trước (vì thừa số chung $\frac{1}{n - 1}$ trong tử và mẫu tự triệt tiêu hoàn toàn):

$$\hat{\beta} = \frac{\text{Cov}(x, y)}{\text{Var}(x)}, \qquad \hat{\alpha} = \bar{y} - \hat{\beta}\bar{x}, \qquad R^2 = \left(1 - \frac{\text{Var}(e)}{\text{Var}(y)}\right) \in [0, 1]$$

Trong giao dịch định lượng, bốn trường của `RegressionResult` mang ý nghĩa thực thi cụ thể:
- **`beta` ($\hat{\beta}$ — Tỉ lệ phòng vệ / *Hedge Ratio*)**: Số đơn vị tài sản $x$ cần bán khống cho mỗi `1` đơn vị tài sản $y$ mua vào (cần lưu ý quy ước trong `code/ch84/src/main.rs`: hàm `regression(&a, &b)` đặt `a` là `x` và `b` là `y`, tìm $b \approx \alpha + \beta \cdot a$, nên mỗi `1` đơn vị của `b` được trung hòa bởi $\beta$ đơn vị của `a`!).
- **`alpha` ($\hat{\alpha}$ — Hệ số chặn)**: Phần chênh lệch nền cố định; cũng chính là chỗ bộc lộ **tính nhạy cảm hữu hạn mẫu** thú vị mà kết quả chạy của crate `ch84` ghi nhận: dù bộ sinh `gen_cointegrated_pair(1_000, 2024, 1.5)` tạo dữ liệu với $\beta_{\text{true}} = 1{,}5$ và $\alpha_{\text{true}} = 0{,}0$, kết quả hồi quy mẫu cho **`beta = 1.5300`** và **`alpha = -3.0966`**. Tại sao sai số nhỏ $+0{,}0300$ ở độ dốc lại đẩy $\hat{\alpha}$ lệch tận `-3,0966`? Bởi vì chuỗi $a$ dao động quanh mực giá nền `100,0`! Khi $\hat{\beta}$ nhích lên `+0,03`, phép bù trừ $\hat{\alpha} = \bar{y} - \hat{\beta}\bar{x}$ lập tức kéo hệ số chặn xuống khoảng $-0{,}03 \times 100 \approx -3{,}0$ để đường thẳng vẫn đi qua tâm đám mây điểm $(\bar{x}, \bar{y})$. Đây là lời nhắc thực tế: không bao giờ diễn giải $\hat{\alpha}$ tách rời khỏi $\hat{\beta}$ khi biến giải thích $x$ nằm xa gốc tọa độ `0`.
- **`r_squared` ($R^2$) & `residual_std` ($\sigma_e$)**: $R^2$ đo tỷ lệ phương sai của $y$ được giải thích bởi $x$ (kẹp trong `[0.0, 1.0]` để tránh sai số số thực nhỏ), còn `residual_std` là độ lệch chuẩn của chính chuỗi chênh lệch $e_t$ — đại lượng dùng để chuẩn hóa Z-score tín hiệu vào lệnh $z_t = e_t / \sigma_e$.

Về mặt kiểm chứng phần mềm, một cài đặt OLS chính xác **bắt buộc** thỏa mãn đồng thời **hai bất biến toán học từ điều kiện tối ưu bậc nhất** ($\frac{\partial L}{\partial \alpha} = 0$ và $\frac{\partial L}{\partial \beta} = 0$), được khóa chặt bằng hai bài kiểm thử độc lập trong `code/ch84/src/main.rs`:
1. **Trung bình phần dư bằng không** (`residuals_have_zero_mean`): $\frac{1}{n}\sum_{i=0}^{n-1} e_i = 0$ (sai số $< 10^{-9}$).
2. **Phần dư trực giao với biến giải thích** (`residuals_are_uncorrelated_with_the_regressor`): $\text{Corr}(x, e) = 0$ (sai số $< 10^{-9}$). Nếu giữa $e$ và $x$ vẫn còn tương quan khác không, nghĩa là đường hồi quy chưa trích xuất hết thông tin tuyến tính của $x$.

Đồng thời, lưu ý giới hạn bất đối xứng của OLS: hồi quy `regression(x, y)` tối thiểu hóa sai số theo phương thẳng đứng ($y$), trong khi `regression(y, x)` tối thiểu hóa theo phương ngang ($x$), nên $\hat{\beta}_{y|x} \neq 1 / \hat{\beta}_{x|y}$ trừ phi $R^2 = 1$! Chính sự phụ thuộc vào thứ tự chọn biến này là lý do kiểm định **Engle–Granger** hai biến cần tới bước mở rộng **Johansen** cho danh mục nhiều tài sản (được cài đặt ở Bài tập 1).

---

### 3. Kiểm định Đồng liên kết & Nửa chu kỳ Hồi quy (*Half-Life*)

Khi đã rút trích được chuỗi phần dư $e_t = y_t - (\hat{\alpha} + \hat{\beta} x_t)$ qua `residuals`, câu hỏi sống còn quyết định có được phép đưa cặp $(x, y)$ vào sổ giao dịch hay không là: **chuỗi $e_t$ có tính dừng (*stationary*) và tự kéo về trung bình hay không?**

Để kiểm định điều này, hàm `cointegration_test(spread: &[f64], threshold: f64)` triển khai kiểm định hồi quy sai phân bậc nhất theo tinh thần **Engle–Granger / Dickey–Fuller**: thiết lập hai mảng song song có độ dài $N - 1$ là mức chênh lệch hiện tại $e_{t-1}$ (`spread[..len - 1]`) và độ biến thiên bước kế tiếp $\Delta e_t = e_t - e_{t-1}$ (`spread.windows(2).map(|w| w[1] - w[0])`), rồi chạy hồi quy tuyến tính:

$$\Delta e_t = \alpha_{\text{df}} + \lambda\,e_{t-1} + \varepsilon_t$$

Ý nghĩa vật lý của hệ số góc $\lambda = \text{reversion\_coef}$ cực kỳ trực diện:
- **$\lambda < 0$ rõ rệt**: Mỗi khi chênh lệch dương ($e_{t-1} > 0$), bước thay đổi kỳ vọng $\Delta e_t \approx \lambda e_{t-1}$ mang dấu **âm**, kéo $e_t$ giảm xuống về `0`; ngược lại khi $e_{t-1} < 0$, $\Delta e_t$ mang dấu **dương**, đẩy $e_t$ tăng lên về `0`. Đây chính là lực đàn hồi của quá trình **Ornstein–Uhlenbeck**:
  $$\mathrm{d}e_t = \lambda e_t\,\mathrm{d}t + \sigma\,\mathrm{d}W_t \implies \mathbb{E}[e_t \mid e_0] = e_0 e^{\lambda t}$$
- **$\lambda \ge 0$**: Không có lực kéo về (`λ = 0` là bước ngẫu nhiên thuần túy; `λ > 0` là chuỗi bùng nổ phân kỳ). Khi đó thời gian quay về là vô hạn (`f64::INFINITY`).

Từ nghiệm kỳ vọng $e_0 e^{\lambda t}$, ta giải tìm **Nửa chu kỳ (*Half-Life*)** $t_{1/2}$ — số phiên cần thiết để độ lệch kỳ vọng thu hẹp còn một nửa ($e^{\lambda t_{1/2}} = \frac{1}{2}$):

$$t_{1/2} = \frac{\ln(0{,}5)}{\lambda} = \frac{\ln(2)}{\lvert \lambda \rvert}$$

Hãy đối chiếu trực tiếp lý thuyết này với dữ liệu thực nghiệm sinh ra bởi `code/ch84/src/main.rs`:
- **Cặp đồng liên kết thật (`gen_cointegrated_pair`)**: Chênh lệch được sinh theo phương trình $s_t = 0{,}8\,s_{t-1} + 0{,}5\varepsilon_2 \implies \Delta s_t = -0{,}20\,s_{t-1} + 0{,}5\varepsilon_2$. Giá trị lý thuyết $\lambda_{\text{true}} = -0{,}20$ ứng với nửa chu kỳ lý thuyết $\frac{\ln(2)}{0{,}20} \approx 3{,}47$ phiên. Kết quả thực nghiệm trên `1.000` phiên đạt tương quan **`0,9893`**, hệ số kéo về **`-0,1907`**, nửa chu kỳ **`3,6` phiên** — khớp chặt với mô hình sinh dữ liệu và vượt qua ngưỡng `-0,05` (`has_cointegration = true`).
- **Cặp chỉ tương quan cao (`gen_correlated_only_pair`)**: Hai chuỗi cùng đi theo `common`, nhưng `b` tích lũy thêm `drift += 0.3 * e2` (một bước ngẫu nhiên không có lực kéo về!). Thống kê đo được cho tương quan vẫn cao ngất ngưởng **`0,9772`**, nhưng hệ số kéo về chỉ là **`-0,0198`** (không đủ âm trước ngưỡng `-0,05`, `has_cointegration = false`) và nửa chu kỳ lên tới **`35,0` phiên** — chậm gấp gần **`10` lần**!

> **Ghi chú kỹ thuật quan trọng cho sản xuất (Ngưỡng $\lambda$ vs Thống kê $t$ MacKinnon)**: Để giữ mã nguồn ngắn gọn không cần bảng tra phân phối, `cointegration_test` trong `ch84` so trực tiếp $\lambda$ với một ngưỡng cấu hình `threshold` (ví dụ `-0.05`). Trong kiểm định **Engle–Granger** chuẩn công nghiệp (*Augmented Dickey–Fuller* trên phần dư OLS), ta phải tính **thống kê $t = \hat{\lambda} / \text{SE}(\hat{\lambda})$** và đối chiếu với **bảng giá trị tới hạn MacKinnon** (âm sâu hơn bảng Student-$t$ thông thường, ví dụ cỡ `-3,34` ở mức ý nghĩa `5%` cho hai biến, do $\hat{\beta}$ đã được chọn để ép phương sai phần dư nhỏ nhất nên phân phối bị lệch trái). Ngoài ra, nửa chu kỳ quá ngắn ($t_{1/2} < 1$ phiên) dễ bị trượt giá và phí giao dịch ăn hết biên lợi nhuận, còn quá dài ($t_{1/2} > 30$ phiên) sẽ khóa vốn quá lâu và dễ gặp rủi ro gãy cấu trúc giữa chừng.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng tư duy của bạn về hồi quy OLS, kiểm định đồng liên kết và nửa chu kỳ qua ba câu hỏi sau:

1. Tại sao trong `gen_cointegrated_pair(1_000, 2024, 1.5)` với $\alpha_{\text{true}} = 0{,}0$ và $\beta_{\text{true}} = 1{,}5$, hàm `regression(&a, &b)` lại ra `alpha = -3.0966` và `beta = 1.5300`? Liệu điều đó có nghĩa hàm `regression` bị lỗi hay không?
2. Nếu giữ nguyên thuật toán `cointegration_test`, điều gì xảy ra nếu ta nhân toàn bộ chuỗi chênh lệch `spread` lên `100` lần (đổi đơn vị từ đô-la sang xu)? Hệ số `reversion_coef` ($\lambda$) và `half_life` có thay đổi hay giữ nguyên?
3. Giả sử một bộ lọc quét sàn báo về hai cặp đều có tương quan giá `0,98`: Cặp X có $\lambda = -0{,}25$, Cặp Y có $\lambda = -0{,}01$. Với chu kỳ nắm giữ vốn mục tiêu tối đa `10` phiên mỗi lệnh, tại sao không thể giao dịch Cặp Y dù tương quan của nó rất cao?

- **Phân tích**:
  1. Hàm `regression` hoàn toàn chính xác (và đã qua cả hai test bất biến `mean(e) = 0` lẫn `corr(x, e) = 0`). Sai lệch `beta = 1.5300` so với `1.5000` là biến động ước lượng hữu hạn mẫu trên chuỗi `1.000` phiên không dừng; và vì chuỗi `a` dao động quanh mực nền `100`, công thức $\hat{\alpha} = \bar{b} - \hat{\beta}\bar{a}$ tự động dịch $\hat{\alpha}$ xuống khoảng $(1{,}50 - 1{,}53) \times 100 \approx -3{,}0$ để đường hồi quy khớp đúng điểm trung bình mẫu.
  2. Cả `reversion_coef` lẫn `half_life` đều **bất biến theo phép co giãn tỷ lệ**! Khi nhân `spread` với $c = 100$, cả $e_{t-1}$ và $\Delta e_t$ đều nhân lên `100` lần, nên $\text{Cov}(c e, c \Delta e) = c^2 \text{Cov}(e, \Delta e)$ và $\text{Var}(c e) = c^2 \text{Var}(e)$; tỷ số $\lambda = \text{Cov}/\text{Var}$ triệt tiêu $c^2$ và giữ nguyên giá trị tuyệt đối.
  3. Cặp X có nửa chu kỳ $\frac{\ln(2)}{0{,}25} \approx 2{,}77$ phiên — rất phù hợp với chu kỳ nắm giữ tối đa `10` phiên (chênh lệch có thể co hơn `90%` trong một chu kỳ giao dịch). Ngược lại, Cặp Y có nửa chu kỳ $\frac{\ln(2)}{0{,}01} \approx 69{,}3$ phiên — nghĩa là một lệnh chênh lệch ở Cặp Y mất hơn hai tháng rưỡi mới hồi được một nửa, chưa kể với $\lambda$ sát `0` trên `1.000` mẫu, nó rất có thể chỉ là một bước ngẫu nhiên tương quan giả đang trôi xa dần chứ không hề đồng liên kết.
</details>

---

### 4. Bộ lọc Kalman Một chiều (`KalmanFilter`): Cập nhật Tỉ lệ Phòng vệ Trực tuyến theo Bayes

Hạn chế lớn nhất của hồi quy OLS cổ điển là giả định mối quan hệ $\beta$ bất biến trong toàn bộ cửa sổ tính toán. Trên thị trường thật, doanh nghiệp thay đổi cơ cấu nợ, sáp nhập, hoặc thay đổi độ nhạy với nhân tố vĩ mô khiến $\beta_t$ dịch chuyển liên tục theo thời gian. Cách vá bằng **cửa sổ trượt (*Rolling OLS*)** luôn vấp phải mâu thuẫn: cửa sổ ngắn (như `20` phiên) thì $\hat{\beta}_t$ nhảy loạn vì nhiễu, còn cửa sổ dài (như `250` phiên) thì phản ứng quá chậm khi chế độ thay đổi, lại chịu hiệu ứng "vách đá rơi" khi một cú sốc cũ trượt khỏi cửa sổ.

**Bộ lọc Kalman** (*Kalman Filter*) giải quyết bài toán này dưới dạng **mô hình không gian trạng thái tuyến tính (*Linear State-Space Model*)** cập nhật sau đúng một quan sát tại thời điểm $t$ bằng bộ nhớ $O(1)$ (không cần lưu lịch sử!):

$$\text{Phương trình trạng thái (trôi ẩn):} \quad \beta_t = \beta_{t-1} + w_t, \qquad w_t \sim \mathcal{N}(0, Q)$$
$$\text{Phương trình quan sát (dữ liệu đo):} \quad y_t = x_t \beta_t + v_t, \qquad v_t \sim \mathcal{N}(0, R)$$

Tại mỗi bước `kf.update(x, y)`, bộ lọc thực hiện chính xác **hai pha Dự đoán (*Predict*) và Cập nhật (*Update*)** theo quy tắc Bayes:

1. **Dự đoán độ bất định tiên nghiệm**: Giả định trạng thái trung bình giữ nguyên $\hat{\beta}_{t|t-1} = \hat{\beta}_{t-1}$, nhưng vì giữa hai bước thời gian $\beta$ có thể tự trôi một lượng nhiễu quá trình $Q$ (`process_noise`), độ bất định (phương sai ước lượng) tăng lên:
   $$P_{\text{prior}} = P_{t-1} + Q$$
2. **Tính sai số dự báo (*Innovation / Forecast Error*)**: Đo mức độ bất ngờ của phép đo mới so với dự đoán từ mô hình:
   $$e_t = y_t - \hat{\beta}_{t-1} x_t$$
   Trong giao dịch cặp, chính đại lượng **`error` trả về từ `update(x, y)` là tín hiệu giao dịch trực tiếp** (chênh lệch tức thời giữa giá thực tế $y_t$ và mức giá kỳ vọng $\hat{\beta}_{t-1} x_t$, tính hoàn toàn không nhìn trộm tương lai!).
3. **Tính phương sai sai số $S_t$ và Độ lợi Kalman (*Kalman Gain*) $K_t$**:
   $$S_t = x_t^2 P_{\text{prior}} + R, \qquad K_t = \begin{cases} 0 & \text{nếu } \lvert S_t \rvert < 10^{-12} \\ \dfrac{P_{\text{prior}} x_t}{S_t} & \text{ngược lại} \end{cases}$$
   Quan sát biểu thức của $K_t$: nếu nhiễu đo $R$ (`observation_noise`) rất nhỏ hoặc độ bất định mô hình $P_{\text{prior}}$ rất lớn, $K_t x_t \to 1$, nghĩa là bộ lọc **tin dữ liệu mới hơn**; ngược lại khi $R$ lớn hơn hẳn $x_t^2 P_{\text{prior}}$, $K_t \to 0$, bộ lọc **giữ vững ước lượng cũ** và phớt lờ cú giật nhiễu tạm thời.
4. **Cập nhật hậu nghiệm cho trạng thái và phương sai**:
   $$\hat{\beta}_t = \hat{\beta}_{t-1} + K_t e_t, \qquad P_t = (1 - K_t x_t) P_{\text{prior}}$$

Tỷ số **`Q / R`** chính là núm điều chỉnh tốc độ thích ứng (tương đương độ rộng cửa sổ làm mượt nhưng dưới dạng liên tục xác suất). Một điểm cực kỳ sâu sắc nằm ở **trạng thái dừng của $P_t$**: khác với hồi quy đệ quy thông thường khi $Q = 0$ khiến $P_t \to 0$ (bộ lọc "đóng băng" không chịu học nữa sau vài nghìn bước), chỉ cần $Q > 0$, phương sai $P_t$ sẽ hội tụ về **điểm cân bằng Riccati dương** $P^* \approx \sqrt{\frac{Q R}{x^2}}$ (đo được thực tế trong `ch84` ở mức `0.000027–0.000028` với $Q = 10^{-5}, R = 1{,}0, x \approx 100$). Nhờ $P^* > 0$, bộ lọc giữ mãi khả năng bám sát nếu $\beta_{\text{true}}$ đổi chế độ nhiều năm sau đó!

---

### 5. Danh mục Trung bình–Phương sai (`portfolio_stats`) & Rủi ro Đuôi (`VaR` vs `Expected Shortfall`)

Xây dựng tín hiệu tốt mới là một nửa trận đấu; nửa còn lại quyết định sự sống còn của quỹ định lượng là **kết hợp các chiến lược thành danh mục và kiểm soát rủi ro sụp đổ đuôi trái**.

#### A. Đa dạng hóa danh mục & Khoảng cách giữa Lý thuyết Markowitz với Thực tế

Hàm `portfolio_stats(returns, weight, risk_free)` tính lợi suất kỳ vọng $\mathbb{E}[R_p] = \sum_i w_i \bar{r}_i$, phương sai danh mục từ toàn bộ ma trận hiệp phương sai:

$$\sigma_p^2 = \sum_{i=0}^{n-1}\sum_{j=0}^{n-1} w_i w_j\,\text{Cov}(r_i, r_j), \qquad \text{Sharpe} = \frac{\mathbb{E}[R_p] - r_f}{\sigma_p}$$

Bất biến trung tâm của lý thuyết danh mục hiện đại (Markowitz) hiện ra rõ nét qua thành phần chéo $2 w_1 w_2 \text{Cov}(r_1, r_2)$: khi hai chiến lược có cùng lợi suất kỳ vọng và độ lệch chuẩn $\sigma$, nhưng tương quan $\rho \approx 0$ (không tương quan hoàn toàn), ghép mỗi bên `50%` vốn làm phương sai còn $\frac{1}{4}\sigma^2 + \frac{1}{4}\sigma^2 = \frac{1}{2}\sigma^2$, suy ra độ lệch chuẩn giảm còn $\frac{\sigma}{\sqrt{2}} \approx 0{,}7071\sigma$ — **giảm `29,29%` rủi ro hoàn toàn miễn phí mà không hy sinh lợi suất kỳ vọng** (thực nghiệm trong `ch84` đạt giảm `29%`, nâng tỷ số Sharpe từ `0.005` lên `0.031`). Ngược lại, bài kiểm thử `identical_assets_give_no_diversification` chứng minh nếu ghép hai bản sao y hệt nhau ($\rho = 1$), rủi ro giữ nguyên `100%` (*đa dạng hóa giả*).

Tuy nhiên, trong thực hành công nghiệp, thuật toán tối ưu Markowitz cổ điển ($\mathbf{w}^* \propto \Sigma^{-1}\boldsymbol{\mu}$) nổi tiếng là **"cỗ máy khuếch đại sai số ước lượng"** (*error maximizer*): sai số thống kê rất nhỏ khi ước lượng lợi suất kỳ vọng $\hat{\boldsymbol{\mu}}$ qua phép nghịch đảo ma trận $\Sigma^{-1}$ làm trọng số danh mục nhảy cực đoan sang mua/bán khống khổng lồ các cặp tương quan cao. Vì vậy các bàn giao dịch chuyên nghiệp thường "làm cùn" mô hình bằng ràng buộc trọng số, co ma trận hiệp phương sai (*Ledoit–Wolf shrinkage*), hoặc loại bỏ hoàn toàn $\hat{\boldsymbol{\mu}}$ để phân bổ theo **ngang bằng rủi ro (*risk parity*)** như ở Bài tập 2.

#### B. Vì sao `VaR` là Thước đo Khiếm khuyết còn `Expected Shortfall` là Chuẩn mực Nhất quán?

Cả hai hàm `value_at_risk(returns, confidence)` và `expected_shortfall(returns, confidence)` trong `code/ch84/src/main.rs` đều quy ước **trả về số DƯƠNG biểu thị mức lỗ** (nên lấy dấu âm `-s[i]` sau khi sắp xếp tăng dần bằng `f64::total_cmp` từ lỗ nặng nhất tới lãi lớn nhất):
- **Giá trị chịu rủi ro lịch sử (`VaR` tại mức tin cậy $p$, ví dụ `0,95`)**: Tìm phân vị thứ $i = \min\big(\lfloor (1 - p) n \rfloor,\, n - 1\big)$ và trả về `-s[i]`. Nó trả lời: *"Trong $95\%$ số phiên, mức lỗ không vượt quá `VaR`."*
- **Thiếu hụt kỳ vọng (`Expected Shortfall` — `ES` / `CVaR`)**: Lấy $k = \text{clamp}\big(\lceil (1 - p) n \rceil,\, 1,\, n\big)$ phiên tệ nhất và tính trung bình âm `-mean(&s[..k])`. Vì trung bình của $k$ phần tử nhỏ nhất không bao giờ lớn hơn phần tử thứ $k$, ta có bất biến toán học tuyệt đối **$\text{ES}_p \ge \text{VaR}_p$** trên mọi chuỗi dữ liệu!

Vượt lên trên chuyện "VaR mù tịt với độ sâu của phần đuôi", lý do học thuật và pháp lý sâu xa buộc Ủy ban Basel (**FRTB** — *Fundamental Review of the Trading Book*) chuyển chuẩn vốn ngân hàng toàn cầu từ `VaR 99%` sang `ES 97,5%` nằm ở **bốn tiên đề của Thước đo Rủi ro Nhất quán (*Coherent Risk Measure* — Artzner et al., 1999)**:
1. Tính đơn điệu (*Monotonicity*): Danh mục lỗ nặng hơn trong mọi trạng thái phải có rủi ro cao hơn.
2. Tính bất biến tịnh tiến (*Translation Invariance*): Cộng thêm tiền mặt $c$ làm giảm rủi ro đúng $c$.
3. Tính thuần nhất dương (*Positive Homogeneity*): Gấp đôi quy mô danh mục làm gấp đôi rủi ro.
4. **Tính dưới cộng tính (*Subadditivity*)**: $\rho(A + B) \le \rho(A) + \rho(B)$ — **ghép hai danh mục lại không bao giờ tạo ra rủi ro lớn hơn tổng rủi ro hai phần tách rời**.

**VaR vi phạm tính dưới cộng tính!** Xét hai trái phiếu độc lập $A$ và $B$, mỗi trái phiếu có xác suất vỡ nợ (lỗ `-1,0`) là `4%` và bình thường trả `0,0`:
- Tách riêng từng trái phiếu: vì `4% < 5%`, phân vị thứ `5%` nằm gọn trong vùng `0,0`, nên $\text{VaR}_{95\%}(A) = 0$ và $\text{VaR}_{95\%}(B) = 0$.
- Gộp danh mục $A + B$: xác suất ít nhất một trái phiếu vỡ nợ là $1 - (1 - 0{,}04)^2 = 7{,}84\% > 5\%$! Do đó phân vị thứ `5%` rơi thẳng vào kịch bản một trái phiếu vỡ nợ, khiến $\text{VaR}_{95\%}(A + B) = 1{,}0 > 0 + 0$! Hệ quả quái gở là một ngân hàng tách sổ sách thành hai công ty con sẽ báo cáo tổng `VaR = 0`, nhưng gộp lại thành một bảng cân đối lại vọt lên `1,0`! Ngược lại, **Expected Shortfall thỏa mãn cả bốn tiên đề nhất quán** (và sẽ được chứng minh bằng số trong Thí nghiệm 4).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về bộ lọc Kalman, đa dạng hóa và bất biến rủi ro đuôi qua ba câu hỏi sau:

1. Nếu khởi tạo `KalmanFilter::new(1.0, 0.0, 1.0)` (tức đặt `process_noise Q = 0.0`), chuyện gì sẽ xảy ra với độ bất định `estimated_variance` $P_t$ sau `10.000` phiên, và hậu quả gì xảy ra nếu $\beta_{\text{true}}$ bất ngờ chuyển từ `1,5` sang `2,2` ở phiên `10.001`?
2. Tại sao hai tài sản có `stddev = 0.01` mỗi mã, không tương quan với nhau (`rho = 0`), khi ghép theo tỷ trọng `[0.5, 0.5]` lại cho `stddev ≈ 0.00707` (giảm `29%`), còn nếu ghép hai bản sao giống hệt nhau thì `stddev` vẫn giữ nguyên `0.01`?
3. Trên một tập `100` lợi suất lịch sử trong đó có `96` ngày bằng `0.0`, `3` ngày bằng `-0.02`, và `1` ngày sụp đổ `-0.40`, giá trị `value_at_risk(&r, 0.95)` so với `expected_shortfall(&r, 0.95)` sẽ chênh nhau như thế nào?

- **Phân tích**:
  1. Khi $Q = 0$, ở mỗi bước $P_{\text{prior}} = P_{t-1}$ và $P_t = \frac{R}{x_t^2 P_{t-1} + R} P_{t-1}$ giảm đơn điệu về `0` (tỷ lệ $1/t$, tương đương OLS mở rộng toàn lịch sử). Đến phiên `10.000`, $P_t$ nhỏ tới mức độ lợi Kalman $K_t \approx 0$ — bộ lọc **bị đóng băng hoàn toàn**, mất hết khả năng thích ứng khi $\beta_{\text{true}}$ đổi sang `2,2` ở phiên `10.001`. Giữ $Q > 0$ (ví dụ `1e-5`) đảm bảo $P_t$ duy trì ở ngưỡng cân bằng Riccati dương.
  2. Theo công thức phương sai tổng quát $\sigma_p^2 = w_1^2\sigma_1^2 + w_2^2\sigma_2^2 + 2 w_1 w_2 \rho \sigma_1 \sigma_2$: khi $\rho = 0$ và $w_1 = w_2 = 0{,}5$, ta có $\sigma_p^2 = 0{,}25\sigma^2 + 0{,}25\sigma^2 = 0{,}5\sigma^2 \implies \sigma_p = \sigma / \sqrt{2} \approx 0{,}7071\sigma$ (giảm `29,29%`). Ngược lại khi $\rho = 1$ (hai tài sản giống hệt nhau), $\sigma_p^2 = (0{,}25 + 0{,}25 + 0{,}5)\sigma^2 = \sigma^2 \implies \sigma_p = \sigma$, không có bất kỳ lợi ích đa dạng hóa nào.
  3. Sau khi sắp xếp tăng dần: `s[0] = -0.40`, `s[1..=3] = -0.02`, `s[4..99] = 0.0`. Với `confidence = 0.95` và `n = 100`: `VaR` đọc tại chỉ số `floor(0.05 * 100) = 5`, tức `s[5] = 0.0` $\implies$ `VaR = 0.000` (che lấp hoàn toàn cả 4 ngày lỗ!). Trong khi đó `ES` lấy trung bình `k = ceil(0.05 * 100) = 5` phần tử tệ nhất (`-0.40, -0.02, -0.02, -0.02, 0.0`), cho `ES = 0.46 / 5 = 0.092` (lỗ trung bình `9,2%`) — phơi bày chính xác rủi ro thảm họa bị VaR giấu nhẹm!
</details>

---

### 6. Kiểm định Tiến (`walk_forward`), Nhiễu `splitmix64` & Toán học của Quá khớp

Sai lầm phổ biến nhất khi kiểm định chiến lược (*backtest*) là chạy lưới tìm kiếm trên toàn bộ chuỗi dữ liệu `0..T`, chọn bộ tham số có tỷ số Sharpe cao nhất, rồi báo cáo chính tỷ số đó như năng lực dự báo tương lai. Để hiểu vì sao hành động đó là tự lừa dối về mặt toán học, hãy xét bất đẳng thức Jensen trên giá trị kỳ vọng của cực đại: nếu mỗi tham số $p \in \{p_1, \dots, p_M\}$ có hiệu suất thật $S(p)$ cộng thêm nhiễu mẫu $\varepsilon_p$ trung bình bằng `0`, thì trên cùng một tập dữ liệu, bộ tối ưu hóa $\arg\max_p (S(p) + \varepsilon_p)$ sẽ ưu tiên chọn những tham số tình cờ ăn may được $\varepsilon_p > 0$ lớn nhất:

$$\mathbb{E}\!\left[\max_{p} \big(S(p) + \varepsilon_p\big)\right] \ge \max_p S(p) \qquad \text{(Thiên lệch Lạc quan Trong mẫu — Selection Bias)}$$

Hàm `walk_forward` trong [code/ch84/src/main.rs](./code/ch84/src/main.rs) xóa bỏ thiên lệch chọn lọc này bằng cơ chế **cửa sổ trượt cuốn chiếu**:
1. Tại vị trí `start`, chỉ cho phép tối ưu hóa tìm `best_param` trên đoạn **trong mẫu (*In-Sample*)** `[start .. start + in_sample_len)`.
2. Khóa chặt `best_param` vừa chọn và đem chấm điểm đúng một lần trên đoạn **ngoài mẫu (*Out-of-Sample*)** kế tiếp `[in_end .. in_end + out_of_sample_len)`.
3. Dịch cửa sổ tiến về phía trước đúng `out_of_sample_len` bước (với `total_len = 1000, in = 200, out = 100`, ta thu được chính xác `8` đoạn gối đầu nhau không bao giờ chồng chéo vùng ngoài mẫu!).
4. Tính mức sụt giảm hiệu suất **`degradation = in_sample_mean - out_of_sample_mean`**. Trong thí nghiệm của `ch84`, dù tham số `20` thực sự tốt nhất (`base = 1.0` so với `0.3`), nhưng do có nhiễu mẫu `±0.8`, ở đoạn 5 tối ưu trong mẫu đã bị lừa chọn nhầm tham số `10` (`in = 0.925 -> out = 0.242`), kéo điểm trung bình toàn cục từ **`1,216`** trong mẫu tụt xuống **`0,864`** ngoài mẫu (**`degradation = 0,352`**)!

Một bài học kỹ nghệ phần mềm đắt giá được ghi chép trực tiếp trong chú thích của hàm `deterministic_noise` ở crate `ch84`: bản phác thảo đầu tiên từng dùng phép chia lấy dư modulo thô để tạo nhiễu tất định, khiến các giá trị nhiễu bị **co cụm và tương quan giả** giữa các tham số, vô tình làm bước `max` mất đi hiện tượng quá khớp! Chuyển sang **hàm băm trộn bit `splitmix64`** (ba bước dịch phải-XOR nhân với hằng số lẻ 64-bit theo chuẩn Steele–Lea, trích 24 bit cao chia cho $2^{23}$ trừ `1.0`) bảo đảm đầu ra phân phối đều thật sự trên $[-1, 1)$ mà vẫn tái lập `100%` giữa mọi hệ điều hành và lần chạy.

Cần bổ sung một cảnh báo thực chiến cuối cùng về **Siêu quá khớp (*Meta-Overfitting*)**: ngay cả khi dùng `walk_forward`, nếu bạn chạy quy trình kiểm định tiến này `500` lần để chỉnh sửa lại chính lưới tham số `all_params` hay kích thước cửa sổ `in_sample_len`, bạn lại vô tình biến toàn bộ lịch sử thành một tập trong mẫu khổng lồ! Vì thế ba lớp phòng vệ mạnh nhất vẫn là: (1) kiểm định tiến nghiêm ngặt, (2) giảm tối đa số lượng tham số tự do, và (3) **luôn có giả thuyết kinh tế rõ ràng trước khi viết một dòng mã kiểm thử nào**.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm tra mức độ hiểu sâu về kiểm định tiến, nhiễu `splitmix64` và hiện tượng quá khớp:

1. Với `total_len = 1_000`, `in_sample_len = 200` và `out_of_sample_len = 100`, tại sao vòng lặp `while start + in_sample_len + out_of_sample_len <= total_len` trong `walk_forward` sinh ra đúng `8` đoạn, và các đoạn ngoài mẫu có bị trùng dữ liệu với nhau hay không?
2. Nếu bạn đặt `base = 0.0` cho **mọi** tham số trong hàm `score` (tức chiến lược hoàn toàn không có tín hiệu thật nào, 100% là nhiễu `deterministic_noise(from, p)`), thì `in_sample_mean`, `out_of_sample_mean` và `degradation` sẽ có xu hướng như thế nào khi tăng số lượng tham số thử nghiệm từ `5` lên `200`?
3. Vì sao không được dùng `rand::thread_rng()` thông thường bên trong hàm chấm điểm kiểm chứng quá khớp của một bài kiểm thử đơn vị, và tại sao `splitmix64` giải quyết tốt hơn phép modulo thô?

- **Phân tích**:
  1. Giá trị `start` bắt đầu ở `0` và mỗi bước cộng thêm `out_of_sample_len = 100`, chạy tới khi `start + 300 <= 1000`, tức `start` nhận 8 giá trị `0, 100, 200, 300, 400, 500, 600, 700`. Các đoạn ngoài mẫu tương ứng là `[200..300), [300..400), ..., [900..1000)` — **phân tách hoàn toàn, không chồng chéo bất kỳ điểm dữ liệu nào** và phủ kín toàn bộ 800 phiên ngoài mẫu!
  2. Khi số tham số thử tăng từ `5` lên `200` trên dữ liệu thuần nhiễu, xác suất có ít nhất một tham số may mắn đạt nhiễu gần cực đại `+0,8` tăng vọt, kéo **`in_sample_mean` tiến sát `+0,8` (nhưng hoàn toàn là ảo ảnh!)**, trong khi **`out_of_sample_mean` vẫn quanh `0,0`** và `degradation` tăng vọt theo độ lớn danh sách tham số!
  3. Dùng RNG không hạt giống cố định làm kết quả kiểm thử thay đổi ngẫu nhiên mỗi lần chạy (*flaky test*), đôi lúc vô tình đỗ hoặc trượt tùy vận may. Còn dùng modulo thô từ biểu thức tuyến tính `(seg * C1 + p * C2) % M` thường tạo ra các chu kỳ ngắn và dải giá trị co cụm, không phá vỡ được cấu trúc tuyến tính giữa các tham số; `splitmix64` tạo hiệu ứng tuyết lở (*avalanche*) mạnh giúp mọi bit đầu vào ảnh hưởng đều tới kết quả đầu ra mà vẫn hoàn toàn tất định.
</details>

---

### 7. Sơ đồ Bộ nhớ & Dấu vết Thực thi (*Aquascope Layout* & *Kalman / Walk-Forward Trace*)

Dưới góc nhìn kiến trúc Rust 2024, crate [code/ch84/src/main.rs](./code/ch84/src/main.rs) tận dụng triệt để ranh giới giữa **dữ liệu tĩnh kích thước cố định trên Stack (`Copy`)** và **chuỗi thời gian động mượn qua lát cắt (`&[f64]`)**. Không một hàm phân tích cốt lõi nào (`mean`, `variance`, `covariance`, `correlation`, `regression`, `cointegration_test`, `portfolio_stats`, `value_at_risk`, `expected_shortfall`) đòi hỏi quyền sở hữu `Vec<f64>` từ người gọi; tất cả chỉ mượn bất biến `&[f64]` (con trỏ béo `16` byte `ptr | len` trên thanh ghi/Stack), trong khi các kiểu kết quả `RegressionResult` (`40B`), `CointegrationResult` (`24B`), `KalmanFilter` (`40B`), và `PortfolioStats` (`24B`) đều cài `Copy` nên nằm hoàn toàn trên Stack với `0` lần cấp phát Heap!

Hãy quan sát bản đồ quyền **Aquascope** (`R = Read`, `W = Write`, `O = Own`) cùng kích thước thực tế đo trên kiến trúc `64`-bit (`usize = 8` byte):

```text
MÃ NGUỒN RUST (code/ch84/src/main.rs)                 QUYỀN AQUASCOPE          BỐ CỤC STACK & HEAP 64-BIT
─────────────────────────────────────────────────────┼────────────────────────┼───────────────────────────────
// PHẦN A: CHUỖI GIÁ & MƯỢN LÁT CẮT BẤT BIẾN (0 copy toàn mảng)
1. let (a, b) = gen_cointegrated_pair(1_000, ...);   │ a, b: [R W O]          STACK: hai Vec<f64> (24B + 24B)
                                                     │                        HEAP:  hai buffer 8.000B liên tục
2. let reg = regression(&a, &b).unwrap();            │ a, b: [R] (mượn đọc)   &a[..n] là fat pointer 16B (ptr|len)
                                                     │ reg: [R - O] (Copy)    STACK reg: 40 byte
                                                     │                        { beta, alpha, r2, resid_std: 4×8B,
                                                     │                          num_obs: 8B } (align 8, 0 Heap!)
3. let coint = cointegration_test(&e, -0.05);        │ e: [R]                 STACK coint: 24 byte
                                                     │ coint: [R - O] (Copy)  { reversion_coef:8B, half_life:8B,
                                                     │                          has_cointegration:1B + 7B pad }

// PHẦN B: ĐỘT BIẾN TRỰC TUYẾN ĐỘC QUYỀN (&mut self) CỦA BỘ LỌC KALMAN
4. let mut kf = KalmanFilter::new(1.0, 1e-5, 1.0);   │ kf: [R W O] (Copy)     STACK kf: 40 byte liên tiếp
                                                     │                        { beta, est_var, Q, R: 32B + steps: 8B }
5. for (&x, &y) in a.iter().zip(b.iter()) {          │ a, b: [R]              x, y: f64 copy vào thanh ghi (8B)
       let err = kf.update(x, y);                    │ kf: [R W] (&mut kf!)   Cập nhật TẠI CHỖ 40B trên Stack/L1
   }                                                 │                        (0 cấp phát Heap, 0 lưu lịch sử!)

// PHẦN C: ĐÓNG GÓI CLOSURE `FnMut` & KẾT QUẢ HEAP CỦA `walk_forward`
6. let wf = walk_forward(1000, 200, 100, grid, f);   │ f: [R W O] (FnMut)     TestSegment: 24B { param:8B, 2×f64:16B }
                                                     │ wf: [R - O]            STACK wf: 48 byte
                                                     │                        { segments: Vec (24B) + 3×f64 (24B) }
                                                     │                        HEAP: buf 8 phần tử × 24B = 192 byte
```

Tiếp theo, hãy theo dõi **dấu vết thực thi số học** của hai động cơ cốt lõi trong `code/ch84/src/main.rs` — bước cập nhật Bayes đầu tiên của `KalmanFilter` và lịch chia đoạn của `walk_forward` — để nhìn tận mắt cơ chế vận hành đằng sau các con số đầu ra của chương trình:

```text
DẤU VẾT THỰC THI BỘ LỌC KALMAN (`KalmanFilter::new(1.0, 1e-5, 1.0)`) & WALK-FORWARD (`ch84`)
───────────────────────────────────────────────────────────────────────────────────────────────
[1] BỘ LỌC KALMAN TRÊN CẶP ĐỒNG LIÊN KẾT `gen_cointegrated_pair(1_000, 2024, 1.5)`:
    Khởi tạo: beta = 1.0000, P = 1.000000, Q = 1e-5, R = 1.0, num_steps = 0

    • Bước i = 0 (x ≈ 100.0, y ≈ 150.0):
        1. P_prior = 1.0 + 1e-5 = 1.000010
        2. error   = y - 1.0 * x ≈ +50.0       (sai số dự báo ban đầu rất lớn!)
        3. S       = x² · P_prior + R ≈ 100² · 1.00001 + 1.0 ≈ 10_001.1
        4. K       = (P_prior · x) / S ≈ 100.001 / 10_001.1 ≈ 0.009999
        5. beta    = 1.0 + 0.009999 · 50.0 ──► 1.4957   (nhảy sát 1.5 chỉ sau ĐÚNG 1 bước!)
           P_post  = (1 - 0.009999 · 100) · 1.00001 ──► 0.000100

    • Bước i = 10:   beta = 1.5038 | P = 0.000027  (đạt cân bằng Riccati dương √(Q·R/x²))
    • Bước i = 50:   beta = 1.4991 | P = 0.000028
    • Bước i = 200:  beta = 1.5014 | P = 0.000027
    • Bước i = 999:  beta = 1.4995 | P = 0.000028  (chính xác hơn OLS 1.5300, bám thời gian thực!)

[2] KIỂM ĐỊNH TIẾN `walk_forward(total=1000, in=200, out=100, params=[5, 10, 20, 50, 100])`:
    • Đoạn 1 [0..200)   → [200..300)  : chọn p=20 | in=1.633 → out=1.376
    • Đoạn 2 [100..300) → [300..400)  : chọn p=20 | in=0.908 → out=1.631
    • Đoạn 3 [200..400) → [400..500)  : chọn p=20 | in=1.376 → out=0.371  (rớt mạnh!)
    • Đoạn 4 [300..500) → [500..600)  : chọn p=20 | in=1.631 → out=0.434  (rớt mạnh!)
    • Đoạn 5 [400..600) → [600..700)  : chọn p=10 | in=0.925 → out=0.242  (BỊ NHIỄU LỪA CHỌN p=10!)
    • Đoạn 6..8 [500..1000)           : chọn p=20 | (trung bình tụt: in=1.216 → out=0.864, SỤT 0.352)
```

---

### 8. Bảng Đối chiếu Liên ngôn ngữ (`C/C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực *Effective Rust*

Chuyển giao một thuật toán nghiên cứu định lượng từ Python sang động cơ giao dịch hoặc kiểm định tốc độ cao đặt ra những đánh đổi rõ ràng giữa bốn hệ sinh thái ngôn ngữ công nghiệp:

| Tiêu chí kỹ thuật | `C / C++` (`Eigen` / `Armadillo`) | `Python` (`statsmodels` / `pandas` / `OpenAlgo`) | `Go` (`gonum`) | `Rust 2024` (`ch84` — thuần `std`) |
|---|---|---|---|---|
| **Xử lý chuỗi suy biến** | Phép chia phương sai bằng `0` âm thầm sinh `NaN`/`Inf` nếu thiếu kiểm tra thủ công | Phát sinh `ZeroDivisionError`, `RuntimeWarning` hoặc trả `np.nan` lây lan khắp DataFrame | Trả cặp `(val, err)` hoặc `math.NaN()`; người gọi rất dễ bỏ quên kiểm tra | Kiểu `Option<T>` (`correlation`, `regression`, `cointegration_test`, `value_at_risk`) **ép xử lý mọi nhánh suy biến lúc biên dịch** |
| **Truyền lát cắt không sao chép** | Con trỏ thô + biến độ dài tách rời `(double* ptr, size_t len)` dễ lệch kích thước | Cắt `series[:i]` trên Python list tạo bản sao mới, còn NumPy view dễ vô tình chia sẻ ghi đè (*aliasing*) | Lát cắt `[]float64` gọn nhưng thiếu cơ chế bất biến chỉ đọc (hàm nhận vẫn sửa được phần tử bên trong) | Lát cắt bất biến `&[f64]` mang sẵn `len`, cấm tuyệt đối đột biến bên trong hàm, không sao chép vùng đệm Heap |
| **Sắp xếp phân vị `VaR / ES`** | `std::sort` gây *Undefined Behavior* nếu trong mảng lọt dù chỉ một phần tử `NaN` | `np.quantile` gặp `NaN` trả về toàn `NaN` âm thầm (trừ khi nhớ đổi sang `nanquantile`) | `sort.Float64s` đặt `NaN` lên đầu mảng theo quy ước ẩn nhưng không bắt buộc từ hệ kiểu | `f64` cố tình **không cài `Ord`** (`E0277`), buộc chọn tường minh `sort_by(f64::total_cmp)` theo tổng thứ tự IEEE 754 |
| **Trạng thái Kalman & Closure** | Dễ treo con trỏ hoặc lộ vòng đời khi truyền lambda cập nhật trạng thái trong kiểm định tiến | Tạo object `KalmanFilter` trên Heap; vòng lặp thuần Python chậm hơn C/Rust `50–100×` | Cần đóng gói hàm hoặc giao diện dễ gây *heap escape* kích hoạt GC trên tập dữ liệu lớn | `KalmanFilter` (`40 B`) mang `Copy` nằm trong thanh ghi/L1; `walk_forward` nhận `FnMut` đơn hình hóa nội tuyến (*monomorphization*), `0` GC |
| **Đóng gói đa nền tảng** | Phụ thuộc `BLAS`/`LAPACK` động trên từng hệ điều hành | Phụ thuộc bánh xe nhị phân C/Fortran (`numpy`, `scipy`) nặng hàng trăm MB | Nhị phân tĩnh gọn nhưng kèm bộ thu gom rác và phụ thuộc thư viện ngoài cho thống kê | Nhị phân thuần `std` `0` phụ thuộc ngoài, biên dịch đồng nhất cho x86_64, ARM64 và `wasm32-wasip1` |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Nhận `Vec<f64>` theo giá trị hoặc nhân bản lát cắt con ở mọi bước**:
   - ❌ **Đối mẫu**: Khai báo `pub fn regression(x: Vec<f64>, y: Vec<f64>)` hoặc viết `let sub = spread[..spread.len() - 1].to_vec();` ở những chỗ chỉ cần đọc — gây lỗi `E0382` chuyển quyền sở hữu vô cớ hoặc cấp phát Heap lặp lại không cần thiết.
   - ✅ **Chuẩn mực**: Toàn bộ hàm thống kê chỉ mượn lát cắt bất biến `&[f64]` (và cắt tiền tố không sao chép `&x[..n]`), giữ quyền sở hữu `Vec` ở phía gọi và dễ dàng thử nghiệm cắt ngắn nhân quả `&x[..=t]`.
2. **Dùng `.sort()` hoặc `.partial_cmp(..).unwrap()` để tìm phân vị `VaR` / `Expected Shortfall`**:
   - ❌ **Đối mẫu**: Gọi `s.sort()` (bị từ chối bởi `E0277`) rồi "chữa cháy" bằng `s.sort_by(|a, b| a.partial_cmp(b).unwrap())` — chỉ cần một điểm `NaN` từ dữ liệu bẩn bên ngoài là toàn bộ hệ thống quản trị rủi ro sập bằng `panic!` ngay giờ giao dịch!
   - ✅ **Chuẩn mực**: Dùng `s.sort_by(f64::total_cmp)` (tổng thứ tự IEEE 754 toàn phần, có sẵn từ thư viện chuẩn không bao giờ panic) kết hợp kiểm tra hợp lệ miền tin cậy `!(0.0..1.0).contains(&confidence)`.
3. **Trả về `0.0` hoặc `f64::NAN` khi phương sai bằng `0` hay số mẫu quá ngắn**:
   - ❌ **Đối mẫu**: Khi `variance(x) == 0.0`, đặt `beta = 0.0` hoặc để phép chia sinh `NaN` — khiến bộ lọc đồng liên kết tưởng chênh lệch đứng im là bình thường hoặc lan truyền `NaN` phá hỏng điểm tổng hợp danh mục.
   - ✅ **Chuẩn mực**: Dùng `Option<T>` (`correlation`, `regression`, `cointegration_test`, `portfolio_stats`, `value_at_risk`, `expected_shortfall`) và kiểm tra ngưỡng `1e-12` trước mọi phép chia mẫu số.
4. **Chia cho `n` trong phương sai/hiệp phương sai mẫu hoặc quên đặt `process_noise > 0` trong Kalman**:
   - ❌ **Đối mẫu**: Chia tổng bình phương độ lệch cho `x.len()` khi chỉ có ít quan sát (làm thấp giả tạo rủi ro và phồng giả tạo $t$-stat/Sharpe), hoặc đặt `Q = 0.0` làm bộ lọc Kalman mất khả năng thích nghi sau giai đoạn khởi động.
   - ✅ **Chuẩn mực**: Dùng mẫu số `x.len() - 1` (với rào `if x.len() < 2 { return 0.0; }`), kiểm chứng bằng `basic_stats_are_correct`, và điều chỉnh tỷ số `Q / R` dương phù hợp tốc độ trôi chế độ thực tế.
5. **Tối ưu lưới tham số trên toàn bộ dữ liệu lịch sử bằng hàm nhiễu thô**:
   - ❌ **Đối mẫu**: Chọn tham số tốt nhất trên `0..T` rồi coi đó là kỳ vọng tương lai, hoặc kiểm tra bằng hàm băm modulo thô làm nhiễu co cụm che mất bản chất quá khớp.
   - ✅ **Chuẩn mực**: Bắt buộc chạy `walk_forward` đo `degradation = in_sample_mean - out_of_sample_mean`, dùng hàm băm `splitmix64` khi mô phỏng kiểm chứng nhiễu đồng đều, và ưu tiên mô hình ít tham số có giả thuyết kinh tế rõ ràng.

---

## Mã nguồn minh họa & Thí nghiệm từng bước

Thay vì đổ toàn bộ hơn một nghìn dòng mã nguồn vào một khối dài khó theo dõi, năm thí nghiệm độc lập dưới đây bóc tách từng tầng của động cơ định lượng thành những chương trình Rust 2024 thuần `std` ngắn gọn. Bạn có thể biên dịch và chạy trực tiếp từng thí nghiệm để chứng minh tận tay từng bất biến toán học trước khi khảo sát toàn bộ crate [code/ch84/src/main.rs](./code/ch84/src/main.rs).

### Thí nghiệm 1: Thống kê Nền, Hồi quy OLS & Hai Bất biến Phần dư

Thí nghiệm đầu tiên cài đặt bốn hàm thống kê nền (chia `n - 1` theo Bessel), hồi quy OLS, kiểm tra kích thước Stack `40` byte của `RegressionResult` (`Copy`, `0` cấp phát Heap), và xác minh **hai bất biến toán học của OLS** ($\bar{e} = 0$ và $\text{Corr}(x, e) = 0$) cùng rào chắn trả `None` trên đầu vào suy biến.

```rust
use std::mem::size_of;

fn mean(x: &[f64]) -> f64 {
    if x.is_empty() { 0.0 } else { x.iter().sum::<f64>() / x.len() as f64 }
}

fn variance(x: &[f64]) -> f64 {
    if x.len() < 2 { return 0.0; }
    let m = mean(x);
    x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() - 1) as f64
}

fn covariance(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 2 { return 0.0; }
    let (mx, my) = (mean(&x[..n]), mean(&y[..n]));
    x[..n].iter().zip(&y[..n]).map(|(a, b)| (a - mx) * (b - my)).sum::<f64>() / (n - 1) as f64
}

fn correlation(x: &[f64], y: &[f64]) -> Option<f64> {
    let n = x.len().min(y.len());
    let (sx, sy) = (variance(&x[..n]).sqrt(), variance(&y[..n]).sqrt());
    if sx < 1e-12 || sy < 1e-12 { return None; }
    Some((covariance(x, y) / (sx * sy)).clamp(-1.0, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RegressionResult { beta: f64, alpha: f64, r_squared: f64, residual_std: f64, num_obs: usize }

fn regression(x: &[f64], y: &[f64]) -> Option<RegressionResult> {
    let n = x.len().min(y.len());
    let vx = if n < 3 { return None; } else { variance(&x[..n]) };
    if vx < 1e-12 { return None; }
    let beta = covariance(&x[..n], &y[..n]) / vx;
    let alpha = mean(&y[..n]) - beta * mean(&x[..n]);
    let resid: Vec<f64> = (0..n).map(|i| y[i] - (alpha + beta * x[i])).collect();
    let vy = variance(&y[..n]);
    let r_squared = if vy < 1e-12 { 0.0 } else { (1.0 - variance(&resid) / vy).clamp(0.0, 1.0) };
    Some(RegressionResult { beta, alpha, r_squared, residual_std: variance(&resid).sqrt(), num_obs: n })
}

fn main() {
    assert_eq!(size_of::<RegressionResult>(), 40);
    assert_eq!(regression(&[5.0; 10], &[1.0; 10]), None);
    let x: Vec<f64> = (1..=50).map(|i| 100.0 + i as f64 * 0.4).collect();
    let y: Vec<f64> = x.iter().enumerate().map(|(i, &v)| 1.5 * v + if i % 2 == 0 { 0.4 } else { -0.4 }).collect();
    let reg = regression(&x, &y).unwrap();
    let resid: Vec<f64> = x.iter().zip(&y).map(|(&xi, &yi)| yi - (reg.alpha + reg.beta * xi)).collect();

    assert!(mean(&resid).abs() < 1e-9, "bất biến 1: trung bình phần dư phải bằng 0");
    assert!(correlation(&x, &resid).unwrap().abs() < 1e-9, "bất biến 2: phần dư trực giao với x");
    println!("Thí nghiệm 1 OK: size={}B | beta={:.4}, alpha={:.4}, R²={:.4}, |corr(x,e)|={:.2e}",
        size_of::<RegressionResult>(), reg.beta, reg.alpha, reg.r_squared, correlation(&x, &resid).unwrap().abs());
}
```

### Thí nghiệm 2: Tương quan Cao không bằng Đồng liên kết (`0,989` vs `0,977` nhưng Nửa chu kỳ `3,6` vs `35,0`)

Thí nghiệm thứ hai tái hiện đúng kết quả đối chứng trung tâm của chương: cài đặt `cointegration_test` tính $\lambda$ và `half_life = ln(0.5) / lambda`, rồi đối chiếu cặp đồng liên kết thực sự (`spread = 0.8 * spread + noise`) với cặp tương quan giả (`drift += noise`), chứng minh rằng hai chuỗi cùng có tương quan gần `0,98–0,99` nhưng nửa chu kỳ lại khác nhau gần **10 lần**.

```rust
fn mean(x: &[f64]) -> f64 { x.iter().sum::<f64>() / x.len().max(1) as f64 }
fn variance(x: &[f64]) -> f64 {
    if x.len() < 2 { return 0.0; }
    let m = mean(x);
    x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() - 1) as f64
}
fn covariance(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 2 { return 0.0; }
    let (mx, my) = (mean(&x[..n]), mean(&y[..n]));
    x[..n].iter().zip(&y[..n]).map(|(a, b)| (a - mx) * (b - my)).sum::<f64>() / (n - 1) as f64
}
fn correlation(x: &[f64], y: &[f64]) -> f64 {
    (covariance(x, y) / (variance(x).sqrt() * variance(y).sqrt())).clamp(-1.0, 1.0)
}
fn ols(x: &[f64], y: &[f64]) -> (f64, f64) {
    let beta = covariance(x, y) / variance(x);
    (mean(y) - beta * mean(x), beta)
}

fn coint_test(spread: &[f64]) -> (f64, f64) {
    let e = &spread[..spread.len() - 1];
    let de: Vec<f64> = spread.windows(2).map(|w| w[1] - w[0]).collect();
    let (_, lambda) = ols(e, &de);
    let half_life = if lambda < -1e-12 { 0.5f64.ln() / lambda } else { f64::INFINITY };
    (lambda, half_life)
}

fn gen_pairs(n: usize, mut s: u64, cointegrated: bool) -> (Vec<f64>, Vec<f64>) {
    let (mut common, mut term) = (100.0, 0.0);
    let (mut a, mut b) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for _ in 0..n {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let e1 = ((s >> 33) % 201) as f64 / 100.0 - 1.0;
        let e2 = ((s >> 45) % 201) as f64 / 100.0 - 1.0;
        common += e1 * 0.5;
        term = if cointegrated { term * 0.8 + e2 * 0.5 } else { term + e2 * 0.3 };
        a.push(common);
        b.push(if cointegrated { 1.5 * common + term } else { common + term });
    }
    (a, b)
}

fn main() {
    for (label, coint, seed) in [("Đồng liên kết thật", true, 2024), ("Chỉ tương quan cao", false, 7)] {
        let (x, y) = gen_pairs(1_000, seed, coint);
        let (alpha, beta) = ols(&x, &y);
        let spread: Vec<f64> = x.iter().zip(&y).map(|(&xi, &yi)| yi - (alpha + beta * xi)).collect();
        let (lambda, hl) = coint_test(&spread);
        let corr = correlation(&x, &y);
        assert!(corr > 0.97);
        if coint { assert!(lambda < -0.05 && hl < 5.0); } else { assert!(lambda > -0.05 && hl > 20.0); }
        println!("{label:<22} | corr={corr:.4} | lambda={lambda:>7.4} | half_life={hl:>5.1} | đạt={}", lambda < -0.05);
    }
}
```

### Thí nghiệm 3: Bộ lọc Kalman Thích ứng khi Tỉ lệ Phòng vệ Đổi Chế độ (`1.5 → 2.2`)

Thí nghiệm thứ ba làm nổi bật lý do người ta cần bộ lọc Kalman thay cho OLS tĩnh: trong 400 phiên đầu tiên, cặp tài sản có $\beta_{\text{true}} = 1{,}5$; sang 400 phiên tiếp theo, quan hệ cơ cấu dịch chuyển sang $\beta_{\text{true}} = 2{,}2$. Hồi quy OLS trên toàn 800 phiên bị cú nhảy chế độ bẻ lệch mạnh lên tận `3,5269` (nằm ngoài cả hai chế độ thật!), trong khi `KalmanFilter` chỉ dùng trạng thái `Copy` trên Stack tự động theo sát từ `1,5001` ở pha 1 lên `2,2022` ở pha 2!

```rust
#[derive(Debug, Clone, Copy)]
struct KalmanFilter {
    beta: f64,
    estimated_variance: f64,
    process_noise: f64,
    observation_noise: f64,
}

impl KalmanFilter {
    fn new(initial_beta: f64, q: f64, r: f64) -> Self {
        Self { beta: initial_beta, estimated_variance: 1.0, process_noise: q, observation_noise: r }
    }
    fn update(&mut self, x: f64, y: f64) -> f64 {
        let p_prior = self.estimated_variance + self.process_noise;
        let error = y - self.beta * x;
        let s = x * x * p_prior + self.observation_noise;
        let k = if s.abs() < 1e-12 { 0.0 } else { p_prior * x / s };
        self.beta += k * error;
        self.estimated_variance = (1.0 - k * x) * p_prior;
        error
    }
}

fn main() {
    let mut s = 2024u64;
    let mut common = 100.0f64;
    let mut spread = 0.0f64;
    let mut kf = KalmanFilter::new(1.0, 1e-4, 1.0);
    let (mut xs, mut ys) = (Vec::with_capacity(800), Vec::with_capacity(800));
    let mut beta_phase1 = 0.0;

    for t in 0..800 {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let e1 = ((s >> 33) % 201) as f64 / 100.0 - 1.0;
        let e2 = ((s >> 45) % 201) as f64 / 100.0 - 1.0;
        common += e1 * 0.5;
        spread = spread * 0.8 + e2 * 0.4;
        let true_beta = if t < 400 { 1.5 } else { 2.2 };
        let y = true_beta * common + spread;
        kf.update(common, y);
        xs.push(common);
        ys.push(y);
        if t == 399 { beta_phase1 = kf.beta; }
    }
    let mx = xs.iter().sum::<f64>() / xs.len() as f64;
    let my = ys.iter().sum::<f64>() / ys.len() as f64;
    let static_ols: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>()
        / xs.iter().map(|x| (x - mx).powi(2)).sum::<f64>();

    assert!((beta_phase1 - 1.5).abs() < 0.05);
    assert!((kf.beta - 2.2).abs() < 0.15, "Kalman phải thích ứng sang chế độ mới 2.2");
    println!("Thí nghiệm 3 OK: Pha 1 Kalman={beta_phase1:.4} (thật 1.50) | Pha 2 Kalman={:.4} (thật 2.20) vs OLS tĩnh bị kéo={static_ols:.4}", kf.beta);
}
```

### Thí nghiệm 4: Đa dạng hóa Danh mục, Rủi ro Đuôi (`VaR` vs `ES`) & Phản ví dụ Tính Dưới Cộng Tính

Thí nghiệm thứ tư chứng minh hai chân lý quản trị rủi ro: (1) trên hai luồng lợi suất không tương quan có độ biến động bằng nhau, phân bổ `50/50` giúp giảm độ lệch chuẩn danh mục khoảng `29%` ($1 - 1/\sqrt{2}$), và (2) trên ví dụ hai trái phiếu độc lập có xác suất vỡ nợ `4%`, `VaR 95%` vi phạm tính dưới cộng tính (`VaR(A + B) = 1.0 > 0 + 0`), trong khi `Expected Shortfall` luôn bảo toàn tính nhất quán (`ES(A + B) <= ES(A) + ES(B)` và `ES >= VaR`).

```rust
fn mean(x: &[f64]) -> f64 { x.iter().sum::<f64>() / x.len().max(1) as f64 }
fn variance(x: &[f64]) -> f64 {
    let m = mean(x);
    x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() - 1) as f64
}
fn gen_ret(n: usize, mut s: u64) -> Vec<f64> {
    (0..n).map(|_| {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let u: f64 = (0..3).map(|k| ((s >> (20 + k * 12)) % 1000) as f64 / 1000.0).sum();
        (u - 1.5) * 0.02
    }).collect()
}
fn value_at_risk(returns: &[f64], conf: f64) -> f64 {
    let mut s = returns.to_vec();
    s.sort_by(f64::total_cmp);
    let i = (((1.0 - conf) * s.len() as f64).floor() as usize).min(s.len() - 1);
    (-s[i]).max(0.0)
}
fn expected_shortfall(returns: &[f64], conf: f64) -> f64 {
    let mut s = returns.to_vec();
    s.sort_by(f64::total_cmp);
    let k = (((1.0 - conf) * s.len() as f64).ceil() as usize).clamp(1, s.len());
    (-mean(&s[..k])).max(0.0)
}

fn main() {
    // 1. Đa dạng hóa giảm ~29% rủi ro trên hai chuỗi không tương quan
    let (ra, rb) = (gen_ret(1_000, 1), gen_ret(1_000, 999));
    let blended: Vec<f64> = ra.iter().zip(&rb).map(|(a, b)| 0.5 * a + 0.5 * b).collect();
    let sd_single = variance(&ra).sqrt();
    let sd_blend = variance(&blended).sqrt();
    assert!(sd_blend < sd_single * 0.75);

    // 2. Hai danh mục nhị phân độc lập (xác suất lỗ -1.0 là 4% = 25/625)
    let (mut bond_a, mut bond_b, mut combined) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..25 {
        for j in 0..25 {
            let (a, b) = (if i == 0 { -1.0 } else { 0.0 }, if j == 0 { -1.0 } else { 0.0 });
            bond_a.push(a);
            bond_b.push(b);
            combined.push(a + b);
        }
    }
    let (var_a, var_b, var_ab) = (value_at_risk(&bond_a, 0.95), value_at_risk(&bond_b, 0.95), value_at_risk(&combined, 0.95));
    let (es_a, es_b, es_ab) = (expected_shortfall(&bond_a, 0.95), expected_shortfall(&bond_b, 0.95), expected_shortfall(&combined, 0.95));

    assert_eq!((var_a, var_b), (0.0, 0.0));
    assert!(var_ab > var_a + var_b, "VaR vi phạm tính dưới cộng tính!");
    assert!(es_ab <= es_a + es_b + 1e-12 && es_ab >= var_ab);
    println!("Thí nghiệm 4 OK: giảm {:.0}% rủi ro | VaR(A+B)={var_ab:.2} > 0+0 (VỠ!) | ES(A+B)={es_ab:.3} <= {:.3}",
        (1.0 - sd_blend / sd_single) * 100.0, es_a + es_b);
}
```

### Thí nghiệm 5: Kiểm định Tiến (`walk_forward`) & Chứng minh Ảo ảnh Quá khớp bằng `splitmix64`

Thí nghiệm cuối cùng đối chiếu `walk_forward` trên hai chế độ: (a) có tín hiệu thật tại `p = 20` bị trộn nhiễu khiến thỉnh thoảng chọn nhầm tham số và sụt điểm ngoài mẫu (`1.216 → 0.864`), và (b) **chiến lược thuần nhiễu 100%** với `base = 0.0` và `50` tham số ứng viên — chứng minh kết quả trong mẫu tăng vọt thành dương ảo (`> 0.7`), trong khi kết quả ngoài mẫu sụp về gần `0.0`!

```rust
fn deterministic_noise(segment: usize, param: usize) -> f64 {
    let mut z = (segment as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((param as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f64 / 8_388_608.0) - 1.0
}

fn walk_forward<F: FnMut(usize, usize, usize) -> f64>(
    total: usize, in_len: usize, out_len: usize, params: &[usize], mut score: F,
) -> (f64, f64) {
    let (mut sum_in, mut sum_out, mut count, mut start) = (0.0, 0.0, 0usize, 0usize);
    while start + in_len + out_len <= total {
        let (in_end, out_end) = (start + in_len, start + in_len + out_len);
        let (best, in_s) = params.iter().map(|&p| (p, score(p, start, in_end)))
            .fold((params[0], f64::MIN), |a, b| if b.1 > a.1 { b } else { a });
        sum_in += in_s;
        sum_out += score(best, in_end, out_end);
        count += 1;
        start += out_len;
    }
    (sum_in / count as f64, sum_out / count as f64)
}

fn main() {
    let (in_sig, out_sig) = walk_forward(1_000, 200, 100, &[5, 10, 20, 50, 100], |p, from, _| {
        (if p == 20 { 1.0 } else { 0.3 }) + deterministic_noise(from, p) * 0.8
    });
    assert!(in_sig > out_sig && out_sig > 0.5);

    let many_params: Vec<usize> = (1..=50).collect();
    let (in_fake, out_fake) = walk_forward(2_000, 200, 100, &many_params, |p, from, _| {
        deterministic_noise(from, p) * 0.8 // 100% THUẦN NHIỄU (tín hiệu thật = 0!)
    });
    assert!(in_fake > 0.6 && out_fake.abs() < 0.25, "trong mẫu giả đẹp {in_fake:.3}, ngoài mẫu sụp {out_fake:.3}");
    println!("Thí nghiệm 5 OK: Có tín hiệu ({in_sig:.3} → {out_sig:.3}) | Thuần nhiễu 50 tham số ({in_fake:.3} → {out_fake:.3})!");
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch84/src/main.rs](./code/ch84/src/main.rs))**: Tích hợp đầy đủ cả tám phần — từ thống kê nền, hồi quy OLS, kiểm định đồng liên kết, bộ lọc Kalman 1 chiều, danh mục Markowitz, rủi ro đuôi VaR/Expected Shortfall, kiểm định tiến `walk_forward` tới hàm băm `splitmix64` và bộ sinh dữ liệu tất định — viết hoàn toàn bằng **Rust 2024 thuần `std`** với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` cảnh báo biên dịch (`-D warnings`), `0` phụ thuộc ngoài và **`33` bài kiểm thử đơn vị tất định**. Chạy chương trình minh họa từ thư mục `code/` bằng `cargo run -p ch84` và chạy toàn bộ bộ kiểm thử bằng `cargo test -p ch84` (hoặc kiểm thử độc lập bằng `rustc --edition 2024 --test -D warnings code/ch84/src/main.rs`).

### Giải phẫu Kiến trúc Crate `ch84` & Bộ 33 Kiểm thử Bất biến

Toàn bộ tệp [code/ch84/src/main.rs](./code/ch84/src/main.rs) chia thành bảy nhóm hàm và cấu trúc liên thông chặt chẽ, khóa chặt bằng `33` bài kiểm thử bất biến:

1. **Thống kê Nền (`mean`, `variance`, `stddev`, `covariance`, `correlation` — `5` test)**: Xác minh mẫu số `n - 1` (`32 / 7` trên tập chuẩn), bảo vệ đầu vào ít hơn `2` phần tử không panic, tương quan tuyến tính hoàn hảo bằng `±1.0`, bất biến biên `[-1, 1]` qua nhiều hạt giống và trả `None` cho chuỗi hằng số.
2. **Hồi quy OLS (`RegressionResult`, `regression`, `residuals` — `5` test)**: Khôi phục chính xác hệ số không nhiễu ($R^2 = 1$), khóa biên $R^2 \in [0, 1]$, từ chối đầu vào `< 3` điểm hoặc `x` không đổi, và kiểm chứng hai bất biến tối ưu (`mean(e) = 0`, `corr(x, e) = 0`).
3. **Đồng liên kết (`CointegrationResult`, `cointegration_test` — `4` test)**: Nhận diện đúng cặp đồng liên kết thực sự (`half_life > 0` hữu hạn), **bác bỏ cặp tương quan cao `> 0,8` nhưng không đồng liên kết**, kiểm chứng lực kéo mạnh hơn cho nửa chu kỳ ngắn hơn (`0.5` vs `0.95`), và trả `None` cho chuỗi `< 20` phần tử.
4. **Bộ lọc Kalman (`KalmanFilter::new`, `update` — `3` test)**: Chứng minh hội tụ từ `1.0` về sát `1.5` trên `2.000` quan sát, độ bất định `estimated_variance` giảm rõ rệt sau `200` bước, và giữ `beta` hữu hạn không `NaN` khi `x = 0.0, R = 0.0`.
5. **Danh mục Trung bình–Phương sai (`PortfolioStats`, `portfolio_stats` — `4` test)**: Chứng minh đa dạng hóa cắt giảm độ lệch chuẩn và tăng tỷ số Sharpe khi tương quan `< 1`, bác bỏ đa dạng hóa giả (hai tài sản giống hệt nhau không giảm rủi ro), trả `None` khi lệch số trọng số, và phương sai danh mục không bao giờ âm.
6. **Rủi ro Đuôi (`value_at_risk`, `expected_shortfall` — `4` test)**: Khóa chặt bất biến `ES >= VaR` qua các mức `90% / 95% / 99%`, tính đơn điệu tăng của `VaR` theo mức tin cậy, trả `None` khi mức tin cậy ngoài `(0, 1)` hoặc mảng rỗng, và xử lý chuỗi lỗ hằng số.
7. **Kiểm định Tiến, Nhiễu `splitmix64` & Sinh dữ liệu (`walk_forward`, `deterministic_noise`, `gen_*` — `8` test)**: Xác minh số lượng đoạn trượt (`8` đoạn), đo sụt giảm ngoài mẫu khi quá khớp (`degradation > 0`), xác nhận `degradation == 0` khi không nhiễu, xử lý chuỗi quá ngắn hoặc lưới rỗng, kiểm tra độ đồng đều và tính tất định của `splitmix64`, và kiểm tra tính tái lập lẫn `beta` mục tiêu của bộ sinh cặp.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi chuyển đổi mã tài chính định lượng từ Python hoặc C++ sang hệ thống kiểu tĩnh và kiểm soát mượn của Rust 2024, các lỗi biên dịch và lỗi số học dưới đây xuất hiện thường xuyên nhất:

| Mã lỗi / Triệu chứng | Thông báo mẫu từ `rustc` / Runtime | Nguyên nhân trong Định lượng & Arbitrage Thống kê | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0277`** | ``the trait bound `f64: Ord` is not satisfied`` | Gọi `.sort()` trực tiếp trên `Vec<f64>` khi tính phân vị `value_at_risk` hoặc `expected_shortfall`. | Dùng `s.sort_by(f64::total_cmp)` (chuẩn tổng thứ tự IEEE 754, không bao giờ panic ngay cả khi gặp `NaN`). |
| **`E0308`** | ``expected `&[f64]`, found `&Vec<i64>` `` / ``expected `f64`, found integer`` | Truyền mảng giá tick `i64` từ tầng nến ([Chương 82](./chuong_82.md)) thẳng vào `regression` / `value_at_risk`, hoặc viết `beta: 1` thay vì `1.0` trong `KalmanFilter`. | Chuyển đổi tường minh `prices.iter().map(\|&x\| x as f64)` ở ranh giới tầng và dùng literal số thực `1.0`. |
| **`E0369`** | ``cannot multiply `Option<f64>` by `{float}` `` | Nhân trực tiếp kết quả trả về từ `value_at_risk(...)` hoặc `correlation(...)` (`Option<f64>`) với `100.0` để quy ra phần trăm. | Giải bọc an toàn bằng `?`, `.map(\|v\| v * 100.0)` hoặc `if let Some(v) = ...`. |
| **`E0596`** | ``cannot borrow `kf` as mutable, as it is not declared as mutable`` | Gọi `kf.update(x, y)` trên biến `let kf = KalmanFilter::new(...)` thiếu từ khóa `mut`. | Khai báo `let mut kf = ...;` tại nơi bộ lọc cập nhật trạng thái trực tuyến. |
| **`E0382`** | ``use of moved value: `spread` `` | Viết hàm thống kê nhận `Vec<f64>` theo giá trị (`fn mean(x: Vec<f64>)`), khiến lần dùng thứ hai cho `cointegration_test` bị từ chối. | Sửa tham số thành lát cắt mượn bất biến `&[f64]` như toàn bộ API trong `ch84`. |
| **`E0502`** | ``cannot borrow `*series` as mutable because it is also borrowed as immutable`` | Giữ tham chiếu `&f64` từ `series.last()` trong khi đẩy phần tử mới vào `series.push(...)` ở bộ nạp dữ liệu trực tuyến. | Sao chép giá trị `f64` (`Copy`) sang biến cục bộ (`let prev = *last;`) trước khi gọi `.push()`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi cố tình kết hợp bốn lỗi kiểu và trait hay gặp khi cài `value_at_risk` và `KalmanFilter` — gọi `.sort()` trên `Vec<f64>` (`E0277`), truyền `&Vec<i64>` vào `&[f64]` (`E0308`), nhân `Option<f64>` với `100.0` (`E0369`), và điền số nguyên `1` vào trường `f64` (`E0308`) — trình biên dịch dừng ngay trước khi sinh mã máy:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Type Check & Trait Resolution):
struct KalmanFilter { beta: f64, q: f64, r: f64 }
fn calc_var(returns: &[f64], conf: f64) -> Option<f64> {
    if returns.is_empty() || !(0.0..1.0).contains(&conf) { return None; }
    let mut s = returns.to_vec();
    s.sort();
    Some(-s[0])
}
fn main() {
    let prices_i64: Vec<i64> = vec![100, 102, 101];
    let _v = calc_var(&prices_i64, 0.95);
    let _x = calc_var(&[-0.02, 0.01], 0.95) * 100.0;
    let _kf = KalmanFilter { beta: 1, q: 1e-5, r: 1.0 };
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024 --crate-type bin --emit=metadata`:

```text
error[E0277]: the trait bound `f64: Ord` is not satisfied
   --> <anon>:5:7
    |
  5 |     s.sort();
    |       ^^^^ the trait `Ord` is not implemented for `f64`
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
note: required by a bound in `slice::<impl [T]>::sort`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/alloc/src/slice.rs:133:12
    |
 69 | impl<T> [T] {
...
131 |     pub fn sort(&mut self)
132 |     where
133 |         T: Ord,
    |            ^^^ required by this bound in `slice::<impl [T]>::sort`

error[E0308]: mismatched types
  --> <anon>:10:23
   |
10 |     let _v = calc_var(&prices_i64, 0.95);
   |              -------- ^^^^^^^^^^^ expected `&[f64]`, found `&Vec<i64>`
   |              |
   |              arguments to this function are incorrect
   |
   = note: expected reference `&[f64]`
              found reference `&Vec<i64>`
note: function defined here
  --> <anon>:2:4
   |
 2 | fn calc_var(returns: &[f64], conf: f64) -> Option<f64> {
   |    ^^^^^^^^ ---------------

error[E0369]: cannot multiply `Option<f64>` by `{float}`
   --> <anon>:11:45
    |
 11 |     let _x = calc_var(&[-0.02, 0.01], 0.95) * 100.0;
    |              ------------------------------ ^ ----- {float}
    |              |
    |              Option<f64>
    |
note: `Option<f64>` does not implement `Mul<{float}>`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/core/src/option.rs:598:1
    |
598 | pub enum Option<T> {
    | ^^^^^^^^^^^^^^^^^^ `Option<f64>` is defined in another crate

error[E0308]: mismatched types
  --> <anon>:12:36
   |
 12 |     let _kf = KalmanFilter { beta: 1, q: 1e-5, r: 1.0 };
   |                                    ^ expected `f64`, found integer
   |
help: use a float literal
   |
 12 |     let _kf = KalmanFilter { beta: 1.0, q: 1e-5, r: 1.0 };
   |                                     ++
```

Tương tự, ở pha **Borrow Checker**, đoạn mã dưới đây minh họa ba lỗi sở hữu kinh điển khi viết bộ lọc trực tuyến và chuỗi chênh lệch: vừa giữ tham chiếu đọc từ `series.last()` vừa gọi `series.push(...)` (`E0502`), gọi `kf.update(...)` trên biến không có `mut` (`E0596`), và chuyển quyền sở hữu `Vec<f64>` vào hàm tính trung bình (`E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Borrow Checker):
struct KalmanFilter { beta: f64, q: f64, r: f64 }
impl KalmanFilter {
    fn update(&mut self, x: f64, y: f64) -> f64 { y - self.beta * x }
}
fn mean_owned(data: Vec<f64>) -> f64 { data.iter().sum::<f64>() / data.len() as f64 }
fn append_last(series: &mut Vec<f64>) {
    if let Some(last) = series.last() {
        series.push(*last + 0.5);
        let _ = last;
    }
}
fn main() {
    let kf = KalmanFilter { beta: 1.0, q: 1e-5, r: 1.0 };
    let _e = kf.update(10.0, 15.0);

    let spread = vec![0.1, -0.2, 0.3];
    let _m1 = mean_owned(spread);
    let _m2 = mean_owned(spread);

    let mut s = vec![1.0];
    append_last(&mut s);
}
```

Đầu ra chẩn đoán tương ứng thu được từ `rustc --edition 2024`:

```text
error[E0502]: cannot borrow `*series` as mutable because it is also borrowed as immutable
 --> <anon>:8:9
  |
7 |     if let Some(last) = series.last() {
  |                         ------ immutable borrow occurs here
8 |         series.push(*last + 0.5);
  |         ^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
9 |         let _ = last;
  |                 ---- immutable borrow later used here

error[E0596]: cannot borrow `kf` as mutable, as it is not declared as mutable
  --> <anon>:14:14
   |
14 |     let _e = kf.update(10.0, 15.0);
   |              ^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
13 |     let mut kf = KalmanFilter { beta: 1.0, q: 1e-5, r: 1.0 };
   |         +++

error[E0382]: use of moved value: `spread`
  --> <anon>:18:26
   |
16 |     let spread = vec![0.1, -0.2, 0.3];
   |         ------ move occurs because `spread` has type `Vec<f64>`, which does not implement the `Copy` trait
17 |     let _m1 = mean_owned(spread);
   |                          ------ value moved here
18 |     let _m2 = mean_owned(spread);
   |                          ^^^^^^ value used here after move
   |
note: consider changing this parameter type in function `mean_owned` to borrow instead if owning the value isn't necessary
  --> <anon>:5:21
   |
 5 | fn mean_owned(data: Vec<f64>) -> f64 { data.iter().sum::<f64>() / data.l...
   |    ----------       ^^^^^^^^ this parameter takes ownership of the value
```

Chú ý thông báo `note:` của `rustc` dành cho `E0382`: thay vì thêm `.clone()` gây sao chép Heap lãng phí, giải pháp đúng đắn nhất là đổi chữ ký tham số từ `Vec<f64>` sang `&[f64]` — chính là quy ước xuyên suốt của toàn bộ crate `ch84`.

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 điểm cốt lõi cần ghi nhớ

1. **Tương quan không đủ; đồng liên kết mới là điều kiện cần và đủ** cho giao dịch cặp — và thí nghiệm thực chứng trong chương chỉ ra hai cặp cùng đạt tương quan `~0,98–0,99` nhưng khác nhau gần `10` lần về tốc độ quay về trung bình.
2. **Nửa chu kỳ (Half-life) quyết định khả năng giao dịch thực tế**: Tính từ $t_{1/2} = \ln(0{,}5) / \lambda$, nó cho biết vốn sẽ bị giam bao lâu trước khi chi phí vay và rủi ro đổi chế độ ăn mòn hết kỳ vọng lợi nhuận.
3. **Bộ lọc Kalman thay tỉ lệ phòng vệ tĩnh bằng bộ ước lượng Bayes thích ứng**: Trạng thái `40` byte nằm gọn trên Stack, cập nhật từng quan sát qua tỷ số điều chỉnh $Q/R$, giữ độ bất định $P^*$ dương để bám sát chuyển dịch chế độ mà vẫn trả về sai số dự báo nhân quả.
4. **Expected Shortfall trả lời đúng câu hỏi đuôi rủi ro; VaR thì không**: VaR bỏ qua hoàn toàn độ sâu của `5%` phiên tệ nhất và vi phạm tính dưới cộng tính, trong khi ES là thước đo rủi ro nhất quán và luôn bảo toàn $\text{ES} \ge \text{VaR}$.
5. **Quá khớp là hệ quả toán học tất yếu khi tìm kiếm trên nhiều tham số**: Chỉ có kiểm định tiến (`walk_forward`) đo độ sụt ngoài mẫu, kết hợp giảm bậc tự do và giả thuyết kinh tế rõ ràng trước khi kiểm thử, mới ngăn chiến lược đổ vỡ khi đưa tiền thật lên sàn.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Kiểm định Đồng liên kết Đa tài sản theo Lưới trọng số `find_stationary_combination`)**:
   Sử dụng hàm `cointegration_test` từ crate `ch84`:
   - Định nghĩa `#[derive(Debug, Clone, PartialEq)] pub struct MultiAssetResult { pub weights: Vec<f64>, pub reversion_coef: f64, pub half_life: f64 }`.
   - Cài đặt `pub fn find_stationary_combination(series: &[Vec<f64>], step: usize) -> Option<MultiAssetResult>`: cố định trọng số đầu tiên `weights[0] = 1.0`, quét đều lưới `step` giá trị trong `[-2.0, 2.0]` cho `k - 1` chuỗi còn lại (`step^(k-1)` tổ hợp), tạo chuỗi tổ hợp tuyến tính `spread[i] = sum(weights[j] * series[j][i])`, và gọi `cointegration_test(&spread, -0.01)` để trả về tổ hợp có `reversion_coef < 0.0` nhỏ nhất (kéo về mạnh nhất). Trả `None` nếu `k < 2`, `step == 0`, hoặc độ dài tối thiểu `< 30`.
   - Viết `#[test]` và `fn main()` sinh 3 chuỗi giá liên kết bởi đúng quan hệ ẩn $S_t = x_{0,t} - 0{,}8 x_{1,t} - 0{,}5 x_{2,t}$ (chứng minh hàm tìm lại tổ hợp dừng có nửa chu kỳ ngắn và hệ số kéo về đủ âm), đồng thời xử lý đúng các trường hợp đầu vào rỗng/ngắn.

2. **Bài tập 2 (Trung bình — Định cỡ vị thế Ngang bằng Rủi ro `inverse_vol_weights`, `risk_contributions`, `risk_parity`)**:
   Sử dụng `covariance` và `gen_returns` từ crate `ch84`:
   - Cài đặt `pub fn inverse_vol_weights(vols: &[f64]) -> Vec<f64>` chia trọng số tỷ lệ nghịch với độ lệch chuẩn từng tài sản (trả vector `0.0` nếu mọi biến động $\le 10^{-12}$).
   - Cài đặt `pub fn risk_contributions(weights: &[f64], covariance: &[Vec<f64>]) -> Vec<f64>` tính đóng góp rủi ro tuyệt đối của từng tài sản $RC_i = w_i \cdot \frac{(\Sigma w)_i}{\sigma_p}$ (bảo đảm $\sum RC_i = \sigma_p$).
   - Cài đặt `pub fn risk_parity(covariance: &[Vec<f64>], num_rounds: usize) -> Vec<f64>` lặp điểm bất động có hệ số giảm chấn `0.5` để đưa tỷ trọng đóng góp rủi ro của mọi tài sản về bằng đúng $1 / n$ ngay cả khi giữa các tài sản có tương quan khác không.
   - Viết `#[test]` và `fn main()` chứng minh: (a) tổng `risk_contributions` khớp đúng $\sigma_p$, (b) sau `risk_parity`, mọi tài sản đều đóng góp rủi ro bằng nhau dù độ biến động chênh nhau nhiều lần, và (c) chuẩn hóa tổng trọng số bằng `1.0`.

3. **Bài tập 3 (Nâng cao — Chiến lược Giao dịch Cặp Động bằng Z-score Kalman Nhân quả `backtest_kalman_pairs`)**:
   Kết hợp `KalmanFilter`, `mean`, `stddev`, `value_at_risk`, `expected_shortfall`, và `gen_cointegrated_pair` từ crate `ch84`:
   - Định nghĩa `#[derive(Debug, Clone, PartialEq)] pub struct PairsBacktestReport { pub trades: usize, pub total_return: f64, pub equity_curve: Vec<f64>, pub var_95: f64, pub es_95: f64, pub returns: Vec<f64> }`.
   - Cài đặt `pub fn backtest_kalman_pairs(x: &[f64], y: &[f64], lookback: usize, entry_z: f64, exit_z: f64, fee_per_turn: f64) -> Option<PairsBacktestReport>`:
     - Tại mỗi bước `t`, cập nhật `KalmanFilter::new(1.0, 1e-5, 1.0)` bằng `(x[t], y[t])` để lấy sai số dự báo `err_t` (và lưu `beta_prev` trước khi cập nhật để khóa vị thế từ bước trước!).
     - Tính **Z-score hoàn toàn nhân quả** `z_t = (err_t - mean(window)) / stddev(window)` chỉ từ cửa sổ quá khứ `errors[t - lookback .. t]` (tuyệt đối không dùng tương lai!).
     - Tính lợi suất từ vị thế đang nắm giữ `pos ∈ {-1, 0, +1}` dựa trên biến động chênh lệch đã phòng vệ từ `t - 1` sang `t`, rồi mới ra quyết định đổi trạng thái `pos` tại cuối bước `t` (mở `-1` khi `z_t > entry_z`, mở `+1` khi `z_t < -entry_z`, đóng về `0` khi `|z_t| < exit_z`), trừ `fee_per_turn` mỗi lần thay đổi vị thế.
   - Viết `#[test]` và `fn main()` kiểm chứng ba tính chất bắt buộc: (a) bất biến chống nhìn trộm tương lai (`equity_curve[..=250]` khớp hệt nhau khi cắt ngắn dữ liệu tại `250`), (b) bất biến rủi ro đuôi `es_95 >= var_95`, và (c) chiến lược giao dịch cặp đồng liên kết có phí hợp lý đạt `trades > 0` và `total_return > 0.0`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Với `k` chuỗi và `step` bước trên mỗi chiều tự do (`k - 1` chiều), tổng số tổ hợp là `step.pow((k - 1) as u32)`. Biến đổi chỉ số tuyến tính `id` về hệ cơ số `step` bằng vòng lặp chia lấy dư (`b = m % step; m /= step;`) để ánh xạ từng chiều sang lưới `[-2.0, 2.0]` bằng công thức `-2.0 + 4.0 * b as f64 / (step - 1).max(1) as f64`. Nhớ rằng ở quy mô `k` lớn (`k >= 5`), số tổ hợp tăng theo hàm mũ — đây cũng là lời nhắc về quá khớp nếu không kiểm tra lại bằng `walk_forward`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct MultiAssetResult {
    pub weights: Vec<f64>,
    pub reversion_coef: f64,
    pub half_life: f64,
}

/// Quét thô trên lưới trọng số — minh họa ý tưởng Johansen cho nhiều tài sản.
pub fn find_stationary_combination(series: &[Vec<f64>], step: usize) -> Option<MultiAssetResult> {
    let k = series.len();
    if k < 2 || step == 0 {
        return None;
    }
    let n = series.iter().map(|c| c.len()).min()?;
    if n < 30 {
        return None;
    }

    let mut best: Option<MultiAssetResult> = None;
    // Chuẩn hoá: trọng số đầu tiên luôn = 1.0, các trọng số sau quét trong [-2, 2]
    let mut weights = vec![1.0; k];
    let combos = step.checked_pow((k - 1) as u32)?;

    for id in 0..combos {
        let mut m = id;
        for w in weights.iter_mut().skip(1) {
            let b = m % step;
            m /= step;
            *w = -2.0 + 4.0 * b as f64 / (step - 1).max(1) as f64;
        }
        let spread: Vec<f64> = (0..n)
            .map(|i| (0..k).map(|j| weights[j] * series[j][i]).sum())
            .collect();

        if let Some(res) = cointegration_test(&spread, -0.01) {
            let better = best
                .as_ref()
                .is_none_or(|t| res.reversion_coef < t.reversion_coef);
            if better && res.reversion_coef < 0.0 {
                best = Some(MultiAssetResult {
                    weights: weights.clone(),
                    reversion_coef: res.reversion_coef,
                    half_life: res.half_life,
                });
            }
        }
    }
    best
}

#[test]
fn exercise_1_recovers_three_asset_stationary_combination() {
    let mut s = 99u64;
    let (mut f1, mut f2, mut sp) = (100.0, 50.0, 0.0);
    let (mut x0, mut x1, mut x2) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..300 {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
        let e1 = ((s >> 33) % 201) as f64 / 100.0 - 1.0;
        let e2 = ((s >> 43) % 201) as f64 / 100.0 - 1.0;
        let e3 = ((s >> 53) % 201) as f64 / 100.0 - 1.0;
        f1 += e1 * 0.5;
        f2 += e2 * 0.5;
        sp = sp * 0.7 + e3 * 0.3;
        x1.push(f1);
        x2.push(f2);
        // Quan hệ dừng ẩn: x0 - 0.8 * x1 - 0.5 * x2 = sp
        x0.push(0.8 * f1 + 0.5 * f2 + sp);
    }

    let res = find_stationary_combination(&[x0, x1, x2], 41).unwrap();
    assert!(res.reversion_coef < -0.15, "kéo về phải mạnh: {}", res.reversion_coef);
    assert!(res.half_life < 5.0);
    assert!((res.weights[1] + 0.8).abs() < 0.15);
    assert!((res.weights[2] + 0.5).abs() < 0.15);
    assert_eq!(find_stationary_combination(&[vec![1.0; 10]], 5), None);
}

fn main() {
    let (a, b) = gen_cointegrated_pair(200, 2024, 1.5);
    let c: Vec<f64> = a.iter().zip(&b).map(|(x, y)| 0.5 * x + 0.5 * y).collect();
    let res = find_stationary_combination(&[b, a, c], 17).unwrap();
    println!(
        "Bài tập 1 hoàn tất: weights={:?}, lambda={:.4}, half_life={:.2}",
        res.weights, res.reversion_coef, res.half_life
    );
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Để tính đóng góp rủi ro của tài sản thứ $i$, trước hết tính độ lệch chuẩn toàn danh mục $\sigma_p = \sqrt{\max(0, w^\top \Sigma w)}$, rồi lấy $RC_i = w_i \cdot \frac{\sum_j \Sigma_{i,j} w_j}{\sigma_p}$. Trong vòng lặp điểm bất động của `risk_parity`, bắt đầu bằng trọng số đều `1.0 / n as f64`, đặt mục tiêu `target = 1.0 / n as f64`, và điều chỉnh từng trọng số theo hệ số `*wi *= (target / ratio.max(1e-12)).powf(0.5)` trước khi chuẩn hóa lại tổng trọng số về `1.0`. Số mũ giảm chấn `0.5` giúp hội tụ mượt mà không dao động quá đà.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
/// Xấp xỉ nghịch đảo biến động — đúng chính xác khi các tài sản không tương quan.
pub fn inverse_vol_weights(vols: &[f64]) -> Vec<f64> {
    let inv: Vec<f64> = vols
        .iter()
        .map(|v| if *v > 1e-12 { 1.0 / v } else { 0.0 })
        .collect();
    let total: f64 = inv.iter().sum();
    if total <= 0.0 {
        return vec![0.0; vols.len()];
    }
    inv.iter().map(|x| x / total).collect()
}

/// Đóng góp rủi ro tuyệt đối của từng tài sản: Σᵢ RCᵢ = σ_p.
pub fn risk_contributions(weights: &[f64], covariance: &[Vec<f64>]) -> Vec<f64> {
    let n = weights.len();
    if n == 0 || covariance.len() != n {
        return Vec::new();
    }
    let mut var = 0.0;
    for i in 0..n {
        for j in 0..n {
            var += weights[i] * weights[j] * covariance[i][j];
        }
    }
    let sigma = var.max(0.0).sqrt();
    if sigma <= 1e-12 {
        return vec![0.0; n];
    }

    (0..n)
        .map(|i| {
            let marginal: f64 = (0..n).map(|j| covariance[i][j] * weights[j]).sum();
            weights[i] * marginal / sigma
        })
        .collect()
}

/// Lặp điểm bất động có giảm chấn 0.5 để cân bằng đóng góp rủi ro có tương quan.
pub fn risk_parity(covariance: &[Vec<f64>], num_rounds: usize) -> Vec<f64> {
    let n = covariance.len();
    if n == 0 {
        return Vec::new();
    }
    let mut w = vec![1.0 / n as f64; n];
    let target = 1.0 / n as f64;

    for _ in 0..num_rounds {
        let rc = risk_contributions(&w, covariance);
        let total: f64 = rc.iter().sum();
        if total <= 1e-12 {
            break;
        }
        for (wi, rci) in w.iter_mut().zip(&rc) {
            let ratio = rci / total;
            *wi *= (target / ratio.max(1e-12)).powf(0.5);
        }
        let s: f64 = w.iter().sum();
        if s > 1e-12 {
            for x in w.iter_mut() {
                *x /= s;
            }
        }
    }
    w
}

#[test]
fn exercise_2_risk_parity_equalizes_risk_contributions() {
    let r_bond = gen_returns(1_000, 1, 0.01, 0.0);
    let r_equity = gen_returns(1_000, 2, 0.03, 0.0);
    let r_gold = gen_returns(1_000, 3, 0.02, 0.0);
    let assets = [r_bond, r_equity, r_gold];
    let cov: Vec<Vec<f64>> = (0..3)
        .map(|i| (0..3).map(|j| covariance(&assets[i], &assets[j])).collect())
        .collect();

    let w = risk_parity(&cov, 80);
    assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    // Trái phiếu biến động thấp nhất nên được phân bổ trọng số lớn nhất
    assert!(w[0] > w[2] && w[2] > w[1]);

    let rc = risk_contributions(&w, &cov);
    let total_rc: f64 = rc.iter().sum();
    for &c in &rc {
        assert!(((c / total_rc) - (1.0 / 3.0)).abs() < 1e-6);
    }

    let inv_w = inverse_vol_weights(&[0.01, 0.03, 0.02]);
    assert!(inv_w[0] > inv_w[2] && inv_w[2] > inv_w[1]);
}

fn main() {
    let r1 = gen_returns(500, 10, 0.01, 0.0);
    let r2 = gen_returns(500, 20, 0.03, 0.0);
    let cov = vec![
        vec![covariance(&r1, &r1), covariance(&r1, &r2)],
        vec![covariance(&r2, &r1), covariance(&r2, &r2)],
    ];
    let w = risk_parity(&cov, 50);
    let rc = risk_contributions(&w, &cov);
    println!("Bài tập 2 hoàn tất: w={w:?}, RC={rc:?}");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Để tuyệt đối **không nhìn trộm tương lai**, ở từng bước `t`:
1. Ghi nhận thay đổi giá chênh lệch từ `t - 1` sang `t` bằng tỷ lệ phòng vệ đã biết từ trước `beta_prev`: `spread_pnl = pos * ((y[t] - y[t - 1]) - beta_prev * (x[t] - x[t - 1]))`. Chuẩn hóa về lợi suất tương đối theo vốn tham chiếu `(y[t - 1].abs() + beta_prev.abs() * x[t - 1].abs()).max(1.0)` và trừ `fee_per_turn` mỗi lần `new_pos != pos`.
2. Sau khi cập nhật `let err = kf.update(x[t], y[t]);`, nếu `errors.len() >= lookback`, chỉ tính `mean` và `stddev` trên lát cắt `&errors[errors.len() - lookback ..]` (tức hoàn toàn trước thời điểm hiện tại) rồi đẩy `err` vào `errors`! Kiểm chứng tính nhân quả bằng cách khẳng định `equity_curve[..=250]` khớp hoàn toàn khi cắt mảng `x[..=250], y[..=250]`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct PairsBacktestReport {
    pub trades: usize,
    pub total_return: f64,
    pub equity_curve: Vec<f64>,
    pub var_95: f64,
    pub es_95: f64,
    pub returns: Vec<f64>,
}

/// Chiến lược giao dịch cặp bằng Z-score sai số dự báo Kalman hoàn toàn nhân quả.
pub fn backtest_kalman_pairs(
    x: &[f64],
    y: &[f64],
    lookback: usize,
    entry_z: f64,
    exit_z: f64,
    fee_per_turn: f64,
) -> Option<PairsBacktestReport> {
    let n = x.len().min(y.len());
    if n <= lookback || lookback < 10 || entry_z <= exit_z {
        return None;
    }

    let mut kf = KalmanFilter::new(1.0, 1e-5, 1.0);
    let mut errors = Vec::with_capacity(n);
    let mut pos: f64 = 0.0; // +1: mua spread (mua y, bán beta·x), -1: bán spread
    let mut equity = 1.0f64;
    let mut equity_curve = Vec::with_capacity(n);
    let mut returns = Vec::with_capacity(n);
    let mut trades = 0usize;

    for t in 0..n {
        let beta_prev = kf.beta;
        let err = kf.update(x[t], y[t]);

        let mut step_ret = 0.0;
        if t > 0 {
            let gross_pnl = pos * ((y[t] - y[t - 1]) - beta_prev * (x[t] - x[t - 1]));
            let notional = (y[t - 1].abs() + beta_prev.abs() * x[t - 1].abs()).max(1.0);
            step_ret = gross_pnl / notional;
        }

        // Chỉ tính Z-score từ cửa sổ quá khứ TRƯỚC bước t (không bao giờ dùng tương lai!)
        let next_pos = if errors.len() >= lookback {
            let win = &errors[errors.len() - lookback..];
            let sd = stddev(win);
            if sd > 1e-12 {
                let z = (err - mean(win)) / sd;
                if pos == 0.0 {
                    if z > entry_z { -1.0 } else if z < -entry_z { 1.0 } else { 0.0 }
                } else if z.abs() < exit_z {
                    0.0
                } else {
                    pos
                }
            } else {
                pos
            }
        } else {
            0.0
        };

        let turnover = (next_pos - pos).abs();
        if turnover > 0.0 {
            step_ret -= turnover * fee_per_turn;
            trades += 1;
        }
        pos = next_pos;
        errors.push(err);

        equity *= 1.0 + step_ret;
        returns.push(step_ret);
        equity_curve.push(equity);
    }

    let var_95 = value_at_risk(&returns, 0.95).unwrap_or(0.0);
    let es_95 = expected_shortfall(&returns, 0.95).unwrap_or(0.0);
    Some(PairsBacktestReport {
        trades,
        total_return: equity - 1.0,
        equity_curve,
        var_95,
        es_95,
        returns,
    })
}

#[test]
fn exercise_3_kalman_pairs_is_causal_profitable_and_coherent_tail() {
    let (a, b) = gen_cointegrated_pair(800, 2024, 1.5);
    let full = backtest_kalman_pairs(&a, &b, 30, 1.5, 0.3, 0.0001).unwrap();
    let prefix = backtest_kalman_pairs(&a[..=250], &b[..=250], 30, 1.5, 0.3, 0.0001).unwrap();

    // Bất biến chống nhìn trộm tương lai: cắt ngắn tại 250 không đổi equity tại 250
    assert_eq!(full.equity_curve[..=250], prefix.equity_curve[..=250]);
    assert!(full.trades > 5, "phải phát sinh giao dịch thật: {}", full.trades);
    assert!(full.total_return > 0.0, "cặp đồng liên kết phải có lãi: {:.4}", full.total_return);
    assert!(full.es_95 >= full.var_95 - 1e-12, "ES phải >= VaR");
}

fn main() {
    let (a, b) = gen_cointegrated_pair(1_000, 2024, 1.5);
    let rep = backtest_kalman_pairs(&a, &b, 30, 1.5, 0.3, 0.0001).unwrap();
    println!(
        "Bài tập 3 hoàn tất: {} lệnh đổi vị thế | lợi suất tổng {:.2}% | VaR95={:.5} | ES95={:.5}",
        rep.trades, rep.total_return * 100.0, rep.var_95, rep.es_95
    );
}
```
</details>

---

## Lời kết cho Bộ ba OpenAlgo & Hành trình Kỹ nghệ

Chương 84 khép lại bộ ba **OpenAlgo** (Chương 82–84) và cũng hoàn thành chuỗi chủ đề cốt lõi từ `println!` ở [Chương 01](./chuong_01.md) qua hệ thống lưu trữ, bảo mật, AI, blockchain, FPGA, CPU/GPU tới tài chính định lượng bằng Rust 2024 thuần `std`. Để nối ghép toàn bộ hạ tầng giao dịch tần suất cao từ vòng lặp đệm không cấp phát đến cổng rủi ro trước lệnh thành một hệ thống hoàn chỉnh, bước tiếp theo là dự án tổng hợp ở [Chương 85](./chuong_85.md).

Điều quan trọng nhất đọng lại sau cả ba chương định lượng không nằm ở danh sách công thức, mà là bốn kỷ luật kỹ nghệ có thể kiểm chứng được bằng trình biên dịch và kiểm thử tự động:

- **Chạy kiểm chứng bất biến trước khi tin kết quả**: Mọi hàm trong giáo trình đều khóa chặt tính chất toán học bằng bài kiểm thử tất định — trung bình phần dư bằng `0`, phần dư trực giao với biến giải thích, ngang giá quyền chọn mua–bán, bất biến cắt ngắn chống nhìn trộm tương lai và $\text{ES} \ge \text{VaR}$.
- **Kiểu dữ liệu là nơi mã hóa quy tắc an toàn**: Số nguyên tick `Price` cho nến OHLCV, `Option<T>` cho trường hợp suy biến hay thiếu dữ liệu làm ấm, `sort_by(f64::total_cmp)` chống bẫy `NaN`, và lát cắt bất biến `&[f64]` chặn rò rỉ dữ liệu tương lai ngay ở tầng API.
- **Biết ranh giới của mọi mô hình toán học**: Tương quan cao không đồng nghĩa đồng liên kết; Vega gần `0` phá hủy điều kiện số khi giải ngược biến động ngụ ý; và một mô hình thắng lớn trong mẫu hoàn toàn có thể chỉ là kết quả của việc khớp nhiễu ngẫu nhiên nếu chưa vượt qua kiểm định tiến ngoài mẫu.

---

## Tài liệu gốc & Đọc thêm

1. Fischer Black & Myron Scholes — *The Pricing of Options and Corporate Liabilities* (Journal of Political Economy 81(3), 1973) & John C. Hull — *Options, Futures, and Other Derivatives*.
2. Ernest P. Chan — *Algorithmic Trading: Winning Strategies and Their Rationale* (Wiley, 2013): Cointegration, ADF & Kalman Filter.
3. Marcos López de Prado — *Advances in Financial Machine Learning* (Wiley, 2018): Walk-Forward Analysis & anti-lookahead invariants.
