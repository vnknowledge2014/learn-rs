# Chương 83: Quyền chọn & Greeks bằng Rust — Black-Scholes, Biến động ngụ ý (Options & Greeks — OpenAlgo II)

## Giới thiệu & Mục tiêu học tập

Ở [Chương 82](./chuong_82.md) (*OpenAlgo I*), chúng ta đã bước vào bộ ba tài chính định lượng bằng cách cài đặt các chỉ báo phân tích kỹ thuật (`SMA`, `EMA`, `RSI`, `MACD`, `ATR`, dải Bollinger) dưới một kỷ luật thép duy nhất: **bất biến chống nhìn trộm tương lai** (*look-ahead bias*), buộc mọi hàm tính chuỗi trả về `Vec<Option<f64>>` để không bao giờ rò rỉ dữ liệu từ tương lai vào quyết định hiện tại. Nếu phân tích kỹ thuật chỉ đọc dấu vết giá đã xảy ra trên đồ thị nến một chiều, thì sang chương này (*OpenAlgo II*), chúng ta bước vào thế giới phi tuyến của **quyền chọn và chứng khoán phái sinh** — lớp công cụ tài chính đầu tiên sở hữu **công thức định giá dạng đóng** được toàn ngành công nhận và trao giải Nobel Kinh tế năm 1997 cho Myron Scholes cùng Robert Merton (trên nền công trình chung năm 1973 với Fischer Black quá cố).

Khác với cổ phiếu giao ngay hay hợp đồng tương lai có hàm lãi/lỗ là một đường thẳng theo giá tài sản cơ sở $S$, giá trị của một hợp đồng quyền chọn phụ thuộc đồng thời vào **năm biến số**: giá giao ngay hiện tại $S$ (*spot*), giá thực hiện $K$ (*strike*), thời gian còn lại tới đáo hạn $T$ tính bằng năm (*years*), lãi suất phi rủi ro $r$ (*rate*), và biến động kỳ vọng hằng năm $\sigma$ (*volatility*). Chính sự phụ thuộc đa chiều và độ cong lồi mạnh mẽ của mặt phẳng giá quyền chọn đã tạo ra bốn thực tế khắc nghiệt ngoài thị trường thật mà mọi kỹ sư định lượng đều phải đối mặt khi viết động cơ định giá bằng Rust:

1. **Cú sụp *Black Monday* 19/10/1987 & Sự ra đời của Độ nghiêng Biến động (*Volatility Skew*)**: Mô hình Black–Scholes giả định lợi suất tài sản tuân theo chuyển động Brown hình học với phân phối log-chuẩn và độ biến động $\sigma$ là hằng số bất biến theo mọi giá thực hiện $K$. Trước tháng 10 năm 1987, các quyền chọn cùng kỳ hạn trên thị trường chứng khoán Mỹ thường giao dịch gần một đường biến động ngụ ý phẳng lì. Thế nhưng chỉ trong một phiên duy nhất ngày 19/10/1987, chỉ số S&P 500 bốc hơi hơn `20%` — một sự kiện mà phân phối log-chuẩn với $\sigma \approx 20\%$ gán xác suất bằng không về mặt thực hành. Ngay sau cú sốc đó, thị trường quyền chọn vĩnh viễn chuyển sang trạng thái **nghiêng biến động** (*volatility skew*): các quyền chọn bán ngoài tiền (*out-of-the-money put*) luôn giao dịch ở mức biến động ngụ ý cao hơn hẳn so với quyền chọn mua ngang tiền hoặc ngoài tiền, bởi người nắm giữ danh mục sẵn sàng trả phí bảo hiểm cao cho rủi ro sụp đổ đuôi trái (*tail crash*).
2. **Rủi ro Độ cong Gamma, *Gamma Pinning* & Cơn sốt *Gamma Squeeze* (2021)**: Delta cho biết bạn cần nắm giữ bao nhiêu cổ phiếu để trung hòa biến động giá nhỏ tức thời, nhưng **Gamma** ($\Gamma = \partial \Delta / \partial S$) mới là đại lượng đo tốc độ trôi của Delta — và cũng là thước đo sự nguy hiểm đối với người bán quyền chọn. Gamma đạt đỉnh nhọn hoắt khi quyền chọn ở trạng thái **ngang tiền** (*at-the-money*) và tiến sát ngày đáo hạn ($T \to 0$). Khi nhà tạo lập thị trường (*market maker*) đang giữ vị thế **trường Gamma** (*long gamma*), họ tự động mua thêm cổ phiếu khi giá giảm và bán bớt khi giá tăng để duy trì trung tính Delta, vô tình hút giá cổ phiếu bám chặt vào giá thực hiện lớn nhất — hiện tượng **cố định Gamma** (*gamma pinning*). Ngược lại, như đã chứng kiến trong các đợt *gamma squeeze* trên cổ phiếu lẻ (như GameStop năm 2021 hay các phiên quyền chọn đáo hạn trong ngày *0DTE*), khi lực mua quyền chọn mua bùng nổ đẩy nhà tạo lập rơi vào vị thế **đoản Gamma** (*short gamma*), mỗi nhịp tăng của giá cổ phiếu buộc họ phải mua đuổi thêm cổ phiếu để phòng vệ, tạo thành vòng lặp phản hồi dương khuếch đại biến động thị trường.
3. **Bẫy Cận dưới Quyền bán Châu Âu & Giá trị Thời gian Âm (*Early Exercise Premium*)**: Một trong những lỗi kinh điển nhất khi mới xây dựng thư viện định giá là viết bài kiểm thử khẳng định `option_price >= intrinsic_value` cho mọi hợp đồng và chặn hàm `time_value` ở ngưỡng `0.0`. Trong quá trình xây dựng chính chương sách này, bộ kiểm thử bất biến đã vạch trần sai lầm đó: đối với một **quyền chọn bán kiểu châu Âu sâu trong tiền** (*deep in-the-money European put*) khi lãi suất $r > 0$ (chẳng hạn $S = 50$, $K = 100$, $r = 5\%$, $T = 2\text{ năm}$), giá trị nội tại là `50,00`, nhưng giá Black–Scholes chỉ vào khoảng `40,49` — thấp hơn hẳn giá trị nội tại! Lý do hoàn toàn hợp lý về mặt kinh tế: người nắm giữ quyền chọn châu Âu không được quyền thực thi sớm để thu ngay `100` tiền mặt và gửi lấy lãi, mà buộc phải chờ tới đáo hạn, khiến khoản tiền chắc chắn nhận được chỉ đáng giá hiện tại $K e^{-rT} \approx 90{,}48$. Cận dưới không chênh lệch giá đúng phải là $\max(K e^{-rT} - S, 0) \approx 40{,}48$, còn khoảng chênh lệch giữa nội tại và giá quyền châu Âu chính là **giá trị thực thi sớm** (*early exercise premium*) làm nên sự đắt hơn của quyền chọn kiểu Mỹ. Nếu chặn sai theo giá trị nội tại, bộ giải biến động ngụ ý sẽ từ chối oan các báo giá thị trường hoàn toàn hợp lệ và phá vỡ ngang giá quyền chọn mua–bán.
4. **Vùng Phẳng Vega & Giới hạn Điều kiện Số khi Giải ngược Biến động Ngụ ý**: Khác với bài toán xuôi (từ $\sigma$ tính ra giá), bài toán ngược — tìm **biến động ngụ ý** (*implied volatility* — IV) từ giá niêm yết trên thị trường — không có nghiệm giải tích đóng. Nếu dùng phương pháp Newton–Raphson cổ điển mà thiếu rào chắn, khi quyền chọn nằm rất sâu trong tiền hoặc rất sâu ngoài tiền, độ nhạy theo biến động **Vega** ($\nu = \partial V / \partial \sigma$) tiến sát về `0`, khiến phép chia cho Vega làm nghiệm vọt ra ngoài vùng dương hoặc sinh `NaN`. Thậm chí ngay cả khi dùng thuật toán chia đôi (*bisection*) luôn hội tụ, hệ số điều kiện số $\kappa \propto 1/\nu$ cực lớn khiến một sai số nhỏ $10^{-10}$ ở giá thị trường dịch chuyển $\sigma$ đi hàng chục phần trăm. Vì vậy, kiểm thử phần mềm định lượng buộc phải tách bạch hai bất biến: **bất biến tái định giá** (luôn đúng trên toàn miền) và **khôi phục chính xác $\sigma$** (chỉ khả thi gần vùng ngang tiền).

Toàn bộ động cơ định giá, tính toán độ nhạy, giải ngược biến động ngụ ý và tổ hợp chiến lược quyền chọn của chương này được cài đặt từ con số không bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` thư viện thống kê ngoài, `0` cảnh báo biên dịch, tất định tuyệt đối) trong crate [code/ch83/src/main.rs](./code/ch83/src/main.rs) gồm năm tầng kiến trúc gắn kết chặt chẽ:

| Tầng mô hình | Trách nhiệm kỹ thuật & toán học cốt lõi | Thành phần trong [code/ch83/src/main.rs](./code/ch83/src/main.rs) |
|---|---|---|
| **1. Nền phân phối chuẩn tắc** | Tự cài hàm phân phối tích lũy $N(x)$ (xấp xỉ Abramowitz–Stegun `26.2.17`, sai số $< 7{,}5\times 10^{-8}$) và hàm mật độ $n(x)$ không cần `erf` ngoài | `norm_cdf`, `normal_pdf` |
| **2. Tham số & Định giá Black–Scholes** | Kiểm tra tính hợp lệ đầu vào, tính $d_1/d_2$ trả `Option`, xử lý chính xác hai nhánh suy biến ($T = 0$ vs $\sigma = 0$) và bảo toàn cận dưới châu Âu | `OptionKind`, `OptionParams`, `black_scholes_price`, `time_value` |
| **3. Hệ thống tham số nhạy (`Greeks`)** | Tính giải tích 5 độ nhạy (`delta`, `gamma`, `vega`, `theta`, `rho`) theo đúng quy ước đơn vị thị trường, kèm nhánh suy biến khi $T=0$ hoặc $\sigma=0$ | `Greeks`, `greeks` |
| **4. Bộ giải Biến động Ngụ ý** | Đảo ngược công thức Black–Scholes bằng phương pháp chia đôi 200 bước trên đoạn $[10^{-6}, 5{,}0]$, kiểm tra ranh giới không chênh lệch giá bằng cận dưới châu Âu | `implied_volatility` |
| **5. Tổ hợp Chiến lược Đa chân** | Biểu diễn mọi cấu trúc quyền chọn bằng danh sách các chân ký dấu (`Call`, `Put`, `Underlying`), quét điểm hòa vốn và cực trị lãi/lỗ trong dải giá | `LegKind`, `Leg`, `OptionStrategy`, `straddle`, `strangle`, `bull_call_spread`, `covered_call`, `iron_condor` |

Kiến thức của chương này nối tiếp trực tiếp kỹ năng kiểm soát số thực dấu phẩy động IEEE 754 `f64` từ [Chương 03](./chuong_03.md), mô hình sở hữu `Copy` trên Stack so với sở hữu bộ nhớ Heap từ [Chương 06](./chuong_06.md), biểu diễn trạng thái suy biến và không xác định bằng `Option<T>` từ [Chương 11](./chuong_11.md), tư duy tìm kiếm nhị phân và chia đôi trên hàm đơn điệu từ [Chương 29](./chuong_29.md) và [Chương 60](./chuong_60.md), cùng nền tảng quản trị rủi ro giao dịch thuật toán từ [Chương 69](./chuong_69.md), [Chương 77](./chuong_77.md) và [Chương 82](./chuong_82.md). Ngay sau chương này, [Chương 84](./chuong_84.md) (*OpenAlgo III*) sẽ nâng cấp sang chênh lệch giá thống kê với đồng liên kết, bộ lọc Kalman và kiểm định tiến trước khi [Chương 85](./chuong_85.md) hợp nhất toàn bộ hạ tầng giao dịch (mọi thuật ngữ Việt–Anh chuẩn hóa được tổng hợp trong [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập:
- Cài đặt hàm phân phối chuẩn tích lũy bằng xấp xỉ Abramowitz–Stegun mà không phụ thuộc thư viện ngoài.
- Phân biệt cận dưới quyền chọn châu Âu với giá trị nội tại khi xử lý trường hợp suy biến.
- Tính toán năm tham số nhạy Greeks và đối chứng chéo bằng đạo hàm số sai phân trung tâm.
- Giải ngược biến động ngụ ý bằng thuật toán chia đôi và nhận diện vùng suy giảm điều kiện Vega.
- Tổ hợp chiến lược quyền chọn đa chân và phát hiện điểm hòa vốn không bỏ sót nghiệm khớp chính xác.

---

## Hình tượng hóa đời sống

Trước khi đi sâu vào các phương trình vi phân ngẫu nhiên, đa thức xấp xỉ và dấu vết bộ nhớ Rust, hãy thu gọn toàn bộ cơ chế quyền chọn và năm tham số Greeks vào bốn hình ảnh trực giác gắn với đời sống tài chính thực tế: **vé đặt chỗ bất đối xứng**, **bảng đồng hồ cảm biến 5 chiều của phi công**, **đồng hồ cát mất giá theo $\sqrt{T}$**, và **nghịch lý tiền mặt tương lai của quyền bán châu Âu**.

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│  1. QUYỀN CHỌN = VÉ ĐẶT CHỖ CÓ THỂ KHÔNG DÙNG (BẤT ĐỐI XỨNG LÃI/LỖ)          │
│                                                                              │
│   Ví dụ: Quyền MUA ở giá thực hiện K = 100, trả phí quyền chọn 5 đơn vị:     │
│                                                                              │
│     lãi/lỗ                                                                   │
│        │              ╱                                                      │
│        │            ╱   ← Lãi KHÔNG GIỚI HẠN khi S vượt qua 105              │
│      0 ├──────────┬───────                                                   │
│        │         ╱ 105 (điểm hòa vốn = K + phí)                              │
│     −5 │────────╱     ← Lỗ TỐI ĐA ĐƯỢC KHÓA CỨNG = phí đã trả (−5)           │
│        └────────┴───────────► giá tài sản cơ sở (S)                          │
│                100 (giá thực hiện K)                                         │
│                                                                              │
│   Nếu S < 100 lúc đáo hạn: bạn XÉ BỎ VÉ, chỉ mất phí 5. Nếu S = 130:         │
│   bạn dùng vé mua ở 100 rồi bán ngay 130 → lãi ròng 30 − 5 = +25.            │
├──────────────────────────────────────────────────────────────────────────────┤
│  2. GREEKS = 5 ĐỒNG HỒ CẢM BIẾN TRÊN BẢNG LÁI QUẢN TRỊ RỦI RO                │
│                                                                              │
│   • Delta  Δ  = Đồng hồ tốc độ: giá quyền đổi bao nhiêu khi S tăng 1?        │
│                 (Call: 0 → +1; Put: −1 → 0; ngang tiền Δ_Call ≈ +0,5)        │
│   • Gamma  Γ  = Đồng hồ gia tốc / độ cong: Delta nhảy nhanh tới mức nào?     │
│                 (Đạt đỉnh khi ngang tiền & sắp đáo hạn — nguy hiểm nhất!)    │
│   • Vega   ν  = Cảm biến áp suất biến động: giá quyền đổi khi σ tăng 1%?     │
│   • Theta  Θ  = Đồng hồ cát mài mòn: giá mất bao nhiêu mỗi NGÀY trôi qua?    │
│   • Rho    ρ  = Cảm biến lãi suất: giá đổi bao nhiêu khi r tăng 1%?          │
├──────────────────────────────────────────────────────────────────────────────┤
│  3. ĐỒNG HỒ CÁT THETA = GIÁ TRỊ THỜI GIAN RƠI THEO √T                        │
│                                                                              │
│   giá trị thời gian                                                          │
│      │████████                                                               │
│      │████████▓▓▓                                                            │
│      │████████▓▓▓░░░                                                         │
│      │████████▓▓▓░░░▁▁  ← 30 ngày cuối rơi DỐC ĐỨNG nhanh gấp nhiều lần      │
│      └──────────────────► ngày còn lại tới đáo hạn (T)                       │
│      90    60    30    0                                                     │
│                                                                              │
│   Vì giá trị thời gian tỷ lệ với √T, đạo hàm theo thời gian tỷ lệ −1/(2√T):  │
│   càng gần đáo hạn, người MUA mất giá càng nhanh, người BÁN thu tiền càng lẹ │
├──────────────────────────────────────────────────────────────────────────────┤
│  4. [!] NGHỊCH LÝ QUYỀN BÁN CHÂU ÂU SÂU TRONG TIỀN: RẺ HƠN GIÁ TRỊ NỘI TẠI!  │
│                                                                              │
│    S = 50, K = 100, r = 5%/năm, T = 2 năm, σ = 15%                           │
│    • Giá trị NỘI TẠI nếu thực thi ngay hôm nay  = 100 − 50 = 50,00           │
│    • Cận dưới CHÂU ÂU = 100·e^(−0,05 × 2) − 50  = 90,48 − 50 = 40,48         │
│    • Giá Black–Scholes của Put châu Âu          = 40,49  (< 50,00!)          │
│                                                                              │
│    Vì sao không có arbitrage? Quyền châu Âu CẤM thực thi trước 2 năm!        │
│    Bạn không thể mua quyền giá 40,49 rồi bán cổ phiếu thu ngay 100 hôm nay.  │
│    Chênh lệch ~9,51 chính là GIÁ TRỊ THỰC THI SỚM của quyền chọn kiểu Mỹ.    │
└──────────────────────────────────────────────────────────────────────────────┘
```

Bốn mảnh ghép trực giác trên liên kết chặt chẽ thành một triết lý định lượng thống nhất: **quyền chọn không phải là dự đoán giá lên hay xuống thuần túy, mà là công cụ mua bán sự bất đối xứng và phương sai biến động**. Khi bạn hiểu vì sao một quyền chọn mua ngang tiền đắt hơn ở vùng biến động cao, vì sao đồng hồ cát Theta tăng tốc về cuối kỳ hạn, và vì sao tiền mặt tương lai chiết khấu làm quyền bán châu Âu sâu trong tiền rẻ hơn giá trị nội tại, mọi công thức giải tích trong phần tiếp theo sẽ trở nên hoàn toàn hiển nhiên thay vì những ký hiệu toán học khô khan.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 1. Xấp xỉ Phân phối Chuẩn Tích lũy (`norm_cdf`) & Mật độ (`normal_pdf`)

Mọi công thức trong thế giới Black–Scholes đều xoay quanh xác suất của một biến ngẫu nhiên chuẩn tắc $Z \sim \mathcal{N}(0, 1)$:

$$N(x) = \Phi(x) = \frac{1}{\sqrt{2\pi}} \int_{-\infty}^{x} e^{-t^2 / 2}\,\mathrm{d}t, \qquad n(x) = \phi(x) = \frac{1}{\sqrt{2\pi}} e^{-x^2 / 2}$$

Trong khi ngôn ngữ C/C++ cung cấp hàm `std::erf` trong `<cmath>` và Python có `math.erf` hay `scipy.stats.norm.cdf`, thư viện chuẩn `std` của Rust **không tích hợp sẵn hàm sai số `erf`** nhằm giữ phần lõi `libstd`/`libm` gọn nhẹ và tránh phụ thuộc cài đặt toán học của hệ điều hành. Vì triết lý xuyên suốt của cuốn sách là viết động cơ thuần `std` không phụ thuộc crate ngoài, `code/ch83/src/main.rs` tự cài đặt `norm_cdf(x: f64)` theo công thức xấp xỉ hữu tỷ kinh điển **Abramowitz & Stegun `26.2.17`** (*Handbook of Mathematical Functions*):

Với $x \ge 0$, đặt $k = \frac{1}{1 + p x}$ với $p = 0{,}2316419$, hàm phân phối chuẩn tích lũy được tính qua đa thức bậc năm theo $k$:

$$N(x) \approx 1 - \phi(x)\Big(a_1 k + a_2 k^2 + a_3 k^3 + a_4 k^4 + a_5 k^5\Big)$$

Trong cài đặt thực tế, chúng ta áp dụng hai kỹ thuật tính toán số quan trọng để bảo đảm độ chính xác tuyệt đối dưới $7{,}5 \times 10^{-8}$ trên toàn trục thực $\mathbb{R}$:

1. **Khai thác tính đối xứng $N(-x) = 1 - N(x)$ cho miền âm**: Xấp xỉ đa thức `26.2.17` chỉ hợp lệ cho $x \ge 0$ (nơi $k \in (0, 1]$ nên mọi lũy thừa $k^m$ không bao giờ bùng nổ). Nếu cố tình đưa thẳng $x < 0$ vào $k = 1 / (1 + p x)$, mẫu số sẽ tiệm cận `0` quanh $x \approx -4{,}317$, gây chia cho không và sai số thảm khốc! Do đó, nhánh `if x < 0.0 { return 1.0 - norm_cdf(-x); }` chuyển mọi đầu vào âm sang nửa dương rồi lấy phần bù `1.0 - ...`. Một chi tiết tinh tế cần lưu ý khi $x$ rất âm (ví dụ $x = -10$): phần `density * poly` rất nhỏ, và phép toán `1.0 - (1.0 - small)` có thể mất chữ số có nghĩa ở vùng đuôi siêu sâu, nhưng với phạm vi tài chính thông thường ($|x| \le 6$), sai số tuyệt đối luôn giữ chặt dưới $7{,}5 \times 10^{-8}$, quá đủ cho định giá chuẩn xác tới phần vạn đơn vị tiền tệ.
2. **Sơ đồ Horner (*Horner's Method*) rút gọn phép nhân và giảm sai số làm tròn**: Thay vì tính từng lũy thừa `k.powi(2)`, `k.powi(3)`, `k.powi(4)`, `k.powi(5)` rời rạc (tốn nhiều phép nhân và tăng sai số làm tròn dấu phẩy động), hàm viết lồng nhau `k * (A1 + k * (A2 + k * (A3 + k * (A4 + k * A5))))`. Sơ đồ Horner chỉ dùng đúng `5` phép nhân và `4` phép cộng, vừa tận dụng trực tiếp lệnh **FMA** (*Fused Multiply-Add*) trên CPU hiện đại (như đã phân tích ở [Chương 80](./chuong_80.md)), vừa tối ưu hóa độ ổn định số học.

Riêng hàm mật độ xác suất chuẩn tắc `normal_pdf(x)` lại hoàn toàn sơ cấp — chỉ gồm một phép bình phương, nhân `-0.5`, hàm mũ `.exp()` và chia cho $\sqrt{2\pi}$ — là hàm chẵn $\phi(-x) = \phi(x)$ đạt cực đại $\frac{1}{\sqrt{2\pi}} \approx 0{,}39894228$ tại $x = 0$. Hàm này trực tiếp nuôi hai tham số độ nhạy bậc hai và biến động là `gamma` và `vega`.

---

### 2. Công thức Black–Scholes, Ý nghĩa $d_1 / d_2$ & Tách biệt Hai Nhánh Suy biến

Giả sử thị trường cho phép giao dịch liên tục không phí giao dịch, lãi suất phi rủi ro $r$ không đổi, tài sản cơ sở không trả cổ tức và giá tuân theo chuyển động Brown hình học dưới độ đo trung hòa rủi ro $\mathbb{Q}$:

$$\mathrm{d}S_t = r S_t\,\mathrm{d}t + \sigma S_t\,\mathrm{d}W_t^{\mathbb{Q}} \implies S_T = S_0 \exp\!\left[\left(r - \frac{\sigma^2}{2}\right)T + \sigma \sqrt{T}\,Z\right], \quad Z \sim \mathcal{N}(0, 1)$$

Từ nghiệm phân phối log-chuẩn của $S_T$, lấy kỳ vọng chiết khấu của payoff đáo hạn $e^{-rT}\mathbb{E}^{\mathbb{Q}}[\max(S_T - K, 0)]$ và $e^{-rT}\mathbb{E}^{\mathbb{Q}}[\max(K - S_T, 0)]$, ta thu được bộ phương trình **Black–Scholes** cho quyền chọn mua $C$ (*Call*) và quyền chọn bán $P$ (*Put*) kiểu châu Âu:

$$C = S \cdot N(d_1) - K e^{-rT} \cdot N(d_2)$$
$$P = K e^{-rT} \cdot N(-d_2) - S \cdot N(-d_1)$$

trong đó hai đại lượng không thứ nguyên $d_1$ và $d_2$ được xác định bởi:

$$d_1 = \frac{\ln(S / K) + \left(r + \frac{1}{2}\sigma^2\right)T}{\sigma\sqrt{T}}, \qquad d_2 = d_1 - \sigma\sqrt{T} = \frac{\ln(S / K) + \left(r - \frac{1}{2}\sigma^2\right)T}{\sigma\sqrt{T}}$$

Cách đọc trực giác cực kỳ sáng rõ của hai xác suất trong công thức quyền mua:
- **$N(d_2)$** chính là **xác suất (dưới độ đo trung hòa rủi ro $\mathbb{Q}$) quyền mua kết thúc trong tiền** tại đáo hạn ($S_T > K$). Do đó vế thứ hai $-K e^{-rT} N(d_2)$ mang ý nghĩa: giá trị hiện tại của khoản tiền thực hiện $K$ bạn phải chi trả tại $T$, nhân với xác suất bạn thực sự phải trả nó.
- **$N(d_1)$** không phải là xác suất kết thúc trong tiền, mà là xác suất được gia trọng theo kích thước cổ phiếu khi quyền chọn được thực hiện (tương ứng $\mathbb{E}^{\mathbb{Q}}[S_T \mathbf{1}_{\{S_T > K\}}] / (S e^{rT})$). Vì phân phối log-chuẩn lệch phải (các kịch bản thắng lớn có $S_T$ cao hơn hẳn $K$), ta luôn có $d_1 > d_2 \implies N(d_1) > N(d_2)$. Đồng thời, $N(d_1)$ chính xác bằng **Delta của quyền mua** — số cổ phiếu cơ sở bạn phải nắm giữ ngay lúc này để danh mục phòng vệ tái tạo lại biến động tức thời của quyền chọn.

Một bẫy kỹ thuật cực kỳ nguy hiểm nằm ở mẫu số $\sigma\sqrt{T}$ của $d_1$: **cả khi đã đáo hạn ($T = 0$) lẫn khi biến động bằng không ($\sigma = 0$), mẫu số này đều bằng `0`**, tạo ra `0.0 / 0.0 = NaN` hoặc `±inf` nếu không chặn trước! Trong `code/ch83/src/main.rs`, phương thức `OptionParams::d1_d2(&self) -> Option<(f64, f64)>` trả về `None` ngay khi `self.years <= 0.0 || self.vol <= 0.0` (áp dụng chuẩn kiểu tổng đại số `Option` từ [Chương 11](./chuong_11.md)).

Tuy nhiên — và đây là chỗ nhiều lập trình viên mắc lỗi logic nghiêm trọng — **hai trường hợp `d1_d2() == None` KHÔNG cho cùng một kết quả giá!** Hãy xem `black_scholes_price` tách hai nhánh ra rạch ròi như thế nào:

1. **Nhánh 1: Đã đáo hạn (`years <= 0.0`)**: Không còn thời gian trôi thêm, bất định biến mất hoàn toàn. Giá quyền chọn đúng bằng **giá trị nội tại** (`intrinsic_value`): $\max(S - K, 0)$ cho Call và $\max(K - S, 0)$ cho Put.
2. **Nhánh 2: Còn thời gian (`years > 0.0`) nhưng biến động bằng không (`vol <= 0.0`)**: Lúc này tài sản cơ sở mất tính ngẫu nhiên, nhưng **vẫn tăng trưởng tất định ở lãi suất phi rủi ro**: $S_T = S e^{rT}$ chắc chắn 100%! Payoff lúc đáo hạn của Call là $\max(S e^{rT} - K, 0)$. Khi chiết khấu payoff chắc chắn này về hiện tại bằng nhân tử $e^{-rT}$, ta nhận được:
   $$e^{-rT}\max(S e^{rT} - K, 0) = \max(S - K e^{-rT}, 0)$$
   và tương tự cho Put là $\max(K e^{-rT} - S, 0)$. Đây chính là `european_lower_bound(kind)`, **KHÁC HOÀN TOÀN** với giá trị nội tại! Lấy ví dụ quyền mua ngang tiền ($S = K = 100$, $r = 5\%$, $T = 0{,}25\text{ năm}$, $\sigma = 0$): giá trị nội tại bằng `0,00`, nhưng nhờ $S_T = 100 e^{0,0125} \approx 101{,}2578 > 100$, giá quyền mua hôm nay phải bằng $100 - 100 e^{-0,0125} \approx 1{,}2422$! Nếu trả về `0.0` (nội tại), hàm vừa sai lệch mất `1,2422` đơn vị tiền tệ, vừa phá vỡ tính liên tục khi $\sigma \to 0^+$, vừa vi phạm ngang giá quyền chọn mua–bán!

---

### 3. Ngang giá Quyền chọn Mua–Bán (*Put-Call Parity*) & Nghịch lý Giá trị Thời gian Âm

Nếu phải chọn ra **một phương trình bất khả xâm phạm** trong toàn bộ tài chính phái sinh, đó chính là **ngang giá quyền chọn mua–bán** (*Put-Call Parity*):

$$C - P = S - K e^{-rT}$$

Khác với Black–Scholes (dựa trên hàng loạt giả định lý tưởng như $\sigma$ không đổi, không bước nhảy giá, giao dịch liên tục), phương trình ngang giá này **KHÔNG PHẢI LÀ MÔ HÌNH** — nó là một **đẳng thức không chênh lệch giá thuần túy** (*model-free no-arbitrage identity*). Chứng minh chỉ cần hai danh mục tại $t = 0$:
- **Danh mục A**: Mua `1` quyền chọn mua $C$ + gửi tiết kiệm phi rủi ro số tiền $K e^{-rT}$. Tại ngày đáo hạn $T$, số tiền mặt tăng lên thành $K$. Nếu $S_T > K$, bạn dùng $K$ để thực thi quyền mua và lấy $S_T$; nếu $S_T \le K$, bạn vứt bỏ quyền mua và giữ nguyên tiền mặt $K$. Vậy giá trị đáo hạn của danh mục A luôn bằng $\max(S_T, K)$.
- **Danh mục B**: Mua `1` quyền chọn bán $P$ + nắm giữ `1` cổ phiếu $S$. Tại đáo hạn $T$, nếu $S_T < K$, bạn thực thi quyền bán giao cổ phiếu lấy $K$; nếu $S_T \ge K$, bạn bỏ quyền bán và giữ cổ phiếu trị giá $S_T$. Vậy giá trị đáo hạn của danh mục B cũng luôn bằng $\max(S_T, K)$.

Vì hai danh mục cho dòng tiền giống hệt nhau trong **mọi kịch bản tương lai có thể tưởng tượng được** (bất kể giá đi theo phân phối log-chuẩn, nhảy vọt hay sụp đổ), giá của chúng hôm nay buộc phải bằng nhau: $C + K e^{-rT} = P + S$. Nếu hệ thức này lệch trên sàn giao dịch thực (sau khi tính phí và lãi vay), các bàn giao dịch chênh lệch giá lập tức mua danh mục rẻ, bán khống danh mục đắt và khóa cứng lợi nhuận phi rủi ro. Trong phát triển phần mềm tài chính, ngang giá mua–bán đóng vai trò **bài kiểm thử bất biến số một**: hễ hàm định giá vi phạm nó dù chỉ một phần vạn, chắc chắn code có lỗi ở khâu chiết khấu, hàm $N(x)$ hoặc xử lý trường hợp biên.

Chính từ đẳng thức $P = C - S + K e^{-rT}$ kết hợp với tính chất hiển nhiên $C \ge 0$, ta rút ra ngay cận dưới cứng của mọi quyền chọn bán châu Âu (không cổ tức):

$$P \ge \max(K e^{-rT} - S,\, 0)$$

Hãy nhìn vào vế phải $K e^{-rT} - S$ và so sánh nó với giá trị nội tại $K - S$ khi $r > 0$ và $T > 0$: vì $e^{-rT} < 1$, ta có $K e^{-rT} - S < K - S$. Khi quyền chọn bán châu Âu nằm **sâu trong tiền** ($S \ll K$), xác suất $S_T$ vượt lên trên $K$ gần như bằng không, nên giá trị bảo hiểm của quyền mua $C \approx 0$. Khi đó giá quyền bán $P$ ép sát xuống tận cận dưới $K e^{-rT} - S$, **thấp hơn hẳn giá trị nội tại $K - S$**!

Quan sát kết quả chạy thực tế từ động cơ `ch83` với bộ tham số $S = 50, K = 100, T = 2\text{ năm}, r = 5\%, \sigma = 15\%$:
- Giá trị nội tại ($K - S$): **`50,000000`**
- Cận dưới châu Âu ($K e^{-rT} - S$): **`40,483742`**
- Giá Black–Scholes của quyền bán châu Âu: **`40,494687`** (cao hơn cận dưới nhờ chút xác suất mỏng manh giá đảo chiều, nhưng vẫn thấp hơn nội tại gần `9,51` đơn vị!)
- Giá trị thời gian (`time_value = price - intrinsic`): **`-9,505313`** (SỐ ÂM!)
- Theta mỗi ngày (`greeks(&deep, OptionKind::Put).theta`): **`+0,012294 / ngày`** (SỐ DƯƠNG!)

Khoan đã — tại sao `theta` của quyền bán châu Âu sâu trong tiền lại **dương**, nghĩa là người nắm giữ quyền bán đó càng chờ tới gần đáo hạn thì giá quyền chọn càng **tăng** lên?! Bởi vì mỗi ngày trôi qua, ngày đáo hạn (ngày bạn thực sự được phép nhận `100` tiền mặt) tiến lại gần hơn một ngày, nên giá trị chiết khấu $K e^{-rT}$ tăng dần lên hướng về `100`! Đó chính là lý do hàm `time_value` trong `code/ch83/src/main.rs` **tuyệt đối không được phép chặn dưới tại `0.0`** bằng `.max(0.0)`: chặn ở `0` sẽ xóa dấu vết của chi phí cơ hội lãi suất trên quyền chọn châu Âu và che giấu toàn bộ sự khác biệt bản chất với quyền chọn Mỹ.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng khả năng nắm bắt bản chất toán học của `norm_cdf`, nhánh suy biến Black–Scholes và ngang giá quyền chọn qua ba câu hỏi sau:

1. Tại sao trong `norm_cdf(x)`, nếu bỏ nhánh `if x < 0.0 { return 1.0 - norm_cdf(-x); }` và thế thẳng $x = -5{,}0$ vào đa thức Abramowitz–Stegun `26.2.17`, kết quả sẽ bị nổ sai số nghiêm trọng?
2. Giả sử một lập trình viên hợp nhất hai nhánh `years <= 0.0` và `vol <= 0.0` trong `black_scholes_price` thành một dòng duy nhất: `None => t.intrinsic_value(kind)`. Với $S = 100, K = 100, r = 5\%, T = 0{,}25, \sigma = 0$, hàm sai này sẽ phá vỡ hai bất biến nào cùng một lúc?
3. Với quyền chọn mua (trên cổ phiếu không trả cổ tức), liệu giá trị thời gian (`time_value`) có bao giờ bị âm như quyền bán sâu trong tiền hay không? Giải thích bằng bất đẳng thức cận dưới châu Âu.

- **Phân tích**:
  1. Vì hằng số $p = 0{,}2316419$ dương nên ở miền âm, biến phụ $k = 1 / (1 + p x)$ có thể tiến về $\pm\infty$ khi $x \approx -1/p \approx -4{,}317$, và với $x = -5{,}0$ thì $k \approx -6{,}32$ mang dấu âm lớn, khiến lũy thừa bậc năm $k^5 \approx -10\,080$ lệch hoàn toàn khỏi dải xấp xỉ $(0, 1]$ mà đa thức `26.2.17` được thiết kế. Dùng tính đối xứng $N(-x) = 1 - N(x)$ đảm bảo đa thức chỉ bao giờ chạy trên $x \ge 0$ với $k \in (0, 1]$.
  2. Nó phá vỡ đồng thời **tính liên tục theo $\sigma \to 0^+$** và **ngang giá quyền chọn mua–bán**: khi $\sigma = 0$ và $T = 0{,}25$, `Call` cho kết quả sai là `0.0` thay vì `1.2422`, trong khi `Put` bằng `0.0`, khiến vế trái $C - P = 0$ lệch hẳn khỏi vế phải $S - K e^{-rT} = 1{,}2422$, tạo ra lỗ hổng chênh lệch giá giả trên mô phỏng và gãy nhảy bậc khi chuyển từ $\sigma = 10^{-6}$ sang $\sigma = 0$.
  3. **Không bao giờ!** Với quyền mua không cổ tức, cận dưới châu Âu là $\max(S - K e^{-rT}, 0)$. Vì $r \ge 0$ và $T \ge 0$ kéo theo $K e^{-rT} \le K$, ta luôn có $S - K e^{-rT} \ge S - K$, suy ra $C \ge \max(S - K e^{-rT}, 0) \ge \max(S - K, 0) = \text{intrinsic}$. Khoản hoãn chi tiền mặt $K$ tới đáo hạn thực ra có lợi cho người nắm quyền mua (giữ được tiền lãi trên $K$), nên không bao giờ tối ưu nếu thực thi sớm quyền mua không cổ tức, và quyền mua châu Âu luôn có `time_value >= 0`.
</details>

---

### 4. Giải phẫu Năm Tham số Nhạy (`Greeks`) & Tác động Quản trị Rủi ro

Định giá chỉ cho bạn biết hợp đồng đáng giá bao nhiêu tại một thời điểm đóng băng. Trong vận hành bàn giao dịch thực tế, **Greeks** mới là thứ giữ sổ sách không bị cháy khi thị trường rung lắc từng giây, bởi chúng là khai triển Taylor bậc một và bậc hai của giá quyền chọn $V(S, t, \sigma, r)$ theo từng yếu tố rủi ro:

$$\Delta V \approx \Delta \cdot \delta S + \frac{1}{2}\Gamma \cdot (\delta S)^2 + \nu_{\text{raw}} \cdot \delta\sigma + \Theta_{\text{raw}} \cdot \delta t + \rho_{\text{raw}} \cdot \delta r$$

Bảng dưới đây tổng hợp công thức giải tích chính xác và **quy ước quy đổi đơn vị thực tế** được cài đặt trong hàm `greeks(t: &OptionParams, kind: OptionKind)` của [code/ch83/src/main.rs](./code/ch83/src/main.rs):

| Tham số | Định nghĩa đạo hàm | Công thức Call | Công thức Put | Quy ước đơn vị trong `ch83` |
|---|---|---|---|---|
| **Delta** ($\Delta$) | $\frac{\partial V}{\partial S}$ | $N(d_1) \in [0, 1]$ | $N(d_1) - 1 \in [-1, 0]$ | Không thứ nguyên: đổi giá quyền khi $S$ tăng `1` đơn vị |
| **Gamma** ($\Gamma$) | $\frac{\partial^2 V}{\partial S^2}$ | $\frac{\phi(d_1)}{S \sigma \sqrt{T}}$ | $\frac{\phi(d_1)}{S \sigma \sqrt{T}}$ (bằng hệt Call!) | Mức đổi của Delta khi $S$ tăng `1` đơn vị |
| **Vega** ($\nu$) | $\frac{1}{100}\frac{\partial V}{\partial \sigma}$ | $\frac{S \phi(d_1) \sqrt{T}}{100}$ | $\frac{S \phi(d_1) \sqrt{T}}{100}$ (bằng hệt Call!) | Chia `100.0`: đổi giá quyền khi $\sigma$ tăng `1` điểm phần trăm (`0,01`) |
| **Theta** ($\Theta$) | $\frac{1}{365}\frac{\partial V}{\partial t} = -\frac{1}{365}\frac{\partial V}{\partial T}$ | $\frac{-\frac{S\phi(d_1)\sigma}{2\sqrt{T}} - r K e^{-rT} N(d_2)}{365}$ | $\frac{-\frac{S\phi(d_1)\sigma}{2\sqrt{T}} + r K e^{-rT} N(-d_2)}{365}$ | Chia `365.0`: đổi giá quyền sau **1 ngày lịch** trôi qua |
| **Rho** ($\rho$) | $\frac{1}{100}\frac{\partial V}{\partial r}$ | $\frac{K T e^{-rT} N(d_2)}{100}$ | $\frac{-K T e^{-rT} N(-d_2)}{100}$ | Chia `100.0`: đổi giá quyền khi $r$ tăng `1` điểm phần trăm (`0,01`) |

Hãy để ý ba mối quan hệ bất biến cực kỳ đẹp nảy sinh trực tiếp khi lấy đạo hàm hai vế đẳng thức ngang giá $C - P = S - K e^{-rT}$:
1. **$\Delta_{\text{Call}} - \Delta_{\text{Put}} = 1$**: Luôn luôn bằng `1` trên mọi vùng giá (từ sâu ngoài tiền tới sâu trong tiền). Về mặt đại số, vì $N(d_1) - (N(d_1) - 1) = 1$, đây là kiểm tra nhanh nhất cho bất kỳ hàm tính Delta nào.
2. **$\Gamma_{\text{Call}} = \Gamma_{\text{Put}}$ và $\nu_{\text{Call}} = \nu_{\text{Put}}$**: Vì vế phải $S - K e^{-rT}$ tuyến tính theo $S$ (đạo hàm bậc hai bằng `0`) và không chứa $\sigma$ (đạo hàm theo $\sigma$ bằng `0`), nên **quyền mua và quyền bán cùng giá thực hiện $K$ và kỳ hạn $T$ có Gamma và Vega giống hệt nhau tới từng bit!**
3. **$\Theta_{\text{Call}} - \Theta_{\text{Put}} = -\frac{r K e^{-rT}}{365}$ và $\rho_{\text{Call}} - \rho_{\text{Put}} = \frac{K T e^{-rT}}{100}$**: Quyền mua luôn mất giá theo ngày nhanh hơn quyền bán cùng kỳ hạn đúng bằng chi phí lãi vay một ngày trên giá thực hiện chiết khấu — đó là lý do Put sâu trong tiền có thể lật sang $\Theta > 0$ trong khi Call thì không.

Cũng giống như `black_scholes_price`, hàm `greeks` phải xử lý cẩn trọng **nhánh suy biến** khi `d1_d2()` trả `None` (`years <= 0.0 || vol <= 0.0`). Khi đó giá quyền chọn trở thành hàm tuyến tính từng đoạn $\max(\pm(S - K e^{-rT}), 0)$ theo $S$:
- $\Gamma = 0$ và $\nu = 0$ tuyệt đối (đường payoff gấp khúc có độ cong bằng 0 ở hai phía, không nhạy với $\sigma$).
- Nếu $S$ nằm ngoài vùng trong tiền chiết khấu (`!itm`), mọi Greek bằng `0.0`.
- Nếu `itm`, $\Delta$ là hàm bậc thang (`+1.0` cho Call, `-1.0` cho Put). Và nếu `years > 0.0` (tức $\sigma = 0$ nhưng chưa đáo hạn), phần chiết khấu $K e^{-rT}$ vẫn còn nhạy với thời gian và lãi suất, cho $\Theta = -\text{sign} \cdot r K e^{-rT} / 365$ và $\rho = \text{sign} \cdot K e^{-rT} T / 100$. Khi `years <= 0.0`, `rho` tự nhân với `0.0` thành `0.0` và nhánh `if t.years > 0.0` ép `theta = 0.0`.

Một thói quen kiểm chứng vàng của kỹ sư định lượng — được viết thành bài kiểm thử `delta_matches_the_numerical_derivative` trong `code/ch83/src/main.rs` — là đối chiếu hàm giải tích với **sai phân hữu hạn trung tâm** (*central finite difference*):

$$\Delta_{\text{numeric}} = \frac{V(S + h) - V(S - h)}{2h}$$

Dùng sai phân trung tâm thay vì sai phân tiến $\frac{V(S+h) - V(S)}{h}$ giúp triệt tiêu số hạng bậc hai của khai triển Taylor, giảm sai số xấp xỉ xuống $O(h^2)$ chỉ với hai lần gọi hàm định giá.

---

### 5. Đảo ngược Biến động Ngụ ý (`implied_volatility`), Điều kiện Biên & Nụ cười Biến động

Trên bảng điện tử của bất kỳ sàn giao dịch phái sinh nào (từ CME, CBOE tới Deribit), bạn không bao giờ nhìn thấy một cột ghi "$\sigma$ thực của thị trường". Bạn chỉ quan sát được bốn tham số hợp đồng $(S, K, T, r)$ và **giá khớp lệnh thị trường** $P_{\text{mkt}}$. **Biến động ngụ ý** (*Implied Volatility* — IV) là con số $\sigma^*$ duy nhất thỏa mãn:

$$V_{\text{BS}}(S, K, T, r, \sigma^*) = P_{\text{mkt}}$$

Do $V_{\text{BS}}$ không thể đảo ngược bằng công thức đại số sơ cấp, bài toán biến thành bài toán tìm nghiệm $f(\sigma) = V_{\text{BS}}(\sigma) - P_{\text{mkt}} = 0$. Hai thuật toán phổ biến nhất đối lập nhau về đánh đổi giữa tốc độ và độ ổn định:
- **Newton–Raphson** ($\sigma_{n+1} = \sigma_n - \frac{V_{\text{BS}}(\sigma_n) - P_{\text{mkt}}}{\mathcal{V}(\sigma_n)}$ với $\mathcal{V} = \frac{\partial V}{\partial \sigma} = 100 \cdot \nu$): Hội tụ bậc hai (chỉ mất `4–6` vòng lặp quanh vùng ngang tiền), **nhưng dễ chết yểu** khi gặp quyền chọn sâu trong/ngoài tiền hoặc kỳ hạn ngắn, nơi $\mathcal{V}(\sigma_n) \approx 0$ làm bước nhảy bắn $\sigma_{n+1}$ thành số âm hoặc $+\infty$.
- **Tìm kiếm chia đôi (*Bisection*)** trên đoạn chặn $[\sigma_{\text{lo}}, \sigma_{\text{hi}}] = [10^{-6}, 5{,}0]$: Vì hàm giá quyền chọn châu Âu luôn **tăng đơn điệu chặt theo $\sigma$** (Vega $\mathcal{V} = S \phi(d_1)\sqrt{T} > 0$ với mọi $T > 0, \sigma > 0$), nghiệm $\sigma^*$ nếu tồn tại trên đoạn chặn là **duy nhất** và phương pháp chia đôi đảm bảo hội tụ tuyến tính chắc chắn `100%` không bao giờ phân kỳ hay chia cho 0! Với `200` vòng tối đa và ngưỡng dừng `hi - lo < 1e-10`, mỗi bước cắt đôi độ dài khoảng tìm kiếm nên chỉ sau $\lceil \log_2(5 / 10^{-10}) \rceil = 36$ bước, kết quả đã hội tụ chính xác tới `10` chữ số thập phân!

Trước khi bắt đầu vòng lặp chia đôi, `implied_volatility` kiểm tra hai điều kiện ranh giới không chênh lệch giá cực kỳ tinh tế:
1. `if market_price < t.european_lower_bound(kind) - 1e-9 { return None; }` — Chú ý dùng **`european_lower_bound`** chứ **không phải `intrinsic_value`**! Nhờ sửa lỗi này, những quyền chọn bán châu Âu sâu trong tiền có giá thấp hơn nội tại vẫn tìm ra đúng $\sigma^*$ thay vì bị từ chối oan, trong khi mọi giá phi lý thấp hơn cận dưới châu Âu (lỗi feed dữ liệu hoặc cơ hội arbitrage) đều bị chặn sạch bằng `None`.
2. `if t.years <= 0.0 || market_price > price_at(5.0) { return None; }` — Quyền đã đáo hạn không mang thông tin về $\sigma$ tương lai, và giá vượt quá mức ứng với biến động `500%/năm` (`hi = 5.0`) nằm ngoài phạm vi tìm kiếm hữu hạn của bộ giải.

Ở đây xuất hiện một bài học sâu sắc về **tính ổn định ngược (*ill-conditioning*)**: khi một quyền chọn nằm rất sâu trong tiền (chẳng hạn $S = 500, K = 100$), giá trị của nó gần như hoàn toàn là $S - K e^{-rT}$, còn độ nhạy Vega chỉ còn $\approx 10^{-25}$ (nhỏ hơn hàng trăm đến hàng triệu lần so với vùng ngang tiền!). Khi $P_{\text{mkt}}$ thay đổi theo biến động $\sigma$ ít hơn cả độ phân giải dấu phẩy động IEEE 754 `f64` (~$10^{-15}$), **một dải dài vô số giá trị $\sigma$ khác nhau đều cho cùng một giá trị `f64` giống hệt nhau**. Lúc này việc đòi khôi phục chính xác $\sigma_{\text{found}} \approx \sigma_{\text{true}}$ là bất khả thi về mặt số học. Chính vì thế, `ch83` chia việc kiểm chứng `implied_volatility` thành hai bất biến tách biệt:
- **Bất biến tái định giá (*Repricing invariant*)**: Khẳng định $\lvert V_{\text{BS}}(\sigma_{\text{found}}) - P_{\text{mkt}} \rvert < 10^{-8}$ trên **mọi** trạng thái tiền tệ (ITM, ATM, OTM).
- **Bất biến khôi phục tham số (*Parameter recovery*)**: Chỉ khẳng định $\lvert \sigma_{\text{found}} - \sigma_{\text{true}} \rvert < 10^{-5}$ ở **vùng gần giá thực hiện** nơi Vega đủ lớn để phép nghịch đảo có điều kiện số tốt.

Khi áp dụng `implied_volatility` lên chuỗi báo giá thật của toàn bộ bảng quyền chọn cùng kỳ hạn $T$ nhưng khác giá thực hiện $K$, bạn sẽ không thu được một đường thẳng nằm ngang như Black–Scholes kỳ vọng. Thay vào đó là một đường cong: **nghiêng giảm dần theo $K$** trên thị trường cổ phiếu (gọi là *volatility skew* — Put ngoài tiền đắt hơn Call ngoài tiền để phòng hộ sụp đổ) hoặc **uốn hình chữ U** trên thị trường ngoại hối và tiền mã hóa (gọi là **nụ cười biến động** — *volatility smile*, nơi cả hai đuôi đều có xác suất nhảy vọt cao hơn phân phối chuẩn). Nói cách khác, biến động ngụ ý trở thành "ngôn ngữ niêm yết chuẩn hóa" cho phép trader so sánh trực tiếp độ đắt rẻ giữa các hợp đồng khác giá thực hiện và khác ngày đáo hạn, biến những sai lệch của giả định Black–Scholes thành một đại lượng đo lường trực quan.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm tra khả năng phân tích cấu trúc đại số của Greeks và điều kiện hội tụ của `implied_volatility`:

1. Tại sao hai quyền chọn châu Âu (một Call, một Put) có cùng $S, K, T, r, \sigma$ lại có `gamma` và `vega` **bằng nhau tuyệt đối**, nhưng `theta` của chúng lại **khác nhau**?
2. Nếu một người thay thế thuật toán chia đôi trong `implied_volatility` bằng Newton–Raphson thuần túy xuất phát từ $\sigma_0 = 0{,}20$ cho một quyền chọn Call rất sâu ngoài tiền ($S = 50, K = 150, T = 0{,}1$), chuyện gì sẽ xảy ra ở bước lặp đầu tiên?
3. Giả sử bạn nhận được báo giá thị trường $P_{\text{mkt}} = 41{,}00$ cho một quyền chọn Put châu Âu với $S = 50, K = 100, T = 2{,}0, r = 0{,}05$. Tại sao hàm kiểm tra `market_price >= intrinsic_value` lại trả về `None` sai lầm, còn `european_lower_bound` lại giải được IV hợp lệ?

- **Phân tích**:
  1. Từ đẳng thức ngang giá $C - P = S - K e^{-rT}$, lấy đạo hàm bậc hai theo $S$ làm vế phải triệt tiêu hoàn toàn ($\frac{\partial^2}{\partial S^2}(S - K e^{-rT}) = 0 \implies \Gamma_C = \Gamma_P$), và lấy đạo hàm theo $\sigma$ cũng làm vế phải bằng không ($\frac{\partial}{\partial \sigma}(S - K e^{-rT}) = 0 \implies \nu_C = \nu_P$). Ngược lại, khi lấy đạo hàm theo thời gian trôi $t = -T$, số hạng $-K e^{-rT}$ tạo ra đạo hàm khác không là $-r K e^{-rT}$! Vì thế $\Theta_C - \Theta_P = -r K e^{-rT} / 365$, dẫn tới Call và Put có tốc độ mất giá theo thời gian khác nhau mỗi khi $r \neq 0$.
  2. Tại $S = 50, K = 150, T = 0{,}1$ và $\sigma_0 = 0{,}20$, tham số $d_1 \approx \frac{\ln(1/3) + 0{,}007}{0{,}063} \approx -17{,}3$, khiến mật độ chuẩn tắc $\phi(d_1) \propto e^{-150} \approx 0$ (làm tròn thành `0.0` trong `f64`!). Kết quả là `vega` tại $\sigma_0$ bằng **`0.0` tuyệt đối**, nên phép chia Newton `(price(0.2) - target) / vega` chia cho `0.0` sinh ngay `NaN` hoặc `±inf` ngay ở vòng lặp đầu tiên! Trong khi đó, phép chia đôi vẫn bình tĩnh thu hẹp khoảng $[10^{-6}, 5{,}0]$ mà không hề chạm vào đạo hàm.
  3. Với bộ tham số trên, giá trị nội tại là $100 - 50 = 50{,}00$, còn cận dưới châu Âu là $100 e^{-0{,}1} - 50 \approx 40{,}4837$. Mức giá thị trường `41,00` nằm gọn trên cận dưới không chênh lệch giá (`41,00 > 40,4837`) và hoàn toàn hợp lệ về mặt kinh tế (tương ứng $\sigma^* \approx 24{,}9\%$). Hàm kiểm tra sai dựa theo `intrinsic_value = 50,00` sẽ tưởng `41,00 < 50,00` là dữ liệu hỏng và trả `None` oan uổng!
</details>

---

### 6. Tổ hợp Chiến lược Quyền chọn (`Leg`, `OptionStrategy`) & Bẫy Điểm Hòa vốn `f64`

Sức mạnh thực sự của quyền chọn không nằm ở việc mua đứt hay bán đứt một hợp đồng đơn lẻ, mà ở khả năng **lắp ghép nhiều chân (*multi-leg*) thành những hàm lãi/lỗ tùy chỉnh theo đúng quan điểm về hướng giá, biên độ và biến động**. Crate `ch83` mô hình hóa nguyên lý đại số này bằng hai kiểu dữ liệu thuần khiết:
- `Leg { kind: LegKind, quantity: f64, strike: f64, premium: f64 }`: biểu diễn một vị thế thành phần, trong đó `quantity > 0` là mua (**vị thế trường** — *long*), `quantity < 0` là bán (**vị thế đoản** — *short*). Lãi/lỗ tại giá đáo hạn $S_T$ chỉ là phép cộng tuyến tính `self.quantity * (terminal_value - self.premium)`. Nhờ thiết kế này, việc hỗ trợ tài sản cơ sở (`LegKind::Underlying`, với `terminal_value = S_T` và `premium = cost_basis`) tự nhiên khớp vào đúng một cấu trúc `Leg` duy nhất — giúp biểu diễn chiến lược lai giữa cổ phiếu và quyền chọn như `covered_call` mà không cần thêm trường đặc biệt.
- `OptionStrategy { name: String, legs: Vec<Leg> }`: tính tổng `pnl(s)` bằng `.iter().map(|c| c.pnl(s)).sum()`, chi phí ban đầu `initial_cost()` (dương là ròng phải chi tiền — *net debit*, âm là ròng thu tiền trước — *net credit*), và tìm cực đại/cực tiểu cũng như các **điểm hòa vốn** (*breakeven points*).

Năm chiến lược kinh điển trong `ch83` minh họa đủ bốn góc phần tư của giao dịch quyền chọn:

| Chiến lược | Cấu trúc các chân (`Leg`) | Chi phí đầu (`initial_cost`) | Lãi tối đa / Lỗ tối đa | Kỳ vọng thị trường cốt lõi |
|---|---|---|---|---|
| **Straddle** (`straddle`) | `+1 Call(K)` + `+1 Put(K)` | Trả phí ròng (`> 0`) | Lãi vô hạn / Lỗ tối đa = tổng phí | Giá biến động **rất mạnh** theo bất kỳ hướng nào |
| **Strangle** (`strangle`) | `+1 Call(K_high)` + `+1 Put(K_low)` | Rẻ hơn Straddle | Lãi vô hạn / Lỗ tối đa nhỏ hơn | Giá cần biến động **rộng hơn** để hòa vốn, đổi lại lỗ ít nếu đi ngang |
| **Bull Call Spread** (`bull_call_spread`) | `+1 Call(K_low)` + `-1 Call(K_high)` | Trả phí ròng chênh lệch | Cả lãi lẫn lỗ **đều có trần** | Giá **tăng vừa phải** tới $K_{\text{high}}$ |
| **Covered Call** (`covered_call`) | `+1 Underlying` + `-1 Call(K)` | Giá vốn trừ phí thu | Lãi trần tại $(K - S_0) + P$ / Lỗ gần hết vốn khi sập | Nắm cổ phiếu dài hạn, hy sinh phần tăng vọt để thu thêm phí |
| **Iron Condor** (`iron_condor`) | `+1 Put(K_1)` `-1 Put(K_2)` `-1 Call(K_3)` `+1 Call(K_4)` | Thu tiền ròng (`< 0`) | Lãi tối đa = phí ròng / Lỗ có trần ở hai cánh bảo hiểm | Giá **nằm yên** trong dải $[K_2, K_3]$ tới đáo hạn |

Một điểm cực kỳ đáng giá về mặt kỹ nghệ phần mềm số học nằm trong hàm quét điểm hòa vốn `OptionStrategy::breakeven(from, to, step)`. Nếu viết ngây thơ vòng lặp `s += step` và kiểm tra điều kiện `prev.signum() != curr.signum() && prev.abs() > 1e-9` như thường thấy trong các bản phác thảo ban đầu, **một bẫy `f64` âm thầm sẽ nuốt chửng toàn bộ các điểm hòa vốn đúng khi lưới quét bước qua gần nghiệm!**

Cụ thể, xét `straddle(100.0, 4.0, 3.0)` (có hai điểm hòa vốn đúng tại `93.0` và `107.0`) quét từ `50.0` tới `150.0` với `step = 0.1`:
- Ở bước `i = 430`, `s` cộng dồn `0.1` ra `92.99999999999855`, cho `pnl = +1.45e-12`.
- Từ bước `429` (`pnl = +0.1`) sang `430` (`pnl = +1.45e-12`), dấu không đổi (cùng `+`).
- Từ bước `430` sang `431` (`pnl = -0.1`), dấu có đổi (`+` sang `-`), nhưng vì `prev.abs() = 1.45e-12 <= 1e-9`, điều kiện `&& prev.abs() > 1e-9` trả về **`false`** — bỏ sót luôn nghiệm `93.0`! Điều tương tự lặp lại tại `107.0`, khiến hàm trả về vector rỗng `[]`!

Cách khắc phục chuẩn mực trong `code/ch83/src/main.rs` giải quyết dứt điểm cả hai nguyên nhân: (1) tính trực tiếp `let s = (from + i as f64 * step).min(to);` để loại bỏ trôi sai số cộng dồn của `0.1` trong hệ nhị phân, (2) tách rạch ròi hai trường hợp: nếu `curr.abs() <= 1e-9 && prev.abs() > 1e-9` thì ghi nhận ngay nghiệm chạm 0 tại `s` (tránh lặp nghiệm trên đoạn phẳng bằng 0 như chiến lược rỗng), còn nếu `prev * curr < 0.0` (đổi dấu chặt qua khoảng bước) thì nội suy tuyến tính `prev_s + (s - prev_s) * prev.abs() / (prev.abs() + curr.abs())` — cho độ chính xác tuyệt đối trên mọi hàm payoff tuyến tính từng đoạn!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về cấu trúc đại số chiến lược và bẫy số học điểm hòa vốn:

1. Dựa vào ngang giá quyền chọn mua–bán, chiến lược `covered_call` (nắm giữ `1` cổ phiếu + bán `1` quyền Call cùng giá thực hiện $K$) có hình dạng đồ thị lãi/lỗ tương đương với vị thế quyền chọn đơn lẻ nào?
2. Tại sao `iron_condor(95.0, 90.0, 105.0, 110.0, [1.0, 2.5, 2.5, 1.0])` lại có `initial_cost() = -3.0` (số âm), và khoản tiền `3.0` đó đóng vai trò gì trên đồ thị lãi/lỗ của chiến lược?
3. Trong hàm `breakeven`, tại sao chúng ta vẫn giữ vế điều kiện `prev.abs() > 1e-9` trong nhánh `if curr.abs() <= 1e-9 && prev.abs() > 1e-9` thay vì chỉ viết `if curr.abs() <= 1e-9`?

- **Phân tích**:
  1. Theo ngang giá, $S - C = K e^{-rT} - P$. Về mặt hình dạng payoff tại đáo hạn (bỏ qua chênh lệch nhỏ về lãi suất chiết khấu), nắm cổ phiếu cộng bán Call cho payoff $\min(S_T, K) = K - \max(K - S_T, 0)$ — **giống hệt việc bán khống một quyền Put có bảo đảm bằng tiền mặt** (*cash-secured short put*) tại cùng giá thực hiện $K$! Cả hai đều có lãi tối đa có trần và gánh gần như toàn bộ rủi ro giảm giá nếu cổ phiếu sập mạnh.
  2. Trong `OptionStrategy`, quy ước `quantity > 0` là mua (chi tiền) và `quantity < 0` là bán (nhận tiền). Ở Iron Condor, hai chân bán ở giữa thu về `2.5 + 2.5 = 5.0`, còn hai chân mua bảo hiểm ở hai cánh chỉ tốn `1.0 + 1.0 = 2.0`, nên `initial_cost = 2.0 - 5.0 = -3.0` nghĩa là bạn **thu ròng ngay `3.0` tiền mặt khi mở lệnh** (*net credit*). Khi giá đáo hạn nằm yên giữa `95` và `105`, cả bốn quyền chọn đều hết hạn vô giá trị và khoản `3.0` thu trước đó chính là **lãi tối đa** của chiến lược.
  3. Nếu chỉ viết `if curr.abs() <= 1e-9`, bất kỳ đoạn thẳng nằm ngang nào trùng với trục `0.0` (chẳng hạn một chiến lược rỗng không có chân nào, hoặc phần ngoài tiền của một quyền chọn có `premium = 0.0`) sẽ đẩy **mọi điểm lưới `s`** dọc theo vùng phẳng đó vào danh sách kết quả, tạo ra hàng trăm điểm hòa vốn giả! Yêu cầu `prev.abs() > 1e-9` bảo đảm chỉ điểm **đầu tiên** chạm tới trục hoành từ một vùng lãi/lỗ khác không mới được ghi nhận.
</details>

---

### 7. Sơ đồ Bộ nhớ & Dấu vết Thực thi (*Aquascope Layout* & *Bisection Execution Trace*)

Nhìn từ góc độ thiết kế hệ thống Rust 2024, các kiểu dữ liệu trong `code/ch83/src/main.rs` phân tách thành hai vùng bộ nhớ hoàn toàn khác biệt: toàn bộ lõi toán học định giá (`OptionParams`, `OptionKind`, `Greeks`, `LegKind`, `Leg`) là các kiểu giá trị `Copy` nằm trọn trên **Stack** với chi phí sao chép cố định cực nhỏ và **0 lần cấp phát Heap**, trong khi tầng biểu diễn chiến lược động (`OptionStrategy`) quản lý hai bộ đệm cấp phát động trên **Heap** (`String` cho tên chiến lược và `Vec<Leg>` cho danh sách chân có độ dài tùy biến).

Hãy theo dõi sơ đồ dấu vết quyền truy cập **Aquascope** (`R = Read`, `W = Write`, `O = Own`) kết hợp bản đồ bố cục bộ nhớ 64-bit (`usize = 8` byte) thực tế đo được từ `size_of::<T>()` trong Rust 2024:

```text
MÃ NGUỒN RUST (code/ch83/src/main.rs)                QUYỀN AQUASCOPE          BỐ CỤC STACK & HEAP 64-BIT
────────────────────────────────────────────────────┼────────────────────────┼──────────────────────────────
// PHẦN A: LÕI ĐỊNH GIÁ (`Copy`, 0 Heap Allocation)
1. let t = OptionParams { spot: 100.0, strike: 100.0, t: [R - O]             STACK: 40 byte liền mạch
     years: 0.25, rate: 0.05, vol: 0.20 };           │                        { spot:8B, strike:8B, years:8B,
                                                     │                          rate:8B, vol:8B } (align 8)
2. let c = black_scholes_price(&t, OptionKind::Call);│ t: [R] (mượn bởi &t)   OptionKind = 1 byte (Copy)
   // &t là tham chiếu bất biến: không copy 40B,     │ c: [R - O]             c = 8 byte (f64)
   // nhiều hàm có thể đọc &t đồng thời!             │                        (t khôi phục [R - O] sau gọi)
3. let x = OptionParams { vol: 0.35, ..t };          │ t: [R - O] (vẫn giữ!)  STACK: x = 40 byte bản sao mới
   // Struct Update Syntax chỉ sao chép bit 40 byte  │ x: [R - O]             vol ghi 0.35, 4 trường còn lại
   // trên thanh ghi/Stack — t không hề bị Move!     │                        chép từ t — t vẫn dùng bình thường!

// PHẦN B: TỔ HỢP CHIẾN LƯỢC (Sở hữu Heap, KHÔNG `Copy`)
4. let s0 = straddle(100.0, 4.0, 3.0);               │ s0: [R - O]            STACK s0: 48 byte
                                                     │                        ├─ name: String {ptr,len,cap} (24B)
                                                     │                        └─ legs: Vec<Leg> {ptr,len,cap} (24B)
                                                     │                        HEAP:  buffer chữ UTF-8 + [Leg; 2] (64B)
                                                     │                        (Mỗi `Leg`: 1B LegKind + 7B pad + 24B = 32B)
5. let strategies = vec![s0, strangle(...)];         │ s0: [— — —] (MOVED!)   STACK strategies: 24B {ptr,len,cap}
   // s0 mất quyền [R, O] vì `OptionStrategy` không  │ strategies: [R - O]    HEAP: buffer chứa các `OptionStrategy`
   // cài `Copy`: con trỏ Heap chuyển chủ vào Vec.   │                        (48B mỗi phần tử nối đuôi nhau)
6. for c in &strategies {                            │ strategies: [R]        c: &OptionStrategy (8B con trỏ mượn)
       let _p = c.pnl(110.0);                        │ c: [R]                 Chỉ đọc qua con trỏ, 0 clone Heap!
   }                                                 │                        (Kết thúc vòng lặp → trả quyền O)
7. } // Kết thúc main() → Drop theo LIFO             │ strategies: [Drop]     Giải phóng buf legs, name từng phần tử,
                                                     │                        rồi giải phóng buffer chính của Vec!
```

Sơ đồ trên cắt nghĩa ngay lý do hiệu năng của động cơ định giá `ch83`: trong vòng lặp chia đôi `200` bước của `implied_volatility`, biểu thức `black_scholes_price(&OptionParams { vol: mid, ..*t }, kind)` chỉ cập nhật một trường `f64` trong bản sao `40` byte nằm gọn trong một dòng cache L1 (`64` byte) của CPU và truyền địa chỉ `&OptionParams` qua thanh ghi, không hề chạm tới bộ cấp phát Heap hay trình dọn rác nào.

Tiếp theo, hãy quan sát **dấu vết thực thi** của hàm `implied_volatility` chạy thuật toán chia đôi trên quyền chọn mua ngang tiền $S = 100, K = 100, T = 0{,}25, r = 5\%$ với giá thị trường mục tiêu $P_{\text{mkt}} = 4{,}614990$ (tương ứng $\sigma_{\text{true}} = 20{,}00\%$) so sánh trực tiếp với trường hợp đầu vào vi phạm cận dưới châu Âu:

```text
DẤU VẾT THỰC THI `implied_volatility(&t, OptionKind::Call, market_price)`
───────────────────────────────────────────────────────────────────────────────────────────────
[TRƯỜNG HỢP A] Tham số ngang tiền: S=100, K=100, T=0.25, r=0.05, market_price = 4.614990
  ├─ Kiểm tra ranh giới dưới: lower_bound = max(100 - 100·e^(-0.0125), 0) = 1.242220
  │    → 4.614990 >= 1.242220 - 1e-9  (ĐẠT)  |  years = 0.25 > 0.0 (ĐẠT)
  ├─ Kiểm tra ranh giới trên: price_at(hi = 5.0) ≈ 74.08 > 4.614990 (ĐẠT)
  ├─ Khởi tạo khoảng chia đôi: lo = 0.000001, hi = 5.000000
  │
  │  Bước  1: mid = 2.500001  →  BS(mid) = 47.135365 >= 4.614990  ⇒  thu hẹp hi = 2.500001
  │  Bước  2: mid = 1.250001  →  BS(mid) = 25.007392 >= 4.614990  ⇒  thu hẹp hi = 1.250001
  │  Bước  3: mid = 0.625001  →  BS(mid) = 12.970204 >= 4.614990  ⇒  thu hẹp hi = 0.625001
  │  Bước  4: mid = 0.312501  →  BS(mid) =  6.829342 >= 4.614990  ⇒  thu hẹp hi = 0.312501
  │  Bước  5: mid = 0.156251  →  BS(mid) =  3.757244 <  4.614990  ⇒  nâng   lo = 0.156251
  │  Bước  6: mid = 0.234376  →  BS(mid) =  5.290893 >= 4.614990  ⇒  thu hẹp hi = 0.234376
  │  Bước  7: mid = 0.195313  →  BS(mid) =  4.522942 <  4.614990  ⇒  nâng   lo = 0.195313
  │  ...
  │  Bước 12: mid = 0.198976  →  BS(mid) =  4.594867 <  4.614990  ⇒  lo=0.198976, hi=0.200196
  │  ...
  │  Bước 36: hi - lo = 7.28e-11 < 1e-10 → THOÁT SỚM!
  └─ Kết quả trả về: Some(0.2000000000)  (khớp chính xác 20,00%!)

[TRƯỜNG HỢP B] Put sâu trong tiền: S=50, K=100, T=2.0, r=0.05
  ├─ Kiểm tra ranh giới dưới: european_lower_bound = 40.483742  (KHÔNG dùng intrinsic = 50.00!)
  ├─ Nếu market_price = 40.494687 (< 50.00, > 40.483742): vượt qua rào chắn → giải ra IV ≈ 15,00%
  └─ Nếu market_price = 39.000000 (< 40.483742): vi phạm cận dưới arbitrage → trả ngay `None`!
```

---

### 8. Bảng Đối chiếu Liên Ngôn Ngữ (`C / C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực `Effective Rust`

Khi triển khai hệ thống định giá quyền chọn từ môi trường nghiên cứu sang máy chủ báo giá tạo lập thị trường thời gian thực, bốn hệ sinh thái ngôn ngữ công nghiệp xử lý bài toán số học và quản lý bộ nhớ theo những triết lý khác hẳn nhau:

| Tiêu chí kỹ thuật | `C / C++` (`QuantLib` / C++20) | `Python` (`SciPy` / `py_vollib` / `OpenAlgo`) | `Go` (Dịch vụ định giá API) | `Rust 2024` (`ch83` — thuần `std`) |
|---|---|---|---|---|
| **Hàm phân phối chuẩn `N(x)`** | Có sẵn `std::erfc(-x / std::sqrt(2.0)) / 2.0` trong `<cmath>`, nhưng phụ thuộc triển khai `libm` của từng hệ điều hành. | Phụ thuộc C-extension nặng (`scipy.special.ndtr` hoặc `math.erf`), khó đóng gói siêu nhẹ không phụ thuộc. | Có sẵn `math.Erfc` trong thư viện chuẩn, giúp tính `normCdf` bằng một dòng. | Không có `erf` trong `std`; tự cài Abramowitz–Stegun `26.2.17` thuần `f64` (< 15 dòng, sai số $< 7{,}5\times 10^{-8}$), khớp bit giữa mọi OS và `wasm32`. |
| **Biểu diễn trạng thái suy biến** | Thường trả thẳng `NaN` âm thầm khi $T = 0$ hoặc $\sigma = 0$, hoặc trả mã lỗi `double` đặc biệt như `-1.0` dễ gây nhầm giá thật. | Ném ngoại lệ `ValueError` hoặc trả `float('nan')` làm lan truyền `NaN` âm thầm khắp bảng Greeks của danh mục. | Phải trả cặp `(float64, error)` hoặc `(float64, bool)`, caller dễ bỏ sót kiểm tra cờ `ok`. | Kiểu tổng đại số `Option<(f64, f64)>` (`d1_d2`) và `Option<f64>` (`implied_volatility`) **ép buộc tại thời điểm biên dịch** mọi nhánh suy biến phải được xử lý tường minh. |
| **Chi phí cấp phát bộ nhớ vòng lặp** | Vượt trội nếu giữ `struct` thuần trên stack, nhưng chiến lược đa chân động dùng `std::vector` dễ vướng con trỏ treo hoặc lỗi vòng đời. | Mỗi `OptionParams` hay `Leg` là một đối tượng heap đắt đỏ; vòng lặp tính IV cho 100.000 hợp đồng chậm gấp 50–100 lần nếu không vector hóa qua NumPy. | Các `struct` nhỏ thường nằm stack nhưng truyền qua interface hoặc closure dễ bị thoát lên heap (*escape analysis*), kích hoạt bộ dọn rác GC. | `OptionParams` (`40 B`) và `Greeks` (`40 B`) mang `Copy` nằm trọn trong cache L1, `0` cấp phát heap, `0` GC pause, tốc độ ngang C++ cùng `#![forbid(unsafe_code)]`. |
| **Tái cấu trúc & Khớp số học** | Tái sử dụng công thức dễ nhầm lẫn tham chiếu/con trỏ thô và UB khi ép kiểu số. | Khó bắt lỗi truyền nhầm đơn vị (`days` dạng `int` vs `years` dạng `float`) trước lúc chạy. | Thiếu kiểu tổng đại số `enum LegKind` khép kín; dễ sót nhánh `switch`. | Hệ thống kiểu tĩnh chặt (`OptionKind`, `LegKind`), vét cạn `match` và bộ kiểm thử bất biến tích hợp sẵn ngay trong `#[cfg(test)]`. |
| **Triển khai Web / Đa mục tiêu** | Cần biên dịch chéo CMake phức tạp với Emscripten nếu muốn chạy trực tiếp trong trình duyệt. | Cần Pyodide nặng hàng chục MB để chạy phía client. | Nhị phân WebAssembly mang theo runtime GC dung lượng hàng MB. | Biên dịch thẳng sang máy chủ Linux/macOS/Windows lẫn `wasm32-wasip1` chỉ vài chục KB, chia sẻ nguyên vẹn mã nguồn với bộ mô phỏng web. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Chặn hàm `time_value` ở `0.0` hoặc dùng `intrinsic_value` làm cận dưới cho `implied_volatility`**:
   - ❌ **Đối mẫu**: Viết `(black_scholes_price(t, kind) - t.intrinsic_value(kind)).max(0.0)` hoặc kiểm tra `if market_price < t.intrinsic_value(kind) { return None; }` — che giấu hoàn toàn giá trị thời gian âm của quyền bán châu Âu sâu trong tiền khi $r > 0$ và từ chối sai các báo giá hợp lệ.
   - ✅ **Chuẩn mực**: Tách rạch ròi `intrinsic_value` (đã đáo hạn / thực thi ngay kiểu Mỹ) khỏi `european_lower_bound` ($\max(\pm(S - K e^{-rT}), 0)$), giữ nguyên dấu âm hợp lệ trong `time_value` và kiểm tra biên `implied_volatility` theo `european_lower_bound`.
2. **Gộp chung trường hợp suy biến `years == 0.0` với `vol == 0.0` thành `intrinsic_value`**:
   - ❌ **Đối mẫu**: Khi `d1_d2()` trả `None`, bỏ qua kiểm tra `years > 0.0` và trả ngay `intrinsic_value` — làm mất toàn bộ chiết khấu lãi suất $S - K e^{-rT}$ trên hợp đồng kỳ hạn tất định $\sigma = 0$, phá hỏng ngang giá mua–bán và tính liên tục khi $\sigma \to 0^+$.
   - ✅ **Chuẩn mực**: Dùng guard `None if t.years <= 0.0 => t.intrinsic_value(kind)` trước, còn `None` (khi `years > 0.0 && vol <= 0.0`) trả `t.european_lower_bound(kind)` và tính đúng đạo hàm `theta` / `rho` chiết khấu trong `greeks`.
3. **Dùng Newton–Raphson không rào chắn để tìm biến động ngụ ý trên toàn chuỗi giá thực hiện**:
   - ❌ **Đối mẫu**: Áp dụng vòng lặp `sigma -= (price - target) / vega` đơn thuần mà không kiểm tra `vega.abs() < eps` hoặc không đặt khung kẹp chia đôi — sẽ sinh `NaN`/`inf` ngay lập tức khi định giá các hợp đồng sâu ngoài tiền hoặc gần đáo hạn có Vega tiến về 0.
   - ✅ **Chuẩn mực**: Dùng chia đôi (*bisection*) trên hàm đơn điệu tăng theo $\sigma$ (hoặc dùng kết hợp Newton có rào chắn rơi về chia đôi khi bước nhảy vượt khung `[lo, hi]`), đồng thời phân biệt rành mạch bài kiểm thử tái định giá với bài kiểm thử khôi phục $\sigma$ gần giá thực hiện.
4. **Truyền `OptionStrategy` theo giá trị hoặc bỏ qua quy ước đơn vị `Greeks` giữa các hàm**:
   - ❌ **Đối mẫu**: Viết hàm đọc `fn summary(s: OptionStrategy)` làm chuyển quyền sở hữu (`Move`) không cần thiết (buộc caller phải `.clone()` tốn kém bộ nhớ Heap), hoặc trả `vega` và `theta` theo đơn vị thô (`1.0` biến động / `1.0` năm) rồi cộng thẳng với báo cáo ngày khiến sai lệch gấp `100` đến `365` lần.
   - ✅ **Chuẩn mực**: Truyền `&OptionParams` và `&OptionStrategy` cho các phép tính thuần đọc; dùng Struct Update Syntax `&OptionParams { vol: v, ..*t }` trên kiểu `Copy` 40-byte không cấp phát Heap; và ghi chú rõ ràng đơn vị quy đổi (`/ 100.0` cho điểm phần trăm, `/ 365.0` cho ngày lịch) ngay trong doc comment của `struct Greeks`.
5. **Quét điểm hòa vốn bằng biến cộng dồn `s += step` và bỏ qua nút chạm sát trục `0.0`**:
   - ❌ **Đối mẫu**: Cộng dồn `s += 0.1` trong vòng lặp `while` và chỉ kiểm tra `prev.signum() != curr.signum() && prev.abs() > 1e-9` — khiến trôi sai số nhị phân cộng với trường hợp chạm sát `0.0` làm hàm `breakeven` bỏ sót nghiệm đúng (`93.0` và `107.0` của `straddle`) và trả về `[]`.
   - ✅ **Chuẩn mực**: Tính tọa độ lưới trực tiếp `from + i as f64 * step`, bắt riêng cả trường hợp bước lưới chạm trúng gốc `curr.abs() <= 1e-9 && prev.abs() > 1e-9` lẫn trường hợp đổi dấu chặt `prev * curr < 0.0` kèm nội suy tuyến tính để tìm chính xác nghiệm của mọi hàm payoff từng đoạn.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ toàn bộ hơn một nghìn dòng mã nguồn thô thành một khối dài khó tiêu hóa, năm thí nghiệm độc lập dưới đây bóc tách từng tầng của động cơ định giá quyền chọn thành những chương trình Rust 2024 thuần `std` súc tích. Bạn có thể biên dịch và chạy trực tiếp từng thí nghiệm để quan sát từng cơ chế toán học trước khi xem bản đồ kiến trúc đầy đủ của crate [code/ch83/src/main.rs](./code/ch83/src/main.rs).

### Thí nghiệm 1: Hàm Phân phối Chuẩn Tích lũy `norm_cdf` & Kiểm chứng Đối xứng / Đơn điệu

Thí nghiệm mở đầu cài đặt lại công thức xấp xỉ Abramowitz–Stegun `26.2.17` cùng mật độ `normal_pdf`, đối chứng bốn mốc phân vị kinh điển ($0$, $\pm 1$, $1{,}96$) và quét toàn dải $[-5, 5]$ để xác minh tính chất đối xứng $N(x) + N(-x) = 1$ lẫn tính tăng đơn điệu.

```rust
pub fn normal_pdf(x: f64) -> f64 {
    (-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

pub fn norm_cdf(x: f64) -> f64 {
    const A1: f64 = 0.319381530;
    const A2: f64 = -0.356563782;
    const A3: f64 = 1.781477937;
    const A4: f64 = -1.821255978;
    const A5: f64 = 1.330274429;
    const P: f64 = 0.2316419;

    if x < 0.0 {
        return 1.0 - norm_cdf(-x);
    }
    let k = 1.0 / (1.0 + P * x);
    let poly = k * (A1 + k * (A2 + k * (A3 + k * (A4 + k * A5))));
    1.0 - normal_pdf(x) * poly
}

fn main() {
    for (x, expected) in [(0.0, 0.5000), (1.0, 0.8413), (1.96, 0.9750), (-1.0, 0.1587)] {
        let got = norm_cdf(x);
        assert!((got - expected).abs() < 1e-4);
        println!("N({x:>5.2}) = {got:.6} (mốc {expected:.4}) | n({x:>5.2}) = {:.6}", normal_pdf(x));
    }

    let mut prev = 0.0;
    for step in -50..=50 {
        let x = step as f64 * 0.1;
        let v = norm_cdf(x);
        assert!(v >= prev - 1e-12 && (v + norm_cdf(-x) - 1.0).abs() < 1e-7);
        prev = v;
    }
    println!("Thí nghiệm 1 OK: N(x) đối xứng và đơn điệu trên toàn miền [-5, 5].");
}
```

### Thí nghiệm 2: Black–Scholes, Ngang giá Mua–Bán & Nghịch lý Giá trị Thời gian Âm

Thí nghiệm thứ hai trình diễn toàn bộ `OptionParams`, phân biệt rành ròi nhánh $T = 0$ với nhánh $\sigma = 0$ khi còn thời gian, kiểm chứng ngang giá $C - P = S - K e^{-rT}$, và phơi bày tận mắt trường hợp quyền bán châu Âu sâu trong tiền ($S = 50, K = 100, T = 2, r = 5\%, \sigma = 15\%$) giao dịch ở `40,49` — thấp hơn hẳn giá trị nội tại `50,00` với giá trị thời gian âm `-9,51`!

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
enum OptionKind { Call, Put }

#[derive(Debug, Clone, Copy)]
struct OptionParams { spot: f64, strike: f64, years: f64, rate: f64, vol: f64 }

fn norm_cdf(x: f64) -> f64 {
    if x < 0.0 { return 1.0 - norm_cdf(-x); }
    let k = 1.0 / (1.0 + 0.2316419 * x);
    let poly = k * (0.319381530 + k * (-0.356563782 + k * (1.781477937 + k * (-1.821255978 + k * 1.330274429))));
    1.0 - ((-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt()) * poly
}

impl OptionParams {
    fn discounted_strike(&self) -> f64 { self.strike * (-self.rate * self.years).exp() }
    fn intrinsic_value(&self, kind: OptionKind) -> f64 {
        match kind { OptionKind::Call => (self.spot - self.strike).max(0.0), OptionKind::Put => (self.strike - self.spot).max(0.0) }
    }
    fn european_lower_bound(&self, kind: OptionKind) -> f64 {
        let dk = self.discounted_strike();
        match kind { OptionKind::Call => (self.spot - dk).max(0.0), OptionKind::Put => (dk - self.spot).max(0.0) }
    }
    fn d1_d2(&self) -> Option<(f64, f64)> {
        if self.years <= 0.0 || self.vol <= 0.0 { return None; }
        let s_t = self.years.sqrt();
        let d1 = ((self.spot / self.strike).ln() + (self.rate + 0.5 * self.vol * self.vol) * self.years) / (self.vol * s_t);
        Some((d1, d1 - self.vol * s_t))
    }
}

fn black_scholes(p: &OptionParams, kind: OptionKind) -> f64 {
    match p.d1_d2() {
        None if p.years <= 0.0 => p.intrinsic_value(kind),
        None => p.european_lower_bound(kind),
        Some((d1, d2)) => {
            let dk = p.discounted_strike();
            match kind {
                OptionKind::Call => p.spot * norm_cdf(d1) - dk * norm_cdf(d2),
                OptionKind::Put => dk * norm_cdf(-d2) - p.spot * norm_cdf(-d1),
            }
        }
    }
}

fn main() {
    let atm = OptionParams { spot: 100.0, strike: 100.0, years: 0.25, rate: 0.05, vol: 0.20 };
    let (c, p) = (black_scholes(&atm, OptionKind::Call), black_scholes(&atm, OptionKind::Put));
    let parity_gap = (c - p) - (atm.spot - atm.discounted_strike());
    assert!(parity_gap.abs() < 1e-8);
    println!("ATM: C={c:.4}, P={p:.4}, sai lệch ngang giá={parity_gap:.2e}");

    // Trường hợp suy biến σ = 0 nhưng vẫn còn 3 tháng: Call = S - K·e^(-rT) ≈ 1.2422, không phải 0!
    let zero_vol = OptionParams { vol: 0.0, ..atm };
    assert!((black_scholes(&zero_vol, OptionKind::Call) - 1.24221995).abs() < 1e-6);

    // Nghịch lý Put châu Âu sâu trong tiền: rẻ hơn giá trị nội tại -> time_value ÂM
    let deep_put = OptionParams { spot: 50.0, strike: 100.0, years: 2.0, rate: 0.05, vol: 0.15 };
    let put_px = black_scholes(&deep_put, OptionKind::Put);
    let intrinsic = deep_put.intrinsic_value(OptionKind::Put);
    let lower = deep_put.european_lower_bound(OptionKind::Put);
    assert!(put_px < intrinsic && put_px >= lower - 1e-9);
    println!("Deep ITM Put: giá={put_px:.4} < nội tại={intrinsic:.2} (cận dưới={lower:.4}, time_val={:.4})", put_px - intrinsic);
}
```

### Thí nghiệm 3: Tham số Nhạy (`Greeks`), Đỉnh Gamma & Đối chứng Sai phân Trung tâm

Thí nghiệm thứ ba cài đặt đầy đủ năm tham số nhạy giải tích (`delta`, `gamma`, `vega`, `theta`, `rho`), kiểm chứng ba bất biến cốt lõi: $\Delta_C - \Delta_P = 1$, $\Gamma_C = \Gamma_P$ cùng $\nu_C = \nu_P$, sự trùng khớp của Delta giải tích với sai phân hữu hạn trung tâm $\frac{V(S+h) - V(S-h)}{2h}$, và đỉnh nhọn của Gamma quanh giá thực hiện $K = 100$.

```rust
#[derive(Debug, Clone, Copy)]
enum OptionKind { Call, Put }

#[derive(Debug, Clone, Copy)]
struct OptionParams { spot: f64, strike: f64, years: f64, rate: f64, vol: f64 }

#[derive(Debug, Clone, Copy)]
struct Greeks { delta: f64, gamma: f64, vega: f64, theta: f64, rho: f64 }

fn normal_pdf(x: f64) -> f64 { (-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt() }

fn norm_cdf(x: f64) -> f64 {
    if x < 0.0 { return 1.0 - norm_cdf(-x); }
    let k = 1.0 / (1.0 + 0.2316419 * x);
    let poly = k * (0.319381530 + k * (-0.356563782 + k * (1.781477937 + k * (-1.821255978 + k * 1.330274429))));
    1.0 - normal_pdf(x) * poly
}

fn price(t: &OptionParams, kind: OptionKind) -> f64 {
    let st = t.years.sqrt();
    let d1 = ((t.spot / t.strike).ln() + (t.rate + 0.5 * t.vol * t.vol) * t.years) / (t.vol * st);
    let d2 = d1 - t.vol * st;
    let dk = t.strike * (-t.rate * t.years).exp();
    match kind {
        OptionKind::Call => t.spot * norm_cdf(d1) - dk * norm_cdf(d2),
        OptionKind::Put => dk * norm_cdf(-d2) - t.spot * norm_cdf(-d1),
    }
}

fn calc_greeks(t: &OptionParams, kind: OptionKind) -> Greeks {
    let st = t.years.sqrt();
    let d1 = ((t.spot / t.strike).ln() + (t.rate + 0.5 * t.vol * t.vol) * t.years) / (t.vol * st);
    let d2 = d1 - t.vol * st;
    let pdf = normal_pdf(d1);
    let dk = t.strike * (-t.rate * t.years).exp();
    let gamma = pdf / (t.spot * t.vol * st);
    let vega = t.spot * pdf * st / 100.0;
    let (delta, theta, rho) = match kind {
        OptionKind::Call => (
            norm_cdf(d1),
            (-t.spot * pdf * t.vol / (2.0 * st) - t.rate * dk * norm_cdf(d2)) / 365.0,
            dk * t.years * norm_cdf(d2) / 100.0,
        ),
        OptionKind::Put => (
            norm_cdf(d1) - 1.0,
            (-t.spot * pdf * t.vol / (2.0 * st) + t.rate * dk * norm_cdf(-d2)) / 365.0,
            -dk * t.years * norm_cdf(-d2) / 100.0,
        ),
    };
    Greeks { delta, gamma, vega, theta, rho }
}

fn main() {
    let base = OptionParams { spot: 100.0, strike: 100.0, years: 0.25, rate: 0.05, vol: 0.20 };
    let gc = calc_greeks(&base, OptionKind::Call);
    let gp = calc_greeks(&base, OptionKind::Put);
    assert!((gc.delta - gp.delta - 1.0).abs() < 1e-9);
    assert!((gc.gamma - gp.gamma).abs() < 1e-12 && (gc.vega - gp.vega).abs() < 1e-12);
    assert!(gc.theta < 0.0 && gc.rho > 0.0 && gp.rho < 0.0);

    let h = 1e-3;
    for s in [80.0, 90.0, 100.0, 110.0, 130.0] {
        let p = OptionParams { spot: s, ..base };
        let g = calc_greeks(&p, OptionKind::Call);
        let num_delta = (price(&OptionParams { spot: s + h, ..p }, OptionKind::Call)
            - price(&OptionParams { spot: s - h, ..p }, OptionKind::Call)) / (2.0 * h);
        assert!((g.delta - num_delta).abs() < 1e-5);
        println!("S={s:>5.1} | Δ={:.4} (số={:.4}) | Γ={:.4} | ν={:.4} | Θ/ngày={:.4}", g.delta, num_delta, g.gamma, g.vega, g.theta);
    }
}
```

### Thí nghiệm 4: Đảo ngược Biến động Ngụ ý bằng Chia đôi & So sánh Vùng Điều kiện Vega

Thí nghiệm thứ tư chứng minh bộ giải chia đôi trên đoạn $[10^{-6}, 5{,}0]$: khôi phục chính xác $\sigma$ tại vùng ngang tiền ($S = 100$), tách bạch với quyền chọn sâu trong tiền ($S = 500$) nơi Vega rơi xuống gần không — chứng minh bất biến tái định giá vẫn đạt sai số $< 10^{-8}$ ngay cả ở vùng cực kỳ kém điều kiện số, đồng thời chặn sạch giá bất khả nằm dưới cận dưới châu Âu.

```rust
#[derive(Debug, Clone, Copy)]
enum OptionKind { Call, Put }

#[derive(Debug, Clone, Copy)]
struct OptionParams { spot: f64, strike: f64, years: f64, rate: f64, vol: f64 }

fn normal_pdf(x: f64) -> f64 { (-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt() }

fn norm_cdf(x: f64) -> f64 {
    if x < 0.0 { return 1.0 - norm_cdf(-x); }
    let k = 1.0 / (1.0 + 0.2316419 * x);
    let poly = k * (0.319381530 + k * (-0.356563782 + k * (1.781477937 + k * (-1.821255978 + k * 1.330274429))));
    1.0 - normal_pdf(x) * poly
}

impl OptionParams {
    fn lower_bound(&self, kind: OptionKind) -> f64 {
        let dk = self.strike * (-self.rate * self.years).exp();
        match kind { OptionKind::Call => (self.spot - dk).max(0.0), OptionKind::Put => (dk - self.spot).max(0.0) }
    }
    fn price(&self, kind: OptionKind) -> f64 {
        if self.years <= 0.0 || self.vol <= 0.0 { return self.lower_bound(kind); }
        let st = self.years.sqrt();
        let d1 = ((self.spot / self.strike).ln() + (self.rate + 0.5 * self.vol * self.vol) * self.years) / (self.vol * st);
        let d2 = d1 - self.vol * st;
        let dk = self.strike * (-self.rate * self.years).exp();
        match kind {
            OptionKind::Call => self.spot * norm_cdf(d1) - dk * norm_cdf(d2),
            OptionKind::Put => dk * norm_cdf(-d2) - self.spot * norm_cdf(-d1),
        }
    }
    fn vega(&self) -> f64 {
        let st = self.years.sqrt();
        let d1 = ((self.spot / self.strike).ln() + (self.rate + 0.5 * self.vol * self.vol) * self.years) / (self.vol * st);
        self.spot * normal_pdf(d1) * st / 100.0
    }
}

fn solve_iv(t: &OptionParams, kind: OptionKind, market_price: f64) -> Option<f64> {
    if t.years <= 0.0 || market_price < t.lower_bound(kind) - 1e-9 { return None; }
    let (mut lo, mut hi) = (1e-6f64, 5.0f64);
    let eval = |v: f64| OptionParams { vol: v, ..*t }.price(kind);
    if market_price > eval(hi) { return None; }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if eval(mid) < market_price { lo = mid; } else { hi = mid; }
        if hi - lo < 1e-10 { break; }
    }
    Some(0.5 * (lo + hi))
}

fn main() {
    let atm = OptionParams { spot: 100.0, strike: 100.0, years: 0.25, rate: 0.05, vol: 0.20 };
    for true_vol in [0.10, 0.20, 0.35, 0.60] {
        let p = OptionParams { vol: true_vol, ..atm };
        let px = p.price(OptionKind::Call);
        let iv = solve_iv(&p, OptionKind::Call, px).unwrap();
        assert!((iv - true_vol).abs() < 1e-6);
        println!("ATM σ={:>5.1}% → giá={px:>7.4} → IV={:>5.2}%", true_vol * 100.0, iv * 100.0);
    }

    // Kiểm chứng quyền bán sâu trong tiền (< nội tại 50.0, > cận dưới châu Âu 40.48) vẫn giải được IV
    let deep_put = OptionParams { spot: 50.0, strike: 100.0, years: 2.0, rate: 0.05, vol: 0.15 };
    let put_px = deep_put.price(OptionKind::Put);
    let put_iv = solve_iv(&deep_put, OptionKind::Put, put_px).unwrap();
    let put_repriced = OptionParams { vol: put_iv, ..deep_put }.price(OptionKind::Put);
    assert!(put_px < 50.0 && (put_repriced - put_px).abs() < 1e-8);

    // So sánh vùng sâu trong tiền của Call: Vega tụt sát 0, nhưng tái định giá vẫn chuẩn < 1e-8
    let deep = OptionParams { spot: 500.0, ..atm };
    let deep_px = deep.price(OptionKind::Call);
    let deep_iv = solve_iv(&deep, OptionKind::Call, deep_px).unwrap();
    let repriced = OptionParams { vol: deep_iv, ..deep }.price(OptionKind::Call);
    assert!((repriced - deep_px).abs() < 1e-8 && deep.vega() < atm.vega() / 100.0);
    assert!(solve_iv(&atm, OptionKind::Call, atm.lower_bound(OptionKind::Call) - 0.5).is_none());
    println!("Deep ITM Vega={:.3e} vs ATM Vega={:.4} | Put<intrinsic IV={:.2}%", deep.vega(), atm.vega(), put_iv * 100.0);
}
```

### Thí nghiệm 5: Tổ hợp Chiến lược Đa chân (`Leg`, `OptionStrategy`) & Bộ quét Điểm Hòa vốn Chính xác

Thí nghiệm cuối cùng lắp ghép năm chiến lược quyền chọn trên một mô hình `Leg` thống nhất, đối chiếu hồ sơ lãi/lỗ tại đáo hạn của `straddle`, `bull_call_spread`, `covered_call`, `iron_condor` và chứng minh bộ quét `breakeven` xử lý trọn vẹn cả bước `0.1` lẫn `1.0` khi nghiệm rơi thẳng vào điểm lưới (`[93.0, 107.0]`).

```rust
#[derive(Debug, Clone, Copy)]
enum LegKind { Call, Put, Underlying }

#[derive(Debug, Clone, Copy)]
struct Leg { kind: LegKind, quantity: f64, strike: f64, premium: f64 }

impl Leg {
    fn pnl(&self, s: f64) -> f64 {
        let v = match self.kind {
            LegKind::Call => (s - self.strike).max(0.0),
            LegKind::Put => (self.strike - s).max(0.0),
            LegKind::Underlying => s,
        };
        self.quantity * (v - self.premium)
    }
}

struct OptionStrategy { name: &'static str, legs: Vec<Leg> }

impl OptionStrategy {
    fn pnl(&self, s: f64) -> f64 { self.legs.iter().map(|l| l.pnl(s)).sum() }
    fn initial_cost(&self) -> f64 { self.legs.iter().map(|l| l.quantity * l.premium).sum() }

    fn breakeven(&self, from: f64, to: f64, step: f64) -> Vec<f64> {
        let mut out = Vec::new();
        if step <= 0.0 || from >= to { return out; }
        let steps = ((to - from) / step).ceil() as usize;
        let (mut prev_s, mut prev) = (from, self.pnl(from));
        for i in 1..=steps {
            let s = (from + i as f64 * step).min(to);
            let curr = self.pnl(s);
            if curr.abs() <= 1e-9 && prev.abs() > 1e-9 {
                out.push(s);
            } else if prev.abs() > 1e-9 && curr.abs() > 1e-9 && prev * curr < 0.0 {
                out.push(prev_s + (s - prev_s) * (prev.abs() / (prev.abs() + curr.abs())));
            }
            prev_s = s;
            prev = curr;
        }
        out
    }
}

fn main() {
    let straddle = OptionStrategy {
        name: "Straddle(100)",
        legs: vec![
            Leg { kind: LegKind::Call, quantity: 1.0, strike: 100.0, premium: 4.0 },
            Leg { kind: LegKind::Put, quantity: 1.0, strike: 100.0, premium: 3.0 },
        ],
    };
    let iron_condor = OptionStrategy {
        name: "IronCondor(90/95/105/110)",
        legs: vec![
            Leg { kind: LegKind::Put, quantity: 1.0, strike: 90.0, premium: 1.0 },
            Leg { kind: LegKind::Put, quantity: -1.0, strike: 95.0, premium: 2.5 },
            Leg { kind: LegKind::Call, quantity: -1.0, strike: 105.0, premium: 2.5 },
            Leg { kind: LegKind::Call, quantity: 1.0, strike: 110.0, premium: 1.0 },
        ],
    };

    let covered_call = OptionStrategy {
        name: "CoveredCall(100/110)",
        legs: vec![
            Leg { kind: LegKind::Underlying, quantity: 1.0, strike: 0.0, premium: 100.0 },
            Leg { kind: LegKind::Call, quantity: -1.0, strike: 110.0, premium: 3.0 },
        ],
    };

    assert_eq!(straddle.breakeven(50.0, 150.0, 0.1), vec![93.0, 107.0]);
    assert_eq!(covered_call.breakeven(50.0, 150.0, 0.1), vec![97.0]);
    assert_eq!(iron_condor.initial_cost(), -3.0);
    assert_eq!(iron_condor.breakeven(80.0, 120.0, 0.1), vec![92.0, 108.0]);
    for strat in [&straddle, &covered_call, &iron_condor] {
        println!("{:<26} | phí={:>5.1} | PnL@90={:>6.1} | PnL@100={:>6.1} | PnL@110={:>6.1} | BE={:?}",
            strat.name, strat.initial_cost(), strat.pnl(90.0), strat.pnl(100.0), strat.pnl(110.0),
            strat.breakeven(80.0, 120.0, 0.1));
    }
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch83/src/main.rs](./code/ch83/src/main.rs))**: Triển khai trọn vẹn động cơ định giá Black–Scholes, hàm phân phối chuẩn tự cài (`norm_cdf`, `normal_pdf`), bộ 5 độ nhạy (`greeks`), bộ giải biến động ngụ ý (`implied_volatility`) và thư viện chiến lược đa chân (`OptionStrategy`) bằng **Rust 2024 thuần `std`** với `#![forbid(unsafe_code)]`, `0` cảnh báo biên dịch (`-D warnings`), `0` phụ thuộc ngoài và **`39` bài kiểm thử đơn vị tất định**. Chạy chương trình minh họa từ thư mục `code/` bằng `cargo run -p ch83` và chạy toàn bộ bộ kiểm thử bằng `cargo test -p ch83` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch83` & Bộ 39 Kiểm thử Bất biến

Toàn bộ tệp [code/ch83/src/main.rs](./code/ch83/src/main.rs) tổ chức chặt chẽ năm lớp chức năng và `39` bài kiểm thử bất biến khóa chặt mọi góc cạnh số học lẫn tài chính:

1. **Lớp Hàm phân phối Chuẩn (`norm_cdf`, `normal_pdf` — `3` kiểm thử)**: Xác thực giá trị tại các phân vị chuẩn ($0$, $\pm 1$, $1{,}96$, $2{,}576$), kiểm tra tính đối xứng $N(x) + N(-x) = 1$, miền giá trị $[0, 1]$ và tính đơn điệu tăng dọc trục $[-5, 5]$, cùng cực đại của `normal_pdf(0.0)` và tính hàm chẵn.
2. **Lớp Định giá Black–Scholes & Nhánh suy biến (`OptionParams`, `black_scholes_price`, `time_value` — `12` kiểm thử)**: Rà quét lưới 4 chiều $(S, K, \sigma, T)$ xác minh **ngang giá quyền chọn mua–bán** trên mọi tổ hợp (`gap < 1e-4`), khẳng định giá không âm, kiểm chứng `european_lower_bound`, chứng minh quyền mua châu Âu không bao giờ rẻ hơn nội tại trong khi quyền bán châu Âu sâu trong tiền giao dịch dưới nội tại với `time_value < 0`, khóa chặt hành vi suy biến tại $T = 0$ (nội tại) và tại $\sigma = 0, T > 0$ (kỳ hạn chiết khấu liên tục $\sigma \to 0^+$ và `theta > 0` cho put sâu trong tiền), cùng tính đơn điệu của giá theo $S$, $\sigma$ và $T$.
3. **Lớp Tham số Nhạy (`Greeks`, `greeks` — `8` kiểm thử)**: Kiểm tra biên $\Delta_C \in [0, 1]$, $\Delta_P \in [-1, 0]$ và $\Delta_C - \Delta_P = 1$, tiệm cận $\Delta_C \to 1$ / $0$ khi sâu trong/ngoài tiền, sự trùng khớp tuyệt đối giữa $\Gamma$ và $\nu$ của Call và Put, cực đại Gamma quanh giá thực hiện, dấu không âm của $\Gamma$ và $\nu$, dấu âm của $\Theta$ gần ngang tiền, hành vi hàm bậc thang tại đáo hạn và đối chiếu chéo `delta` với đạo hàm số sai phân trung tâm.
4. **Lớp Biến động Ngụ ý (`implied_volatility` — `6` kiểm thử)**: Tách riêng bất biến tái định giá (luôn khớp $< 10^{-8}$ trên mọi $S$ và $\sigma$) khỏi bất biến khôi phục chính xác $\sigma$ gần giá thực hiện ($< 10^{-5}$), ghi nhận tường minh sự suy giảm điều kiện Vega ở $S = 500$, đồng thời kiểm tra việc trả về `None` khi giá thấp hơn `european_lower_bound`, cao hơn ngưỡng trần `vol = 5.0` hoặc khi hợp đồng đã đáo hạn ($T = 0$).
5. **Lớp Tổ hợp Chiến lược & Kiểm tra Tham số (`Leg`, `OptionStrategy`, 5 hàm dựng chiến lược — `10` kiểm thử)**: Xác minh hồ sơ lãi/lỗ, `initial_cost`, `max_profit_in_range`, `max_loss_in_range`, tính đối xứng triệt tiêu giữa vị thế trường và đoản cùng hợp đồng, xử lý chiến lược rỗng, kiểm tra `is_valid()`, và bộ kiểm thử `breakeven` bao gồm cả kiểm thử hồi quy khi `step = 0.1` và `1.0` chạm trúng điểm hòa vốn `[93.0, 107.0]`.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi viết mã tài chính định lượng bằng Rust 2024, bộ kiểm tra kiểu và trình kiểm tra mượn của `rustc` sẽ chủ động chặn đứng ngay ở bước biên dịch nhiều sai sót âm thầm hay lọt xuống lúc chạy ở Python hay C++:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân trong miền Quyền chọn / Greeks / Chiến lược | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **`E0308`** | ``expected `f64`, found `i32` `` | Truyền trực tiếp biểu thức chia số nguyên `days / 365` vào trường `years: f64` của `OptionParams` (nếu ép thầm như Python, `30 / 365` biến thành `0` ngày!). | Ép kiểu tường minh `days as f64 / 365.0` trước khi chia; hoặc nhận thẳng `days: f64` trong vòng lặp định kỳ. |
| **`E0277`** | ``the trait bound `f64: Ord` is not satisfied`` | Gọi `.sort()` hoặc `.max_by_key(\|x\| x.implied_vol)` trên `Vec<f64>` hoặc lát cắt Greeks — vì `f64` chứa `NaN` nên chỉ cài `PartialOrd`, không cài `Ord`. | Dùng `sort_by(\|a, b\| a.total_cmp(b))` (tổng thứ tự IEEE 754 chuẩn) hoặc `max_by(\|a, b\| a.partial_cmp(b).unwrap_or(Ordering::Equal))`. |
| **`E0596`** | ``cannot borrow `s` as mutable, as it is not declared as mutable`` | Gọi `strategy.legs.push(...)` hoặc cập nhật biến vị thế phòng vệ `book.rehedge(...)` trên biến khai báo bất biến mặc định. | Thêm `mut` vào khai báo (`let mut strategy = ...;`) tại nơi sở hữu thực sự cần thay đổi danh sách chân. |
| **`E0382`** | ``borrow of moved value: `strategy` `` | Truyền `OptionStrategy` (chứa `String` và `Vec<Leg>`, không `Copy`) theo giá trị vào hàm tính toán như `summarize(strategy)` rồi lại đọc `strategy.name` ở dòng sau. | Chỉnh chữ ký hàm nhận tham chiếu đọc `fn summarize(s: &OptionStrategy)` để mượn bất biến, hoặc `.clone()` tường minh nếu cần tách bản sao độc lập. |
| **`E0507`** | ``cannot move out of `strategy.name` which is behind a shared reference`` | Thử lấy quyền sở hữu `let label = strategy.name;` từ biến `strategy: &OptionStrategy` trong vòng lặp duyệt danh sách chiến lược. | Mượn tham chiếu `&str` (`let label = strategy.name.as_str();`) hoặc nhân bản chuỗi (`strategy.name.clone()`) khi thực sự cần chuỗi độc lập. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi cố ý trộn kiểu nguyên `days: i32` vào `OptionParams.years: f64` (`E0308`) và sắp xếp `Vec<f64>` chứa các giá thực hiện bằng `.sort()` (`E0277`), trình biên dịch dừng ngay ở pha kiểm tra kiểu và đối chiếu trait:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Type Check & Trait Resolution):
struct OptionParams { spot: f64, strike: f64, years: f64, rate: f64, vol: f64 }
fn price_call(p: &OptionParams) -> f64 { p.spot - p.strike * (-p.rate * p.years).exp() }

fn main() {
    let days: i32 = 30;
    let p = OptionParams { spot: 100.0, strike: 100.0, years: days / 365, rate: 0.05, vol: 0.20 };
    let mut strikes = vec![95.0f64, 105.0, 100.0];
    strikes.sort();
    let _ = price_call(&p);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0308]: mismatched types
 --> src/main.rs:6:63
  |
6 | ...: 100.0, years: days / 365, rate: 0.05, vol: 0.20 };
  |                    ^^^^^^^^^^ expected `f64`, found `i32`

error[E0277]: the trait bound `f64: Ord` is not satisfied
   --> src/main.rs:8:13
    |
  8 |     strikes.sort();
    |             ^^^^ the trait `Ord` is not implemented for `f64`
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
   --> /library/alloc/src/slice.rs:133:12
    |
 69 | impl<T> [T] {
...
131 |     pub fn sort(&mut self)
132 |     where
133 |         T: Ord,
    |            ^^^ required by this bound in `slice::<impl [T]>::sort`

error: aborting due to 2 previous errors
```

Tương tự, ở pha **Borrow Checker**, đoạn mã dưới đây minh họa lỗi quên khai báo `mut` trước khi thêm chân mới vào `OptionStrategy` (`E0596`) và lỗi truyền `OptionStrategy` (không cài `Copy`) theo giá trị làm mất quyền đọc tên chiến lược ở dòng tiếp theo (`E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (pha Borrow Checker):
struct OptionStrategy { name: String, legs: Vec<f64> }
impl OptionStrategy { fn add_leg(&mut self, strike: f64) { self.legs.push(strike); } }
fn summarize(s: OptionStrategy) -> usize { s.legs.len() }

fn main() {
    let s = OptionStrategy { name: "Straddle".into(), legs: vec![100.0] };
    s.add_leg(100.0);
    let _n = summarize(s);
    println!("{}", s.name);
}
```

Đầu ra chẩn đoán tương ứng từ `rustc --edition 2024`:

```text
error[E0596]: cannot borrow `s` as mutable, as it is not declared as mutable
 --> src/main.rs:7:5
  |
7 |     s.add_leg(100.0);
  |     ^ cannot borrow as mutable
  |
help: consider changing this to be mutable
  |
6 |     let mut s = OptionStrategy { name: "Straddle".into(), legs: vec![100.0] };
  |         +++

error[E0382]: borrow of moved value: `s`
 --> src/main.rs:9:20
  |
6 |     let s = OptionStrategy { name: "Straddle".into(), legs: vec![100.0] };
  |         - move occurs because `s` has type `OptionStrategy`, which does not implement the `Copy` trait
7 |     s.add_leg(100.0);
8 |     let _n = summarize(s);
  |                        - value moved here
9 |     println!("{}", s.name);
  |                    ^^^^^^ value borrowed here after move
  |
note: consider changing this parameter type in function `summarize` to borrow instead if owning the value isn't necessary
 --> src/main.rs:3:17
  |
3 | fn summarize(s: OptionStrategy) -> usize { s.legs.len() }
  |    ---------    ^^^^^^^^^^^^^^ this parameter takes ownership of the value
```

Chú ý cách `rustc` chỉ ra đúng từng dòng: biến `s` không cài `Copy` nên bị di chuyển vào `summarize(s)`, kèm lời khuyên thiết kế chính xác nhất là đổi tham số sang mượn `&OptionStrategy` thay vì cấp phát bản sao `.clone()` không cần thiết!

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 Điểm cốt lõi cần ghi nhớ

1. **Black–Scholes cung cấp ngôn ngữ chung, không phải chân lý tuyệt đối**: Tự cài `norm_cdf` bằng xấp xỉ Abramowitz–Stegun (`< 7.5e-8`) giúp toàn bộ hệ thống chạy thuần `std` không phụ thuộc ngoài và xử lý rõ hai nhánh suy biến ($T = 0$ về nội tại vs $\sigma = 0, T > 0$ về kỳ hạn chiết khấu).
2. **Ngang giá quyền chọn mua–bán là bất biến không chênh lệch giá độc lập với mô hình**: Đẳng thức $C - P = S - K e^{-rT}$ buộc phải đúng trên mọi tổ hợp tham số, kéo theo $\Delta_C - \Delta_P = 1$, $\Gamma_C = \Gamma_P$ và $\nu_C = \nu_P$.
3. **Quyền chọn bán châu Âu sâu trong tiền có giá trị thời gian âm và giá thấp hơn nội tại**: Cận dưới đúng là $\max(K e^{-rT} - S, 0)$, thấp hơn $K - S$ khi $r > 0$. Khoảng chênh lệch chính là giá trị thực thi sớm của quyền chọn kiểu Mỹ.
4. **Vega gần 0 ở hai đuôi làm đảo ngược biến động ngụ ý trở nên kém điều kiện số**: Dùng tìm kiếm chia đôi đảm bảo hội tụ trên hàm đơn điệu tăng theo $\sigma$, tách bạch bất biến tái định giá (luôn đạt `< 1e-8`) khỏi khôi phục chính xác $\sigma$ (chỉ tin cậy quanh giá thực hiện), và hiểu rằng *volatility skew/smile* chính là cách thị trường hiệu chỉnh giả định log-chuẩn.
5. **Chiến lược quyền chọn là tổ hợp tuyến tính của các `Leg` mang dấu**: Kết hợp chân `Call`, `Put`, `Underlying` biểu diễn trọn vẹn từ `straddle` tới `iron_condor`, đồng thời bộ quét điểm hòa vốn phải xử lý đúng lưới bước `f64` lẫn nghiệm chạm trực tiếp trục hoành để không bỏ sót kết quả.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản–Trung bình — Cây Nhị thức Định giá Quyền chọn Kiểu Mỹ `binomial_tree` & Đo Giá trị Thực thi Sớm)**:
   Sử dụng `OptionParams`, `OptionKind` và `black_scholes_price` từ crate `ch83`:
   - Cài đặt `pub fn binomial_tree(params: &OptionParams, kind: OptionKind, num_steps: usize, american: bool) -> f64` theo mô hình **Cox–Ross–Rubinstein** ($u = e^{\sigma\sqrt{\Delta t}}$, $d = 1/u$, xác suất trung hòa rủi ro $p = \frac{e^{r\Delta t} - d}{u - d}$, hệ số chiết khấu $e^{-r\Delta t}$), hỗ trợ rẽ nhánh kiểm tra thực thi sớm tại mỗi nút khi `american == true` và trả ngay payoff tại chỗ nếu `num_steps == 0`.
   - Cài đặt `pub fn early_exercise_value(params: &OptionParams, kind: OptionKind, num_steps: usize) -> f64` bằng hiệu số giữa giá Mỹ và giá châu Âu trên cùng số bước.
   - Viết `#[test]` và `fn main()` kiểm chứng ba tính chất: (a) với `num_steps = 400`, giá châu Âu của cây nhị thức hội tụ về `black_scholes_price` trong sai số `< 0.05`, (b) quyền mua không cổ tức có `early_exercise_value ≈ 0`, (c) quyền bán sâu trong tiền với $r > 0$ ($S = 50, K = 100, T = 2, r = 0{,}05, \sigma = 0{,}15$) có `early_exercise_value > 4.0`, trong khi tại $r = 0$ thì giá trị thực thi sớm của quyền bán cũng bằng `0`.

2. **Bài tập 2 (Trung bình — Sổ Phòng vệ Trung tính Delta `HedgedBook` & Ngưỡng Tái cân bằng Whalley–Wilmott)**:
   Sử dụng `OptionParams`, `OptionKind`, `black_scholes_price` và `greeks` từ crate `ch83`:
   - Xây dựng `pub struct HedgedBook { pub option_count: f64, pub kind: OptionKind, pub shares: f64, pub cash: f64, pub fee_per_share: f64, pub total_fees: f64, pub hedge_count: usize }`.
   - Cài đặt `pub fn rehedge(&mut self, params: &OptionParams)` để đưa danh mục về trung tính Delta (`target = -self.option_count * g.delta`), tính phí giao dịch `to_trade.abs() * self.fee_per_share`, cập nhật `cash`, `shares`, `total_fees`, `hedge_count`.
   - Cài đặt `pub fn rehedge_on_threshold(&mut self, params: &OptionParams, threshold: f64)` chỉ gọi `rehedge` khi độ lệch ròng `(self.option_count * g.delta + self.shares).abs() > threshold`, cùng hàm `pub fn value(&self, params: &OptionParams) -> f64`.
   - Viết `#[test]` và `fn main()` mô phỏng quỹ đạo giá `[100.0, 102.5, 101.0, 104.5, 98.5, 100.0]` chứng minh `rehedge` khử Delta ròng về `0.0` và chiến lược ngưỡng (`threshold = 0.08`) cắt giảm rõ rệt số lần giao dịch lẫn tổng chi phí phòng vệ so với tái cân bằng mọi bước.

3. **Bài tập 3 (Nâng cao — Tổng hợp Greeks Danh mục Đa chân `aggregate_strategy_greeks` & Trích xuất Đường nghiêng Biến động Ngụ ý `extract_vol_skew`)**:
   Sử dụng `OptionParams`, `OptionKind`, `Greeks`, `LegKind`, `OptionStrategy`, `black_scholes_price`, `greeks` và `implied_volatility` từ crate `ch83`:
   - Định nghĩa `#[derive(Debug, Clone, Copy, PartialEq)] pub struct StrategyGreeks { pub delta: f64, pub gamma: f64, pub vega: f64, pub theta: f64, pub rho: f64 }` và viết `pub fn aggregate_strategy_greeks(strategy: &OptionStrategy, spot: f64, years: f64, rate: f64, vol: f64) -> StrategyGreeks` cộng dồn đóng góp nhân với `leg.quantity` cho mọi chân (`LegKind::Underlying` chỉ đóng góp `delta = 1.0`, các Greek khác bằng `0.0`).
   - Định nghĩa `#[derive(Debug, Clone, Copy, PartialEq)] pub struct SmilePoint { pub strike: f64, pub market_price: f64, pub implied_vol: f64, pub repricing_error: f64 }` và viết `pub fn extract_vol_skew(spot: f64, years: f64, rate: f64, quotes: &[(f64, OptionKind, f64)]) -> Vec<SmilePoint>` dùng `implied_volatility` giải ngược IV cho từng báo giá và đo sai lệch tái định giá `repricing_error`.
   - Viết `#[test]` và `fn main()` kiểm chứng Greeks tổng hợp của `straddle` (gấp đôi Gamma/Vega, Delta gần 0), `covered_call` (`delta = 1 - delta_call`, Gamma/Vega âm, Theta dương), `bull_call_spread` (Delta dương nhỏ hơn mua trần), và trích xuất đường nghiêng biến động cổ phiếu qua các giá thực hiện `[80, 90, 100, 110, 120]` với `repricing_error < 1e-8` tại mọi điểm.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Với cây nhị thức Cox–Ross–Rubinstein có `num_steps` bước, thời khoảng mỗi bước là `dt = params.years / num_steps as f64`. Tạo một mảng một chiều `values` có `num_steps + 1` phần tử lưu payoff tại các nút lá lúc đáo hạn (`i` bước đi lên, `num_steps - i` bước đi xuống), sau đó lặp ngược `for step in (0..num_steps).rev()` và cập nhật tại chỗ `values[i] = discount * (p * values[i + 1] + (1.0 - p) * values[i])`. Khi `american == true`, lấy `hold.max(payoff(spot_at(step, i)))` tại chính nút đó.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn binomial_tree(
    params: &OptionParams,
    kind: OptionKind,
    num_steps: usize,
    american: bool,
) -> f64 {
    let payoff = |s: f64| match kind {
        OptionKind::Call => (s - params.strike).max(0.0),
        OptionKind::Put => (params.strike - s).max(0.0),
    };
    if num_steps == 0 || params.years <= 0.0 {
        return payoff(params.spot);
    }

    let dt = params.years / num_steps as f64;
    let u = (params.vol * dt.sqrt()).exp();
    let d = 1.0 / u;
    let p = ((params.rate * dt).exp() - d) / (u - d);
    let discount = (-params.rate * dt).exp();

    let spot_at = |step: usize, i: usize| {
        params.spot * u.powi(i as i32) * d.powi((step - i) as i32)
    };

    let mut values: Vec<f64> = (0..=num_steps)
        .map(|i| payoff(spot_at(num_steps, i)))
        .collect();

    for step in (0..num_steps).rev() {
        for i in 0..=step {
            let hold = discount * (p * values[i + 1] + (1.0 - p) * values[i]);
            values[i] = if american {
                hold.max(payoff(spot_at(step, i)))
            } else {
                hold
            };
        }
    }
    values[0]
}

/// Khoản phụ trội thực thi sớm chỉ có ở quyền chọn kiểu Mỹ.
pub fn early_exercise_value(params: &OptionParams, kind: OptionKind, num_steps: usize) -> f64 {
    binomial_tree(params, kind, num_steps, true) - binomial_tree(params, kind, num_steps, false)
}

#[test]
fn exercise_1_binomial_tree_converges_and_measures_early_exercise() {
    let atm = OptionParams {
        spot: 100.0,
        strike: 100.0,
        years: 0.25,
        rate: 0.05,
        vol: 0.20,
    };
    let eur_call = binomial_tree(&atm, OptionKind::Call, 400, false);
    let bs_call = black_scholes_price(&atm, OptionKind::Call);
    assert!((eur_call - bs_call).abs() < 0.05);

    // Quyền mua không cổ tức không bao giờ tối ưu thực thi sớm
    assert!(early_exercise_value(&atm, OptionKind::Call, 200).abs() < 1e-9);

    // Quyền bán sâu trong tiền với r > 0 có giá trị thực thi sớm dương rõ rệt
    let deep_put = OptionParams {
        spot: 50.0,
        strike: 100.0,
        years: 2.0,
        rate: 0.05,
        vol: 0.15,
    };
    let eep = early_exercise_value(&deep_put, OptionKind::Put, 200);
    assert!(eep > 4.0, "giá trị thực thi sớm phải > 4.0, thực tế {eep:.4}");
    assert!(binomial_tree(&deep_put, OptionKind::Put, 200, true) >= deep_put.intrinsic_value(OptionKind::Put) - 1e-9);

    // Khi lãi suất = 0, quyền bán Mỹ bằng quyền bán châu Âu
    let zero_rate = OptionParams { rate: 0.0, ..deep_put };
    assert!(early_exercise_value(&zero_rate, OptionKind::Put, 200).abs() < 1e-9);
}

fn main() {
    let deep_put = OptionParams {
        spot: 50.0,
        strike: 100.0,
        years: 2.0,
        rate: 0.05,
        vol: 0.15,
    };
    let eur = binomial_tree(&deep_put, OptionKind::Put, 250, false);
    let amer = binomial_tree(&deep_put, OptionKind::Put, 250, true);
    println!(
        "Bài tập 1 hoàn tất: Put châu Âu={eur:.4} (< nội tại {:.2}) | Put Mỹ={amer:.4} | thực thi sớm=+{:.4}",
        deep_put.intrinsic_value(OptionKind::Put),
        amer - eur
    );
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Để sổ phòng vệ trung tính Delta, tổng Delta ròng `self.option_count * g.delta + self.shares` phải bằng `0.0`, suy ra số cổ phiếu mục tiêu là `target = -self.option_count * g.delta`. Khi `to_trade = target - self.shares` khác `0`, giao dịch tốn thêm `fee = to_trade.abs() * self.fee_per_share` nên `self.cash -= to_trade * params.spot + fee`. Trong hàm theo ngưỡng `rehedge_on_threshold`, tính `book_delta = self.option_count * g.delta + self.shares` và chỉ gọi `self.rehedge(params)` khi `book_delta.abs() > threshold`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct HedgedBook {
    /// Âm = đã BÁN quyền chọn.
    pub option_count: f64,
    pub kind: OptionKind,
    pub shares: f64,
    pub cash: f64,
    pub fee_per_share: f64,
    pub total_fees: f64,
    pub hedge_count: usize,
}

impl HedgedBook {
    /// Đưa danh mục về trung tính delta tại giá hiện tại.
    pub fn rehedge(&mut self, params: &OptionParams) {
        let g = greeks(params, self.kind);
        let target = -self.option_count * g.delta;
        let to_trade = target - self.shares;

        if to_trade.abs() < 1e-9 {
            return;
        }
        let fee = to_trade.abs() * self.fee_per_share;
        self.cash -= to_trade * params.spot + fee;
        self.shares = target;
        self.total_fees += fee;
        self.hedge_count += 1;
    }

    /// Phòng vệ theo ngưỡng: chỉ giao dịch khi delta ròng trôi quá `threshold`.
    pub fn rehedge_on_threshold(&mut self, params: &OptionParams, threshold: f64) {
        let g = greeks(params, self.kind);
        let book_delta = self.option_count * g.delta + self.shares;
        if book_delta.abs() > threshold {
            self.rehedge(params);
        }
    }

    pub fn value(&self, params: &OptionParams) -> f64 {
        self.cash
            + self.shares * params.spot
            + self.option_count * black_scholes_price(params, self.kind)
    }
}

#[test]
fn exercise_2_threshold_hedging_cuts_fees_and_restores_delta_neutrality() {
    let base = OptionParams {
        spot: 100.0,
        strike: 100.0,
        years: 0.25,
        rate: 0.05,
        vol: 0.20,
    };
    let mut continuous = HedgedBook {
        option_count: -10.0,
        kind: OptionKind::Call,
        shares: 0.0,
        cash: 10.0 * black_scholes_price(&base, OptionKind::Call),
        fee_per_share: 0.05,
        total_fees: 0.0,
        hedge_count: 0,
    };
    let mut banded = HedgedBook {
        option_count: -10.0,
        kind: OptionKind::Call,
        shares: 0.0,
        cash: continuous.cash,
        fee_per_share: 0.05,
        total_fees: 0.0,
        hedge_count: 0,
    };

    continuous.rehedge(&base);
    banded.rehedge(&base);
    assert!((continuous.option_count * greeks(&base, OptionKind::Call).delta + continuous.shares).abs() < 1e-12);

    let path = [100.5, 100.8, 102.5, 101.2, 104.0, 99.0, 100.0];
    for (idx, &spot) in path.iter().enumerate() {
        let step_p = OptionParams {
            spot,
            years: base.years - (idx as f64 + 1.0) / 365.0,
            ..base
        };
        continuous.rehedge(&step_p);
        banded.rehedge_on_threshold(&step_p, 0.8);
    }

    assert!(banded.hedge_count < continuous.hedge_count);
    assert!(banded.total_fees < continuous.total_fees);
    assert!(continuous.value(&base).is_finite());
}

fn main() {
    let base = OptionParams {
        spot: 100.0,
        strike: 100.0,
        years: 0.25,
        rate: 0.05,
        vol: 0.20,
    };
    let init_cash = 10.0 * black_scholes_price(&base, OptionKind::Call);
    let mut cont = HedgedBook {
        option_count: -10.0,
        kind: OptionKind::Call,
        shares: 0.0,
        cash: init_cash,
        fee_per_share: 0.05,
        total_fees: 0.0,
        hedge_count: 0,
    };
    let mut band = HedgedBook {
        option_count: -10.0,
        kind: OptionKind::Call,
        shares: 0.0,
        cash: init_cash,
        fee_per_share: 0.05,
        total_fees: 0.0,
        hedge_count: 0,
    };
    cont.rehedge(&base);
    band.rehedge(&base);
    for (i, &s) in [100.5, 100.8, 102.5, 101.2, 104.0, 99.0, 100.0].iter().enumerate() {
        let p = OptionParams { spot: s, years: base.years - (i as f64 + 1.0) / 365.0, ..base };
        cont.rehedge(&p);
        band.rehedge_on_threshold(&p, 0.8);
    }
    println!(
        "Bài tập 2 hoàn tất: liên tục ({} lần, phí {:.2}) vs theo ngưỡng ({} lần, phí {:.2})",
        cont.hedge_count, cont.total_fees, band.hedge_count, band.total_fees
    );
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Do các đạo hàm riêng có tính chất tuyến tính, Greeks của một danh mục nhiều chân bằng đúng tổng theo từng `Leg` của `leg.quantity * leg_greeks`. Với `LegKind::Underlying`, giá cổ phiếu đổi `1` đơn vị khi $S$ đổi `1` nên `delta = 1.0`, còn `gamma = vega = theta = rho = 0.0`. Với `extract_vol_skew`, tạo `OptionParams` mồi có `vol: 0.20` cho từng `(strike, kind, market_price)`, gọi `implied_volatility`, rồi dùng lại `OptionParams { vol: iv, ..base }` gọi `black_scholes_price` để đo `repricing_error`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrategyGreeks {
    pub delta: f64,
    pub gamma: f64,
    pub vega: f64,
    pub theta: f64,
    pub rho: f64,
}

pub fn aggregate_strategy_greeks(
    strategy: &OptionStrategy,
    spot: f64,
    years: f64,
    rate: f64,
    vol: f64,
) -> StrategyGreeks {
    let mut total = StrategyGreeks { delta: 0.0, gamma: 0.0, vega: 0.0, theta: 0.0, rho: 0.0 };
    for leg in &strategy.legs {
        let g = match leg.kind {
            LegKind::Underlying => Greeks { delta: 1.0, gamma: 0.0, vega: 0.0, theta: 0.0, rho: 0.0 },
            LegKind::Call => greeks(&OptionParams { spot, strike: leg.strike, years, rate, vol }, OptionKind::Call),
            LegKind::Put => greeks(&OptionParams { spot, strike: leg.strike, years, rate, vol }, OptionKind::Put),
        };
        total.delta += leg.quantity * g.delta;
        total.gamma += leg.quantity * g.gamma;
        total.vega += leg.quantity * g.vega;
        total.theta += leg.quantity * g.theta;
        total.rho += leg.quantity * g.rho;
    }
    total
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmilePoint {
    pub strike: f64,
    pub market_price: f64,
    pub implied_vol: f64,
    pub repricing_error: f64,
}

pub fn extract_vol_skew(spot: f64, years: f64, rate: f64, quotes: &[(f64, OptionKind, f64)]) -> Vec<SmilePoint> {
    quotes
        .iter()
        .filter_map(|&(strike, kind, market_price)| {
            let seed = OptionParams { spot, strike, years, rate, vol: 0.20 };
            let iv = implied_volatility(&seed, kind, market_price)?;
            let repriced = black_scholes_price(&OptionParams { vol: iv, ..seed }, kind);
            Some(SmilePoint {
                strike,
                market_price,
                implied_vol: iv,
                repricing_error: (repriced - market_price).abs(),
            })
        })
        .collect()
}

#[test]
fn exercise_3_strategy_greeks_and_vol_skew_extraction() {
    let (spot, years, rate, vol) = (100.0, 0.25, 0.05, 0.20);
    let single = greeks(&OptionParams { spot, strike: 100.0, years, rate, vol }, OptionKind::Call);

    let st_g = aggregate_strategy_greeks(&straddle(100.0, 4.0, 3.0), spot, years, rate, vol);
    assert!((st_g.gamma - 2.0 * single.gamma).abs() < 1e-12);
    assert!((st_g.vega - 2.0 * single.vega).abs() < 1e-12);
    assert!(st_g.theta < single.theta);

    let cc_g = aggregate_strategy_greeks(&covered_call(100.0, 100.0, 4.0), spot, years, rate, vol);
    assert!((cc_g.delta - (1.0 - single.delta)).abs() < 1e-12);
    assert!(cc_g.gamma < 0.0 && cc_g.vega < 0.0 && cc_g.theta > 0.0);

    let bcs_g = aggregate_strategy_greeks(&bull_call_spread(95.0, 105.0, 7.0, 2.0), spot, years, rate, vol);
    assert!(bcs_g.delta > 0.0 && bcs_g.delta < single.delta);

    let quotes: Vec<(f64, OptionKind, f64)> = [
        (80.0, OptionKind::Put, 0.34),
        (90.0, OptionKind::Put, 0.26),
        (100.0, OptionKind::Call, 0.20),
        (110.0, OptionKind::Call, 0.17),
        (120.0, OptionKind::Call, 0.16),
    ]
    .iter()
    .map(|&(k, kind, v)| (k, kind, black_scholes_price(&OptionParams { spot, strike: k, years, rate, vol: v }, kind)))
    .collect();

    let smile = extract_vol_skew(spot, years, rate, &quotes);
    assert_eq!(smile.len(), 5);
    assert!(smile.iter().all(|pt| pt.repricing_error < 1e-8));
    assert!(smile[0].implied_vol > smile[2].implied_vol && smile[2].implied_vol > smile[4].implied_vol);
}

fn main() {
    let g = aggregate_strategy_greeks(&straddle(100.0, 4.0, 3.0), 100.0, 0.25, 0.05, 0.20);
    println!("Bài tập 3 hoàn tất: Straddle Δ={:.4}, Γ={:.4}, ν={:.4}, Θ/ngày={:.4}", g.delta, g.gamma, g.vega, g.theta);
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Fischer Black & Myron Scholes — *The Pricing of Options and Corporate Liabilities* (Journal of Political Economy 81(3), 1973) & John C. Hull — *Options, Futures, and Other Derivatives*.
2. Ernest P. Chan — *Algorithmic Trading: Winning Strategies and Their Rationale* (Wiley, 2013): Cointegration, ADF & Kalman Filter.
3. Marcos López de Prado — *Advances in Financial Machine Learning* (Wiley, 2018): Walk-Forward Analysis & anti-lookahead invariants.
